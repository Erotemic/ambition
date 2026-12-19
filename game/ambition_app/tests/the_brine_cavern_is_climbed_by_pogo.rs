#![cfg(feature = "rl_sim")]
//! The salt mine's brine cavern (`BRINE_*` in the intro generator) is
//! climbed with level 1's kit: a jump from the floor clears the first salt
//! crystal, a pogo off it reaches the second, and a pogo off that clears the
//! salt-cutters' shelf. The heights were authored from a pogo's rise of about
//! 115 and a jump's of 88; this measures them in the room.

use crate::common::walk::{the_designed_kit, Pad};
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::AgentAction;

const ROOM: &str = "intro_salt_run";
const FLOOR: f32 = 400.0;
/// (middle x, top) of each crystal: 64 wide from `BRINE_CRYSTALS`.
const CRYSTALS: [(f32, f32); 2] = [(4196.0, 338.0), (4296.0, 206.0)];
const SHELF_TOP: f32 = 160.0;

/// The highest the player's feet go over the next `frames`, pressing `press`.
fn highest_feet(sim: &mut ambition_app::Platformer2dSimHarness, frames: usize, press: impl Fn(usize) -> AgentAction) -> f32 {
    let half = sim.observation().player_size.1 / 2.0;
    let mut top = f32::MAX;
    for frame in 0..frames {
        let o = sim.step(press(frame));
        top = top.min(o.player_pos.1 + half);
    }
    top
}

#[test]
fn the_brine_cavern_is_climbed_by_pogo_to_the_shelf() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    the_designed_kit(&mut Pad::new(&mut sim));
    let half = sim.observation().player_size.1 / 2.0;

    sim.teleport_player((4120.0, FLOOR - half));
    sim.step_n(base(), 20);
    let jump = highest_feet(&mut sim, 60, |frame| AgentAction { jump: frame == 0, jump_held: frame < 30, ..base() });
    eprintln!("a jump from the floor: feet at {jump:.0} (the first crystal's top {})", CRYSTALS[0].1);
    // A jump at its full height, beside the crystal, must not be the only
    // way: 12 to spare (at 322 a full jump cleared it by 5).
    assert!(jump < CRYSTALS[0].1 - 12.0, "a jump barely clears the first crystal: feet at {jump:.0}");

    let mut apexes = Vec::new();
    for (x, top) in CRYSTALS {
        sim.teleport_player((x, top - half - 24.0));
        let apex = highest_feet(&mut sim, 60, |_| AgentAction { pogo: true, ..base() });
        eprintln!("a pogo off the crystal at {x:.0}, top {top:.0}: feet at {apex:.0}");
        apexes.push(apex);
        sim.step_n(base(), 60);
    }
    assert!(apexes[0] < CRYSTALS[1].1 + 16.0, "a pogo off the first crystal does not reach the second: feet at {:.0}", apexes[0]);
    assert!(apexes[1] < SHELF_TOP, "a pogo off the second crystal does not clear the shelf: feet at {:.0}", apexes[1]);
}
