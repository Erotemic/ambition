//! The particle cues that bosses name (`ambition.feedback.cue`). A module says
//! what happened; `particle_looks` says how it looks.

use ambition_combat_port::{Cue, CuePort};
use ambition_extension_sdk::{Fault, Invocation};
use bevy_math::Vec2;

pub const HEAVY_STEP: &str = "heavy_step";
pub const HEAVY_LANDING: &str = "heavy_landing";
pub const HEAVY_PUSH: &str = "heavy_push";
pub const HEAVY_SKID: &str = "heavy_skid";
pub const WALL_CRASH: &str = "wall_crash";
pub const GROUND_WAVE: &str = "ground_wave";
pub const RUBBLE_TRICKLE: &str = "rubble_trickle";
pub const ROCK_BREAK: &str = "rock_break";
pub const MINION_ARRIVE: &str = "minion_arrive";
pub const SMOKE_BOMB: &str = "smoke_bomb";
pub const MACHINE_SMOKE: &str = "machine_smoke";
pub const ELECTRIC_ARC: &str = "electric_arc";
pub const HONEY_SPLAT: &str = "honey_splat";
pub const HONEY_BUBBLE: &str = "honey_bubble";
pub const STUFFING: &str = "stuffing";
pub const BALLOON_POP: &str = "balloon_pop";

/// Every name above, for the test that each one is a cue of the engine.
pub const ALL: &[&str] = &[
    HEAVY_STEP,
    HEAVY_LANDING,
    HEAVY_PUSH,
    HEAVY_SKID,
    WALL_CRASH,
    GROUND_WAVE,
    RUBBLE_TRICKLE,
    ROCK_BREAK,
    MINION_ARRIVE,
    SMOKE_BOMB,
    MACHINE_SMOKE,
    ELECTRIC_ARC,
    HONEY_SPLAT,
    HONEY_BUBBLE,
    STUFFING,
    BALLOON_POP,
];

/// The height that the hardest blow of a boss is drawn for.
const GIANT: f32 = 200.0;

/// Show `name` at `at`. Strength 1 is the hardest landing of a boss.
pub(crate) fn cue(inv: &mut Invocation<'_>, name: &str, at: Vec2, strength: f32) -> Result<(), Fault> {
    cue_toward(inv, name, at, strength, Vec2::ZERO)
}

/// Show `name`, which goes `toward`.
pub(crate) fn cue_toward(inv: &mut Invocation<'_>, name: &str, at: Vec2, strength: f32, toward: Vec2) -> Result<(), Fault> {
    inv.submit::<CuePort>(Cue { cue: name.into(), at: at.into(), toward: toward.into(), strength, size: GIANT * strength.max(0.3) })
}
