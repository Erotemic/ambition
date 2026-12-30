//! Authored payload of Radical Ascent: `smash.radical_ascent`.
//!
//! Each step is `x(n+1) = ±√(2 + x(n))`, and the player picks the sign. Three
//! choices give eight ends: the roots of `((x² - 2)² - 2)² - 2 = 0`.

use serde::{Deserialize, Serialize};

pub const RADICAL_ASCENT: &str = "smash.radical_ascent";

/// How many roots he climbs.
pub const STEPS: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadicalAscentParams {
    /// Pixels for one unit of `x`.
    pub unit: f32,
    /// The height of one step over the last.
    pub rise: f32,
    pub vault_s: f32,
    /// How long a step stands.
    pub stays_s: f32,
    pub step_width: f32,
    /// The effects: this name, then the number of the step, then `_plus` or `_minus`.
    pub vfx: String,
    pub vfx_scale: f32,
}

/// The next root after `x`, with the sign that was chosen.
pub fn next_root(x: f32, plus: bool) -> f32 {
    let root = (2.0 + x).max(0.0).sqrt();
    if plus { root } else { -root }
}

pub fn check_radical_ascent_params(params: &crate::ParamValue) -> Result<(), String> {
    let ascent: RadicalAscentParams = params.hydrate().map_err(|error| error.to_string())?;
    if !(ascent.unit > 0.0 && ascent.rise > 0.0 && ascent.vault_s > 0.0 && ascent.stays_s > 0.0 && ascent.step_width > 0.0 && ascent.vfx_scale > 0.0) {
        return Err("each number of a radical ascent is above zero".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_choices_end_at_the_eight_roots() {
        let end = |signs: [bool; STEPS]| (signs.iter().fold(0.0, |x, plus| next_root(x, *plus)) * 60.0).round() as i32;
        let (p, m) = (true, false);
        assert_eq!(
            [[p, p, p], [p, p, m], [p, m, p], [p, m, m], [m, p, p], [m, p, m], [m, m, p], [m, m, m]].map(end),
            [118, -118, 23, -23, 100, -100, 67, -67],
        );
        for signs in [[p, p, p], [m, p, m], [m, m, p]] {
            let x = signs.iter().fold(0.0, |x, plus| next_root(x, *plus));
            assert!((((x * x - 2.0).powi(2) - 2.0).powi(2) - 2.0).abs() < 1e-3, "{x} is no root");
        }
    }
}
