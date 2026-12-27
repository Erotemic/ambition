//! An enabled Lantern widens the light in a dark room, and so does walking
//! with a body that holds a lit item (the story: Cricket's flashlight lights the
//! Hobford party's way, so Scout can join them in the salt mine without a
//! lantern).

use bevy::prelude::*;

use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d::persistence::settings::{ToggleState, UserSettings};
use ambition_platformer2d::presentation::PlayerLight;
use ambition_characters::control::DrivingParticipant;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_platformer2d_shared_tangle::held_item_art::HeldItemArtManifest;
use ambition_sim_view::{BodyPoseView, HeldItemView};

/// The range of the Lantern in world units.
const LANTERN_RADIUS: f32 = 360.0;
/// The lantern's flame, sRGB.
const LANTERN_COLOR: [f32; 3] = [1.0, 0.78, 0.48];

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, carry_the_lantern);
}

/// The lantern's catalog id.
const LANTERN: &str = "lantern";

/// How near a lit item in a hand Scout must be to see by it, world units.
const BEARER_REACH: f32 = 420.0;

/// Whether a player body is within [`BEARER_REACH`] of a lit item that a body
/// of its room holds (`light` in `held_item_art.ron`: a flashlight). Its own
/// hand counts.
fn near_a_lit_item(
    players: &Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    held: Option<&HeldItemView>,
    art: Option<&HeldItemArtManifest>,
    rooms: &LiveRooms,
) -> bool {
    let (Some(held), Some(art)) = (held, art) else { return false };
    let lit = |id: &str| art.effective().into_iter().any(|entry| entry.item_id == id && entry.light.is_some());
    held.0.iter().filter(|item| lit(&item.item_id)).any(|item| {
        players.iter().any(|(player, at)| {
            let room = rooms.of(player);
            room.is_some() && item.room == room && (item.pos - at.pos).length() <= BEARER_REACH
        })
    })
}

fn carry_the_lantern(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    settings: Option<Res<UserSettings>>,
    light: Option<Res<PlayerLight>>,
    players: Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    held: Option<Res<HeldItemView>>,
    art: Option<Res<HeldItemArtManifest>>,
    rooms: LiveRooms,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut commands: Commands,
) {
    // The catalog's lantern, by its id: a catalog without one has no lantern.
    let lantern = items.get().item(LANTERN);
    let enabled = lantern.is_some_and(|lantern| {
        owned.is_some_and(|owned| owned.has(lantern))
            && items.get().toggle_state(lantern, settings.as_deref()).is_some_and(ToggleState::is_on)
    });
    let enabled = enabled
        || near_a_lit_item(&players, held.as_deref(), art.as_deref(), &rooms)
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
        app.world_mut().resource_mut::<UserSettings>().choose_presentation_item("lantern", ToggleState::Off);
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
        assert!(app.world().resource::<OwnedItems>().has(ambition_platformer2d::items::test_item("lantern")));
        app.world_mut().resource_mut::<UserSettings>().choose_presentation_item("lantern", ToggleState::On);
        app.update();
        assert_eq!(app.world().resource::<PlayerLight>().radius, LANTERN_RADIUS);
        app.insert_resource(OwnedItems::default());
        app.update();
        assert!(!app.world().contains_resource::<PlayerLight>());
    }

    #[test]
    fn walking_with_who_holds_a_lit_item_lights_the_way() {
        use ambition_characters::actor::GestureHand;
        use ambition_characters::control::PlayerSlot;
        use ambition_platformer2d_shared_tangle::held_item_art::{HeldItemArtAppExt, HeldItemArtEntry, HeldItemLight};
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        use ambition_sim_view::{HeldItemFact, ItemHolder};
        let mut app = App::new();
        app.init_resource::<OwnedItems>();
        app.init_resource::<UserSettings>();
        app.insert_resource(ambition_items::test_item_catalog().clone());
        let art = |id: &str| HeldItemArtEntry::new(id, "a.png", Vec2::new(40.0, 18.0));
        app.register_held_item_art([
            art("axe"),
            art("flashlight").lit(HeldItemLight { reach: 200.0, lens: 0.5, color: [1.0, 0.9, 0.6] }),
        ]);
        install(&mut app);
        let mine = LiveRoomInstance::ACTIVATION;
        let at = |x: f32| ambition_platformer2d_core::Vec2::new(x, 0.0);
        app.world_mut().spawn((DrivingParticipant(PlayerSlot(0)), InRoomInstance(mine), BodyPoseView { pos: at(0.0), ..Default::default() }));
        let held = |id: &str, x: f32, room| HeldItemFact {
            hand_world: at(x),
            support: None,
            pos: at(x),
            size: at(40.0),
            facing: 1.0,
            item_id: id.into(),
            material: Default::default(),
            ranged: false,
            aim: None,
            swing: None,
            played: false,
            room: Some(room),
            holder: ItemHolder { body: Entity::PLACEHOLDER, feature: None, hand: GestureHand::Near },
        };
        let mut lit = |facts: Vec<HeldItemFact>| {
            app.insert_resource(HeldItemView(facts));
            app.update();
            app.world().get_resource::<PlayerLight>().map(|light| light.radius)
        };
        assert_eq!(lit(vec![held("flashlight", 2000.0, mine), held("axe", 100.0, mine)]), None, "far from the light, and an axe gives none");
        assert_eq!(lit(vec![held("flashlight", 300.0, mine)]), Some(LANTERN_RADIUS), "beside Cricket, Scout sees by the party's light");
        assert_eq!(lit(vec![held("flashlight", 300.0, mine.next())]), None, "the light is in another room");
    }
}
