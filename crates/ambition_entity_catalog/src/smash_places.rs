//! Authored payloads of two places that a move leaves behind: a point that
//! pulls foes (`smash.gravity_well`) and two doors (`smash.two_doors`).

use serde::{Deserialize, Serialize};

pub const GRAVITY_WELL: &str = "smash.gravity_well";
pub const TWO_DOORS: &str = "smash.two_doors";
pub const LEFT_BLOW: &str = "smash.left_blow";
pub const SLICK: &str = "smash.slick";

/// A blow that stays where it was struck. It begins `after_s` later: an echo, or a written sign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftBlowParams {
    pub at: (f32, f32),
    pub half: (f32, f32),
    #[serde(default)]
    pub after_s: f32,
    pub stays_s: f32,
    pub damage: i32,
    /// Hitbox feel multiplier.
    pub knockback: f32,
    pub vfx: String,
    pub vfx_scale: f32,
}

/// Oil on the ground: the feet of a foe slide on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlickParams {
    /// From the feet of the fighter.
    pub at: (f32, f32),
    pub half: (f32, f32),
    pub seconds: f32,
    /// How much of a change of speed the feet get in each tick, from 0 to 1.
    pub grip: f32,
    pub vfx: String,
    pub vfx_scale: f32,
}

pub fn check_left_blow_params(params: &crate::ParamValue) -> Result<(), String> {
    let blow: LeftBlowParams = params.hydrate().map_err(|error| error.to_string())?;
    if ![blow.half.0, blow.half.1, blow.stays_s, blow.vfx_scale].iter().all(|value| value.is_finite() && *value > 0.0) || blow.damage <= 0 || blow.after_s < 0.0 {
        return Err("a blow that stays has a size, a time and a damage above zero".into());
    }
    if !(0.0..=8.0).contains(&blow.knockback) {
        return Err(format!("`knockback` is {}; it is a feel multiplier from 0 to 8", blow.knockback));
    }
    Ok(())
}

pub fn check_slick_params(params: &crate::ParamValue) -> Result<(), String> {
    let slick: SlickParams = params.hydrate().map_err(|error| error.to_string())?;
    if ![slick.half.0, slick.half.1, slick.seconds, slick.vfx_scale].iter().all(|value| value.is_finite() && *value > 0.0) || !(0.0..1.0).contains(&slick.grip) {
        return Err("a slick has a size and a time above zero, and a grip from 0 to 1".into());
    }
    Ok(())
}

/// A shot that falls out of a place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallingShot {
    /// Its row in the projectile visuals.
    pub visual: String,
    pub after_s: f32,
    pub damage: i32,
    pub half: f32,
    pub gravity: f32,
}

/// Where the fighter is at the event, foes are pulled for a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GravityWellParams {
    pub seconds: f32,
    pub radius: f32,
    /// The pull stops at this speed toward the middle.
    pub speed: f32,
    pub accel: f32,
    /// At the end, who is still in it gets this much speed down.
    pub end_push: f32,
    pub vfx: String,
    pub vfx_scale: f32,
    #[serde(default)]
    pub drops: Option<FallingShot>,
}

/// A door where the fighter is at the event, and one where the fighter is `rises_s` later.
/// Each foe who touches the first falls out of the second, one time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoDoorsParams {
    pub rises_s: f32,
    /// How long both stay after that.
    pub seconds: f32,
    pub half: (f32, f32),
    /// Who falls out cannot act for this long.
    pub holds_s: f32,
    pub damage: i32,
    pub vfx: String,
    pub vfx_scale: f32,
}

pub fn check_gravity_well_params(params: &crate::ParamValue) -> Result<(), String> {
    let well: GravityWellParams = params.hydrate().map_err(|error| error.to_string())?;
    if ![well.seconds, well.radius, well.speed, well.accel, well.vfx_scale].iter().all(|value| value.is_finite() && *value > 0.0) {
        return Err("a gravity well has a time, a size and a pull above zero".into());
    }
    if well.drops.is_some_and(|shot| shot.damage <= 0 || shot.half <= 0.0 || shot.after_s > well.seconds) {
        return Err("the shot of a gravity well falls before its end, and it has a size and a damage".into());
    }
    Ok(())
}

pub fn check_two_doors_params(params: &crate::ParamValue) -> Result<(), String> {
    let doors: TwoDoorsParams = params.hydrate().map_err(|error| error.to_string())?;
    if ![doors.rises_s, doors.seconds, doors.half.0, doors.half.1, doors.vfx_scale].iter().all(|value| value.is_finite() && *value > 0.0) {
        return Err("two doors have times and a size above zero".into());
    }
    if doors.damage <= 0 || !(0.0..=1.0).contains(&doors.holds_s) {
        return Err("who falls out of a door takes damage, and is held for one second at most".into());
    }
    Ok(())
}
