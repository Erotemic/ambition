//! Authored payload of the butterfly that multiplies: `smash.butterflies`.

use serde::{Deserialize, Serialize};

pub const BUTTERFLIES: &str = "smash.butterflies";

/// One use sets the first butterfly. The next use bursts all of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButterfliesParams {
    pub seconds: f32,
    pub offset: (f32, f32),
    /// Half of its size, for a blow and for a foe that touches it.
    pub half: f32,
    pub touch_damage: i32,
    /// How far apart the two are that come from one.
    pub apart: f32,
    /// This many of them burst by themselves.
    pub most: u32,
    /// Of each burst.
    pub damage: i32,
    pub knockback: f32,
    pub radius: f32,
    /// The most bursts that one foe takes.
    pub most_bursts: u32,
    /// The effects: this name, then `_stroke` or `_burst`.
    pub vfx: String,
    /// The effect that one leaves while it flies.
    pub trail_vfx: String,
}

pub fn check_butterflies_params(params: &crate::ParamValue) -> Result<(), String> {
    let set: ButterfliesParams = params.hydrate().map_err(|error| error.to_string())?;
    if ![set.seconds, set.half, set.apart, set.radius].iter().all(|value| value.is_finite() && *value > 0.0) {
        return Err("a butterfly has a time, a size, a way and a burst above zero".into());
    }
    if set.damage <= 0 || set.touch_damage <= 0 || set.most_bursts == 0 || !(2..=8).contains(&set.most) {
        return Err("a butterfly does damage, and there are 2 to 8 of them at most".into());
    }
    if !(0.0..=8.0).contains(&set.knockback) {
        return Err(format!("`knockback` is {}; it is a feel multiplier from 0 to 8", set.knockback));
    }
    Ok(())
}
