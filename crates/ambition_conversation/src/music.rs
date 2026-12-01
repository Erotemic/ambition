//! Conversation-selected music is presentation state owned by the live room a
//! conversation opened in.
//!
//! It bypasses [`crate::ledger::NarrativeInputLedger`] because simulation state
//! never depends on the soundtrack. A request outlives the dialogue that
//! created it: a challenge's music keeps playing after the conversation closes.
//! It ends when its room retires, when the body that asked leaves that room, or
//! when the same room asks for something else (an empty id hands the room its
//! own music back).

use std::collections::BTreeMap;

use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::Resource;

/// One room's narrative music and the body that asked for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NarrativeMusic {
    pub track: String,
    /// The conversation's initiator, by identity. `None` for a conversation
    /// with no in-world initiator; such a request ends with its room.
    pub requester: Option<SimId>,
}

/// The track each live room's conversation asked to hear.
///
/// Keyed by the live room instance the conversation opened in
/// (`ConversationInstanceId::room`, a `LiveRoomInstance` ordinal; `None` for a
/// conversation with no room), so a request is never heard in, or cleared by,
/// another room. At most one request per room.
///
/// Ranked below an encounter's own music and below the radio, above the room
/// default and day phase.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct NarrativeMusicRequest {
    by_room: BTreeMap<Option<u32>, NarrativeMusic>,
}

impl NarrativeMusicRequest {
    /// The track asked for in live room `room`.
    pub fn track_in(&self, room: Option<u32>) -> Option<&str> {
        self.by_room.get(&room).map(|music| music.track.as_str())
    }

    /// Room `room` asks for `track`, replacing that room's earlier request. An
    /// empty id clears that room's request only.
    pub fn request(&mut self, room: Option<u32>, requester: Option<SimId>, track: &str) {
        if track.is_empty() {
            self.by_room.remove(&room);
        } else {
            self.by_room.insert(room, NarrativeMusic { track: track.to_string(), requester });
        }
    }

    /// Every request, by room.
    pub fn requests(&self) -> impl Iterator<Item = (Option<u32>, &NarrativeMusic)> {
        self.by_room.iter().map(|(room, music)| (*room, music))
    }

    /// End the request of each room in `rooms`.
    pub fn release(&mut self, rooms: impl IntoIterator<Item = Option<u32>>) {
        for room in rooms {
            self.by_room.remove(&room);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.by_room.is_empty()
    }

    pub fn clear(&mut self) {
        self.by_room.clear();
    }
}
