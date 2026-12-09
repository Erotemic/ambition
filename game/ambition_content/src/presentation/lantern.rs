//! An enabled Lantern widens the light in a dark room.

use bevy::prelude::*;

use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::presentation::PlayerLight;

/// The range of the Lantern in world units.
const LANTERN_RADIUS: f32 = 360.0;
/// The lantern's flame, sRGB.
const LANTERN_COLOR: [f32; 3] = [1.0, 0.78, 0.48];

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, carry_the_lantern);
}

/// The lantern's catalog id.
const LANTERN: &str = "lantern";

fn carry_the_lantern(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    settings: Option<Res<UserSettings>>,
    light: Option<Res<PlayerLight>>,
    mut commands: Commands,
) {
    // The catalog's lantern, by its id: a catalog without one has no lantern.
    let lantern = items.get().item(LANTERN);
    let enabled = lantern.is_some_and(|lantern| owned.is_some_and(|owned| owned.has(lantern)))
        && settings.as_deref().is_none_or(|settings| settings.presentation_item_enabled(LANTERN));
    let wanted = enabled.then_some(PlayerLight { radius: LANTERN_RADIUS, color: Some(LANTERN_COLOR) });
    if light.as_deref().copied() != wanted {
        if let Some(wanted) = wanted {
            commands.insert_resource(wanted);
        } else {
            commands.remove_resource::<PlayerLight>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owned_lantern_widens_the_light_only_while_enabled() {
        let mut app = App::new();
        app.init_resource::<OwnedItems>();
        app.init_resource::<UserSettings>();
        app.insert_resource(ambition_items::test_item_catalog().clone());
        install(&mut app);
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
        app.world_mut().resource_mut::<OwnedItems>().grant(ambition_items::test_item_catalog(), ambition_platformer2d::items::test_item("lantern"), 1);
        app.update();
        let light = *app.world().resource::<PlayerLight>();
        assert_eq!(light.radius, LANTERN_RADIUS);
        assert_eq!(light.color, Some(LANTERN_COLOR));
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern");
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
        assert!(app.world().resource::<OwnedItems>().has(ambition_platformer2d::items::test_item("lantern")));
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern");
        app.update();
        assert_eq!(app.world().resource::<PlayerLight>().radius, LANTERN_RADIUS);
        app.insert_resource(OwnedItems::default());
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
    }
}
