//! The dormant half of a journey (`ambition_platformer2d_actor::body::journey`,
//! `docs/planning/engine/autonomous-character-travel.md`).
//!
//! A traveler whose room is not live walks its legs in simulation time. Its
//! `Placed` row names the room it is in. A leg there lasts the walk from the
//! row's point to the zone where the next hop starts (or to the place, in
//! the destination room) at the traveler's top walking speed, times
//! [`DORMANT_SLACK`], plus [`DORMANT_PAUSE_S`]. At half the leg the row moves
//! to the room's far anchor, the arrival point of the way back, which stands
//! beside the exit. At the end the row moves to the next room's arrival point;
//! when that room is live the traveler is built there and walks on. In the
//! destination room the row ends at the place, the arrival fact is written,
//! and the journey is done.
//!
//! What this does not do: it does not simulate fights, falls or jumps. A
//! route the room graph has and the body cannot walk is found only when the
//! body is live there. A traveler that was down when it left does not move
//! (a journey refuses a body that is down while it is live).

use bevy::prelude::*;

use ambition_platformer2d_actor::body::journey::{zone_point, DormantLeg, JourneyRecord, Journeys};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{
    AuthoredOccurrences, LiveRoomInstance, OccurrenceWhereabouts, RoomInstanceRoot,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// A dormant leg takes this many times the straight walk: a body climbs,
/// waits and turns on the way.
pub const DORMANT_SLACK: f32 = 1.5;
/// And this long more, for each room: a door, a look round.
pub const DORMANT_PAUSE_S: f32 = 2.0;
/// The slowest walk a dormant estimate uses (px/s), for a body with no speed.
const SLOWEST_WALK: f32 = 60.0;

/// What one dormant traveler does this tick.
enum Step {
    /// Its row moves here, in its room or the next.
    Row { room: String, at: ae::Vec2, leg: Option<DormantLeg> },
    /// It walks into a live room: built there at `at`.
    Enter { into: LiveRoomInstance, room: String, at: ae::Vec2 },
    /// It stands at the place: its journey is done.
    Arrive { room: String, at: ae::Vec2, fact: Option<String> },
    /// It walks on in its leg: one more tick.
    Walk,
    /// Its row says it is no longer anywhere it can walk from.
    Drop,
}

/// Advance each journey whose traveler is not live.
pub fn advance_dormant_journeys(world: &mut World) {
    let steps = {
        let mut state: bevy::ecs::system::SystemState<(
            Res<Journeys>,
            Option<Res<AuthoredOccurrences>>,
            ambition_platformer2d_world::rooms::LiveRoomSpecs,
            Option<Res<ambition_time::SimStepPeriod>>,
            Query<&SimId, With<ae::BodyKinematics>>,
        )> = bevy::ecs::system::SystemState::new(world);
        let Ok((journeys, occurrences, specs, period, live_bodies)) = state.get(world) else {
            return;
        };
        let Some(occurrences) = occurrences else { return };
        let seconds_per_tick = period.map_or(1.0 / 60.0, |period| period.0);
        let live: std::collections::BTreeSet<&SimId> = live_bodies.iter().collect();
        let mut steps = Vec::new();
        for (id, record) in &journeys.records {
            if live.contains(id) {
                continue;
            }
            let sim_id = id.clone();
            let step = match occurrences.whereabouts(&sim_id) {
                Some(OccurrenceWhereabouts::Placed { room, at }) => {
                    dormant_step(&specs, record, room, *at, seconds_per_tick)
                }
                // Carried, gone for good, or never moved: no walk goes on.
                _ => Some(Step::Drop),
            };
            if let Some(step) = step {
                steps.push((sim_id, step));
            }
        }
        steps
    };
    for (sim_id, step) in steps {
        apply(world, &sim_id, step);
    }
}

/// The step of one dormant traveler whose row is `room`, `at`.
fn dormant_step(
    specs: &ambition_platformer2d_world::rooms::LiveRoomSpecs,
    record: &JourneyRecord,
    room: &str,
    at: ae::Vec2,
    seconds_per_tick: f32,
) -> Option<Step> {
    let rooms = specs.rooms();
    let here = rooms.definition_by_id(room)?;
    // A room that is live builds the body itself (the outlook reinstates
    // it); a row moved into a live room was built by `Enter`.
    if specs.live_rooms().any(|(_, definition)| *definition == here) {
        return None;
    }
    // A new leg starts when the row names a room the leg does not.
    let leg = match &record.dormant {
        Some(leg) if leg.room == room => leg.clone(),
        _ => return Some(Step::Row { room: room.to_owned(), at, leg: Some(DormantLeg { room: room.to_owned(), walked: 0, far: false }) }),
    };
    let spec = here.spec();
    let arrives_here = room == record.room;
    // Where this leg ends, and the hop it crosses after.
    let (end, hop) = if arrives_here {
        (ambition_platformer2d_actor::body::journey::place_feet(spec, &record.place, at)?, None)
    } else {
        let to = rooms.definition_by_id(&record.room)?;
        let route = rooms.route(here.catalog_index()?, to.catalog_index()?)?;
        let hop = route.first()?.clone();
        (zone_point(spec, &hop.zone, at)?, Some(hop))
    };
    let walk = (end - at).abs();
    let seconds = (walk.x + walk.y) * DORMANT_SLACK / record.speed.max(SLOWEST_WALK) + DORMANT_PAUSE_S;
    let elapsed = leg.walked as f32 * seconds_per_tick;
    if elapsed < seconds {
        if leg.far || arrives_here || elapsed < seconds * 0.5 {
            return Some(Step::Walk);
        }
        // Half way: beside the exit, at the arrival point of the way back.
        let hop = hop?;
        let next = rooms.transition_through(&here, &hop.zone)?;
        let back = next
            .target
            .spec()
            .loading_zones
            .iter()
            .filter_map(|zone| rooms.transition_through(&next.target, &zone.id))
            .find(|transition| transition.target == here)?;
        let far = ae::Vec2::new(back.arrival.x, ambition_platformer2d_world::rooms::arrival_feet(back.arrival));
        return Some(Step::Row { room: room.to_owned(), at: far, leg: Some(DormantLeg { far: true, walked: leg.walked + 1, ..leg }) });
    }
    if arrives_here {
        return Some(Step::Arrive { room: room.to_owned(), at: end, fact: record.arrival_fact.clone() });
    }
    let hop = hop?;
    let next = rooms.transition_through(&here, &hop.zone)?;
    let into_id = next.target.id().to_owned();
    let feet = ae::Vec2::new(next.arrival.x, ambition_platformer2d_world::rooms::arrival_feet(next.arrival));
    let live_into: Vec<LiveRoomInstance> = specs
        .live_rooms()
        .filter(|(_, definition)| **definition == next.target)
        .map(|(live, _)| live)
        .collect();
    Some(match live_into.as_slice() {
        [] => Step::Row { room: into_id.clone(), at: feet, leg: Some(DormantLeg { room: into_id, walked: 0, far: false }) },
        [into] => Step::Enter { into: *into, room: into_id, at: feet },
        // Several live instances: no one of them is the room; it waits.
        _ => return None,
    })
}

fn apply(world: &mut World, sim_id: &SimId, step: Step) {
    let id = sim_id.clone();
    match step {
        Step::Walk => {
            if let Some(leg) = world.resource_mut::<Journeys>().records.get_mut(&id).and_then(|record| record.dormant.as_mut()) {
                leg.walked += 1;
            }
        }
        Step::Drop => {
            world.resource_mut::<Journeys>().records.remove(&id);
        }
        Step::Row { room, at, leg } => {
            if let Some(mut occurrences) = world.get_resource_mut::<AuthoredOccurrences>() {
                let _ = occurrences.admit_crossing(sim_id.clone(), &room, at);
            }
            if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                record.dormant = leg;
            }
        }
        Step::Arrive { room, at, fact } => {
            if let Some(mut occurrences) = world.get_resource_mut::<AuthoredOccurrences>() {
                let _ = occurrences.admit_crossing(sim_id.clone(), &room, at);
            }
            world.resource_mut::<Journeys>().records.remove(&id);
            if let (Some(fact), Some(mut save)) = (fact, world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>()) {
                save.data_mut().set_flag(&fact, true);
            }
        }
        Step::Enter { into, room, at } => {
            if let Some(mut occurrences) = world.get_resource_mut::<AuthoredOccurrences>() {
                let _ = occurrences.admit_crossing(sim_id.clone(), &room, at);
            }
            if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                record.dormant = Some(DormantLeg { room: room.clone(), walked: 0, far: false });
            }
            if let Err(why) = build_traveler(world, sim_id, into, at) {
                warn!("journey of `{}`: it could not walk into live room `{room}`: {why}", id.as_str());
                world.resource_mut::<Journeys>().records.remove(&id);
            }
        }
    }
}

/// Build the traveler `sim_id` (an authored placement) in live room `into`
/// with its feet at `at`, from its home room's record, through one runtime
/// commit, as a placement that arrives is built (`live_presence`).
fn build_traveler(world: &mut World, sim_id: &SimId, into: LiveRoomInstance, at: ae::Vec2) -> Result<(), String> {
    // The home room: the one whose record authors the traveler.
    let (spec, record) = {
        let mut state: bevy::ecs::system::SystemState<ambition_platformer2d_world::rooms::LiveRoomSpecs> =
            bevy::ecs::system::SystemState::new(world);
        let specs = state.get(world).map_err(|error| error.to_string())?;
        specs
            .rooms()
            .rooms()
            .iter()
            .find_map(|spec| {
                let record = spec.placements.iter().find(|record| SimId::placement(&record.id.0) == *sim_id)?;
                Some((spec.clone(), record.clone()))
            })
            .ok_or("no room authors the traveler")?
    };
    let root = {
        let mut roots = world.query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>();
        roots.iter(world).find(|(_, room)| **room == into).map(|(root, _)| root).ok_or("the room has no root")?
    };
    let paths = ambition_platformer2d_world::rooms::kinematic_path_lookup(&spec.kinematic_paths);
    let cast = world
        .get_resource::<ambition_characters::session_cast::ActiveSessionCast>()
        .and_then(|cast| cast.cast())
        .cloned();
    let registry = world
        .get_resource::<ambition_platformer2d_construction::placements::PlacementLoweringRegistry>()
        .ok_or("the placement capability is not installed")?;
    let plan = registry.plan_room(&spec.id, &paths, &[record]).map_err(|error| error.to_string())?;
    let mut rows = ambition_platformer2d_construction::placement_requests(&plan, &spec, &paths, cast.as_ref());
    for row in &mut rows {
        ambition_platformer2d_construction::relocate_request(row, at);
    }
    if rows.is_empty() {
        return Err("the placement lowered to nothing".into());
    }
    let context = ambition_platformer2d_construction::runtime::RuntimeConstruction::prepare(world, root, 1)?;
    let states: std::collections::BTreeMap<SimId, &()> = std::collections::BTreeMap::new();
    context.commit(world, rows, &std::collections::BTreeMap::new(), &states, |_, _| {})?;
    Ok(())
}

/// Dormant journeys walk on in simulation time.
pub struct JourneyDormancyPlugin;

impl Plugin for JourneyDormancyPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, SimScheduleExt as _};
        let sim = app.sim_schedule();
        // Gated as the live half is: a conversation or a pause stops every
        // journey, live or not. After the live half has kept the records, so
        // a body that left the live rooms this tick walks on from its row.
        app.add_systems(
            sim,
            advance_dormant_journeys
                .run_if(|journeys: Option<Res<Journeys>>| journeys.is_some_and(|journeys| !journeys.records.is_empty()))
                .in_set(GameplayGated)
                .after(ambition_platformer2d_actor::body::journey::keep_journey_records),
        );
    }
}
