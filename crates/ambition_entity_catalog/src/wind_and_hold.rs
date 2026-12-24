//! The volumes that move a victim and do not launch it: a gust and a hold.

use serde::{Deserialize, Serialize};

/// A windbox: this volume moves its victim without hurting it.
///
/// It carries no push of its own. The volume's `knockback` and `launch_dir`
/// already say where and how hard it throws, and a second push vector would
/// disagree with them.
///
/// `damage: 0` is authorable, and `damage_floor` keeps it at zero. Without
/// this field, a damageless volume still stuns its victim and spends its
/// hit-once slot. This field removes that difference.
///
/// Targeting, faction and contact resolve the same as for a hit.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct WindboxVolume {
    /// May this volume move the same body again while it stays in the gust?
    ///
    /// `true` opts out of the hit-once set, which stops a long active window
    /// from re-hitting a target every frame. Use it for a sustained wind, not
    /// a one-shot shove.
    #[serde(default)]
    pub repeating: bool,
}

/// The authored half of an autolink pulse: where it holds, how hard, and how
/// much of the attacker's own motion the victim inherits.
///
/// The runtime samples the attacker's velocity at the pulse; it is not
/// authored.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct AutolinkVolume {
    /// Follow point in the attacker's local frame: `x` forward along its facing,
    /// `y` toward its feet — the same local convention `launch_dir` uses.
    pub anchor: (f32, f32),
    /// Share of the attacker's own velocity handed to the victim, `0..=1`.
    /// A rising move needs this: the correction below only closes a gap, and a
    /// fighter climbing fast outruns any gap-closing term.
    #[serde(default = "one")]
    pub carry: f32,
    /// Spring gain on the remaining gap, in 1/s. How hard this move grabs.
    #[serde(default = "default_autolink_pull")]
    pub pull: f32,
    /// Ceiling on the corrective term, engine units/s. The carry is not clamped.
    #[serde(default = "default_autolink_max_speed")]
    pub max_speed: f32,
}

fn one() -> f32 {
    1.0
}

/// A 30 px gap asks for 600 px/s — firm enough to hold through a spin, gentle
/// enough that a victim at arm's length is not snapped.
fn default_autolink_pull() -> f32 {
    20.0
}

/// Above a fast fighter's own run, below anything that would read as a yank.
fn default_autolink_max_speed() -> f32 {
    900.0
}
