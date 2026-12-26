//! Authored payload for summoning and riding a mount.
//! The move names the mount and the recovery route. Mount compatibility and live riding behavior remain owned by the mount system.

use serde::{Deserialize, Serialize};

use crate::ParamValue;

/// The authored effect key. Namespaced like every other smash technique so an
/// unrecognised key falls through other rulesets untouched.
pub const SUMMON_RIDE: &str = "smash.summon_ride";

/// The mount class the pirate is licensed for. ADR 0020's compatibility check
/// reads this off the summoned body's `Mountable`.
pub const SHARK_CLASS: &str = "shark";

/// Authored parameters for one summon-and-ride technique. The mount character id remains content data rather than a hardcoded mechanic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummonRideParams {
    /// Which character to summon as the mount.
    pub character_id: String,
    /// The mount body's half-extents.
    pub half_extents: (f32, f32),
    /// How long the rider may stay aboard, in seconds of sim time.
    pub seconds: f32,
    /// Planner-facing recovery reach in world pixels. Runtime steering does not read this value.
    pub reach: f32,
    /// The mount's health for this ride, in place of the character's own: a
    /// recovery mount must survive a stray hit.
    pub health: u32,
    /// The rider boards once this near the mount, in world pixels.
    pub board_radius: f32,
    /// How long the mount waits for its rider before nobody rides it, in
    /// seconds of sim time.
    pub board_deadline_s: f32,
    /// Fly up when the rider lets go.
    #[serde(default)]
    pub depart_up: bool,
    /// Start at the rider if the entry speed is zero.
    #[serde(default)]
    pub entry_speed: f32,
}

/// The domain rule for a summon-and-ride's params, not only "serde can build
/// it".
pub fn check_summon_ride_params(params: &ParamValue) -> Result<(), String> {
    let typed: SummonRideParams = params.hydrate().map_err(|error| error.to_string())?;
    let mut problems = Vec::new();
    for (field, value) in [
        ("seconds", typed.seconds),
        ("board_radius", typed.board_radius),
        ("board_deadline_s", typed.board_deadline_s),
    ] {
        if !(value.is_finite() && value >= 0.0) {
            problems.push(format!("`{field}` is {value}; it is finite and not negative"));
        }
    }
    if typed.health == 0 {
        problems.push("`health` is 0; the mount would die before it can carry anyone".to_string());
    }
    if !typed.entry_speed.is_finite() || typed.entry_speed < 0.0 {
        problems.push("`entry_speed` must be finite and nonnegative".into());
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}

/// Return the character id referenced by a summon-and-ride payload.
/// Malformed params return no references because parameter hydration is validated separately.
pub fn summon_ride_character_refs(effect: &crate::EffectRef) -> Vec<String> {
    effect
        .params
        .hydrate::<SummonRideParams>()
        .map(|params| vec![params.character_id])
        .unwrap_or_default()
}
