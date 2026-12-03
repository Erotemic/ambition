//! `DialogView` — the dialogue overlay's per-frame read-model (recon C3).
//!
//! This row snapshots presentation-neutral dialogue facts (visibility, dialogue id, stable speaker
//! identity, portrait clip, speaker / conversation labels, body, options, and selection), rebuilt
//! after the narrative frame work and before dialogue presentation. Presentation
//! consumes the snapshot.
//!
//! It is the one dialogue surface: a playing cutscene's line is published here
//! too, when no conversation is shown, so every line is drawn by the same box
//! with the same controls.

#[cfg(feature = "simulation")]
use ambition_characters::prepared::PreparedCharacterRegistry;
use ambition_dialog::DialogState;
#[cfg(feature = "simulation")]
use bevy::prelude::DetectChangesMut;
use bevy::prelude::{Commands, Component, DetectChanges, Entity, Query, Ref, Res, ResMut, Resource};

/// The controls a dialogue box names, for the seat that answers it, in the
/// vocabulary of that seat's current device ("F" on a keyboard preset, "A" on
/// an Xbox pad, "Cross" on a DualShock). Empty when there is no control to
/// name (touch, or no bindings): the box names the action instead.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogControls {
    /// Advances the line or takes the selected choice (`MenuSelect`).
    pub confirm: Option<ambition_input::NamedControl>,
    /// Closes a conversation; held, skips a cutscene (`MenuBack`).
    pub back: Option<ambition_input::NamedControl>,
    /// The line is a cutscene's: back held skips the cutscene, and a tap does
    /// not close it.
    pub hold_to_skip: bool,
}

impl DialogControls {
    /// The controls of the seat `owner` names.
    pub fn of(
        owner: Option<ambition_input::InputOwner>,
        bindings: Option<&ambition_input::SeatBindings>,
        devices: Option<&ambition_input::SeatActiveDevices>,
        hold_to_skip: bool,
    ) -> Self {
        let (Some(owner), Some(bindings)) = (owner, bindings) else {
            return Self::default();
        };
        let slot = match owner {
            ambition_input::InputOwner::Participant(participant) => participant.0,
            ambition_input::InputOwner::Primary | ambition_input::InputOwner::AllParticipants => {
                ambition_input::ParticipantId::PRIMARY.0
            }
        };
        let device = devices.map_or_else(Default::default, |devices| devices.for_seat(slot));
        // On touch the on-screen buttons are their own glyphs; the box names
        // the actions instead.
        if device == ambition_input::ActiveDevice::Touch {
            return Self { hold_to_skip, ..Self::default() };
        }
        let seat = bindings.for_profile(slot, ambition_input::InputProfile::SessionUi);
        Self { confirm: seat.named_for(&ambition_input::InputAction::MenuSelect, device), back: seat.named_for(&ambition_input::InputAction::MenuBack, device), hold_to_skip }
    }
}

/// Per-frame snapshot of the dialogue overlay's facts. Empty/inactive when no
/// dialogue is running.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct DialogView {
    /// The next confirm's effect, resolved by the dialogue runtime.
    pub confirm_action: ambition_dialog::DialogConfirmAction,
    /// Whether Back can close this conversation early.
    pub can_close: bool,
    /// The participant whose controls can advance this dialogue.
    pub input_owner: Option<ambition_input::InputOwner>,
    /// The simulation conversation from which this surface was built.
    pub instance: Option<ambition_conversation::ConversationInstanceId>,
    /// Whether a dialogue presenter should be visible at all: a conversation
    /// runs and no surface above it holds it (`DialogState::held`). A held
    /// conversation comes back from the same state when the surface closes.
    pub active: bool,
    /// Stable authored dialogue / Yarn node id. Presentation may use this to
    /// select game-owned framing, portraits, or other visual policy.
    pub dialogue_id: String,
    /// Stable character id whose portrait represents the current line. Empty
    /// only when the conversation has no identified endpoint and authored
    /// dialogue has not selected one explicitly.
    pub speaker_character_id: String,
    /// Optional named portrait clip requested by authored dialogue. Empty means
    /// the selected character's catalog default clip.
    pub portrait_clip: String,
    /// Human-facing speaker label for the current line. This is intentionally
    /// raw data rather than a renderer-formatted title.
    pub speaker_label: String,
    /// Human-facing label of the conversation endpoint that opened the
    /// dialogue. It may differ from `speaker_label` when Yarn changes speaker.
    pub conversation_label: String,
    /// The current (typewriter-revealed) body text.
    pub body: String,
    /// The currently REVEALED option labels, in presentation order. Empty for
    /// a non-branching line.
    pub option_labels: Vec<String>,
    /// Index of the selected option (into `option_labels`).
    pub selected_option: usize,
    /// The controls the box names for its seat.
    pub controls: DialogControls,
}

#[cfg(feature = "simulation")]
impl DialogView {
    pub fn controls_seat(&self, seat: ambition_characters::control::PlayerSlot) -> bool {
        self.input_owner.is_some_and(|owner| owner.accepts(
            ambition_platformer2d_actor::participant_seat::participant_of(seat),
        ))
    }
}

/// Rebuild [`DialogView`] from the live [`DialogState`]. Change-gated: an idle
/// frame (no dialogue mutation) does no string work; during an active dialogue
/// the state mutates every reveal tick anyway, which is exactly when the
/// overlay needs fresh text.
///
/// `Option`: a composition without the dialogue capability (`Capability::Dialogue`)
/// has no `DialogState`, and the view stays at its idle default.
pub fn rebuild_dialog_view(
    #[cfg(feature = "simulation")]
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    dialogue: Option<Res<DialogState>>,
    #[cfg(feature = "simulation")]
    cast: Option<Res<PreparedCharacterRegistry>>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    // A cutscene's line, and the seat that answers it: the lowest seat in the
    // cutscene's room (`ActiveCutscene::answering_seat`, which the cutscene
    // tick reads too).
    #[cfg(feature = "simulation")]
    (cutscene, drivers, rooms): (
        Option<Res<ambition_cutscene::ActiveCutscene>>,
        Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    ),
    // What the box names for confirm and back.
    (bindings, devices): (
        Option<Res<ambition_input::SeatBindings>>,
        Option<Res<ambition_input::SeatActiveDevices>>,
    ),
    mut view: ResMut<DialogView>,
) {
    #[cfg(feature = "simulation")]
    let conversation_shown = dialogue.as_deref().is_some_and(|dialogue| dialogue.active() && !dialogue.held());
    // The first playing cutscene with a line; the others draw in boxes of
    // their own (`rebuild_cutscene_line_views`).
    #[cfg(feature = "simulation")]
    let line = cutscene
        .as_deref()
        .filter(|_| !conversation_shown)
        .and_then(|cutscene| cutscene.iter().find(|playing| playing.line().is_some()));
    #[cfg(feature = "simulation")]
    if let Some(playing) = line {
        // Written only when it differs: the cutscene republishes its
        // presentation each tick, and a write here rebuilds the box.
        view.set_if_neq(cutscene_line_view(
            playing, &settings, &drivers, &rooms, bindings.as_deref(), devices.as_deref(), cast.as_deref(),
        ));
        return;
    }
    // A cutscene line that ended leaves no conversation behind it.
    if view.controls.hold_to_skip {
        *view = DialogView::default();
    }
    match dialogue {
        Some(dialogue) => {
            let changed = dialogue.is_changed();
            mirror_conversation(&dialogue, changed, conversation.as_deref(), conversation.as_ref().is_some_and(|c| c.is_changed()), &mut view);
        }
        None => {
            if view.active || view.input_owner.is_some() || view.instance.is_some() {
                *view = DialogView::default();
            }
        }
    }
    let controls = DialogControls::of(view.input_owner, bindings.as_deref(), devices.as_deref(), false);
    if view.controls != controls {
        view.controls = controls;
    }
}

/// The box of a playing cutscene's line, answered by the seat that answers the
/// cutscene: the lowest seat in its room (`PlayingCutscene::answering_seat`,
/// which the cutscene tick reads too).
#[cfg(feature = "simulation")]
fn cutscene_line_view(
    playing: &ambition_cutscene::PlayingCutscene,
    settings: &ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    drivers: &Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bindings: Option<&ambition_input::SeatBindings>,
    devices: Option<&ambition_input::SeatActiveDevices>,
    cast: Option<&PreparedCharacterRegistry>,
) -> DialogView {
    let (speaker, text) = playing.line().unwrap_or_default();
    let character_id = &playing.presentation.speaker_character_id;
    let speaker = if speaker.is_empty() {
        cast.and_then(|cast| cast.get(character_id))
            .map_or("", |character| character.display_name.as_str())
    } else {
        speaker
    };
    let policy = settings.in_live_room(playing.room.map(
        ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal,
    )).copied().unwrap_or_default();
    let elapsed = playing.runtime.elapsed;
    let seat = playing.answering_seat(
        drivers.iter().map(|(driver, body)| (driver.0, rooms.of(body).map(|at| at.ordinal()))),
        ambition_characters::control::PlayerSlot::PRIMARY,
    );
    let owner = Some(ambition_input::InputOwner::Participant(
        ambition_platformer2d_actor::participant_seat::participant_of(seat),
    ));
    DialogView {
        confirm_action: policy.reveal_confirm_action(elapsed >= policy.text_reveal.duration(text))
            .unwrap_or(ambition_dialog::DialogConfirmAction::Advance),
        can_close: false,
        input_owner: owner,
        instance: None,
        active: true,
        dialogue_id: playing.script_id().to_owned(),
        speaker_character_id: playing.presentation.speaker_character_id.clone(),
        portrait_clip: String::new(),
        speaker_label: speaker.to_owned(),
        conversation_label: speaker.to_owned(),
        body: policy.text_reveal.visible_text(text, elapsed).to_owned(),
        option_labels: Vec::new(),
        selected_option: 0,
        controls: DialogControls::of(owner, bindings, devices, true),
    }
}

/// The box of a room's cutscene line that the main [`DialogView`] does not
/// show (SIMULATION-ISLANDS N4): one entity per such cutscene, by its room,
/// with its [`SlotDialogView`]. A presenter draws it as it draws a slot's.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutsceneLineView(pub Option<u32>);

/// Keep one [`CutsceneLineView`] for each playing cutscene with a line that
/// the main view does not show, and none for any other.
#[cfg(feature = "simulation")]
pub fn rebuild_cutscene_line_views(
    mut commands: Commands,
    settings: ambition_platformer2d_world::governing_rules::RulesOf<ambition_dialog::DialogSettings>,
    dialogue: Option<Res<DialogState>>,
    cast: Option<Res<PreparedCharacterRegistry>>,
    (cutscene, drivers, rooms): (
        Option<Res<ambition_cutscene::ActiveCutscene>>,
        Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    ),
    (bindings, devices): (
        Option<Res<ambition_input::SeatBindings>>,
        Option<Res<ambition_input::SeatActiveDevices>>,
    ),
    mut views: Query<(Entity, &CutsceneLineView, &mut SlotDialogView)>,
) {
    let mut lines: Vec<&ambition_cutscene::PlayingCutscene> =
        cutscene.as_deref().into_iter().flat_map(|cutscene| cutscene.iter()).filter(|playing| playing.line().is_some()).collect();
    // The main view shows the first, unless a conversation holds it.
    let conversation_shown = dialogue.as_deref().is_some_and(|dialogue| dialogue.active() && !dialogue.held());
    if !conversation_shown && !lines.is_empty() {
        lines.remove(0);
    }
    for (entity, line, mut view) in &mut views {
        match lines.iter().position(|playing| playing.room == line.0) {
            Some(at) => {
                let playing = lines.remove(at);
                view.set_if_neq(SlotDialogView(cutscene_line_view(
                    playing, &settings, &drivers, &rooms, bindings.as_deref(), devices.as_deref(), cast.as_deref(),
                )));
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for playing in lines {
        commands.spawn((
            CutsceneLineView(playing.room),
            SlotDialogView(cutscene_line_view(
                playing, &settings, &drivers, &rooms, bindings.as_deref(), devices.as_deref(), cast.as_deref(),
            )),
            bevy::prelude::Name::new("Cutscene Line View"),
        ));
    }
}

/// The view of a conversation beside the main one: its
/// [`ambition_dialog::DialogSlot`] mirrored the way [`DialogView`] mirrors the
/// main [`DialogState`] (SIMULATION-ISLANDS N3). A presenter draws one box per
/// view, each over its own seat's view.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct SlotDialogView(pub DialogView);

/// Rebuild each slot's [`SlotDialogView`], change-gated as [`rebuild_dialog_view`].
pub fn rebuild_slot_dialog_views(
    mut commands: Commands,
    slots: Query<(Entity, Ref<ambition_dialog::DialogSlot>, Option<&mut SlotDialogView>)>,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    (bindings, devices): (
        Option<Res<ambition_input::SeatBindings>>,
        Option<Res<ambition_input::SeatActiveDevices>>,
    ),
) {
    let conversation_changed = conversation.as_ref().is_some_and(|c| c.is_changed());
    for (entity, slot, view) in slots {
        let Some(view) = view else {
            let mut fresh = DialogView::default();
            mirror_into(&slot.0, conversation.as_deref(), &mut fresh);
            fresh.controls = DialogControls::of(fresh.input_owner, bindings.as_deref(), devices.as_deref(), false);
            commands.entity(entity).insert(SlotDialogView(fresh));
            continue;
        };
        let mut view = view.map_unchanged(|view| &mut view.0);
        mirror_conversation(&slot.0, slot.is_changed(), conversation.as_deref(), conversation_changed, &mut view);
        let controls = DialogControls::of(view.input_owner, bindings.as_deref(), devices.as_deref(), false);
        if view.controls != controls {
            view.controls = controls;
        }
    }
}

/// Mirror the live conversation into the view, change-gated.
fn mirror_conversation(
    dialogue: &DialogState,
    dialogue_changed: bool,
    conversation: Option<&ambition_conversation::ActiveConversation>,
    conversation_changed: bool,
    view: &mut impl std::ops::DerefMut<Target = DialogView>,
) {
    // Nothing to mirror while the state is unchanged and the view already
    // agrees it is open or closed. An open dialogue that waits for the player
    // writes nothing, so its box is not rebuilt each tick.
    let shown = dialogue.active() && !dialogue.held();
    if !dialogue_changed && view.active == shown && !conversation_changed {
        return;
    }
    mirror_into(dialogue, conversation, &mut **view);
}

/// Write `dialogue` into `view`.
fn mirror_into(
    dialogue: &DialogState,
    conversation: Option<&ambition_conversation::ActiveConversation>,
    view: &mut DialogView,
) {
    let shown = dialogue.active() && !dialogue.held();
    // ⭐⭐ ONE DESTRUCTURE, NO `..`, COVERING BOTH BRANCHES. Every field of the
    // view was written by hand TWICE here — once to blank it when the dialogue
    // ends, once to refill it while one runs — so a TENTH field would have been
    // missed by both lists and leaked its previous dialogue's value into the
    // next. This row is what the overlay DRAWS, so that leak is a visible wrong
    // portrait or a stale line, not an internal inconsistency.
    //
    // ⇒ Adding a field is now `E0027` right here, and the author is asked the two
    // questions the two branches ask: what is this when idle, and where does it
    // come from when active?
    //
    // ⚠ BINDINGS, NOT A STRUCT LITERAL, and deliberately. `*view = DialogView
    // { .. }` would also be exhaustive (E0063) and would throw away every String
    // buffer on a row that rebuilds on EVERY REVEAL TICK of an active dialogue —
    // the allocation this function's change-gate exists to avoid.
    let DialogView {
        confirm_action,
        can_close,
        input_owner,
        instance,
        active,
        dialogue_id,
        speaker_character_id,
        portrait_clip,
        speaker_label,
        conversation_label,
        body,
        option_labels,
        selected_option,
        // Written by the caller, from the seat this writes.
        controls: _,
    } = view;

    *active = shown;
    *confirm_action = dialogue.confirm_action();
    *can_close = dialogue.settings().close_on_back;
    *input_owner = dialogue.input_owner();
    // The box's conversation: the one its input owner drives.
    let next_instance = conversation
        .zip(dialogue.input_owner())
        .and_then(|(conversation, owner)| conversation.of_owner(owner))
        .map(|live| &live.instance);
    if instance.as_ref() != next_instance {
        *instance = next_instance.cloned();
    }
    if !*active {
        *confirm_action = Default::default();
        *can_close = false;
        *input_owner = None;
        *instance = None;
        dialogue_id.clear();
        speaker_character_id.clear();
        portrait_clip.clear();
        speaker_label.clear();
        conversation_label.clear();
        body.clear();
        option_labels.clear();
        *selected_option = 0;
        return;
    }
    dialogue_id.clear();
    dialogue_id.push_str(dialogue.dialogue_id());
    speaker_character_id.clear();
    speaker_character_id.push_str(dialogue.speaker_character_id());
    portrait_clip.clear();
    portrait_clip.push_str(dialogue.portrait_clip());
    speaker_label.clear();
    speaker_label.push_str(dialogue.speaker_label());
    conversation_label.clear();
    conversation_label.push_str(dialogue.conversation_label());
    *body = dialogue.body();
    option_labels.clear();
    option_labels.extend(dialogue.options().iter().map(|o| o.label.clone()));
    *selected_option = dialogue.selected_option();
}

#[cfg(all(test, feature = "simulation"))]
mod tests {
    use super::*;
    use bevy::prelude::*;

    /// The view mirrors an active dialogue's facts and clears when it ends —
    /// the overlay reads THIS row, never the live `DialogState`.
    #[test]
    fn dialog_view_mirrors_state_and_clears_on_close() {
        let mut app = App::new();
        app.init_resource::<DialogState>();
        app.init_resource::<DialogView>();
        app.add_systems(Update, rebuild_dialog_view);

        // Pre-poison the view so the first rebuild must overwrite it.
        {
            let mut view = app.world_mut().resource_mut::<DialogView>();
            view.body = "stale".to_string();
            view.selected_option = 7;
        }
        app.world_mut().resource_mut::<DialogState>().start(
            "intro_greeting",
            "Robo",
            ambition_dialog::DialogueContext::between("player", "npc_robo"),
            ambition_input::InputOwner::Primary,
        );
        app.world_mut()
            .resource_mut::<DialogState>()
            .set_portrait_clip("speaking");
        app.update();
        let view = app.world().resource::<DialogView>();
        assert!(view.active);
        assert_eq!(view.dialogue_id, "intro_greeting");
        assert_eq!(view.speaker_character_id, "npc_robo");
        assert_eq!(view.portrait_clip, "speaking");
        assert_eq!(view.speaker_label, "Robo");
        assert_eq!(view.conversation_label, "Robo");
        assert_eq!(view.selected_option, 0);

        app.world_mut().resource_mut::<DialogState>().close();
        app.update();
        let view = app.world().resource::<DialogView>();
        assert!(!view.active);
        assert!(view.body.is_empty());
        assert!(view.dialogue_id.is_empty());
        assert!(view.speaker_character_id.is_empty());
        assert!(view.portrait_clip.is_empty());
        assert!(view.speaker_label.is_empty());
        assert!(view.conversation_label.is_empty());
    }

    #[test]
    fn a_cutscene_reads_the_prepared_name_and_keeps_a_scene_label() {
        use ambition_characters::{
            actor::definition::CharacterDefinition,
            prepared::{close_preparation_barrier, stage_authored_character, CharacterBindings},
        };
        use ambition_cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript, PlayingCutscene};

        let mut app = App::new();
        app.init_resource::<DialogView>();
        app.add_systems(Update, (rebuild_dialog_view, rebuild_cutscene_line_views));
        stage_authored_character(
            &mut app,
            CharacterDefinition::new("npc_test", "Prepared Name", "test"),
            &CharacterBindings::default(),
        ).unwrap();
        close_preparation_barrier(app.world_mut());
        let scene = |id, label: &str| CutsceneRuntime::new(CutsceneScript::new(id, vec![
            CutsceneBeat::Dialogue {
                speaker: label.into(),
                speaker_character_id: "npc_test".into(),
                text: "Hello".into(),
            },
        ]));
        let mut active = ActiveCutscene::playing(scene("named", ""), Some(1));
        active.start(PlayingCutscene::new(scene("masked", "Foreman"), Some(2)));
        app.insert_resource(active);
        app.update();

        let main = app.world().resource::<DialogView>();
        assert_eq!(main.speaker_character_id, "npc_test");
        assert_eq!(main.speaker_label, "Prepared Name");
        let world = app.world_mut();
        let room = world.query::<&SlotDialogView>().single(world).unwrap();
        assert_eq!(room.0.speaker_character_id, "npc_test");
        assert_eq!(room.0.speaker_label, "Foreman");
    }

    /// An open dialogue that writes nothing leaves the view unchanged, so the
    /// box that draws it is not rebuilt each tick.
    #[test]
    fn a_waiting_dialogue_does_not_rewrite_the_view() {
        let mut app = App::new();
        app.init_resource::<DialogState>();
        app.init_resource::<DialogView>();
        app.add_systems(Update, rebuild_dialog_view);
        app.world_mut().resource_mut::<DialogState>().start(
            "intro_greeting",
            "Robo",
            ambition_dialog::DialogueContext::between("player", "npc_robo"),
            ambition_input::InputOwner::Primary,
        );
        app.update();
        assert!(app.world().resource::<DialogView>().active);
        // The tick of the last write. `is_changed` read from outside a system
        // is false after every `update`, which clears the trackers.
        let before = app.world().resource_ref::<DialogView>().last_changed();
        app.update();
        let view = app.world().resource_ref::<DialogView>();
        assert_eq!(view.last_changed(), before, "an unchanged open dialogue rewrote the view");
    }
}
