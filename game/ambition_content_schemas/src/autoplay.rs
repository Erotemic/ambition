//! Authored routes for Ambition's development input driver.

use std::collections::BTreeMap;

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

pub const AUTOPLAY_SCHEMA: &str = "ambition_autoplay";
pub type Profiles = BTreeMap<String, Profile>;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub stops: Vec<Stop>,
    pub fight_at_stops: bool,
    pub repeat: bool,
    pub equip: Option<String>,
    /// Developer help for a route that tests a fight's sequencing, not the
    /// player's skill. None by default.
    #[serde(default)]
    pub assist: Assist,
}

/// What a developer route does that no player can: so a run reaches the end
/// of a long fight and shows where its sequencing breaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Assist {
    /// The driven body is healed to full every frame: it is hit, thrown and
    /// launched as anyone is, and it never dies.
    pub endless_health: bool,
    /// Each blow that lands on a boss takes this part of its maximum health
    /// as well (0 for none), so its phases come in a few hits.
    pub boss_advance: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub room: String,
    pub way: Way,
    pub cross: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Way {
    Walk,
    Fly,
    /// To the room by flight, and then straight along it and back with no end
    /// and no route map: for a room too long to map before the run starts.
    Sweep,
}

fn problems(profiles: &Profiles) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, profile) in profiles {
        if id.trim().is_empty() || profile.stops.is_empty() {
            problems.push(format!(
                "autoplay `{id}` needs a name and at least one stop"
            ));
        }
        for (index, stop) in profile.stops.iter().enumerate() {
            if stop.room.trim().is_empty() {
                problems.push(format!("autoplay `{id}` stop {index} needs a room"));
            }
        }
        if !(0.0..=1.0).contains(&profile.assist.boss_advance) {
            problems.push(format!("autoplay `{id}` boss_advance must be within 0..=1"));
        }
        if profile
            .equip
            .as_ref()
            .is_some_and(|item| item.trim().is_empty())
        {
            problems.push(format!("autoplay `{id}` has an empty equipment id"));
        }
    }
    problems
}

pub fn autoplay_schema() -> SchemaRegistration {
    rules_schema::<Profiles>(
        AUTOPLAY_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Development routes, travel modes, and combat policy for Ambition autoplay.",
        problems,
    )
}

pub fn lowered_profiles(pack: &PreparedContentPack) -> Option<&Profiles> {
    lowered_rules(pack, AUTOPLAY_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_needs_a_destination_before_it_can_drive_input() {
        let mut profiles = Profiles::from([(
            "trip".into(),
            Profile {
                stops: Vec::new(),
                fight_at_stops: false,
                repeat: true,
                equip: None,
                assist: Assist::default(),
            },
        )]);
        assert!(!problems(&profiles).is_empty());
        profiles.get_mut("trip").unwrap().stops.push(Stop {
            room: "hub".into(),
            way: Way::Walk,
            cross: false,
        });
        assert!(problems(&profiles).is_empty());
        profiles.get_mut("trip").unwrap().stops[0].room.clear();
        assert!(!problems(&profiles).is_empty());
    }
}
