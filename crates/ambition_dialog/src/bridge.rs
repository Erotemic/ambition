//! Yarn↔DialogState bridge.
//!
//! Integrates `bevy_yarnspinner` with the sandbox's poll-based [`DialogState`]
//! view model. The persistent `DialogueRunner` is the dialogue authority; the UI
//! and input systems keep reading/writing `DialogState`.
//!
//! Flow:
//! - startup compiles `.yarn` into `YarnProject`;
//! - [`spawn_dialogue_runner`] creates the main runner once the project exists
//!   and registers commands/functions; [`attach_slot_runners`] gives each
//!   [`DialogSlot`] (a conversation beside the main one) a runner of its own,
//!   on the main runner's variable store;
//! - pending `DialogState` requests are drained into runner calls;
//! - runner lifecycle observers write speaker, line, options, markup cues, and
//!   completion state back into `DialogState`.
//!
//! The bridge auto-continues only on explicit `lastline` markers, so authored
//! options can appear immediately while normal lines still wait for confirmation.

use bevy::prelude::*;
use bevy_yarnspinner::events::*;
use bevy_yarnspinner::prelude::*;

use crate::bindings::{YarnContentBindings, YarnPresentationCue, YarnStateMirror};
use crate::content::DialogChoice;
use crate::context::{DialogueContext, DialogueNodeIndex};
use crate::runtime::{DialogSpeechStyle, DialogState};
use crate::slots::{DialogSlot, SpeakingRunner};
use ambition_sfx::{SfxMessage, SfxWriter};

mod runner_identity;
use runner_identity::{attribute_vocabulary, ConversationStorage};

/// Bevy resource: entity id of the main `DialogueRunner`, the one that presents
/// through the [`DialogState`] resource. Each [`DialogSlot`] has its own.
#[derive(Resource, Debug, Clone, Copy)]
pub struct DialogueRunnerEntity(pub Entity);

/// The presentation state a runner's events write to: the main runner's is the
/// resource, a slot runner's is its [`DialogSlot`].
#[derive(bevy::ecs::system::SystemParam)]
struct RunnerDialogs<'w, 's> {
    main_runner: Option<Res<'w, DialogueRunnerEntity>>,
    main: ResMut<'w, DialogState>,
    slots: Query<'w, 's, &'static mut DialogSlot>,
}

impl RunnerDialogs<'_, '_> {
    fn of(&mut self, runner: Entity) -> Option<Mut<'_, DialogState>> {
        if self.main_runner.as_deref().is_some_and(|main| main.0 == runner) {
            return Some(self.main.reborrow());
        }
        self.slots.get_mut(runner).ok().map(|slot| slot.map_unchanged(|slot| &mut slot.0))
    }

    /// The state of the runner whose command is running, or the main one's
    /// when no runner names itself (a command run by hand).
    fn speaking(&mut self, speaking: &SpeakingRunner) -> Option<Mut<'_, DialogState>> {
        match speaking.0 {
            Some(runner) => self.of(runner),
            None => Some(self.main.reborrow()),
        }
    }
}

pub struct YarnBridgePlugin;

impl Plugin for YarnBridgePlugin {
    fn build(&self, app: &mut App) {
        // `resource_added` fires only on the insert frame, and this system has no
        // order against `compile_loaded_yarn_files`. So it runs on each frame the
        // project exists and no runner does: once, unless a runner is never made.
        // The compiled project's node names, published for the SIMULATION to
        // ask "did content author a self branch?" without a Yarn dependency.
        app.init_resource::<DialogueNodeIndex>();
        app.add_systems(
            Update,
            spawn_dialogue_runner.before(dispatch_pending_dialog_requests)
                .in_set(crate::DialogFrameSet::Narrative).run_if(
                resource_exists::<YarnProject>.and_then(not(resource_exists::<DialogueRunnerEntity>)),
            ),
        );
        // Only with a request to hand over. It takes `DialogState` mutably, so
        // a run with none still marked the state changed, and the dialogue's
        // view and box were rebuilt each frame.
        app.add_systems(
            Update,
            dispatch_pending_dialog_requests.in_set(crate::DialogFrameSet::Narrative)
                .before(YarnSpinnerSystemSet).run_if(|state: Option<Res<DialogState>>| {
                state.is_some_and(|state| state.has_pending_request())
            }),
        );
        app.add_systems(
            Update,
            (attach_slot_runners, dispatch_slot_requests)
                .chain()
                .after(spawn_dialogue_runner)
                .in_set(crate::DialogFrameSet::Narrative)
                .before(YarnSpinnerSystemSet)
                .run_if(resource_exists::<DialogueRunnerEntity>)
                .run_if(|slots: Query<&DialogSlot>| !slots.is_empty()),
        );
        app.configure_sets(Update, YarnSpinnerSystemSet.in_set(crate::DialogFrameSet::Narrative));
        app.add_observer(on_present_line);
        app.add_observer(on_present_options);
        app.add_observer(on_dialogue_completed);
    }
}

/// Spawn the singleton `DialogueRunner` once `YarnProject` is
/// available. Runs every registered [`YarnContentBindings`] installer
/// before spawning so authored content can use the full vocabulary on
/// the first node entered.
///
/// One-shot: its run condition holds only while no `DialogueRunnerEntity`
/// exists, and the runner's insert ends it.
fn spawn_dialogue_runner(
    mut commands: Commands,
    project: Res<YarnProject>,
    mirror: Res<YarnStateMirror>,
    content_bindings: Res<YarnContentBindings>,
    mut node_index: ResMut<DialogueNodeIndex>,
) {
    let entity = commands.spawn_empty().id();
    let runner = build_runner(&mut commands, &project, &mirror, &content_bindings, entity,
        ConversationStorage::main());
    // Publish the compiled node set. The interact dispatcher reads it to decide
    // whether a self-conversation has a branch to enter — before it opens a
    // dialogue box, not after.
    node_index.populate(runner.inner().node_names().map(str::to_owned));
    commands.entity(entity).insert(runner);
    commands.insert_resource(DialogueRunnerEntity(entity));
    info!(
        target: "crate::bridge",
        "spawned DialogueRunner entity {entity:?}",
    );
}

/// End the main runner, and with it the variables of its conversations.
///
/// They are not saved, so they are a session's: a New Game in the same process
/// must not count the last one's. [`spawn_dialogue_runner`] makes the next
/// runner, with an empty store. The host runs this when a session retires.
pub fn retire_dialogue_runner(mut commands: Commands, runner: Option<Res<DialogueRunnerEntity>>) {
    if let Some(runner) = runner {
        commands.entity(runner.0).try_despawn();
        commands.remove_resource::<DialogueRunnerEntity>();
    }
}

/// A runner for `entity` with the whole vocabulary, each command and function
/// naming `entity` as the [`SpeakingRunner`] while it runs.
fn build_runner(
    commands: &mut Commands,
    project: &YarnProject,
    mirror: &YarnStateMirror,
    content_bindings: &YarnContentBindings,
    entity: Entity,
    storage: ConversationStorage,
) -> DialogueRunner {
    let mut runner = project
        .build_dialogue_runner(commands)
        .with_variable_storage(Box::new(storage))
        .build();
    // Register the presentation-neutral dialogue vocabulary owned by this
    // reusable runtime before the host adds game-specific commands/functions.
    register_presentation_commands(commands, &mut runner);
    for install in &content_bindings.installers {
        install(commands, &mut runner, mirror);
    }
    attribute_vocabulary(&mut runner, entity);
    runner
}

/// Give each [`DialogSlot`] a runner of its own, on the main runner's variable
/// store: a `<<set>>` in one conversation is read in every other.
fn attach_slot_runners(
    mut commands: Commands,
    project: Option<Res<YarnProject>>,
    mirror: Res<YarnStateMirror>,
    content_bindings: Res<YarnContentBindings>,
    main: Res<DialogueRunnerEntity>,
    runners: Query<&DialogueRunner>,
    slots: Query<Entity, (With<DialogSlot>, Without<DialogueRunner>)>,
) {
    let Some(project) = project else {
        return;
    };
    let Some(shared) = runners.get(main.0).ok().and_then(|runner| ConversationStorage::shared_of(runner.variable_storage())) else {
        return;
    };
    for entity in &slots {
        let runner = build_runner(&mut commands, &project, &mirror, &content_bindings, entity,
            ConversationStorage::beside(shared.clone_shallow()));
        commands.entity(entity).insert(runner);
    }
}

/// The running script selected a character for its next line.
#[derive(Event)]
pub struct SpeakerSelected(pub String);

/// `<<present_speaker "character_id">>` — select the stable character id used
/// for portrait presentation. An empty id returns to the conversation endpoint.
fn cmd_present_speaker(In(character_id): In<String>, mut commands: Commands, speaking: Res<SpeakingRunner>, mut dialogs: RunnerDialogs) {
    if let Some(mut state) = dialogs.speaking(&speaking) {
        commands.trigger(SpeakerSelected(character_id.clone()));
        state.set_presented_speaker_character_id(character_id);
    }
}

/// `<<portrait_clip "clip">>` — select a named clip from the current speaker's
/// portrait manifest. `default` clears the override and uses the catalog default.
fn cmd_portrait_clip(In(clip): In<String>, speaking: Res<SpeakingRunner>, mut dialogs: RunnerDialogs) {
    if let Some(mut state) = dialogs.speaking(&speaking) {
        state.set_portrait_clip(clip);
    }
}

fn register_presentation_commands(commands: &mut Commands, runner: &mut DialogueRunner) {
    let present_speaker = commands.register_system(cmd_present_speaker);
    let portrait_clip = commands.register_system(cmd_portrait_clip);
    let yarn_commands = runner.commands_mut();
    yarn_commands.add_command("present_speaker", present_speaker);
    yarn_commands.add_command("portrait_clip", portrait_clip);
}

/// Drain `DialogState.pending_*` fields each frame, translate them
/// into runner calls. It writes nothing to the save; see the visit-count
/// note inside.
///
/// Order matters: `pending_start` is processed before
/// `pending_select` / `pending_advance` so a "start + immediate
/// advance" combo in the same frame works. `pending_close` always
/// runs last so the runner can stop mid-conversation.
fn dispatch_pending_dialog_requests(
    mut history: ResMut<crate::RecentDialogue>,
    mut state: ResMut<DialogState>,
    runner_e: Option<Res<DialogueRunnerEntity>>,
    mut runner_q: Query<&mut DialogueRunner>,
) {
    // Early-return + visible diagnostic if the runner hasn't
    // spawned yet. Without this, dialog.start() requests pile up
    // on `pending_start` forever and the UI shows the empty
    // "Continue" fallback because no PresentLine ever fires.
    let Some(runner_e) = runner_e else {
        if state.pending_start.is_some() || state.pending_close {
            warn!(
                target: "crate::bridge",
                "dispatch_pending_dialog_requests: DialogueRunner not spawned yet; \
                 pending request will be retried next frame",
            );
        }
        return;
    };
    let Ok(mut runner) = runner_q.get_mut(runner_e.0) else {
        warn!(
            target: "crate::bridge",
            "dispatch_pending_dialog_requests: DialogueRunnerEntity points at {:?} \
             but no DialogueRunner component there",
            runner_e.0,
        );
        return;
    };
    if state.has_pending_request() {
        dispatch(&mut state, &mut runner, &mut history);
    }
}

/// Each slot's requests, to its own runner.
fn dispatch_slot_requests(mut history: ResMut<crate::RecentDialogue>, mut slots: Query<(&mut DialogSlot, &mut DialogueRunner)>) {
    for (mut slot, mut runner) in &mut slots {
        if slot.0.has_pending_request() {
            dispatch(&mut slot.0, &mut runner, &mut history);
        }
    }
}

/// Hand one conversation's pending requests to its runner.
fn dispatch(state: &mut DialogState, runner: &mut DialogueRunner, history: &mut crate::RecentDialogue) {
    // start_node
    if let Some(pending) = state.pending_start.take() {
        let dialogue_id = pending.dialogue_id;
        // WHO is talking to WHOM, published before the node begins so content's
        // very first `<<if $speaker_is_self>>` reads a live value.
        publish_dialogue_context(runner, &pending.context);
        // Do not count the visit here. This system is outside rollback, so a rewind
        // would lose the increment. The visit is counted by
        // `ambition_platformer2d_session::durable_horizon::count_the_dialogue_visit_when_a_conversation_opens`,
        // on the tick `ActiveConversation` says the conversation opened.
        if !runner.node_exists(&dialogue_id) {
            warn!(
                target: "crate::bridge",
                "start({dialogue_id:?}): Yarn node not found. Add it to a \
                 file in assets/dialogue/sandbox/*.yarn with a matching title header",
            );
            // Flip everything back so the game doesn't freeze in
            // Dialogue mode. The caller (`interact_*`) set its session
            // mode synchronously; clearing `active` lets the host map
            // back out of it.
            state.active = false;
            state.reset_presentation_identity();
            return;
        }
        // A redirected conversation starts its new node while the old one
        // still runs (a line on screen, a `<<wait>>`), and Yarn refuses to
        // start a running runner: stop it first. A `<<wait>>` it was in
        // still holds the new node until it ends.
        if runner.is_running() {
            runner.stop();
            state.completion_of_a_replaced_run = true;
        }
        if let Err(e) = runner.try_start_node(&dialogue_id) {
            warn!(
                target: "crate::bridge",
                "try_start_node({dialogue_id:?}) failed: {e}",
            );
            state.active = false;
            state.reset_presentation_identity();
            return;
        }
        // Reset the accumulator for the new conversation.
        state.current_line.clear();
        state.current_speaker.clear();
        state.line_reveal = crate::runtime::LineRevealState::default();
        state.line_last_before_options = false;
        state.options_reveal = crate::runtime::OptionsRevealState::default();
        info!(
            target: "crate::bridge",
            "start_node({dialogue_id}) — runner advancing next tick",
        );
    }

    // select_option (use snapshot of yarn_option_ids before taking)
    if let Some(idx) = state.pending_select.take() {
        let option_id = state.yarn_option_ids.get(idx).copied();
        if let Some(option_id) = option_id {
            if let Err(e) = runner.select_option(option_id) {
                warn!(
                    target: "crate::bridge",
                    "select_option({option_id:?}) failed: {e}",
                );
            } else if let Some(choice) = state.current_options.get(idx).filter(|choice| !choice.label.starts_with('‹')) {
                history.spoken(state.input_owner(), "You", &choice.label);
            }
            // Reset the body + option accumulator for the next beat.
            state.current_line.clear();
            state.current_speaker.clear();
            state.line_reveal = crate::runtime::LineRevealState::default();
            state.line_last_before_options = false;
            state.options_reveal = crate::runtime::OptionsRevealState::default();
            state.current_options.clear();
            state.yarn_option_ids.clear();
            state.selected_option = 0;
        }
    }

    // continue (manual advance on a no-option line). Note:
    // `runner_done_pending_close` takes precedence — if the runner
    // already finished, don't try to continue it.
    if std::mem::take(&mut state.pending_advance) {
        if !state.runner_done_pending_close && runner.is_running() {
            runner.continue_in_next_update();
        }
    }

    // stop / close
    if std::mem::take(&mut state.pending_close) {
        if runner.is_running() {
            runner.stop();
        }
        // The one description of a closed dialogue lives on `DialogState`.
        state.clear_conversation_presentation();
        state.runner_done_pending_close = false;
    }
}

/// Write the conversation's identity context into the runner's variable storage.
/// This is the only place the engine writes a Yarn `$variable`. Everything else
/// that content reads is a library function over the state mirror.
/// is a library FUNCTION over the state mirror.
fn publish_dialogue_context(runner: &mut DialogueRunner, context: &DialogueContext) {
    let storage = runner.variable_storage_mut();
    let vars: [(&str, YarnValue); 3] = [
        ("$speaker_id", YarnValue::String(context.speaker_id.clone())),
        (
            "$listener_id",
            YarnValue::String(context.listener_id.clone()),
        ),
        (
            "$speaker_is_self",
            YarnValue::Boolean(context.speaker_is_self),
        ),
    ];
    for (name, value) in vars {
        if let Err(e) = storage.set(name.to_string(), value) {
            warn!(
                target: "crate::bridge",
                "could not publish {name} into Yarn variable storage: {e}",
            );
        }
    }
}

fn on_present_line(
    event: On<PresentLine>,
    mut history: ResMut<crate::RecentDialogue>,
    mut dialogs: RunnerDialogs,
    mut cue: ResMut<YarnPresentationCue>,
    mut sfx: SfxWriter,
) {
    let Some(mut state) = dialogs.of(event.entity) else {
        return;
    };
    // PresentLine is now the hand-off point for the typewriter
    // reveal. Store the raw line text here; the UI reads the
    // visible substring from DialogState each frame.
    let new_speaker = event.line.character_name().unwrap_or("").to_string();
    let new_text = event.line.text_without_character_name();
    history.spoken(state.input_owner(), &new_speaker, &new_text);
    state.current_speaker = new_speaker;
    state.start_revealing_line(new_text);
    state.set_line_last_before_options(event.line.is_last_line_before_options());
    // Drop stale options from the previous beat. The new beat's
    // options arrive via `PresentOptions`.
    state.current_options.clear();
    state.options_reveal = crate::runtime::OptionsRevealState::default();
    state.yarn_option_ids.clear();
    state.selected_option = 0;
    // Markup cue capture for [shout] / [whisper] hooks. Shout wins for
    // typewriter tone if both attributes are present; the one-shot markup
    // accents still play for every authored attribute.
    let mut saw_shout = false;
    let mut saw_whisper = false;
    for attr in &event.line.attributes {
        match attr.name.as_str() {
            "shout" => {
                cue.shout = true;
                saw_shout = true;
                sfx.write(SfxMessage::Play {
                    id: ambition_sfx::ids::DIALOGUE_MARKUP_SHOUT,
                    emitter: ambition_sfx::SfxEmitter::Global,
                });
            }
            "whisper" => {
                cue.whisper = true;
                saw_whisper = true;
                sfx.write(SfxMessage::Play {
                    id: ambition_sfx::ids::DIALOGUE_MARKUP_WHISPER,
                    emitter: ambition_sfx::SfxEmitter::Global,
                });
            }
            _ => {}
        }
    }
    state.set_speech_style(DialogSpeechStyle::from_markup(saw_shout, saw_whisper));
}

fn on_present_options(event: On<PresentOptions>, mut dialogs: RunnerDialogs) {
    let Some(mut state) = dialogs.of(event.entity) else {
        return;
    };
    // Stop auto-advancing — the runner is waiting for the player
    // to pick an option.
    state.pending_advance = false;
    state.current_options.clear();
    state.yarn_option_ids.clear();
    for option in event.options.iter().filter(|option| option.is_available) {
        state.current_options.push(DialogChoice {
            label: option.line.text_without_character_name(),
            // RON-era `next_node` / `close_after` are no longer
            // consulted by the runtime — Yarn's `select_option(id)`
            // dispatches via the parallel `yarn_option_ids` vec.
            next_node: None,
            note: None,
            close_after: false,
            route: crate::content::tagged_route(&option.line.metadata),
        });
        state.yarn_option_ids.push(option.id);
    }
    if state.current_options.is_empty() {
        // Yarn waits for a selection. Release the hold if no answer is possible.
        warn!(target: "crate::bridge", "No available choice in dialogue {:?}. Add a fallback option.", state.dialogue_id());
        state.close();
        return;
    }
    state.options_reveal = crate::runtime::OptionsRevealState::default();
    if state.settings().choice_reveal == crate::ChoiceReveal::Immediate {
        state.reveal_full_options();
    }
    state.selected_option = 0;
}

fn on_dialogue_completed(event: On<DialogueCompleted>, mut dialogs: RunnerDialogs) {
    let Some(mut state) = dialogs.of(event.entity) else {
        return;
    };
    if std::mem::take(&mut state.completion_of_a_replaced_run) {
        return;
    }
    state.pending_advance = false;
    if !state.current_line.is_empty() && !state.current_line_confirmed {
        // Keep final text until it receives its own confirm.
        state.runner_done_pending_close = true;
        return;
    }
    state.clear_conversation_presentation();
}

#[cfg(test)]
mod tests;
