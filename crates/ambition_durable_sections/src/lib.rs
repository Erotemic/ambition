//! A domain's own section of the durable save.
//!
//! The save (`ambition_persistence`) holds sections by key, and the simulation
//! (`ambition_platformer2d_shared_tangle::lifecycle`) names the slots where a
//! save is written and applied. A domain declares its section here, in the
//! slots. Only a domain that keeps a section depends on the save.

use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::{DurableSection, SectionOwner, SectionRead, SectionReader};
use ambition_platformer2d_shared_tangle::lifecycle::{DurableHorizonSet, DurableRestoreSet, SaveRestored};
use bevy::prelude::*;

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

/// The two directions of all of the sections. Each is asked for one time a tick
/// for them all: a section has no part in the answer.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SectionWork {
    Mirror,
    Restore,
}

#[derive(Resource, Default)]
struct SectionWorkInstalled;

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
        let sim = ambition_platformer2d_shared_tangle::schedule::SimScheduleExt::sim_schedule(self);
        if !self.world().contains_resource::<SectionWorkInstalled>() {
            self.init_resource::<SectionWorkInstalled>().configure_sets(
                sim,
                (
                    SectionWork::Mirror.run_if(save_is_applied).in_set(DurableHorizonSet::DomainMirror),
                    SectionWork::Restore.run_if(save_is_being_applied).in_set(DurableRestoreSet::Domains),
                ),
            );
        }
        self.add_systems(
            sim,
            saved_for_mirror::<S>
                .pipe(mirror)
                .pipe(write_mirrored::<S>)
                .in_set(SectionWork::Mirror),
        );
        self.add_systems(
            sim,
            saved_for_restore::<S>
                .pipe(restore)
                .in_set(SectionWork::Restore)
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
    ready: Query<(), ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
) -> bool {
    restored.is_some_and(|restored| !restored.0) && save.is_some() && ready.single().is_ok()
}

fn saved_for_mirror<S: DurableSection>(save: Res<AmbitionGameSave>, mut reader: Local<SectionReader<S>>) -> Option<S::Value> {
    reader.read(save.data()).clone().value()
}

fn write_mirrored<S: DurableSection>(
    In(value): In<Option<S::Value>>,
    owner: Res<OwnedSection<S>>,
    mut save: ResMut<AmbitionGameSave>,
    mut reader: Local<SectionReader<S>>,
) {
    let Some(value) = value else { return };
    match reader.read(save.data()) {
        SectionRead::Read(saved) if *saved == value => return,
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
