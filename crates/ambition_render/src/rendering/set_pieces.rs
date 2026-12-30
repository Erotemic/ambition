//! Draw a live room's set pieces: each prop of a named set piece at its
//! offset, shown or hidden ([`ambition_platformer2d_world::rooms::RoomSetPieces`]).

use bevy::prelude::*;

use super::primitives::PropVisual;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
use ambition_platformer2d_world::rooms::RoomSetPieces;

/// Where a set piece's prop was spawned: its offset is added to this.
#[derive(Component, Clone, Copy, Debug)]
pub struct SetPieceHome {
    translation: Vec3,
    rotation: Quat,
}

/// The scene can play a row over the normal prop animation.
#[derive(Component)]
pub struct SceneClip(pub ambition_sim_view::ClipRequest);

/// Put each set piece's props where their room's set pieces say.
pub fn pose_set_pieces(
    mut commands: Commands,
    rooms: Query<(&LiveRoomInstance, &RoomSetPieces), With<RoomInstanceRoot>>,
    mut props: Query<(Entity, &PropVisual, &InRoomInstance, &mut Transform, &mut Visibility, Option<&SetPieceHome>, Option<&SceneClip>)>,
) {
    for (entity, prop, room, mut transform, mut visibility, home, previous) in &mut props {
        let piece = rooms.iter().find(|(live, _)| **live == room.0).and_then(|(_, pieces)| pieces.get(&prop.name));
        if let Some((row, phase)) = piece.and_then(|piece| piece.clip()) {
            let clip = ambition_sim_view::ClipRequest::named(row.into()).timed(ambition_sim_view::ClipTime::Phase(phase));
            if previous.is_none_or(|old| old.0 != clip) {
                commands.entity(entity).try_insert(SceneClip(clip));
            }
        } else if previous.is_some() {
            commands.entity(entity).try_remove::<SceneClip>();
        }
        let Some(piece) = piece else {
            continue;
        };
        let home = match home {
            Some(home) => *home,
            None => {
                // `try_insert`: room teardown can despawn the prop before
                // this deferred write lands.
                let home = SetPieceHome { translation: transform.translation, rotation: transform.rotation };
                commands.entity(entity).try_insert(home);
                home
            }
        };
        let [dx, dy] = piece.offset();
        let at = home.translation + Vec3::new(dx, -dy, 0.0);
        if transform.translation != at {
            transform.translation = at;
        }
        let rotation = home.rotation * Quat::from_rotation_z(-piece.angle().to_radians());
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
        let shown = if piece.shown() { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != shown {
            *visibility = shown;
        }
    }
}
