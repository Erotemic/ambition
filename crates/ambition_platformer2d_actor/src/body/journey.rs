//! A journey: a body sent to a place in a room, which can be another room
//! (`docs/systems/character-journeys.md`).
//!
//! The sibling of a [`Visit`] (a place in the body's room) and of an
//! `Errand` (an item). A journey owns no movement and no crossing. While the
//! body is live, [`drive_journeys`] gives it one leg at a time: in another
//! room, a [`Visit`] to the zone where the room route's next hop starts and
//! a [`Leaving`] through it (the native crossing road); in the destination
//! room, a [`Visit`] to the place. The body walks there with its own brain
//! and navigation.
//!
//! The journey is one request with two fidelities. [`keep_journey_records`]
//! keeps a [`JourneyRecord`] of each live traveler in [`Journeys`], keyed by
//! its occurrence. When the body crosses into a room that is not live, it
//! leaves the world with a `Placed` row there and the record stays: the
//! runtime advances it in simulation time (`advance_dormant_journeys`).
//! When a room builds the body again, [`resume_journeys`] gives it its
//! journey and its condition back.
//!
//! Rollback state: the journey on a body, and the records.

use std::collections::BTreeMap;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Commands, Component, Entity, Query, ResMut, Resource, With, Without};

use super::direction::{LeaveRefusal, Leaving};
use super::visit::{Visit, VisitOutcome, VisitOwner};

/// Go to `place` (a name in `room`, as `actor.walk_to` names a place) in the
/// room with the authored id `room`.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Journey {
    pub room: String,
    pub place: String,
    /// The brain preset the body walks with.
    pub brain: String,
    /// The world fact the arrival writes, if any: the story's word that the
    /// body is there.
    pub arrival_fact: Option<String>,
    pub via: Option<String>,
    /// The group commitment that can change this journey.
    pub commitment: Option<String>,
    /// It leads the player there, and waits for them (`body/lead.rs`).
    pub guides: bool,
    pub outcome: JourneyOutcome,
    /// Legs that failed since the last one the body completed. A failed leg
    /// is a setback, not the end: the body tries it again after a wait, and
    /// after [`SETBACKS_BEFORE_BLOCKED`] the journey is blocked (it waits
    /// longer between tries, and stays an intention).
    pub setbacks: u8,
    /// Gameplay ticks to wait before the next try of a failed leg.
    pub wait: u32,
}

/// Consecutive failed legs after which a journey counts as blocked.
pub const SETBACKS_BEFORE_BLOCKED: u8 = 3;
/// Ticks a body waits before it tries a failed leg again (3 s at 60 Hz).
const SETBACK_WAIT_TICKS: u32 = 180;
/// Ticks a blocked journey waits between tries (10 s at 60 Hz).
const BLOCKED_WAIT_TICKS: u32 = 600;

impl Journey {
    pub fn to(room: impl Into<String>, place: impl Into<String>, brain: impl Into<String>) -> Self {
        Self { room: room.into(), place: place.into(), brain: brain.into(), arrival_fact: None, via: None, commitment: None, guides: false, outcome: JourneyOutcome::Pending, setbacks: 0, wait: 0 }
    }

    /// Pending, and its last legs failed: something stands in the way now (a
    /// closed gate, a body in the door). It goes on when that changes.
    pub fn is_blocked(&self) -> bool {
        self.outcome == JourneyOutcome::Pending && self.setbacks >= SETBACKS_BEFORE_BLOCKED
    }

    /// A leg failed: wait, then try it again.
    fn setback(&mut self) {
        self.setbacks = self.setbacks.saturating_add(1);
        self.wait = if self.is_blocked() { BLOCKED_WAIT_TICKS } else { SETBACK_WAIT_TICKS };
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let outcome = match self.outcome {
            JourneyOutcome::Pending => 0,
            JourneyOutcome::Arrived => 1,
            JourneyOutcome::Refused(why) => 2 + why as u64,
        };
        let named = ae::snapshot::checksum_bytes(
            format!("{}/{}/{}/{:?}/{:?}/{:?}/{}", self.room, self.place, self.brain, self.arrival_fact, self.commitment, self.via, self.guides).as_bytes(),
        );
        ae::navigation::mix(named ^ outcome.rotate_left(48) ^ (u64::from(self.setbacks) << 40) ^ u64::from(self.wait))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JourneyOutcome {
    Pending,
    /// The body stands at the place.
    Arrived,
    Refused(JourneyRefusal),
}

/// Why a journey ended short of its place. The body stays where it is. A leg
/// that fails is not a refusal: see [`Journey::setbacks`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JourneyRefusal {
    /// No route of rooms leads to the room, or the room has no such place.
    NoRoute = 0,
    /// Something goes with the body that a room nobody holds cannot keep.
    CannotLeaveWhole = 3,
    /// The body is down: a journey does not carry a body that cannot walk.
    Incapacitated = 4,
    /// The occurrence is gone for good (consumed or dead): nothing walks.
    Gone = 5,
    /// The road is blocked and no guard can go with this traveler.
    NoEscort = 6,
}

impl JourneyRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRoute => "no_route",
            Self::CannotLeaveWhole => "cannot_leave_whole",
            Self::Incapacitated => "incapacitated",
            Self::Gone => "gone",
            Self::NoEscort => "no_escort",
        }
    }
}

/// A journey that is under way, kept for its traveler while the body lives
/// and when it is not live: the intention, not the traveler's condition
/// (`body/condition.rs` keeps that, by occurrence).
#[derive(Clone, Debug, PartialEq)]
pub struct JourneyRecord {
    pub room: String,
    pub place: String,
    pub brain: String,
    pub arrival_fact: Option<String>,
    pub via: Option<String>,
    pub commitment: Option<String>,
    pub guides: bool,
    /// Keep the live lead across one crossing. A save starts social contact again.
    pub leading: Option<super::lead::Leading>,
    /// The traveler's usual pace in pixels per second.
    pub speed: f32,
    /// Last live body dimensions. A traveler first sent while absent has no measurement.
    pub size: Option<ae::Vec2>,
    /// The leg the traveler walks while it is not live, if it is not.
    pub dormant: Option<DormantLeg>,
}

/// One leg walked while no room of the traveler is live: in `room`, from
/// `from` to `to` (the point where `hop` starts, or the place on the last
/// leg). The estimate `ticks` is fixed when the leg starts; `walked` counts
/// the gameplay ticks walked on it. Where the traveler is follows from them
/// ([`Self::at`]); moving it does not change the estimate.
#[derive(Clone, Debug, PartialEq)]
pub struct DormantLeg {
    pub room: String,
    /// The zone the leg crosses at its end; `None` on the last leg.
    pub hop: Option<String>,
    pub from: ae::Vec2,
    pub to: ae::Vec2,
    pub ticks: u64,
    pub walked: u64,
    /// Why the end of the leg waits, if it waits.
    pub waiting: Option<DormantWait>,
}

/// Why a dormant traveler at the end of its leg does not go on now. Each is
/// temporary: the traveler tries again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DormantWait {
    /// The zone is locked, or a gate portal is off (`CrossingAdmission`).
    Shut,
    /// The next room is live, and the body could not be built there.
    NotBuilt,
    /// The next room is live more than once: no one of them is the room.
    Ambiguous,
}
impl ambition_persistence::durable_section::CanonicalEncoding for DormantWait {}

/// Write the leg and its location at one quarter-second intervals.
pub const DORMANT_POSITION_TICKS: u64 = 15;

impl DormantLeg {
    /// The estimated position before the room checks clearance.
    pub fn at(&self) -> ae::Vec2 {
        self.at_tick(self.walked)
    }

    /// Where the traveler is after `tick` ticks of this leg.
    pub fn at_tick(&self, tick: u64) -> ae::Vec2 {
        if self.ticks == 0 {
            return self.to;
        }
        let t = tick.min(self.ticks) as f32 / self.ticks as f32;
        self.from + (self.to - self.from) * t
    }

    pub fn done(&self) -> bool {
        self.walked >= self.ticks
    }

    fn probe_into(&self, bytes: &mut Vec<u8>) {
        ae::snapshot::put_str(bytes, &self.room);
        ae::snapshot::put_str(bytes, self.hop.as_deref().unwrap_or(""));
        for value in [self.from.x, self.from.y, self.to.x, self.to.y] {
            bytes.extend(value.to_bits().to_le_bytes());
        }
        bytes.extend(self.ticks.to_le_bytes());
        bytes.extend(self.walked.to_le_bytes());
        bytes.push(match self.waiting {
            None => 0,
            Some(DormantWait::Shut) => 1,
            Some(DormantWait::NotBuilt) => 2,
            Some(DormantWait::Ambiguous) => 3,
        });
    }
}

/// Every journey under way, by its traveler's occurrence id. Rollback state.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Journeys {
    pub records: BTreeMap<SimId, JourneyRecord>,
}

impl Journeys {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, record) in &self.records {
            ae::snapshot::put_str(&mut bytes, id.as_str());
            ae::snapshot::put_str(&mut bytes, &record.room);
            ae::snapshot::put_str(&mut bytes, &record.place);
            ae::snapshot::put_str(&mut bytes, &record.brain);
            ae::snapshot::put_str(&mut bytes, record.arrival_fact.as_deref().unwrap_or(""));
            ae::snapshot::put_str(&mut bytes, record.via.as_deref().unwrap_or(""));
            ae::snapshot::put_str(&mut bytes, record.commitment.as_deref().unwrap_or(""));
            ae::snapshot::put_bool(&mut bytes, record.guides);
            ae::snapshot::put_bool(&mut bytes, record.leading.is_some());
            if let Some(leading) = &record.leading {
                bytes.extend(leading.probe().to_le_bytes());
            }
            bytes.extend(record.speed.to_bits().to_le_bytes());
            ae::snapshot::put_bool(&mut bytes, record.size.is_some());
            if let Some(size) = record.size {
                bytes.extend(size.x.to_bits().to_le_bytes());
                bytes.extend(size.y.to_bits().to_le_bytes());
            }
            if let Some(leg) = &record.dormant {
                leg.probe_into(&mut bytes);
            }
        }
        ae::snapshot::checksum_bytes(&bytes)
    }
}

/// Put the journeys of the travelers in `room` back to what `saved` holds: a
/// room that rewinds alone walks their legs again, and the travelers of the
/// other rooms keep theirs.
pub(crate) fn restore_room_journeys(
    world: &mut bevy::prelude::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved: &Journeys,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::object_scope_room;
    let travelers: Vec<(Entity, SimId)> = world
        .query_filtered::<(Entity, &SimId), bevy::prelude::Or<(
            bevy::prelude::With<Journey>,
            bevy::prelude::With<ambition_characters::actor::BodyHealth>,
        )>>()
        .iter(world)
        .map(|(entity, id)| (entity, id.clone()))
        .collect();
    let here: Vec<SimId> = travelers
        .into_iter()
        .filter(|(entity, _)| object_scope_room(world, *entity) == Some(room))
        .map(|(_, id)| id)
        .collect();
    let Some(mut journeys) = world.get_resource_mut::<Journeys>() else { return };
    for id in here {
        match saved.records.get(&id) {
            Some(record) => {
                journeys.records.insert(id, record.clone());
            }
            None => {
                journeys.records.remove(&id);
            }
        }
    }
}

/// Where an occurrence is, as the ledger and its authored record say.
#[derive(Clone, Debug, PartialEq)]
pub enum Whereabouts {
    /// In room `room`, its feet at `at`: its `Placed` row, or its authored
    /// record when it has no row (it never moved).
    At { room: String, at: ae::Vec2 },
    /// A hand or a seat holds it: it goes where it is carried.
    Held,
    /// Consumed, spent, or authored nowhere.
    Gone,
}

/// Where the authored occurrence `id` is (`AuthoredOccurrences` is sparse:
/// no row means where its record puts it).
pub fn whereabouts_of(
    occurrences: &ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
    rooms: &ambition_platformer2d_world::rooms::RoomSet,
    id: &SimId,
) -> Whereabouts {
    use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;
    match occurrences.whereabouts(id) {
        Some(OccurrenceWhereabouts::Placed { room, at }) => Whereabouts::At { room: room.clone(), at: *at },
        Some(OccurrenceWhereabouts::InCustody) => Whereabouts::Held,
        Some(OccurrenceWhereabouts::Consumed | OccurrenceWhereabouts::Spent) => Whereabouts::Gone,
        None => id
            .placement_key()
            .and_then(|key| rooms.placement(&key))
            .map(|(room, record)| {
                let at = ae::Vec2::new((record.aabb.min.x + record.aabb.max.x) * 0.5, record.aabb.max.y);
                Whereabouts::At { room: room.id.clone(), at }
            })
            .unwrap_or(Whereabouts::Gone),
    }
}

/// Approach a side exit along the path even if the trigger extends to the sky.
/// For other exits the nearest point in the zone is sufficient.
pub fn zone_point(room: &ambition_platformer2d_world::rooms::RoomSpec, zone: &str, here: ae::Vec2) -> Option<ae::Vec2> {
    zone_approach(room, zone, here, 0.0)
}

// Dormant routes use feet. Live visits use the body center.
fn zone_approach(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    zone: &str,
    here: ae::Vec2,
    half_height: f32,
) -> Option<ae::Vec2> {
    let zone = room.loading_zones.iter().find(|candidate| candidate.id == zone)?;
    let mut point = here.clamp(zone.aabb.min, zone.aabb.max);
    if zone.is_side_exit() {
        point.y = (zone.aabb.max.y - half_height).max(zone.aabb.min.y);
    } else if zone.activation == ambition_platformer2d_world::rooms::LoadingZoneActivation::EdgeExit {
        // At the side of a shaft the point can be inside the wall. Aim
        // through the opening, with the feet above a floor exit.
        point.x = (zone.aabb.min.x + zone.aabb.max.x) * 0.5;
        if here.y < zone.aabb.min.y {
            point.y = zone.aabb.min.y - half_height;
        }
    }
    Some(point)
}

/// Give each live traveler its next leg, and end the journeys that ended:
/// arrived when the body stands at the place in its room; refused when no
/// route of rooms leads there, when the body is down, or when it cannot leave
/// whole. A leg that fails is a setback: the body waits and tries it again
/// ([`Journey::setbacks`]). A body that holds a visit another owner gave it
/// (a life's walk, a scene's) is busy with that: its journey waits.
#[allow(clippy::type_complexity)]
pub fn drive_journeys(
    cabins: ambition_platformer2d_world::cabins::CabinAccess,
    mut commands: Commands,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    admission: ambition_platformer2d_world::rooms::JourneyRouting,
    mut save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
    (mut hold, tick): (
        ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
        Option<bevy::prelude::Res<ambition_time::SimTick>>,
    ),
    mut bodies: Query<(
        Entity,
        &SimId,
        &mut Journey,
        &ae::BodyKinematics,
        &ambition_characters::actor::BodyHealth,
        Option<&Visit>,
        Option<&Leaving>,
        bevy::prelude::Has<super::direction::Posed>,
        Option<&ambition_characters::control::brain_binding::BrainBinding>,
    )>,
    // The leaders of follows: where each body stands.
    leaders: Query<(Entity, &SimId, &ae::BodyKinematics)>,
) {
    let Some(specs) = specs else { return };
    let rooms = specs.rooms();
    for (body, _, mut journey, kinematics, health, visit, leaving, posed, binding) in &mut bodies {
        // A scene holds the body in a pose: the journey waits.
        if journey.outcome != JourneyOutcome::Pending || posed {
            continue;
        }
        if !health.alive() {
            journey.outcome = JourneyOutcome::Refused(JourneyRefusal::Incapacitated);
            commands.entity(body).remove::<(Visit, Leaving)>();
            continue;
        }
        // Another owner's walk holds the body; the journey waits for it.
        if visit.is_some_and(|leg| leg.owner != VisitOwner::Journey) {
            continue;
        }
        if binding.is_some_and(|binding| binding.is_provoked()) {
            if visit.is_some() || leaving.is_some() {
                commands.entity(body).remove::<(Visit, Leaving)>();
            }
            continue;
        }
        if let Some(anchor) = journey.place.strip_prefix('@') {
            let Some(destination) = rooms.anchor_room(anchor) else {
                journey.outcome = JourneyOutcome::Refused(JourneyRefusal::NoRoute);
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            };
            if destination != journey.room {
                journey.room = destination.to_owned();
                journey.wait = 0;
                journey.setbacks = 0;
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            }
        }
        // A follow: the destination is the leader's room, and in that room
        // a walk to near the leader, taken again when the leader moves on.
        if let Some(leader) = super::follow::followed(&journey.place) {
            let Some((leader_body, leader_at)) = leaders
                .iter()
                .find(|(_, carried, _)| carried.as_str() == leader)
                .map(|(entity, _, kinematics)| (entity, kinematics.pos))
            else {
                // The leader is not live: the follower waits where it is.
                if visit.is_some() || leaving.is_some() {
                    commands.entity(body).remove::<(Visit, Leaving)>();
                }
                continue;
            };
            let leader_room = specs.live().of(leader_body).and_then(|room| specs.definition_in(room)).map(|room| room.id().to_owned());
            if let Some(leader_room) = leader_room.filter(|room| *room != journey.room) {
                journey.room = leader_room;
                journey.wait = 0;
                journey.setbacks = 0;
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            }
            let here_id = specs.live().of(body).and_then(|room| specs.definition_in(room)).map(|room| room.id().to_owned());
            if here_id.as_deref() == Some(journey.room.as_str()) {
                let near = kinematics.pos.distance(leader_at) <= super::follow::FOLLOW_KEEP
                    && cabins.together(body, leader_body);
                let stale = visit.is_none_or(|visit| visit.place.distance(leader_at) > super::follow::FOLLOW_RETARGET);
                if near {
                    if visit.is_some() || leaving.is_some() {
                        commands.entity(body).remove::<(Visit, Leaving)>();
                    }
                } else if stale || leaving.is_some() {
                    commands.entity(body).remove::<Leaving>().insert(Visit::owned(leader_at, VisitOwner::Journey));
                }
                continue;
            }
        }
        if journey.wait > 0 {
            journey.wait -= 1;
            continue;
        }
        match leaving.and_then(|leaving| leaving.refused) {
            Some(LeaveRefusal::CannotLeaveWhole) => {
                journey.outcome = JourneyOutcome::Refused(JourneyRefusal::CannotLeaveWhole);
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            }
            // The arrival point is taken now: try again later.
            Some(LeaveRefusal::NoRoomToArrive) => {
                journey.setback();
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            }
            None => {}
        }
        match visit.map(|visit| visit.outcome) {
            Some(outcome @ (VisitOutcome::NoRoute | VisitOutcome::ExecutionFailed)) => {
                journey.setback();
                // A missed landing changes the start of the next leg.
                // Let the body settle, then plan from its new position.
                // Keep the full wait for a closed route or repeated failures.
                if outcome == VisitOutcome::ExecutionFailed && !journey.is_blocked() {
                    journey.wait = 15;
                }
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            }
            Some(VisitOutcome::Arrived) => journey.setbacks = 0,
            _ => {}
        }
        let Some(room) = specs.live().of(body) else { continue };
        let Some(here) = specs.definition_in(room) else { continue };
        let here_spec = rooms.spec(here);
        if here.id() == journey.room {
            // The last leg: to the place, in this room.
            let Some(place) = super::place::place_named(here_spec, &journey.place, kinematics.pos) else {
                journey.outcome = JourneyOutcome::Refused(JourneyRefusal::NoRoute);
                commands.entity(body).remove::<(Visit, Leaving)>();
                continue;
            };
            match visit {
                Some(visit) if leaving.is_none() && visit.place == place => {
                    if visit.outcome == VisitOutcome::Arrived {
                        journey.outcome = JourneyOutcome::Arrived;
                        commands.entity(body).remove::<Visit>();
                        if let (Some(fact), Some(save)) = (journey.arrival_fact.as_ref(), save.as_mut()) {
                            // Held where rooms rewind alone, until no rewind
                            // can take the arrival back.
                            let written = tick.as_deref().map(|tick| {
                                ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }
                            });
                            let bit = ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Flag(fact.clone());
                            if hold.hold_or_apply(bit, true, written).is_some() {
                                save.data_mut().set_flag(fact, true);
                            }
                        }
                    }
                }
                _ => {
                    commands.entity(body).remove::<Leaving>().insert(Visit::owned(place, VisitOwner::Journey).shared());
                }
            }
            continue;
        }
        if admission.waiting_for_ring(here.id(), journey.via.as_deref(), &journey.room) {
            if leaving.is_some() {
                commands.entity(body).remove::<(Visit, Leaving)>();
            }
            continue;
        }
        // On a leg in this room already: no new route search until it
        // settles (one search a leg, not one a tick). A request that changes
        // the destination takes the leg away (`direction::take_over`). A leg
        // that ends on a ladder settles at the zone, after the visit.
        if let Some(zone) = leaving.and_then(|leaving| here_spec.loading_zones.iter().find(|zone| zone.id == leaving.zone)) {
            if visit.is_some_and(|visit| {
                visit.outcome == VisitOutcome::Pending
                    || visit.outcome == VisitOutcome::Arrived && super::ladder::is_ladder_exit(&here_spec.world, zone)
            }) {
                continue;
            }
        }
        // A leg to the zone where the route to the room starts.
        let feet = kinematics.pos + ae::Vec2::Y * (kinematics.canonical_size.y * 0.5);
        let Some(zone) = admission.next_exit(rooms, here, &journey.room, journey.via.as_deref(), feet, journey.setbacks, journey.commitment.as_deref()) else {
            journey.outcome = JourneyOutcome::Refused(JourneyRefusal::NoRoute);
            commands.entity(body).remove::<(Visit, Leaving)>();
            continue;
        };
        if leaving.is_some_and(|leaving| leaving.zone == zone) {
            continue;
        }
        let by_ladder = here_spec.loading_zones.iter().find(|candidate| candidate.id == zone).and_then(|exit| {
            super::ladder::way_to(&here_spec.world, exit, kinematics.canonical_size * 0.5, journey.setbacks)
        });
        let approach = || zone_approach(here_spec, &zone, kinematics.pos, kinematics.canonical_size.y * 0.5);
        let Some(point) = by_ladder.or_else(approach) else {
            journey.outcome = JourneyOutcome::Refused(JourneyRefusal::NoRoute);
            commands.entity(body).remove::<(Visit, Leaving)>();
            continue;
        };
        commands.entity(body).insert((Visit::owned(point, VisitOwner::Journey), Leaving::through(zone.clone())));
    }
}

/// The record of the journey on a live body: the intention, and its speed:
/// the pace its brain walks to a far place, at most the body's top speed.
fn record_of(
    journey: &Journey,
    config: &ambition_combat::actor_tuning::ActorConfig,
    size: Option<ae::Vec2>,
    brain: Option<&ambition_characters::brain::Brain>,
) -> JourneyRecord {
    let top = config.tuning.max_run_speed;
    JourneyRecord {
        room: journey.room.clone(),
        place: journey.place.clone(),
        brain: journey.brain.clone(),
        arrival_fact: journey.arrival_fact.clone(),
        via: journey.via.clone(),
        commitment: journey.commitment.clone(),
        guides: journey.guides,
        size,
        leading: None,
        speed: brain.and_then(ambition_characters::brain::Brain::travel_pace).map_or(top, |pace| pace.min(top)),
        dormant: None,
    }
}

/// Keep the record of each live traveler, and drop the record of a journey
/// that ended. A body that left the live rooms keeps its record: its journey
/// goes on there. A direction that takes a journey away drops its record
/// itself ([`end_journey_of`]).
#[allow(clippy::type_complexity)]
pub fn keep_journey_records(
    mut journeys: ResMut<Journeys>,
    travelers: Query<(&SimId, &Journey, &ambition_combat::actor_tuning::ActorConfig, Option<&ae::BodyBaseSize>, Option<&ambition_characters::brain::Brain>, Option<&super::lead::Leading>)>,
) {
    for (id, journey, config, shape, brain, leading) in &travelers {
        if journey.outcome != JourneyOutcome::Pending {
            if journeys.records.contains_key(id) {
                journeys.records.remove(id);
            }
            continue;
        }
        let mut record = record_of(journey, config, shape.map(|shape| shape.base_size), brain);
        if journey.commitment.is_none() {
            record.leading = leading.filter(|state| state.phase == super::lead::LeadPhase::Leads).cloned();
        }
        if journeys.records.get(id) != Some(&record) {
            journeys.records.insert(id.clone(), record);
        }
    }
}

/// Write the record of the journey on `body` now, not at the next gameplay
/// tick: a request admitted in a conversation (which stops the gameplay)
/// can see its body rebuilt before then, by a fact the same talk sets.
pub fn note_journey(world: &mut bevy::prelude::World, body: Entity) {
    let Ok(entity) = world.get_entity(body) else { return };
    let (Some(id), Some(journey), Some(config)) = (
        entity.get::<SimId>(),
        entity.get::<Journey>(),
        entity.get::<ambition_combat::actor_tuning::ActorConfig>(),
    ) else {
        return;
    };
    let (id, record) = (id.clone(), record_of(journey, config, entity.get::<ae::BodyBaseSize>().map(|shape| shape.base_size), entity.get::<ambition_characters::brain::Brain>()));
    world.resource_mut::<Journeys>().records.insert(id, record);
}

/// End the journey of `id` for a direction that takes the body over: its
/// record goes, so no rebuilt body takes it up again.
pub fn end_journey_of(world: &mut bevy::prelude::World, id: &SimId) {
    if let Some(mut journeys) = world.get_resource_mut::<Journeys>() {
        if journeys.records.contains_key(id) {
            journeys.records.remove(id);
        }
    }
}

/// A body built with a journey under way: give it its journey and its
/// walking brain back. A room builds it so when the body walks in, when its
/// room comes back, and when a room rebuilds its bodies (a presence
/// condition that changed): a body that loses its components does not lose
/// its journey. Its life yields to the journey, as to a scene's direction,
/// so the life's catch-up does not place the body somewhere else. Its
/// condition is its occurrence's (`body/condition.rs`), not the journey's.
#[allow(clippy::type_complexity)]
pub fn resume_journeys(
    mut commands: Commands,
    mut journeys: ResMut<Journeys>,
    bodies: Query<
        (Entity, &SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>),
        (Without<Journey>, With<ae::BodyKinematics>),
    >,
    mut brains: bevy::prelude::MessageWriter<super::brain_command::BrainCommand>,
) {
    for (body, sim_id, room) in &bodies {
        let Some(record) = journeys.records.get_mut(sim_id) else { continue };
        record.dormant = None;
        commands.trigger(super::direction::TakenOver { entity: body });
        let mut journey = Journey::to(record.room.clone(), record.place.clone(), record.brain.clone());
        journey.arrival_fact = record.arrival_fact.clone();
        journey.via = record.via.clone();
        journey.commitment = record.commitment.clone();
        journey.guides = record.guides;
        if let Some(leading) = record.leading.take() {
            commands.entity(body).insert(leading);
        }
        commands.entity(body).insert((journey, ambition_platformer2d_shared_tangle::lifecycle::KeepsItsWhereabouts));
        commands.queue(super::direction::bind_direction_of(body));
        brains.write(super::brain_command::BrainCommand::use_preset(
            ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), room.map(|room| room.0)),
            record.brain.clone(),
        ));
    }
}

/// A traveler whose mind went back to its authored default (a rally or a
/// provocation that ended restores it) takes its walking brain again: the
/// authored default of a peaceful body does not walk the legs, and the
/// journey would wait for ever. A provoked mind is left alone: the body
/// fights first, and the journey waits for its visit.
#[allow(clippy::type_complexity)]
pub fn keep_journey_brains(
    bodies: Query<
        (
            &SimId,
            &Journey,
            &ambition_characters::control::brain_binding::BrainBinding,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        bevy::prelude::Changed<ambition_characters::control::brain_binding::BrainBinding>,
    >,
    mut brains: bevy::prelude::MessageWriter<super::brain_command::BrainCommand>,
) {
    use ambition_characters::control::brain_binding::AutonomousSource;
    for (sim_id, journey, binding, room) in &bodies {
        if journey.outcome != JourneyOutcome::Pending {
            continue;
        }
        if matches!(binding.source, AutonomousSource::CatalogDefault | AutonomousSource::CharacterProfile) {
            brains.write(super::brain_command::BrainCommand::use_preset(
                ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), room.map(|room| room.0)),
                journey.brain.clone(),
            ));
        }
    }
}

/// The journeys under way, in the durable save: a session started from the
/// save walks them on. A dormant leg saves its elapsed time at the same
/// interval as the occurrence's position.
pub struct JourneysSection;

/// One journey as the save keeps it: the intention. Where the traveler is,
/// the authored occurrences say (their own durable section), and its
/// condition, `body/condition.rs`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedJourney {
    /// The traveler's occurrence id.
    pub traveler: String,
    pub room: String,
    pub place: String,
    pub brain: String,
    pub arrival_fact: Option<String>,
    #[serde(default)]
    pub via: Option<String>,
    #[serde(default)]
    pub commitment: Option<String>,
    #[serde(default)]
    pub guides: bool,
    /// The top walking speed, in whole px/s.
    pub speed: u32,
    #[serde(default)]
    pub size_bits: Option<(u32, u32)>,
    #[serde(default)]
    pub leg: Option<SavedDormantLeg>,
}
ambition_persistence::canonical_encoding!(SavedJourney {
    traveler,
    room,
    place,
    brain,
    arrival_fact,
    via,
    commitment,
    guides,
    speed,
    size_bits,
    leg
});

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedDormantLeg {
    room: String,
    hop: Option<String>,
    from: (i32, i32),
    to: (i32, i32),
    ticks: u64,
    walked: u64,
    waiting: Option<DormantWait>,
}

ambition_persistence::canonical_encoding!(SavedDormantLeg { room, hop, from, to, ticks, walked, waiting });

impl SavedDormantLeg {
    fn from_leg(leg: &DormantLeg) -> Self {
        let point = |point: ae::Vec2| ((point.x * 16.0).round() as i32, (point.y * 16.0).round() as i32);
        let walked = if leg.done() {
            leg.ticks
        } else {
            leg.walked / DORMANT_POSITION_TICKS * DORMANT_POSITION_TICKS
        };
        Self {
            room: leg.room.clone(), hop: leg.hop.clone(), from: point(leg.from), to: point(leg.to),
            ticks: leg.ticks, walked, waiting: leg.waiting,
        }
    }

    fn into_leg(self) -> DormantLeg {
        let point = |(x, y): (i32, i32)| ae::Vec2::new(x as f32 / 16.0, y as f32 / 16.0);
        DormantLeg {
            room: self.room, hop: self.hop, from: point(self.from), to: point(self.to),
            ticks: self.ticks, walked: self.walked.min(self.ticks), waiting: self.waiting,
        }
    }
}

impl ambition_persistence::save_data::DurableSection for JourneysSection {
    const KEY: &'static str = "actor.journeys";
    const VERSION: u32 = 4;
    const GOES_ON_WITH_TIME: bool = true;
    type Value = Vec<SavedJourney>;

    fn upgrade(version: u32, text: &str) -> Result<Self::Value, String> {
        if matches!(version, 1..=3) {
            ron::from_str(text).map_err(|error| error.to_string())
        } else {
            Err(format!("unknown actor.journeys version {version}"))
        }
    }
}

impl SavedJourney {
    /// Whether this row still holds `record`, but for how far a dormant
    /// traveler that is still on its way has walked.
    fn holds(&self, id: &SimId, record: &JourneyRecord) -> bool {
        let leg = match (&self.leg, &record.dormant) {
            (None, None) => true,
            (Some(saved), Some(leg)) => {
                let now = SavedDormantLeg::from_leg(leg);
                let walked = if leg.done() { now.walked } else { saved.walked };
                *saved == SavedDormantLeg { walked, ..now }
            }
            _ => false,
        };
        leg && self.traveler == id.as_str()
            && self.room == record.room
            && self.place == record.place
            && self.brain == record.brain
            && self.arrival_fact == record.arrival_fact
            && self.via == record.via
            && self.commitment == record.commitment
            && self.guides == record.guides
            && self.speed == record.speed.max(0.0).round() as u32
            && self.size_bits == record.size.map(|size| (size.x.to_bits(), size.y.to_bits()))
    }
}

/// The journeys as the save keeps them, in occurrence order.
fn saved_journeys(journeys: &Journeys) -> Vec<SavedJourney> {
    journeys
        .records
        .iter()
        .map(|(id, record)| SavedJourney {
            traveler: id.as_str().to_owned(),
            room: record.room.clone(),
            place: record.place.clone(),
            brain: record.brain.clone(),
            arrival_fact: record.arrival_fact.clone(),
            via: record.via.clone(),
            commitment: record.commitment.clone(),
            guides: record.guides,
            speed: record.speed.max(0.0).round() as u32,
            size_bits: record.size.map(|size| (size.x.to_bits(), size.y.to_bits())),
            leg: record.dormant.as_ref().map(SavedDormantLeg::from_leg),
        })
        .collect()
}

/// Mirror changes to the journeys at once, and dormant progress alone on one
/// tick in [`DORMANT_POSITION_TICKS`], the same tick for every traveler: each
/// change writes the whole section.
/// (sim, the durable mirror of [`JourneysSection`])
pub fn mirror_journeys(
    bevy::prelude::In(saved): bevy::prelude::In<Option<Vec<SavedJourney>>>,
    journeys: bevy::prelude::Res<Journeys>,
    tick: Option<bevy::prelude::Res<ambition_time::SimTick>>,
) -> Option<Vec<SavedJourney>> {
    if saved.is_none() && journeys.records.is_empty() {
        return None;
    }
    if let (Some(saved), Some(tick)) = (&saved, tick) {
        let held = saved.len() == journeys.records.len()
            && saved.iter().zip(&journeys.records).all(|(row, (id, record))| row.holds(id, record));
        if held && tick.get() % DORMANT_POSITION_TICKS != 0 {
            return None;
        }
    }
    let now = saved_journeys(&journeys);
    (saved.as_ref() != Some(&now)).then_some(now)
}

/// Put the saved journeys back on the tick the loaded save is applied. A
/// room that builds the traveler gives it its journey back
/// ([`resume_journeys`]); a traveler that is not live resumes its saved leg.
pub fn restore_journeys(
    bevy::prelude::In(saved): bevy::prelude::In<ambition_persistence::save_data::SectionRead<Vec<SavedJourney>>>,
    mut journeys: ResMut<Journeys>,
) {
    let ambition_persistence::save_data::SectionRead::Read(saved) = saved else { return };
    let records: BTreeMap<SimId, JourneyRecord> = saved
        .into_iter()
        .map(|row| {
            let record = JourneyRecord {
                room: row.room,
                place: row.place,
                brain: row.brain,
                arrival_fact: row.arrival_fact,
                via: row.via,
                commitment: row.commitment,
                guides: row.guides,
                leading: None,
                speed: row.speed as f32,
                size: row.size_bits.map(|(x, y)| ae::Vec2::new(f32::from_bits(x), f32::from_bits(y)))
                    .filter(|size| size.is_finite() && size.min_element() > 0.0),
                dormant: row.leg.map(SavedDormantLeg::into_leg),
            };
            (SimId::from_snapshot(row.traveler), record)
        })
        .collect();
    if journeys.records != records {
        journeys.records = records;
    }
}

/// A New Game starts with no journey. (fresh-run reducer)
pub fn start_journeys_fresh(
    fresh: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>>,
    mut journeys: ResMut<Journeys>,
) {
    if fresh.is_some() && !journeys.records.is_empty() {
        journeys.records.clear();
    }
}

/// The walking speed (px/s) of a traveler whose body was never live in this
/// journey. Slow on purpose: a dormant leg must not end sooner than a walk.
pub const UNSEEN_WALK_SPEED: f32 = 120.0;

/// Where a body stands at `place` in `room`: the feet of a placement there
/// (the bottom of its footprint), or the point the place names.
pub fn place_feet(room: &ambition_platformer2d_world::rooms::RoomSpec, place: &str, here: ae::Vec2) -> Option<ae::Vec2> {
    if let Some(record) = room.placements.iter().find(|record| record.id.as_str() == place) {
        return Some(ae::Vec2::new((record.aabb.min.x + record.aabb.max.x) * 0.5, record.aabb.max.y));
    }
    super::place::place_named(room, place, here)
}

/// The placements of `character` that are present with these flags, outside
/// the galleries.
pub fn placements_of<'a>(
    rooms: &'a [ambition_platformer2d_world::rooms::RoomSpec],
    character: &str,
    flag_set: &dyn Fn(&str) -> bool,
) -> Vec<&'a ambition_platformer2d_world::placements::PlacementRecord> {
    use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
    rooms
        .iter()
        .filter(|room| !room.metadata.gallery)
        .flat_map(|room| room.placements.iter())
        .filter(|record| record.is_present(flag_set))
        .filter(|record| matches!(&record.schema, PlacementSchema::Interactable(spec)
            if matches!(&spec.kind, InteractionKindSpec::Npc { character_id: Some(id), .. } if id == character)))
        .collect()
}

/// The occurrence of `character` a direction names when no body of it is in
/// the asking room. Its identity does not depend on where it is sent.
///
/// The candidates are its placements in the rooms of the session that are
/// present now (no `present_when`, or one that holds), are not a gallery's
/// exhibit (`RoomMetadata::gallery`), and are not dead. One candidate is the
/// occurrence. Of several (two placements of one character are legitimate),
/// the one in play is: a body of it is live, a journey of it is under way,
/// or it has moved (a row). Several in play, or none of several, is
/// ambiguous, and the direction must name the body.
pub fn canonical_occurrence(world: &mut bevy::prelude::World, character: &str) -> Result<SimId, String> {
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>().map(|save| save.data().clone());
    let flag_set = |name: &str| save.as_ref().is_some_and(|save| save.flag(name));
    let fates = ambition_platformer2d_construction::PersistedFates::saved_in(world);
    let rooms = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_world::rooms::RoomSet,
    >(world)
    .ok_or("no room set")?;
    let candidates: Vec<SimId> = placements_of(rooms.rooms(), character, &flag_set)
        .into_iter()
        .filter(|record| fates.npc_fate(record.id.as_str()) != ambition_platformer2d_actor_spawn::RecordedFate::Dead)
        .map(|record| SimId::placement(record.id.as_str()))
        .collect();
    if let [one] = candidates.as_slice() {
        return Ok(one.clone());
    }
    if candidates.is_empty() {
        return Err(format!("`{character}` has no living placement that is present now"));
    }
    let live: Vec<SimId> = world.query::<&SimId>().iter(world).cloned().collect();
    let journeys = world.resource::<Journeys>();
    let occurrences = world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>();
    let in_play: Vec<&SimId> = candidates
        .iter()
        .filter(|id| {
            live.contains(id)
                || journeys.records.contains_key(*id)
                || occurrences.is_some_and(|occurrences| occurrences.whereabouts(id).is_some())
        })
        .collect();
    match in_play.as_slice() {
        [one] => Ok((*one).clone()),
        _ => Err(format!(
            "`{character}` has {} placements present now ({} in play): name the body",
            candidates.len(),
            in_play.len()
        )),
    }
}

/// Send the authored occurrence `id` to `place` in `room` while no room of
/// it is live: its journey starts dormant from where the occurrence is (its
/// row, or its record if it never moved: no row is written for that). A
/// request for a traveler already under way replaces its destination. An
/// occurrence that is carried, consumed or spent does not walk.
pub fn send_unseen(
    world: &mut bevy::prelude::World,
    id: SimId,
    room: &str,
    place: &str,
    brain: &str,
    arrival_fact: Option<String>,
) -> Result<(), String> {
    let mut journey = Journey::to(room, place, brain);
    journey.arrival_fact = arrival_fact;
    send_unseen_on(world, id, journey)
}

pub fn send_unseen_on(world: &mut bevy::prelude::World, id: SimId, journey: Journey) -> Result<(), String> {
    use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;
    let key = id.as_str().to_owned();
    if let Some(row) = world
        .get_resource::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>()
        .and_then(|occurrences| occurrences.whereabouts(&id))
    {
        if !matches!(row, OccurrenceWhereabouts::Placed { .. }) {
            return Err(format!("`{key}` cannot walk from where it is: {row:?}"));
        }
    }
    let mut journeys = world.resource_mut::<Journeys>();
    let speed = journeys.records.get(&id).map_or(UNSEEN_WALK_SPEED, |kept| kept.speed);
    let record = JourneyRecord {
        room: journey.room,
        place: journey.place,
        brain: journey.brain,
        arrival_fact: journey.arrival_fact,
        via: journey.via,
        commitment: journey.commitment,
        guides: journey.guides,
        leading: None,
        speed,
        size: journeys.records.get(&id).and_then(|kept| kept.size),
        // A new destination starts a new leg from where the traveler is.
        dormant: None,
    };
    journeys.records.insert(id, record);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_persistence::save_data::DurableSection;

    #[test]
    fn a_saved_journey_without_body_dimensions_can_still_continue() {
        let before = r#"[(traveler:"hen",room:"hill",place:"@nest",brain:"walk",arrival_fact:None,speed:100)]"#;
        let saved = JourneysSection::upgrade(3, before).unwrap();
        assert_eq!(saved[0].size_bits, None);
    }
}
