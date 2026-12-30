//! Authored payload of two shots that part from each other: `smash.diverging_seeds`.
//! The ruleset owns the flight (`ambition_demo_smash_modules::seeds`).

use serde::{Deserialize, Serialize};

pub const DIVERGING_SEEDS: &str = "smash.diverging_seeds";

/// Authored parameters of one pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DivergingSeedsParams {
    pub speed: f32,
    pub lifetime_s: f32,
    /// For this long the two fly as one shot.
    pub parts_s: f32,
    /// How fast a small angle grows after that, per second: the angle of a seed grows by `e` in `1 / growth` seconds.
    pub growth: f32,
    /// The angle of each seed from the middle at the start, in degrees.
    pub spread_deg: f32,
    /// The most that the stick turns the start of both, in degrees.
    pub tilt_deg: f32,
    /// The fastest turn, in degrees per second.
    pub turn_rate_deg: f32,
    /// The effect along the way; the second seed uses this name with `_second`, the first with `_first`.
    pub trail_vfx: String,
    pub trail_every_s: f32,
    pub damage: i32,
    pub radius: f32,
    /// Hitbox feel multiplier.
    pub knockback: f32,
    pub offset: (f32, f32),
    pub hit_s: f32,
    /// What a full hold adds to the damage, to the size and to the time as one shot.
    #[serde(default)]
    pub held_damage: f32,
    #[serde(default)]
    pub held_radius: f32,
    #[serde(default)]
    pub held_parts_s: f32,
}

pub fn check_diverging_seeds_params(params: &crate::ParamValue) -> Result<(), String> {
    let seeds: DivergingSeedsParams = params.hydrate().map_err(|error| error.to_string())?;
    let positive = [seeds.speed, seeds.lifetime_s, seeds.growth, seeds.spread_deg, seeds.turn_rate_deg, seeds.trail_every_s, seeds.radius, seeds.hit_s];
    if positive.iter().any(|value| !(value.is_finite() && *value > 0.0)) || seeds.damage <= 0 || seeds.trail_vfx.trim().is_empty() {
        return Err("a pair of seeds needs a speed, times, angles, a size, a damage and a trail above zero".into());
    }
    if !(0.0..=8.0).contains(&seeds.knockback) {
        return Err(format!("`knockback` is {}; it is a feel multiplier from 0 to 8", seeds.knockback));
    }
    Ok(())
}
