//! Named Ambition dialogue / cutscene content registration.
//!
//! Owns the install of the named cutscene library, the room → cutscene
//! bindings, the dialogue voiceprint catalog, and the combat-banter registry
//! (boss + pirate barks). The named cutscene *content* lives in
//! [`cutscene_defaults`]; the reusable runtime
//! types live in `ambition_cutscene` and the playback systems in
//! `ambition_cutscene_playback`. The banter *content* lives in
//! `crate::banter` / `crate::bosses`; this module only owns assembling those
//! named rosters into sandbox resources.
//!
//! Intro raider barks and intro cutscene scripts are layered on top by
//! `crate::intro::IntroPlugin` (installed via the content plugin), which
//! extends these registries at startup.

use bevy::prelude::*;

pub mod cutscene_defaults;
mod voiceprints;
/// The authored Yarn dialogue set (sources, the Yarn Spinner plugin
/// constructor, and the validator's known-id surface).
pub mod yarn;

#[cfg(feature = "ui")]
pub use yarn::yarn_spinner_plugin;
pub use yarn::{dialogue_set_flags, known_dialogue_ids, yarn_sources};

/// Installs Ambition dialogue voices, cutscenes, and combat-banter content.
pub struct AmbitionDialogueContentPlugin;

impl Plugin for AmbitionDialogueContentPlugin {
    fn build(&self, app: &mut App) {
        if crate::worlds::distribution().is_some() {
            use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, SimScheduleExt};
            let sim = app.sim_schedule();
            app.add_systems(sim, update_demo_flags.in_set(GameplayGated));
        }
        voiceprints::register(app);
        app.insert_resource(ambition_cutscene::ActiveCutscene::default())
            .insert_resource(ambition_cutscene::CutsceneTriggerQueue::default());
        // The library is shared with other providers, so Ambition states its
        // scripts as its own: a reload then replaces exactly these.
        let world = app.world_mut();
        let pack = crate::pack::select(world);
        let scripts = cutscene_defaults::cutscene_scripts_of(&pack);
        // A refusal is a content bug: another provider holds one of the ids.
        // Logged, not panicked, as the door locks: the startup validator then
        // names each room binding left without its script.
        if let Err(problem) = world
            .get_resource_or_init::<ambition_cutscene::CutsceneLibrary>()
            .state(crate::AMBITION_CONTENT_PROVIDER, &scripts)
        {
            bevy::log::error!("Ambition's cutscenes were refused: {problem}");
        }
    }
}

fn update_demo_flags(
    save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
    commit: Option<Res<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>>,
) {
    use ambition_persistence::save_data::PersistedQuestState;
    let Some(mut save) = save else { return };
    if !save.data().flag("demo") {
        save.data_mut().set_flag("demo", true);
    }
    let Some(card) = crate::worlds::distribution().and_then(|d| d.spec.end_card.as_ref()) else { return };
    if save.data().flag("demo_complete") { return }
    let crossed = commit.as_ref().and_then(|c| c.applied.as_ref())
        .and_then(|receipt| receipt.operation.kind.source_zone());
    if card.exit.as_deref().is_some_and(|exit| Some(exit) == crossed)
        || card.quest.as_deref().is_some_and(|id| save.data().quest(id).0 == PersistedQuestState::Completed)
    {
        save.data_mut().set_flag("demo_complete", true);
    }
}
