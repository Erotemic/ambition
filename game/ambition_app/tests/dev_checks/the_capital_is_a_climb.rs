#![cfg(feature = "rl_sim")]
//! The capital's wards (`generators/frontier/capital_wards.py`) are one city:
//! a traveler with the base kit climbs from the desert road to the Civic
//! Heights and comes back, and no way between two wards is a door.

use crate::common::walk::{put_feet_on, stand_at_the_arrival, the_base_kit, walk_through, walk_through_zone, walk_to, Pad, Press, Walker as _};
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::AgentAction;
use ambition_platformer2d::engine_core as ae;

const BELT: &str = "frontier_belt";
const LOWER: &str = "frontier_capital_lower_wards";
const EAST: &str = "frontier_capital_east_ward";
const SOUTH: &str = "frontier_capital_south_ward";
const RAIL: &str = "frontier_capital_rail_workers";
const HEIGHTS: &str = "frontier_capital_heights";
/// The trestle's floor in each ward.
const TRESTLE: f32 = 413.0;

enum Leg {
    To(f32, f32),
    Over(&'static str, &'static str),
    Door(&'static str),
    /// The ladder at `x` from the floor at the first height to the second.
    Climb(f32, f32, f32),
}
use Leg::{Climb, Door, Over, To};

fn go(pad: &mut Pad, legs: &[Leg]) {
    for leg in legs {
        let (way, walked) = match leg {
            To(x, y) => (format!("to {x}, {y}"), walk_to(pad, ae::Vec2::new(*x, *y))),
            Over(room, zone) => (format!("over `{zone}`"), walk_through_zone(pad, room, zone)),
            Door(room) => (format!("to `{room}`"), walk_through(pad, room)),
            Climb(x, from, to) => (format!("the ladder at {x} from {from} to {to}"), climb(pad, *x, *from, *to)),
        };
        walked.unwrap_or_else(|why| panic!("{way}: {why}"));
    }
}

/// The routes of the walker have no ladders: it walks to the ladder, and
/// holds the stick along it. Down at the top of a ladder is a crouch, so it
/// takes the ladder with a touch of up; it jumps off where it wants to stand.
fn climb(pad: &mut Pad, x: f32, from: f32, to: f32) -> Result<usize, String> {
    let walked = walk_to(pad, ae::Vec2::new(x, from))?;
    let rises = to < from;
    let mut let_go = false;
    for frame in 0..60 * 12 {
        let seen = pad.sim.observation();
        let feet = seen.player_pos.1 + seen.player_size.1 / 2.0;
        if seen.on_ground && (feet - to).abs() < 10.0 && frame > 10 {
            return Ok(walked + frame);
        }
        let there = let_go || if rises { feet < to - 4.0 } else { feet > to - 4.0 };
        let takes = !rises && frame < 8;
        let ahead = x - seen.player_pos.0;
        pad.step(Press {
            axis: if ahead.abs() > 6.0 { ahead.signum() * 0.4 } else { 0.0 },
            up: takes || (rises && !there),
            down: !rises && !takes && !there,
            jump_pressed: there && !let_go,
            ..Press::default()
        });
        let_go = there;
    }
    Err(format!("still at {:?}", pad.sim.observation().player_pos))
}

#[test]
#[ignore = "dev check: run when you change the wards of the Western capital"]
fn the_base_kit_climbs_the_capital_from_the_desert_road_to_the_heights() {
    let mut sim = fixed_60hz_room_sim(BELT);
    stand_at_the_arrival(sim.world_mut(), "frontier_capital_desert_ladder");
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    go(&mut pad, &[
        Door(LOWER),
        Climb(240.0, 3140.0, 2639.0),
        Climb(500.0, 2630.0, 2002.0),
        Climb(500.0, 1990.0, 1360.0),
        Over(EAST, "frontier_capital_lower_wards_east_stair"),
        Over(SOUTH, "frontier_capital_east_ward_east_street"),
        Climb(2969.0, 2600.0, 2100.0),
        Climb(3000.0, 2090.0, 1813.0),
        Climb(2650.0, 1805.0, 1323.0),
        Climb(2420.0, 1315.0, TRESTLE),
        To(690.0, 895.0),
        Over(RAIL, "frontier_capital_south_ward_east_trestle"),
        Door(HEIGHTS),
    ]);
}

#[test]
#[ignore = "dev check: run when you change the wards of the Western capital"]
fn the_base_kit_comes_down_from_the_heights_by_the_trestle() {
    let mut sim = fixed_60hz_room_sim(HEIGHTS);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    go(&mut pad, &[
        Door(RAIL),
        Over(SOUTH, "frontier_capital_rail_workers_west_trestle"),
        Over(EAST, "frontier_capital_south_ward_west_trestle"),
        Over(LOWER, "frontier_capital_east_ward_west_trestle"),
        Climb(960.0, TRESTLE - 10.0, 850.0),
        To(1500.0, 1350.0),
        Climb(500.0, 1350.0, 2002.0),
        Climb(500.0, 1990.0, 2639.0),
        Door(BELT),
    ]);
}

/// The lift waits at the street, and takes who stands on it to the trestle.
#[test]
#[ignore = "dev check: run when you change the wards of the Western capital"]
fn the_public_lift_goes_from_the_street_to_the_trestle() {
    let mut sim = fixed_60hz_room_sim(SOUTH);
    put_feet_on(sim.world_mut(), ae::Vec2::new(3984.0, 2608.0));
    let mut highest = f32::MAX;
    for _ in 0..60 * 12 {
        sim.step(AgentAction { ..base() });
        let seen = sim.observation();
        highest = highest.min(seen.player_pos.1 + seen.player_size.1 / 2.0);
    }
    assert!((highest - TRESTLE).abs() < 4.0, "the lift took her to {highest}");
}
