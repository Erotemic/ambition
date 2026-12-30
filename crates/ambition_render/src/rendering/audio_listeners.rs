//! Project local observers into world-space audio listening positions.

use ambition_platformer2d_core::AabbExt;
pub use ambition_platformer2d_world::sound_source::SoundSource;
use ambition_sfx::SfxListeners;
use ambition_sim_view::{camera_snapshot::ResolvedCameraSnapshot, LocalView};
use bevy::prelude::*;

/// Listen at each view's followed body, independent of camera zoom and easing,
/// in the space of the live room the view frames: a sound made in another
/// room at the same coordinates is not heard (ISL-1b).
pub fn publish_audio_listeners(
    views: Query<&ResolvedCameraSnapshot, With<LocalView>>,
    mut listeners: ResMut<SfxListeners>,
) {
    listeners.clear();
    for frame in views.iter().filter_map(ResolvedCameraSnapshot::frame) {
        listeners.listen(
            frame.follow_world,
            ambition_vfx::sfx_space(Some(frame.room)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sim_view::camera_snapshot::{CameraSnapshot2d, ResolvedCameraFrame};
    #[test]
    fn each_local_view_hears_its_subject_and_removed_views_leave_no_listener() {
        let mut app = App::new();
        app.init_resource::<SfxListeners>()
            .add_systems(Update, publish_audio_listeners);
        let mut views = Vec::new();
        for position in [Vec2::ZERO, Vec2::new(500.0, 300.0)] {
            views.push(app.world_mut().spawn((LocalView, ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
                snapshot: CameraSnapshot2d::default(), follow_world: position,
                room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION,
            })))).id());
        }
        app.update();
        assert_eq!(app.world().resource::<SfxListeners>().0.len(), 2);
        assert!(app
            .world()
            .resource::<SfxListeners>()
            .0
            .contains(&Vec2::new(500.0, 300.0)));
        for view in views {
            app.world_mut().despawn(view);
        }
        app.update();
        assert!(app.world().resource::<SfxListeners>().0.is_empty());
    }
}

/// An unsaved source and a test listener in room coordinates.
#[derive(Resource, Default)]
pub struct SoundPreview {
    pub room: String,
    pub source: Option<(String, Vec2, SoundSource)>,
    pub listener: Option<Vec2>,
}

/// Stop each loop when its last local view leaves the room.
pub(super) fn room_sounds(
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    listeners: Res<SfxListeners>,
    preview: Option<Res<SoundPreview>>,
    loops: Option<ambition_sfx::SfxLoopWriter>,
    mut held: Local<std::collections::BTreeSet<ambition_sfx::SfxLoopKey>>,
) {
    use ambition_sfx::{SfxEmitter, SfxFalloff, SfxId, SfxLoopKey, SfxShape};
    let Some(mut loops) = loops else { return };
    let mut next = std::collections::BTreeSet::new();
    if let Some(rooms) = rooms {
        for (room, definition) in rooms.live_rooms() {
            let space = ambition_vfx::sfx_space(Some(room));
            if !listeners.1.contains(&space) {
                continue;
            }
            let spec = rooms.rooms().spec(definition);
            let draft = preview.as_deref().filter(|p| p.room == spec.id);
            for source in &spec.sounds {
                let pos = source.aabb.center();
                let (mut at, sound) = draft
                    .and_then(|p| p.source.as_ref())
                    .filter(|(id, _, _)| *id == source.id)
                    .map_or((Vec2::new(pos.x, pos.y), &source.payload), |(_, at, s)| {
                        (*at, s)
                    });
                if let Some(ear) = draft.and_then(|p| p.listener) {
                    if let Some(index) = listeners.1.iter().position(|s| *s == space) {
                        at += listeners.0[index] - ear;
                    }
                }
                let key = SfxLoopKey(
                    SfxId::new(&format!("room-sound/{}/{}", room.ordinal(), source.id)).hash(),
                );
                let emitter = SfxEmitter::Spatial {
                    space,
                    shape: SfxShape::Point(at),
                    falloff: SfxFalloff::new(sound.full, sound.silent).with_level(sound.gain),
                };
                loops.hold(key, SfxId::new(&sound.cue), emitter, 0.08);
                next.insert(key);
            }
        }
    }
    for key in held.difference(&next) {
        loops.stop(*key, 0.12);
    }
    *held = next;
}
