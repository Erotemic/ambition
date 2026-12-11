//! The facts a commit builds from, as each domain that keeps one states it.
//!
//! [`PersistedFates`] begins as the save. A domain that keeps a fact beside
//! the save (the occurrences still gone on the world clock), or whose restore
//! consequence edits the save (a boss defeat taken back), registers a
//! [`CommitFactSource`]. The session and the publication ask
//! [`PersistedFates::as_of`] and name no such domain.

use bevy::prelude::{App, Resource, World};

use crate::PersistedFates;

/// When the facts of a commit are read.
///
/// ⛔ A RESTORE'S CONSEQUENCES HAVE NOT RUN WHEN ITS ROOM IS BUILT. They run
/// when the publication is accepted, so that a restore that ends without a
/// commit changes nothing. A source asked for a later moment therefore answers
/// from COPIES, by the same functions its consequence runs, and changes
/// nothing in the world (it is handed `&World`).
#[derive(Clone, Copy, Debug)]
pub enum CommitMoment<'a> {
    /// The world as it is.
    Now,
    /// After the reducers of a New Game have run: every record of the run
    /// before is gone.
    AfterAFreshRun,
    /// After the consequences of this checkpoint restore have run.
    AfterTheRestore(&'a ambition_combat::events::RoomReplayAdmitted),
    /// After the publication that retires these residents has moved what
    /// must outlive them (`lifecycle::RoomRetirement`): what a room it
    /// rebuilds in place is built from.
    AfterRetiring(&'a [bevy::prelude::Entity]),
}

/// One domain's part of the facts a commit builds from at a moment.
pub type CommitFactSource = fn(&World, CommitMoment<'_>, &mut PersistedFates);

/// Every [`CommitFactSource`], by name, in registration order.
#[derive(Resource, Default)]
pub struct CommitFactSources {
    sources: Vec<(&'static str, CommitFactSource)>,
}

impl CommitFactSources {
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.sources.iter().map(|(name, _)| *name)
    }
}

/// Register `source` under `name`. A second registration under one name
/// replaces the first.
pub fn register_commit_fact_source(app: &mut App, name: &'static str, source: CommitFactSource) {
    let mut sources = app.world_mut().get_resource_or_insert_with(CommitFactSources::default);
    if let Some(slot) = sources.sources.iter_mut().find(|(known, _)| *known == name) {
        slot.1 = source;
    } else {
        sources.sources.push((name, source));
    }
}

impl PersistedFates {
    /// The facts a commit that lands on `world` now builds from.
    pub fn of_world(world: &World) -> Self {
        Self::saved_in(world).as_of(world, CommitMoment::Now)
    }

    /// These facts with each registered source's part as of `moment`. The
    /// caller applies its own edits of the save first
    /// ([`Self::with_save_edited`]): a source's edit follows them.
    pub fn as_of(mut self, world: &World, moment: CommitMoment<'_>) -> Self {
        if let Some(sources) = world.get_resource::<CommitFactSources>() {
            for (_, source) in &sources.sources {
                source(world, moment, &mut self);
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone_for_a_second(_: &World, moment: CommitMoment<'_>, facts: &mut PersistedFates) {
        let remaining = match moment {
            CommitMoment::AfterAFreshRun => Default::default(),
            _ => [(("room".to_string(), "crate".to_string()), 1.0)].into(),
        };
        facts.set_scheduled_returns(remaining);
    }

    #[test]
    fn a_commit_reads_each_registered_source_at_its_moment() {
        let mut app = App::new();
        assert_eq!(PersistedFates::of_world(app.world()).scheduled_remaining("room", "crate"), None);
        register_commit_fact_source(&mut app, "test.returns", gone_for_a_second);
        register_commit_fact_source(&mut app, "test.returns", gone_for_a_second);
        assert_eq!(app.world().resource::<CommitFactSources>().names().count(), 1);
        assert_eq!(PersistedFates::of_world(app.world()).scheduled_remaining("room", "crate"), Some(1.0));
        let fresh = PersistedFates::saved_in(app.world()).as_of(app.world(), CommitMoment::AfterAFreshRun);
        assert_eq!(fresh.scheduled_remaining("room", "crate"), None);
    }
}
