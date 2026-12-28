//! The little moon in the Western's sky. The Western goes round a gas giant,
//! which always stands in its sky; so does one more moon, a small one, and
//! every so often it goes by. The aliens live there
//! ([`crate::sky::ALIEN_MOON`]).
//!
//! It is as far as the sky is: it keeps its place in the view as the view
//! moves, behind the far country.

use bevy::prelude::*;

use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_render::rendering::{ParallaxPresentationSet, PreparedSpriteFrame, RoomVisual, ViewCameraSet, WorldSpriteRaster};
use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;

const ART: &str = "backgrounds/sky_parts/mockingbird_moon.png";
/// In front of the sky's picture (-18), behind the farthest country (-17).
const Z: f32 = -17.6;
/// Seconds from one time that it goes by to the next, and how long it takes.
const EVERY: f32 = 150.0;
const CROSSING: f32 = 55.0;
/// Its width by the height of the view.
const WIDTH: f32 = 0.045;

#[derive(Component)]
struct PassingMoon;

/// Where it is in the view at `seconds`, in shares of the half-view right and
/// up from the middle, and how clearly it is seen. `None` while it is away.
fn passes(seconds: f32) -> Option<(Vec2, f32)> {
    let share = seconds.rem_euclid(EVERY) / CROSSING;
    (share < 1.0).then(|| {
        let across = 1.12 - 2.24 * share;
        let up = 0.80 - 0.28 * across * across;
        (Vec2::new(across, up), (share.min(1.0 - share) * 12.0).min(1.0) * 0.92)
    })
}

/// An outdoor room of the Western.
fn has_this_sky(id: &str, biome: Option<&str>) -> bool {
    id.starts_with("frontier_") && !biome.unwrap_or("").ends_with("_interior")
}

fn hang_the_moon(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    hung: Query<&InRoomInstance, With<PassingMoon>>,
    asset_server: Res<AssetServer>,
    session: Option<Res<ActiveSessionScope>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        if !has_this_sky(&spec.id, spec.metadata.biome.as_deref()) || hung.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        let picture = Sprite {
            image: asset_server.load(ART),
            color: Color::NONE,
            custom_size: Some(Vec2::ONE),
            ..default()
        };
        commands.spawn_session_scoped(
            scope.in_room(Some(room)),
            (
                Name::new("The little moon"),
                PreparedSpriteFrame::centered(picture).with_plane(),
                Transform::from_xyz(0.0, 0.0, Z),
                RoomVisual,
                PassingMoon,
            ),
        );
    }
}

fn move_the_moon(
    time: Res<Time>,
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    mut moons: Query<(&InRoomInstance, &mut Transform, WorldSpriteRaster), With<PassingMoon>>,
) {
    let passing = passes(time.elapsed_secs_wrapped());
    for (stamp, mut transform, mut raster) in &mut moons {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some(frame) = views.iter().filter_map(|view| view.frame()).find(|frame| frame.room == stamp.0) else {
            continue;
        };
        let (place, seen) = passing.unwrap_or((Vec2::ZERO, 0.0));
        let view = frame.snapshot.visible_view;
        let middle = world_to_bevy(&definition.spec().world, frame.snapshot.center_world, Z);
        let at = middle + (place * Vec2::new(view.x, view.y) * 0.5).extend(0.0);
        transform.set_if_neq(Transform::from_translation(at).with_scale(Vec3::new(view.y * WIDTH, view.y * WIDTH, 1.0)));
        // A little green, and through the day's air.
        let color = Color::srgba(0.80, 0.98, 0.82, seen);
        raster.edit(|sprite| {
            if sprite.color != color {
                sprite.color = color;
            }
        });
    }
}

pub fn install(app: &mut App) {
    let under_it = super::in_a_room(|room| has_this_sky(&room.id, room.metadata.biome.as_deref()));
    bevy_system_sleep::sleep_until(app, &[], under_it, |app| {
        app.add_systems(
            Update,
            (hang_the_moon, move_the_moon)
                .chain()
                .after(ViewCameraSet)
                .after(ParallaxPresentationSet)
                .run_if(resource_exists::<AssetServer>),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It comes in from past one side, goes out past the other, and is away
    /// for longer than it is there.
    #[test]
    fn it_goes_by_and_is_gone() {
        let (first, seen) = passes(0.0).unwrap();
        assert!(first.x > 1.0 && seen == 0.0);
        let (last, _) = passes(CROSSING - 0.01).unwrap();
        assert!(last.x < -1.0);
        let (middle, seen) = passes(CROSSING * 0.5).unwrap();
        assert!(middle.x.abs() < 0.01 && middle.y < 0.95 && seen > 0.9);
        assert!(passes(CROSSING + 1.0).is_none() && CROSSING * 2.0 < EVERY);
    }
}
