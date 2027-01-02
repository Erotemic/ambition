//! The harm each resident saw done: who saw it, to whom, and by whom.
//!
//! The kernel keeps the record because the rally reads it, to find a
//! resident's personal foe. The residents' social pass writes it
//! (`social::observe_harm`), and their lives and conditions read it.

use std::collections::{BTreeMap, BTreeSet};

use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomWrite};
use bevy::prelude::Resource;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct HarmFact {
    pub observer: String,
    pub victim: String,
    /// The occurrence the resident identified as the source.
    pub source: String,
    pub fatal: bool,
}

ambition_persistence::canonical_encoding!(HarmFact {
    observer,
    victim,
    source,
    fatal
});

/// What residents saw. Session state, and rollback state.
///
/// A sighting stays `recent`, with the room and tick it was written in,
/// until it is beyond the rewind horizon; then a harm is `settled` and a
/// strike with no injury is forgotten.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ResidentWitnesses {
    pub settled: BTreeSet<HarmFact>,
    pub recent: Vec<(RoomWrite, SeenAttack)>,
    /// What is owed for broken things.
    pub bills: Bills,
}

/// One row of a bill: a thing that broke, or a payment (worth below zero).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct BillRow {
    pub owner: String,
    /// The body that broke it, by its lasting identity.
    pub source: String,
    pub thing: String,
    pub tick: u64,
    pub worth: i32,
}

ambition_persistence::canonical_encoding!(BillRow { owner, source, thing, tick, worth });

/// What is owed to whom. A row stays `recent` until no rewind can reach it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bills<T = ()> {
    // Two accepted charges can have the same value and tick.
    pub settled: Vec<BillRow>,
    pub recent: Vec<(RoomWrite, BillRow, T)>,
}

impl Bills {
    pub fn write(&mut self, written: RoomWrite, row: BillRow) {
        self.recent.push((written, row, ()));
    }

    pub fn settle(&mut self, now: u64) {
        self.settle_with(now, |_, _| {});
    }
}

impl<T> Bills<T> {
    pub fn rows(&self) -> impl Iterator<Item = &BillRow> {
        self.settled.iter().chain(self.recent.iter().map(|(_, row, _)| row))
    }

    pub fn owed(&self, owner: &str, source: &str) -> i32 {
        self.rows().filter(|row| row.owner == owner && row.source == source).map(|row| row.worth).sum::<i32>().max(0)
    }

    /// Commit each row and its effects together before we remove paid bills.
    pub fn settle_with(&mut self, now: u64, mut commit: impl FnMut(&BillRow, T)) {
        let before = self.settled.len();
        for (_, row, effect) in self.recent.extract_if(.., |(write, ..)| write.beyond_the_horizon(now)) {
            commit(&row, effect);
            self.settled.push(row);
        }
        if self.settled.len() == before {
            return;
        }
        let mut sums = BTreeMap::<(&str, &str), i32>::new();
        for row in &self.settled {
            *sums.entry((&row.owner, &row.source)).or_default() += row.worth;
        }
        let paid: BTreeSet<_> = sums.into_iter().filter(|(_, sum)| *sum == 0)
            .map(|((owner, source), _)| (owner.to_owned(), source.to_owned())).collect();
        if !paid.is_empty() {
            self.settled.retain(|row| !paid.contains(&(row.owner.clone(), row.source.clone())));
        }
    }

    pub fn retract(&mut self, room: LiveRoomInstance, saved_at: u64) {
        self.recent.retain(|(written, ..)| !written.retracted_by(room, saved_at));
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeenAttack {
    Harm(HarmFact),
    Strike { observer: String, source: String },
}

impl SeenAttack {
    fn harm(&self) -> Option<&HarmFact> {
        match self {
            Self::Harm(fact) => Some(fact),
            Self::Strike { .. } => None,
        }
    }

    fn participants(&self) -> (&str, &str) {
        match self {
            Self::Harm(fact) => (&fact.observer, &fact.source),
            Self::Strike { observer, source } => (observer, source),
        }
    }
}

impl ResidentWitnesses {
    /// A value checksum of the record, by its text as `LifeLedger::probe` is.
    pub fn probe(&self) -> u64 {
        let text = format!("{self:?}");
        ambition_platformer2d_core::snapshot::checksum_bytes(text.as_bytes())
    }

    pub fn facts(&self) -> impl Iterator<Item = &HarmFact> {
        self.settled
            .iter()
            .chain(self.recent.iter().filter_map(|(_, attack)| attack.harm()))
    }

    pub fn sources<'a>(
        &'a self,
        observer: &'a str,
        room: LiveRoomInstance,
        now: u64,
    ) -> impl Iterator<Item = &'a str> {
        self.recent.iter().filter_map(move |(written, attack)| {
            let (witness, source) = attack.participants();
            (written.room == room && now.saturating_sub(written.tick) < 180 && witness == observer)
                .then_some(source)
        })
    }

    pub fn active_rooms(
        &self,
        now: u64,
    ) -> impl Iterator<Item = LiveRoomInstance> + Clone + '_ {
        self.recent.iter().filter_map(move |(written, _)| {
            (now.saturating_sub(written.tick) < 180).then_some(written.room)
        })
    }

    pub fn witnessed(&self, observer: &str, victim: &str, fatal: bool) -> bool {
        self.facts().any(|fact| {
            fact.observer == observer && fact.victim == victim && (!fatal || fact.fatal)
        })
    }

    pub fn distrusts(&self, observer: &str, source: &str) -> bool {
        self.facts()
            .any(|fact| fact.observer == observer && fact.source == source)
    }

    pub fn settle(&mut self, now: u64) {
        if self
            .recent
            .iter()
            .any(|(write, _)| write.beyond_the_horizon(now))
        {
            self.recent.retain(|(write, attack)| {
                if write.beyond_the_horizon(now) {
                    if let Some(fact) = attack.harm() {
                        self.settled.insert(fact.clone());
                    }
                    false
                } else {
                    true
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bill_adds_up_and_goes_away_when_it_is_paid() {
        let written = |tick| RoomWrite { room: LiveRoomInstance::from_ordinal(1), tick };
        let row = |thing: &str, tick, worth| BillRow { owner: "mae".into(), source: "slot:0".into(), thing: thing.into(), tick, worth };
        let mut bills = Bills::default();
        bills.write(written(10), row("whistle_mug_1", 10, 1));
        bills.write(written(11), row("whistle_mirror", 11, 30));
        assert_eq!((bills.owed("mae", "slot:0"), bills.owed("mae", "slot:1")), (31, 0));
        bills.retract(LiveRoomInstance::from_ordinal(1), 10);
        assert_eq!(bills.owed("mae", "slot:0"), 1, "a rewind takes back the mirror");
        bills.write(written(20), row("paid", 20, -1));
        bills.settle(1_000_000);
        assert_eq!(bills, Bills::default());
    }
}
