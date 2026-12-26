//! Authored payload for dropping a bomb.
//! The ruleset creates a ground item, so normal item custody and throwing apply to the bomb.

use serde::{Deserialize, Serialize};

use crate::ParamValue;

/// The authored effect key. Namespaced like every other smash technique so an
/// unrecognised key falls through other rulesets untouched.
pub const DROP_BOMB: &str = "smash.drop_bomb";

/// Authored parameters of one dropped bomb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropBombParams {
    /// The held-item id this object becomes in somebody's hands. It must be a
    /// registered held item or nobody can pick the bomb up — which is half the
    /// move.
    pub item_id: String,
    /// Seconds until it goes off by itself.
    pub fuse_s: f32,
    /// Damage at the centre of the blast.
    pub damage: i32,
    /// How far the blast reaches, in world px.
    pub blast_radius: f32,
    /// Minimum contact speed that detonates the bomb. Slower impacts bounce and keep the fuse.
    pub impact_speed: f32,
    /// The object's own size in the world.
    pub half_extents: (f32, f32),
    /// Where it appears, body-local (`+x` toward facing, `+y` gravity-down).
    pub offset: (f32, f32),
    /// How hard the blast throws what it catches: the feel multiplier
    /// `DamageBox::knockback` is, not a launch speed.
    pub knockback: f32,
    /// How long the blast stays live, in seconds: long enough to meet each
    /// body it covers, short enough that a body that walks in later is not
    /// caught by it.
    pub blast_s: f32,
}

/// The domain rule for a bomb's params, not only "serde can build it".
pub fn check_drop_bomb_params(params: &ParamValue) -> Result<(), String> {
    let typed: DropBombParams = params.hydrate().map_err(|error| error.to_string())?;
    let mut problems = Vec::new();
    if !(typed.knockback.is_finite() && typed.knockback > 0.0) {
        problems.push(format!("knockback {} throws nobody: a blast throws with a finite, positive feel multiplier", typed.knockback));
    }
    problems.extend(crate::smash_mine::blast_problem(typed.blast_s));
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}

/// Return the held-item id referenced by a bomb payload.
/// Malformed params return no references because parameter hydration is validated separately.
pub fn bomb_held_item_refs(effect: &crate::EffectRef) -> Vec<String> {
    effect
        .params
        .hydrate::<DropBombParams>()
        .map(|params| vec![params.item_id])
        .unwrap_or_default()
}
