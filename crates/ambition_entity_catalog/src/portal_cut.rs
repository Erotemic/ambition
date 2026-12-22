//! Authored payload for a portal cut: a slash that opens one end of the
//! body's own portal pair where it cuts. The body is a portal generator; its
//! selected end opens, and the other end stays where it was. The game that
//! owns the generator resolves the place and the cost.

use serde::{Deserialize, Serialize};

/// The authored effect key.
pub const PORTAL_CUT: &str = "portal.cut";

/// Authored parameters for one cut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalCutParams {
    /// The way of the cut: (ahead, down), where ahead is the way the body
    /// faces. The end lies across it and faces back along it.
    pub direction: (f32, f32),
    /// How far from the body the end opens, in world pixels. A surface
    /// nearer than this takes the end instead.
    pub reach: f32,
    /// Half the length of the opening.
    pub half_length: f32,
    /// What the cut costs in Mana when it completes a pair, by the distance
    /// between the ends. Absent, or for a lone end: free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana: Option<PortalManaCost>,
}

/// A cost curve over the distance between a pair's ends, with a sweet spot:
/// the cheapest separation, dearer the further from it either way.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalManaCost {
    /// The cost at the sweet spot.
    pub at_sweet_spot: f32,
    /// The separation that costs least, in world pixels.
    pub sweet_spot: f32,
    /// The added cost for each pixel of separation away from the sweet spot.
    pub per_px: f32,
}

impl PortalManaCost {
    /// The Mana a pair whose ends are `separation` apart costs.
    pub fn of(&self, separation: f32) -> f32 {
        self.at_sweet_spot + self.per_px * (separation - self.sweet_spot).abs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ParamValue;

    #[test]
    fn authored_params_hydrate() {
        let carried = ParamValue::parse(
            r#"{"direction": [0.0, 1.0], "reach": 28.0, "half_length": 34.0,
                "mana": Some({"at_sweet_spot": 20.0, "sweet_spot": 220.0, "per_px": 0.1})}"#,
        )
        .expect("parses");
        let back: PortalCutParams = carried.hydrate().expect("hydrates");
        assert_eq!((back.direction, back.reach), ((0.0, 1.0), 28.0));
        assert_eq!(back.mana.map(|cost| cost.of(220.0)), Some(20.0));
    }

    #[test]
    fn the_cost_is_least_at_the_sweet_spot() {
        let cost = PortalManaCost { at_sweet_spot: 20.0, sweet_spot: 200.0, per_px: 0.1 };
        assert_eq!([100.0, 200.0, 300.0].map(|at| cost.of(at)), [30.0, 20.0, 30.0]);
    }
}
