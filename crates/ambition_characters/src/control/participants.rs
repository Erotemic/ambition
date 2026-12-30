//! The character of a seat stays the same when its player drives another body.
use super::PlayerSlot;
use ambition_platformer2d_core::snapshot::{put_u32, put_u8, Reader, SnapshotState};
use bevy::prelude::*;

/// Membership belongs to the session root and survives body replacement.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionParticipants {
    pending: std::collections::BTreeMap<u8, u8>,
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

    pub fn has_home(&self, id: &str) -> bool {
        self.slots.values().flatten().any(|home| home.as_str() == id)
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

    pub fn request_home(&mut self, slot: PlayerSlot, index: u8) {
        if slot != PlayerSlot::PRIMARY && self.contains(slot) {
            self.pending.insert(slot.0, index);
        }
    }

    pub fn pending_home(&self, slot: PlayerSlot) -> Option<u8> {
        self.pending.get(&slot.0).copied()
    }

    pub fn finish_choice(&mut self, slot: PlayerSlot, id: Option<&str>) {
        if self.pending.remove(&slot.0).is_some() {
            if let (Some(home), Some(id)) = (self.slots.get_mut(&slot.0), id) {
                *home = Some(id.into());
            }
        }
    }

    pub fn remove(&mut self, slot: PlayerSlot) -> bool {
        self.pending.remove(&slot.0);
        self.slots.remove(&slot.0).is_some()
    }
}

impl SnapshotState for SessionParticipants {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.slots.len() as u32);
        for (&slot, home) in &self.slots {
            put_u8(out, slot);
            match self.pending.get(&slot) {
                None => put_u8(out, 0),
                Some(index) => {
                    put_u8(out, 1);
                    put_u8(out, *index);
                }
            }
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
            match reader.u8()? {
                0 => (),
                1 if slot != PlayerSlot::PRIMARY.0 => { members.pending.insert(slot, reader.u8()?); }
                _ => return None,
            }
            let id = reader.str()?;
            members.admit_as(PlayerSlot(slot), (!id.is_empty()).then(|| id.into()));
        }
        Some(members)
    }
}

/// Expand a name only for presentation. The seat, not the text, owns the choice.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PlayerNames<'w, 's> {
    seats: Query<'w, 's, &'static SessionParticipants>,
    cast: crate::session_cast::SessionCast<'w>,
}

impl PlayerNames<'_, '_> {
    pub fn home(&self, seat: PlayerSlot) -> Option<&str> {
        let seats = self.seats.single().ok()?;
        seats.home(seat).or_else(|| seats.home(PlayerSlot::PRIMARY))
    }

    pub fn name(&self, seat: PlayerSlot) -> &str {
        self.home(seat).and_then(|id| self.name_of(id)).unwrap_or_default()
    }

    pub fn name_of(&self, id: &str) -> Option<&str> {
        let cast = self.cast.get()?;
        let form = cast.get(id)?;
        let owner = form.form_of.as_deref().and_then(|key| cast.get(key)).unwrap_or(form);
        Some(owner.display_name.as_str())
    }

    pub fn address<'a>(&self, seat: PlayerSlot, text: &'a str) -> std::borrow::Cow<'a, str> {
        if text.contains("{player}") {
            std::borrow::Cow::Owned(text.replace("{player}", self.name(seat)))
        } else {
            std::borrow::Cow::Borrowed(text)
        }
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
