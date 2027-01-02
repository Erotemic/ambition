//! `DialogState` — the dialogue UI read model.
//!
//! The Yarn runner owns dialogue progression. `DialogState` stores the frame-local
//! UI projection: active conversation id, speaker/line text, revealed options,
//! selected option, presentation cue, and pending requests from input/UI callers.
//!
//! Callers mutate `DialogState` through pure methods such as `start`, `close`,
//! `confirm_or_advance`, and `select_delta`. The bridge drains the pending request
//! fields into the live `DialogueRunner`, then writes runner events back into this
//! read model.
//!
//! The pending-request seam keeps UI/gameplay callers independent of Bevy runner
//! queries while giving one system ownership of runner access.

use bevy::prelude::Resource;

use crate::content::DialogChoice;
use crate::context::DialogueContext;
// `Vec2` is `pub use bevy_math::Vec2` in the core crate; taking it from there
// meant this crate declared a platformer dependency for a maths type.
use ambition_ui_nav::MenuFocusState;
use bevy::math::Vec2;

#[cfg(feature = "ui")]
use bevy_yarnspinner::prelude::OptionId;

use ambition_input::InputOwner;
use crate::{DialogSettings, TextReveal, LineAdvance, DialogConfirmAction};

/// A `start()` request waiting for the Yarn bridge to drain it.
///
/// The [`DialogueContext`] rides along so the bridge can publish `$speaker_id`
/// / `$listener_id` / `$speaker_is_self` into the runner's variable storage
/// BEFORE the node begins — content's `<<if>>` reads them on its first line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PendingStart {
    pub(crate) dialogue_id: String,
    pub(crate) npc_name: String,
    pub(crate) context: DialogueContext,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct DialogState {
    settings: DialogSettings,
    /// Whether the dialogue UI is currently visible. Flipped to `true`
    /// when `start()` is called (so the UI shows even on the first
    /// frame, before `PresentLine` lands), flipped to `false` when
    /// the runner reports `DialogueCompleted`. Bridge-write access
    /// inside the crate; readers go through `active()`.
    pub(crate) active: bool,
    input_owner: Option<InputOwner>,
    /// Display name of the NPC that started this conversation.
    /// Yarn lines carry their own `character_name`; this is the
    /// fallback shown when a line has no speaker prefix.
    npc_name: String,
    /// Dialogue id (== Yarn root node name) for the active
    /// conversation. Empty when no conversation is active.
    dialogue_id: String,

    // The two spellings of "speaker" mean opposite things; the authority avoids the word entirely
    // and says `talker` / `initiator`.
    /// Stable character id of the conversation endpoint that opened this
    /// dialogue. Copied from `DialogueContext.listener_id`; empty for scripted
    /// conversations without an identified endpoint.
    conversation_character_id: String,
    /// Optional stable id explicitly selected for the current speaker through
    /// the generic `<<present_speaker "character_id">>` Yarn command. Empty
    /// means the conversation endpoint remains the presented speaker.
    presented_speaker_character_id: String,
    /// Requested named portrait clip for the presented speaker. Empty means
    /// the character catalog's default clip. The generic
    /// `<<portrait_clip "name">>` command updates this presentation-neutral
    /// fact; the renderer resolves it against the portrait manifest.
    portrait_clip: String,

    /// Latest human-facing speaker from `PresentLine`. May differ from
    /// `npc_name` mid-conversation (e.g. an off-screen voice or a
    /// second character).
    pub(crate) current_speaker: String,
    /// Latest line text (with character-name prefix stripped).
    pub(crate) current_line: String,
    /// The displayed line has received a confirm after its text was fully revealed.
    pub(crate) current_line_confirmed: bool,
    /// Typewriter reveal state for the current line.
    pub(crate) line_reveal: LineRevealState,
    /// Presentation style for the current line, derived from Yarn markup.
    /// Normal speech may use a provider-authored voiceprint; styled speech
    /// uses the generic whisper/shout blips.
    pub(crate) speech_style: DialogSpeechStyle,
    /// Whether the line was marked by Yarn as the last line before
    /// an options block. This is the explicit "auto-advance into
    /// options" signal, so plain lines still require a confirm.
    pub(crate) line_last_before_options: bool,
    /// Latest options from `PresentOptions`. Empty when the
    /// player is reading a non-branching line.
    pub(crate) current_options: Vec<DialogChoice>,
    /// Typewriter reveal state for the current options list.
    pub(crate) options_reveal: OptionsRevealState,
    /// Parallel-index Yarn option ids, used by the dispatch
    /// system to call `runner.select_option(...)`.
    #[cfg(feature = "ui")]
    pub(crate) yarn_option_ids: Vec<OptionId>,

    pub(crate) selected_option: usize,
    /// Pointer activation arm used by the shared menu tap policy. Depending
    /// on `MenuTapMode`, a first press may select and arm a row while a second
    /// press (or semantic Confirm from any device) activates it. This is input
    /// policy, not an Android-specific branch.
    pub(crate) pointer_armed: Option<usize>,
    /// Which input source currently owns selection focus, plus the
    /// last row the pointer actually hovered.
    pub(crate) focus: MenuFocusState,
    pub(crate) last_pointer_position: Option<Vec2>,
    pub(crate) row_press: ambition_ui_nav::RowPress,

    /// Pending request: `Some((dialogue_id, npc_name))` until a
    /// dispatch system drains it and calls `runner.start_node`.
    pub(crate) pending_start: Option<PendingStart>,
    /// Pending request: `true` until a dispatch system drains it
    /// and calls `runner.stop`. Set on `state.close()`.
    pub(crate) pending_close: bool,
    /// Pending request: `Some(option_index_into_current_options)`
    /// until a dispatch system drains it and calls
    /// `runner.select_option(yarn_option_ids[i])`.
    pub(crate) pending_select: Option<usize>,
    /// Pending request: `true` until a dispatch system drains it
    /// and calls `runner.continue_in_next_update()`. Set by the
    /// player confirming a plain line, or by the reveal tick when a
    /// line explicitly marked as `lastline` finishes and needs to
    /// hand off to an options block immediately.
    pub(crate) pending_advance: bool,
    /// Set by the `DialogueCompleted` observer when the runner
    /// finishes a node chain but `current_line` still has text to
    /// read. The UI keeps showing the dialog with a "press to
    /// continue" hint; the player's next confirm flips this to a
    /// `pending_close`. Without this flag, the auto-advance flow
    /// would race past the final line before the player could read.
    pub(crate) runner_done_pending_close: bool,
    /// The runner was stopped to start a different node: a conversation
    /// redirected while its node still ran (a threat breaking in, Q-MULTI).
    /// The `DialogueCompleted` that stop reports ends the replaced run, not
    /// the conversation, so the observer lets exactly one go by.
    /// Only the UI bridge (feature `ui`) reads it.
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) completion_of_a_replaced_run: bool,
    /// Whether a surface whose input claim outranks the conversation (the
    /// pause menu, the inventory or map overlay, a debug tool) holds it. A
    /// held conversation reads no input, reveals no text and is not shown. It
    /// continues at the same line and reveal point when the surface closes.
    /// `dialog_input` sets it from the input claims.
    pub(crate) held: bool,
    /// Whether a scene of its seat goes on under the conversation and waits for
    /// it. Back does not close it: that would answer a question for the player.
    pub(crate) in_scene: bool,
}

/// The speech style used to select a typewriter sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogSpeechStyle {
    #[default]
    Normal,
    Whisper,
    Shout,
}

impl DialogSpeechStyle {
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn from_markup(shout: bool, whisper: bool) -> Self {
        if shout {
            Self::Shout
        } else if whisper {
            Self::Whisper
        } else {
            Self::Normal
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineRevealState {
    full_line_byte_ends: Vec<usize>,
    revealed_chars: usize,
    elapsed_s: f32,
    complete_elapsed_s: f32,
}

impl Default for LineRevealState {
    fn default() -> Self {
        Self {
            full_line_byte_ends: Vec::new(),
            revealed_chars: 0,
            elapsed_s: 0.0,
            complete_elapsed_s: 0.0,
        }
    }
}

impl DialogState {
    pub fn settings(&self) -> DialogSettings { self.settings }

    /// Start with the settings selected for this conversation's game.
    pub fn start_with_settings(&mut self, dialogue_id: &str, npc_name: &str, context: DialogueContext, input_owner: InputOwner, settings: DialogSettings) {
        self.start(dialogue_id, npc_name, context, input_owner);
        self.settings = settings;
    }
    /// Begin a conversation with the named Yarn node. Activates the
    /// UI immediately (so the player sees the dialog box even on
    /// the first frame, before `PresentLine` lands) and stashes a
    /// `pending_start` request that the dispatch system drains to
    /// call `runner.start_node`. Increments
    /// `AmbitionGameSave.dialog_visits[id]` so Yarn's `visit_count(id)`
    /// function reflects the new visit.
    pub fn start(&mut self, dialogue_id: &str, npc_name: &str, context: DialogueContext, input_owner: InputOwner) {
        self.settings = DialogSettings::default();
        self.active = true;
        self.input_owner = Some(input_owner);
        self.dialogue_id = dialogue_id.to_string();
        self.npc_name = npc_name.to_string();
        // A fresh conversation has no known speaker actor until the caller
        // sets one via `set_speaker_entity`. Clearing here prevents a stale
        // entity from a prior dialogue leaking into a system-started one.
        self.conversation_character_id = context.listener_id.clone();
        self.presented_speaker_character_id.clear();
        self.portrait_clip.clear();
        self.current_speaker.clear();
        self.current_line.clear();
        self.current_line_confirmed = false;
        self.line_reveal = LineRevealState::default();
        self.speech_style = DialogSpeechStyle::Normal;
        self.line_last_before_options = false;
        self.current_options.clear();
        self.options_reveal = OptionsRevealState::default();
        #[cfg(feature = "ui")]
        self.yarn_option_ids.clear();
        self.selected_option = 0;
        self.pointer_armed = None;
        self.row_press.clear();
        self.focus = MenuFocusState::default();
        self.last_pointer_position = None;
        self.pending_start = Some(PendingStart {
            dialogue_id: dialogue_id.to_string(),
            npc_name: npc_name.to_string(),
            context,
        });
        // Clear any stale pending close from a previous session.
        self.pending_close = false;
        self.pending_select = None;
        self.pending_advance = false;
        self.runner_done_pending_close = false;
    }

    /// The one definition of a closed dialogue.
    ///
    /// `close`, the `pending_close` drain in `bridge.rs`, and the runner-finished
    /// branch of `confirm_or_advance` all call this, so every road that ends a
    /// conversation resets the same fields.
    ///
    /// The runner request stays at each call site: `close` stashes
    /// `pending_close`, the drain takes it and calls `runner.stop()`, and
    /// `confirm_or_advance` dismisses accumulated text.
    /// dismisses accumulated text.
    pub(crate) fn clear_conversation_presentation(&mut self) {
        self.settings = DialogSettings::default();
        self.active = false;
        self.input_owner = None;
        self.reset_presentation_identity();
        self.current_speaker.clear();
        self.current_line.clear();
        self.current_line_confirmed = false;
        self.line_reveal = LineRevealState::default();
        self.speech_style = DialogSpeechStyle::Normal;
        self.line_last_before_options = false;
        self.current_options.clear();
        self.options_reveal = OptionsRevealState::default();
        #[cfg(feature = "ui")]
        self.yarn_option_ids.clear();
        self.selected_option = 0;
        self.pointer_armed = None;
        self.focus = MenuFocusState::default();
        self.last_pointer_position = None;
    }

    /// Close the dialogue. Hides the UI immediately and stashes a
    /// `pending_close` request that the dispatch system drains to
    /// call `runner.stop()`.
    pub fn close(&mut self) {
        self.clear_conversation_presentation();
        self.pending_close = true;
    }

    pub fn input_owner(&self) -> Option<InputOwner> {
        self.input_owner
    }

    /// Change input ownership without restarting the conversation.
    pub fn set_input_owner(&mut self, owner: InputOwner) {
        if self.input_owner != Some(owner) {
            self.input_owner = Some(owner);
            self.pointer_armed = None;
            self.row_press.clear();
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Whether a surface above the conversation holds it. See the field.
    pub fn held(&self) -> bool {
        self.held
    }

    /// Whether the player can leave the conversation with Back.
    pub fn can_close(&self) -> bool {
        self.settings().close_on_back && !self.in_scene
    }

    /// Whether a start, a selection, an advance or a close waits for the
    /// bridge to hand it to the runner.
    pub fn has_pending_request(&self) -> bool {
        self.pending_start.is_some() || self.pending_select.is_some() || self.pending_advance || self.pending_close
    }

    /// Active dialogue id (matches the LDtk `NpcSpawn.dialogue_id`
    /// + the Yarn root node name). Empty when inactive.
    pub fn dialogue_id(&self) -> &str {
        &self.dialogue_id
    }

    /// Human-facing speaker label for the current line. Falls back to the
    /// conversation partner while the first Yarn line is still in flight or
    /// when authored dialogue omits an explicit character prefix.
    ///
    /// This is raw presentation input, not a preformatted title: each game is
    /// free to place the name beside a portrait, in a nameplate, or nowhere.
    pub fn speaker_label(&self) -> &str {
        if self.current_speaker.is_empty() {
            &self.npc_name
        } else {
            &self.current_speaker
        }
    }

    /// Human-facing label of the NPC / conversation endpoint that started the
    /// dialogue. This may differ from [`Self::speaker_label`] when a Yarn node
    /// switches speakers mid-conversation.
    pub fn conversation_label(&self) -> &str {
        &self.npc_name
    }

    /// Stable character id whose portrait should represent the current line.
    /// Defaults to the interaction's listener id and may be changed explicitly
    /// by authored dialogue. Never derives identity from a display label.
    pub fn speaker_character_id(&self) -> &str {
        if self.presented_speaker_character_id.is_empty() {
            &self.conversation_character_id
        } else {
            &self.presented_speaker_character_id
        }
    }

    /// Named portrait clip requested by authored dialogue. Empty means the
    /// selected character's catalog default.
    pub fn portrait_clip(&self) -> &str {
        &self.portrait_clip
    }

    /// Set the stable id for subsequent presented lines. An empty id resets to
    /// the conversation endpoint. Switching speaker also resets expression so
    /// one character's clip cannot leak onto another character.
    pub fn set_presented_speaker_character_id(&mut self, character_id: impl Into<String>) {
        self.presented_speaker_character_id = character_id.into().trim().to_string();
        self.portrait_clip.clear();
    }

    /// Select a named portrait clip for subsequent lines. Empty or `default`
    /// delegates to the character catalog's declared default clip.
    pub fn set_portrait_clip(&mut self, clip: impl Into<String>) {
        let clip = clip.into();
        let clip = clip.trim();
        if clip.is_empty() || clip == "default" {
            self.portrait_clip.clear();
        } else {
            self.portrait_clip = clip.to_string();
        }
    }

    /// Clear stable portrait identity and expression state. Used when a
    /// conversation closes or fails to start so presentation state cannot leak
    /// into the next dialogue session.
    pub(crate) fn reset_presentation_identity(&mut self) {
        self.conversation_character_id.clear();
        self.presented_speaker_character_id.clear();
        self.portrait_clip.clear();
    }

    pub fn body(&self) -> String {
        if self.current_line.is_empty() && self.current_options.is_empty() {
            // Either we haven't received the first PresentLine yet
            // (the start request is in flight) or we just exhausted
            // the node. Empty body is the cleanest read — the UI
            // shows the title bar with no body, which reads as
            // "loading" to the player and resolves within one
            // frame.
            String::new()
        } else {
            self.visible_line().to_string()
        }
    }

    // Called by the Yarn bridge when the `ui` feature is enabled; default
    // headless/dialog-model builds start from already-populated state in tests.
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn start_revealing_line(&mut self, text: String) {
        self.current_line = text;
        self.current_line_confirmed = false;
        self.line_reveal = LineRevealState::from_line(&self.current_line);
        if self.settings.text_reveal == TextReveal::Instant {
            self.reveal_full_line();
        }
    }

    pub(crate) fn tick_reveal(&mut self, delta_s: f32) {
        match self.settings.text_reveal {
            TextReveal::Instant => self.reveal_full_line(),
            TextReveal::Typewriter { chars_per_second } => self.line_reveal.tick(delta_s, &self.current_line, chars_per_second),
        }
    }

    pub(crate) fn visible_line_char_count(&self) -> usize {
        self.line_reveal.revealed_char_count()
    }

    pub(crate) fn speaker_label_for_sfx(&self) -> &str {
        self.speaker_label()
    }

    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn set_speech_style(&mut self, style: DialogSpeechStyle) {
        self.speech_style = style;
    }

    pub(crate) fn speech_style(&self) -> DialogSpeechStyle {
        self.speech_style
    }

    pub(crate) fn reveal_full_line(&mut self) {
        self.line_reveal.reveal_full_line(&self.current_line);
    }

    pub(crate) fn line_reveal_complete(&self) -> bool {
        self.line_reveal.complete(&self.current_line)
    }

    pub(crate) fn visible_line(&self) -> &str {
        self.line_reveal.visible_line(&self.current_line)
    }

    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn set_line_last_before_options(&mut self, is_last: bool) {
        self.line_last_before_options = is_last;
    }

    pub(crate) fn line_last_before_options(&self) -> bool {
        self.line_last_before_options
    }

    pub(crate) fn tick_options_reveal(&mut self, delta_s: f32) {
        if let crate::ChoiceReveal::Staggered { options_per_second } = self.settings.choice_reveal {
            self.options_reveal.tick(delta_s, self.current_options.len(), options_per_second);
        } else {
            self.reveal_full_options();
        }
    }

    pub(crate) fn reveal_full_options(&mut self) {
        self.options_reveal.reveal_full(self.current_options.len());
    }

    pub(crate) fn options_reveal_complete(&self) -> bool {
        self.options_reveal.complete(self.current_options.len())
    }

    pub fn options(&self) -> &[DialogChoice] {
        let visible = self
            .options_reveal
            .visible_count
            .min(self.current_options.len());
        &self.current_options[..visible]
    }

    /// The index of the offered option tagged `#route`, if one is
    /// ([`crate::content::DialogChoice::route`]).
    pub fn route_option(&self) -> Option<usize> {
        self.current_options.iter().position(|choice| choice.route)
    }

    pub fn selected_option(&self) -> usize {
        self.selected_option
    }

    #[cfg(feature = "input")]
    pub(crate) fn select_delta(&mut self, delta: isize) {
        self.focus.mark_keyboard();
        let len = self.options().len();
        if len == 0 {
            self.selected_option = 0;
            return;
        }
        let next = (self.selected_option as isize + delta).rem_euclid(len as isize) as usize;
        if self.selected_option != next {
            self.pointer_armed = None;
        }
        self.selected_option = next;
    }

    /// Move selection without wrapping. Wheel and drag scrolling use this so
    /// reaching the end of a long list does not unexpectedly jump to the other
    /// edge; directional keyboard/gamepad/touch-stick navigation keeps the
    /// existing wrapping behavior through [`Self::select_delta`].
    #[cfg(feature = "input")]
    pub(crate) fn select_delta_clamped(&mut self, delta: isize) {
        self.focus.mark_keyboard();
        let len = self.options().len();
        if len == 0 {
            self.selected_option = 0;
            return;
        }
        let next = (self.selected_option as isize + delta).clamp(0, len.saturating_sub(1) as isize)
            as usize;
        if self.selected_option != next {
            self.pointer_armed = None;
        }
        self.selected_option = next;
    }

    /// The action that input and the displayed hint assign to the next confirm.
    pub fn confirm_action(&self) -> DialogConfirmAction {
        if let Some(action) = self.settings.reveal_confirm_action(self.line_reveal_complete()) {
            return action;
        }
        if !self.options_reveal_complete() {
            return DialogConfirmAction::Reveal;
        }
        if self.runner_done_pending_close {
            DialogConfirmAction::Close
        } else if self.current_options.is_empty() {
            DialogConfirmAction::Advance
        } else {
            DialogConfirmAction::Select
        }
    }

    pub(crate) fn tick_automatic_advance(&mut self, delta_s: f32) {
        let LineAdvance::Automatic { delay_seconds } = self.settings.line_advance else { return };
        self.line_reveal.complete_elapsed_s += delta_s.max(0.0);
        if self.line_reveal.complete_elapsed_s >= delay_seconds {
            self.confirm_or_advance();
        }
    }

    /// Press the confirm button of the talk.
    pub fn confirm_or_advance(&mut self) {
        match self.confirm_action() {
            DialogConfirmAction::Wait => {},
            DialogConfirmAction::Reveal => {
                self.reveal_full_line();
                self.reveal_full_options();
            },
            DialogConfirmAction::Close => {
                self.runner_done_pending_close = false;
                self.clear_conversation_presentation();
                self.pending_close = true;
            },
            DialogConfirmAction::Advance => {
                self.reveal_full_line();
                self.current_line_confirmed = true;
                self.pending_advance = true;
            },
            DialogConfirmAction::Select => {
                self.reveal_full_line();
                self.pending_select = Some(self.selected_option.min(self.current_options.len().saturating_sub(1)));
            },
        }
    }
}

impl LineRevealState {
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    fn from_line(line: &str) -> Self {
        // Precompute safe byte ends for each revealed character.
        // Unicode grapheme segmentation would be better long-term,
        // but char boundaries are a safe incremental step for the
        // typewriter effect.
        let mut full_line_byte_ends = Vec::with_capacity(line.chars().count() + 1);
        full_line_byte_ends.push(0);
        for (idx, ch) in line.char_indices() {
            full_line_byte_ends.push(idx + ch.len_utf8());
        }
        Self {
            full_line_byte_ends,
            revealed_chars: 0,
            elapsed_s: 0.0,
            complete_elapsed_s: 0.0,
        }
    }

    fn tick(&mut self, delta_s: f32, line: &str, chars_per_second: f32) {
        if line.is_empty() || self.complete(line) {
            self.revealed_chars = self.full_line_byte_ends.len().saturating_sub(1);
            return;
        }
        self.elapsed_s = (self.elapsed_s + delta_s.max(0.0)).max(0.0);
        // Future extension points:
        // - punctuation pauses
        // - metadata-based speed like `#slow`, `#fast`, `#instant`
        // - optional typing cursor / continue indicator
        self.revealed_chars = TextReveal::Typewriter { chars_per_second }
            .visible_chars(self.full_line_byte_ends.len().saturating_sub(1), self.elapsed_s);
    }

    fn reveal_full_line(&mut self, line: &str) {
        self.elapsed_s = 0.0;
        self.revealed_chars = self.full_line_byte_ends.len().saturating_sub(1);
        if line.is_empty() {
            self.revealed_chars = 0;
        }
    }

    fn revealed_char_count(&self) -> usize {
        self.revealed_chars
    }

    fn complete(&self, line: &str) -> bool {
        line.is_empty() || self.revealed_chars >= self.full_line_byte_ends.len().saturating_sub(1)
    }

    fn visible_line<'a>(&self, line: &'a str) -> &'a str {
        let end = self
            .full_line_byte_ends
            .get(self.revealed_chars)
            .copied()
            .unwrap_or_else(|| line.len());
        &line[..end]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OptionsRevealState {
    visible_count: usize,
    elapsed_s: f32,
}

impl Default for OptionsRevealState {
    fn default() -> Self {
        Self {
            visible_count: 0,
            elapsed_s: 0.0,
        }
    }
}

impl OptionsRevealState {
    fn tick(&mut self, delta_s: f32, total_count: usize, options_per_second: f32) {
        if total_count == 0 || self.complete(total_count) {
            self.visible_count = total_count;
            return;
        }
        self.elapsed_s = (self.elapsed_s + delta_s.max(0.0)).max(0.0);
        let visible = (self.elapsed_s * options_per_second).floor() as usize;
        self.visible_count = visible.min(total_count);
    }

    fn reveal_full(&mut self, total_count: usize) {
        self.visible_count = total_count;
        self.elapsed_s = 0.0;
    }

    fn complete(&self, total_count: usize) -> bool {
        self.visible_count >= total_count
    }
}

#[cfg(test)]
mod closed_state_tests {
    use super::*;
    use crate::context::DialogueContext;

    /// A field leaks only if something reads it before the next writer sets it.
    /// This test pins both writers: close and [`DialogState::start`].
    ///
    /// The exhaustive destructure is the guard: a new field on [`DialogState`]
    /// fails to compile here until someone decides which half it belongs to. Do
    /// not add `..`.
    ///
    /// Each field that survives a close is rewritten by [`DialogState::start`],
    /// the only road back to a visible conversation. Each survivor names its reason.
    #[test]
    fn every_field_is_cleared_by_a_close_or_rewritten_by_the_next_start() {
        let mut state = DialogState::default();
        state.start("guide", "Guide", DialogueContext::scripted(), ambition_input::InputOwner::Primary);
        // Dirty everything a live conversation touches, so a field that survives
        // the close survives visibly rather than because it was never set.
        state.current_speaker = "Someone Else".to_string();
        state.current_line = "a line in flight".to_string();
        state.speech_style = DialogSpeechStyle::Normal;
        state.line_last_before_options = true;
        state.selected_option = 3;
        state.pointer_armed = Some(2);
        state.last_pointer_position = Some(Vec2::new(4.0, 5.0));
        state.pending_select = Some(1);
        state.pending_advance = true;
        state.runner_done_pending_close = true;

        state.close();

        let DialogState {
            settings,
            // —— cleared by `clear_conversation_presentation` ——
            active,
            input_owner,
            conversation_character_id,
            presented_speaker_character_id,
            portrait_clip,
            current_speaker,
            current_line,
            current_line_confirmed,
            line_reveal,
            speech_style,
            line_last_before_options,
            current_options,
            options_reveal,
            #[cfg(feature = "ui")]
            yarn_option_ids,
            selected_option,
            pointer_armed,
            focus,
            last_pointer_position,
            // The close request; the one thing close adds.
            pending_close,
            // —— the seven survivors ——
            npc_name,
            dialogue_id,
            row_press,
            pending_start,
            pending_select,
            pending_advance,
            runner_done_pending_close,
            completion_of_a_replaced_run,
            held,
            in_scene,
        } = &state;

        assert!(!active, "a closed dialogue is not active");
        assert_eq!(*settings, DialogSettings::default());
        assert_eq!(*input_owner, None);
        assert!(conversation_character_id.is_empty());
        assert!(presented_speaker_character_id.is_empty());
        assert!(portrait_clip.is_empty());
        assert!(current_speaker.is_empty());
        assert!(current_line.is_empty());
        assert!(!current_line_confirmed);
        assert_eq!(*line_reveal, LineRevealState::default());
        assert_eq!(*speech_style, DialogSpeechStyle::default());
        assert!(!line_last_before_options);
        assert!(current_options.is_empty());
        assert_eq!(*options_reveal, OptionsRevealState::default());
        #[cfg(feature = "ui")]
        assert!(yarn_option_ids.is_empty());
        assert_eq!(*selected_option, 0);
        assert_eq!(*pointer_armed, None);
        assert_eq!(*focus, MenuFocusState::default());
        assert_eq!(*last_pointer_position, None);

        assert!(pending_close, "the close stashes the request the drain takes");

        // `npc_name` and `dialogue_id` name the conversation that just ended.
        // Nothing renders them while `active` is false, and `start` overwrites
        // both unconditionally -- clearing them here would only cost the
        // diagnostics that read the last conversation's id.
        assert_eq!(npc_name, "Guide");
        assert_eq!(dialogue_id, "guide");
        // Widget-lifetime input state, cleared by `start`. It is a pointer's
        // press bookkeeping, not a fact about a conversation.
        let _ = row_press;
        // A request for the next dialogue. Clearing it here would drop the
        // conversation about to begin, so "reset everything on close" is wrong.
        assert_eq!(
            pending_start.as_ref().map(|p| p.dialogue_id.as_str()),
            Some("guide"),
        );
        // Drained by the dispatch system, which runs `pending_close` LAST in the
        // same pass, so neither can outlive the frame that closed the dialogue.
        assert_eq!(*pending_select, Some(1));
        assert!(pending_advance);
        // The runner-finished latch is the drain's to clear, beside the
        // `runner.stop()` it pairs with.
        assert!(runner_done_pending_close);
        // Set beside a `runner.stop()` that restarts a node, and taken by the
        // `DialogueCompleted` that stop reports; a close does not stop a run
        // for a restart, so it neither sets nor clears it.
        let _ = completion_of_a_replaced_run;
        // Not a fact about the conversation: `dialog_input` derives it from the
        // input claims on every frame, with or without a conversation.
        let _ = (held, in_scene);
    }
}
