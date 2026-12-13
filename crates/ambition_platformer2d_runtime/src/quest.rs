//! Gameplay-core adapter for the generic quest runtime.
//!
//! Quest data, events, registry, and save mirroring live in
//! `ambition_persistence::quest`, and every consumer names that crate
//! directly. The only piece here is the room-specific producer that
//! translates the live rooms (`ambition_platformer2d_world`) into a generic
//! `RoomEntered` quest event. It sits in the runtime, which installs it and
//! depends on both; neither of those crates depends on the other.

use bevy::prelude::*;

/// Push a `RoomEntered` quest event for each room the session entered on this
/// tick ([`RoomEntries`]: once per room id, as it becomes live; none during a
/// room replay).
///
/// [`RoomEntries`]: ambition_platformer2d_world::rooms::RoomEntries
pub fn push_room_entered_quest_events(
    entries: ambition_platformer2d_world::rooms::RoomEntriesRef,
    mut registry: ResMut<ambition_persistence::quest::QuestRegistry>,
) {
    for entry in entries.entered() {
        registry.push_event(ambition_persistence::quest::QuestAdvanceEvent::RoomEntered(
            entry.id.clone(),
        ));
    }
}
