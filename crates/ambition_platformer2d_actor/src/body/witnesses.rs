//! The harm each resident saw done: who saw it, to whom, and by whom.
//!
//! The kernel keeps the record because the rally reads it, to find a
//! resident's personal foe. The residents' social pass writes it
//! (`social::observe_harm`), and their lives and conditions read it.

use std::collections::BTreeSet;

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
    pub(crate) settled: BTreeSet<HarmFact>,
    pub(crate) recent: Vec<(RoomWrite, SeenAttack)>,
    /// What is owed for broken things (`body/property.rs`).
    pub(crate) bills: super::property::Bills,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SeenAttack {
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

    pub(crate) fn facts(&self) -> impl Iterator<Item = &HarmFact> {
        self.settled
            .iter()
            .chain(self.recent.iter().filter_map(|(_, attack)| attack.harm()))
    }

    pub(crate) fn sources<'a>(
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

    pub(crate) fn active_rooms(
        &self,
        now: u64,
    ) -> impl Iterator<Item = LiveRoomInstance> + Clone + '_ {
        self.recent.iter().filter_map(move |(written, _)| {
            (now.saturating_sub(written.tick) < 180).then_some(written.room)
        })
    }

    pub(crate) fn witnessed(&self, observer: &str, victim: &str, fatal: bool) -> bool {
        self.facts().any(|fact| {
            fact.observer == observer && fact.victim == victim && (!fatal || fact.fatal)
        })
    }

    pub(crate) fn distrusts(&self, observer: &str, source: &str) -> bool {
        self.facts()
            .any(|fact| fact.observer == observer && fact.source == source)
    }

    pub(crate) fn settle(&mut self, now: u64) {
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
