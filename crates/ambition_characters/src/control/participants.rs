//! The character of a seat stays the same when its player drives another body.
use super::PlayerSlot;
use ambition_platformer2d_core::snapshot::{put_u32, put_u8, Reader, SnapshotState};
use bevy::prelude::*;

/// Membership belongs to the session root and survives body replacement.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionParticipants {
    slots: std::collections::BTreeMap<u8, Option<ambition_entity_catalog::CharacterId>>,
}

impl SessionParticipants {
    pub fn contains(&self, slot: PlayerSlot) -> bool {
        self.slots.contains_key(&slot.0)
    }

    pub fn iter(&self) -> impl Iterator<Item = PlayerSlot> + '_ {
        self.slots.keys().copied().map(PlayerSlot)
    }

    /// Possession and changes of costume leave the home character in place.
    pub fn home(&self, slot: PlayerSlot) -> Option<&str> {
        self.slots.get(&slot.0)?.as_ref().map(|id| id.as_str())
    }

    pub fn admit(&mut self, slot: PlayerSlot) -> bool {
        self.admit_as(slot, None)
    }

    pub fn admit_as(&mut self, slot: PlayerSlot, home: Option<ambition_entity_catalog::CharacterId>) -> bool {
        if let std::collections::btree_map::Entry::Vacant(entry) = self.slots.entry(slot.0) {
            entry.insert(home);
            return true;
        }
        false
    }

    pub fn remove(&mut self, slot: PlayerSlot) -> bool {
        self.slots.remove(&slot.0).is_some()
    }
}

impl SnapshotState for SessionParticipants {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.slots.len() as u32);
        for (&slot, home) in &self.slots {
            put_u8(out, slot);
            ambition_platformer2d_core::snapshot::put_str(out, home.as_ref().map_or("", |id| id.as_str()));
        }
    }

    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        let count = reader.u32()? as usize;
        if count > usize::from(u8::MAX) + 1 { return None; }
        let mut members = Self::default();
        for _ in 0..count {
            let slot = reader.u8()?;
            if members.slots.last_key_value().is_some_and(|(&last, _)| last >= slot) {
                return None;
            }
            let id = reader.str()?;
            members.admit_as(PlayerSlot(slot), (!id.is_empty()).then(|| id.into()));
        }
        Some(members)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::snapshot::{decode_state, encode_state};

    #[test]
    fn membership_has_one_canonical_order_and_round_trips() {
        let mut first = SessionParticipants::default();
        let mut second = SessionParticipants::default();
        for slot in [3, 0, 1, 3] {
            first.admit(PlayerSlot(slot));
        }
        for slot in [1, 3, 0] {
            second.admit(PlayerSlot(slot));
        }
        first.admit_as(PlayerSlot(2), Some("traveller".into()));
        second.admit_as(PlayerSlot(2), Some("traveller".into()));
        assert_eq!(first.home(PlayerSlot(2)), Some("traveller"));
        assert_eq!(first, second);
        let bytes = encode_state(&first);
        assert_eq!(bytes, encode_state(&second));
        assert_eq!(decode_state::<SessionParticipants>(&bytes), Some(first));
        assert!(second.remove(PlayerSlot(1)));
        assert!(!second.contains(PlayerSlot(1)));
        assert!(!second.remove(PlayerSlot(1)));
    }
}
