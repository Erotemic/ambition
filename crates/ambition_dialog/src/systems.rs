//! Dialogue Bevy systems: input translation + the typewriter reveal tick.
//!
//! These read [`crate::runtime::DialogState`] and write its `pending_*`
//! request fields (which [`crate::bridge`] later drains into the runner):
//! - [`dialog_reveal_tick`] — advances the visible substring of the line/options.
//! - [`dialog_input`] — semantic menu nav from keyboard, gamepad, touch controls, wheel, and drag.
//! - [`dialog_pointer_input`] — mouse/touch choice-row selection, `input`-gated.
//!
//! Presentation only; the Yarn runner owns the line/option state machine.

use bevy::prelude::*;

use crate::runtime::DialogState;
use ambition_sfx::voice::DialogueVoiceCatalog;
#[cfg(feature = "input")]
use ambition_input::{ActiveDevice, MenuControlFrame, SeatActiveDevices, SeatMenuFrames, ParticipantId, LocalSeatTopology, KeyboardOwner, CUTSCENE_CONTEXT, DIALOGUE_CONTEXT};
#[cfg(feature = "input")]
use ambition_input::{participant::ParticipantContexts, InputParticipant};
#[cfg(feature = "input")]
use ambition_persistence::settings::{MenuTapMode, UserSettings};
use ambition_sfx::{SfxMessage, SfxWriter};
#[cfg(feature = "input")]
use ambition_ui_nav::DialogChoiceSlot;
#[cfg(feature = "input")]
use ambition_ui_nav::{resolve_selectable_row_interaction, RowPointerOutcome};
#[cfg(feature = "input")]
use bevy::input::mouse::MouseButton;
#[cfg(feature = "input")]
use bevy::input::touch::Touches;
#[cfg(feature = "input")]
use bevy::input::ButtonInput;
#[cfg(feature = "input")]
use bevy::window::PrimaryWindow;

/// Advance the active dialogue line's typewriter reveal.
///
/// This is presentation only: Yarn still owns the line/option state
/// machine, while the Bevy side owns the timing of what substring is
/// visible right now.
pub fn dialog_reveal_tick(
    time: Res<Time>,
    voice_catalog: Option<Res<DialogueVoiceCatalog>>,
    dialogue: ResMut<DialogState>,
    mut sfx: SfxWriter,
) {
    reveal(time.delta_secs(), voice_catalog.as_deref(), dialogue, &mut sfx);
}

/// One conversation's reveal: the main one's or a slot's
/// ([`crate::slot_dialog_reveal_tick`]). Generic over the borrow, so an idle
/// frame reads the state without marking it changed.
pub(crate) fn reveal(
    delta_secs: f32,
    voice_catalog: Option<&DialogueVoiceCatalog>,
    mut dialogue: impl std::ops::DerefMut<Target = DialogState>,
    sfx: &mut SfxWriter,
) {
    // A held conversation is not on screen, so its typewriter waits. Without
    // this, a line would reveal and auto-advance out of sight.
    if !dialogue.active() || dialogue.held {
        return;
    }
    if !dialogue.line_reveal_complete() {
        let previous_visible_chars = dialogue.visible_line_char_count();
        dialogue.tick_reveal(delta_secs);
        let visible_chars = dialogue.visible_line_char_count();
        if dialogue.settings().speech_blips {
            if let Some(id) = crate::typewriter_blip(
                voice_catalog,
                dialogue.speaker_label_for_sfx(),
                dialogue.dialogue_id(),
                dialogue.speech_style(),
                &dialogue.current_line,
                previous_visible_chars,
                visible_chars,
            ) {
                sfx.write(SfxMessage::Play {
                    id,
                    emitter: ambition_sfx::SfxEmitter::Global,
                });
            }
        }
        return;
    }
    if dialogue.current_options.is_empty() {
        if dialogue.line_last_before_options()
            && !dialogue.runner_done_pending_close
            && !dialogue.pending_advance
        {
            dialogue.pending_advance = true;
        } else if !dialogue.current_line.is_empty()
            && !dialogue.current_line_confirmed && !dialogue.pending_advance
            && matches!(dialogue.settings().line_advance, crate::LineAdvance::Automatic { .. }) {
            dialogue.tick_automatic_advance(delta_secs);
        }
        return;
    }
    if !dialogue.options_reveal_complete() {
        dialogue.tick_options_reveal(delta_secs);
    }
}

#[cfg(feature = "input")]
pub fn dialog_pointer_input(
    mut dialogue: ResMut<DialogState>,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    channels: Option<Res<LocalSeatTopology>>,
    keyboard: Option<Res<KeyboardOwner>>,
    region: Option<Res<ambition_ui_nav::DialogPointerRegion>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    choices: Query<(&Interaction, &DialogChoiceSlot), Changed<Interaction>>,
    settings: Option<Res<UserSettings>>,
    devices: Option<Res<SeatActiveDevices>>,
    touches: Option<Res<Touches>>,
    mouse_buttons: Option<Res<ButtonInput<MouseButton>>>,
) {
    let owner = dialogue.input_owner();
    if !dialogue.active() || dialogue_input_is_captured(participants.iter().filter_map(|(person, contexts)| {
        owner.filter(|owner| owner.accepts(person.id)).map(|_| contexts)
    })) {
        return;
    }
    let cursor_position = windows.single().ok().and_then(Window::cursor_position);
    let configured_tap_mode = settings
        .as_deref()
        .map(|settings| settings.controls.menu_tap_mode)
        .unwrap_or_default();
    // `SeatActiveDevices::machine` is the shared last-genuine-input policy, while the
    // live touch resource closes the same-frame ordering gap for a finger that
    // presses a row before the touch fold has published `Touch`.
    let direct_touch_active = touches
        .as_deref()
        .is_some_and(|touches| touches.iter().next().is_some() || touches.iter_just_released().next().is_some());
    let pointer_input = if direct_touch_active {
        Some(ActiveDevice::Touch)
    } else {
        devices.as_deref().map(SeatActiveDevices::machine)
    };
    let tap_mode = effective_dialog_tap_mode(configured_tap_mode, pointer_input);

    // A touch device never writes the window cursor, so `RowPress`'s drag test
    // reads the finger's position instead. Also read the just-released finger:
    // on the frame it lifts, Bevy has already removed it from `pressed`.
    let pointer_position = ambition_ui_nav::pointer_position(touches.as_deref(), cursor_position);
    let pointer_seat = pointer_participant(channels.as_deref(), keyboard.as_deref(), direct_touch_active);
    if !pointer_seat.is_some_and(|seat| owner.is_some_and(|owner| owner.accepts(seat)))
        || region.as_deref().is_some_and(|region| {
            !region.0.is_some_and(|rect| pointer_position.is_some_and(|point| rect.contains(point)))
        })
    {
        if dialogue.row_press.armed().is_some() {
            dialogue.row_press.clear();
        }
        return;
    }
    let pointer_up = ambition_ui_nav::pointer_up(touches.as_deref(), mouse_buttons.as_deref());

    let option_count = dialogue.options().len();
    for (interaction, slot) in &choices {
        let valid_slot = if option_count == 0 {
            slot.index == 0
        } else {
            slot.index < option_count
        };
        if !valid_slot {
            continue;
        }
        let index = slot.index.min(option_count.saturating_sub(1));

        match interaction {
            Interaction::Hovered => {
                // A freshly rebuilt windowed list can spawn under a stationary
                // cursor. Only genuine mouse motion owns hover selection; touch,
                // keyboard, physical gamepad, and the touch gamepad keep their
                // newer semantic selection until the mouse actually moves.
                if devices
                    .as_deref()
                    .is_some_and(|devices| devices.machine() != ActiveDevice::Mouse)
                {
                    continue;
                }
                let now = DialogHoverUpdate {
                    selected: dialogue.selected_option,
                    pointer_armed: dialogue.pointer_armed,
                    focus: dialogue.focus,
                    last_pointer_position: dialogue.last_pointer_position,
                };
                let update = handle_dialog_choice_hover(
                    index,
                    now.selected,
                    now.pointer_armed,
                    now.focus,
                    now.last_pointer_position,
                    cursor_position,
                );
                // Written only when the hover moves something. A write marks the
                // dialogue changed, its box is rebuilt, and the new row under a
                // resting cursor is hovered again.
                if update != now {
                    dialogue.selected_option = update.selected;
                    dialogue.pointer_armed = update.pointer_armed;
                    dialogue.focus = update.focus;
                    dialogue.last_pointer_position = update.last_pointer_position;
                }
                // A mouse button released over the row it pressed reports
                // `Hovered`, not `None` — so this is where an ordinary click
                // completes.  but `Hovered` is also raised by mere motion, and a
                // press that survives a stray hover must not be spent by it: ask
                // whether a pointer actually came up this frame first.
                if pointer_up.came_up()
                    && dialogue.row_press.release(index, pointer_position) == Some(index)
                {
                    dialogue.selected_option = index;
                    dialogue.confirm_or_advance();
                    return;
                }
            }
            Interaction::Pressed => {
                // A press selects and arms the row; it does not confirm. The release
                // activates it, so a drag can still cancel it (see `RowPress`).
                let update = resolve_selectable_row_interaction(
                    interaction,
                    index,
                    dialogue.selected_option,
                    tap_mode,
                    false,
                    dialogue.pointer_armed,
                    dialogue.focus,
                );
                dialogue.selected_option = update.selected;
                dialogue.pointer_armed = update.pointer_armed;
                dialogue.focus = update.focus;
                dialogue.last_pointer_position = cursor_position;
                // The tap mode decides whether this tap activates; the release decides
                // when. The default `SingleTapWithDestructiveGuard` returns `Confirmed` from
                // the press, so arm here instead of acting, and let the release activate.
                // Confirmation policy answers "how many taps"; drag cancellation belongs to
                // the gesture layer (see `MenuTapMode::default()`).
                if update.outcome != RowPointerOutcome::Confirmed {
                    // This press only moved the selection; the mode wants another
                    // tap. Nothing is armed, so its release activates nothing.
                    dialogue.row_press.clear();
                    return;
                }
                dialogue.row_press.press(index, pointer_position);
                // A whole tap can fit in one frame. `ui_focus_system` resets `Pressed` to
                // `None` on the next frame, when the release edge is already gone. So a
                // pointer that is already up on the press frame completes the tap here.
                if pointer_up.came_up() {
                    dialogue.row_press.clear();
                    dialogue.confirm_or_advance();
                }
                return;
            }
            // `Interaction::None` is not a release. Bevy raises it when the pointer
            // comes up over the row and also when a held pointer leaves the row.
            // Activating on the second fires a choice under a finger that never lifted.
            // A touch that came up this frame tells them apart. A mouse release over
            // the pressed row reports `Hovered`, so a mouse `None` is always a leave.
            Interaction::None => {
                if pointer_up != ambition_ui_nav::PointerUp::Touch {
                    // Only the armed row can be left. Asked first: each rebuilt
                    // row arrives as `None`, and a write would rebuild the box.
                    if dialogue.row_press.armed() == Some(&index) {
                        dialogue.row_press.left(index);
                    }
                    continue;
                }
                if dialogue.row_press.release(index, pointer_position) == Some(index) {
                    dialogue.selected_option = index;
                    dialogue.confirm_or_advance();
                    return;
                }
            }
        }
    }
}

#[cfg(not(feature = "input"))]
pub fn dialog_pointer_input() {}

/// Resolve the configured pointer policy for the device that actually issued
/// the interaction.
#[cfg(feature = "input")]
fn effective_dialog_tap_mode(
    configured: MenuTapMode,
    _active_input: Option<ActiveDevice>,
) -> MenuTapMode {
    // Device type does not override the configured tap policy. Drag rejection is
    // handled by the press/release gesture state.
    configured
}

/// Run condition of the conversation's input and reveal: a conversation is
/// open, or the hold mark is still up (the one frame that clears it after a
/// conversation ends). Neither does anything else: the input applies to an
/// open conversation and the reveal ticks its line.
pub fn a_conversation_is_open_or_held(dialogue: Option<Res<DialogState>>) -> bool {
    dialogue.is_some_and(|dialogue| dialogue.active() || dialogue.held)
}

#[cfg(feature = "input")]
pub fn dialog_input(
    menu: Res<MenuControlFrame>,
    frames: Res<SeatMenuFrames>,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    channels: Option<Res<LocalSeatTopology>>,
    keyboard: Option<Res<KeyboardOwner>>,
    region: Option<Res<ambition_ui_nav::DialogPointerRegion>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    touches: Option<Res<Touches>>,
    mut dialogue: ResMut<DialogState>,
) {
    let owner = dialogue.input_owner();
    let Some(mut frame) = seat_frame(&frames, &participants, &mut dialogue) else {
        return;
    };
    let pointer_seat = pointer_participant(channels.as_deref(), keyboard.as_deref(),
        touches.as_deref().is_some_and(|touches| touches.iter().next().is_some() || touches.iter_just_released().next().is_some()));
    let pointer = ambition_ui_nav::pointer_position(
        touches.as_deref(), windows.single().ok().and_then(Window::cursor_position),
    );
    if pointer_seat.is_some_and(|seat| owner.is_some_and(|owner| owner.accepts(seat)))
        && region.as_deref().is_none_or(|region| region.0.is_some_and(|rect| pointer.is_some_and(|point| rect.contains(point))))
    {
        frame.scroll_y += menu.scroll_y;
        frame.drag_scroll_y += menu.drag_scroll_y;
    }
    apply_dialog_menu_input(&frame, dialogue);
}

/// The input of each slot's conversation, from its own seat, as
/// [`dialog_input`] gives the main one's. The pointer stays the main box's.
#[cfg(feature = "input")]
pub fn slot_dialog_input(
    frames: Res<SeatMenuFrames>,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    mut slots: Query<&mut crate::DialogSlot>,
) {
    for slot in &mut slots {
        let mut dialogue = slot.map_unchanged(|slot| &mut slot.0);
        if !dialogue.active() && !dialogue.held {
            continue;
        }
        if let Some(frame) = seat_frame(&frames, &participants, &mut dialogue) {
            apply_dialog_menu_input(&frame, dialogue);
        }
    }
}

#[cfg(not(feature = "input"))]
pub fn slot_dialog_input() {}

/// The menu frame of the seat that owns `dialogue`, or `None` while it takes no
/// input: an overlay holds it, or it has not started yet.
#[cfg(feature = "input")]
fn seat_frame(
    frames: &SeatMenuFrames,
    participants: &Query<(&InputParticipant, &ParticipantContexts)>,
    dialogue: &mut impl std::ops::DerefMut<Target = DialogState>,
) -> Option<MenuControlFrame> {
    // The claims that take the conversation's input also hold its reveal and
    // its presentation (`DialogState::held`): a surface above the conversation
    // owns the screen until it closes.
    let owner = dialogue.input_owner();
    let held = dialogue_input_is_captured(participants.iter().filter_map(|(person, contexts)| {
        owner.filter(|owner| owner.accepts(person.id)).map(|_| contexts)
    }));
    if dialogue.held != held {
        dialogue.held = held;
    }
    let in_scene = participants.iter().any(|(person, contexts)| {
        owner.is_some_and(|owner| owner.accepts(person.id)) && contexts.is_declared(CUTSCENE_CONTEXT)
    });
    if dialogue.in_scene != in_scene {
        dialogue.in_scene = in_scene;
    }
    // The opening press belongs to the world action, not to the new text surface.
    if held || dialogue.pending_start.is_some() {
        return None;
    }
    Some(frames.seats().find_map(|(seat, frame)| {
        (owner.is_some_and(|owner| owner.accepts(ParticipantId(seat)))
            && (frame.any_navigation() || frame.select || frame.back || frame.start))
            .then_some(frame)
    }).unwrap_or_default())
}

#[cfg(feature = "input")]
fn pointer_participant(topology: Option<&LocalSeatTopology>, keyboard: Option<&KeyboardOwner>, touch: bool) -> Option<ParticipantId> {
    if touch {
        return Some(ParticipantId::PRIMARY);
    }
    match topology.filter(|topology| topology.is_frozen()).and_then(LocalSeatTopology::declared_channels) {
        Some(plan) => plan.keyboard_channel(),
        None => Some(keyboard.and_then(|keyboard| keyboard.0).unwrap_or(ParticipantId::PRIMARY)),
    }
}

/// Whether an overlay holds the conversation's input: a participant declares the
/// dialogue's claim, and a higher capturing claim cuts it off.
///
/// ⭐ `Q75` (2026-10-01): the pause menu, the map and the inventory may open
/// during a conversation, and the conversation stays live under them without
/// navigation input. It is read from the claims, so neither side names the
/// other. A composition that never declares `DIALOGUE_CONTEXT` is not captured.
#[cfg(feature = "input")]
fn dialogue_input_is_captured<'a>(
    participants: impl IntoIterator<Item = &'a ParticipantContexts>,
) -> bool {
    participants.into_iter().any(|contexts| {
        contexts.is_declared(DIALOGUE_CONTEXT) && !contexts.resolved().contains(&DIALOGUE_CONTEXT)
    })
}

/// Apply one frame's menu controls to an open dialogue.
///
/// Generic over the borrow so a frame with no dialogue input reads the state
/// without marking it changed: the system passes its `ResMut`, tests a
/// `&mut DialogState`.
#[cfg(feature = "input")]
fn apply_dialog_menu_input(menu: &MenuControlFrame, mut dialogue: impl std::ops::DerefMut<Target = DialogState>) {
    if !dialogue.active() {
        return;
    }
    // Start belongs to the host menu. A shared control cannot also select,
    // cancel, or advance this conversation.
    if menu.start {
        return;
    }
    if menu.back && dialogue.can_close() {
        // Back-button close: the dispatch system tells the runner to stop.
        // `close()` flips `DialogState.active` this same frame so every
        // presentation/input backend observes the same immediate closure.
        dialogue.close();
        return;
    }

    // Directional semantic navigation is shared by keyboard arrows, D-pad,
    // physical analog stick, and the on-screen touch joystick. It retains the
    // familiar wrapping cursor behavior.
    if menu.up {
        dialogue.select_delta(-1);
    }
    if menu.down {
        dialogue.select_delta(1);
    }

    // Mouse wheel, touchpad, and touch drag are scroll gestures. Preserve their
    // discrete magnitude and clamp at list edges rather than wrapping from the
    // bottom to the top of a long dialogue choice list.
    let scroll_steps = menu.vertical_scroll_steps();
    if scroll_steps != 0 {
        dialogue.select_delta_clamped(-(scroll_steps as isize));
    }

    if menu.select {
        // The same semantic Confirm edge comes from keyboard, physical gamepad,
        // touch gamepad, or the on-screen Interact/Jump buttons.
        dialogue.confirm_or_advance();
    }
}

#[cfg(not(feature = "input"))]
pub fn dialog_input() {}

#[cfg(feature = "input")]
fn handle_dialog_choice_hover(
    index: usize,
    selected: usize,
    pointer_armed: Option<usize>,
    focus: ambition_ui_nav::MenuFocusState,
    last_pointer_position: Option<Vec2>,
    cursor_position: Option<Vec2>,
) -> DialogHoverUpdate {
    if focus.owner == ambition_ui_nav::MenuFocusOwner::Keyboard
        && last_pointer_position.is_some()
        && (cursor_position.is_none() || last_pointer_position == cursor_position)
    {
        return DialogHoverUpdate {
            selected,
            pointer_armed,
            focus,
            last_pointer_position,
        };
    }

    let update = resolve_selectable_row_interaction(
        &Interaction::Hovered,
        index,
        selected,
        ambition_persistence::settings::MenuTapMode::TapToSelectThenConfirm,
        false,
        pointer_armed,
        focus,
    );
    DialogHoverUpdate {
        selected: update.selected,
        pointer_armed: update.pointer_armed,
        focus: update.focus,
        last_pointer_position: cursor_position.or(last_pointer_position),
    }
}

#[cfg(feature = "input")]
#[derive(Clone, Copy, Debug, PartialEq)]
struct DialogHoverUpdate {
    selected: usize,
    pointer_armed: Option<usize>,
    focus: ambition_ui_nav::MenuFocusState,
    last_pointer_position: Option<Vec2>,
}

#[cfg(all(test, feature = "input"))]
mod tests {
    use super::*;
    use ambition_ui_nav::MenuFocusOwner;
    use bevy::app::{App, Update};
    use bevy::input::mouse::MouseButtonInput;
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::input::{ButtonState, InputPlugin};
    use bevy::prelude::Entity;

    /// The real system, driven through Bevy's real input plugin.
    ///
    ///  `Touches` and `ButtonInput` are populated by `InputPlugin`, not by
    /// hand. The whole rule under test turns on what those resources report on
    /// the frame a pointer comes up, and a fixture that set the flags itself
    /// would be asserting this test's model of Bevy rather than Bevy. What the
    /// plugin actually reports on a release frame, observed: the finger is gone
    /// from `pressed` and present in `just_released`, and the mouse button reads
    /// `just_released` with `pressed` already false.
    ///
    /// `Interaction` IS set by hand — `ui_focus_system` needs a laid-out UI tree
    /// and a camera, and the contract this system owns is its response to a given
    /// interaction plus the live input state, not the layout that produced it.
    struct Rows {
        app: App,
        rows: Vec<Entity>,
        window: Entity,
    }

    impl Rows {
        fn new(count: usize) -> Self {
            let mut app = App::new();
            app.add_plugins(InputPlugin);
            app.insert_resource(dialogue_with_options(count));
            app.add_systems(Update, dialog_pointer_input);
            let window = app.world_mut().spawn_empty().id();
            let rows = (0..count)
                .map(|index| {
                    app.world_mut()
                        .spawn((Interaction::None, DialogChoiceSlot { index }))
                        .id()
                })
                .collect();
            let mut rows = Self { app, rows, window };
            // Settle the spawn-time `Changed<Interaction>` on every row.
            rows.step();
            rows
        }

        /// Force a row's interaction. Always marks it changed, which is what the
        /// system's `Changed<Interaction>` filter reads.
        fn interaction(&mut self, row: usize, interaction: Interaction) -> &mut Self {
            let entity = self.rows[row];
            *self
                .app
                .world_mut()
                .get_mut::<Interaction>(entity)
                .expect("row keeps its Interaction") = interaction;
            self
        }

        fn touch(&mut self, phase: TouchPhase, position: Vec2) -> &mut Self {
            self.finger(1, phase, position)
        }

        /// A second finger, somewhere else on the screen.
        fn other_finger(&mut self, phase: TouchPhase) -> &mut Self {
            self.finger(2, phase, Vec2::new(600.0, 40.0))
        }

        fn finger(&mut self, id: u64, phase: TouchPhase, position: Vec2) -> &mut Self {
            let window = self.window;
            self.app.world_mut().write_message(TouchInput {
                phase,
                position,
                window,
                force: None,
                id,
            });
            self
        }

        fn mouse(&mut self, state: ButtonState) -> &mut Self {
            let window = self.window;
            self.app.world_mut().write_message(MouseButtonInput {
                button: MouseButton::Left,
                state,
                window,
            });
            self
        }

        fn step(&mut self) -> &mut Self {
            self.app.update();
            self
        }

        fn chosen(&self) -> Option<usize> {
            self.app.world().resource::<DialogState>().pending_select
        }
    }

    /// A tap is down THEN up, and it is still one tap.
    ///
    /// The guarantee the release rule is not allowed to cost: a finger that
    /// presses a row and lifts on it chooses that row, without a second tap.
    #[test]
    fn a_finger_that_presses_and_lifts_on_a_row_chooses_it_in_one_tap() {
        let mut rows = Rows::new(3);
        rows.touch(TouchPhase::Started, Vec2::new(100.0, 100.0))
            .interaction(1, Interaction::Pressed)
            .step();
        assert_eq!(
            rows.chosen(),
            None,
            "the press only arms — a finger that is still down has chosen nothing"
        );

        rows.touch(TouchPhase::Ended, Vec2::new(101.0, 103.0))
            .interaction(1, Interaction::None)
            .step();
        assert_eq!(
            rows.chosen(),
            Some(1),
            "the lift completes the tap; a thumb rolling a few pixels is still a tap"
        );
    }

    /// A whole tap can land inside one frame, and `ui_focus_system` defers the
    /// `Pressed` → `None` reset for exactly that case, so the release edge is gone
    /// by the time `None` arrives. The press frame has to complete it.
    #[test]
    fn a_tap_that_opens_and_closes_in_one_frame_still_chooses() {
        let mut rows = Rows::new(3);
        rows.touch(TouchPhase::Started, Vec2::new(100.0, 100.0))
            .touch(TouchPhase::Ended, Vec2::new(100.0, 100.0))
            .interaction(2, Interaction::Pressed)
            .step();
        assert_eq!(rows.chosen(), Some(2));
    }

    ///  the defect: `Interaction::None` under a finger that never lifted.
    ///
    /// Dialogue rows are short, so a press near an edge leaves the row after a
    /// slide far smaller than the tap slop — which means the drag threshold
    /// cannot catch this one and only the live touch state can. The press dies at
    /// the leave, and the genuine lift that follows must not resurrect it.
    #[test]
    fn a_finger_that_slides_off_a_row_while_still_down_chooses_nothing() {
        let mut rows = Rows::new(3);
        rows.touch(TouchPhase::Started, Vec2::new(100.0, 100.0))
            .interaction(1, Interaction::Pressed)
            .step();

        // Eight pixels — half the tap slop, and off the row.
        rows.touch(TouchPhase::Moved, Vec2::new(100.0, 108.0))
            .interaction(1, Interaction::None)
            .step();
        assert_eq!(
            rows.chosen(),
            None,
            "the finger is still down, so this `None` is the row being left"
        );

        rows.touch(TouchPhase::Ended, Vec2::new(100.0, 108.0))
            .interaction(1, Interaction::None)
            .step();
        assert_eq!(
            rows.chosen(),
            None,
            "the press was cancelled at the leave; lifting later does not revive it"
        );
    }

    /// A second finger lifting says nothing about this row's finger.
    ///
    /// `ui_focus_system` forces EVERY pressed node to `None` on any frame where
    /// `Touches::any_just_released()` is true, so an unrelated finger coming up
    /// is a real way for a held row to report `None` — the leave, arriving with a
    /// release edge sitting right next to it.
    #[test]
    fn a_second_finger_lifting_does_not_choose_the_row_the_first_is_holding() {
        let mut rows = Rows::new(3);
        rows.touch(TouchPhase::Started, Vec2::new(100.0, 100.0))
            .interaction(1, Interaction::Pressed)
            .step();

        rows.other_finger(TouchPhase::Started).step();
        rows.other_finger(TouchPhase::Ended)
            .interaction(1, Interaction::None)
            .step();
        assert_eq!(
            rows.chosen(),
            None,
            "the row's own finger is still down; somebody else's lift is not its release"
        );
    }

    /// A drag that never leaves the row is still a drag.
    ///
    /// Scrolling a list starts on whatever row the thumb landed on, and on a tall
    /// row the gesture can run its whole length without the row ever reporting
    /// `None`. Only the travel threshold catches that one — and it can only catch
    /// it if the press is measured against the FINGER, since a touch device never
    /// writes the window cursor.
    #[test]
    fn a_finger_that_drags_the_length_of_a_row_before_lifting_chooses_nothing() {
        let mut rows = Rows::new(3);
        rows.touch(TouchPhase::Started, Vec2::new(100.0, 100.0))
            .interaction(1, Interaction::Pressed)
            .step();

        rows.touch(TouchPhase::Moved, Vec2::new(100.0, 300.0))
            .step();
        rows.touch(TouchPhase::Ended, Vec2::new(100.0, 300.0))
            .interaction(1, Interaction::None)
            .step();
        assert_eq!(rows.chosen(), None);
    }

    /// A mouse release over the row it pressed arrives as `Hovered` — so
    /// `Hovered` is where a click completes, and a `Hovered` with no release
    /// behind it is just the cursor moving and must not spend the press.
    #[test]
    fn a_click_completes_on_hovered_and_a_bare_hover_does_not_spend_the_press() {
        let mut rows = Rows::new(3);
        rows.mouse(ButtonState::Pressed)
            .interaction(0, Interaction::Pressed)
            .step();

        rows.interaction(0, Interaction::Hovered).step();
        assert_eq!(
            rows.chosen(),
            None,
            "the button is still down — nothing was released"
        );

        rows.mouse(ButtonState::Released)
            .interaction(0, Interaction::Hovered)
            .step();
        assert_eq!(
            rows.chosen(),
            Some(0),
            "the arm survived the bare hover and the real release completes it"
        );
    }

    /// A mouse `Interaction::None` is never a release. A release over the row
    /// reports `Hovered`, so `None` on a mouse-release frame means the button came
    /// up somewhere else — the classic "drag off the button to cancel".
    #[test]
    fn a_mouse_release_away_from_the_row_chooses_nothing() {
        let mut rows = Rows::new(3);
        rows.mouse(ButtonState::Pressed)
            .interaction(2, Interaction::Pressed)
            .step();

        rows.mouse(ButtonState::Released)
            .interaction(2, Interaction::None)
            .step();
        assert_eq!(rows.chosen(), None);
    }

    /// Start cannot cancel or advance a conversation through a shared control.
    #[test]
    fn start_never_ends_a_conversation_and_back_alone_does() {
        let mut dialogue = dialogue_with_options(2);
        apply_dialog_menu_input(
            &MenuControlFrame {
                start: true,
                ..default()
            },
            &mut dialogue,
        );
        assert!(dialogue.active(), "Start does not end the conversation");
        apply_dialog_menu_input(
            &MenuControlFrame {
                start: true,
                back: true,
                select: true,
                down: true,
                ..default()
            },
            &mut dialogue,
        );
        assert!(dialogue.active(), "Start with Back does not end the conversation");
        assert_eq!(dialogue.selected_option(), 0, "Start cannot navigate or confirm the dialogue");
        apply_dialog_menu_input(
            &MenuControlFrame {
                back: true,
                ..default()
            },
            &mut dialogue,
        );
        assert!(!dialogue.active(), "Back alone ends the conversation");
    }

    /// A scene that opened a conversation waits for the player's answer, so
    /// Back does not leave it. An ordinary conversation is left with Back.
    #[test]
    fn back_leaves_a_conversation_but_not_one_that_a_scene_waits_on() {
        use ambition_input::participant::{context_priority, ContextClaim};
        for (in_scene, stays) in [(true, true), (false, false)] {
            let mut app = App::new();
            let mut dialogue = dialogue_with_options(2);
            dialogue.set_input_owner(ambition_input::InputOwner::Participant(ParticipantId(0)));
            app.insert_resource(dialogue);
            app.insert_resource(MenuControlFrame { back: true, ..default() });
            app.init_resource::<SeatMenuFrames>();
            app.add_systems(Update, dialog_input);
            let mut claims = ParticipantContexts::default();
            claims.declare(ContextClaim::capturing(DIALOGUE_CONTEXT, context_priority::DIALOGUE));
            if in_scene {
                claims.declare(ContextClaim::capturing(CUTSCENE_CONTEXT, context_priority::CUTSCENE));
            }
            app.world_mut().spawn((InputParticipant::primary(), claims));
            app.world_mut().resource_mut::<SeatMenuFrames>().set(0, MenuControlFrame { back: true, ..default() });
            app.update();
            let dialogue = app.world().resource::<DialogState>();
            assert_eq!(dialogue.active(), stays, "in a scene: {in_scene}");
            assert_eq!(dialogue.selected_option(), 0, "Back chooses nothing");
        }
    }

    /// `Q75`: an overlay whose claim outranks the conversation's captures its
    /// input; a composition that declares no dialogue claim is never captured.
    #[test]
    fn an_overlay_above_the_conversation_captures_its_input() {
        use ambition_input::participant::{context_priority, ContextClaim};
        let mut talking = ParticipantContexts::default();
        talking.declare(ContextClaim::capturing(DIALOGUE_CONTEXT, context_priority::DIALOGUE));
        assert!(!dialogue_input_is_captured([&talking]), "the conversation alone holds its input");
        for (overlay, priority) in [
            (ambition_input::INVENTORY_CONTEXT, context_priority::INVENTORY),
            (ambition_input::PAUSE_CONTEXT, context_priority::PAUSE),
        ] {
            let mut under = talking.clone();
            under.declare(ContextClaim::capturing(overlay, priority));
            assert!(
                dialogue_input_is_captured([&under]),
                "{overlay:?} over the conversation captures its input"
            );
        }
        assert!(
            !dialogue_input_is_captured([&ParticipantContexts::default()]),
            "no dialogue claim, no capture"
        );
    }

    /// An open dialogue waiting on the player, with no input and a choice row
    /// that has just appeared, is read and not written. A write marks the
    /// state changed, and the dialogue's view and box are rebuilt from it.
    #[test]
    fn a_waiting_dialogue_is_not_written() {
        let mut app = App::new();
        app.add_plugins(InputPlugin);
        app.insert_resource(dialogue_with_options(2));
        app.init_resource::<MenuControlFrame>();
        app.init_resource::<SeatMenuFrames>();
        app.add_systems(Update, (dialog_input, dialog_pointer_input));
        app.update();
        app.world_mut().spawn((Interaction::None, DialogChoiceSlot { index: 0 }));
        let before = app.world().resource_ref::<DialogState>().last_changed();
        app.update();
        assert_eq!(app.world().resource_ref::<DialogState>().last_changed(), before);
    }

    #[test]
    fn a_game_can_keep_back_from_closing_a_conversation() {
        let mut state = DialogState::default();
        state.start_with_settings("guide", "Guide", crate::DialogueContext::scripted(), ambition_input::InputOwner::Primary,
            crate::DialogSettings { close_on_back: false, ..Default::default() });
        apply_dialog_menu_input(&MenuControlFrame { back: true, ..Default::default() }, &mut state);
        assert!(state.active());
    }

    fn dialogue_with_options(count: usize) -> DialogState {
        let mut dialogue = DialogState::default();
        dialogue.active = true;
        dialogue.set_input_owner(ambition_input::InputOwner::Primary);
        dialogue.current_options = (0..count)
            .map(|index| crate::DialogChoice {
                label: format!("Option {index}"),
                ..default()
            })
            .collect();
        dialogue.reveal_full_options();
        dialogue
    }

    #[test]
    fn dialogue_reads_its_owner_and_only_its_owners_context_claims() {
        use ambition_input::{ContextClaim, PAUSE_CONTEXT};
        use ambition_input::participant::context_priority;
        let mut app = App::new();
        let mut dialogue = dialogue_with_options(3);
        dialogue.set_input_owner(ambition_input::InputOwner::Participant(ParticipantId(1)));
        app.insert_resource(dialogue);
        app.insert_resource(MenuControlFrame { back: true, ..default() });
        app.init_resource::<SeatMenuFrames>();
        app.add_systems(Update, dialog_input);
        let mut primary_claims = ParticipantContexts::default();
        primary_claims.declare(ContextClaim::capturing(DIALOGUE_CONTEXT, context_priority::DIALOGUE));
        primary_claims.declare(ContextClaim::capturing(PAUSE_CONTEXT, context_priority::PAUSE));
        app.world_mut().spawn((InputParticipant::primary(), primary_claims));
        let mut owner_claims = ParticipantContexts::default();
        owner_claims.declare(ContextClaim::capturing(DIALOGUE_CONTEXT, context_priority::DIALOGUE));
        let owner = app.world_mut().spawn((InputParticipant::with_id(ParticipantId(1)), owner_claims)).id();
        app.world_mut().resource_mut::<SeatMenuFrames>().set(0, MenuControlFrame { back: true, ..default() });
        app.world_mut().resource_mut::<SeatMenuFrames>().set(1, MenuControlFrame { down: true, ..default() });
        app.update();
        let dialogue = app.world().resource::<DialogState>();
        assert!(dialogue.active());
        assert!(!dialogue.held());
        assert_eq!(dialogue.selected_option(), 1);
        app.world_mut().get_mut::<ParticipantContexts>(owner).unwrap()
            .declare(ContextClaim::capturing(PAUSE_CONTEXT, context_priority::PAUSE));
        app.update();
        let dialogue = app.world().resource::<DialogState>();
        assert!(dialogue.held());
        assert_eq!(dialogue.selected_option(), 1);
    }

    #[test]
    fn an_opening_press_does_not_advance_the_new_text_surface() {
        let mut app = App::new();
        let mut dialogue = DialogState::default();
        dialogue.start("intro", "Guide", crate::DialogueContext::scripted(), ambition_input::InputOwner::Primary);
        app.insert_resource(dialogue);
        app.init_resource::<MenuControlFrame>();
        let mut frames = SeatMenuFrames::default();
        frames.set(0, MenuControlFrame { select: true, ..default() });
        app.insert_resource(frames);
        app.add_systems(Update, dialog_input);
        app.update();
        let dialogue = app.world().resource::<DialogState>();
        assert!(dialogue.active());
        assert!(dialogue.pending_start.is_some());
        assert!(!dialogue.pending_advance);
        assert!(dialogue.pending_select.is_none());
    }

    #[test]
    fn a_pointer_outside_the_dialogue_view_cannot_select_a_choice() {
        let mut rows = Rows::new(3);
        rows.app.insert_resource(ambition_ui_nav::DialogPointerRegion(Some(Rect::from_corners(Vec2::new(100.0, 0.0), Vec2::new(200.0, 100.0)))));
        rows.touch(TouchPhase::Started, Vec2::new(20.0, 30.0))
            .interaction(2, Interaction::Pressed).step();
        assert_eq!(rows.app.world().resource::<DialogState>().selected_option(), 0);
        rows.app.world_mut().resource_mut::<DialogState>().set_input_owner(ambition_input::InputOwner::Participant(ParticipantId(1)));
        rows.touch(TouchPhase::Moved, Vec2::new(150.0, 30.0))
            .interaction(2, Interaction::Pressed).step();
        assert_eq!(rows.app.world().resource::<DialogState>().selected_option(), 0);
    }

    /// Touch keeps the configured policy — and drag safety comes from RELEASE.
    ///
    /// That promotion existed only because activation happened on PRESS, so a finger that
    /// landed and slid had already chosen.
    ///
    ///  rewritten rather than deleted, because the guarantee it protected is
    /// still owed — a drag must not activate. That is now `RowPress`'s job, and
    /// the second half of this test is where it is asserted, so removing the
    /// promotion cannot quietly remove the safety with it.
    #[test]
    fn touch_keeps_its_configured_tap_policy_and_a_drag_still_cannot_activate() {
        for kind in [ActiveDevice::Touch, ActiveDevice::Mouse] {
            for configured in [
                MenuTapMode::SingleTapWithDestructiveGuard,
                MenuTapMode::SingleTap,
                MenuTapMode::TapToSelectThenConfirm,
            ] {
                assert_eq!(
                    effective_dialog_tap_mode(configured, Some(kind)),
                    configured,
                    "{kind:?} must not have a tap policy imposed on it — a game \
                     that wants two-tap says so in its configured mode"
                );
            }
        }

        let mut press = ambition_ui_nav::RowPress::default();
        press.press(2, Some(bevy::prelude::Vec2::new(100.0, 100.0)));
        assert_eq!(
            press.release(2, Some(bevy::prelude::Vec2::new(101.0, 102.0))),
            Some(2),
            "a thumb rolls a pixel or two on a real tap and that is still a tap"
        );

        let mut dragged = ambition_ui_nav::RowPress::default();
        dragged.press(2, Some(bevy::prelude::Vec2::new(100.0, 100.0)));
        assert_eq!(
            dragged.release(2, Some(bevy::prelude::Vec2::new(100.0, 400.0))),
            None,
            "a finger that pressed a row and then scrolled the list chose nothing"
        );

        let mut wandered = ambition_ui_nav::RowPress::default();
        wandered.press(2, Some(bevy::prelude::Vec2::new(100.0, 100.0)));
        assert_eq!(
            wandered.release(5, Some(bevy::prelude::Vec2::new(100.0, 100.0))),
            None,
            "releasing over a DIFFERENT row than the one pressed activates neither"
        );
    }

    #[test]
    fn wheel_and_touch_drag_scroll_preserve_magnitude_and_clamp() {
        let mut dialogue = dialogue_with_options(8);
        apply_dialog_menu_input(
            &MenuControlFrame {
                scroll_y: -3.0,
                ..default()
            },
            &mut dialogue,
        );
        assert_eq!(dialogue.selected_option(), 3);

        apply_dialog_menu_input(
            &MenuControlFrame {
                scroll_y: -6.0,
                ..default()
            },
            &mut dialogue,
        );
        assert_eq!(dialogue.selected_option(), 7);

        apply_dialog_menu_input(
            &MenuControlFrame {
                scroll_y: -1.0,
                ..default()
            },
            &mut dialogue,
        );
        assert_eq!(
            dialogue.selected_option(),
            7,
            "scroll gestures stop at the list edge rather than wrapping"
        );
    }

    #[test]
    fn directional_and_confirm_share_the_same_authoritative_selection() {
        let mut dialogue = dialogue_with_options(4);
        apply_dialog_menu_input(
            &MenuControlFrame {
                up: true,
                ..default()
            },
            &mut dialogue,
        );
        assert_eq!(dialogue.selected_option(), 3, "directional nav wraps");

        apply_dialog_menu_input(
            &MenuControlFrame {
                select: true,
                ..default()
            },
            &mut dialogue,
        );
        assert_eq!(dialogue.pending_select, Some(3));
    }

    #[test]
    fn keyboard_focus_blocks_stale_hover_on_same_row() {
        let update = handle_dialog_choice_hover(
            2,
            1,
            Some(1),
            ambition_ui_nav::MenuFocusState {
                owner: MenuFocusOwner::Keyboard,
                last_hovered_row: Some(2),
            },
            Some(Vec2::new(120.0, 240.0)),
            Some(Vec2::new(120.0, 240.0)),
        );

        assert_eq!(update.selected, 1);
        assert_eq!(update.pointer_armed, Some(1));
        assert_eq!(update.focus.owner, MenuFocusOwner::Keyboard);
    }

    #[test]
    fn keyboard_focus_blocks_stationary_hover_after_scroll() {
        let update = handle_dialog_choice_hover(
            5,
            1,
            Some(1),
            ambition_ui_nav::MenuFocusState {
                owner: MenuFocusOwner::Keyboard,
                last_hovered_row: Some(1),
            },
            Some(Vec2::new(220.0, 180.0)),
            Some(Vec2::new(220.0, 180.0)),
        );

        assert_eq!(update.selected, 1);
        assert_eq!(update.pointer_armed, Some(1));
        assert_eq!(update.focus.owner, MenuFocusOwner::Keyboard);
        assert_eq!(update.last_pointer_position, Some(Vec2::new(220.0, 180.0)));
    }
}
