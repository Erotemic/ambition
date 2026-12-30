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
mod curtain;
pub mod ecs;
pub mod conduct;
pub mod extension;
mod aftermath;
pub mod finish;
pub mod guard_tell;
pub mod hall;
mod encounter_entity;
mod encounter_script;
mod events;
pub mod pattern;
pub mod playtest;
pub mod rows;
pub mod yielding;
pub mod view_rows;
pub use yielding::{has_yielded, yield_boss};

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
    BossEncounter, BossMut, BossOverrides, BossRef, ConductedSequence, transition_reached_flag,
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
pub use retraction::{
    defeats_a_restore_retracts, retract_defeat_records, retract_in_a_copy_what_a_restore_retracts,
    forget_boss_defeats_at_checkpoint, forget_boss_defeats_on_a_fresh_run,
    retract_boss_defeats_on_replay,
};
pub use rewards::{sync_boss_reward_chests_ecs, BossRewardAnchor};
pub use roster::BossSpecRoster;
pub use specs::default_boss_specs;
pub use systems::{boss_phase_transition_feedback, notify_bosses_on_mount_death, update_boss_encounters};

/// Named boss fights as the unit a composition selects: the simulation and the
/// `boss.*` conditions, and the rollback rows the composition declares with
/// them (`DomainDeclaration`). The facade's engine group adds it under its
/// `boss_encounters` feature; a composition without the facade adds it beside
/// the core group and declares its rows itself.
pub struct BossEncounterPlugins;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for BossEncounterPlugins {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        <BossEncounterDomain as ambition_platformer2d_core::snapshot::DomainDeclaration>::rollback_rows(registrar);
    }
}

impl bevy::app::PluginGroup for BossEncounterPlugins {
    fn build(self) -> bevy::app::PluginGroupBuilder {
        bevy::app::PluginGroupBuilder::start::<Self>()
            .add(BossEncounterSimulationPlugin)
            .add(conditions::BossConditionsPlugin)
    }
}

/// Installs the boss-encounter capability: its sim systems, its messages and its
/// resources.
///
/// A composition without named bosses leaves out [`BossEncounterPlugins`]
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

        ambition_platformer2d_shared_tangle::capability::InstalledCapabilities::declare(
            app,
            ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters,
        );
        app.init_resource::<BossCatalog>();
        // Its rows in the core's read models.
        view_rows::install(app);
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<BossEncounterDomain>(app);
        app.add_message::<EncounterGate>();
        app.add_message::<PayloadReleased>();
        app.add_message::<BossPhaseChanged>();
        // A boss's defeat pulls the camera in (`boss_phase_transition_feedback`).
        app.add_message::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomRequest>();
        // A slow-motion finish asks the sim clock for its hang (`finish`).
        app.add_message::<ambition_time::time_control::ClockScaleRequest>();
        app.init_resource::<ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>();
        app.add_message::<ambition_combat::defeats_since_checkpoint::BossDefeatRetracted>();
        // A room rewound takes back the defeats it recorded after the tick it
        // was saved at, with their consequences (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.boss_defeats_since_checkpoint",
            crate::retraction::retract_boss_defeats_on_room_rewind,
        );
        // A committed checkpoint makes the defeats since the last one part of
        // the baseline; a fresh run starts with none.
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
        // An admitted replay, and a checkpoint restore's consequences, take
        // back every defeat since the checkpoint in the replayed room
        // (BOSS-REPLAY-RETRACTION, Q56).
        app.add_systems(
            sim,
            retract_boss_defeats_on_replay
                .run_if(ambition_combat::events::a_replay_is_admitted)
                .in_set(ambition_combat::defeats_since_checkpoint::BossDefeatRetraction)
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet),
        );
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            retract_boss_defeats_on_replay
                .in_set(ambition_combat::defeats_since_checkpoint::BossDefeatRetraction)
                .in_set(ambition_combat::events::RestoreConsequenceSet::ReplayContent),
        );
        // The room of a checkpoint restore is built before that retraction
        // runs, from the save it will leave: a boss it takes back is built
        // alive. A New Game's save is wiped by the session.
        ambition_platformer2d_construction::register_commit_fact_source(
            app,
            "resource.boss_defeats_since_checkpoint",
            |world, moment, facts| {
                if let ambition_platformer2d_construction::CommitMoment::AfterTheRestore(replay) = moment {
                    facts.edit_save(|save| {
                        retract_in_a_copy_what_a_restore_retracts(world, replay, save);
                    });
                }
            },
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
                crate::aftermath::clear_what_a_fallen_boss_sent.run_if(bevy::prelude::any_with_component::<BossConfig>),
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
        app.add_systems(
            sim,
            crate::clusters::withdraw_contact_outside_the_fight
                // Apply the phase default before a move can withdraw contact.
                .before(ambition_extension_host::ExtensionSet::Phase(ambition_extension_sdk::phases::BOSS_CONDUCT))
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate)
                .before(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::ContactDamage)
                .in_set(boss_capability),
        );
        // The side a conducted boss's module chose reaches the body through
        // its control, which the boss integration applies.
        app.add_systems(
            sim,
            crate::conduct::face_conducted_bosses
                .run_if(bevy::prelude::any_with_component::<crate::conduct::ConductedFacing>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::BossSteerSlot)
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
        // A released boss's pose is let go before the control gate reads him,
        // so the scene that has him moves him from where he was beaten.
        app.add_systems(
            sim,
            systems::let_go_of_released_bosses
                .run_if(bevy::prelude::any_with_component::<crate::conduct::ConductedFacing>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput)
                .before(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::ControlGate),
        );
        // A boss's brain is ticked by the common brain dispatch. The encounter
        // states what the pattern reads before brains decide, and publishes
        // the pattern's attack request after their frames are published. The
        // actor kernel places both sets.
        app.add_systems(
            sim,
            crate::ecs::state_boss_pattern_situations
                .run_if(bevy::prelude::any_with_component::<BossConfig>)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::ActorDecisionSet::Prepare),
        );
        app.add_systems(
            sim,
            crate::ecs::publish_boss_attack_intents
                .run_if(bevy::prelude::any_with_component::<BossConfig>)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::AttackIntentsPublished),
        );
        // The boss body's tick, after the bodies integrate.
        app.add_systems(
            sim,
            crate::ecs::update_ecs_bosses
                .run_if(bevy::prelude::any_with_component::<ambition_combat::components::BossPhase>)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::AfterIntegrate),
        );
        // A boss's strikes start through the same move runtime as every
        // body's: when the pattern's request is set, start the move for that
        // profile, right after the common trigger.
        app.add_systems(
            sim,
            crate::ecs::trigger_boss_attack_moves
                .run_if(bevy::prelude::any_with_component::<ambition_characters::brain::BossAttackIntent>)
                .after(ambition_combat::moveset::MoveStep::Started)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Trigger),
        );
        // The strike read-model is derived from the live move while it is in
        // its Active window: after the move clock advanced and its events
        // were dispatched.
        app.add_systems(
            sim,
            crate::ecs::project_boss_attack_state_from_move
                .run_if(bevy::prelude::any_with_component::<ambition_characters::brain::BossAttackState>)
                .after(ambition_combat::moveset::MoveStep::EventsSent)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Playback),
        );
        // The simulation owns the boss animation frame and its geometry
        // sample, from this frame's projected attack state.
        // ⛔ The frame sample decides which hurt row a boss exposes, so the
        // animator runs before the damage-facing publication.
        // ⛔ It takes `Res<BossCatalog>`, so a host whose catalog is absent
        // skips it rather than failing parameter validation.
        // ⛔ Its set is the gate, never `WorldPrep`: it runs after the
        // projection in `CombatSet::Playback`, later than `WorldPrep`, so
        // naming that phase would be a dependency cycle.
        app.add_systems(
            sim,
            crate::ecs::drive_boss_animators
                .run_if(bevy::prelude::any_with_component::<ambition_sprite_sheet::boss::BossAnimFrame>)
                .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<BossCatalog>)
                .after(crate::ecs::project_boss_attack_state_from_move)
                .before(ambition_combat::components::DamageFacingVolumesPublished)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot),
        );
        // A boss states where its body is hurt (and its other reception facts)
        // before each publication of damageable volumes reads them.
        app.add_systems(
            sim,
            crate::ecs::state_boss_reception_facts
                .run_if(bevy::prelude::any_with_component::<ambition_characters::brain::BossAttackState>)
                .before(ambition_combat::components::WorldPrepVolumesPublished)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
        );
        app.add_systems(
            sim,
            crate::ecs::state_boss_reception_facts
                .run_if(bevy::prelude::any_with_component::<ambition_characters::brain::BossAttackState>)
                .after(ambition_platformer2d_shared_tangle::schedule::CombatSet::Playback)
                .after(crate::ecs::drive_boss_animators)
                .before(ambition_combat::components::DamageFacingVolumesPublished)
                .in_set(boss_capability)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Combat),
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

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct BossEncounterDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for BossEncounterDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// Use the next session's save as its baseline for defeat retraction.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>();
    }
}
