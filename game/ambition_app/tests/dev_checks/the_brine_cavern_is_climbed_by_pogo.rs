#![cfg(feature = "rl_sim")]
//! The salt mine's brine cavern (`BRINE_*` in the intro generator) is
//! climbed with level 1's kit: a jump from the floor clears the first salt
//! crystal, a pogo off it reaches the second, and a pogo off that clears the
//! salt-cutters' shelf. The heights were authored from a pogo's rise of about
//! 115 and a jump's of 88; this measures them in the room.

use crate::common::walk::{the_designed_kit, Pad};
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::AgentAction;

const CAVERN: &str = "intro_salt_cavern";
const FLOOR: f32 = 528.0;
/// (middle x, top) of each crystal: 64 wide from `BRINE_CRYSTALS`.
const CRYSTALS: [(f32, f32); 2] = [(230.0, 466.0), (300.0, 334.0)];
const SHELF_TOP: f32 = 288.0;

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
#[ignore = "dev check: run when you change the brine cavern of the salt mine"]
fn the_brine_cavern_is_climbed_by_pogo_to_the_shelf() {
    let mut sim = fixed_60hz_room_sim(CAVERN);
    sim.step_n(base(), 30);
    the_designed_kit(&mut Pad::new(&mut sim));
    let half = sim.observation().player_size.1 / 2.0;

    sim.teleport_player((380.0, FLOOR - half));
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
        // Let a crystal that broke on the way down grow back.
        sim.step_n(base(), 300);
    }
    assert!(apexes[0] < CRYSTALS[1].1 + 16.0, "a pogo off the first crystal does not reach the second: feet at {:.0}", apexes[0]);
    assert!(apexes[1] < SHELF_TOP, "a pogo off the second crystal does not clear the shelf: feet at {:.0}", apexes[1]);
}

/// The surveyors' chimney (`CHIMNEY_*`): from the dip's floor (448) a jump
/// clears its first crystal, a pogo off that reaches the second in the
/// chimney's funnel, and a pogo off the second lands on the niche, where
/// the gate authorization device is.
#[test]
#[ignore = "dev check: run when you change the brine cavern of the salt mine"]
fn the_surveyors_chimney_is_climbed_by_pogo_to_the_niche() {
    const DIP: f32 = 448.0;
    const CHIMNEY: [(f32, f32); 2] = [(3208.0, 384.0), (3280.0, 250.0)];
    const NICHE_TOP: f32 = 112.0;
    let mut sim = fixed_60hz_room_sim("intro_salt_run");
    sim.step_n(base(), 30);
    the_designed_kit(&mut Pad::new(&mut sim));
    let half = sim.observation().player_size.1 / 2.0;

    sim.teleport_player((3140.0, DIP - half));
    sim.step_n(base(), 20);
    let jump = highest_feet(&mut sim, 60, |frame| AgentAction { jump: frame == 0, jump_held: frame < 30, ..base() });
    eprintln!("a jump from the dip: feet at {jump:.0} (the first crystal's top {})", CHIMNEY[0].1);
    assert!(jump < CHIMNEY[0].1 - 12.0, "a jump barely clears the chimney's first crystal: feet at {jump:.0}");

    let mut apexes = Vec::new();
    for (x, top) in CHIMNEY {
        sim.teleport_player((x, top - half - 24.0));
        let apex = highest_feet(&mut sim, 60, |_| AgentAction { pogo: true, ..base() });
        eprintln!("a pogo off the chimney crystal at {x:.0}, top {top:.0}: feet at {apex:.0}");
        apexes.push(apex);
        // The crystals break and come back after four seconds; a strike
        // on the way down can break the next one.
        sim.step_n(base(), 300);
    }
    assert!(apexes[0] < CHIMNEY[1].1 + 16.0, "a pogo off the first does not reach the second: feet at {:.0}", apexes[0]);
    assert!(apexes[1] < NICHE_TOP, "a pogo off the second does not reach the niche: feet at {:.0}", apexes[1]);
}
