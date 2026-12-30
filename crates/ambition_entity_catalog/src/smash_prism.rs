//! Authored payload of a pane that bends a shot into three: `smash.prism`.

use serde::{Deserialize, Serialize};

pub const PRISM: &str = "smash.prism";

/// The move sends shots back with a `ReflectProjectiles` window. This bends what it sent back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrismParams {
    pub seconds: f32,
    /// The turn of the middle shot, up, or down with the stick down.
    pub turn_deg: f32,
    /// The angle between two of the three.
    pub spread_deg: f32,
    /// The part of the damage that each does.
    pub part: f32,
    pub vfx: String,
}

pub fn check_prism_params(params: &crate::ParamValue) -> Result<(), String> {
    let prism: PrismParams = params.hydrate().map_err(|error| error.to_string())?;
    if !(prism.seconds > 0.0 && prism.part > 0.0) {
        return Err("a prism has a time and a part of the damage above zero".into());
    }
    // A shot that is nearly level is one that has not been bent yet.
    if prism.turn_deg - prism.spread_deg <= STRAIGHT_DEG {
        return Err(format!("each of the three is bent by more than {STRAIGHT_DEG} degrees, or it is bent again"));
    }
    Ok(())
}

/// A shot at less than this angle from the level has not been bent.
pub const STRAIGHT_DEG: f32 = 20.0;
