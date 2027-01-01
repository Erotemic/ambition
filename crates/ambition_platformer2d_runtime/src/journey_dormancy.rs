//! The dormant half of a journey (`ambition_platformer2d_actor::body::journey`,
//! `docs/systems/character-journeys.md`).
//!
//! A traveler with no live body walks its legs in simulation time, at a
//! cost that does not depend on the size of the world: no physics, no
//! navigation graph, one route search when a leg starts.
//!
//! - **Where it is** is its occurrence's whereabouts (`whereabouts_of`): its
//!   `Placed` row, or, with no row, where its record puts it. No row is
//!   written for that: absence keeps its meaning.
//! - **A leg** is fixed when it starts: the room the traveler is in, the hop
//!   the room route takes out of it (or the place, in the destination room),
//!   the points it goes between, and the estimate. A clear, level path
//!   uses walking pace. Other paths add time for detours.
//!   The occurrence samples the leg at regular intervals. An intermediate
//!   sample inside terrain must stay on the accessible side of that terrain.
//! - **A crossing** at the end of a leg is admitted as a live body's is: a
//!   locked zone or an off portal keeps it (`CrossingAdmission`), and it
//!   waits there and tries again. A connection is not a crossing.
//! - **Into a live room**, the traveler is built there first (the one road a
//!   placement arrives by, `live_presence::materialize`); its row moves only
//!   when the body stands. A build that fails leaves the row and the journey
//!   as they were, and the traveler tries again.
//! - **The arrival** writes its row at the place and the arrival fact, and
//!   the journey ends.
//!
//! What this does not model: fights, falls, jumps, and the solids inside a
//! room (a closed gate in a room, a gap the body cannot jump). A route the
//! room graph has and the body cannot walk is found when the body is live
//! there, where its legs fail and its journey waits (`Journey::setbacks`).
//! A traveler that was down does not walk (a journey refuses a body that is
//! down while it is live). Nothing advances while a room replays alone: the
//! other rooms are hidden then, not gone.

use bevy::prelude::*;

use ambition_platformer2d_actor::body::journey::{
    place_feet, whereabouts_of, zone_point, DormantLeg, DormantWait, JourneyRecord, Journeys, Whereabouts,
    DORMANT_POSITION_TICKS,
};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{AuthoredOccurrences, LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// A dormant leg takes this many times the straight walk: a body climbs,
/// waits and turns on the way.
pub const DORMANT_SLACK: f32 = 1.5;
/// A traveler that crosses into a dormant room pauses at the door.
pub const DORMANT_PAUSE_S: f32 = 2.0;
/// The slowest walk a dormant estimate uses (px/s), for a body with no speed.
const SLOWEST_WALK: f32 = 60.0;
/// Ticks between tries at the end of a leg that waits (1 s at 60 Hz).
const RETRY_TICKS: u64 = 60;

/// How many ticks of its leg a dormant traveler walks in one gameplay tick:
/// 1 in play. A test that waits for an unseen traveler sets more, so the
/// wait costs fewer frames; the order of rooms, the rows and the
/// admissions are the same, only the legs are shorter. Read when a leg
/// starts, so a leg under way keeps its length. Not a rule of the game,
/// not saved and not rolled back: leave it at 1 outside tests.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DormantJourneyPace(pub u32);

impl Default for DormantJourneyPace {
    fn default() -> Self {
        Self(1)
    }
}

/// What one dormant traveler does this tick.
enum Step {
    /// The destination anchor moved to a different room.
    Rebind(String),
    /// A new leg starts from where the traveler is.
    Begin(DormantLeg),
    /// Advance the leg and sample its position when due.
    Walk { next: u64, row: Option<(String, ae::Vec2)> },
    /// It crosses into a room that is not live: its row moves there.
    Cross { room: String, at: ae::Vec2 },
    /// It walks into a live room: built there at `at`, then its row moves.
    Enter { into: LiveRoomInstance, room: String, at: ae::Vec2 },
    /// It stands at the place: its journey is done.
    Arrive { room: String, at: ae::Vec2, fact: Option<String> },
    /// The end of the leg waits for `why`.
    Wait(DormantWait),
    /// Its journey ends short (no route, or the occurrence is gone).
    End(&'static str),
}

/// Only the authored graph determines the number of rooms to the destination.
/// Admission still checks each exit when the traveler crosses it.
#[derive(Default)]
pub struct RoadLengths {
    catalog: Option<ambition_platformer2d_world::rooms::SharedRooms>,
    hops: std::collections::BTreeMap<(usize, usize), Option<usize>>,
}

impl RoadLengths {
    fn between(&mut self, rooms: &ambition_platformer2d_world::rooms::RoomSet, from: &str, to: &str) -> Option<usize> {
        if from == to { return Some(0); }
        if self.catalog.as_ref().is_none_or(|list| !list.is_the_list_of(rooms.rooms())) {
            self.catalog = Some(rooms.rooms().clone());
            self.hops.clear();
        }
        let pair = (rooms.room_index_by_id(from)?, rooms.room_index_by_id(to)?);
        *self.hops.entry(pair).or_insert_with(|| rooms.route(pair.0, pair.1).map(|path| path.len()))
    }
}

/// What the step of a dormant journey reads.
type DormantReads<'w, 's> = (
    Res<'w, Journeys>,
    Option<Res<'w, AuthoredOccurrences>>,
    ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>,
    ambition_platformer2d_world::rooms::JourneyRouting<'w>,
    Option<Res<'w, ambition_time::SimStepPeriod>>,
    Query<'w, 's, (Entity, &'static SimId), With<ae::BodyKinematics>>,
    Local<'s, RoadLengths>,
);

/// Advance each journey whose traveler is not live. The reads are kept
/// between ticks: a new `SystemState` matches every archetype again.
pub fn advance_dormant_journeys(world: &mut World, state: &mut bevy::ecs::system::SystemState<DormantReads<'static, 'static>>) {
    for (sim_id, step) in dormant_steps(world, state, &|_| true) {
        apply(world, &sim_id, step);
    }
}

/// The most steps one traveler takes in a jump of the clock: a leg is four.
const JUMP_STEPS: usize = 400;

/// The clock jumped over `seconds` (a rest, a story's night). Each traveler
/// that nobody sees walks for that time, and one who has the time arrives. Then
/// the plan of `last_hour`, the last hour that was skipped, sends the residents
/// out, and they arrive too: a person who was at work when Scout lay down is at
/// home when Scout gets up. An expedition keeps its own deadlines.
///
/// While a room replays alone, the other rooms are hidden and not gone, so
/// nobody travels.
pub(crate) fn travel_through_a_jump(world: &mut World, seconds: f32, last_hour: ambition_time::DayClock) {
    if world.contains_resource::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>()
        || !world.contains_resource::<Journeys>()
    {
        return;
    }
    let mut state = bevy::ecs::system::SystemState::<DormantReads<'static, 'static>>::new(world);
    walk_unseen_for(world, &mut state, seconds);
    let Some(now) = world.get_resource::<ambition_time::DayClock>().copied() else { return };
    world.insert_resource(last_hour);
    ambition_npc_lives::life::start_dormant_lives(world);
    world.insert_resource(now);
    walk_unseen_for(world, &mut state, seconds);
}

fn walk_unseen_for(world: &mut World, state: &mut bevy::ecs::system::SystemState<DormantReads<'static, 'static>>, seconds: f32) {
    let Some(journeys) = world.get_resource::<Journeys>() else { return };
    let period = world.get_resource::<ambition_time::SimStepPeriod>().map_or(1.0 / 60.0, |period| period.0).max(1e-6);
    let pace = world.get_resource::<DormantJourneyPace>().map_or(1, |pace| pace.0.max(1));
    let ticks = (seconds / period / pace as f32) as u64;
    let party = ambition_npc_lives::expedition::travelers(world);
    let mut left: std::collections::BTreeMap<SimId, u64> = journeys.records.iter()
        .filter(|(id, record)| !party.contains(*id)
            && ambition_platformer2d_actor::body::follow::followed(&record.place).is_none())
        .map(|(id, _)| (id.clone(), ticks))
        .collect();
    for _ in 0..JUMP_STEPS {
        let mut steps = dormant_steps(world, state, &|id| left.contains_key(id));
        if steps.is_empty() {
            return;
        }
        for (id, step) in &mut steps {
            match step {
                Step::Walk { next, row } => {
                    let leg = world.resource::<Journeys>().records.get(id).and_then(|record| record.dormant.as_ref());
                    let (Some(leg), Some(time)) = (leg.filter(|leg| !leg.done()), left.get_mut(id)) else {
                        left.remove(id);
                        continue;
                    };
                    let walked = (leg.ticks - leg.walked).min(*time);
                    *time -= walked;
                    *next = leg.walked + walked;
                    *row = (*next == leg.ticks).then(|| (leg.room.clone(), leg.to)).or_else(|| row.take());
                    if *next < leg.ticks {
                        left.remove(id);
                    }
                }
                // A shut way stays shut, and a live body walks for itself.
                Step::Wait(_) | Step::Enter { .. } | Step::Arrive { .. } | Step::End(_) => {
                    left.remove(id);
                }
                Step::Rebind(_) | Step::Begin(_) | Step::Cross { .. } => {}
            }
        }
        for (id, step) in steps {
            apply(world, &id, step);
        }
    }
}

/// The next step of each traveler that no live body carries, for those that
/// `moves` names.
fn dormant_steps(
    world: &mut World,
    state: &mut bevy::ecs::system::SystemState<DormantReads<'static, 'static>>,
    moves: &dyn Fn(&SimId) -> bool,
) -> Vec<(SimId, Step)> {
    if world.get_resource::<Journeys>().is_none_or(|journeys| journeys.records.is_empty()) {
        return Vec::new();
    }
    {
        let Ok((journeys, occurrences, specs, routing, period, live_bodies, mut lengths)) = state.get(world) else {
            return Vec::new();
        };
        let Some(occurrences) = occurrences else { return Vec::new() };
        // A pinned destination will create its travelers at the selected
        // positions. Keep their legs there until publication or withdrawal.
        // Other rooms continue to run, including during peer preparation.
        use ambition_platformer2d_session::{lifecycle_commit::PendingLifecycleCommit, room_preparation::CapturedRoomPreparation};
        use ambition_platformer2d_shared_tangle::lifecycle::session_world_component;
        let pinned = world.get_resource::<PendingLifecycleCommit>()
            .and_then(PendingLifecycleCommit::peek)
            .and_then(|operation| session_world_component::<CapturedRoomPreparation>(world)?.for_operation(operation))
            .map(|preparation| preparation.admission().kind.target_room());
        let pace = world.get_resource::<DormantJourneyPace>().map_or(1, |pace| pace.0.max(1));
        let seconds_per_tick = period.map_or(1.0 / 60.0, |period| period.0) * pace as f32;
        let live: std::collections::BTreeSet<&SimId> = live_bodies.iter().map(|(_, id)| id)
            .filter(|id| journeys.records.contains_key(*id)).collect();
        // Where each live body is: a follow's leader (`body/follow.rs`).
        let leader_room = |leader: &str| {
            live_bodies
                .iter()
                .find(|(_, id)| id.as_str() == leader)
                .and_then(|(body, _)| specs.live().of(body))
                .and_then(|room| specs.definition_in(room))
                .map(|room| room.id().to_owned())
        };
        let samples = states_positions(world.get_resource::<ambition_time::SimTick>());
        let mut steps = Vec::new();
        for (id, record) in &journeys.records {
            if live.contains(id) || !moves(id) {
                continue;
            }
            let follow = ambition_platformer2d_actor::body::follow::followed(&record.place)
                .and_then(leader_room)
                .filter(|room| *room != record.room)
                .map(Step::Rebind);
            let step = if let Some(change) = follow.or_else(|| rebind(specs.rooms(), record)) {
                Some(change)
            } else { match whereabouts_of(&occurrences, specs.rooms(), id) {
                Whereabouts::At { room, .. } if pinned == Some(room.as_str()) => None,
                Whereabouts::At { room, at } => {
                    let party = record.commitment.as_deref()
                        .and_then(|name| ambition_npc_lives::expedition::party_at_door(world, name, id));
                    let leader = ambition_platformer2d_actor::body::follow::followed(&record.place);
                    let company = (party.is_some() || leader.is_some()).then(|| {
                        live_bodies.iter().filter_map(|(body, who)| {
                            if Some(who.as_str()) != leader && !party.is_some_and(|p| p.0.contains(who.as_str())) { return None; }
                            let there = specs.definition_in(specs.live().of(body)?)?;
                            let rooms = specs.rooms();
                            let mut distance = |from: &str| lengths.between(rooms, from, &record.room);
                            let speed = world.get::<ae::movement::MotionModel>(body)?.unboosted_top_speed();
                            Some((distance(there.id())?, who, speed, there.id(), distance(&room)?))
                        }).min_by_key(|(n, who, ..)| (*n, *who))
                    }).flatten().map(|(n, _, speed, destination, remaining)| {
                        let (slot, delay) = party.map_or((0, 0), |(_, slot, delay)| (slot, delay));
                        let final_hop = record.dormant.as_ref().filter(|leg| leg.room == room)
                            .and_then(|leg| leg.hop.as_deref())
                            .and_then(|hop| routing.crossing(specs.rooms(), &specs.rooms().definition_by_id(&room)?, hop))
                            .is_some_and(|next| next.target.id() == destination);
                        Escort { behind: n < remaining || final_hop, speed, final_hop, slot, delay }
                    });
                    let trip = record.commitment.as_deref()
                        .filter(|name| ambition_npc_lives::expedition::unaccompanied(world, name, id));
                    dormant_step(&specs, &routing, record, &room, at, seconds_per_tick, samples, company, trip)
                },
                // Carried: it goes where it is carried, and walks on after.
                Whereabouts::Held => None,
                Whereabouts::Gone => Some(Step::End("the occurrence is gone")),
            }};
            // A new arrival also changes the roster. Leave it at the
            // previous exit so the next step can enter the live room.
            if matches!(&step, Some(Step::Cross { room, .. }) if pinned == Some(room.as_str())) {
                continue;
            }
            if let Some(step) = step {
                steps.push((id.clone(), step));
            }
        }
        steps
    }
}

fn rebind(rooms: &ambition_platformer2d_world::rooms::RoomSet, record: &JourneyRecord) -> Option<Step> {
    let anchor = record.place.strip_prefix('@')?;
    match rooms.anchor_room(anchor) {
        Some(room) if room != record.room => Some(Step::Rebind(room.to_owned())),
        Some(_) => None,
        None => Some(Step::End("the destination anchor is missing or ambiguous")),
    }
}

/// The leg a traveler at `at` in `room` starts now, or why none starts.
fn begin_leg(
    rooms: &ambition_platformer2d_world::rooms::RoomSet,
    routing: &ambition_platformer2d_world::rooms::JourneyRouting,
    record: &JourneyRecord,
    room: &str,
    at: ae::Vec2,
    seconds_per_tick: f32,
) -> Result<DormantLeg, &'static str> {
    let here = rooms.definition_by_id(room).ok_or("its room is not in the room set")?;
    let spec = here.spec();
    let (to, hop) = if room == record.room {
        (place_feet(spec, &record.place, at).ok_or("the room has no such place")?, None)
    } else {
        let hop = routing.next_exit(rooms, &here, &record.room, record.via.as_deref(), at, 0, record.commitment.as_deref())
            .ok_or("no route of rooms leads there")?;
        (zone_point(spec, &hop, at).ok_or("the route's zone is not in the room")?, Some(hop))
    };
    // A completed leg in another room records a door crossing.
    let pause = if record.dormant.as_ref().is_some_and(|leg| leg.room != room) { DORMANT_PAUSE_S } else { 0.0 };
    let speed = record.leading.as_ref()
        .and_then(|lead| lead.pace.map(|pace| pace * lead.stride))
        .unwrap_or(record.speed);
    let seconds = travel_seconds(spec, at, to, speed.max(SLOWEST_WALK)) + pause;
    let ticks = (seconds / seconds_per_tick.max(1e-6)).ceil() as u64;
    Ok(DormantLeg { room: room.to_owned(), hop, from: at, to, ticks, walked: 0, waiting: None })
}

/// Use the full walking pace when one static floor supports the complete
/// path. Stairs, gaps and other paths keep the slower estimate.
fn travel_seconds(room: &ambition_platformer2d_world::rooms::RoomSpec, from: ae::Vec2, to: ae::Vec2, speed: f32) -> f32 {
    let walk = (to - from).abs();
    let left = from.x.min(to.x);
    let right = from.x.max(to.x);
    let floor_y = from.y.max(to.y);
    if walk.y <= 2.0 && room.gravity_zones.is_empty() && room.moving_platforms.is_empty()
        && room.world.blocks.iter().any(|tile| {
            matches!(tile.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay)
                && tile.aabb.min.x <= left && tile.aabb.max.x >= right
                && (tile.aabb.min.y - floor_y).abs() <= 2.0
        })
        && !room.world.blocks.iter().any(|tile| {
            matches!(tile.kind, ae::BlockKind::Solid | ae::BlockKind::Barrier | ae::BlockKind::BlinkWall { .. })
                && tile.aabb.min.x < right && tile.aabb.max.x > left
                && tile.aabb.min.y < floor_y - 2.0 && tile.aabb.max.y > floor_y - 48.0
        })
    {
        return walk.x / speed;
    }
    (walk.x + walk.y) * DORMANT_SLACK / speed
}

/// A straight line between landings can pass through a hill. Never
/// publish that point. Keep clear air and real arrivals unchanged.
/// When the body intersects a step, follow its upper face. If there
/// is no headroom, retain the last placement until the next sample.
fn walking_sample(world: &ae::World, at: ae::Vec2, size: Option<ae::Vec2>) -> Option<ae::Vec2> {
    use ambition_platformer2d_world::rooms::body_fits;
    // A journey can start before its actor first exists. Check at least
    // the feet when there is no measured body yet.
    let size = size.unwrap_or(ae::Vec2::ONE);
    let center = |feet: ae::Vec2| feet - ae::Vec2::Y * (size.y * 0.5);
    if body_fits(world, center(at), size) {
        return Some(at);
    }
    let half = size * 0.5;
    let mut feet = at;
    loop {
        let body = ae::Aabb::new(center(feet), half);
        let top = world.blocks.iter()
            .filter(|block| ae::collision_semantics::is_support_surface(block.kind)
                && block.aabb.min.y < feet.y && block.aabb.max.y >= feet.y
                && block.aabb.max.x > body.min.x && block.aabb.min.x < body.max.x)
            .map(|block| block.aabb.min.y)
            .min_by(f32::total_cmp)?;
        feet.y = top;
        if body_fits(world, center(feet), size) {
            return Some(feet);
        }
    }
}

/// One tick in [`DORMANT_POSITION_TICKS`], the same one for every traveler: a
/// stated position changes the save, and one change costs what many do.
fn states_positions(tick: Option<&ambition_time::SimTick>) -> bool {
    tick.is_none_or(|tick| tick.get() % DORMANT_POSITION_TICKS == 0)
}

/// The step of one dormant traveler that is in `room`, at `at`.
struct Escort {
    behind: bool,
    speed: f32,
    final_hop: bool,
    slot: usize,
    delay: usize,
}

fn dormant_step(
    specs: &ambition_platformer2d_world::rooms::LiveRoomSpecs,
    routing: &ambition_platformer2d_world::rooms::JourneyRouting,
    record: &JourneyRecord,
    room: &str,
    at: ae::Vec2,
    seconds_per_tick: f32,
    // Whether this tick states where the walkers are ([`states_positions`]).
    samples: bool,
    company: Option<Escort>,
    unaccompanied: Option<&str>,
) -> Option<Step> {
    let rooms = specs.rooms();
    let here = rooms.definition_by_id(room)?;
    // A room that is live builds the body itself (the outlook reinstates
    // it), and the body walks on there.
    if specs.live_rooms().any(|(_, definition)| *definition == here) {
        return None;
    }
    if routing.waiting_for_ring(room, record.via.as_deref(), &record.room) {
        return None;
    }
    // A leg starts when there is none, or the traveler is in another room.
    let leg = match &record.dormant {
        Some(leg) if leg.room == room => leg,
        _ => {
            return Some(match begin_leg(rooms, routing, record, room, at, seconds_per_tick) {
                Ok(leg) => Step::Begin(leg),
                Err(why) => Step::End(why),
            });
        }
    };
    if let Some(c) = company {
        if !c.behind {
            let lead = ambition_platformer2d_actor::body::lead::Company::lead_for(c.slot);
            if leg.at().distance(leg.from) >= lead || leg.done() { return None; }
        } else if !leg.done() {
            let distance = leg.from.distance(leg.to);
            // The companion is first through the door. Give the next
            // traveler one slot to follow, then one slot per body.
            const DOOR_TICKS: u64 = 8;
            let seconds = (distance / (1.35 * c.speed).max(SLOWEST_WALK)).min(2.0);
            let ticks = (seconds / seconds_per_tick).ceil() as u64;
            let ticks = if c.final_hop {
                ticks.min(DOOR_TICKS) + DOOR_TICKS * c.delay as u64
            } else {
                ticks
            };
            if ticks < leg.ticks || (c.final_hop && ticks > leg.ticks) {
                let mut faster = leg.clone();
                faster.walked = (leg.walked as f64 * ticks as f64 / leg.ticks as f64) as u64;
                faster.ticks = ticks;
                return Some(Step::Begin(faster));
            }
        }
    }
    if !leg.done() {
        // Catch up only for an expected arrival in a live destination.
        // Keep the saved leg and its progress when a listener comes or goes.
        let expected = record.arrival_fact.is_some()
            && specs.live_rooms().any(|(_, definition)| definition.id() == record.room);
        let next = (leg.walked + if expected { 4 } else { 1 }).min(leg.ticks);
        let row = if next == leg.ticks {
            Some((room.to_owned(), leg.to))
        } else if samples {
            walking_sample(&here.spec().world, leg.at_tick(next), record.size)
                .map(|feet| (room.to_owned(), feet))
        } else {
            None
        };
        return Some(Step::Walk { next, row });
    }
    // At the end of the leg. A waiting end tries again now and then.
    if leg.waiting.is_some() && (leg.walked - leg.ticks) % RETRY_TICKS != 0 {
        return Some(Step::Walk { next: leg.walked + 1, row: None });
    }
    let current_endpoint = match &leg.hop {
        Some(hop) => zone_point(here.spec(), hop, leg.from),
        None => place_feet(here.spec(), &record.place, leg.from),
    };
    if current_endpoint.is_none_or(|point| !point.abs_diff_eq(leg.to, 0.1)) {
        return Some(match begin_leg(rooms, routing, record, room, at, seconds_per_tick) {
            Ok(leg) => Step::Begin(leg),
            Err(why) => Step::End(why),
        });
    }
    let Some(hop) = &leg.hop else {
        return Some(Step::Arrive { room: room.to_owned(), at: leg.to, fact: record.arrival_fact.clone() });
    };
    if !routing.admission.admits_trip(hop, unaccompanied) {
        return Some(Step::Wait(DormantWait::Shut));
    }
    let Some(next) = routing.crossing(rooms, &here, hop) else {
        return Some(Step::End("the route's zone leads nowhere"));
    };
    let into_id = next.target.id().to_owned();
    let feet = ae::Vec2::new(next.arrival.x, ambition_platformer2d_world::rooms::arrival_feet(next.arrival));
    // Lift the arrival point out of a step. A shelf above the feet must
    // not stop a tall traveler from entering through a door.
    let feet = walking_sample(&next.target.spec().world, feet, None).unwrap_or(feet);
    let live_into: Vec<LiveRoomInstance> =
        specs.live_rooms().filter(|(_, definition)| **definition == next.target).map(|(live, _)| live).collect();
    Some(match live_into.as_slice() {
        [] => Step::Cross { room: into_id, at: feet },
        [into] => Step::Enter { into: *into, room: into_id, at: feet },
        _ => Step::Wait(DormantWait::Ambiguous),
    })
}

fn apply(world: &mut World, sim_id: &SimId, step: Step) {
    let id = sim_id.clone();
    match step {
        Step::Rebind(room) => {
            if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                record.room = room;
                record.dormant = None;
            }
        }
        Step::Begin(leg) => {
            if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                record.dormant = Some(leg);
            }
        }
        Step::Walk { next, row } => {
            if let Some(leg) = world.resource_mut::<Journeys>().records.get_mut(&id).and_then(|record| record.dormant.as_mut()) {
                leg.walked = next;
            }
            if let Some((room, at)) = row {
                place(world, sim_id, &room, at);
            }
        }
        Step::Wait(why) => {
            if let Some(leg) = world.resource_mut::<Journeys>().records.get_mut(&id).and_then(|record| record.dormant.as_mut()) {
                leg.walked += 1;
                leg.waiting = Some(why);
            }
        }
        Step::Cross { room, at } => {
            // The next room is also empty. Continue at the usual pace.
            if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                record.leading = None;
            }
            place(world, sim_id, &room, at);
        }
        Step::Enter { into, room, at } => match build_traveler(world, sim_id, into, at) {
            // The body stands there: its row says so, and it walks on live
            // (`resume_journeys` gives it its journey).
            Ok(()) => {
                place(world, sim_id, &room, at);
                if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                    record.dormant = None;
                }
            }
            Err(why) => {
                warn!("journey of `{}`: it waits at the way into live room `{room}`: {why}", id.as_str());
                if let Some(leg) = world.resource_mut::<Journeys>().records.get_mut(&id).and_then(|record| record.dormant.as_mut()) {
                    leg.walked += 1;
                    leg.waiting = Some(DormantWait::NotBuilt);
                }
            }
        },
        Step::Arrive { room, at, fact } => {
            place(world, sim_id, &room, at);
            // A follow never arrives: it waits in the leader's room for the
            // leader, or for the next rebind when the leader moves on.
            let follows = world
                .resource::<Journeys>()
                .records
                .get(&id)
                .is_some_and(|record| ambition_platformer2d_actor::body::follow::followed(&record.place).is_some());
            if follows {
                if let Some(record) = world.resource_mut::<Journeys>().records.get_mut(&id) {
                    record.dormant = None;
                }
                return;
            }
            world.resource_mut::<Journeys>().records.remove(&id);
            if let (Some(fact), Some(mut save)) = (fact, world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>()) {
                save.data_mut().set_flag(&fact, true);
            }
        }
        Step::End(why) => {
            if let Some(record) = world.resource_mut::<Journeys>().records.remove(&id) {
                warn!("journey of `{}` to `{}` in `{}` ends early: {why}", id.as_str(), record.place, record.room);
            }
        }
    }
}

/// Move the traveler's row: the crossing's own evidence of a move
/// (`AuthoredOccurrences::admit_crossing`).
fn place(world: &mut World, sim_id: &SimId, room: &str, at: ae::Vec2) {
    if let Some(mut occurrences) = world.get_resource_mut::<AuthoredOccurrences>() {
        let _ = occurrences.admit_crossing(sim_id.clone(), room, at);
    }
}

/// Build the traveler `sim_id` (an authored placement) in live room `into`
/// with its feet at `at`, from the room that authors it.
fn build_traveler(world: &mut World, sim_id: &SimId, into: LiveRoomInstance, at: ae::Vec2) -> Result<(), String> {
    let (spec, record) = {
        let mut state: bevy::ecs::system::SystemState<ambition_platformer2d_world::rooms::LiveRoomSpecs> =
            bevy::ecs::system::SystemState::new(world);
        let specs = state.get(world).map_err(|error| error.to_string())?;
        sim_id
            .placement_key()
            .and_then(|key| specs.rooms().placement(&key))
            .map(|(spec, record)| (spec.clone(), record.clone()))
            .ok_or("no room authors the traveler")?
    };
    let root = {
        let mut roots = world.query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>();
        roots.iter(world).find(|(_, room)| **room == into).map(|(root, _)| root).ok_or("the room has no root")?
    };
    crate::live_presence::materialize(world, root, &spec, vec![record], &[], Some(at))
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
        // Not while a room replays alone: the other rooms are hidden, not
        // gone, and their travelers are not dormant.
        use ambition_npc_lives::life::start_dormant_lives;
        use ambition_platformer2d_shared_tangle::lifecycle::DurableHorizonSet;
        app.add_systems(
            sim.clone(),
            ambition_npc_lives::expedition::do_road_tasks
                .run_if(not(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>))
                .in_set(GameplayGated)
                .before(ambition_authored_logic::AuthoredCommandSet),
        );
        app.add_systems(
            sim,
            (ambition_npc_lives::expedition::advance_expeditions.before(DurableHorizonSet::DomainMirror),
                ambition_npc_lives::office::advance_offices.before(DurableHorizonSet::DomainMirror),
                start_dormant_lives, advance_dormant_journeys)
                .chain()
                .run_if(not(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>))
                .in_set(GameplayGated)
                .after(ambition_platformer2d_actor::body::journey::keep_journey_records)
                .before(ambition_platformer2d_session::room_preparation::capture_room_preparation_inputs),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unseen_walk_from_a_high_stop_to_a_lower_stop_stays_out_of_the_hill() {
        let world = ae::World::new("hill", ae::Vec2::new(2000.0, 1408.0), ae::Vec2::ZERO, vec![
            ae::Block::solid("ledge", ae::Vec2::new(0.0, 672.0), ae::Vec2::new(1200.0, 192.0)),
            ae::Block::solid("rock", ae::Vec2::new(0.0, 864.0), ae::Vec2::new(1200.0, 192.0)),
            ae::Block::solid("ceiling", ae::Vec2::new(800.0, 512.0), ae::Vec2::new(400.0, 96.0)),
        ]);
        let measured = Some(ae::Vec2::new(30.0, 60.0));
        let inside = ae::Vec2::new(1033.0, 974.0);
        let top = ae::Vec2::new(1033.0, 672.0);
        assert_eq!(walking_sample(&world, inside, measured), Some(top));
        assert_eq!(walking_sample(&world, inside, None), Some(top));
        assert!(walking_sample(&world, inside, Some(ae::Vec2::new(30.0, 72.0))).is_none());
        let airborne = ae::Vec2::new(1300.0, 1100.0);
        assert_eq!(walking_sample(&world, airborne, measured), Some(airborne));
    }
}
