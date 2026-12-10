//! The durable save horizon's vocabulary: the slots a domain's save adapters
//! join, and the latch that says the loaded file is applied.
//!
//! The session installs and orders them (`session::durable_horizon` in the
//! actor kernel); a domain such as the item horizon only names them. They live
//! here, below both, so a domain that plugs into the save does not depend on
//! the session that runs it.

use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::{DurableSection, SectionOwner, SectionRead};
use bevy::prelude::*;

/// Whether the loaded save has been applied to this world.
///
/// This is the single durable-restore latch across inventory and occurrence
/// domains. It gates behavior and is therefore rollback state, not a cache.
#[derive(Resource, Default, Clone)]
pub struct SaveRestored(pub bool);

/// Where a domain's durable adapters run in the simulation. A domain installs
/// its own systems here; the session orders the slots.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DurableHorizonSet {
    /// Other domains' live → save mirrors. Each domain chains its own members:
    /// they all take the save resource mutably.
    DomainMirror,
    /// The session's own live → save mirrors, after every domain's.
    SessionMirror,
}

/// Where a loaded file is applied, in the simulation schedule. The session
/// orders these slots.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DurableRestoreSet {
    /// Refuse incompatible saved contracts before any state is restored.
    Validate,
    /// The lifecycle/occurrence baseline, which the domains' restores build on.
    Lifecycle,
    /// Each domain applies its half of the file and adopts its own baselines.
    Domains,
    /// The file is fully applied; a checkpoint resume may now be requested.
    Complete,
}

/// The restore of section `S` ([`DurableSectionApp::durable_section`]), to
/// order a domain's other restores after it: `RestoreSection::of::<S>()`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RestoreSection(&'static str);

impl RestoreSection {
    pub fn of<S: DurableSection>() -> Self {
        Self(S::KEY)
    }
}

/// The owner of section `S` in this composition: inserted by its declaration.
#[derive(Resource)]
struct OwnedSection<S: DurableSection>(SectionOwner<S>);

/// A domain's part in the durable save, declared once.
pub trait DurableSectionApp {
    /// Own section `S` in the save: declare its key (a second type that claims
    /// it panics here, while the app is built), and install the two systems
    /// that are the section's only writer and reader in the simulation.
    ///
    /// - `mirror` runs each tick once the loaded save is applied
    ///   ([`DurableHorizonSet::DomainMirror`]). It is handed what the save
    ///   holds (`None` when the section is missing) and returns the value to
    ///   keep, or `None` to keep what is there. An equal value writes nothing,
    ///   so the save is not marked changed; an unreadable section is kept, not
    ///   written over; a write the save refuses is logged with its reason.
    /// - `restore` runs on each tick the loaded save is being applied, once
    ///   the primary player is there ([`DurableRestoreSet::Domains`], in
    ///   [`RestoreSection::of::<S>()`]). It is handed what the save holds:
    ///   [`SectionRead::Missing`], [`SectionRead::Read`] or
    ///   [`SectionRead::Unreadable`] (logged here; the save keeps it).
    fn durable_section<S, Mirror, Restore>(
        &mut self,
        mirror: impl IntoSystem<In<Option<S::Value>>, Option<S::Value>, Mirror>,
        restore: impl IntoSystem<In<SectionRead<S::Value>>, (), Restore>,
    ) -> &mut Self
    where
        S: DurableSection;
}

impl DurableSectionApp for App {
    fn durable_section<S, Mirror, Restore>(
        &mut self,
        mirror: impl IntoSystem<In<Option<S::Value>>, Option<S::Value>, Mirror>,
        restore: impl IntoSystem<In<SectionRead<S::Value>>, (), Restore>,
    ) -> &mut Self
    where
        S: DurableSection,
    {
        let owner = ambition_persistence::save_data::declare_durable_section::<S>(self);
        if self.world().contains_resource::<OwnedSection<S>>() {
            // The same type declared again: one declaration, one pair of systems.
            return self;
        }
        self.insert_resource(OwnedSection(owner));
        let sim = crate::schedule::SimScheduleExt::sim_schedule(self);
        self.add_systems(
            sim,
            saved_for_mirror::<S>
                .pipe(mirror)
                .pipe(write_mirrored::<S>)
                .run_if(save_is_applied)
                .in_set(DurableHorizonSet::DomainMirror),
        );
        self.add_systems(
            sim,
            saved_for_restore::<S>
                .pipe(restore)
                .run_if(save_is_being_applied)
                .in_set(DurableRestoreSet::Domains)
                .in_set(RestoreSection::of::<S>()),
        );
        self
    }
}

fn save_is_applied(restored: Option<Res<SaveRestored>>, save: Option<Res<AmbitionGameSave>>) -> bool {
    restored.is_some_and(|restored| restored.0) && save.is_some()
}

fn save_is_being_applied(
    restored: Option<Res<SaveRestored>>,
    save: Option<Res<AmbitionGameSave>>,
    ready: Query<(), crate::markers::PrimaryPlayerOnly>,
) -> bool {
    restored.is_some_and(|restored| !restored.0) && save.is_some() && ready.single().is_ok()
}

fn saved_for_mirror<S: DurableSection>(save: Res<AmbitionGameSave>) -> Option<S::Value> {
    save.data().section::<S>().value()
}

fn write_mirrored<S: DurableSection>(
    In(value): In<Option<S::Value>>,
    owner: Res<OwnedSection<S>>,
    mut save: ResMut<AmbitionGameSave>,
) {
    let Some(value) = value else { return };
    match save.data().section::<S>() {
        SectionRead::Read(saved) if saved == value => return,
        // Kept for the build that can read it; the restore said why.
        SectionRead::Unreadable(_) => return,
        SectionRead::Read(_) | SectionRead::Missing => {}
    }
    // `data_mut` only past the guard: it marks the save changed.
    if let Err(refusal) = save.data_mut().write_owned_section(&owner.0, &value) {
        warn!("the save keeps no `{}`: {refusal}", S::KEY);
    }
}

fn saved_for_restore<S: DurableSection>(save: Res<AmbitionGameSave>) -> SectionRead<S::Value> {
    let read = save.data().section::<S>();
    if let SectionRead::Unreadable(unreadable) = &read {
        warn!("`{}` starts fresh; the save keeps its section: {unreadable}", S::KEY);
    }
    read
}
