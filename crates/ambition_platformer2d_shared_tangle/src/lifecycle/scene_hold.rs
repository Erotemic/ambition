//! Whether a scene holds a live room, in the room's own vocabulary.
//!
//! Cutscene playback publishes it on each live room's root; a reader asks
//! the room ("is a scene holding you?") without knowing how playback decides
//! it (a scene of the whole world, a room's own scene, one being skipped).
//! A composition without playback has none, and no scene holds any room.

use bevy::prelude::*;

/// A scene holds this live room: its bodies are held, and its story waits.
///
/// On the root, as [`super::RoomPace`] is, so a room that rewinds gets back
/// the hold it had. It is rollback state, not a projection rebuilt before its
/// readers: the story tick reads it before playback's phase runs.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneHold(pub bool);

impl SceneHold {
    /// Is the room held?
    pub fn held(hold: Option<&Self>) -> bool {
        hold.is_some_and(|hold| hold.0)
    }
}

/// The rollback localizer's value of [`SceneHold`].
pub fn scene_hold_probe(hold: &SceneHold) -> u64 {
    u64::from(hold.0)
}
