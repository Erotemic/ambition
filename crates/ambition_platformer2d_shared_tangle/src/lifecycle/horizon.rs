//! Checkpoint reset horizon shared across lifecycle domains.
//!
//! Current world state, checkpoint state, durable save state, and authored source state are
//! distinct reconstruction horizons.

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::{App, IntoScheduleConfigs, Message, Plugin, Resource, SystemSet};

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

use crate::schedule::SimScheduleExt;

use super::{
    capture_custody_baseline, capture_occurrence_baseline, compact_ended_mints_at_checkpoint,
    restore_occurrence_baseline,
    CustodyBaseline, OccurrenceBaseline,
};

/// A checkpoint was committed: every contributing domain records its baseline
/// now.
///
///  a world EVENT, not a body position. The save shrine already writes a
/// `PersistedCheckpoint { room, x, y }`, and that value answers *where the body comes back*,
/// which is the smallest part of the question.
///
///  emitted by whatever a game decides a checkpoint is. The engine does not
/// decide: a shrine, a flag, a room entry and an autosave are all legitimate,
/// and a game with no checkpoints at all simply never writes this and gets a
/// death that restores the empty baseline — which is the sandbox reset, and is
/// the degenerate case rather than a special one.
#[derive(Message, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckpointCommitted;

/// Authored content asks for a checkpoint where a participant's body stands
/// (Q164: a dialogue, its ending or a hand-over may establish one, as one
/// transaction with the facts and objects it moved).
///
/// A request, not the commit: the game's checkpoint writer records where the
/// body comes back and raises [`CheckpointCommitted`] on the next tick, before
/// [`CheckpointCapture`], so the capture sees the flags and hand-overs the same
/// lines asked for, which are applied after capture on the request's own tick.
#[derive(Message, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckpointEstablishRequested {
    /// The seat (a `PlayerSlot`'s number) whose body the checkpoint is at;
    /// `None` for the primary's.
    pub seat: Option<u8>,
}

/// Put the world back to the last committed checkpoint.
///
///  this is the HORIZON RESTORE and nothing else. Not a room unload and not
/// a room transition: each of those preserves or replaces current truth by its
/// own rule, while this one rewinds the world to a recorded baseline.
///
///  A SAVE LOAD IS ONE OF THESE, and the exclusion this comment used to
/// carry was wrong about its own producer. `complete_durable_restore` adopts
/// the file's occurrence/custody/minted rows into the live baselines and then
/// writes this — because putting the world at the horizon the file records is
/// the same operation a death performs against the horizon a checkpoint
/// recorded. Two producers, one meaning; a death and a load differ in where the
/// baseline came from, not in what happens to the world.
///
///  it is a request, not a report. Writing it asks the horizon to be
/// restored; the restoring happens in [`CheckpointRestore`], and a host that
/// registers no domain systems there gets a no-op rather than a half-restore.
#[derive(Message, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResetToCheckpoint;

/// Where this tick's checkpoint is established: a rest, or an authored request
/// held from the tick before ([`CheckpointEstablishRequested`]). The session
/// owns the writers; a game's rest point runs its interaction here. What must
/// see this tick's checkpoint orders after the set.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckpointEstablish;

/// Where a domain records its baseline, reading [`CheckpointCommitted`].
///
/// Every member runs in the same frame and none may read another domain's
/// baseline: a capture reads LIVE state and writes its own snapshot, so the
/// order within this set never matters. That independence is the property that
/// makes the domains genuinely separable rather than nominally so — the moment
/// one capture wants another's output, they are one domain wearing two names.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckpointCapture;

/// The part of [`CheckpointCapture`] that reads the ledger of authored
/// occurrences: the rows of ended mints go, then the baseline copies the rest.
/// A domain that writes a row at a checkpoint writes it before this set.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OccurrenceLedgerCapture;

/// Where the checkpoint request is taken to the lifecycle slot.
///
/// ⚠ IT NO LONGER CONTAINS THE RESTORE. Domain application moved to
/// [`CheckpointDomainApply`], which the commit executor runs; what remains in
/// this simulation set is the session's admission — the only part of a
/// reconstruction that belongs in ordinary speculative simulation. The set keeps
/// its name and its host-level edge because that edge is about admission order
/// (`before(RoomReplayAdmission)`), not about restoring anything.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckpointRestore;

/// Where each domain writes the live pose of what it keeps durable
/// whereabouts for into the occurrence ledger, before a room it lies in
/// retires (IR3).
///
/// A placed object's row is written when it comes to rest; while its room is
/// live the body owns its pose and the row is not rewritten as it moves. The
/// room transition runs this schedule once its crossing is staged, ahead of the
/// commands that despawn the rooms it retires, so the row a room is built from
/// next time holds the pose of the tick it retired on. It knows nothing about
/// what the domains are; a domain that keeps no such row adds nothing here.
#[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RetainedPoseCapture;

/// The one schedule in which a checkpoint's domain state is put back.
///
/// ⛔⛔ **AUTHORIZATION IS STRUCTURAL HERE, NOT A FLAG.** This schedule is run
/// by the common commit executor and by nothing else — the eager host's
/// exclusive runner and the confirmed host's commit tail. A domain reducer that
/// lives in it therefore cannot act on an unadmitted request, an unprepared
/// room, or a crossing that was cancelled before its destructive application:
/// there is no path from a raw `ResetToCheckpoint` to running this.
///
/// ⭐ AND IT REPLACED A TOKEN. A1c/1-2 published a one-frame
/// `AdmittedCheckpointRestore` that every reducer had to remember to read; the
/// reducers ran in ordinary speculative simulation and consulted a value to
/// learn whether they were allowed to. Running them from the commit instead
/// makes the same guarantee out of WHEN they run, which no reducer can forget.
///
/// ⚠ ITS INPUTS ARE INSTALLED, NOT LOOKED UP. [`CheckpointRestoreInputs`] is
/// present only while this schedule runs; the executor removes it on every
/// success and every failure path. A reducer with no inputs does nothing, so an
/// accidental invocation is a no-op rather than a restore to an empty baseline.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckpointDomainApply;

/// The pinned lifecycle-layer inputs one committed restore applies.
///
/// ⛔ INSTALLED FOR THE DURATION OF [`CheckpointDomainApply`] AND REMOVED AFTER.
/// It is not a resource domains may read at any other time: its absence is what
/// makes "this reducer cannot run outside an authorized commit" true by
/// construction rather than by convention.
///
/// ⚠ WHY IT IS NOT SIMPLY THE LIVE BASELINES. The values here were pinned when
/// the lifecycle slot ACCEPTED the operation. A capture that lands between
/// acceptance and commit belongs to the next operation, not this one; reading
/// the live baseline at commit would let a checkpoint taken during the load
/// retarget a restore already in flight.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct CheckpointRestoreInputs {
    /// The occurrence population this operation restores.
    pub occurrences: OccurrenceBaseline,
    /// The custody relation it restores. Applied by the item domain, which owns
    /// the materialization; the relation vocabulary is lifecycle's.
    pub custody: CustodyBaseline,
    /// The live rooms this restore keeps as they are (Q151): a custody row
    /// resolves its custodian in one of them only when it stood there
    /// ([`CustodyBaseline::resolve`]). Empty for a New Game and a load.
    pub spared: Vec<super::LiveRoomInstance>,
    /// How to remake the runtime mints the restored ledger and custody name:
    /// the checkpoint's recipes, or none for a New Game. Room preparation
    /// builds from them as it builds from `occurrences`. `None` in a
    /// composition with no item domain to capture them (absent is not empty).
    pub minted: Option<super::MintedItemBaseline>,
}

/// The committed restore begins a new run.
///
/// A New Game is a checkpoint restore to the fresh baseline at the start room.
/// It differs from a death in one way: the values it restores also become the
/// checkpoint, so a later death returns to the start of the new run and not to
/// a checkpoint of the run that ended. Each domain reads this marker and adopts
/// its pinned inputs as its baseline.
///
/// ⛔ INSTALLED FOR THE DURATION OF [`CheckpointDomainApply`] AND REMOVED AFTER,
/// like [`CheckpointRestoreInputs`]. A fresh-run reducer that runs without it
/// does nothing.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FreshRunRestore;

/// On a fresh run, the restored lifecycle values become the checkpoint.
///
/// The pinned inputs of a New Game are empty, so the baselines become empty.
/// Without this, a death after a New Game restores the occurrences and custody
/// of the run that ended.
pub fn adopt_pinned_lifecycle_baselines(
    fresh: Option<bevy::prelude::Res<FreshRunRestore>>,
    inputs: Option<bevy::prelude::Res<CheckpointRestoreInputs>>,
    // `LifecycleCheckpointHorizonPlugin` requires both baselines on every
    // session root, so a restore with no root has no checkpoint to move.
    mut occurrences: super::SessionWorldMut<OccurrenceBaseline>,
    mut custody: super::SessionWorldMut<CustodyBaseline>,
) {
    let (Some(_), Some(inputs)) = (fresh, inputs) else {
        return;
    };
    if **occurrences != inputs.occurrences {
        **occurrences = inputs.occurrences.clone();
    }
    if **custody != inputs.custody {
        **custody = inputs.custody.clone();
    }
}

/// The lifecycle domain's checkpoint contribution.
///
/// This plugin owns the concrete baseline types that live in the reusable
/// lifecycle layer. A host composes the contribution; it does not enumerate
/// `OccurrenceBaseline` / `CustodyBaseline` or their capture systems itself.
///
/// `CustodyBaseline` is captured here because the relation vocabulary is
/// lifecycle-owned. Its materializing restore is item policy and therefore
/// joins [`CheckpointRestore`] from the item-domain contribution instead.
pub struct LifecycleCheckpointHorizonPlugin;

impl Plugin for LifecycleCheckpointHorizonPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        // ⭐ THE RESTORE IS NOT IN THE SIM SCHEDULE AT ALL. This offer contributes
        // its CAPTURE to the simulation and its reducer to the commit executor's
        // schedule; a composition installing this plugin alone gets a schedule
        // nothing runs, which is the honest outcome — with no commit executor
        // there is no authorized moment to restore anything.
        // `init_schedule`, not `add_schedule`: domains in other plugins add their
        // reducers to this schedule, and a replace drops every reducer a plugin
        // built earlier added (the New Game save wipe was lost that way).
        app.init_schedule(CheckpointDomainApply);
        app.init_schedule(RetainedPoseCapture);
        // ⭐ THE LEDGER IS INSTALLED WITH ITS BASELINE, not with whichever domain
        // happens to write it. It lived in `HeldItemSimulationPlugin` ("this is
        // where the producer is registered") while the session teardown and the
        // room loader read it as REQUIRED, so a composition that left held-use
        // out (a collection-only game) failed parameter validation on the first
        // tick instead of remembering nothing. The ledger is session lifecycle
        // state; held items are one of its writers.
        // ⭐ THE BASELINES ARE THE SESSION ROOT'S (C03): a new session is born
        // with an empty checkpoint, and a candidate prepared beside a live
        // session cannot see the live one's.
        super::require_on_session_root::<OccurrenceBaseline>(app);
        super::require_on_session_root::<CustodyBaseline>(app);
        // ⛔ The ledger is a statement about ONE live world: a row saying an
        // object lies in room X suppresses that object when X is built, so an
        // inherited ledger deletes things from the next session's world. A LOAD
        // re-seeds it after this reset, because `CandidateDurableHorizon::install`
        // runs in `GameplaySessionSet::Providers`, after `SessionScopeSet::Activate`.
        super::declare_session::<crate::SharedTangleDomain>(app);
        app.init_resource::<super::AuthoredOccurrences>()
            .add_systems(
                sim,
                (capture_occurrence_baseline.in_set(OccurrenceLedgerCapture), capture_custody_baseline)
                    .in_set(CheckpointCapture),
            )
            // The ended mints' rows go BEFORE the baseline copies the ledger.
            .add_systems(
                sim,
                compact_ended_mints_at_checkpoint
                    .before(capture_occurrence_baseline)
                    .in_set(OccurrenceLedgerCapture)
                    .in_set(CheckpointCapture),
            )
            .add_systems(
                CheckpointDomainApply,
                (restore_occurrence_baseline, adopt_pinned_lifecycle_baselines),
            );
    }
}

/// Register the rollback obligations of the lifecycle checkpoint horizon beside
/// the horizon vocabulary rather than in the crate-wide rollback census.
///
/// The host still supplies the backend-neutral registrar. This is the same
/// ownership inversion used by the rest of rollback federation: a domain names
/// its concrete state; composition only invokes the domain offer.
pub(crate) fn register_checkpoint_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    const OWNER: &str = env!("CARGO_PKG_NAME");

    registrar.rollback_component_clone_checksum::<OccurrenceBaseline>(
        OWNER,
        "resource.occurrence_baseline",
        "entity-free remembered-whereabouts checksum projection",
        OccurrenceBaseline::checksum,
    );
    registrar.rollback_component_clone_checksum::<CustodyBaseline>(
        OWNER,
        "resource.custody_baseline",
        "entity-free remembered-custody checksum projection",
        CustodyBaseline::checksum,
    );
    registrar.clear_message_on_rollback::<CheckpointCommitted>(
        OWNER,
        "message.checkpoint_committed",
    );
    registrar.clear_message_on_rollback::<ResetToCheckpoint>(
        OWNER,
        "message.reset_to_checkpoint",
    );
    registrar.clear_message_on_rollback::<CheckpointEstablishRequested>(
        OWNER,
        "message.checkpoint_establish_requested",
    );
}

#[cfg(test)]
mod participant_tests {
    use bevy::prelude::App;

    use super::{CustodyBaseline, LifecycleCheckpointHorizonPlugin, OccurrenceBaseline};

    /// ⛔⛔ **THE INSTALLED INPUTS STAY LIFECYCLE-LAYER VALUES.** The exhaustive
    /// destructure is the guard: a field added to [`CheckpointRestoreInputs`]
    /// stops this compiling, which is the moment to ask which layer the new
    /// value belongs to. What may live here is the continuity a room build
    /// reads — an occurrence population, a custody relation, the recipes of the
    /// runtime mints they name — because room preparation and construction read
    /// it without naming a domain. Entitlement quantities are the ITEM domain's
    /// and travel in its own pin; putting them here would make this crate the
    /// checkpoint coordinator and force every domain to read a value it does
    /// not own.
    #[test]
    fn the_installed_restore_inputs_carry_only_lifecycle_layer_values() {
        let inputs = super::CheckpointRestoreInputs {
            occurrences: Default::default(),
            custody: Default::default(),
            spared: Vec::new(),
            minted: None,
        };
        let super::CheckpointRestoreInputs {
            occurrences,
            custody,
            spared,
            minted,
        } = &inputs;
        assert_eq!(*occurrences, Default::default());
        assert_eq!(*custody, Default::default());
        assert!(spared.is_empty());
        assert!(minted.is_none());
    }

    #[test]
    fn lifecycle_checkpoint_offer_installs_its_baselines() {
        let mut app = App::new();
        app.add_plugins(LifecycleCheckpointHorizonPlugin);
        let root = crate::lifecycle::insert_session_world_component(
            app.world_mut(),
            bevy::prelude::Name::new("session"),
        );
        assert!(app.world().get::<OccurrenceBaseline>(root).is_some());
        assert!(app.world().get::<CustodyBaseline>(root).is_some());
    }

    /// A fresh run makes the restored values the checkpoint; a death does not.
    /// The death arm is the control: the same inputs without the marker leave
    /// the baselines as they were.
    #[test]
    fn only_a_fresh_run_adopts_the_restored_values_as_the_checkpoint() {
        use crate::sim_id::SimId;
        use std::collections::BTreeMap;
        for fresh in [false, true] {
            let mut app = App::new();
            app.add_plugins(LifecycleCheckpointHorizonPlugin);
            let held = BTreeMap::from([(SimId::from_snapshot("apple".into()), SimId::from_snapshot("alice".into()))]);
            let root = crate::lifecycle::insert_session_world_component(app.world_mut(), CustodyBaseline::default());
            app.world_mut().get_mut::<CustodyBaseline>(root).unwrap().adopt(held);
            let old_run = app.world().get::<CustodyBaseline>(root).unwrap().clone();
            app.world_mut().insert_resource(super::CheckpointRestoreInputs {
                occurrences: Default::default(),
                custody: Default::default(),
                spared: Vec::new(),
                minted: None,
            });
            if fresh {
                app.world_mut().insert_resource(super::FreshRunRestore);
            }
            app.world_mut().run_schedule(super::CheckpointDomainApply);
            let after = app.world().get::<CustodyBaseline>(root).unwrap().clone();
            if fresh {
                assert_eq!(after, CustodyBaseline::default(), "a New Game kept the old run's checkpoint");
            } else {
                assert_eq!(after, old_run, "a death moved the checkpoint");
            }
        }
    }
}
