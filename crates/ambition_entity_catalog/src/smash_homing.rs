//! Authored payload for a homing dash.
//! Combat targeting chooses the target. This module only defines the motion and targeting limits used by the dash.

use serde::{Deserialize, Serialize};

use crate::ParamValue;

/// The authored effect key.
pub const HOMING_DASH: &str = "smash.homing_dash";

/// Authored parameters of one homing dash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomingDashParams {
    /// How fast the fighter travels while homing, in world px per second.
    pub speed: f32,
    /// Homing duration in seconds. It should end before the move recovery finishes.
    pub duration_s: f32,
    /// Maximum target angle from the commanded direction, in degrees. Values above 90 degrees are rejected so the move cannot acquire targets behind the fighter.
    pub cone_degrees: f32,
    /// How far a foe may be and still attract the dash, in world px. Past this
    /// the fighter goes where they were pointing and nothing more.
    pub max_range: f32,
}

impl HomingDashParams {
    /// Each value that makes the dash no homing dash.
    pub fn problems(&self) -> Vec<String> {
        crate::broken_rules([
            (self.speed > 0.0, format!("`speed` is {}, so the dash goes nowhere", self.speed)),
            (self.duration_s > 0.0, format!("`duration_s` is {}, so the dash ends on the frame it starts", self.duration_s)),
            (
                self.cone_degrees > 0.0 && self.cone_degrees <= 90.0,
                format!(
                    "`cone_degrees` is {}: at 0 it finds no target, and past 90 it reaches behind the fighter",
                    self.cone_degrees
                ),
            ),
        ])
    }
}

/// Hydrate the params and refuse a dash that cannot home.
pub fn check_homing_dash_params(params: &ParamValue) -> Result<(), String> {
    crate::check_params(params, HomingDashParams::problems)
}
