//! An enabled Lantern widens the light in a dark room, and so does walking
//! with a light-bearer of the Hobford party (the story: the party brings
//! light, so Scout can join them in the salt mine without a lantern).

use bevy::prelude::*;

use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::presentation::PlayerLight;
use ambition_characters::control::DrivingParticipant;
use ambition_characters::actor::CharacterForm;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::BodyPoseView;

/// The range of the Lantern in world units.
const LANTERN_RADIUS: f32 = 360.0;
/// The lantern's flame, sRGB.
const LANTERN_COLOR: [f32; 3] = [1.0, 0.78, 0.48];

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, carry_the_lantern);
}

/// The lantern's catalog id.
const LANTERN: &str = "lantern";

/// The characters who carry a light: Cricket, the party's wizard.
const LIGHT_BEARERS: &[&str] = &["npc_hobford_cricket"];

/// How near a light-bearer Scout must be to see by their light, world units.
const BEARER_REACH: f32 = 420.0;

/// Whether a player body stands within [`BEARER_REACH`] of a light-bearer in
/// its own room.
fn near_a_light_bearer(
    players: &Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    bearers: &Query<(Entity, &CharacterForm, &BodyPoseView), Without<DrivingParticipant>>,
    rooms: &LiveRooms,
) -> bool {
    players.iter().any(|(player, at)| {
        let Some(room) = rooms.of(player) else { return false };
        bearers.iter().any(|(bearer, form, bearer_at)| {
            LIGHT_BEARERS.contains(&form.id())
                && rooms.of(bearer) == Some(room)
                && (bearer_at.pos - at.pos).length() <= BEARER_REACH
        })
    })
}

fn carry_the_lantern(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    settings: Option<Res<UserSettings>>,
    light: Option<Res<PlayerLight>>,
    players: Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    bearers: Query<(Entity, &CharacterForm, &BodyPoseView), Without<DrivingParticipant>>,
    rooms: LiveRooms,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut commands: Commands,
) {
    // The catalog's lantern, by its id: a catalog without one has no lantern.
    let lantern = items.get().item(LANTERN);
    let enabled = lantern.is_some_and(|lantern| {
        owned.is_some_and(|owned| owned.has(lantern))
            && settings
                .as_deref()
                .is_none_or(|settings| settings.presentation_item_enabled(LANTERN, items.get().starts_on(lantern)))
    });
    let enabled = enabled
        || near_a_light_bearer(&players, &bearers, &rooms)
        || powers.is_some_and(|powers| powers.carry_light);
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
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern", true);
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
        assert!(app.world().resource::<OwnedItems>().has(ambition_platformer2d::items::test_item("lantern")));
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item("lantern", true);
        app.update();
        assert_eq!(app.world().resource::<PlayerLight>().radius, LANTERN_RADIUS);
        app.insert_resource(OwnedItems::default());
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
    }

    #[test]
    fn walking_with_the_partys_light_bearer_lights_the_way() {
        use ambition_characters::control::PlayerSlot;
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        let mut app = App::new();
        app.init_resource::<OwnedItems>();
        app.init_resource::<UserSettings>();
        app.insert_resource(ambition_items::test_item_catalog().clone());
        install(&mut app);
        let mine = LiveRoomInstance::ACTIVATION;
        let at = |x: f32| BodyPoseView { pos: ambition_platformer2d_core::Vec2::new(x, 0.0), ..Default::default() };
        app.world_mut().spawn((DrivingParticipant(PlayerSlot(0)), InRoomInstance(mine), at(0.0)));
        let cricket = app.world_mut().spawn((CharacterForm::new("npc_hobford_cricket"), InRoomInstance(mine), at(2000.0))).id();
        app.world_mut().spawn((CharacterForm::new("npc_hobford_duckworth"), InRoomInstance(mine), at(100.0)));
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>(), "far from Cricket, and Duckworth carries no light");
        app.world_mut().entity_mut(cricket).insert(at(300.0));
        app.update();
        assert_eq!(app.world().resource::<PlayerLight>().radius, LANTERN_RADIUS, "beside Cricket, Scout sees by the party's light");
        app.world_mut().entity_mut(cricket).insert(InRoomInstance(mine.next()));
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>(), "Cricket's light is in another room");
    }
}
