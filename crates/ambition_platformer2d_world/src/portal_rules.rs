//! What a game states of its portals for its own rooms, over the tuning of the
//! process (`ambition_portal2d::PortalTuning`).
//!
//! The authored form is the `portal_rules` schema (`ambition_engine_schemas`).

use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::scoped_rules::{DeclaredRules, RulesScope};

/// The authored FILE kind.
pub const PORTAL_RULES_SCHEMA: &str = "portal_rules";

/// A field that the file states, as itself and not in a `Some`.
fn stated<'de, D: Deserializer<'de>>(field: D) -> Result<Option<f32>, D::Error> {
    f32::deserialize(field).map(Some)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortalRules {
    /// The least speed out of a portal, in units a second. 0 gives no help.
    #[serde(deserialize_with = "stated")]
    pub min_exit_speed: Option<f32>,
    /// The seconds before a body can go through the same pair again.
    #[serde(deserialize_with = "stated")]
    pub teleport_cooldown_s: Option<f32>,
    /// The seconds after an exit in which the player's input does not push the
    /// body back in.
    #[serde(deserialize_with = "stated")]
    pub emission_time_s: Option<f32>,
}

impl PortalRules {
    /// Each value that no portal can have, by its field.
    pub fn problems(&self) -> Vec<String> {
        [("min_exit_speed", self.min_exit_speed), ("teleport_cooldown_s", self.teleport_cooldown_s), ("emission_time_s", self.emission_time_s)]
            .into_iter()
            .filter_map(|(field, value)| Some((field, value?)))
            .filter(|(_, value)| !(value.is_finite() && *value >= 0.0))
            .map(|(field, value)| format!("`{field}` is {value}; it is finite and not negative"))
            .collect()
    }
}

/// State the rules for the rooms of `scope`, in place of what the scope stated
/// before. `None` withdraws them.
pub fn state_portal_rules(world: &mut World, scope: RulesScope, rules: Option<&PortalRules>) {
    world.get_resource_or_insert_with(DeclaredRules::<PortalRules>::default).restate(scope, rules.copied());
}
