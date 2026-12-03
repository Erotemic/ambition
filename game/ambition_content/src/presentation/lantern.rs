//! An enabled Lantern widens the light in a dark room.

use bevy::prelude::*;

use ambition_items::{Item, ItemCatalogRead, OwnedItems};
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::presentation::PlayerLight;

/// How far a player's light reaches with the lantern (without it, 200).
const LANTERN_RADIUS: f32 = 360.0;
/// The lantern's flame, sRGB.
const LANTERN_COLOR: [f32; 3] = [1.0, 0.78, 0.48];

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, carry_the_lantern);
}

fn carry_the_lantern(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    settings: Option<Res<UserSettings>>,
    light: Option<Res<PlayerLight>>,
    mut commands: Commands,
) {
    let enabled = owned.is_some_and(|owned| owned.has(Item::Lantern))
        && items.get().dialog_id(Item::Lantern).is_some_and(|id| {
            settings.as_deref().is_none_or(|settings| settings.presentation_item_enabled(id))
        });
    let wanted =
        if enabled { PlayerLight { radius: LANTERN_RADIUS, color: Some(LANTERN_COLOR) } } else { PlayerLight::default() };
    if light.as_deref() != Some(&wanted) {
        commands.insert_resource(wanted);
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
        assert_eq!(*app.world().resource::<PlayerLight>(), PlayerLight::default());
        app.world_mut().resource_mut::<OwnedItems>().grant(ambition_items::test_item_catalog(), Item::Lantern, 1);
        app.update();
        let light = *app.world().resource::<PlayerLight>();
        assert_eq!(light.radius, LANTERN_RADIUS);
        assert_eq!(light.color, Some(LANTERN_COLOR));
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern");
        app.update();
        assert_eq!(*app.world().resource::<PlayerLight>(), PlayerLight::default());
        assert!(app.world().resource::<OwnedItems>().has(Item::Lantern));
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern");
        app.update();
        assert_eq!(app.world().resource::<PlayerLight>().radius, LANTERN_RADIUS);
        app.insert_resource(OwnedItems::default());
        app.update();
        assert_eq!(*app.world().resource::<PlayerLight>(), PlayerLight::default(), "a bag without it gives it back");
    }
}
