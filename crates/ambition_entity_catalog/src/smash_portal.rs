//! Authored payload for placing a linked portal pair as a recovery.
//! Portal linking and transit remain owned by `ambition_portal2d`; this module only supplies placement, lifetime, and orientation parameters.

use serde::{Deserialize, Serialize};

use crate::ParamValue;

/// The authored effect key. Namespaced like every other smash technique so an
/// unrecognised key falls through other rulesets untouched.
pub const PORTAL_PAIR: &str = "smash.portal_pair";

/// Authored parameters of one placed portal pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalPairParams {
    /// Vertical separation between entry and exit apertures, in world pixels. This is relative movement, not a stage-specific destination.
    pub rise: f32,
    /// Time from the first visible aperture to traversal.
    #[serde(default)]
    pub opening_s: f32,
    /// Place the exit above a support in a room outside a fighter match.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub land_on_support: bool,
    /// Half-extent of each aperture. Wide enough to fall into without aiming,
    /// or the recovery is a precision test rather than a route.
    pub half_extent: (f32, f32),
    /// Seconds both apertures stay open. `0` or less is refused at authoring.
    pub lifetime_s: f32,
    /// If true, close the pair after the first transit. If false, keep it open until `lifetime_s` expires.
    pub close_on_transit: bool,
    /// Authored tilt from vertical, in degrees.
    #[serde(default)]
    pub tilt_degrees: f32,
    /// Maximum player-controlled tilt around `tilt_degrees`, in degrees. `0.0` disables aiming.
    #[serde(default)]
    pub aim_tilt_degrees: f32,
    /// Tilt toward the way the fighter faces, in degrees, on top of
    /// `tilt_degrees` and the aim. A recovering fighter faces the stage, so a
    /// lean puts the exit over it with a neutral stick.
    #[serde(default)]
    pub lean_degrees: f32,
    /// Indexed portal channel. Values below 8 are reserved for named room channels and are rejected.
    pub channel_index: u8,
}

impl PortalPairParams {
    /// Each value that makes the pair useless, or that makes it link to a
    /// portal of the room.
    pub fn problems(&self) -> Vec<String> {
        crate::broken_rules([
            (
                self.rise > 0.0,
                format!("`rise` is {}, so the exit is not above the fighter and the recovery goes nowhere", self.rise),
            ),
            (self.lifetime_s > 0.0, format!("`lifetime_s` is {}, so the pair closes as it opens", self.lifetime_s)),
            (
                self.half_extent.0 > 0.0 && self.half_extent.1 > 0.0,
                format!("`half_extent` {:?} gives an opening that nothing can fall into", self.half_extent),
            ),
            (
                self.channel_index >= 8,
                format!(
                    "`channel_index` is {}: 0 to 7 are the eight named pairs that a room can author, so its \
                     portals would link to this one. Use 8 or more",
                    self.channel_index
                ),
            ),
        ])
    }
}

/// Hydrate the params and refuse a useless pair.
pub fn check_portal_pair_params(params: &ParamValue) -> Result<(), String> {
    crate::check_params(params, PortalPairParams::problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> PortalPairParams {
        PortalPairParams {
            rise: 320.0,
            opening_s: 0.0,
            land_on_support: true,
            half_extent: (26.0, 6.0),
            lifetime_s: 2.5,
            close_on_transit: false,
            tilt_degrees: 0.0,
            aim_tilt_degrees: 0.0,
            lean_degrees: 0.0,
            channel_index: 8,
        }
    }

    /// The authored pair round-trips through `ParamValue`.
    #[test]
    fn portal_params_survive_the_round_trip() {
        let carried = ParamValue::from_typed(&params()).expect("serialize");
        let back: PortalPairParams = carried.hydrate().expect("hydrate");
        assert_eq!(back, params());
    }

    /// Admission refuses a pair on a named room channel (unrelated portals
    /// could link), one that closes as it opens and one that rises nowhere.
    #[test]
    fn admission_refuses_a_pair_the_move_cannot_use() {
        let check = |params: PortalPairParams| check_portal_pair_params(&ParamValue::from_typed(&params).unwrap());
        assert_eq!(check(params()), Ok(()));
        assert!(check(PortalPairParams { channel_index: 2, ..params() }).unwrap_err().contains("channel_index"));
        assert!(check(PortalPairParams { lifetime_s: 0.0, ..params() }).unwrap_err().contains("lifetime_s"));
        assert!(check(PortalPairParams { rise: 0.0, ..params() }).unwrap_err().contains("rise"));
    }
}
