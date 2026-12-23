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

/// The middle and the travel this tick of one surface of the train in `room`.
fn car(sim: &mut Platformer2dSimHarness, room: &str, name: &str) -> ((f32, f32), f32) {
    let id = format!("{LINE}_{room}_{name}");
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
