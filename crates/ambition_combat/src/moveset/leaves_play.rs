//! A body that leaves play or restarts ends its move.

use bevy::prelude::Entity;

use super::{cancel_move_playback, MoveEnd, MovePlayback, StoredMoveCharge};

/// End playback and remove strike volumes after death or removal from play.
/// Reapply this invariant each tick, including after a snapshot restore.
/// Pausing playback would leave its strike volumes active.
pub fn end_moves_for_bodies_out_of_play(
    mut commands: bevy::prelude::Commands,
    mut playing: bevy::prelude::Query<(
        Entity,
        &mut MovePlayback,
        Option<&ambition_characters::actor::BodyHealth>,
        bevy::prelude::Has<crate::death_rules::OutOfPlay>,
    )>,
) {
    for (body, mut playback, health, out_of_play) in &mut playing {
        if crate::util::body_is_untouchable(health, out_of_play, None) {
            cancel_move_playback(&mut commands, body, &mut playback, MoveEnd::LeftPlay);
        }
    }
}

/// A restarted body starts with no move and no banked charge: a restart is
/// the body leaving play ([`MoveEnd::LeftPlay`]), whichever reset performed
/// it. A death already ends the move above; this covers the resets of a
/// living body (a room replay, a hazard respawn, a round). A reset that needs
/// the move gone within its own tick still cancels it there.
pub fn end_moves_on_restart(
    restart: bevy::prelude::On<ambition_platformer2d_core::BodyRestarted>,
    mut commands: bevy::prelude::Commands,
    mut playing: bevy::prelude::Query<&mut MovePlayback>,
) {
    if let Ok(mut playback) = playing.get_mut(restart.entity) {
        cancel_move_playback(&mut commands, restart.entity, &mut playback, MoveEnd::LeftPlay);
    } else {
        commands.entity(restart.entity).try_remove::<StoredMoveCharge>();
    }
}
