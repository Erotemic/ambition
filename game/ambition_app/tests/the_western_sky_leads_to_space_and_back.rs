//! The Western sky, flown with a player's own controls
//! (`docs/planning/engine/continuous-space-travel-spike.md`, S2): leave a
//! room of the real country through its open top, climb until the ground is a
//! round planet, go part of the way round it and come down in another room,
//! at the place that was under the body. The same trip under a rewinding
//! session is the same trip. And from the Western's sky on to another
//! planet, through space (S3).

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AmbitionSim as _, Platformer2dSimHarness, TimestepMode};
use ambition_content::sky::{height, planets_in, space_at, Planet, GROUND_Y, PLANETS, SCIENCE, SCIENCE_SPACE, SPACE, WESTERN};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::frame_env::ResolvedMotionFrame;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::world::rooms::RoomSet;
use ambition_sim_harness::AgentAction;
use bevy::prelude::{Entity, With};

use crate::common::base;

struct Trip {
    /// The rooms, in the order the body was in them.
    rooms: Vec<String>,
    /// Where it was on each tick.
    path: Vec<(f32, f32)>,
    /// The way down that was under it when it began to fall.
    over: String,
}

fn fly(from: &str, rewinding: bool) -> Trip {
    let mut options =
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room(from);
    if rewinding {
        options = options.with_sync_test_rollback_settings(4, 10);
    }
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the Western");
    let mut trip = Trip { rooms: vec![from.to_string()], path: Vec::new(), over: String::new() };
    let mut step = |sim: &mut Platformer2dSimHarness, action: AgentAction| {
        let seen = sim.try_step(action).unwrap_or_else(|refusal| panic!("rewinding {rewinding}: {refusal}"));
        if trip.rooms.last() != Some(&seen.active_room) {
            trip.rooms.push(seen.active_room.clone());
        }
        let world = sim.world_mut();
        let body = world
            .query_filtered::<Entity, PrimaryPlayerOnly>()
            .iter(world)
            .next()
            .expect("the session has a primary body");
        let pos = world.get::<ae::BodyKinematics>(body).expect("the body lives").pos;
        trip.path.push((pos.x, pos.y));
        (seen.active_room, pos)
    };
    for _ in 0..30 {
        step(&mut sim, base());
    }
    step(&mut sim, AgentAction { fly_toggle: true, ..base() });
    // The agent's stick has down positive, as the world has.
    let held = |move_x: f32, move_y: f32| AgentAction { move_x, move_y, ..base() };
    let mut ticks = 0;
    let (mut last, mut blocked) = (0.0, false);
    let start = loop {
        // Something overhead (a mesa's ledge): go up the side of it.
        let (room, pos) = step(&mut sim, held(if blocked { -1.0 } else { 0.0 }, -1.0));
        ticks += 1;
        blocked = ticks > 30 && (pos.y - last).abs() < 1.0;
        last = pos.y;
        assert!(ticks < 1800, "the climb from {from} does not reach space: {room} at {pos:?}");
        if room == WESTERN && GROUND_Y - pos.y > height::BEND[1] + 200.0 {
            break pos;
        }
    };
    let turned = loop {
        let (_, pos) = step(&mut sim, held(1.0, 0.0));
        ticks += 1;
        assert!(ticks < 6000, "the body does not go round");
        if pos.x > start.x + PLANETS[0].ring * 0.4 {
            break pos;
        }
    };
    let down = |sim: &mut Platformer2dSimHarness, x: f32| {
        let world = sim.world_mut();
        let set = world.query_filtered::<&RoomSet, With<RoomSet>>().iter(world).next().expect("the world's rooms");
        let sky = set.resolve(WESTERN).expect("the sky resolves");
        let zone = sky.spec().loading_zones.iter().find(|zone| zone.id.starts_with("land_") && zone.aabb.min.x <= x && x < zone.aabb.max.x);
        sky.exit_through(&zone.expect("a way down is under the body").id).unwrap().to_room.clone()
    };
    // The body slides a little when the stick is let go: the way is read at
    // the last place of the sky.
    let mut last = turned.x;
    for _ in 0..900 {
        let (room, pos) = step(&mut sim, held(0.0, 1.0));
        if room != WESTERN {
            break;
        }
        last = pos.x;
    }
    let over = down(&mut sim, last);
    for _ in 0..240 {
        step(&mut sim, held(0.0, 1.0));
    }
    trip.over = over;
    trip
}

fn goes_there(from: &str) -> Trip {
    let trip = fly(from, false);
    assert_eq!(trip.rooms.len(), 3, "out, over and down: {:?}", trip.rooms);
    assert_eq!(trip.rooms[1], WESTERN);
    assert_eq!(trip.rooms[2], trip.over, "it lands where it was not over");
    // The belt is one long room: elsewhere in it is far along it.
    let along = (trip.path[trip.path.len() - 1].0 - trip.path[0].0).abs();
    assert!(trip.rooms[2] != from || along > 8192.0, "it lands where it began: {along} px along {from}");
    let resting = trip.path[trip.path.len() - 10..].iter().all(|at| (at.1 - trip.path[trip.path.len() - 1].1).abs() < 1.0);
    assert!(resting, "it is not at rest: {:?}", &trip.path[trip.path.len() - 10..]);
    trip
}

#[test]
fn a_flight_leaves_the_road_goes_round_the_planet_and_lands_elsewhere() {
    let straight = goes_there("frontier_belt");
    let rewound = fly("frontier_belt", true);
    assert_eq!(rewound.rooms, straight.rooms, "the same trip under rewinds goes elsewhere");
}

#[test]
fn a_flight_leaves_from_a_town() {
    goes_there("frontier_main_street");
}

/// From the Western to the other planet in Scout's ship: a quarter of the way
/// round, up out of the sky, across at warp, and down. Every room on the way, and the largest step of
/// the body's place in space on one tick.
fn cross(east: &Planet, rewinding: bool) -> Vec<String> {
    let mut options =
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room(WESTERN);
    if rewinding {
        options = options.with_sync_test_rollback_settings(4, 10);
    }
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds over the Western");
    let mut rooms = vec![WESTERN.to_string()];
    let west = &PLANETS[0];
    let way = east.at() - west.at();
    let side = west.home_x() + way.x.atan2(-way.y) * west.radius();
    let mut last: Option<ae::Vec2> = None;
    let mut speed = 0.0;
    sim.try_step(AgentAction { fly_toggle: true, ..base() }).expect("a tick");
    crate::the_ship_of_the_imagination::board_the_ship(&mut sim);
    let mut act = base();
    for tick in 0..6000 {
        let seen = sim.try_step(act).unwrap_or_else(|refusal| panic!("rewinding {rewinding}: {refusal}"));
        let before = std::mem::replace(&mut speed, crate::the_ship_of_the_imagination::ship_speed_seen(&mut sim, &seen.active_room));
        if rooms.last() != Some(&seen.active_room) {
            assert!(before > 100.0 && speed >= before * 0.95, "tick {tick}: the ship keeps its speed into {}: {before} to {speed}", seen.active_room);
            rooms.push(seen.active_room.clone());
        }
        let world = sim.world_mut();
        let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().iter(world).next().expect("a primary body");
        let pos = world.get::<ae::BodyKinematics>(body).expect("the body lives").pos;
        let down = world.get::<ResolvedMotionFrame>(body).expect("the body has a frame").down();
        // One place in space for the skies and for space: a crossing from one
        // to the other does not move the body.
        let warping = crate::the_ship_of_the_imagination::warping(&mut sim);
        let place = match seen.active_room.as_str() {
            SPACE => pos,
            WESTERN => west.to_space(pos),
            sky if sky == east.sky => east.to_space(pos),
            _ => {
                assert!(tick < 60 * 30, "{tick} ticks from sky to ground: a trip at warp takes 30 seconds at most");
                return rooms;
            }
        };
        if let Some(last) = last.replace(place) {
            assert!((place - last).length() < 150.0, "tick {tick} in {}: {last:?} to {place:?}", seen.active_room);
        }
        let toward = |x: f32, y: f32| AgentAction { move_x: x, move_y: y, ..base() };
        act = match seen.active_room.as_str() {
            // Round to the side that faces the other planet, then up.
            WESTERN if (pos.x - side).abs() > west.ring * 0.05 => toward((side - pos.x).signum(), 0.0),
            WESTERN => toward(0.0, -1.0),
            SPACE => {
                // The stick is in the body's own frame, as the view is.
                let way = (east.at() - pos).normalize();
                toward(way.dot(ae::Vec2::new(down.y, -down.x)), way.dot(down))
            }
            _ => toward(0.0, 1.0),
        };
        // One press of the ship's Warp button.
        act.dash = !warping && tick % 8 == 0;
    }
    panic!("the trip does not end: {rooms:?}, last at {last:?}");
}

#[test]
fn a_flight_crosses_space_to_another_planet() {
    let moon = &PLANETS[2];
    let rooms = cross(moon, false);
    assert_eq!(rooms[..3], [WESTERN, SPACE, moon.sky], "{rooms:?}");
    assert_eq!(rooms.len(), 4, "{rooms:?}");
    assert!(rooms[3].starts_with("alien_moon_"), "{rooms:?}");
    assert_eq!(cross(moon, true), rooms, "the same trip under rewinds goes elsewhere");
}

/// Eureka is alone in its space: the way out of its sky comes down on Eureka.
#[test]
fn a_flight_out_of_eurekas_sky_comes_down_on_eureka() {
    let options = crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room(SCIENCE);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds over Eureka");
    let mut rooms = vec![SCIENCE.to_string()];
    sim.try_step(AgentAction { fly_toggle: true, ..base() }).expect("a tick");
    for _ in 0..3600 {
        // Up until it is in space, and then down.
        let out = rooms.iter().any(|room| room == SCIENCE_SPACE);
        let seen = sim.try_step(AgentAction { move_y: if out { 1.0 } else { -1.0 }, ..base() }).expect("a tick");
        if rooms.last() != Some(&seen.active_room) {
            rooms.push(seen.active_room.clone());
        }
        if !seen.active_room.starts_with("sky/") {
            break;
        }
    }
    assert_eq!(rooms[..3], [SCIENCE, SCIENCE_SPACE, SCIENCE], "{rooms:?}");
    assert!(rooms.len() == 4 && (rooms[3].starts_with("eureka_") || rooms[3].starts_with("science_")), "{rooms:?}");
}

#[test]
fn a_flight_comes_down_on_the_comet() {
    let comet = &PLANETS[3];
    let rooms = cross(comet, false);
    assert_eq!(rooms[..3], [WESTERN, SPACE, comet.sky], "{rooms:?}");
    assert!(rooms[3].starts_with("comet_"), "{rooms:?}");
}

/// A blow breaks a large rock, and its two pieces are there on the next ticks.
#[test]
fn a_rock_comes_apart_when_it_is_struck() {
    use ambition_platformer2d::combat::components::FeatureName;
    let options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(SPACE);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in space");
    let wells: Vec<_> = planets_in(SPACE).map(|planet| (planet.at(), planet.pull())).collect();
    let rock = space_at(SPACE)
        .expect("the Western has a space")
        .rocks(ambition_content::sky::chart::chart().lane, &wells)
        .into_iter()
        .max_by(|a, b| a.width.total_cmp(&b.width))
        .expect("the chart has rocks");
    let count = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let prefix = format!("rock/{}.", rock.id);
        world.query::<&FeatureName>().iter(world).filter(|name| name.0.starts_with(&prefix)).count()
    };
    sim.try_step(AgentAction { fly_toggle: true, ..base() }).expect("a tick");
    assert_eq!(count(&mut sim), 0);
    for tick in 0..240 {
        let world = sim.world_mut();
        let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().iter(world).next().expect("a primary body");
        let mut kinematics = world.get_mut::<ae::BodyKinematics>(body).expect("the body lives");
        kinematics.pos = rock.at - ae::Vec2::new(rock.width * 0.39 + 20.0, 0.0);
        kinematics.facing = 1.0;
        sim.try_step(AgentAction { attack: tick % 30 == 10, ..base() }).expect("a tick");
        if count(&mut sim) == 2 {
            return;
        }
    }
    let name = format!("rock/{}", rock.id);
    let world = sim.world_mut();
    let broken = world
        .query::<(&FeatureName, &ambition_platformer2d::breakables::BreakableFeature)>()
        .iter(world)
        .find(|(own, _)| own.0 == name)
        .map(|(_, feature)| feature.broken());
    panic!("the rock `{name}` ({} wide) leaves no pieces; broken: {broken:?}", rock.width);
}
