//! Named Ambition quest content registration.
//!
//! Owns the install of the default [`QuestRegistry`] so the named quest
//! roster is constructed in one content-owned place instead of inline in
//! `app/sim_resources.rs`. The registry's *contents* (quest definitions)
//! still live in `crate::quest`; this module only owns the
//! decision to register the default roster as a sandbox resource.

use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use bevy::prelude::*;

pub mod conditions;

/// Installs the default Ambition quest registry resource.
pub struct AmbitionQuestContentPlugin;

impl Plugin for AmbitionQuestContentPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        // `populate_quest_registry` reads the App's selected pack at startup.
        // Selecting here makes the plugin self-sufficient and, like every other
        // selection, idempotent.
        crate::pack::select(app.world_mut());
        app.insert_resource(crate::quest::QuestRegistry::default());
        // ⭐ THE QUEST DOMAIN PUBLISHES ITS OWN QUESTION, from the plugin that
        // owns the roster and the pump. First condition published by the GAME
        // rather than an engine crate — the engine has no quest crate, and a
        // composition without Ambition's quests never sees the question.
        app.add_plugins(conditions::QuestConditionsPlugin);

        // Content quest progression, de-woven from the app's Progression chain
        // onto engine slots (E-track): the completion-reward grant hangs on the
        // `ProgressionSet::QuestReward` slot (after the engine's quest advance
        // pump, before room metadata sync); the quest-registry populate
        // rides the Progression set with its own `initialized` short-circuit.
        // The engine quest EVENT PUMP (push/apply) stays engine-side.
        use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            crate::quest::grant_quest_completion_rewards
                .in_set(ambition_platformer2d_shared_tangle::schedule::ProgressionSet::QuestReward),
        );
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            crate::quest::populate_quest_registry
                // It fills the registry once (the reset flow clears `initialized`).
                .run_if(|registry: bevy::prelude::Res<ambition_persistence::quest::QuestRegistry>| !registry.initialized)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Progression),
        );
    }
}
