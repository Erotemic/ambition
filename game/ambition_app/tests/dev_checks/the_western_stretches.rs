#![cfg(feature = "rl_sim")]
//! The stretches of the railway on foot: each one is passed with the base kit,
//! by the ways that it has. The rules of a moving train are in
//! `the_western_line.rs`.

use crate::common::walk::{put_feet_on, the_base_kit, walk_to, Pad};
use ambition_platformer2d::engine_core as ae;
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::world::collision::MovingPlatformSet;
use crate::the_western_line::*;

/// Walk `stretch` from its halt to each place in turn, with the base kit.
fn the_base_kit_walks(stretch: Stretch, places: &[((f32, f32), &str)]) {
    let mut sim = stage_at(stretch);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    for ((x, y), way) in places {
        walk_to(&mut pad, ae::Vec2::new(along(stretch, *x), *y)).unwrap_or_else(|why| panic!("{way}: {why}"));
    }
}

/// `generators/frontier/cinder_reach.py`.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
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
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn a_traveler_rides_the_herd_over_the_thorns_and_comes_back_by_the_burrow() {
    const HERD_BACK: f32 = 1862.0;
    let mut sim = stage_at(SAGE);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(along(SAGE, 1060.0), 1920.0)).expect("down the road to the thorns");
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
    hold(&mut sim, 0.0, 60 * 30, "the first tortoise comes to the step", |sim| tortoise(sim, 1) < along(SAGE, 1215.0));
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
    hold(&mut sim, 0.0, 60 * 30, "the last one comes to the scaffold", |sim| tortoise(sim, 3) > along(SAGE, 2865.0));
    hold(&mut sim, 1.0, 180, "she steps off on the scaffold", |sim| sim.observation().player_pos.0 > along(SAGE, 2990.0));
    assert_eq!(sim.observation().hp_fraction(), health, "the thorns did not touch her");
    let mut pad = Pad::new(&mut sim);
    walk_to(&mut pad, ae::Vec2::new(along(SAGE, 3900.0), ROAD)).expect("up the cliff to the road");
    walk_to(&mut pad, ae::Vec2::new(along(SAGE, 100.0), ROAD)).expect("back under the thorns by the burrow");
}

/// `generators/frontier/red_mesa.py`.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_through_red_mesa_and_over_it() {
    the_base_kit_walks(MESA, &[
        ((3900.0, ROAD), "from the halt down the mine and out by the east adit"),
        ((100.0, ROAD), "back over the fall in the adit"),
        ((1700.0, 192.0), "up to the top of the mesa"),
        ((1640.0, PLATFORM), "down to the halt"),
    ]);
}

fn flag(sim: &mut Platformer2dSimHarness, id: &str) -> bool {
    crate::the_gate_network::save(sim).flag(id)
}

/// Press Interact, and give the scene that it starts time to begin.
fn press(sim: &mut Platformer2dSimHarness) {
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 6);
}

/// The blasting box on the far side of the fall opens the road for good.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_plunger_in_red_mesa_clears_the_road() {
    let mut sim = stage_at(MESA);
    the_base_kit(&mut Pad::new(&mut sim));
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(along(MESA, 2416.0), 1248.0)).expect("over the fall to the blasting box");
    press(&mut sim);
    sim.step_n(base(), 120);
    assert!(flag(&mut sim, "red_mesa_road_open"));
    hold(&mut sim, -1.0, 60 * 12, "straight through the fall", |sim| {
        assert!((feet(sim) - 1248.0).abs() < 40.0, "she keeps to the road: feet {}", feet(sim));
        sim.observation().player_pos.0 < along(MESA, 1500.0)
    });
}

/// `generators/frontier/brake_yard.py`: the run can be won with the base kit,
/// and a run that is too slow leaves the strongroom shut.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_wins_the_brakemens_run() {
    const YARD: Stretch = ("frontier_belt_siding_west", 13);
    let mut sim = stage_at(YARD);
    the_base_kit(&mut Pad::new(&mut sim));
    let bell = ae::Vec2::new(along(YARD, 592.0), ROAD);
    walk_to(&mut Pad::new(&mut sim), bell).expect("down to the bell");
    press(&mut sim);
    assert!(flag(&mut sim, "brakemen_run"), "the bell starts the clock");
    sim.step_n(base(), 60 * 34);
    assert!(!flag(&mut sim, "brakemen_run") && !flag(&mut sim, "brakemen_won"), "the clock runs out");

    press(&mut sim);
    assert!(flag(&mut sim, "brakemen_run"), "the bell rings again");
    let from = sim.world().resource::<ambition_platformer2d::time::SimTick>().0;
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(along(YARD, 2554.0), 944.0)).expect("over the cars, the arms and the poles");
    let load = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let load = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == "brake_yard_magnet")).expect("the crane's load");
        load.pos.x
    };
    hold(&mut sim, 0.0, 60 * 6, "the load comes", |sim| load(sim) < along(YARD, 2740.0));
    let hop = |sim: &mut Platformer2dSimHarness| {
        for tick in 0..26 {
            sim.step(AgentAction { move_x: 1.0, jump: tick == 0, jump_held: true, ..base() });
        }
    };
    hop(&mut sim);
    hold(&mut sim, 0.6, 60, "on to the load", |sim| sim.observation().on_ground && (feet(sim) - 944.0).abs() < 3.0);
    hold(&mut sim, 0.0, 60 * 6, "over to the signal box", |sim| load(sim) > along(YARD, 2920.0));
    hold(&mut sim, 1.0, 60, "to its edge", |sim| sim.observation().player_pos.0 > load(sim) + 52.0);
    hop(&mut sim);
    hold(&mut sim, 1.0, 60 * 2, "to the porch", |sim| (feet(sim) - 912.0).abs() < 3.0 && sim.observation().player_pos.0 > along(YARD, 3130.0));
    sim.step_n(base(), 10);
    let took = sim.world().resource::<ambition_platformer2d::time::SimTick>().0 - from;
    assert!(flag(&mut sim, "brakemen_won"), "she is there in time: {:.1} s", took as f32 / 60.0);
    sim.step_n(base(), 60 * 3);
    hold(&mut sim, 1.0, 60 * 2, "the strongroom stays open", |sim| sim.observation().player_pos.0 > along(YARD, 3250.0));
}

/// `generators/frontier/wreckers_cut.py`.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_through_the_wreckers_yard() {
    the_base_kit_walks(RAIL_CUT, &[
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
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_runs_over_the_glass_and_climbs_out_from_under_it() {
    let mut sim = stage_at(GLASS);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(along(GLASS, 440.0), ROAD)).expect("down to the road by the first pit");
    }
    let health = sim.observation().hp_fraction();
    hold(&mut sim, 1.0, 60 * 10, "she runs over the west pit", |sim| {
        let (x, down) = (sim.observation().player_pos.0, feet(sim));
        assert!(down < ROAD + 8.0, "a pane broke under a runner at {x}: feet {down}");
        x > along(GLASS, 1400.0)
    });
    assert_eq!(sim.observation().hp_fraction(), health);
    hold(&mut sim, -1.0, 60 * 5, "she goes back out on a pane", |sim| sim.observation().player_pos.0 < along(GLASS, 1120.0));
    hold(&mut sim, 0.0, 60 * 5, "it breaks under her", |sim| feet(sim) > 1600.0);
    let mut pad = Pad::new(&mut sim);
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 1700.0), ROAD)).expect("up the steps of the west pit");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 1500.0), 2016.0)).expect("down the west well to the cave");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 2840.0), 2016.0)).expect("along the cave");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 2930.0), 1792.0)).expect("up the east well");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 3700.0), ROAD)).expect("out of the east pit");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 1800.0), ROAD)).expect("back over the east pit");
    walk_to(&mut pad, ae::Vec2::new(along(GLASS, 200.0), ROAD)).expect("back to the west end");
}

/// The dunes: over the hotel by its roof, through it by its floors, and under
/// it by its cellar.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_over_through_and_under_the_buried_hotel() {
    the_base_kit_walks(DUNES, &[
        ((2540.0, 768.0), "down to the road, up the dune and up the water tank"),
        ((2900.0, 720.0), "onto the rails"),
        ((2400.0, 1568.0), "in by the cupola, down each floor, and through the desk's trapdoor"),
        ((2700.0, 1408.0), "up the coal chute to the street"),
        ((1800.0, 896.0), "up the fire escape to the west side of the roof"),
    ]);
}

/// The deck is one jump from the road, and the backbone is one jump from the
/// deck. Neither is in reach from the sand.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_sand_yacht_takes_a_traveler_to_the_sea_beast() {
    let mut sim = stage_at(DUNES);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(along(DUNES, 2944.0), ROAD)).expect("to the yacht's west end");
    }
    let yacht = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let at = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == "sand_yacht")).expect("the yacht").pos;
        at
    };
    for _ in 0..60 * 20 {
        if yacht(&mut sim).x < along(DUNES, 2950.0) {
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
    hold(&mut sim, 0.0, 60 * 10, "it takes her over the dune", |sim| sim.observation().player_pos.0 > along(DUNES, 3330.0));
    for frame in 0..60 {
        sim.step(AgentAction { jump: frame == 0, jump_held: frame < 30, ..base() });
    }
    assert!((feet(&mut sim) - 1120.0).abs() < 4.0, "she is on the backbone: feet {}", feet(&mut sim));
}

/// `generators/frontier/post_works.py`.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_through_the_parcel_works_and_the_dead_letter_office() {
    the_base_kit_walks(FREIGHT, &[
        ((200.0, ROAD), "off the rails to the road"),
        ((1712.0, 1152.0), "in at the west door and up the parcels, over the first bin"),
        ((2190.0, 1152.0), "over the other bins"),
        ((4000.0, ROAD), "out by the east door"),
        ((1120.0, 1856.0), "back over the bins and down the shaft"),
        ((2500.0, 1856.0), "over the heap to the tube"),
        ((100.0, ROAD), "up the shaft and out by the west door"),
        ((2300.0, 944.0), "up the stair to the roof"),
        ((1700.0, 720.0), "by the letters to the rails"),
    ]);
}

/// The capsule waits for a traveler, and takes them from the office to the
/// rails.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_tube_takes_a_traveler_to_the_rails() {
    let mut sim = stage_at(FREIGHT);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    walk_to(&mut pad, ae::Vec2::new(along(FREIGHT, 2500.0), 1856.0)).expect("to the foot of the tube");
    drop(pad);
    let mut highest = f32::MAX;
    for _ in 0..60 * 8 {
        let at = sim.observation().player_pos;
        let ahead = along(FREIGHT, 2656.0) - at.0;
        sim.step(AgentAction { move_x: if ahead.abs() < 6.0 { 0.0 } else { ahead.signum() * 0.5 }, ..base() });
        highest = highest.min(sim.observation().player_pos.1);
    }
    assert!(highest < 720.0, "the capsule took the traveler to {highest}");
}

/// `generators/frontier/salt_works.py`. Nobody climbs the quarry's west wall:
/// a traveler who goes west takes the mine, or the buckets.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_over_the_salt_works_and_back_through_the_mine() {
    the_base_kit_walks(SALT, &[
        ((1340.0, ROAD), "over the blocks of both pans"),
        ((2700.0, 1216.0), "over the heaps and up to the roof of the drying house"),
        ((2930.0, 1856.0), "down into the quarry"),
        ((3580.0, ROAD), "up its steps"),
        ((2680.0, 1664.0), "back down, in to the chapel and up to its east gallery"),
        ((1500.0, ROAD), "along the mine and up the pump's shaft"),
        ((200.0, ROAD), "back over the pans"),
    ]);
}

#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn a_bucket_takes_a_traveler_from_the_quarry_to_the_rails() {
    let mut sim = stage_at(SALT);
    {
        let mut pad = Pad::new(&mut sim);
        the_base_kit(&mut pad);
        walk_to(&mut pad, ae::Vec2::new(along(SALT, 2930.0), 1856.0)).expect("to the foot of the quarry");
    }
    // The buckets go up on the west side of the chain.
    for frame in 0..60 * 10 {
        if sim.observation().on_ground && feet(&mut sim) < 1800.0 {
            break;
        }
        let ahead = along(SALT, 3012.0) - sim.observation().player_pos.0;
        sim.step(AgentAction { jump: frame % 50 == 0, jump_held: frame % 50 < 30, move_x: (ahead / 40.0).clamp(-1.0, 1.0), ..base() });
    }
    assert!(feet(&mut sim) < 1800.0, "she did not board: {:?}", sim.observation().player_pos);
    hold(&mut sim, 0.0, 60 * 20, "a bucket takes her up", |sim| feet(sim) < 790.0);
    for frame in 0..60 {
        sim.step(AgentAction { jump: frame == 0, jump_held: frame < 30, ..base() });
    }
    assert!((feet(&mut sim) - 720.0).abs() < 4.0, "she is on the rails: {:?}", sim.observation().player_pos);
}

/// `generators/frontier/salt_speedway.py`.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_goes_under_the_speedway_and_climbs_the_great_crystals() {
    the_base_kit_walks(SPEEDWAY, &[
        ((380.0, 768.0), "down to the road and up the timekeeper's tower"),
        ((1200.0, 1248.0), "onto the trestle"),
        ((1900.0, ROAD), "along the road to the crack"),
        ((1190.0, 2080.0), "down the crack and down the west crystal"),
        ((2400.0, 2080.0), "up both crystals, and down the shaft to the floor"),
        ((2900.0, ROAD), "up the shaft and out"),
        ((4000.0, ROAD), "to the east end"),
        ((200.0, ROAD), "back to the west end"),
    ]);
}

/// The sled goes from the west end of its rails to the east end. An arch takes
/// a rider who stands.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_rocket_sled_takes_a_rider_who_crouches_to_the_finish() {
    let ride = |crouches: bool| {
        let mut sim = stage_at(SPEEDWAY);
        {
            let mut pad = Pad::new(&mut sim);
            the_base_kit(&mut pad);
            walk_to(&mut pad, ae::Vec2::new(along(SPEEDWAY, 700.0), 1248.0)).expect("up to the sled's west end");
        }
        let sled = |sim: &mut Platformer2dSimHarness| {
            let world = sim.world_mut();
            let mut rooms = world.query::<&MovingPlatformSet>();
            let at = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == "rocket_sled")).expect("the sled").pos;
            at.x - along(SPEEDWAY, 0.0)
        };
        // Up on it while it stands there.
        for frame in 0..60 * 30 {
            if sim.observation().on_ground && feet(&mut sim) < 1220.0 {
                break;
            }
            let here = (sled(&mut sim) - 752.0).abs() < 1.0;
            let ahead = along(SPEEDWAY, 740.0) - sim.observation().player_pos.0;
            sim.step(AgentAction { jump: here && frame % 60 == 0, jump_held: here && frame % 60 < 30, move_x: (ahead / 40.0).clamp(-1.0, 1.0), ..base() });
        }
        assert!(feet(&mut sim) < 1220.0, "she did not board: {:?}", sim.observation().player_pos);
        let press = if crouches { 1.0 } else { 0.0 };
        for _ in 0..60 * 20 {
            sim.step(AgentAction { move_y: press, ..base() });
            if sled(&mut sim) > 3599.0 {
                break;
            }
        }
        sim.observation().player_pos.0 - along(SPEEDWAY, 0.0)
    };
    let (crouched, stood) = (ride(true), ride(false));
    assert!(crouched > 3500.0, "a rider who crouches is at {crouched}");
    assert!(stood < 1900.0, "a rider who stands is at {stood}");
}

/// The High Belt (`generators/frontier/high_belt.py`): up in the lift from the
/// mesa top over Dry Dock, round to the capital on Anthony Thracite's train,
/// and down to Civic Heights.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn a_traveler_goes_up_to_the_high_belt_and_rides_it_to_the_capital() {
    const HIGH: &str = "frontier_high_line";
    // The middle of the first coach at the two ends, and the lift at the second.
    const WEST: f32 = 1804.0;
    const EAST: f32 = 13804.0;
    const LIFT: f32 = 12406.0;
    let press = |sim: &mut Platformer2dSimHarness| {
        sim.step(AgentAction { interact: true, interact_held: true, ..base() });
    };
    let mut sim = fixed_60hz_room_sim("frontier_saddle_lookout");
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    hold(&mut sim, 1.0, 120, "the lift is on the mesa top", |sim| sim.observation().player_pos.0 >= 155.0);
    press(&mut sim);
    hold(&mut sim, 0.0, 120, "the lift goes up", |sim| sim.observation().active_room == "frontier_high_belt");
    hold(&mut sim, 1.0, 900, "the deck goes to the coach", |sim| sim.observation().player_pos.0 >= WEST);
    wait_for_the_train(&mut sim, HIGH, WEST);
    sim.step(AgentAction { jump: true, jump_held: true, ..base() });
    sim.step_n(base(), 50);
    let floor = |sim: &mut Platformer2dSimHarness| car(sim, HIGH, "coach_1").0 .1 - 8.0;
    assert!((feet(&mut sim) - floor(&mut sim)).abs() < 2.0, "she stands in the coach: feet {}", feet(&mut sim));
    let mut tick = 0;
    while { let ((x, _), moved) = car(&mut sim, HIGH, "coach_1"); (x - EAST).abs() > 1.0 || moved != 0.0 } {
        sim.step(base());
        tick += 1;
        assert!(tick < 60 * 90, "the train goes to the capital");
    }
    assert!((feet(&mut sim) - floor(&mut sim)).abs() < 2.0, "she is still in the coach: feet {}", feet(&mut sim));
    // Off the coach to the deck, and along it to the lift.
    sim.step(AgentAction { move_y: 1.0, jump: true, jump_held: true, ..base() });
    sim.step_n(base(), 30);
    hold(&mut sim, -1.0, 900, "the deck goes to the lift", |sim| sim.observation().player_pos.0 <= LIFT);
    press(&mut sim);
    hold(&mut sim, 0.0, 120, "the lift goes down", |sim| sim.observation().active_room == "frontier_capital_heights");
}

/// From the coaling halt to the flag on the coal moon (`high_belt.coal_works`):
/// the tower, a bucket, the rim of the bin, the belt that runs against her, and
/// the mine with its seam of coal.
#[test]
#[ignore = "dev check: run when you change a stretch of the railway or the way through it"]
fn the_base_kit_climbs_from_the_coaling_halt_to_the_top_of_the_coal_moon() {
    const MOON: f32 = 9000.0;
    let mut sim = fixed_60hz_room_sim("frontier_high_belt");
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    put_feet_on(sim.world_mut(), ae::Vec2::new(8100.0, 1020.0));
    sim.step_n(base(), 10);
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(8200.0, 828.0)).expect("up the landings");
    for frame in 0..60 * 12 {
        if sim.observation().on_ground && feet(&mut sim) < 800.0 {
            break;
        }
        let ahead = 8290.0 - sim.observation().player_pos.0;
        sim.step(AgentAction { jump: frame % 50 == 0, jump_held: frame % 50 < 30, move_x: (ahead / 40.0).clamp(-1.0, 1.0), ..base() });
    }
    assert!(feet(&mut sim) < 800.0, "she did not board: {:?}", sim.observation().player_pos);
    hold(&mut sim, 0.0, 60 * 10, "a bucket takes her up", |sim| feet(sim) < 575.0);
    for frame in 0..45 {
        sim.step(AgentAction { move_x: 1.0, jump: frame == 0, jump_held: frame < 20, ..base() });
    }
    assert!((feet(&mut sim) - 562.0).abs() < 4.0, "she is on the rim of the bin: {:?}", sim.observation().player_pos);
    hold(&mut sim, 1.0, 60 * 20, "she outruns the belt", |sim| sim.observation().player_pos.0 >= MOON + 500.0);
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(MOON + 720.0, 390.0)).expect("up to the second gallery");
    for frame in 0..60 * 10 {
        if sim.observation().player_pos.0 < MOON + 600.0 {
            break;
        }
        sim.step(AgentAction { move_x: -1.0, attack: frame % 30 == 0, attack_held: frame % 30 < 4, ..base() });
    }
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(MOON + 780.0, 220.0)).expect("out of the shaft to the flag");
}
