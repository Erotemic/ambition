//! The training dummy: a body that does one thing, so a person can practise
//! against it.
//!
//! It decides from the snapshot alone and holds no state, so a rewind replays
//! it exactly.

use super::BrainSnapshot;
use crate::actor::control::ActorControlFrame;
use ambition_platformer2d_core::LocalAxes;

/// A foe nearer than this makes a guarding dummy raise its shield (px). Past
/// it the guard comes down and refills.
const GUARD_RANGE: f32 = 150.0;

/// The one thing a training dummy does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum DummyHabit {
    /// Stay down: a crouching target.
    #[default]
    Crouch,
    /// Jump each time it lands.
    Jump,
    /// Hold the shield while a foe is near.
    Guard,
    /// Press a jab on the first tick it can: what beats it was not safe, or
    /// left a gap.
    Jab,
    /// Stand, and hold the stick toward its foe through every hit.
    InfluenceIn,
    /// Stand, and hold the stick away from its foe through every hit.
    InfluenceOut,
}

pub(super) fn tick_dummy(habit: DummyHabit, snapshot: &BrainSnapshot, out: &mut ActorControlFrame) {
    *out = ActorControlFrame::neutral();
    let foe = snapshot.target_delta_local();
    let toward = if foe.x < 0.0 { -1.0 } else { 1.0 };
    let stunned = snapshot.stun_remaining > 0.0;
    if !stunned && snapshot.target_alive {
        out.facing = snapshot.face_toward(foe.x);
    }
    match habit {
        DummyHabit::Crouch if !stunned && snapshot.actor_on_ground => out.locomotion = LocalAxes::Y,
        DummyHabit::Jump if !stunned => {
            out.set_jump_pressed(snapshot.actor_on_ground);
            out.set_jump_held(true);
        }
        DummyHabit::Guard => {
            out.set_shield_held(snapshot.target_alive && foe.x.abs().max(foe.y.abs()) <= GUARD_RANGE);
        }
        DummyHabit::Jab => out.set_melee_pressed(!stunned && snapshot.own_move.is_none()),
        DummyHabit::InfluenceIn if stunned => out.locomotion = LocalAxes::new(toward, 0.0),
        DummyHabit::InfluenceOut if stunned => out.locomotion = LocalAxes::new(-toward, 0.0),
        _ => {}
    }
}
