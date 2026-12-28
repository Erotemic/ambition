#![cfg(feature = "rl_sim")]
//! The high country (`generators/frontier/high_country.py`) is a way on foot
//! between Dry Dock's lookout and the Capital: over the canyon on the rock's
//! breath, or through the cave under it, and by the flume or the bed below.
//! All of it is passed with the base kit.

use crate::common::walk::{put_feet_on, stand_at_the_arrival, the_base_kit, walk_through, walk_through_zone, walk_to, Pad, Press, Walker as _};
use crate::common::fixed_60hz_room_sim;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::world::collision::MovingPlatformSet;

const HIGH: &str = "frontier_high_country";
const LOOKOUT: &str = "frontier_saddle_lookout";
const TERMINUS: &str = "frontier_capital_terminus";
const BELT: &str = "frontier_belt";
/// The canyon's floor and the cave's, and the table's top.
const LOW: f32 = 1424.0;
const TABLE: f32 = 512.0;

/// Where the player's feet are, and if it stands.
fn feet(pad: &mut Pad) -> (f32, f32, bool) {
    let seen = pad.sim.observation();
    (seen.player_pos.0, seen.player_pos.1 + seen.player_size.1 / 2.0, seen.on_ground)
}

/// Steer to `x`, with a jump on each frame that `jumps` says, until `done`.
fn steer(pad: &mut Pad, what: &str, x: f32, jumps: impl Fn(f32, f32) -> bool, done: impl Fn(f32, f32, bool) -> bool) {
    for _ in 0..60 * 20 {
        let (at, y, stands) = feet(pad);
        if done(at, y, stands) {
            return;
        }
        let ahead = x - at;
        pad.step(Press {
            axis: if ahead.abs() > 5.0 { ahead.signum() } else { 0.0 },
            jump_pressed: stands && jumps(at, y),
            jump_held: true,
            ..Press::default()
        });
    }
    panic!("{what}: at {:?} in {}", feet(pad), pad.sim.observation().active_room);
}

/// Over the canyon from vent to vent: steer over each vent, and fall on it
/// until it throws.
fn over_the_canyon(pad: &mut Pad, vents: &[f32], rim: f32, top: f32) {
    for &vent in vents {
        let (mut last, mut fell, mut thrown) = (feet(pad).1, false, false);
        for _ in 0..60 * 6 {
            let (x, y, _) = feet(pad);
            assert!(y < 1100.0, "she fell past the vent at {vent}: {:?}", feet(pad));
            fell |= y > last || (x - vent).abs() < 40.0;
            thrown = fell && last - y > 12.0 && (x - vent).abs() < 60.0;
            if thrown {
                break;
            }
            last = y;
            let ahead = vent - x;
            pad.step(Press { axis: if ahead.abs() > 5.0 { ahead.signum() } else { 0.0 }, ..Press::default() });
        }
        assert!(thrown, "the vent at {vent} throws her: {:?}", feet(pad));
    }
    steer(pad, "the far rim", rim, |_, _| false, |x, y, stands| (x - rim).abs() < 60.0 && stands && (y - top).abs() < 4.0);
}

#[test]
#[ignore = "dev check: run when you change the rooms of the high country"]
fn the_rocks_breath_carries_the_base_kit_over_the_canyon_both_ways() {
    let mut sim = fixed_60hz_room_sim(LOOKOUT);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(1200.0, 384.0));
    walk_through_zone(&mut pad, HIGH, "lookout_east").unwrap();
    over_the_canyon(&mut pad, &[648.0, 936.0, 1256.0, 1576.0, 1896.0, 2184.0], 2330.0, 896.0);
    over_the_canyon(&mut pad, &[2184.0, 1896.0, 1576.0, 1256.0, 936.0, 648.0], 580.0, 1024.0);
    walk_through(&mut pad, LOOKOUT).unwrap();
}

#[test]
#[ignore = "dev check: run when you change the rooms of the high country"]
fn the_cave_goes_from_the_canyon_to_the_capital() {
    let mut sim = fixed_60hz_room_sim(HIGH);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(2000.0, LOW));
    // Against the wind: she jumps each jet.
    steer(&mut pad, "along the tunnel", 3700.0, |x, _| [2560.0, 2960.0, 3360.0].iter().any(|jet| (jet - 50.0..jet - 20.0).contains(&x)),
          |x, _, _| x > 3650.0);
    walk_to(&mut pad, ae::Vec2::new(5200.0, LOW)).unwrap();
    walk_to(&mut pad, ae::Vec2::new(6300.0, LOW)).unwrap();
    walk_through(&mut pad, TERMINUS).unwrap();
    walk_through(&mut pad, HIGH).unwrap();
    walk_to(&mut pad, ae::Vec2::new(5200.0, LOW)).unwrap();
}

#[test]
#[ignore = "dev check: run when you change the rooms of the high country"]
fn the_chimney_joins_red_mesa_to_the_table() {
    let mut sim = fixed_60hz_room_sim(BELT);
    stand_at_the_arrival(sim.world_mut(), "frontier_belt_red_mesa");
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(5.0 * 4096.0 + 1660.0, 192.0));
    walk_through(&mut pad, HIGH).unwrap();
    walk_to(&mut pad, ae::Vec2::new(4600.0, TABLE)).unwrap();
    walk_through(&mut pad, BELT).unwrap();
}

/// From the table along the flume: over the gap on the trolley, and over the
/// soft boards without a stop.
#[test]
#[ignore = "dev check: run when you change the rooms of the high country"]
fn the_flume_goes_down_to_the_capital() {
    let mut sim = fixed_60hz_room_sim(HIGH);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(5600.0, TABLE));
    steer(&mut pad, "to the gap", 6660.0, |_, _| false, |x, _, stands| x > 6650.0 && stands);
    let trolley = |pad: &mut Pad| {
        let world = pad.sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        rooms.iter(world).find_map(|set| set.0.iter().find(|car| car.id == "flume_trolley")).expect("the trolley").pos.x
    };
    for _ in 0..60 * 20 {
        if trolley(&mut pad) < 6800.0 { break }
        pad.step(Press::default());
    }
    steer(&mut pad, "onto the trolley", 6790.0, |x, _| x > 6660.0, |x, y, stands| x > 6720.0 && stands && (y - 536.0).abs() < 4.0);
    for _ in 0..60 * 20 {
        if trolley(&mut pad) > 7120.0 { break }
        pad.step(Press::default());
    }
    assert!((feet(&mut pad).1 - 536.0).abs() < 4.0, "she rides it: {:?}", feet(&mut pad));
    steer(&mut pad, "off the trolley and over the soft boards", 8300.0, |_, y| (y - 536.0).abs() < 4.0,
          |x, y, stands| x > 8280.0 && stands && (y - 560.0).abs() < 4.0);
    walk_through(&mut pad, TERMINUS).unwrap();
}

/// Who falls into the rain's pool, or the spring, can jump out of it.
#[test]
#[ignore = "dev check: run when you change the rooms of the high country"]
fn each_pool_lets_a_traveler_out() {
    let mut sim = fixed_60hz_room_sim(HIGH);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    for ((from, floor), (to, bank)) in [((8655.0, 1008.0), (8760.0, 976.0)), ((8345.0, 1008.0), (8240.0, 976.0)), ((4500.0, 1456.0), (4680.0, LOW))] {
        put_feet_on(pad.sim.world_mut(), ae::Vec2::new(from, floor));
        steer(&mut pad, "out of the pool", to, |_, y| y > bank + 4.0, |x, y, stands| (x - to).abs() < 40.0 && stands && (y - bank).abs() < 4.0);
    }
}
