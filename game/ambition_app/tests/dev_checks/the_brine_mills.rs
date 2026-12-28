#![cfg(feature = "rl_sim")]
//! The brine mills (`generators/frontier/brine_mills.py`) are a way on foot
//! between Copper Ward and Halfway Siding: by the great wheel and the ropeway
//! over the lagoon, or over the casks that float on it. With the high country
//! and the railway they close the ring round the Frontier. All of it is passed
//! with the base kit.

use crate::common::fixed_60hz_room_sim;
use crate::common::walk::{put_feet_on, the_base_kit, walk_through, walk_through_zone, walk_to, Pad, Press, Walker as _};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::world::collision::MovingPlatformSet;

const MILLS: &str = "frontier_brine_mills";
const WARD: &str = "frontier_capital_copper_ward";
const STATION: &str = "frontier_siding_station";
/// The shore, and the galleries of the first two mills.
const SHORE: f32 = 1216.0;
const GALLERY_1: f32 = 544.0;
const GALLERY_2: f32 = 672.0;

/// Where the player's feet are, and if it stands.
fn feet(pad: &mut Pad) -> (f32, f32, bool) {
    let seen = pad.sim.observation();
    (seen.player_pos.0, seen.player_pos.1 + seen.player_size.1 / 2.0, seen.on_ground)
}

/// The middle of a platform's top.
fn top_of(pad: &mut Pad, id: &str) -> (f32, f32) {
    let world = pad.sim.world_mut();
    let mut rooms = world.query::<&MovingPlatformSet>();
    let car = rooms.iter(world).find_map(|set| set.0.iter().find(|car| car.id == id)).unwrap_or_else(|| panic!("the platform {id}"));
    (car.pos.x, car.pos.y - car.size.y / 2.0)
}

/// Steer to `x`, with a jump when `jumps` says, until `done` or for `seconds`.
fn steer(pad: &mut Pad, what: &str, seconds: usize, mut x: impl FnMut(&mut Pad) -> f32, jumps: impl Fn(f32, f32) -> bool, done: impl Fn(f32, f32, bool) -> bool) {
    for _ in 0..60 * seconds {
        let (at, y, stands) = feet(pad);
        if done(at, y, stands) {
            return;
        }
        let ahead = x(pad) - at;
        pad.step(Press {
            axis: if ahead.abs() > 5.0 { ahead.signum() } else { 0.0 },
            jump_pressed: stands && jumps(at, y),
            jump_held: true,
            ..Press::default()
        });
    }
    panic!("{what}: at {:?} in {}", feet(pad), pad.sim.observation().active_room);
}

fn wait_until(pad: &mut Pad, what: &str, seconds: usize, mut ready: impl FnMut(&mut Pad) -> bool) {
    for _ in 0..60 * seconds {
        if ready(pad) {
            return;
        }
        pad.step(Press::default());
    }
    panic!("{what}: at {:?}", feet(pad));
}

/// From stand to stand over `casks`, each jump begun at the edge.
fn over_the_casks(pad: &mut Pad, casks: &[&str], bank: f32) {
    for id in casks {
        let (x, _) = top_of(pad, id);
        let from = feet(pad).0;
        let way = (x - from).signum();
        // The edge that she jumps from: a cask is 72 wide, and the raft 160.
        steer(pad, id, 6, |_| x, |at, _| (x - at) * way < 150.0,
              |at, y, stands| (at - x).abs() < 30.0 && stands && y < SHORE + 22.0);
    }
    // The bank, or the first walk over it.
    let way = (bank - feet(pad).0).signum();
    steer(pad, "the bank", 6, |_| bank, |_, y| y > SHORE + 1.0,
          |at, y, stands| (bank - at) * way < 10.0 && stands && y < SHORE + 2.0);
}

/// On to the raft when it is near, off it when it is at the far side.
fn over_the_raft(pad: &mut Pad, first: &str, last: &str, bank: f32) {
    over_one(pad, first);
    let way = (bank - feet(pad).0).signum();
    let from = feet(pad).0;
    wait_until(pad, "the raft comes", 20, |pad| (top_of(pad, "mill_raft").0 - from) * way < 185.0);
    steer(pad, "onto the raft", 5, |pad| top_of(pad, "mill_raft").0, |_, _| true, |at, y, stands| (at - from).abs() > 70.0 && stands && y < SHORE + 22.0);
    let (far, _) = top_of(pad, last);
    wait_until(pad, "the raft goes over", 20, |pad| (far - top_of(pad, "mill_raft").0) * way < 175.0);
    over_the_casks(pad, &[last], bank);
}

fn over_one(pad: &mut Pad, id: &str) {
    let (x, _) = top_of(pad, id);
    let way = (x - feet(pad).0).signum();
    steer(pad, id, 6, |_| x, |at, _| (x - at) * way < 150.0, |at, y, stands| (at - x).abs() < 20.0 && stands && y < SHORE + 22.0);
}

#[test]
#[ignore = "dev check: run when you change the rooms of the brine mills"]
fn the_wheel_and_the_ropeway_go_east() {
    let mut sim = fixed_60hz_room_sim(WARD);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(3900.0, 640.0));
    walk_through_zone(&mut pad, MILLS, &format!("{WARD}_east")).unwrap();
    walk_to(&mut pad, ae::Vec2::new(1700.0, SHORE)).unwrap();
    // The tubs scoop up who stands under the wheel, or she hops in.
    let tub = |pad: &mut Pad| {
        let (x, y, _) = feet(pad);
        (1..=8).map(|n| top_of(pad, &format!("wheel_tub_{n}"))).filter(|(at, top)| (at - x).abs() < 60.0 && (top - y).abs() < 80.0).map(|(at, _)| at).next()
    };
    steer(&mut pad, "into a tub", 20, |pad| tub(pad).unwrap_or(1700.0), |_, y| y > SHORE - 2.0, |_, y, stands| stands && y < SHORE - 60.0);
    steer(&mut pad, "up to the landing", 20, |pad| if feet(pad).1 < 620.0 && feet(pad).0 > 1700.0 { 1990.0 } else { tub(pad).unwrap_or(1990.0) },
          |x, y| y < 640.0 && x > 1770.0, |_, y, stands| stands && (y - GALLERY_1).abs() < 2.0);
    walk_to(&mut pad, ae::Vec2::new(2400.0, GALLERY_1)).unwrap();
    // The two pans pass in the middle, and each keeps its own rider.
    let pan = |pad: &mut Pad, near: f32| ["ropeway_pan_1", "ropeway_pan_2"].into_iter().find(|id| (top_of(pad, id).0 - near).abs() < 30.0);
    wait_until(&mut pad, "a pan comes", 20, |pad| pan(pad, 2496.0).is_some());
    let mine = pan(&mut pad, 2496.0).unwrap();
    steer(&mut pad, "into the pan", 4, |pad| top_of(pad, mine).0, |_, y| y < GALLERY_1 + 1.0, |x, y, stands| x > 2440.0 && stands && y > GALLERY_1 + 4.0);
    wait_until(&mut pad, "the pan goes over", 20, |pad| top_of(pad, mine).0 > 3600.0);
    assert!(feet(&mut pad).0 > 3540.0, "she rides it: {:?}", feet(&mut pad));
    steer(&mut pad, "onto the second gallery", 5, |_| 3800.0, |_, y| y > GALLERY_2 + 1.0, |x, y, stands| x > 3740.0 && stands && (y - GALLERY_2).abs() < 2.0);
    // Down the stair, over the second lagoon, up the cliff and to the siding.
    walk_to(&mut pad, ae::Vec2::new(4130.0, SHORE)).unwrap();
    over_the_raft(&mut pad, "mill_cask_7", "mill_cask_8", 5010.0);
    walk_to(&mut pad, ae::Vec2::new(5900.0, 768.0)).unwrap();
    walk_through(&mut pad, STATION).unwrap();
}

#[test]
#[ignore = "dev check: run when you change the rooms of the brine mills"]
fn the_casks_go_west() {
    let mut sim = fixed_60hz_room_sim(STATION);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    walk_through_zone(&mut pad, MILLS, "station_west").unwrap();
    walk_to(&mut pad, ae::Vec2::new(4990.0, SHORE)).unwrap();
    over_the_raft(&mut pad, "mill_cask_8", "mill_cask_7", 4100.0);
    walk_to(&mut pad, ae::Vec2::new(3645.0, SHORE)).unwrap();
    over_the_casks(&mut pad, &["mill_cask_6", "mill_cask_5", "mill_cask_4", "mill_cask_3", "mill_cask_2", "mill_cask_1"], 2440.0);
    walk_through(&mut pad, WARD).unwrap();
}

/// The coin over the arms of the third mill is for who rides them.
#[test]
#[ignore = "dev check: run when you change the rooms of the brine mills"]
fn the_arms_of_the_third_mill_lift_a_rider() {
    let mut sim = fixed_60hz_room_sim(MILLS);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(5070.0, 896.0));
    // The height of the arm's west tip.
    let tip = |pad: &mut Pad| {
        let world = pad.sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let arms = rooms.iter(world).find_map(|set| set.0.iter().find(|car| car.id == "mill_3_arms")).expect("the arms");
        arms.pos.y - arms.angle().sin() * arms.size.x * 0.5
    };
    wait_until(&mut pad, "the tip comes down", 10, |pad| tip(pad) > 835.0);
    steer(&mut pad, "onto the arm", 5, |_| 5150.0, |_, y| y > 890.0, |x, y, stands| x > 5125.0 && stands && y < 880.0);
    wait_until(&mut pad, "the arm lifts her", 10, |pad| feet(pad).1 < 720.0 && feet(pad).2);
}

/// From the shore through the cracked wall, and up the shaft to the plateau.
#[test]
#[ignore = "dev check: run when you change the rooms of the brine mills"]
fn the_cellar_goes_up_to_the_plateau() {
    let mut sim = fixed_60hz_room_sim(MILLS);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    put_feet_on(pad.sim.world_mut(), ae::Vec2::new(6000.0, SHORE));
    walk_to(&mut pad, ae::Vec2::new(6700.0, 768.0)).unwrap();
}
