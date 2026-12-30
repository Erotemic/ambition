//! Reusable, content-free dialogue runtime.
//!
//! Owns dialog state, reveal/input translation, voice registration, and the Yarn
//! bridge. Game-specific Yarn commands/functions stay host-side and register
//! through `YarnContentBindings`; hosts map `DialogState::active` onto their own
//! session state.

mod content;
mod history;
pub use history::RecentDialogue;
mod context;
mod continuity;
mod runtime;
mod speech_sfx;
mod systems;
mod settings;
mod slots;
pub use slots::{a_slot_conversation_is_open_or_held, slot_dialog_reveal_tick, DialogSlot, SpeakingRunner};
pub use settings::{DialogSettings, TextReveal, RevealConfirm, LineAdvance, ChoiceReveal, DialogConfirmAction};
#[cfg(feature = "content_pack")]
pub use settings::{dialogue_settings_schema, lowered_dialogue_settings, DIALOGUE_SETTINGS_SCHEMA};

// The Yarn runner bridge + binding-installer machinery need `bevy_yarnspinner`.
// The dialog-box overlay UI itself lives in the `ambition_render` crate.
#[cfg(feature = "ui")]
mod bindings;
#[cfg(feature = "ui")]
mod bridge;

pub use ambition_ui_nav::DialogChoiceSlot;
#[allow(
    unused_imports,
    reason = "DialogChoice surfaces in the UI's choice-row layout"
)]
pub use content::{tagged_route, DialogChoice, ROUTE_TAG};
pub use context::{DialogueContext, DialogueNodeIndex, SELF_NODE_SUFFIX};
pub use continuity::DialogueBreak;
pub use runtime::{DialogSpeechStyle, DialogState};
pub use speech_sfx::typewriter_blip;
pub use systems::{a_conversation_is_open_or_held, dialog_input, dialog_pointer_input, dialog_reveal_tick, slot_dialog_input};

/// Input acts on the previous display; narrative work then publishes the next view.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogFrameSet {
    Input,
    /// The part of [`Self::Input`] for the main conversation. The conversations
    /// beside it take their input after it.
    MainInput,
    Narrative,
}

/// The dialogue DOMAIN's sim-state plugin (track 6, decision #9): this crate
/// owns its local resources; the sim assembly only adds the plugin. `ui`-free
/// on purpose — the poll-based state model exists headless; the Yarn bridge
/// fills it in visible builds.
pub struct DialogSimStatePlugin;

impl bevy::prelude::Plugin for DialogSimStatePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use bevy::prelude::IntoScheduleConfigs;
        app.configure_sets(bevy::prelude::Update,
            (DialogFrameSet::Input, DialogFrameSet::Narrative).chain());
        app.init_resource::<runtime::DialogState>();
        app.init_resource::<RecentDialogue>();
        app.init_resource::<slots::SpeakingRunner>();
        // Which Yarn nodes content compiled (empty + unpopulated headless).
        // The interact dispatcher reads it to resolve a self-conversation's
        // branch; the Yarn bridge fills it when the runner spawns.
        app.init_resource::<context::DialogueNodeIndex>();
    }
}

#[cfg(feature = "ui")]
pub use bindings::{
    clear_yarn_presentation_cue, YarnBindingInstaller, YarnBindingsAppExt, YarnBindingsPlugin, YarnContentBindings,
    YarnPresentationCue, YarnPresentationCueCleared, YarnStateMirror, YarnStateMirrorData,
    YarnStateMirrorRefreshed,
};
#[cfg(feature = "ui")]
#[allow(
    unused_imports,
    reason = "DialogueRunnerEntity is exported for ad-hoc tooling and future tests"
)]
pub use bridge::{SpeakerSelected, retire_dialogue_runner, DialogueRunnerEntity, YarnBridgePlugin};

#[cfg(test)]
mod tests;
