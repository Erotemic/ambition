//! Requests to move a body to a room: to its spawn point, or to one of its
//! zones.

use bevy::prelude::*;

use ambition_platformer2d_core::{
    replay_messages::ReplayMessageReader, BodyKinematics, ConfirmedFrameBoundary,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveBodies, LiveBodyId};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;

use crate::lifecycle_commit::{LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent};

/// A requester's name for one travel request. Its outcome is kept under it
/// ([`TravelOutcomes`]), so the requester acts on what happened, not on what
/// it asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TravelTicket(pub u64);

/// Request travel for the specified body. A host submits this with a host intent writer.
#[derive(Clone, Message)]
pub struct RoomTravelRequested {
    pub body: LiveBodyId,
    pub destination: String,
    /// The zone of the destination where the body arrives, as if it came in
    /// through that zone. `None` arrives at the room's spawn point.
    pub arrive_through: Option<String>,
    /// The requester's name for this request, when it wants the outcome.
    pub ticket: Option<TravelTicket>,
}

/// Why a travel request was refused at admission.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TravelRefusal {
    /// The body is not in play in a live room.
    BodyGone,
    /// The body is going through a door.
    InPassage,
    /// No room and no source has the destination.
    UnknownDestination,
    /// The destination has no such zone, or its room cannot be made.
    NoArrival,
    /// Another lifecycle operation held the slot for longer than a request
    /// waits ([`TRAVEL_WAIT_TICKS`]).
    Busy,
}

/// What became of a ticketed travel request.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TravelOutcome {
    /// Waiting for the lifecycle slot (another operation holds it).
    Waiting { since: u32 },
    Refused(TravelRefusal),
    /// In the lifecycle slot, recorded on this frame; its destination is
    /// prepared next.
    Admitted { recorded_on: i32 },
    /// Applied: the body is in the destination.
    Committed { applied_on: i32 },
    /// Left the slot without a commit (its preparation failed, or a rewind
    /// or another operation withdrew it).
    Withdrawn,
}

impl TravelOutcome {
    /// Whether nothing more will happen to it.
    pub fn settled(&self) -> bool {
        matches!(self, Self::Refused(_) | Self::Committed { .. } | Self::Withdrawn)
    }
}

/// How many ticks a ticketed request waits for a busy lifecycle slot before
/// it is refused as [`TravelRefusal::Busy`].
pub const TRAVEL_WAIT_TICKS: u32 = 180;

/// The most outcomes kept: the oldest settled ones are forgotten first.
pub const TRAVEL_OUTCOMES_KEPT: usize = 32;

/// The outcomes of ticketed travel requests, and the requests that wait for
/// the lifecycle slot. Simulation state: rollback-registered.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct TravelOutcomes {
    outcomes: std::collections::BTreeMap<TravelTicket, (LiveBodyId, TravelOutcome)>,
    waiting: Vec<(RoomTravelRequestedRecord, u32)>,
}

/// A waiting request, as kept in [`TravelOutcomes`].
#[derive(Clone, Debug, PartialEq)]
struct RoomTravelRequestedRecord {
    body: LiveBodyId,
    destination: String,
    arrive_through: Option<String>,
    ticket: TravelTicket,
}

impl TravelOutcomes {
    /// The outcome of `ticket`, if it is known.
    pub fn of(&self, ticket: TravelTicket) -> Option<&TravelOutcome> {
        self.outcomes.get(&ticket).map(|(_, outcome)| outcome)
    }

    fn set(&mut self, ticket: TravelTicket, body: LiveBodyId, outcome: TravelOutcome) {
        self.outcomes.insert(ticket, (body, outcome));
        while self.outcomes.len() > TRAVEL_OUTCOMES_KEPT {
            let oldest = self.outcomes.iter().find(|(_, (_, outcome))| outcome.settled()).map(|(ticket, _)| *ticket);
            match oldest.or_else(|| self.outcomes.keys().next().copied()) {
                Some(ticket) => self.outcomes.remove(&ticket),
                None => break,
            };
        }
    }

    /// A stable checksum for the rollback desync check.
    pub fn checksum(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for (ticket, (body, outcome)) in &self.outcomes {
            ticket.hash(&mut hasher);
            format!("{body:?}").hash(&mut hasher);
            outcome.hash(&mut hasher);
        }
        for (request, since) in &self.waiting {
            request.ticket.hash(&mut hasher);
            request.destination.hash(&mut hasher);
            since.hash(&mut hasher);
        }
        hasher.finish()
    }
}

/// Send a valid request to the room transition loader.
///
/// Admission reads the source-side facts and the destination's address,
/// never its room: a room a source resolves is made once, by the
/// transition's preparation, which also finds the arrival zone (a missing
/// one fails there, and the outcome says so). A ticketed request that finds
/// the lifecycle slot taken waits for it, so no request is lost to another
/// operation; an unticketed one is dropped, as before.
#[allow(clippy::too_many_arguments)]
pub fn admit_room_travel(
    mut requests: ReplayMessageReader<RoomTravelRequested>,
    identities: LiveBodies,
    rooms: LiveRoomSpecs,
    bodies: Query<
        (Option<&ambition_characters::control::DrivingParticipant>, Has<super::passage::ZonePassage>),
        (With<BodyKinematics>, Without<ambition_combat::death_rules::OutOfPlay>),
    >,
    boundary: Option<Res<ConfirmedFrameBoundary>>,
    mut pending: ResMut<PendingLifecycleCommit>,
    mut outcomes: Option<ResMut<TravelOutcomes>>,
) {
    let frame = boundary.as_ref().map_or(0, |boundary| boundary.current);
    // The requests that waited, oldest first, then this tick's.
    let waited: Vec<(RoomTravelRequestedRecord, u32)> =
        outcomes.as_deref_mut().map(|outcomes| std::mem::take(&mut outcomes.waiting)).unwrap_or_default();
    let fresh = requests.read().map(|request| {
        (
            RoomTravelRequestedRecord {
                body: request.body.clone(),
                destination: request.destination.clone(),
                arrive_through: request.arrive_through.clone(),
                ticket: request.ticket.unwrap_or(TravelTicket(u64::MAX)),
            },
            request.ticket.is_some(),
            0u32,
        )
    });
    let all: Vec<_> = waited.into_iter().map(|(record, since)| (record, true, since + 1)).chain(fresh).collect();
    for (request, ticketed, since) in all {
        let mut answer = |outcome: TravelOutcome| {
            if let (true, Some(outcomes)) = (ticketed, outcomes.as_deref_mut()) {
                outcomes.set(request.ticket, request.body.clone(), outcome);
            }
        };
        let body = identities.entity_of(&request.body).filter(|_| request.body.room.is_some());
        let Some((driver, in_passage)) = body.and_then(|body| bodies.get(body).ok()).filter(|_| {
            body.is_some_and(|body| rooms.spec_of(body).is_some())
        }) else {
            answer(TravelOutcome::Refused(TravelRefusal::BodyGone));
            continue;
        };
        if in_passage {
            answer(TravelOutcome::Refused(TravelRefusal::InPassage));
            continue;
        }
        let set = rooms.rooms();
        let catalog = set.room_index_by_id(&request.destination).and_then(|index| set.definition(index));
        if catalog.is_none() && set.sources().owner_of(&request.destination).is_none() {
            answer(TravelOutcome::Refused(TravelRefusal::UnknownDestination));
            continue;
        }
        if pending.peek().is_some() {
            if !ticketed {
                continue;
            }
            if since >= TRAVEL_WAIT_TICKS {
                answer(TravelOutcome::Refused(TravelRefusal::Busy));
            } else {
                answer(TravelOutcome::Waiting { since });
                if let Some(outcomes) = outcomes.as_deref_mut() {
                    outcomes.waiting.push((request, since));
                }
            }
            continue;
        }
        let participant = driver.map(|driver| driver.0);
        let intent = match (&catalog, &request.arrive_through) {
            // An authored room: its spec is read, not made.
            (Some(destination), None) => {
                RoomTransitionIntent::to_room_spawn(request.body.clone(), participant, destination.spec())
            }
            (Some(destination), Some(zone)) => {
                let Some(at) = destination.arrival_at(zone) else {
                    answer(TravelOutcome::Refused(TravelRefusal::NoArrival));
                    continue;
                };
                let mut intent = RoomTransitionIntent::to_room_spawn(request.body.clone(), participant, destination.spec());
                intent.initiator.arrival = crate::lifecycle_commit::RoomArrival::At(at);
                intent
            }
            // A source's room arrives through its zone, found when it is
            // prepared.
            (None, Some(zone)) => RoomTransitionIntent::through_zone(
                request.body.clone(),
                participant,
                &request.destination,
                zone,
            ),
            // A source's room with no zone named: its spawn is its own, so
            // it is made here (the one admission that makes a room).
            (None, None) => match set.resolve(&request.destination) {
                Ok(destination) => RoomTransitionIntent::to_room_spawn(request.body.clone(), participant, destination.spec()),
                Err(_) => {
                    answer(TravelOutcome::Refused(TravelRefusal::NoArrival));
                    continue;
                }
            },
        };
        if pending.record(frame, LifecycleIntent::Transition(intent)).admitted() {
            answer(TravelOutcome::Admitted { recorded_on: frame });
        }
    }
}

/// Settle each admitted ticket from the lifecycle slot's receipts: applied
/// (its commit receipt names the frame that recorded it, and its body), or
/// withdrawn (the slot holds it no more and no receipt names it).
pub fn settle_travel_outcomes(pending: Res<PendingLifecycleCommit>, outcomes: Option<ResMut<TravelOutcomes>>) {
    let Some(mut outcomes) = outcomes else { return };
    let subject_of = |intent: &crate::lifecycle_commit::PendingIntent| match &intent.kind {
        LifecycleIntent::Transition(crossing) => Some(crossing.initiator.subject.clone()),
        _ => None,
    };
    let mut changes = Vec::new();
    for (ticket, (body, outcome)) in &outcomes.outcomes {
        let TravelOutcome::Admitted { recorded_on } = outcome else { continue };
        let ours = |intent: &crate::lifecycle_commit::PendingIntent| {
            intent.frame == *recorded_on && subject_of(intent).as_ref() == Some(body)
        };
        if pending.peek().is_some_and(ours) {
            continue;
        }
        let settled = match pending.applied.as_ref() {
            Some(applied) if ours(&applied.operation) => TravelOutcome::Committed { applied_on: applied.applied_on },
            _ => TravelOutcome::Withdrawn,
        };
        changes.push((*ticket, body.clone(), settled));
    }
    for (ticket, body, outcome) in changes {
        outcomes.set(ticket, body, outcome);
    }
}
