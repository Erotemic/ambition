//! The metal detector (story mechanics SM19): while the bag holds it, a
//! driven body hears a beep that quickens as it nears a breakable that still
//! holds a reward in its room. A buried find is authored as such a
//! breakable (a mound of earth with an `OnBreak` reward); digging is
//! breaking it. Presentation only: the beep changes nothing in the
//! simulation.

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use ambition_items::{ItemCatalogRead, OwnedItems};
use ambition_platformer2d::breakables::BreakableFeature;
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
    players: Query<(Entity, &BodyPoseView), With<DrivingParticipant>>,
    finds: Query<(Entity, &ae::CenteredAabb, &BreakableFeature)>,
    rooms: LiveRooms,
    sound: Option<ambition_sfx::SfxWriter>,
    mut since: Local<f32>,
) {
    let detector = items.get().item(METAL_DETECTOR);
    let carried = powers.is_some_and(|powers| powers.every_item)
        || detector.is_some_and(|detector| owned.is_some_and(|owned| owned.has(detector)));
    *since += time.delta_secs();
    if !carried {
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
                .filter(move |(find, _, feature)| feature.holds_reward() && rooms.of(*find) == room)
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
}
