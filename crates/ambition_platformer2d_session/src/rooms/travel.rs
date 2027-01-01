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

/// The most receipts kept at once. A ticketed request when the book is full
/// is not admitted and has no effect: no receipt is evicted, and the book
/// notes the refusal ([`TravelOutcomes::turned_away`]).
pub const TRAVEL_RECEIPTS_KEPT: usize = 64;

/// How long a settled receipt is kept, in simulation ticks: a requester reads
/// it in this time.
pub const TRAVEL_RECEIPT_TICKS: u32 = 600;

/// The receipts of ticketed travel requests, and the requests that wait for
/// the lifecycle slot. Simulation state: rollback-registered.
///
/// The receipt contract is [`Receipts`]'s: a ticket names one request (a
/// requester uses a fresh ticket for each); an outstanding receipt is never
/// forgotten; a settled one is kept [`TRAVEL_RECEIPT_TICKS`]. A crossing
/// carries its ticket in the lifecycle slot ([`PendingIntent::travel`]), so
/// its commit or withdrawal is found by ticket.
///
/// [`Receipts`]: ambition_platformer2d_core::receipts::Receipts
/// [`PendingIntent::travel`]: crate::lifecycle_commit::PendingIntent::travel
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct TravelOutcomes {
    receipts: ambition_platformer2d_core::receipts::Receipts<TravelTicket, (LiveBodyId, TravelOutcome)>,
    waiting: Vec<(RoomTravelRequestedRecord, u32)>,
}

impl Default for TravelOutcomes {
    fn default() -> Self {
        Self {
            receipts: ambition_platformer2d_core::receipts::Receipts::new(TRAVEL_RECEIPTS_KEPT, TRAVEL_RECEIPT_TICKS),
            waiting: Vec::new(),
        }
    }
}

/// A waiting request, as kept in [`TravelOutcomes`].
#[derive(Clone, Debug, PartialEq)]
struct RoomTravelRequestedRecord {
    body: LiveBodyId,
    destination: String,
    arrival: TravelArrival,
    ticket: TravelTicket,
}

#[derive(Clone, Debug, PartialEq)]
enum TravelArrival {
    Entrance(Option<String>),
    At(Vec2),
}

/// The ticket of a request that has none.
const NO_TICKET: TravelTicket = TravelTicket(u64::MAX);

impl TravelOutcomes {
    /// Request a travel from inside the simulation, in any phase of the tick:
    /// the next admission takes it. A `RoomTravelRequested` that is written
    /// after [`admit_room_travel`] ran is lost, because a rewind clears that
    /// channel between ticks. No receipt answers this request.
    pub fn request(&mut self, body: LiveBodyId, destination: String, arrive_through: Option<String>) {
        self.waiting.push((RoomTravelRequestedRecord { body, destination, arrival: TravelArrival::Entrance(arrive_through), ticket: NO_TICKET }, 0));
    }

    /// Keep the point the scene selected even if another trip takes the slot first.
    pub fn request_at(&mut self, body: LiveBodyId, destination: String, at: Vec2) {
        self.waiting.push((RoomTravelRequestedRecord {
            body,
            destination,
            arrival: TravelArrival::At(at),
            ticket: NO_TICKET,
        }, 0));
    }

    /// The outcome of `ticket`, if the book holds its receipt.
    pub fn of(&self, ticket: TravelTicket) -> Option<&TravelOutcome> {
        self.receipts.answer_of(&ticket).map(|(_, outcome)| outcome)
    }

    /// Whether the request of `ticket` was not admitted because the book was
    /// full. Its requester treats it as refused.
    pub fn turned_away(&self, ticket: TravelTicket) -> bool {
        self.receipts.refusal_of(&ticket).is_some()
    }

    /// A stable checksum for the rollback desync check: every receipt and
    /// every field of each waiting request.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_opt_str, put_str, put_u32, put_u64};
        use std::hash::{Hash, Hasher};
        let mut bytes = Vec::new();
        self.receipts.write_checksum(
            &mut bytes,
            |out, ticket| put_u64(out, ticket.0),
            |out, (body, outcome)| {
                body.write_peer_stable_into(out);
                let mut hasher = ambition_platformer2d_core::snapshot::PortableHasher::new();
                outcome.hash(&mut hasher);
                put_u64(out, hasher.finish());
            },
        );
        put_u64(&mut bytes, self.waiting.len() as u64);
        for (request, since) in &self.waiting {
            put_u64(&mut bytes, request.ticket.0);
            request.body.write_peer_stable_into(&mut bytes);
            put_str(&mut bytes, &request.destination);
            match &request.arrival {
                TravelArrival::Entrance(zone) => put_opt_str(&mut bytes, zone.as_deref()),
                TravelArrival::At(at) => {
                    bytes.push(2);
                    put_u32(&mut bytes, at.x.to_bits());
                    put_u32(&mut bytes, at.y.to_bits());
                }
            }
            put_u32(&mut bytes, *since);
        }
        checksum_bytes(&bytes)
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
    let mut fresh = Vec::new();
    for request in requests.read() {
        let record = RoomTravelRequestedRecord {
            body: request.body.clone(),
            destination: request.destination.clone(),
            arrival: TravelArrival::Entrance(request.arrive_through.clone()),
            ticket: request.ticket.unwrap_or(NO_TICKET),
        };
        // A ticketed request opens its receipt first; one the book does not
        // take is not admitted (its ticket's receipt, if any, stays the
        // answer to the request that opened it).
        if let (Some(ticket), Some(outcomes)) = (request.ticket, outcomes.as_deref_mut()) {
            let opened = outcomes.receipts.open(ticket, (request.body.clone(), TravelOutcome::Waiting { since: 0 }), false);
            if let Err(refusal) = opened {
                bevy::log::error!(
                    target: "ambition_platformer2d::room_transition",
                    "travel to {} not admitted: ticket {ticket:?} {refusal:?}", request.destination,
                );
                continue;
            }
        }
        fresh.push((record, 0u32));
    }
    let all: Vec<_> = waited.into_iter().map(|(record, since)| (record, since + 1)).chain(fresh).collect();
    for (request, since) in all {
        let ticketed = request.ticket != NO_TICKET;
        let mut answer = |outcome: TravelOutcome| {
            if let (true, Some(outcomes)) = (ticketed, outcomes.as_deref_mut()) {
                let settled = outcome.settled();
                outcomes.receipts.answer(&request.ticket, (request.body.clone(), outcome), settled);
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
        let Some(destination) = set.travel_address(&request.destination) else {
            answer(TravelOutcome::Refused(TravelRefusal::UnknownDestination));
            continue;
        };
        if pending.peek().is_some() {
            // A request that never waited, and has nobody to tell, is dropped.
            if !ticketed && since == 0 {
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
        let catalog = set.room_index_by_id(&destination).and_then(|index| set.definition(index));
        let intent = match (&catalog, &request.arrival) {
            (_, TravelArrival::At(at)) => {
                if !at.is_finite() {
                    answer(TravelOutcome::Refused(TravelRefusal::NoArrival));
                    continue;
                }
                let mut intent = RoomTransitionIntent::to_spawn_of(request.body.clone(), participant, &destination);
                intent.initiator.arrival = crate::lifecycle_commit::RoomArrival::At(*at);
                intent
            }
            // An authored room: its spec is read, not made.
            (Some(destination), TravelArrival::Entrance(None)) => {
                RoomTransitionIntent::to_room_spawn(request.body.clone(), participant, destination.spec())
            }
            (Some(destination), TravelArrival::Entrance(Some(zone))) => {
                let Some(at) = destination.arrival_at(zone) else {
                    answer(TravelOutcome::Refused(TravelRefusal::NoArrival));
                    continue;
                };
                let mut intent = RoomTransitionIntent::to_room_spawn(request.body.clone(), participant, destination.spec());
                intent.initiator.arrival = crate::lifecycle_commit::RoomArrival::At(at);
                intent
            }
            // A source's room is made once, by the crossing's preparation,
            // which also finds the arrival (its zone, or its spawn point). A
            // missing zone fails there, and the outcome says so.
            (None, TravelArrival::Entrance(Some(zone))) => RoomTransitionIntent::through_zone(
                request.body.clone(),
                participant,
                &destination,
                zone,
            ),
            (None, TravelArrival::Entrance(None)) => RoomTransitionIntent::to_spawn_of(request.body.clone(), participant, &destination),
        };
        let kind = LifecycleIntent::Transition(intent);
        let admission = if ticketed {
            pending.record_travel(frame, kind, request.ticket)
        } else {
            pending.record(frame, kind)
        };
        if admission.admitted() {
            answer(TravelOutcome::Admitted { recorded_on: frame });
        }
    }
}

/// Settle each admitted ticket from the lifecycle slot, where its crossing
/// carries it: committed (the applied receipt is its), withdrawn (a
/// withdrawal is its, or the slot holds it no more and no receipt names it:
/// a rewind undid it). Then advance the book's clock, which forgets each
/// settled receipt kept for its time.
pub fn settle_travel_outcomes(pending: Res<PendingLifecycleCommit>, outcomes: Option<ResMut<TravelOutcomes>>) {
    let Some(mut outcomes) = outcomes else { return };
    let mut changes = Vec::new();
    for (ticket, (body, outcome)) in outcomes.receipts.outstanding() {
        if !matches!(outcome, TravelOutcome::Admitted { .. }) {
            continue;
        }
        if pending.peek().is_some_and(|intent| intent.travel == Some(*ticket)) {
            continue;
        }
        let settled = match pending.applied.as_ref() {
            Some(applied) if applied.operation.travel == Some(*ticket) => {
                TravelOutcome::Committed { applied_on: applied.applied_on }
            }
            _ => TravelOutcome::Withdrawn,
        };
        changes.push((*ticket, body.clone(), settled));
    }
    for (ticket, body, outcome) in changes {
        outcomes.receipts.answer(&ticket, (body, outcome), true);
    }
    outcomes.receipts.tick();
}

