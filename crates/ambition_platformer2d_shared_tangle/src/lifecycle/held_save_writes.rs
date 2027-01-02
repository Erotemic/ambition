//! Save writes from rooms that rewind alone, held until their tick is
//! confirmed (`docs/systems/hosted-multiplayer.md`).
//!
//! A room that rewinds alone does not write the shared save from a tick it
//! may simulate again: its write of a save flag or a save switch is held
//! here, a rewind of the room takes back what it held after its save, and the
//! world applies the rest once the confirmed boundary passes their tick, in
//! the order written. So a value another room acts on is never taken back.
//!
//! The writing room reads its own held writes ([`HeldSaveWrites::own`]): a
//! room that greens an encounter's switches reads them green on its next
//! tick, as it would have read the save, and a room that toggles a switch
//! twice toggles what it wrote. Every other room reads the save.
//!
//! Each settled write keeps the value it replaced for the rewind horizon, so
//! a room replaying a tick before it reads the value as it read live
//! ([`HeldSaveWrites::present_as_of`]).
//!
//! Not rollback state: under one rollback authority nothing is held.

use bevy::prelude::*;

use super::{LiveRoomInstance, RoomWrite, SimulationIslands};

/// A save value a room writes: a flag, a switch, or whether a boss placement
/// is cleared, by id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SaveBit {
    Flag(String),
    /// A flag that is also a checkpoint: when it settles, the session
    /// establishes one ([`HeldSaveWrites::take_checkpoint_due`]). A checkpoint
    /// asked for on the tick of a held write would bank the save without it.
    CheckpointFlag(String),
    Switch(String),
    /// A boss placement's cleared row. `defeat_quest` is the archetype whose
    /// `BossDefeated` quest advance the defeat moves when it settles, caused
    /// by the placement so a checkpoint restore can take it back (Q56);
    /// `None` for a practice copy, which advances no quest.
    BossCleared { placement: String, defeat_quest: Option<String> },
}

impl SaveBit {
    /// Whether the room that writes it reads its own held write
    /// ([`HeldSaveWrites::own`]). A switch's readers in a room (the encounter
    /// it arms, the press that toggles it) and a boss row's (the defeat edge,
    /// a successor that wakes after it, the arena it opens) know their room.
    /// A flag is read by conditions that ask no room, so every room reads
    /// the save.
    pub fn writer_reads_own(&self) -> bool {
        !matches!(self, Self::Flag(_) | Self::CheckpointFlag(_))
    }

    /// Whether `other` names the same save value (a boss row by its
    /// placement alone).
    pub fn same_value(&self, other: &SaveBit) -> bool {
        match (self, other) {
            (Self::BossCleared { placement, .. }, Self::BossCleared { placement: other, .. }) => placement == other,
            (Self::Flag(id) | Self::CheckpointFlag(id), Self::Flag(other) | Self::CheckpointFlag(other)) => id == other,
            _ => self == other,
        }
    }
}

/// Keep a replacement as one operation until its room confirms the tick.
/// Only then do we know which previous result to clear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveChange {
    Bit(SaveBit, bool),
    Activity { name: String, result: String },
}

/// See the module doc.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldSaveWrites {
    held: Vec<(RoomWrite, SaveChange)>,
    /// `(tick, written, bit, before)`: the live tick a held write applied
    /// on, where it was written, and the value it replaced.
    replaced: Vec<(u64, RoomWrite, SaveBit, bool)>,
    /// The live values of the replaced bits while a room replay presents
    /// older ones.
    live: Option<Vec<(SaveBit, bool)>>,
    /// A [`SaveBit::CheckpointFlag`] settled, and no checkpoint answered it yet.
    checkpoint_due: bool,
}

impl HeldSaveWrites {
    /// Writes waiting for their tick to be confirmed.
    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Whether settling has work: a write to apply or a replaced row to age.
    pub fn has_work(&self) -> bool {
        !self.held.is_empty() || !self.replaced.is_empty()
    }

    /// Hold a write of `bit` to `on` from `written`.
    pub fn hold(&mut self, written: RoomWrite, bit: SaveBit, on: bool) {
        self.held.push((written, SaveChange::Bit(bit, on)));
    }

    fn bits(&self) -> impl DoubleEndedIterator<Item = (&RoomWrite, &SaveBit, &bool)> {
        self.held.iter().filter_map(|(written, change)| match change {
            SaveChange::Bit(bit, on) => Some((written, bit, on)),
            SaveChange::Activity { .. } => None,
        })
    }

    /// The value `room` last wrote to `bit` and is still held, if any, for
    /// a bit its writer reads ([`SaveBit::writer_reads_own`]).
    pub fn own(&self, room: LiveRoomInstance, bit: &SaveBit) -> Option<bool> {
        if !bit.writer_reads_own() {
            return None;
        }
        self.bits().rev().find(|(written, held, _)| written.room == room && held.same_value(bit)).map(|(.., on)| *on)
    }

    /// The value last written to `bit` by any room and still held.
    pub fn latest(&self, bit: &SaveBit) -> Option<bool> {
        self.bits().rev().find(|(_, held, _)| held.same_value(bit)).map(|(.., on)| *on)
    }

    /// The flags with a held write.
    pub fn held_flags(&self) -> impl Iterator<Item = &str> + '_ {
        self.bits().filter_map(|(_, bit, _)| match bit {
            SaveBit::Flag(id) | SaveBit::CheckpointFlag(id) => Some(id.as_str()),
            _ => None,
        })
    }

    /// A [`SaveBit::CheckpointFlag`] settled: the next live tick owes a
    /// checkpoint.
    pub fn owe_checkpoint(&mut self) {
        self.checkpoint_due = true;
    }

    /// Whether a checkpoint is owed, once.
    pub fn take_checkpoint_due(&mut self) -> bool {
        std::mem::take(&mut self.checkpoint_due)
    }

    pub fn checkpoint_is_due(&self) -> bool {
        self.checkpoint_due
    }

    /// `room` rewinds to `saved_at`: drop what it held after that tick.
    pub fn retract_room(&mut self, room: LiveRoomInstance, saved_at: u64) {
        self.held.retain(|(written, ..)| !written.retracted_by(room, saved_at));
    }

    /// Drop every held write of `bit`'s value: its owner takes back the act
    /// that wrote it before it settled (a checkpoint restore retracting a
    /// boss defeat).
    pub fn drop_value(&mut self, bit: &SaveBit) {
        self.held.retain(|(_, change)| !matches!(change, SaveChange::Bit(held, _) if held.same_value(bit)));
    }

    /// Take the held writes `confirmed` says their room can never simulate
    /// again, in the order written, and forget replaced rows beyond the
    /// rewind horizon. Each room's writes settle as a prefix of that room's
    /// history; between rooms, the order is the order their histories settle.
    pub fn take_settled(&mut self, now: u64, confirmed: impl Fn(&RoomWrite) -> bool) -> Vec<(RoomWrite, SaveChange)> {
        super::take_beyond_the_horizon(&mut self.replaced, now, |(tick, ..)| *tick);
        let (ready, waiting) = std::mem::take(&mut self.held).into_iter().partition(|(written, ..)| confirmed(written));
        self.held = waiting;
        ready
    }

    /// Note that a settled write of `bit` from `written` replaced `before`
    /// on live tick `now`.
    pub fn note_replaced(&mut self, now: u64, written: RoomWrite, bit: SaveBit, before: bool) {
        self.replaced.push((now, written, bit, before));
    }

    /// Before `room` replays tick `tick`: the value each replaced bit had
    /// when that tick ran live, as `(bit, value)`. A write settles at the end
    /// of a live tick and is read from the next one, so a bit reads the
    /// value its first write settled on `tick` or later replaced, or its live
    /// value. The replaying room's own settled writes of a bit its writer
    /// reads are its past: it read them (held) from when it wrote them, and
    /// a confirmed tick is never replayed, so they always stand. The first call of a replay keeps the
    /// live values for [`Self::live_values`].
    pub fn present_as_of(
        &mut self,
        room: Option<LiveRoomInstance>,
        tick: u64,
        current: impl Fn(&SaveBit) -> bool,
    ) -> Vec<(SaveBit, bool)> {
        let live = self.live.get_or_insert_with(|| {
            let mut bits: Vec<SaveBit> = self.replaced.iter().map(|(_, _, bit, _)| bit.clone()).collect();
            bits.sort();
            bits.dedup_by(|a, b| a.same_value(b));
            bits.into_iter().map(|bit| { let on = current(&bit); (bit, on) }).collect()
        });
        live.iter()
            .map(|(bit, on)| {
                let then = self
                    .replaced
                    .iter()
                    .find(|(at, written, replaced, _)| {
                        let its_own = replaced.writer_reads_own() && Some(written.room) == room;
                        *at >= tick && replaced.same_value(bit) && !its_own
                    })
                    .map_or(*on, |(.., before)| *before);
                (bit.clone(), then)
            })
            .collect()
    }

    /// After a replay: the live values [`Self::present_as_of`] kept.
    pub fn live_values(&mut self) -> Vec<(SaveBit, bool)> {
        self.live.take().unwrap_or_default()
    }
}

/// Where a room's save write goes: held, when it comes from a room that
/// rewinds alone, or applied now by the caller ([`HeldSaveWrites`]).
#[derive(bevy::ecs::system::SystemParam)]
pub struct SaveWriteHold<'w> {
    held: Option<ResMut<'w, HeldSaveWrites>>,
    islands: Option<Res<'w, SimulationIslands>>,
}

impl SaveWriteHold<'_> {
    /// Hold a write of `bit` to `on` from `written` where rooms rewind alone
    /// ([`SimulationIslands`]), or give it back for the caller to apply now:
    /// a write no room owns, or any write under one rollback authority.
    pub fn hold_or_apply(&mut self, bit: SaveBit, on: bool, written: Option<RoomWrite>) -> Option<(SaveBit, bool)> {
        match (written, self.held.as_deref_mut(), self.islands.is_some()) {
            (Some(written), Some(held), true) => {
                held.hold(written, bit, on);
                None
            }
            _ => Some((bit, on)),
        }
    }

    /// Queue the result when its room can still rewind.
    pub fn hold_activity(&mut self, written: Option<RoomWrite>, name: &str, result: &str) -> bool {
        if let (Some(written), Some(held), true) = (written, self.held.as_deref_mut(), self.islands.is_some()) {
            held.held.push((written, SaveChange::Activity { name: name.into(), result: result.into() }));
            true
        } else {
            false
        }
    }

    /// Whether a write from `written` would be held.
    pub fn holds(&self, written: Option<RoomWrite>) -> bool {
        written.is_some() && self.held.is_some() && self.islands.is_some()
    }

    /// `bit` as `room` reads it: its own held write, or `saved` (the save's).
    pub fn read_in(&self, room: Option<LiveRoomInstance>, bit: &SaveBit, saved: bool) -> bool {
        room.zip(self.held.as_deref()).and_then(|(room, held)| held.own(room, bit)).unwrap_or(saved)
    }
}

/// Hold a write of the flag `id` to `on` from `room`, for a writer with the
/// whole World ([`SaveWriteHold::hold_or_apply`] for a system). `false`: the
/// caller writes the save now.
#[must_use]
pub fn hold_flag_write(world: &mut World, room: Option<LiveRoomInstance>, id: &str, on: bool) -> bool {
    let tick = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0);
    let Some((room, tick)) = room.zip(tick).filter(|_| world.contains_resource::<SimulationIslands>()) else {
        return false;
    };
    let Some(mut held) = world.get_resource_mut::<HeldSaveWrites>() else { return false };
    held.hold(RoomWrite { room, tick }, SaveBit::Flag(id.to_owned()), on);
    true
}

/// A save bit as a room reads it, for a reader that writes nothing: its own
/// held write, or the save's ([`HeldSaveWrites::own`]).
#[derive(bevy::ecs::system::SystemParam)]
pub struct HeldSaveView<'w> {
    held: Option<Res<'w, HeldSaveWrites>>,
}

impl HeldSaveView<'_> {
    /// `bit` as `room` reads it: its own held write, or `saved` (the save's).
    pub fn read_in(&self, room: Option<LiveRoomInstance>, bit: &SaveBit, saved: bool) -> bool {
        room.zip(self.held.as_deref()).and_then(|(room, held)| held.own(room, bit)).unwrap_or(saved)
    }
}
