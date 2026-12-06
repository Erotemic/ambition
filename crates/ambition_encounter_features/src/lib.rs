//! Generic, reusable enemy-WAVE / arena-lockdown system (data-driven, not
//! scripted) — distinct from `ambition_boss_encounter`, which is one specific
//! scripted boss fight with hand-authored phases.
//!
//! An "encounter" is a sequence of mob waves with explicit lock / unlock
//! semantics: entering the trigger zone starts it, exits seal until all waves
//! are defeated, player death resets/unlocks, all-defeated → cleared + exits
//! unlock. Each live room runs its own occurrence of each encounter its room
//! authors (`project_live_encounter_occurrences`).
//!
//! ADAPTER module — it re-exports nothing it does not define. Authored data,
//! registry resources, event vocabulary, music request resources, reward math,
//! and the headless state machine live in `ambition_encounter`, and every
//! consumer names that crate directly (`ambition_platformer2d::encounter` is
//! the same crate under the facade's short name). Gameplay-core keeps only the
//! adapters that still touch LDtk, ECS spawning, player/body queries, feature
//! overlays, banners, save/quest plumbing, switch state, and schedule sets.

use ambition_encounter::{Encounter, EncounterLifecycleSet};
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
pub mod conditions;
mod music;
pub use music::publish_encounter_music;
pub mod loading;
pub mod lock_walls;
pub mod switch_index;
pub mod systems;

pub use loading::load_encounter_specs_from_rooms;
pub use lock_walls::contribute_encounter_lock_walls;
pub use switch_index::rebuild_encounter_switch_index;
pub use systems::{
    apply_encounter_cleanup, apply_wave_encounter_effects, drive_wave_encounters,
    project_live_encounter_occurrences, WaveEncounterDriven,
};

/// The encounters capability's set: asleep where the active room's game uses
/// no encounters. The switch index and the banners are not in it.
const ENCOUNTERS: ambition_platformer2d_shared_tangle::capability::CapabilitySet =
    ambition_platformer2d_shared_tangle::capability::CapabilitySet(
        ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
    );

/// Schedules the wave encounter domain in the core's phases: the driver in
/// `EncounterSimulation`, the occurrences, effects, cleanup and music in
/// `Progression`, the lock walls in `WorldPrep`, and the switch index in the
/// feature-interaction slot reserved for it.
pub struct EncounterSimulationSchedulePlugin;

impl bevy::prelude::Plugin for EncounterSimulationSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        let sim = app.sim_schedule();
        use bevy::prelude::IntoScheduleConfigs;
        app.add_systems(
            sim,
            (
                // Platform pictures are reconciled by a render family from `MovingPlatformSet`
                // now, in `Update`, not by a sim-schedule system in the actor monolith — see
                // `world::platforms`. IT RUNS ONLY WHERE THERE ARE ENCOUNTERS (, ). A
                // composition with no encounter content therefore PANICKED on boot: every test
                // in `ambition_platformer2d_host`'s `demo_shell_smoke` was red, and had been,
                // because the run's gate is `-p ambition_app` and never built that crate's
                // tests.
                //
                // the alternative was `Option<Res<..>>` on six params, and it
                // is worse: an absent resource would then read as "skip this
                // encounter" INSIDE a game that has encounters, which is the
                // silent-disable this repo has a standing rule against. A run
                // condition says the honest thing — *no encounters, no encounter
                // driver* — and leaves the panic in place for a world that has
                // them and is missing its authorities.
                drive_wave_encounters
                    .in_set(WaveEncounterDriven)
                    // ⛔ AFTER THE ONE DRAIN. This reads
                    // `ResolvedSwitchActivations`, which the switch domain
                    // replaces each tick. Running before the drain would react
                    // to LAST tick's presses — an encounter re-armed a frame
                    // late, and on the tick a rewind re-pushed activations, one
                    // applied twice.
                    .after(ambition_platformer2d_interaction::switches::SwitchActivationDrained)
                    .run_if(bevy::ecs::prelude::any_with_component::<Encounter>)
                    .in_set(ENCOUNTERS),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::EncounterSimulation),
        );
        // A wave's banner shows the tick the wave raises it.
        app.configure_sets(sim, ambition_combat::banner::GameplayBannerSet.after(WaveEncounterDriven));
        // The wave EFFECT adapter + the ownership-driven cleanup adapter (E10)
        // react to this frame's lifecycle events, so they run after the
        // generic reducer (`EncounterLifecycleSet`, whose Progression position
        // the runtime owns). Chained: effects still read the participant
        // relations cleanup is about to prune.
        // The switch index this crate owns, in the shared_tangle slot the
        // feature-interaction chain reserves for it. Registered HERE so the
        // actor kernel does not name this crate.
        app.add_systems(
            sim,
            rebuild_encounter_switch_index.in_set(
                ambition_platformer2d_shared_tangle::schedule::FeatureInteractionSet::SwitchIndex,
            ),
        );
        // The wave encounters rooms cleared: a rewound room puts back the
        // switches and quest steps its clears wrote after the tick it was
        // saved at (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<room_writes::EncounterClearsInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.encounter_clears_in_rooms",
            room_writes::retract_room_encounter_clears,
        );
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            forget_wave_encounters_on_fresh_run
                .run_if(bevy::prelude::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>),
        );
        app.add_systems(sim, publish_encounter_music.in_set(ENCOUNTERS)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression)
            .after(EncounterLifecycleSet));
        app.add_systems(
            sim,
            (apply_wave_encounter_effects, apply_encounter_cleanup)
                .chain()
                // Both answer this frame's lifecycle events; with none, neither has work.
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_encounter::EncounterEventMsg>)
                .in_set(ENCOUNTERS)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression)
                .after(EncounterLifecycleSet),
        );
        // The wave encounters are built per live room, every tick a live room lacks its
        // occurrences: a new room gets them the tick after its commit, and a fresh run's
        // empty save rebuilds them.
        app.add_systems(
            sim,
            project_live_encounter_occurrences
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression)
                .in_set(ENCOUNTERS),
        );
        // Encounter phase → seal walls on the overlay's `gate_solids`, with
        // the core's other writers of it. The overlay rebuild clears every
        // contribution each tick, so with no lock wall there is nothing to
        // contribute.
        app.add_systems(
            sim,
            contribute_encounter_lock_walls
                .run_if(bevy::prelude::any_with_component::<ambition_encounter::EncounterLockWall>)
                .in_set(ENCOUNTERS)
                .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions)
                .before(ambition_combat::hazards::HazardTickSet)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        ambition_platformer2d_shared_tangle::capability::InstalledCapabilities::declare(
            app,
            ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
        );
    }
}

/// The wave encounters' fresh-run reducer. (`CheckpointDomainApply`)
///
/// A New Game wipes the save the live encounters' outcomes came from:
/// [`project_live_encounter_occurrences`] builds each live room's again from
/// the empty save, and the fight music they asked for goes with them.
fn forget_wave_encounters_on_fresh_run(world: &mut bevy::prelude::World) {
    let encounters: Vec<bevy::prelude::Entity> = world
        .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<Encounter>>()
        .iter(world)
        .collect();
    for entity in encounters {
        world.despawn(entity);
    }
    if let Some(mut music) = ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<
        ambition_encounter::EncounterMusicRequest,
    >(world)
    {
        *music = ambition_encounter::EncounterMusicRequest::default();
    }
}

#[cfg(test)]
mod tests;

mod rollback_registration;
pub mod room_writes;

pub mod spawn_service;

pub use spawn_service::EncounterSpawnServicePlugin;

/// Wave encounters as the unit a composition selects: the driver and its
/// schedule, the spawn service and the `encounter.cleared` condition, and the
/// rollback rows the composition declares with them (`RollbackRows`).
pub struct WaveEncounterPlugins;

impl ambition_platformer2d_core::snapshot::RollbackRows for WaveEncounterPlugins {
    fn register_rollback_state<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        rollback_registration::register_rollback_state(registrar);
    }
}

impl bevy::app::PluginGroup for WaveEncounterPlugins {
    fn build(self) -> bevy::app::PluginGroupBuilder {
        bevy::app::PluginGroupBuilder::start::<Self>()
            .add(EncounterSimulationSchedulePlugin)
            .add(EncounterSpawnServicePlugin)
            .add(conditions::EncounterConditionsPlugin)
    }
}
