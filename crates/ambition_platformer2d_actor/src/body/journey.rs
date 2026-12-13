//! A journey: a body sent to a place in a room, which can be another room
//! (`docs/planning/engine/autonomous-character-travel.md`).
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
    pub outcome: JourneyOutcome,
}

impl Journey {
    pub fn to(room: impl Into<String>, place: impl Into<String>, brain: impl Into<String>) -> Self {
        Self { room: room.into(), place: place.into(), brain: brain.into(), arrival_fact: None, outcome: JourneyOutcome::Pending }
    }

    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let outcome = match self.outcome {
            JourneyOutcome::Pending => 0,
            JourneyOutcome::Arrived => 1,
            JourneyOutcome::Refused(why) => 2 + why as u64,
        };
        let named = ae::snapshot::checksum_bytes(
            format!("{}/{}/{}/{:?}", self.room, self.place, self.brain, self.arrival_fact).as_bytes(),
        );
        ae::navigation::mix(named ^ outcome.rotate_left(48))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JourneyOutcome {
    Pending,
    /// The body stands at the place.
    Arrived,
    Refused(JourneyRefusal),
}

/// Why a journey ended short of its place. The body stays where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JourneyRefusal {
    /// No route of rooms leads to the room, or the room has no such place,
    /// or no surface the body can use leads to the zone or the place.
    NoRoute = 0,
    /// The body could not complete a leg after its retries.
    ExecutionFailed = 1,
    /// The body does not fit where a zone puts it.
    NoRoomToArrive = 2,
    /// Something goes with the body that a room nobody holds cannot keep.
    CannotLeaveWhole = 3,
    /// The body is down: a journey does not carry a body that cannot walk.
    Incapacitated = 4,
}

impl JourneyRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRoute => "no_route",
            Self::ExecutionFailed => "execution_failed",
            Self::NoRoomToArrive => "no_room_to_arrive",
            Self::CannotLeaveWhole => "cannot_leave_whole",
            Self::Incapacitated => "incapacitated",
        }
    }
}

/// A journey that is under way, kept for its traveler while the body lives
/// and when it is not live. The dormant truth of a journey.
#[derive(Clone, Debug, PartialEq)]
pub struct JourneyRecord {
    pub room: String,
    pub place: String,
    pub brain: String,
    pub arrival_fact: Option<String>,
    /// The traveler's damage meter and health pool, put back when a room
    /// builds it again. `health` is `i32::MAX` for a traveler never seen
    /// live (it comes back whole).
    pub damage_taken: i32,
    pub health: i32,
    /// The traveler's top walking speed (px/s), for the dormant estimate.
    pub speed: f32,
    /// The leg the traveler walks while it is not live, if it is not.
    pub dormant: Option<DormantLeg>,
}

/// A leg walked while no room of it is live: the room the traveler's row
/// names, the ticks walked on it so far, and whether the row was moved to the room's far
/// anchor (beside the exit) at half the leg.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DormantLeg {
    pub room: String,
    /// Ticks walked on this leg. Only a tick the gameplay runs counts: a
    /// conversation stops a dormant walk as it stops a live one.
    pub walked: u64,
    pub far: bool,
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
            bytes.extend(record.damage_taken.to_le_bytes());
            bytes.extend(record.health.to_le_bytes());
            bytes.extend(record.speed.to_bits().to_le_bytes());
            if let Some(leg) = &record.dormant {
                ae::snapshot::put_str(&mut bytes, &leg.room);
                bytes.extend(leg.walked.to_le_bytes());
                bytes.push(u8::from(leg.far));
            }
        }
        ae::snapshot::checksum_bytes(&bytes)
    }
}

/// The point of `zone` in `room` nearest `here`: a body going through a zone
/// needs only to touch it, and an edge zone's middle is a strip no body
/// stands in.
pub fn zone_point(room: &ambition_platformer2d_world::rooms::RoomSpec, zone: &str, here: ae::Vec2) -> Option<ae::Vec2> {
    let zone = room.loading_zones.iter().find(|candidate| candidate.id == zone)?;
    Some(here.clamp(zone.aabb.min, zone.aabb.max))
}

/// Give each live traveler its next leg, and end the journeys that ended:
/// arrived when the body stands at the place in its room, refused when a leg
/// cannot be walked or crossed, or when the body is down.
#[allow(clippy::type_complexity)]
pub fn drive_journeys(
    mut commands: Commands,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
    mut bodies: Query<(
        Entity,
        &mut Journey,
        &ae::BodyKinematics,
        &ambition_characters::actor::BodyHealth,
        Option<&Visit>,
        Option<&Leaving>,
    )>,
) {
    let Some(specs) = specs else { return };
    let rooms = specs.rooms();
    for (body, mut journey, kinematics, health, visit, leaving) in &mut bodies {
        if journey.outcome != JourneyOutcome::Pending {
            continue;
        }
        let refuse = |journey: &mut Journey, commands: &mut Commands, why: JourneyRefusal| {
            journey.outcome = JourneyOutcome::Refused(why);
            commands.entity(body).remove::<(Visit, Leaving)>();
        };
        if !health.alive() {
            refuse(&mut journey, &mut commands, JourneyRefusal::Incapacitated);
            continue;
        }
        if let Some(why) = leaving.and_then(|leaving| leaving.refused) {
            let why = match why {
                LeaveRefusal::NoRoomToArrive => JourneyRefusal::NoRoomToArrive,
                LeaveRefusal::CannotLeaveWhole => JourneyRefusal::CannotLeaveWhole,
            };
            refuse(&mut journey, &mut commands, why);
            continue;
        }
        match visit.map(|visit| visit.outcome) {
            Some(VisitOutcome::NoRoute) => {
                refuse(&mut journey, &mut commands, JourneyRefusal::NoRoute);
                continue;
            }
            Some(VisitOutcome::ExecutionFailed) => {
                refuse(&mut journey, &mut commands, JourneyRefusal::ExecutionFailed);
                continue;
            }
            _ => {}
        }
        let Some(room) = specs.live().of(body) else { continue };
        let Some(here) = specs.definition_in(room) else { continue };
        let here_spec = rooms.spec(here);
        if here.id() == journey.room {
            // The last leg: to the place, in this room.
            let Some(place) = super::life::place_named(here_spec, &journey.place, kinematics.pos) else {
                refuse(&mut journey, &mut commands, JourneyRefusal::NoRoute);
                continue;
            };
            match visit {
                Some(visit) if leaving.is_none() && visit.place == place => {
                    if visit.outcome == VisitOutcome::Arrived {
                        journey.outcome = JourneyOutcome::Arrived;
                        commands.entity(body).remove::<Visit>();
                        if let (Some(fact), Some(save)) = (journey.arrival_fact.as_ref(), save.as_mut()) {
                            save.data_mut().set_flag(fact, true);
                        }
                    }
                }
                _ => {
                    commands.entity(body).remove::<Leaving>().insert(Visit::owned(place, VisitOwner::Direction));
                }
            }
            continue;
        }
        // A leg to the zone where the route to the room starts.
        let Some(to) = rooms.definition_by_id(&journey.room) else {
            refuse(&mut journey, &mut commands, JourneyRefusal::NoRoute);
            continue;
        };
        let route = here.catalog_index().zip(to.catalog_index()).and_then(|(from, to)| rooms.route(from, to));
        let Some(hop) = route.as_ref().and_then(|route| route.first()) else {
            refuse(&mut journey, &mut commands, JourneyRefusal::NoRoute);
            continue;
        };
        if leaving.is_some_and(|leaving| leaving.zone == hop.zone) {
            continue;
        }
        let Some(point) = zone_point(here_spec, &hop.zone, kinematics.pos) else {
            refuse(&mut journey, &mut commands, JourneyRefusal::NoRoute);
            continue;
        };
        commands.entity(body).insert((Visit::owned(point, VisitOwner::Direction), Leaving::through(hop.zone.clone())));
    }
}

/// Keep the record of each live traveler, and drop the record of a journey
/// that ended. A body that left the live rooms keeps its record: its journey
/// goes on there. A direction that takes a journey away drops its record
/// itself ([`end_journey_of`]).
#[allow(clippy::type_complexity)]
pub fn keep_journey_records(
    mut journeys: ResMut<Journeys>,
    travelers: Query<(
        &SimId,
        &Journey,
        &ambition_characters::actor::BodyHealth,
        &ambition_combat::actor_tuning::ActorConfig,
    )>,
) {
    for (sim_id, journey, health, config) in &travelers {
        let id = sim_id;
        if journey.outcome != JourneyOutcome::Pending {
            if journeys.records.contains_key(id) {
                journeys.records.remove(id);
            }
            continue;
        }
        let record = JourneyRecord {
            room: journey.room.clone(),
            place: journey.place.clone(),
            brain: journey.brain.clone(),
            arrival_fact: journey.arrival_fact.clone(),
            damage_taken: health.damage_taken(),
            health: health.current(),
            speed: config.tuning.max_run_speed,
            dormant: None,
        };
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
    let (Some(id), Some(journey), Some(health), Some(config)) = (
        entity.get::<SimId>(),
        entity.get::<Journey>(),
        entity.get::<ambition_characters::actor::BodyHealth>(),
        entity.get::<ambition_combat::actor_tuning::ActorConfig>(),
    ) else {
        return;
    };
    let record = JourneyRecord {
        room: journey.room.clone(),
        place: journey.place.clone(),
        brain: journey.brain.clone(),
        arrival_fact: journey.arrival_fact.clone(),
        damage_taken: health.damage_taken(),
        health: health.current(),
        speed: config.tuning.max_run_speed,
        dormant: None,
    };
    let id = id.clone();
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

/// A body built with a journey under way: give it its journey, its
/// condition and its walking brain back. A room builds it so when the body
/// walks in, when its room comes back, and when a room rebuilds its bodies
/// (a presence condition that changed): a body that loses its components
/// does not lose its journey.
#[allow(clippy::type_complexity)]
pub fn resume_journeys(
    mut commands: Commands,
    mut journeys: ResMut<Journeys>,
    mut bodies: Query<
        (Entity, &SimId, &mut ambition_characters::actor::BodyHealth, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>),
        (Without<Journey>, With<ae::BodyKinematics>),
    >,
    mut brains: bevy::prelude::MessageWriter<super::brain_command::BrainCommand>,
) {
    for (body, sim_id, mut health, room) in &mut bodies {
        let Some(record) = journeys.records.get_mut(sim_id) else { continue };
        record.dormant = None;
        // The pool as it was (a cost, not a new injury: no invulnerability is
        // read and no death is reported), then the meter.
        let lost = health.current() - record.health;
        if lost > 0 {
            health.spend(lost, 1);
        }
        health.set_damage_taken(record.damage_taken);
        let journey = Journey {
            room: record.room.clone(),
            place: record.place.clone(),
            brain: record.brain.clone(),
            arrival_fact: record.arrival_fact.clone(),
            outcome: JourneyOutcome::Pending,
        };
        commands.entity(body).insert(journey);
        commands.queue(super::direction::bind_direction_of(body));
        brains.write(super::brain_command::BrainCommand::use_preset(
            ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(sim_id.clone(), room.map(|room| room.0)),
            record.brain.clone(),
        ));
    }
}

/// The journeys under way, in the durable save: a session started from the
/// save walks them on. Each row is a [`JourneyRecord`] without its clock. The
/// traveler's row in the authored occurrences (its own durable section) says
/// where it is.
pub struct JourneysSection;

/// One journey as the save keeps it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedJourney {
    /// The traveler's occurrence id.
    pub traveler: String,
    pub room: String,
    pub place: String,
    pub brain: String,
    pub arrival_fact: Option<String>,
    pub damage_taken: i32,
    pub health: i32,
    /// The top walking speed, in whole px/s.
    pub speed: u32,
    /// The room of the dormant leg, if the traveler was not live, and whether
    /// its row was at the room's far anchor.
    pub dormant_room: Option<String>,
    pub far: bool,
}
ambition_persistence::canonical_encoding!(SavedJourney {
    traveler,
    room,
    place,
    brain,
    arrival_fact,
    damage_taken,
    health,
    speed,
    dormant_room,
    far
});

impl ambition_persistence::save_data::DurableSection for JourneysSection {
    const KEY: &'static str = "actor.journeys";
    type Value = Vec<SavedJourney>;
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
            damage_taken: record.damage_taken,
            health: record.health,
            speed: record.speed.max(0.0).round() as u32,
            dormant_room: record.dormant.as_ref().map(|leg| leg.room.clone()),
            far: record.dormant.as_ref().is_some_and(|leg| leg.far),
        })
        .collect()
}

/// The journeys to keep in the save, when they differ from what it keeps.
/// A dormant leg's clock is not kept, so the ticks of a walk write nothing.
/// (sim, the durable mirror of [`JourneysSection`])
pub fn mirror_journeys(
    bevy::prelude::In(saved): bevy::prelude::In<Option<Vec<SavedJourney>>>,
    journeys: bevy::prelude::Res<Journeys>,
) -> Option<Vec<SavedJourney>> {
    if saved.is_none() && journeys.records.is_empty() {
        return None;
    }
    let now = saved_journeys(&journeys);
    (saved.as_ref() != Some(&now)).then_some(now)
}

/// Put the saved journeys back on the tick the loaded save is applied. Each
/// one is dormant, with its leg walked again from its start: a room that builds the
/// traveler gives it its journey back ([`resume_journeys`]), and a traveler
/// that is not live walks its leg again from its row, never sooner than the
/// estimate. (sim, the durable restore of [`JourneysSection`])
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
                damage_taken: row.damage_taken,
                health: row.health,
                speed: row.speed as f32,
                dormant: Some(DormantLeg { room: row.dormant_room.unwrap_or_default(), walked: 0, far: row.far }),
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
    super::life::place_named(room, place, here)
}

/// The canonical occurrence of `character`: its one placement, in every
/// room of the session, that is present now (no `present_when`, or one that
/// holds). A traveling character is authored once; a condition only says
/// when it is in the world at all (an Alice who has gone through the gate is
/// not). A gallery's exhibit (`RoomMetadata::gallery`, the Hall of
/// Characters) is not an occurrence of the story, and only a placement with a
/// route of rooms to `destination` is one.
/// Returns the occurrence id, the id of the room that authors it, and the
/// feet point of its record.
pub fn canonical_occurrence(
    world: &mut bevy::prelude::World,
    character: &str,
    destination: &str,
) -> Result<(SimId, String, ae::Vec2), String> {
    use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>().map(|save| save.data().clone());
    let flag_set = |name: &str| save.as_ref().is_some_and(|save| save.flag(name));
    let rooms = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_world::rooms::RoomSet,
    >(world)
    .ok_or("no room set")?;
    let to = rooms.room_index_by_id(destination).ok_or_else(|| format!("no room `{destination}`"))?;
    let found: Vec<(SimId, String, ae::Vec2)> = rooms
        .rooms()
        .iter()
        .enumerate()
        .filter(|(_, room)| !room.metadata.gallery)
        .filter(|(from, _)| *from == to || rooms.route(*from, to).is_some())
        .flat_map(|(_, room)| {
            room.placements
                .iter()
                .filter(|record| record.is_present(&flag_set))
                .filter(|record| matches!(&record.schema, PlacementSchema::Interactable(spec)
                    if matches!(&spec.kind, InteractionKindSpec::Npc { character_id: Some(id), .. } if id == character)))
                .filter_map(|record| {
                    let at = place_feet(room, record.id.as_str(), ae::Vec2::ZERO)?;
                    Some((SimId::placement(record.id.as_str()), room.id.clone(), at))
                })
        })
        .collect();
    match found.len() {
        1 => Ok(found.into_iter().next().expect("one")),
        0 => Err(format!("`{character}` has no placement that is present now")),
        many => Err(format!(
            "`{character}` has {many} placements that are present now, in {:?}: no one of them travels",
            found.iter().map(|(_, room, _)| room.as_str()).collect::<Vec<_>>()
        )),
    }
}

/// Send the authored occurrence `id` (a placement authored in `home` at
/// `at`) to `place` in `room`
/// while no room of it is live: its journey starts dormant from its row,
/// which is its home record's point if it never moved. A request for a
/// traveler already under way replaces its destination and keeps its leg.
pub fn send_unseen(
    world: &mut bevy::prelude::World,
    (id, home, at): (SimId, String, ae::Vec2),
    room: &str,
    place: &str,
    brain: &str,
    arrival_fact: Option<String>,
) -> Result<(), String> {
    let key = id.as_str().to_owned();
    let mut occurrences = world
        .get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>()
        .ok_or("no authored occurrences are kept")?;
    match occurrences.whereabouts(&id) {
        None => {
            if !occurrences.admit_crossing(id.clone(), &home, at) {
                return Err(format!("`{key}` has no row its walk can start from"));
            }
        }
        Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::Placed { .. }) => {}
        Some(row) => return Err(format!("`{key}` cannot walk from where it is: {row:?}")),
    }
    let mut journeys = world.resource_mut::<Journeys>();
    let kept = journeys.records.get(&id).cloned();
    let record = JourneyRecord {
        room: room.to_owned(),
        place: place.to_owned(),
        brain: brain.to_owned(),
        arrival_fact,
        damage_taken: kept.as_ref().map_or(0, |kept| kept.damage_taken),
        health: kept.as_ref().map_or(i32::MAX, |kept| kept.health),
        speed: kept.as_ref().map_or(UNSEEN_WALK_SPEED, |kept| kept.speed),
        // A new leg starts from the row on the next dormant step.
        dormant: Some(kept.and_then(|kept| kept.dormant).unwrap_or(DormantLeg { room: String::new(), walked: 0, far: false })),
    };
    journeys.records.insert(id, record);
    Ok(())
}
