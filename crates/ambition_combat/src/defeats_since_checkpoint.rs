//! The boss defeats recorded since the last committed checkpoint, and the
//! announcement that a replay or a restore took one back.
//!
//! The boss domain records a defeat at its `Cleared` edge and retracts it
//! (`ambition_boss_encounter::retraction`). Other domains own consequences of
//! a defeat: the item domain owns the mints a boss dropped and the rewards
//! its chest gave (Q151). They read this ledger and this message, which sit
//! below both domains, so the item domain does not depend on the boss domain.

use std::collections::BTreeMap;

use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Message, Resource};

/// One boss defeat recorded since the last committed checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossDefeatSinceCheckpoint {
    /// The live room the boss fell in. Two instances of one room can be
    /// live, so the instance, not the definition, says which fight it was.
    pub room: Option<LiveRoomInstance>,
    /// The id of the room definition the boss fell in: the key that remains
    /// when its instance has retired and the room is live again.
    pub definition: String,
    /// The boss's simulation identity: the parent its mints name.
    pub boss: Option<SimId>,
    /// The participants whose horizons own the defeat, in seat order: those
    /// whose bodies were in the boss's live room when it fell, less each one
    /// whose restore has since gone back past it. A death keeps a defeat that
    /// another participant owns (Q151), also after its room retired.
    pub present: Vec<ambition_characters::control::PlayerSlot>,
    /// The tick it fell on: a rewind of `room` to before it takes the defeat
    /// back (ISL-2d, [`BossDefeatsSinceCheckpoint::take_for_room_rewind`]).
    pub tick: Option<u64>,
}

/// The boss placements the save recorded `Cleared` since the last committed
/// checkpoint, by placement id.
///
/// Rollback state with a real value: the defeat edge writes it on a tick, and
/// a rewind across that tick must take it back with the save row.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct BossDefeatsSinceCheckpoint {
    defeats: BTreeMap<String, BossDefeatSinceCheckpoint>,
}

impl BossDefeatsSinceCheckpoint {
    /// Record a defeat of placement `placement`. A later defeat of the same
    /// placement replaces the earlier one.
    pub fn record(&mut self, placement: impl Into<String>, defeat: BossDefeatSinceCheckpoint) {
        self.defeats.insert(placement.into(), defeat);
    }

    /// The defeats recorded since the last checkpoint.
    pub fn defeats(&self) -> impl Iterator<Item = (&String, &BossDefeatSinceCheckpoint)> {
        self.defeats.iter()
    }

    /// Forget every defeat: a checkpoint commit makes them part of the baseline.
    pub fn forget_all(&mut self) {
        if !self.defeats.is_empty() {
            self.defeats.clear();
        }
    }

    /// Take out the defeats that fell in live room `room` after the tick
    /// `saved_at` it rewinds to (ISL-2d). The room's own: no other room's
    /// defeat, and none from before the save.
    pub fn take_for_room_rewind(&mut self, room: LiveRoomInstance, saved_at: u64) -> Vec<(String, BossDefeatSinceCheckpoint)> {
        let rewound = |defeat: &BossDefeatSinceCheckpoint| {
            defeat.room == Some(room) && defeat.tick.is_some_and(|tick| tick > saved_at)
        };
        let placements: Vec<String> =
            self.defeats.iter().filter(|(_, defeat)| rewound(defeat)).map(|(placement, _)| placement.clone()).collect();
        placements
            .into_iter()
            .filter_map(|placement| {
                let defeat = self.defeats.remove(&placement)?;
                Some((placement, defeat))
            })
            .collect()
    }

    /// Take out the defeats a replay of live room `replayed` (an instance of
    /// definition `definition`) retracts: those that fell in `replayed`, and
    /// those that fell in an earlier instance of `definition` that is no longer
    /// live. A defeat in another live instance of the same definition is that
    /// instance's, and stays.
    pub fn take_for_replay(
        &mut self,
        replayed: Option<LiveRoomInstance>,
        definition: &str,
        live: &[LiveRoomInstance],
    ) -> Vec<(String, BossDefeatSinceCheckpoint)> {
        let retracted: Vec<String> = self
            .defeats
            .iter()
            .filter(|(_, defeat)| match (defeat.room, replayed) {
                (Some(fell_in), Some(replayed)) if fell_in == replayed => true,
                (fell_in, _) => {
                    defeat.definition == definition
                        && fell_in.is_none_or(|fell_in| !live.contains(&fell_in))
                }
            })
            .map(|(placement, _)| placement.clone())
            .collect();
        retracted
            .into_iter()
            .filter_map(|placement| {
                let defeat = self.defeats.remove(&placement)?;
                Some((placement, defeat))
            })
            .collect()
    }

    /// Take out the defeats a checkpoint restore retracts: every defeat since
    /// the checkpoint, except those that fell in a `spared` live room, and
    /// those a `spared_participants` participant won outside `dying_room`.
    /// A death is local to its participant and room (Q151): a room another
    /// participant holds keeps its defeats, and so does a room another
    /// participant won and left. The dying participant's own room spares
    /// nothing, also when another participant shares it: the restore
    /// rebuilds it.
    ///
    /// A kept defeat keeps only the spared participants as its winners: the
    /// dying participant's horizon has gone back past it. So a later restore
    /// of another participant does not keep it for a winner whose own
    /// restore already took it back.
    pub fn take_for_restore(
        &mut self,
        spared: &[LiveRoomInstance],
        spared_participants: &[ambition_characters::control::PlayerSlot],
        dying_room: Option<LiveRoomInstance>,
    ) -> Vec<(String, BossDefeatSinceCheckpoint)> {
        let (mut kept, taken): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut self.defeats)
            .into_iter()
            .partition(|(_, defeat)| {
                Self::a_restore_keeps(defeat, spared, spared_participants, dying_room)
            });
        for defeat in kept.values_mut() {
            defeat.present.retain(|seat| spared_participants.contains(seat));
        }
        self.defeats = kept;
        taken.into_iter().collect()
    }

    /// The defeats that [`Self::take_for_restore`] with the same arguments
    /// would take, without taking them: what the restore's acceptance reads
    /// to pin the bag it promises.
    pub fn retracted_by_restore<'a>(
        &'a self,
        spared: &'a [LiveRoomInstance],
        spared_participants: &'a [ambition_characters::control::PlayerSlot],
        dying_room: Option<LiveRoomInstance>,
    ) -> impl Iterator<Item = (&'a String, &'a BossDefeatSinceCheckpoint)> + 'a {
        self.defeats
            .iter()
            .filter(move |(_, defeat)| {
            !Self::a_restore_keeps(defeat, spared, spared_participants, dying_room)
        })
    }

    /// The one rule of what a checkpoint restore keeps (Q151): a defeat in a
    /// spared live room, or one a spared participant won outside the dying
    /// participant's own room.
    fn a_restore_keeps(
        defeat: &BossDefeatSinceCheckpoint,
        spared: &[LiveRoomInstance],
        spared_participants: &[ambition_characters::control::PlayerSlot],
        dying_room: Option<LiveRoomInstance>,
    ) -> bool {
        defeat.room.is_some_and(|room| spared.contains(&room))
            || (defeat.room != dying_room
                && defeat.present.iter().any(|seat| spared_participants.contains(seat)))
    }

    /// Entity-free value projection: two peers that disagree about which
    /// defeats a replay would retract have diverged.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.defeats.len() as u64);
        for (placement, defeat) in &self.defeats {
            put_str(&mut bytes, placement);
            put_u64(
                &mut bytes,
                defeat.room.map_or(0, |room| u64::from(room.ordinal()) + 1),
            );
            put_str(&mut bytes, &defeat.definition);
            put_str(&mut bytes, defeat.boss.as_ref().map_or("", SimId::as_str));
            put_u64(&mut bytes, defeat.present.len() as u64);
            for seat in &defeat.present {
                put_u64(&mut bytes, u64::from(seat.0));
            }
        }
        checksum_bytes(&bytes)
    }
}

/// The system set of the generic boss road's replay retraction
/// (`ambition_boss_encounter::retract_boss_defeats_on_replay`). A domain that retracts another
/// consequence of a defeat orders after this set, not after the system.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BossDefeatRetraction;

/// A replay retracted the defeat of boss placement `placement`. The domain
/// that owns a consequence of the defeat retracts it.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct BossDefeatRetracted {
    pub placement: String,
    /// The boss's simulation identity: the parent its mints name.
    pub boss: Option<SimId>,
}
