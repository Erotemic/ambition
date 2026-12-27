//! GGRS rollback host for Ambition's platformer simulation.
//!
//! The generic runtime owns simulation composition and stable rollback-schema
//! metadata. This crate owns the concrete `bevy_ggrs` schedule, snapshot/history
//! machinery, session lifecycle, checksum probes, and post-load repair. Domains
//! continue to declare rollback state through the backend-neutral
//! `RollbackRegistrar`; this host installs those same declarations through
//! [`GgrsRollbackRegistrar`].

use bevy::{
    ecs::schedule::{LogLevel, ScheduleBuildSettings, ScheduleLabel, SingleThreadedExecutor},
    prelude::*,
};
use bevy_ggrs::{GgrsPlugin, RollbackFrameRate};

use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;

pub use ambition_platformer2d_runtime::rollback::{
    RollbackEntryKind, RollbackRegistrationDescriptor, RollbackRegistrationError,
    RollbackRegistrationOutcome, RollbackRegistry, GGRS_ROLLBACK_SCHEMA_VERSION,
};
pub use ambition_platformer2d_runtime::{PreparedContentIdentity, SnapshotSchemaFingerprint};

pub use bevy_ggrs::{
    AdvanceWorld, AdvanceWorldSystems, Checksum, ChecksumPart, ConfirmedFrameCount, GgrsSchedule,
    LoadWorld, LoadWorldSystems, LocalPlayers, Rollback, RollbackFrameCount, RollbackId, RollbackOrdered,
    RunGgrsSystems, SaveWorld, SaveWorldSystems,
};

pub mod codec;
#[cfg(test)]
mod codec_tests;
mod first_run_witness;
#[cfg(test)]
mod host_invariant_tests;
pub mod lifecycle_commit;
pub mod local_session;
pub mod peer;
pub mod peer_input;
mod probes;
mod registrar;
mod registration;
mod room_promises;
pub mod session;
#[cfg(test)]
mod session_ownership_tests;

pub use codec::*;
pub use first_run_witness::FirstRunWitness;
pub use peer_input::{PeerInput, PeerOperation, PeerPlanIdentity, PeerVerdict, PeerVerdictToken, PeerVerdicts, PreparationVerdict, ThisPeersVerdict};
pub use probes::*;
pub use registrar::GgrsRollbackRegistrar;
pub use registration::AmbitionRollbackApp;
pub use session::*;

/// Ambition-owned work that must run after every `bevy_ggrs` entity/data/map restore.
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
pub enum AmbitionLoadWorldSet {
    Reconcile,
}

/// FORK(ggrs-frame-timing): publish the rollback driver's own intra-tick phase
/// for render-clock pose resampling. See the workspace `bevy_ggrs` patch note.
fn sample_ggrs_accumulator_phase(
    timing: Res<bevy_ggrs::GgrsFrameTiming>,
    mut phase: ResMut<ambition_sim_view::PresentationPhase>,
) {
    phase.set(timing.overstep_fraction());
}

/// The most ticks that a local game runs in one frame.
///
/// After a long frame the driver runs each tick that is due, up to 250 ms of them
/// (Bevy's limit): 15 ticks, and a frame of 15 ticks is long too. So one stop of
/// 2 s was followed by 8 frames of 300 ms. With this limit the game loses that
/// time and goes on. It has no effect over 15 frames a second.
const LOCAL_CATCH_UP_TICKS: u32 = 4;

/// Limit the catch-up of a game that no other machine takes part in. A peer
/// that dropped time would fall behind the others, so a networked session keeps
/// Bevy's limit, and so does a driver that steps the time by hand.
fn limit_local_catch_up(
    session: Option<Res<bevy_ggrs::Session<AmbitionGgrsConfig>>>,
    strategy: Option<Res<bevy::time::TimeUpdateStrategy>>,
    mut time: ResMut<Time<Virtual>>,
) {
    let local = matches!(session.as_deref(), Some(bevy_ggrs::Session::SyncTest(_)))
        && strategy.is_none_or(|strategy| matches!(*strategy, bevy::time::TimeUpdateStrategy::Automatic));
    let limit = if local {
        std::time::Duration::from_secs(1) * LOCAL_CATCH_UP_TICKS / ambition_platformer2d_runtime::SIM_TICK_HZ as u32
    } else {
        Time::<Virtual>::default().max_delta()
    };
    if time.max_delta() != limit {
        time.set_max_delta(limit);
    }
}

/// Install only the concrete GGRS backend into an App whose semantic simulation
/// host has already been selected as rollback. This plugin owns selection of the
/// concrete `GgrsSchedule`.
///
/// ⭐⭐ IT DOES TWO JOBS, AND SINCE 2026-09-04 THEY ARE SEPARABLE. Installing the
/// GGRS backend and declaring the ENGINE'S rollback state are not the same job,
/// and fusing them made the backend uncomposable without twenty domains: a host
/// that adds only this plugin inherits every checksummed resource those domains
/// declare, and `bevy_ggrs`'s `ResourceChecksumPlugin` takes `Res<R>` — so an
/// absent one is a frame-one panic rather than a skipped system.
/// ⇒ [`GgrsBackendPlugin`] is the backend alone. This plugin is that plus the
/// engine's declarations, which is what every engine composition wants and is
/// why its name and behaviour are unchanged.
pub struct AmbitionRollbackPlugin;

impl Plugin for AmbitionRollbackPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(GgrsBackendPlugin);
        // Install the exact same domain/runtime declaration set whose metadata is
        // fingerprinted by the generic runtime.
        let mut registrar = GgrsRollbackRegistrar::new(app);
        ambition_platformer2d_runtime::rollback::register_engine_rollback_state(&mut registrar);
        // The engine foundation asserts on this: composing engine domains with a
        // backend that declared nothing is a desync, and every plugin involved
        // builds successfully, so nothing else would say so.
        app.insert_resource(ambition_platformer2d_runtime::EngineRollbackStateDeclared);
    }
}

/// Build the schedules that advance the simulation, now.
///
/// Bevy builds a schedule on its first run. These run first in the first tick
/// of a session, and to build them takes a large part of a second there (over
/// 1000 systems). A host with a window does it before its first frame.
pub fn build_simulation_schedules(world: &mut World) {
    build_schedule(world, AdvanceWorld);
    build_schedule(world, GgrsSchedule);
}

/// Build the schedules that save and load the simulation, now. Only a session
/// that saves needs them.
pub(crate) fn build_snapshot_schedules(world: &mut World) {
    build_schedule(world, SaveWorld);
    build_schedule(world, LoadWorld);
}

fn build_schedule(world: &mut World, label: impl ScheduleLabel) {
    // A schedule that does not build reports its error on its first run.
    let _ = world.try_schedule_scope(label, |world, schedule| schedule.initialize(world).map(drop));
}

/// The GGRS backend, and NOTHING about which domains exist.
///
/// ⭐ THE MINIMUM-HOST HALF of [`AmbitionRollbackPlugin`]. It selects the
/// concrete `GgrsSchedule`, installs `GgrsPlugin`, the session bridge and the
/// driver census — everything the backend itself owns — and declares no
/// gameplay state at all. A capability that wants rollback for ITS OWN types
/// composes this and then declares those types through the registrar, which is
/// what `examples/capability_demo` does.
///
/// ⛔ IT IS NOT A REDUCED ENGINE. A host that composes engine domains and this
/// plugin instead of [`AmbitionRollbackPlugin`] gets those domains WITHOUT their
/// rollback state, which is a desync, not a smaller game. The pairing is the
/// contract: engine domains go with the engine's declarations.
pub struct GgrsBackendPlugin;

impl Plugin for GgrsBackendPlugin {
    fn build(&self, app: &mut App) {
        let host = app
            .world()
            .get_resource::<ambition_platformer2d_runtime::SimulationHost>()
            .copied();
        assert_eq!(
            host,
            Some(ambition_platformer2d_runtime::SimulationHost::Rollback),
            "AmbitionRollbackPlugin may only be installed for SimulationHost::Rollback \
             (found {host:?})"
        );
        // The concrete backend owns the concrete schedule.
        app.set_sim_schedule(GgrsSchedule);

        app.add_plugins(GgrsPlugin::<AmbitionGgrsConfig>::default())
            .insert_resource(RollbackFrameRate(
                ambition_platformer2d_runtime::SIM_TICK_HZ as usize,
            ))
            // Each tick lasts one period exactly; `GgrsTime` rounds its
            // deltas to whole nanoseconds (see `SimStepPeriod`).
            .insert_resource(ambition_platformer2d_runtime::SimStepPeriod(
                (1.0 / ambition_platformer2d_runtime::SIM_TICK_HZ) as f32,
            ))
            .init_resource::<ambition_sim_view::PresentationPhase>()
            .insert_resource(ambition_platformer2d_runtime::RollbackHostReady);

        // The driver bracket, installed only when the workload census is on.
        // See `session::install_ggrs_driver_census` for why it lives in this
        // crate rather than beside the other censuses.
        crate::session::install_ggrs_driver_census(app);

        app.add_systems(
            Update,
            sample_ggrs_accumulator_phase
                .in_set(ambition_sim_view::presented_pose::PresentedPoseStage::SamplePhase),
        );

        app.init_resource::<Time<Virtual>>();
        app.add_systems(First, limit_local_catch_up.before(bevy::time::TimeSystems));

        app.edit_schedule(GgrsSchedule, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Ignore,
                ..default()
            });
        });

        // GGRS restores the canonical state. Reconcile refreshes derived
        // data from that state before the next simulation tick.
        app.configure_sets(
            LoadWorld,
            AmbitionLoadWorldSet::Reconcile.after(LoadWorldSystems::Mapping),
        )
        .add_systems(
            LoadWorld,
            registration::orient_snapshot_entity_map
                .after(LoadWorldSystems::EntityFlush)
                .before(LoadWorldSystems::Data),
        )
        .add_systems(
            LoadWorld,
            (
                ambition_platformer2d_runtime::ignition::clear_on_restore,
                ambition_platformer2d_runtime::rollback::rebuild_addressed_work_after_peer_restore,
            )
                .in_set(AmbitionLoadWorldSet::Reconcile),
        )
        // The witness pass of `first_run_witness` runs the checksum half of
        // `SaveWorld` only. It is not a save: no snapshot, no save census.
        .init_resource::<FirstRunWitness>()
        .configure_sets(
            SaveWorld,
            SaveWorldSystems::Snapshot.run_if(first_run_witness::not_witnessing),
        )
        .add_systems(
            SaveWorld,
            room_promises::collect_after_save
                .after(SaveWorldSystems::Snapshot)
                .run_if(first_run_witness::not_witnessing),
        )
        .add_systems(
            SaveWorld,
            (
                probes::record_saved_census.run_if(first_run_witness::not_witnessing),
                // In the snapshot half, so it is after the fold of the
                // checksum and it does not run in the witness pass.
                first_run_witness::compare_the_first_save_with_the_witness
                    .in_set(SaveWorldSystems::Snapshot),
            ),
        )
        // ⛔⛤ THE PAIR THAT MEASURES S8'S PREDICATE, and both ends matter.
        // `after(RunGgrsSystems)` is the world at the END of the advance; `Last`
        // is the world after every non-rewinding writer has had its turn. The
        // difference is what `Update`/`PostUpdate`/`Last` wrote.
        // ⚠ THE BASELINE CANNOT BE THE SAVED CENSUS: GGRS saves a frame BEFORE
        // advancing it, so the last save is the START of the last advanced frame
        // and every per-tick-changing type would differ by construction. That
        // version reported `SimTick` and `BodyKinematics` as written outside the
        // rewinding schedule.
        // And after the confirmed lifecycle commit: a room change executes
        // outside the rewinding schedule ON PURPOSE and rebases the session, so
        // no snapshot from before it can be restored. Its writes are the new
        // baseline, not a desync candidate.
        // Costs nothing unless `RollbackRestoreAudit` is enabled, which it never
        // is in a shipping frame.
        .add_systems(
            bevy::prelude::PreUpdate,
            probes::record_census_after_the_advance
                .after(RunGgrsSystems)
                .after(crate::lifecycle_commit::commit_confirmed_lifecycle),
        )
        .add_systems(bevy::prelude::Last, probes::record_live_census)
        .add_systems(
            LoadWorld,
            probes::compare_restored_census.after(AmbitionLoadWorldSet::Reconcile),
        );

        session::install_session_bridge(app);
    }
}

/// One-shot composition plugin for the GGRS-backed platformer engine.
///
/// It establishes the semantic rollback host, installs the backend (which owns
/// the concrete `GgrsSchedule`), then assembles the ordinary content-free engine
/// group. The runtime itself never names GGRS.
pub struct RollbackEnginePlugin;

impl Plugin for RollbackEnginePlugin {
    fn build(&self, app: &mut App) {
        install_rollback_engine(
            app,
            ambition_platformer2d_runtime::PlatformerEnginePlugins::new(
                ambition_platformer2d_runtime::SimulationHost::Rollback,
            ),
        );
    }
}

/// [`RollbackEnginePlugin`] without the capabilities a supported profile
/// omits, so a profiled game composes the same capabilities under rollback as
/// under the fixed tick.
pub struct RollbackProfilePlugin(pub ambition_platformer2d_runtime::profile::EngineProfile);

impl Plugin for RollbackProfilePlugin {
    fn build(&self, app: &mut App) {
        install_rollback_engine(
            app,
            ambition_platformer2d_runtime::PlatformerEnginePlugins::for_profile(
                ambition_platformer2d_runtime::SimulationHost::Rollback,
                &self.0,
            ),
        );
    }
}

/// The host, the backend (which owns the concrete `GgrsSchedule`), then the
/// engine group, in that order. `engine` is a group built for
/// [`SimulationHost::Rollback`](ambition_platformer2d_runtime::SimulationHost::Rollback):
/// the core group, or a composition's own group around it.
pub fn install_rollback_engine<M>(app: &mut App, engine: impl bevy::app::Plugins<M>) {
    app.insert_resource(ambition_platformer2d_runtime::SimulationHost::Rollback);
    app.add_plugins(AmbitionRollbackPlugin);
    app.add_plugins(engine);
}

#[cfg(test)]
mod lifecycle_snapshot_tests;

#[cfg(test)]
mod catch_up_tests {
    use super::*;
    use bevy_ggrs::ggrs::{PlayerType, SessionBuilder};
    use std::time::Duration;

    /// The most time that one frame gives to the game.
    fn after_a_stop(local: bool) -> Duration {
        let mut world = World::new();
        world.init_resource::<Time<Virtual>>();
        if local {
            let session = SessionBuilder::<AmbitionGgrsConfig>::new()
                .with_num_players(1).unwrap()
                .add_player(PlayerType::Local, 0).unwrap()
                .start_synctest_session().unwrap();
            world.insert_resource(bevy_ggrs::Session::SyncTest(session));
        }
        world.run_system_cached(limit_local_catch_up).unwrap();
        world.resource::<Time<Virtual>>().max_delta()
    }

    #[test]
    fn a_long_stop_gives_a_local_game_a_few_ticks_and_no_more() {
        let tick = Duration::from_nanos(1_000_000_000 / 60);
        let local = after_a_stop(true);
        assert!(local >= tick * LOCAL_CATCH_UP_TICKS && local < tick * (LOCAL_CATCH_UP_TICKS + 1), "{local:?}");
        assert_eq!(after_a_stop(false), Duration::from_millis(250), "control: any other session keeps Bevy's limit");
    }
}
