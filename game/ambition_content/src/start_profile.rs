//! The start profile a run begins with (`data/start_profiles.ron`).
//!
//! The host names a profile (`--start-profile story`) or none (the file's
//! `default`). [`apply`] reads the selected pack before the App's plugins
//! build and turns the profile into the inputs that already exist: the start
//! room ([`StartRoomOverride`]), the starting bag (`PreparedStartingBag`)
//! and [`AppliedStartProfile`], which the gate directory reads for its
//! `start_known`. A more specific request wins: a typed `--start-room` or a
//! project's bag is kept. The map's first view is the host's (the menu is
//! not in this crate); it reads [`AppliedStartProfile::reveal_map`].

use ambition_content_schemas::start_profiles::{lowered_start_profiles, StartProfile};
use bevy::prelude::{App, Resource};

use crate::world_preparation::{StartRoomMustResolve, StartRoomOverride};

/// The profile this run applied. Absent: the pack states no profiles.
///
/// ⛔ HOST CONFIGURATION. Written by [`apply`] before the plugins build.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct AppliedStartProfile {
    pub name: String,
    pub profile: StartProfile,
}

impl AppliedStartProfile {
    /// Whether the map starts as the developer map; `None` keeps the
    /// menu's own default.
    pub fn reveal_map(&self) -> Option<bool> {
        self.profile.reveal_map
    }
}

/// Apply the profile `requested` (or the default one) from the selected
/// pack. A name the pack does not state is an error: a typed request must
/// resolve.
pub fn apply(app: &mut App, requested: Option<&str>) -> Result<(), String> {
    let pack = crate::pack::select(app.world_mut());
    let Some(profiles) = lowered_start_profiles(&pack) else {
        return match requested {
            Some(name) => Err(format!("start profile `{name}` was asked for, but the pack states no profiles")),
            None => Ok(()),
        };
    };
    let name = requested.unwrap_or(&profiles.default).to_owned();
    let Some(profile) = profiles.select(Some(&name)).cloned() else {
        let known: Vec<&String> = profiles.profiles.keys().collect();
        return Err(format!("the pack states no start profile `{name}`; it states {known:?}"));
    };
    if let Some(room) = &profile.entry_room {
        if !app.world().contains_resource::<StartRoomOverride>() {
            app.insert_resource(StartRoomOverride(room.clone()));
            if requested.is_some() {
                app.insert_resource(StartRoomMustResolve);
            }
        }
    }
    if let Some(items) = &profile.starting_items {
        if !app.world().contains_resource::<ambition_platformer2d_items::starting_bag::PreparedStartingBag>() {
            app.insert_resource(ambition_platformer2d_items::starting_bag::PreparedStartingBag(items.clone()));
        }
    }
    app.insert_resource(AppliedStartProfile { name, profile });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_story_profile_starts_weak_in_the_workshop() {
        let profiles = lowered_start_profiles(crate::pack::shipped()).expect("the pack states start profiles");
        let story = profiles.select(Some("story")).expect("a story profile");
        assert_eq!(story.entry_room.as_deref(), Some("intro_wake_room"));
        assert_eq!(story.starting_items.as_deref(), Some(&[("swordstance".to_string(), 1)][..]));
        assert_eq!(story.reveal_map, Some(false));
        assert_eq!(story.map_item.as_deref(), Some("fieldsurvey"));
        assert_eq!(
            profiles.select(None),
            Some(&StartProfile::default()),
            "the development start keeps the game's own defaults (D3)"
        );
    }

    #[test]
    fn the_story_bag_names_only_catalog_items() {
        let profiles = lowered_start_profiles(crate::pack::shipped()).unwrap();
        let catalog = ambition_items::content_schema::lowered_item_catalog(crate::pack::shipped())
            .expect("the pack states its items");
        for (name, profile) in &profiles.profiles {
            for (id, _) in profile.starting_items.iter().flatten() {
                assert!(catalog.item_by_dialog_id(id).is_some(), "profile `{name}` names unknown item `{id}`");
            }
            for id in profile.map_item.iter().chain(&profile.map_writer) {
                assert!(catalog.item_by_dialog_id(id).is_some(), "profile `{name}` names unknown map item `{id}`");
            }
        }
    }
}
