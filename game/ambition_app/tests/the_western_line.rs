#![cfg(feature = "rl_sim")]
//! The Frontier's passenger line (`generators/frontier/rail_line.py`): a
//! traveler with the base kit boards at Halfway Siding, rides to Dry Dock,
//! gets off on its platform, and walks back by the road.

use crate::common::walk::{the_base_kit, walk_to, Pad};
use ambition_platformer2d::engine_core as ae;
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::world::collision::MovingPlatformSet;

const SIDING: &str = "frontier_belt_siding_platform";
const CINDER: &str = "frontier_belt_cinder_reach";
const DRY_DOCK: &str = "frontier_belt_dry_dock_platform";
const PLATFORM: f32 = 620.0;
const ROAD: f32 = 1408.0;

const LINE: &str = "frontier_siding_line";
const MESA_LINE: &str = "frontier_mesa_line";

/// The middle and the travel this tick of one surface of the train in `room`.
fn car(sim: &mut Platformer2dSimHarness, room: &str, name: &str) -> ((f32, f32), f32) {
    car_of(sim, LINE, room, name)
}

fn car_of(sim: &mut Platformer2dSimHarness, line: &str, room: &str, name: &str) -> ((f32, f32), f32) {
    let id = format!("{line}_{room}_{name}");
    let world = sim.world_mut();
    let mut rooms = world.query::<&MovingPlatformSet>();
    let car = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == id)).expect("the room has the train");
    ((car.pos.x, car.pos.y), car.last_delta().x)
}

fn feet(sim: &mut Platformer2dSimHarness) -> f32 {
    let seen = sim.observation();
    seen.player_pos.1 + seen.player_size.1 / 2.0
}

/// Hold the stick to `axis` until `done`, or fail after `frames`.
fn hold(sim: &mut Platformer2dSimHarness, axis: f32, frames: usize, what: &str, mut done: impl FnMut(&mut Platformer2dSimHarness) -> bool) {
    for _ in 0..frames {
        if done(sim) {
            return;
        }
        sim.step(AgentAction { move_x: axis, ..base() });
    }
    let seen = sim.observation();
    panic!("{what}: at {:?} in {}, on ground {}", seen.player_pos, seen.active_room, seen.on_ground);
}

/// Wait for the train to stand in `room` with its first coach at `x`.
fn wait_for_the_train(sim: &mut Platformer2dSimHarness, room: &str, x: f32) {
    for _ in 0..60 * 140 {
        let (at, moved) = car(sim, room, "coach_1");
        if (at.0 - x).abs() < 1.0 && moved == 0.0 {
            return;
        }
        sim.step(base());
    }
    panic!("the train did not come to {room}: {:?}", car(sim, room, "coach_1"));
}

#[test]
fn a_traveler_rides_from_halfway_siding_to_dry_dock_and_walks_back() {
    let mut sim = fixed_60hz_room_sim(SIDING);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she starts on the platform: {}", feet(&mut sim));

    // Board: a hop from the platform onto the coach's floor. The day clock can
    // begin with the train about to leave: then she boards the next one.
    let aboard = (0..2).any(|_| {
        wait_for_the_train(&mut sim, SIDING, 150.0 + 304.0);
        hold(&mut sim, 1.0, 120, "she walks along the platform", |sim| sim.observation().player_pos.0 > 300.0);
        sim.step(AgentAction { jump: true, jump_held: true, ..base() });
        sim.step_n(base(), 50);
        let ((_, floor), _) = car(&mut sim, SIDING, "coach_1");
        (feet(&mut sim) - (floor - 8.0)).abs() < 2.0
    });
    assert!(aboard, "she stands on the coach's floor: feet {}", feet(&mut sim));

    // Ride: she stands still, and the car takes her through both rooms.
    let (mut rooms, mut fastest) = (vec![SIDING.to_string()], 0.0_f32);
    let mut before = sim.observation();
    let boarded = before.player_pos.0 - car(&mut sim, SIDING, "coach_1").0.0;
    let mut seats = vec![boarded];
    let arrived = (0..60 * 90).any(|_| {
        let seen = sim.step(base());
        let room = seen.active_room.clone();
        let entered = room != before.active_room;
        let ((x, _), moved) = car(&mut sim, &room, "coach_1");
        if entered {
            rooms.push(room.clone());
        } else {
            fastest = fastest.max((seen.player_pos.0 - before.player_pos.0).abs() * 60.0);
            // A new room's cars take their places on its first tick.
            let seat = seen.player_pos.0 - x;
            if (seat - seats.last().unwrap()).abs() > 1.0 {
                seats.push(seat);
            }
        }
        before = seen;
        room == DRY_DOCK && (x - (214.0 + 304.0)).abs() < 1.0 && moved == 0.0
    });
    eprintln!("the ride: {rooms:?}, at most {fastest:.0} px/s, her place in the coach {seats:?}");
    assert!(arrived, "she rode to Dry Dock: {rooms:?} at {:?}", before.player_pos);
    assert_eq!(rooms, [SIDING, CINDER, DRY_DOCK]);
    assert!(seats.iter().all(|seat| (seat - boarded).abs() < 24.0), "she keeps her place in the coach: {seats:?}");

    // Get off: down through the coach's floor, onto the platform.
    sim.step(AgentAction { move_y: 1.0, jump: true, jump_held: true, ..base() });
    sim.step_n(base(), 30);
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she stands on Dry Dock's platform: feet {} at {:?}", feet(&mut sim), sim.observation().player_pos);

    // The stair to the road, and the road back.
    // She walks off its foot: a traveler who turns round on the stair goes up it.
    hold(&mut sim, 1.0, 60 * 30, "the stair goes down to the road", |sim| {
        (feet(sim) - ROAD).abs() < 2.0 && sim.observation().player_pos.0 > 3740.0
    });
    hold(&mut sim, -1.0, 60 * 60, "the road goes back west", |sim| sim.observation().active_room == CINDER);
    assert!((feet(&mut sim) - ROAD).abs() < 40.0, "she is on the road in Cinder Reach: feet {}", feet(&mut sim));
}

/// Climb from Dry Dock's platform to a coach's roof while the mesa line's
/// train stands there, ride into Sage Basin as `rides` says, and return her
/// feet past its low bridge, with her place along the coach before and after.
fn ride_the_roof_under_the_low_bridge(rides: AgentAction) -> (f32, f32, f32) {
    const SAGE: &str = "frontier_belt_sage_basin";
    const BRIDGE: f32 = 1480.0;
    let mut sim = fixed_60hz_room_sim(DRY_DOCK);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    hold(&mut sim, 1.0, 600, "she walks to the platform's end", |sim| sim.observation().player_pos.0 > 1395.0);
    let on_the_roof = (0..3).any(|_| {
        for _ in 0..60 * 140 {
            let (at, moved) = car_of(&mut sim, MESA_LINE, DRY_DOCK, "coach_1");
            if (at.0 - 518.0).abs() < 1.0 && moved == 0.0 { break; }
            sim.step(base());
        }
        for (axis, x, top) in [(1.0, 1480.0, 544.0), (-1.0, 1330.0, 480.0)] {
            sim.step(AgentAction { move_x: axis, jump: true, jump_held: true, ..base() });
            for _ in 0..70 {
                let short = (x - sim.observation().player_pos.0) * axis > 0.0;
                sim.step(AgentAction { move_x: if short { axis } else { 0.0 }, jump_held: true, ..base() });
            }
            if (feet(&mut sim) - top).abs() > 2.0 {
                eprintln!("she missed the step at {top}: feet {} at {:?}", feet(&mut sim), sim.observation().player_pos);
                return false;
            }
        }
        true
    });
    assert!(on_the_roof, "she climbs by the trunk to the coach's roof");

    let mut before = None;
    for _ in 0..60 * 60 {
        let seen = sim.observation();
        let warned = seen.active_room == SAGE && seen.player_pos.0 > BRIDGE - 620.0;
        if warned && before.is_none() {
            let coach = car_of(&mut sim, MESA_LINE, SAGE, "coach_2_roof").0.0;
            before = Some(seen.player_pos.0 - coach);
        }
        let ((tail, _), _) = car_of(&mut sim, MESA_LINE, &seen.active_room, "coach_1");
        if seen.active_room == SAGE && tail > BRIDGE + 500.0 { break; }
        sim.step(if warned { rides.clone() } else { base() });
    }
    let coach = car_of(&mut sim, MESA_LINE, SAGE, "coach_2_roof").0.0;
    (feet(&mut sim), before.expect("she rode as far as the ropes"), sim.observation().player_pos.0 - coach)
}

#[test]
fn a_low_bridge_sweeps_a_rider_off_the_roof_unless_she_crouches() {
    let (feet, before, after) = ride_the_roof_under_the_low_bridge(AgentAction { move_y: 1.0, ..base() });
    assert!((feet - 480.0).abs() < 2.0 && (after - before).abs() < 8.0, "crouched, she stays: feet {feet}, {before} to {after}");
    let (feet, before, after) = ride_the_roof_under_the_low_bridge(base());
    assert!(before - after > 100.0, "standing, she is swept back: feet {feet}, {before} to {after}");
}

/// The people in the coach are where the timetable has it, in every room.
#[test]
fn the_passengers_ride_in_their_coach() {
    let mut sim = fixed_60hz_room_sim("frontier_belt_glass_flats");
    for wait in [2, 60 * 30, 60 * 60] {
        sim.step_n(base(), wait);
        let ((coach, floor), _) = car_of(&mut sim, MESA_LINE, "frontier_belt_glass_flats", "coach_1");
        let world = sim.world_mut();
        let mut bodies = world.query::<(&ambition_platformer2d::characters::actor::CharacterForm, &ae::BodyKinematics)>();
        for (who, seat) in [("npc_frontier_schoolteacher", 20.0), ("npc_frontier_shearer", 73.0)] {
            let kin = bodies.iter(world).find(|(form, _)| form.id() == who).unwrap_or_else(|| panic!("{who} is in the room")).1;
            let (along, feet) = (kin.pos.x - coach, kin.pos.y + kin.size().y * 0.5);
            assert!((along - seat).abs() < 30.0 && (feet - (floor - 8.0)).abs() < 2.0, "{who} after {wait} ticks: {along} along the coach, feet {feet}");
        }
    }
}

/// Walk `room` from its halt to each place in turn, with the base kit.
fn the_base_kit_walks(room: &str, places: &[((f32, f32), &str)]) {
    let mut sim = fixed_60hz_room_sim(room);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    for (place, way) in places {
        walk_to(&mut pad, ae::Vec2::from(*place)).unwrap_or_else(|why| panic!("{way}: {why}"));
    }
}

/// `generators/frontier/cinder_reach.py`.
#[test]
fn the_base_kit_crosses_cinder_reach_and_climbs_its_crater() {
    the_base_kit_walks(CINDER, &[
        ((3900.0, ROAD), "from the halt down the hill and over the trestle"),
        ((100.0, ROAD), "back over the trestle and through the tunnel"),
        ((2700.0, 2048.0), "through the tunnel again and down into the cut"),
        ((1500.0, 2048.0), "by the lava tube into the crater"),
        ((600.0, PLATFORM), "up the crater to the halt"),
    ]);
}

/// `generators/frontier/red_mesa.py`.
#[test]
fn the_base_kit_goes_through_red_mesa_and_over_it() {
    the_base_kit_walks("frontier_belt_red_mesa", &[
        ((3900.0, ROAD), "from the halt down the mine and out by the east adit"),
        ((100.0, ROAD), "back over the fall in the adit"),
        ((1700.0, 80.0), "up to the top of the mesa"),
        ((1640.0, PLATFORM), "down to the halt"),
    ]);
}

/// `generators/frontier/wreckers_cut.py`.
#[test]
fn the_base_kit_goes_through_the_wreckers_yard() {
    the_base_kit_walks("frontier_capital_rail_cut", &[
        ((3900.0, ROAD), "from the rails to the road past the engine"),
        ((100.0, ROAD), "back over the engine, the pit and the stack"),
        ((1240.0, 928.0), "to the top of the stack"),
        ((900.0, 1664.0), "down into the drain"),
        ((2290.0, 1664.0), "along the drain to the pit"),
        ((3900.0, ROAD), "and up the haul road"),
    ]);
}
