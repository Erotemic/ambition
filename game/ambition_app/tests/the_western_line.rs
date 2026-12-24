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
const DUNES: &str = "frontier_belt_east_dunes";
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

/// `generators/frontier/sage_basin.py`: over the thorns on the herd's backs,
/// and back under them by the burrow.
#[test]
fn a_traveler_rides_the_herd_over_the_thorns_and_comes_back_by_the_burrow() {
    const SAGE: &str = "frontier_belt_sage_basin";
    const HERD_BACK: f32 = 1862.0;
    let mut sim = fixed_60hz_room_sim(SAGE);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(1060.0, 1920.0)).expect("down the road to the thorns");
    }
    let tortoise = |sim: &mut Platformer2dSimHarness, n: usize| {
        let id = format!("sage_tortoise_{n}");
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let x = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == id)).expect("the herd is here").pos.x;
        x
    };
    let health = sim.observation().hp_fraction();
    // On to the first: a jump from the last step when it turns.
    hold(&mut sim, 0.0, 60 * 30, "the first tortoise comes to the step", |sim| tortoise(sim, 1) < 1215.0);
    sim.step(AgentAction { jump: true, jump_held: true, move_x: 1.0, ..base() });
    for _ in 0..40 {
        sim.step(AgentAction { jump_held: true, move_x: 1.0, ..base() });
    }
    // From back to back, when two of them meet.
    for n in 1..=3 {
        if n > 1 {
            hold(&mut sim, 0.0, 60 * 14, "two tortoises meet", |sim| tortoise(sim, n) - tortoise(sim, n - 1) < 200.0);
            sim.step(AgentAction { jump: true, jump_held: true, move_x: 1.0, ..base() });
        }
        hold(&mut sim, 1.0, 120, "she walks to the middle of its back", |sim| sim.observation().player_pos.0 > tortoise(sim, n) - 20.0);
        sim.step_n(base(), 30);
        assert!((feet(&mut sim) - HERD_BACK).abs() < 3.0, "she stands on tortoise {n}: feet {}", feet(&mut sim));
    }
    hold(&mut sim, 0.0, 60 * 30, "the last one comes to the scaffold", |sim| tortoise(sim, 3) > 2865.0);
    hold(&mut sim, 1.0, 180, "she steps off on the scaffold", |sim| sim.observation().player_pos.0 > 2990.0);
    assert_eq!(sim.observation().hp_fraction(), health, "the thorns did not touch her");
    let mut pad = Pad::new(&mut sim);
    walk_to(&mut pad, ae::Vec2::new(3900.0, ROAD)).expect("up the cliff to the road");
    walk_to(&mut pad, ae::Vec2::new(100.0, ROAD)).expect("back under the thorns by the burrow");
}

/// `generators/frontier/red_mesa.py`.
#[test]
fn the_base_kit_goes_through_red_mesa_and_over_it() {
    the_base_kit_walks("frontier_belt_red_mesa", &[
        ((3900.0, ROAD), "from the halt down the mine and out by the east adit"),
        ((100.0, ROAD), "back over the fall in the adit"),
        ((1700.0, 192.0), "up to the top of the mesa"),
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

/// `generators/frontier/glass_flats.py`. A pane holds a traveler who keeps
/// going, and breaks under one who stands.
#[test]
fn the_base_kit_runs_over_the_glass_and_climbs_out_from_under_it() {
    const GLASS: &str = "frontier_belt_glass_flats";
    let mut sim = fixed_60hz_room_sim(GLASS);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(440.0, ROAD)).expect("down to the road by the first pit");
    }
    let health = sim.observation().hp_fraction();
    hold(&mut sim, 1.0, 60 * 10, "she runs over the west pit", |sim| {
        let (x, down) = (sim.observation().player_pos.0, feet(sim));
        assert!(down < ROAD + 8.0, "a pane broke under a runner at {x}: feet {down}");
        x > 1400.0
    });
    assert_eq!(sim.observation().hp_fraction(), health);
    hold(&mut sim, -1.0, 60 * 5, "she goes back out on a pane", |sim| sim.observation().player_pos.0 < 1120.0);
    hold(&mut sim, 0.0, 60 * 5, "it breaks under her", |sim| feet(sim) > 1600.0);
    let mut pad = Pad::new(&mut sim);
    walk_to(&mut pad, ae::Vec2::new(1700.0, ROAD)).expect("up the steps of the west pit");
    walk_to(&mut pad, ae::Vec2::new(1500.0, 2016.0)).expect("down the west well to the cave");
    walk_to(&mut pad, ae::Vec2::new(2840.0, 2016.0)).expect("along the cave");
    walk_to(&mut pad, ae::Vec2::new(2930.0, 1792.0)).expect("up the east well");
    walk_to(&mut pad, ae::Vec2::new(3700.0, ROAD)).expect("out of the east pit");
    walk_to(&mut pad, ae::Vec2::new(1800.0, ROAD)).expect("back over the east pit");
    walk_to(&mut pad, ae::Vec2::new(200.0, ROAD)).expect("back to the west end");
}

/// The dunes: over the hotel by its roof, through it by its floors, and under
/// it by its cellar.
#[test]
fn the_base_kit_goes_over_through_and_under_the_buried_hotel() {
    the_base_kit_walks(DUNES, &[
        ((2300.0, 896.0), "down to the road, and up the dune to the roof"),
        ((2540.0, 768.0), "up the water tank"),
        ((2900.0, 720.0), "onto the rails"),
        ((1800.0, 896.0), "back to the roof"),
        ((2100.0, 1040.0), "in by the cupola"),
        ((2000.0, 1216.0), "down to the guests' floor"),
        ((2340.0, 1408.0), "down to the lobby"),
        ((2700.0, 1408.0), "out by the street door"),
        ((2400.0, 1568.0), "down the coal chute to the cellar"),
        ((2000.0, 1408.0), "up behind the desk"),
        ((2150.0, 1216.0), "up to the guests' floor"),
        ((2150.0, 1040.0), "up to the attic"),
        ((2300.0, 896.0), "out at the cupola"),
        ((2900.0, 1408.0), "down the fire escape"),
        ((4000.0, 1408.0), "over the far dune"),
        ((2300.0, 896.0), "back up the fire escape"),
        ((200.0, 1408.0), "back to the west end"),
    ]);
}

/// The deck is one jump from the road, and the backbone is one jump from the
/// deck. Neither is in reach from the sand.
#[test]
fn the_sand_yacht_takes_a_traveler_to_the_sea_beast() {
    let mut sim = fixed_60hz_room_sim(DUNES);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(2944.0, ROAD)).expect("to the yacht's west end");
    }
    let yacht = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let at = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == "sand_yacht")).expect("the yacht").pos;
        at
    };
    for _ in 0..60 * 20 {
        if yacht(&mut sim).x < 2950.0 {
            break;
        }
        sim.step(base());
    }
    for frame in 0..60 * 4 {
        if sim.observation().on_ground && feet(&mut sim) < ROAD - 40.0 {
            break;
        }
        let ahead = yacht(&mut sim).x - sim.observation().player_pos.0;
        sim.step(AgentAction { jump: frame % 60 == 0, jump_held: frame % 60 < 30, move_x: (ahead / 40.0).clamp(-1.0, 1.0), ..base() });
    }
    assert!(feet(&mut sim) < ROAD - 40.0, "she did not board: {:?}", sim.observation().player_pos);
    hold(&mut sim, 0.0, 60 * 10, "it takes her over the dune", |sim| sim.observation().player_pos.0 > 3330.0);
    for frame in 0..60 {
        sim.step(AgentAction { jump: frame == 0, jump_held: frame < 30, ..base() });
    }
    assert!((feet(&mut sim) - 1120.0).abs() < 4.0, "she is on the backbone: feet {}", feet(&mut sim));
}
