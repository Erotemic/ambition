//! The metal detector (story mechanics SM19): while the bag holds it and the
//! player has it turned on in the menu, a driven body hears a beep that
//! quickens as it nears a buried find in its room. A buried find is a
//! breakable with the look `buried` and an `OnBreak` reward; digging is
//! breaking it. Other breakables are silent. Presentation only: the beep
//! changes nothing in the simulation.

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::BodyPoseView;

/// The detector's catalog id.
pub const METAL_DETECTOR: &str = "metaldetector";
/// How far the detector hears a find, world units.
pub const DETECTOR_RANGE: f32 = 480.0;
/// Seconds between beeps at the edge of the range and over the find.
const SLOWEST_BEEP_S: f32 = 1.0;
const FASTEST_BEEP_S: f32 = 0.12;

/// Seconds between beeps for a find `distance` away, or `None` out of range.
pub fn beep_interval(distance: f32) -> Option<f32> {
    (distance <= DETECTOR_RANGE).then(|| {
        let near = 1.0 - (distance / DETECTOR_RANGE).clamp(0.0, 1.0);
        SLOWEST_BEEP_S + (FASTEST_BEEP_S - SLOWEST_BEEP_S) * near
    })
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, sweep_the_detector);
}

#[allow(clippy::too_many_arguments)]
fn sweep_the_detector(
    time: Res<Time>,
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    powers: Option<Res<ae::DeveloperPowers>>,
    settings: Option<Res<UserSettings>>,
    players: Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    finds: Query<(Entity, &ae::CenteredAabb, &BreakableFeature)>,
    rooms: LiveRooms,
    sound: Option<ambition_sfx::SfxWriter>,
    mut since: Local<f32>,
) {
    *since += time.delta_secs();
    let Some(detector) = items.get().item(METAL_DETECTOR) else { return };
    let carried = powers.is_some_and(|powers| powers.every_item) || owned.is_some_and(|owned| owned.has(detector));
    let starts_on = items.get().starts_on(detector);
    let on = settings.map_or(starts_on, |settings| settings.presentation_item_enabled(METAL_DETECTOR, starts_on));
    if !carried || !on {
        return;
    }
    let Some(mut sound) = sound else { return };
    let (rooms, finds) = (&rooms, &finds);
    let nearest = players
        .iter()
        .flat_map(|(player, at)| {
            let room = rooms.of(player);
            finds
                .iter()
                .filter(move |(find, _, feature)| feature.holds_buried_reward() && rooms.of(*find) == room)
                .map(move |(_, bounds, _)| ((bounds.center - at.pos).length(), at.pos))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((distance, at)) = nearest else { return };
    let Some(interval) = beep_interval(distance) else { return };
    if *since < interval {
        return;
    }
    *since = 0.0;
    sound.write(ambition_sfx::SfxMessage::Play {
        id: ambition_sfx::ids::ITEM_METAL_DETECTOR_BEEP,
        emitter: ambition_sfx::SfxEmitter::point(Vec2::new(at.x, at.y)),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beep_quickens_toward_the_find() {
        assert_eq!(beep_interval(DETECTOR_RANGE + 1.0), None);
        let far = beep_interval(DETECTOR_RANGE).unwrap();
        let near = beep_interval(10.0).unwrap();
        assert!(near < far && (far - SLOWEST_BEEP_S).abs() < 1e-4);
    }

    /// The detector is silent until the player turns it on, with god mode's
    /// Every Item too, and then sings only for a buried find.
    #[test]
    fn it_sings_only_while_on_and_only_for_a_buried_find() {
        use ambition_characters::control::PlayerSlot;
        use ambition_platformer2d::breakables::BURIED_LOOK;
        fn beeps(app: &mut App) -> usize {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs(2));
            app.update();
            app.world_mut().resource_mut::<Messages<ambition_sfx::OwnedSfxMessage>>().drain().count()
        }
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<UserSettings>();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.insert_resource(ambition_items::test_item_catalog().clone());
        app.insert_resource(ae::DeveloperPowers { every_item: true, ..Default::default() });
        install(&mut app);
        app.world_mut().spawn((DrivingParticipant(PlayerSlot(0)), BodyPoseView::default()));
        let holding = |look: &str| {
            BreakableFeature::new(ambition_platformer2d::interaction::Breakable::new("find", 1))
                .with_look(Some(look.to_owned()))
                .with_reward(ambition_entity_catalog::placements::BreakableReward::ByDamage { currency: 5 })
        };
        let at = ae::CenteredAabb::from_center_size(ae::Vec2::new(40.0, 0.0), ae::Vec2::splat(16.0));
        let find = app.world_mut().spawn((at, holding(BURIED_LOOK))).id();
        assert_eq!(beeps(&mut app), 0, "off until the player turns it on");
        app.world_mut().resource_mut::<UserSettings>().toggle_presentation_item(METAL_DETECTOR, false);
        assert_eq!(beeps(&mut app), 1, "on, beside a buried find");
        app.world_mut().entity_mut(find).insert(holding("breakable_wood_crate"));
        assert_eq!(beeps(&mut app), 0, "a crate with a reward is silent");
    }
}
