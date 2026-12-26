//! Authored payload for reeling a fighter toward a ledge.
//! The technique only delivers the fighter to an anchor. The normal ledge-grab authority decides whether a ledge is actually acquired.

use serde::{Deserialize, Serialize};

use crate::ParamValue;

/// The authored effect key.
pub const TETHER_PULL: &str = "smash.tether_pull";

/// Authored parameters of one tether reel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TetherPullParams {
    /// Maximum ledge-search reach in world pixels.
    pub reach: f32,
    /// How fast the reel carries her, in world px per second.
    pub speed: f32,
    /// Maximum reel time in seconds. The reel normally ends when the fighter reaches the latched anchor.
    pub timeout_s: f32,
    /// A line that SWINGS: a ledge bitten above her hangs her on a rope that
    /// takes itself in at this many px/s, so she swings up under it and the
    /// reel pulls the last of the way. A ledge level with her or below is
    /// reeled straight. `0` (or absent), every bite is reeled straight.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub winch: f32,
}

impl TetherPullParams {
    /// Each value that makes the tether useless.
    pub fn problems(&self) -> Vec<String> {
        crate::broken_rules([
            (self.reach > 0.0, format!("`reach` is {}, so the line can never bite anything", self.reach)),
            (self.speed > 0.0, format!("`speed` is {}, so it bites a ledge and never arrives", self.speed)),
            (self.timeout_s > 0.0, format!("`timeout_s` is {}, so the reel ends on the frame it starts", self.timeout_s)),
            (self.winch >= 0.0, format!("`winch` is {}, so the rope lowers her from what it bit", self.winch)),
            (
                self.speed * self.timeout_s >= self.reach,
                format!(
                    "`speed` {} for `timeout_s` {} reels {} px, and the line bites out to {} px, so a tether \
                     thrown at full reach ends before it arrives",
                    self.speed, self.timeout_s, self.speed * self.timeout_s, self.reach,
                ),
            ),
        ])
    }
}

/// Hydrate the params and refuse a useless tether.
pub fn check_tether_pull_params(params: &ParamValue) -> Result<(), String> {
    crate::check_params(params, TetherPullParams::problems)
}

fn is_zero(winch: &f32) -> bool {
    *winch == 0.0
}
