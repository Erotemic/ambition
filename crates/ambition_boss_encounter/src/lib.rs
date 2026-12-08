//! Boss encounter domain.
//!
//! Boss health and phase state are entity-local. This crate owns boss catalogs,
//! cluster views, encounter scripts, rewards, events, attack geometry, sprites, and
//! the systems that synchronize those pieces. Generic encounter timeline vocabulary
//! remains in `ambition_encounter`.
//!
//! The runtime owns the outer progression schedule; this crate exposes named content
//! sets so game-specific systems can interleave without the runtime depending on
//! boss content.
//!
//! What this crate does not own:
//!
//! - Generic body geometry. A boss was the first user of AABB overlap, swept
//!   extents and the shared `CombatGeometry` vocabulary, not their owner. That
//!   code lives in `ambition_combat::body_geometry`, and sprite metrics in
//!   `ambition_sprite_sheet`. Do not add a generic concept here because a
//!   boss needed it first.
//! - Anything whose second user would not be a boss.

pub mod anim;
pub mod assembly;
pub mod attack_geometry;
pub mod attack_moveset;
pub mod behavior;
pub mod conditions;
mod catalog;
mod clusters;
pub mod ecs;
pub mod conduct;
pub mod extension;
pub mod finish;
pub mod guard_tell;
pub mod hall;
mod encounter_entity;
mod encounter_script;
mod events;
pub mod pattern;
pub mod playtest;
pub mod rows;

/// Coins a defeated boss drops, beyond its ability reward — a jackpot for the
/// hardest fights (one boss kill ~= ten standard enemies).
pub const BOSS_BOUNTY: i32 = 50;

/// The health of the heal a defeated boss drops.
pub const BOSS_DEFEAT_HEAL: i32 = 3;
/// What a conductor stages around its boss (`ambition.boss.stage`).
pub use ambition_boss_special_port::BossStage;
pub use events::BossPhaseChanged;
mod ids;
mod profile;
mod registry;
mod retraction;
mod life_switch;
pub use life_switch::apply_boss_life_switches;
mod rewards;
mod specs;
#[cfg(test)]
mod sprite_sheet_tests;
mod systems;
pub use systems::BOSS_BODY_FORM;
mod music;
pub use music::{publish_boss_music, BOSS_MUSIC_SOURCE_KIND};

mod roster;
mod session_bosses;
pub use session_bosses::{ActiveSessionBosses, SessionBosses};
#[cfg(test)]
mod tests;

pub use ids::{encounter_id_from_name, renamed_encounter_id};
// The engine hard-codes no boss id: `ids` ships only the slugging helper.
pub use ambition_characters::boss_encounter::{
    ActorPhaseState, BossEncounterPhase, BossEncounterSpec, BossNameCardCue, BossPhaseEvent, PhaseTrigger, SuccessorWake,
    PhaseTriggerCondition,
};
pub use behavior::{BossBehaviorProfileExt, BossProfileRegistry};
// The boss data model — the authoritative components + the borrow views the per-tick systems
// mutate/read.
#[cfg(any(test, feature = "test-support"))]
pub use catalog::{ambition_encounter_sources, ambition_test_fragment, test_boss_catalog};
pub use catalog::{
    BossArtKeys, BossBirthKit, BossCatalog, BossSheets, BossCatalogAppExt, BossCatalogAssemblyError,
    BossCatalogFragment, BossCatalogRegistry, ResolvedBoss, boss_image_of_character,
};
#[cfg(any(test, feature = "test-support"))]
pub use clusters::test_support;
pub use clusters::{
    boss_is_cleared, placement_is_cleared, BossClusterQueryData, BossClusterRef, BossClusterScratch, BossConfig, BossSeed,
    BossEncounter, BossMut, BossOverrides, BossRef,
};
pub use encounter_entity::{
    prepare_boss_encounter_script, release_payloads_on_death, sync_boss_encounter_entities,
    update_encounter_progress, EncounterDef, EncounterProgress, MemberProgress, PayloadReleased,
    ReleaseOnDeath, BOSS_ENCOUNTER_MEMBERS,
};
pub use encounter_script::{
    drop_hazard, tick_encounter_scripts, tick_falling_hazards, CommandedMove,
    FallingHazard,
};
// The generic timeline vocabulary lives in `ambition_encounter` (the one
// timeline authority); re-exported so boss content and the schedule import it
// through `boss_encounter`.
pub use ambition_encounter::{
    EncounterBeat, EncounterEffect, EncounterGate, EncounterPlace, EncounterScript,
    EncounterScriptError, EncounterTrigger,
};
pub use profile::{default_boss_profiles, BossProfile, BossRewardProfile};
pub use pattern::profile::PRACTICE_CHEST_PURSE;
pub use registry::BossEncounterRegistry;
pub use retraction::{
    defeats_a_restore_retracts, retract_defeat_records, retract_in_a_copy_what_a_restore_retracts,
    forget_boss_defeats_at_checkpoint, forget_boss_defeats_on_a_fresh_run,
    retract_boss_defeats_on_replay, BossDefeatRetracted, BossDefeatRetraction, BossDefeatSinceCheckpoint,
    BossDefeatsSinceCheckpoint,
};
pub use rewards::{sync_boss_reward_chests_ecs, BossRewardAnchor};
pub use roster::BossSpecRoster;
pub use specs::default_boss_specs;
pub use systems::{
    boss_phase_transition_feedback, notify_bosses_on_mount_death, populate_boss_encounter_registry,
    update_boss_encounters,
};

/// Installs the boss-encounter capability: its sim systems, its messages and its
/// resources.
///
/// A consumer can omit this plugin (`.disable::<_>()`), for example to compose
/// generic encounters without boss encounters
/// (the decomposition doctrine in `docs/planning/engine/architecture.md`).
///
/// It names only published set vocabulary: `ProgressionSet::BossAdvance` and
/// `BossHazards` live in `ambition_platformer2d_shared_tangle::schedule`. A
/// capability whose ordering edges name another capability's systems cannot
/// be installed as a plugin like this.
///
/// The host owns the sets. This plugin does not `configure_sets`; the runtime
/// anchors `ProgressionSet` into the engine chain, and this only places
/// systems in two of its slots. A capability that configured its own ordering
/// would be a second authority over the schedule.
pub struct BossEncounterSimulationPlugin;

/// The boss registry's fresh-run reducer. (`CheckpointDomainApply`)
fn forget_boss_progress_on_fresh_run(mut registry: bevy::prelude::ResMut<BossEncounterRegistry>) {
    *registry = BossEncounterRegistry::default();
}

impl bevy::prelude::Plugin for BossEncounterSimulationPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::schedule::{ProgressionSet, SimScheduleExt};
        use bevy::prelude::IntoScheduleConfigs;

        let sim = app.sim_schedule();
        // The per-tick boss work runs only where the active room's game uses
        // named bosses. The checkpoint bookkeeping below is not per-tick work.
        let boss_capability = ambition_platformer2d_shared_tangle::capability::CapabilitySet(
            ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters,
        );

        app.init_resource::<BossCatalog>();
        app.init_resource::<BossEncounterRegistry>();
        // A New Game wipes the save these profiles' progress was read from:
        // `Default` clears `specs_loaded`, so the populate pass builds them
        // again from the empty save on the next tick.
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            forget_boss_progress_on_fresh_run
                .run_if(bevy::prelude::resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>),
        );
        // One session's profiles: the next activation populates them again.
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<BossEncounterDomain>(app);
        app.add_message::<EncounterGate>();
        app.add_message::<PayloadReleased>();
        app.add_message::<BossPhaseChanged>();
        // A boss's defeat pulls the camera in (`boss_phase_transition_feedback`).
        app.add_message::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomRequest>();
        // A slow-motion finish asks the sim clock for its hang (`finish`).
        app.add_message::<ambition_time::time_control::ClockScaleRequest>();
        app.init_resource::<BossDefeatsSinceCheckpoint>();
        app.add_message::<BossDefeatRetracted>();
        // A room rewound takes back the defeats it recorded after the tick it
        // was saved at, with their consequences (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.boss_defeats_since_checkpoint",
            crate::retraction::retract_boss_defeats_on_room_rewind,
        );
        // A committed checkpoint makes the defeats since the last one part of
        // the baseline; a fresh run starts with none. The replay retraction
        // itself is placed by the host, in its replay chain's content slot.
        app.add_systems(
            sim,
            forget_boss_defeats_at_checkpoint
                .run_if(
                    ambition_platformer2d_core::a_message_waits::<
                        ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted,
                    >,
                )
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::CheckpointCapture),
        );
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            forget_boss_defeats_on_a_fresh_run,
        );

        app.add_systems(
            sim,
            (
                // Mount-death → `mount_died` external phase trigger, ahead of
                // the phase driver so the swap is same-frame (Q19).
                notify_bosses_on_mount_death
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_platformer2d_shared_tangle::body::MountDied>),
                // A boss-life switch press (kill / revive) lands before the
                // driver reads the boss, so it acts on it the same tick.
                crate::life_switch::apply_boss_life_switches
                    .run_if(crate::life_switch::a_boss_life_switch_is_pressed)
                    // ⛔ AFTER THE ONE DRAIN: it reads this tick's presses.
                    .after(ambition_platformer2d_interaction::switches::SwitchActivationDrained),
                update_boss_encounters,
                // The slow-motion finish asks for its hang from the death
                // this tick counted (`apply_clock_scale_requests` reduces by
                // `min`, so no other order matters).
                crate::finish::request_boss_finish_slow_motion.run_if(bevy::prelude::any_with_component::<BossConfig>),
                // The phase this tick ended must not keep a move it chose.
                crate::ecs::interrupt_boss_windups_on_phase_change
                    .run_if(ambition_platformer2d_core::a_message_waits::<crate::BossPhaseChanged>),
                // Wraps the bosses; visits the wraps.
                sync_boss_encounter_entities.run_if(bevy::prelude::any_with_component::<BossConfig>),
                update_encounter_progress.run_if(bevy::prelude::any_with_component::<ambition_encounter::Encounter>),
            )
                .chain()
                .in_set(ProgressionSet::BossAdvance)
                .in_set(boss_capability),
        );
        // The registry fills from the LDtk project + save once (its `initialized`
        // short-circuit; the reset flow flips it back). It was registered by the
        // progression plugin, which every composition carries, so a composition
        // that leaves named bosses out failed this system's parameter validation
        // on its first tick; the capability's own plugin registers it now.
        app.add_systems(
            sim,
            crate::clusters::withdraw_contact_outside_the_fight
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate)
                .before(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::ContactDamage)
                .in_set(boss_capability),
        );
        app.add_systems(
            sim,
            populate_boss_encounter_registry
                .run_if(|registry: bevy::prelude::Res<BossEncounterRegistry>| !registry.specs_loaded)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression)
                .in_set(boss_capability),
        );
        // TR1: a scripted mount walk ends with its ride, before the control
        // gate reads the walk.
        app.add_systems(
            sim,
            crate::conduct::retire_mount_walks_without_a_rider
                .run_if(bevy::prelude::any_with_component::<crate::conduct::ScriptedMountWalk>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput)
                .before(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::ControlGate),
        );
        app.add_systems(sim, publish_boss_music
            .in_set(ProgressionSet::BossHazards)
            .after(ambition_encounter::EncounterLifecycleSet));
        app.add_systems(
            sim,
            (
                tick_falling_hazards.run_if(bevy::prelude::any_with_component::<FallingHazard>),
                tick_encounter_scripts,
                release_payloads_on_death.run_if(bevy::prelude::any_with_component::<ReleaseOnDeath>),
                boss_phase_transition_feedback.run_if(ambition_platformer2d_core::a_message_waits::<crate::BossPhaseChanged>),
                crate::guard_tell::boss_guard_tell.run_if(bevy::prelude::any_with_component::<BossConfig>),
            )
                .chain()
                .in_set(ProgressionSet::BossHazards)
                .in_set(boss_capability),
        );
    }
}

// ── Progression-phase content slots ──────────────────────────────────────────
//
// The `Platformer2dSimulationPhase::Progression` chain is
// engine-generic (boss-encounter tick, save mirrors, room metadata/music,
// portal phase, map visits). Named-game content that must interleave with it
// uses these labeled slots: the host anchors each slot into the engine chain
// via `configure_sets`, and content plugins register systems
// `.in_set(the slot)`, so the engine chain never names a content system. This
// is the same shape as the combat-schedule (`CombatSet::ContentSpecials` /
// `ContentFlavor`) and reset (`ContentRoomResetSet`) slots. They live here
// because Progression is mostly the boss-encounter phase.

/// Progression slot for content that reacts to an encounter's resolution:
/// after the boss chain finishes (payloads released, phase feedback), before
/// the save mirrors run (e.g. spawning a victory NPC once the payload is free).
#[derive(bevy::ecs::schedule::SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContentEncounterVictorySet;

/// Progression slot for content quest-completion effects: after the engine's
/// quest advance pump, before room metadata/music sync (e.g. granting authored
/// completion rewards).
#[derive(bevy::ecs::schedule::SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContentQuestRewardSet;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct BossEncounterDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for BossEncounterDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// One session's profiles: the next activation populates them again. The
    /// next session's file is its baseline, so a replay there must retract
    /// none of this session's defeats.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<BossEncounterRegistry>()
            .reset_with_each_session::<BossDefeatsSinceCheckpoint>();
    }
}
