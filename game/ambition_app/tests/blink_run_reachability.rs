//! Scout's quick blink keeps its direction after release in the home game.

use crate::common::{base, fixed_60hz_sim};
use ambition_app::AgentAction;

#[test]
fn a_released_native_blink_keeps_its_direction_in_the_hub() {
    let mut sim = fixed_60hz_sim();
    for _ in 0..45 {
        sim.step(base());
    }
    sim.step(AgentAction { move_x: 1.0, blink: true, blink_held: true, ..base() });
    let released = sim.step(AgentAction { move_x: 1.0, blink_released: true, ..base() });
    for _ in 0..12 {
        sim.step(AgentAction { move_x: -1.0, ..base() });
    }
    let after = sim.observation();
    assert!(after.player_pos.0 > released.player_pos.0 + 105.0, "Scout did not blink along his committed aim");
    assert_eq!(after.resets, released.resets);
}
