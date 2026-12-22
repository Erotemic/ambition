//! The `start_profiles` schema: how a new Ambition game begins, as data in
//! its pack (`assets/data/start_profiles.ron`).
//!
//! A profile names the first conditions of a run: the room, the bag, which
//! gate addresses are known and whether the map starts revealed. A field that
//! a profile leaves out keeps the game's own default (`worlds.ron`'s entry
//! room, `items.ron`'s `starting` counts, `gate_directory.ron`'s
//! `start_known`, the developer map). The host selects a profile by name
//! (`--start-profile`); with none, it uses `default`.

use std::collections::BTreeMap;

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

use crate::gate_directory::GateStartKnowledge;

/// The authored FILE kind.
pub const START_PROFILES_SCHEMA: &str = "start_profiles";

/// The first conditions of one kind of run. Each field that is absent keeps
/// the game's own default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartProfile {
    /// The room the run starts in.
    #[serde(default)]
    pub entry_room: Option<String>,
    /// The bag the run starts with: catalog ids and counts. An empty list is
    /// an empty bag.
    #[serde(default)]
    pub starting_items: Option<Vec<(String, u32)>>,
    /// Which gate addresses a traveller knows before learning any.
    #[serde(default)]
    pub gates_known: Option<GateStartKnowledge>,
    /// Whether the map starts as the developer map (every room shown).
    #[serde(default)]
    pub reveal_map: Option<bool>,
    /// The item the map needs (story mechanics SM16): without it the map
    /// shows the current room only. Absent: the map needs no item.
    #[serde(default)]
    pub map_item: Option<String>,
    /// The item that writes the map as the player explores: without it a
    /// visit draws nothing, and the map shows charted rooms only. Absent:
    /// every visit draws its room.
    #[serde(default)]
    pub map_writer: Option<String>,
}

/// Every start profile, by name, and the one a run uses when the host names
/// none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartProfiles {
    pub default: String,
    pub profiles: BTreeMap<String, StartProfile>,
}

impl StartProfiles {
    /// The profile `name`, or the default profile when `name` is `None`.
    pub fn select(&self, name: Option<&str>) -> Option<&StartProfile> {
        self.profiles.get(name.unwrap_or(&self.default))
    }
}

fn problems(profiles: &StartProfiles) -> Vec<String> {
    let mut problems = Vec::new();
    if !profiles.profiles.contains_key(&profiles.default) {
        problems.push(format!("the default profile `{}` is not in `profiles`", profiles.default));
    }
    for (name, profile) in &profiles.profiles {
        if name.trim().is_empty() {
            problems.push("a profile has no name".to_string());
        }
        if profile.entry_room.as_deref().is_some_and(|room| room.trim().is_empty()) {
            problems.push(format!("profile `{name}` names an empty entry room"));
        }
        for (what, item) in [("map item", &profile.map_item), ("map writer", &profile.map_writer)] {
            if item.as_deref().is_some_and(|id| id.trim().is_empty()) {
                problems.push(format!("profile `{name}` names an empty {what}"));
            }
        }
        for (index, (id, count)) in profile.starting_items.iter().flatten().enumerate() {
            if id.trim().is_empty() {
                problems.push(format!("profile `{name}` starting item {index} has no id"));
            }
            if *count == 0 {
                problems.push(format!("profile `{name}` starts with zero `{id}`; leave it out"));
            }
        }
    }
    problems
}

/// The schema, for Ambition's pack.
pub fn start_profiles_schema() -> SchemaRegistration {
    rules_schema::<StartProfiles>(
        START_PROFILES_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's start profiles: the room, bag, gate knowledge and map that \
         each kind of new run begins with.",
        problems,
    )
}

/// The profiles `pack` states, if it states them.
pub fn lowered_start_profiles(pack: &PreparedContentPack) -> Option<&StartProfiles> {
    lowered_rules::<StartProfiles>(pack, START_PROFILES_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_name_selects_the_default() {
        let profiles: StartProfiles = ron::from_str(
            r#"(default: "development", profiles: {"development": (), "story": (reveal_map: Some(false))})"#,
        )
        .unwrap();
        assert_eq!(profiles.select(None), Some(&StartProfile::default()));
        assert_eq!(profiles.select(Some("story")).unwrap().reveal_map, Some(false));
        assert!(problems(&profiles).is_empty());
    }

    #[test]
    fn a_missing_default_is_a_problem() {
        let profiles = StartProfiles { default: "story".into(), profiles: BTreeMap::new() };
        assert_eq!(problems(&profiles).len(), 1);
    }
}
