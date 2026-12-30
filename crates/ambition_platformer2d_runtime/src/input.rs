//! Device input, participant seating, context claims, and frame publication adapters.

use ambition_platformer2d_core::ControlButton;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use leafwing_input_manager::prelude::{ActionState, InputMap};

use ambition_input::participant::{context_priority, ContextClaim};
use ambition_input::{
    analog_to_dir, InputParticipant, PresetId, BindingDefaults, BindingRecipe, BindingTable, MenuControlFrame, MenuInputState,
    ParticipantContexts, SeatInputContexts, CUTSCENE_CONTEXT, DIALOGUE_CONTEXT, GAMEPLAY_CONTEXT,
};
use ambition_platformer2d_core::ControlFrame;
use ambition_input::{
    read_gameplay_control_frame_with_settings, read_menu_control_frame,
    InputAction,
};
use ambition_platformer2d_shared_tangle::lifecycle::LiveSessionScope;
use ambition_platformer2d_shared_tangle::schedule::{DialogueStopsTheWorld, GameMode};

/// Item 3 (optional guard): whether input should be SUPPRESSED this frame because
/// the "Pause input when window unfocused" setting is ON and the OS window is not
/// focused. Default OFF, so this returns `false` and nothing changes unless the
/// player opts in. When ON, it returns `true` while no window is focused, and the
/// input population systems clear their frames (same shape as the existing
/// pause/dialogue/cutscene suppression). Reading `Window.focused` keeps the gate
/// minimal — it never touches the leafwing `ActionState`, so the input abstraction
/// is untouched; only the device-agnostic frames are zeroed.
fn input_suppressed_by_unfocus(
    settings: &ambition_persistence::settings::UserSettings,
    window_focus: impl IntoIterator<Item = bool>,
) -> bool {
    if !settings.gameplay.pause_input_when_unfocused {
        return false;
    }
    // Suppress when NO window reports focus. A missing window (headless / between
    // frames) is treated as "not focused" only when the guard is enabled, which is
    // the safe direction for this opt-in.
    !window_focus.into_iter().any(|focused| focused)
}

/// Spawn the persistent primary input participant at boot.
///
/// The participant is the person in front of the controller: it owns the
/// leafwing `ActionState`/`InputMap` and the declared input contexts, exists
/// before any gameplay session (startup cards, launcher), and survives every
/// session teardown/relaunch — device state is never attached to actors or
/// presentation entities. Idempotent by the primary-participant id guard.
pub fn spawn_primary_input_participant(
    mut commands: Commands,
    // The persisted setting is the ONE preset authority (`Option` so headless
    // fixtures without a settings resource fall back to preset 0).
    settings: Option<Res<ambition_persistence::settings::UserSettings>>,
    existing: Query<&InputParticipant>,
    defaults: Option<Res<BindingDefaults>>,
    touch: Option<Res<ambition_input::touch_state::MobileTouchState>>,
) {
    // A future secondary/local participant must not suppress the engine-owned
    // primary seat. Only an existing PRIMARY participant satisfies this boot
    // invariant; multi-participant work will add the other seats explicitly.
    if existing
        .iter()
        .any(|participant| participant.id == ambition_input::ParticipantId::PRIMARY)
    {
        return;
    }
    // The persisted RECIPE, not just its preset: a player who remapped Jump
    // last session must not spend the first frames of this one — the ones
    // before any settings edit marks the resource changed — on the preset's
    // binding.
    let (preset_index, overrides) = settings.map_or_else(
        || (0, Vec::new()),
        |s| {
            (
                s.controls.keyboard_preset_index,
                s.controls.binding_overrides.clone(),
            )
        },
    );
    let recipe = defaults.as_deref().cloned().unwrap_or_default().recipe(PresetId::by_index(preset_index)).with_touch(touch.is_some()).with_overrides(overrides);
    let (map, table) = recipe.resolve();
    commands.spawn((
        InputParticipant::primary(),
        ParticipantContexts::default(),
        ActionState::<InputAction>::default(),
        map,
        table,
        recipe,
        // Burst edge state is participant-local so every seat contributes to
        // the merged control-frame producer.
        SeatSourceEdges::default(),
    ));
}

/// Keep the PRIMARY participant's [`ambition_input::BindingRecipe`] in step
/// with the persisted keyboard preset AND its binding overrides.
///
/// The settings menu writes `UserSettings.controls` — the ONE binding
/// authority — and this is the engine-owned bridge from that data to the
/// seat's declared recipe; `ambition_input::rebuild_maps_from_recipes` then
/// rebuilds the map. The app-side system this replaces (`sync_preset_input_map`)
/// read its participant with `single_mut()`, so a second seat made a preset
/// change reach nobody — and it shipped only in Ambition's own app, so no demo
/// composition had a rebuild path at all.
///
/// One path for both halves. Changing a preset and changing a single
/// binding are the same operation on the recipe, so a remap reaches behaviour,
/// glyphs (`SeatBindings` projects the rebuilt map) and the touch overlay
/// (its `Changed<InputMap>` hook) in the same frame, through the machinery a
/// preset change already proved.
///
/// The primary profile persists in settings. Other participants retain their
/// own recipe overrides. Persistent profiles for those participants are not defined.
pub fn sync_primary_recipe_from_settings(
    settings: Option<Res<ambition_persistence::settings::UserSettings>>,
    mut participants: Query<(&InputParticipant, &mut ambition_input::BindingRecipe)>,
) {
    let Some(settings) = settings else { return };
    if !settings.is_changed() {
        return;
    }
    let id = PresetId::by_index(settings.controls.keyboard_preset_index);
    for (participant, mut recipe) in &mut participants {
        if participant.id != ambition_input::ParticipantId::PRIMARY {
            continue;
        }
        // The game's controls are not a setting; they are
        // `ambition_input::game_controls::apply_game_controls_to_recipes`'s to own.
        // ⭐ THE SCOPE IS NOT A SETTING EITHER. A settings edit changes the
        // PROFILE — which preset, which remaps — and must not quietly hand the
        // primary seat back the keyboard-and-pad shape it had before a match
        // froze its seating. Rebuilding the whole recipe from settings is exactly
        // how the old assumption reasserted itself one frame after being fixed.
        let wanted = ambition_input::BindingRecipe::new(id, recipe.defaults.clone())
            .with_sources(recipe.sources)
            .with_touch(recipe.touch)
            .with_controls(recipe.controls.clone())
            .with_overrides(settings.controls.binding_overrides.clone());
        // Write only on a real change: `Res<UserSettings>` is marked changed
        // by every settings edit, and most of them are not this field.
        if *recipe != wanted {
            *recipe = wanted;
        }
    }
}

/// One physical source's device scope. Split out so the tests pin THIS rule
/// rather than a second copy of it.
fn scope_for_source(
    source: Option<ambition_input::LocalInputSource>,
) -> ambition_input::BindingSources {
    match source {
        Some(ambition_input::LocalInputSource::Keyboard) => {
            ambition_input::BindingSources::KeyboardOnly
        }
        Some(ambition_input::LocalInputSource::Pad(_) | ambition_input::LocalInputSource::Claimed) => {
            ambition_input::BindingSources::GamepadOnly
        }
        Some(ambition_input::LocalInputSource::Shared) => ambition_input::BindingSources::Unified,
        None => ambition_input::BindingSources::GamepadOnly,
    }
}

/// Which devices the seat on `channel` is entitled to hear.
///
/// ⛔ THE FROZEN PLAN OUTRANKS THE GENERIC POLICY, the same rule
/// `assign_local_seat_devices` already applies one layer down. A surface with no
/// roster (launcher, menus, a headless fixture) has declared nothing, and
/// `Unified` is the right answer there — it is only a DECIDED MATCH that knows
/// who claimed what.
fn sources_for_channel(
    roster: Option<&ambition_match::MatchParticipantRoster>,
    channel: ambition_input::ParticipantId,
) -> ambition_input::BindingSources {
    match roster.and_then(|r| r.local_channel_plan().source_for(channel)) {
        Some(source) => scope_for_source(Some(source)),
        // ⛔⛔ NO PLAN YET (a lobby seat nobody has claimed, a menu, a headless
        // fixture). The OLD RULE STILL HOLDS HERE and it is not the same answer
        // for every channel: the primary seat is the one the keyboard drives
        // before anyone declares anything, and an extra seat sharing that one
        // keyboard is not a second player. Returning `Unified` for every
        // unclaimed seat put the keyboard on all of them at once — which broke
        // the lobby exactly the way the frozen-plan bug broke the match, and the
        // existing forward test caught it within a minute.
        None if channel == ambition_input::ParticipantId::PRIMARY => {
            ambition_input::BindingSources::Unified
        }
        None => ambition_input::BindingSources::GamepadOnly,
    }
}

/// Give every HUMAN seat the roster declares an input participant, and take
/// away the ones it no longer declares.
///
/// The roster is the authority on who is playing, so it is the authority on how
/// many seats exist. Deriving seats from connected HARDWARE instead would mean
/// a controller left plugged into a machine silently becomes a second player in
/// every game on it.
///
/// The primary seat is not managed here — it is spawned at boot by
/// [`spawn_primary_input_participant`] and outlives every session, because the
/// launcher needs somebody to drive it before any roster exists.
///
/// ⛔ EXTRA SEATS ARE NOT "THE PAD SEATS". Each seat hears whatever the roster's
/// `LocalChannelPlan` says claimed it — see `sources_for_channel`. The older
/// rule ("a second player on the same keyboard as the first is not a second
/// player") is still true, and the plan is what enforces it: the keyboard
/// appears in the plan at most once.
pub fn seat_input_participants_for_roster(
    mut commands: Commands,
    roster: Option<Res<ambition_match::MatchParticipantRoster>>,
    offer: Option<Res<ambition_input::LocalSeatOffer>>,
    existing: Query<(Entity, &InputParticipant)>,
    settings: Option<Res<ambition_persistence::settings::UserSettings>>,
    defaults: Option<Res<BindingDefaults>>,
    // The retired seat's own rows: its last raw frame and its pending latch.
    mut raw: Option<ResMut<ambition_characters::control::SeatRawFrames>>,
    mut latches: Option<ResMut<ambition_characters::control::SlotControlLatches>>,
) {
    // The persisted preset, so a seat claimed with the KEYBOARD gets the layout
    // its player actually chose rather than preset zero.
    let preset_id = PresetId::by_index(
        settings
            .as_ref()
            .map(|s| s.controls.keyboard_preset_index)
            .unwrap_or(0),
    );
    // CHANNELS, not the SOURCES the roster names. This collected each
    // human seat's `device_slot`, which is a lobby source number and is
    // deliberately sparse — so a couch of two people on pads 1 and 2 spawned
    // participants 1 and 2 beside the boot-time primary, three seats for two
    // channels, and the fighter reading `PlayerSlot(2)` sat in a session that
    // opened handles 0 and 1. The plan is the roster's own
    // dense answer, and it is the same one the session is sized from.
    let mut wanted: Vec<u8> = roster
        .as_ref()
        .map(|roster| {
            roster
                .local_channel_plan()
                .channels_with_sources()
                .map(|(channel, _)| channel.slot())
                .filter(|slot| *slot != ambition_input::ParticipantId::PRIMARY.slot())
                .collect()
        })
        .unwrap_or_default();
    // AND the seats a LOBBY is offering. A character select produces the
    // roster, so it cannot be seated from one: without this, only the primary
    // participant exists while the screen is up and every other panel is a chair
    // nobody can reach. The declaration is a frontend surface's, held only while
    // that surface is up, and the sweep below retires these exactly like a
    // match's.
    if let Some(offer) = offer {
        for slot in 0..offer.seats() {
            if slot != ambition_input::ParticipantId::PRIMARY.slot() && !wanted.contains(&slot) {
                wanted.push(slot);
            }
        }
    }

    for (entity, participant) in &existing {
        if participant.id != ambition_input::ParticipantId::PRIMARY
            && !wanted.contains(&participant.id.slot())
        {
            // The match is over, or this seat left it. A participant with no
            // seat still holds an `ActionState` that keeps writing its slot.
            commands.entity(entity).despawn();
            // Its raw row and pending latch are this producer's too: the
            // commit republishes every raw row, so a row left behind would
            // carry the last edge it wrote past the latch's next drain. A
            // remote, harness or authored producer's row is not this one's.
            let slot = ambition_platformer2d_actor::participant_seat::player_slot_of(participant.id);
            if let Some(raw) = raw.as_deref_mut() {
                raw.set(slot, ambition_platformer2d_core::ControlFrame::default());
            }
            if let Some(latches) = latches.as_deref_mut() {
                latches.reset(slot);
            }
        }
    }

    // ⛔⛔ AND A SEAT THAT ALREADY EXISTS MUST FOLLOW THE PLAN TOO. Seats are
    // spawned while the LOBBY is up, before any roster has declared anything, so
    // every one of them starts on the no-plan default. Setting the scope only at
    // spawn meant the match's frozen plan never reached them: the keyboard player
    // who claimed card two kept the gamepad-only seat the lobby gave them and
    // could not move at all. (`a_pad_claiming_the_first_card...` fails on exactly
    // that, at exactly 0.00px.)
    //
    // ⛔ THE PRIMARY IS NOT EXEMPT EITHER. It is `Unified` before a match decides
    // anything, but a match where BOTH fighters are on pads must leave the
    // keyboard driving NEITHER.
    // ⛔⛔ UNCONDITIONALLY, INCLUDING WHEN THE ROSTER IS GONE. A scope applied
    // only while a roster exists is never RETRACTED: quitting a match left the
    // primary holding the seating that match declared, so a host whose smash
    // seat was on the keyboard came back to the launcher with no pad at all.
    // `sources_for_channel` answers "no plan" with the pre-match default, so
    // this same loop both applies and undoes.
    {
        for (entity, participant) in &existing {
            // ⛔⛔ NOT THE ONES JUST DESPAWNED. The sweep above retires seats the
            // roster no longer declares, and queueing a command against a
            // despawned entity trips Bevy's error handler — which surfaces as a
            // panic inside `bevy_ecs`, nowhere near this line.
            if participant.id != ambition_input::ParticipantId::PRIMARY
                && !wanted.contains(&participant.id.slot())
            {
                continue;
            }
            let sources = sources_for_channel(roster.as_deref(), participant.id);
            commands
                .entity(entity)
                .queue(move |mut entity: EntityWorldMut| {
                    let Some(recipe) = entity.get::<ambition_input::BindingRecipe>() else {
                        return;
                    };
                    if recipe.sources == sources {
                        return;
                    }
                    let recipe = recipe.clone().with_sources(sources);
                    let (map, table) = recipe.resolve();
                    entity.insert((recipe, map, table));
                });
        }
    }

    for slot in wanted {
        let id = ambition_input::ParticipantId(slot);
        if existing.iter().any(|(_, participant)| participant.id == id) {
            continue;
        }
        // ⭐⭐ THE ROSTER'S OWN PLAN DECIDES WHICH DEVICE THIS SEAT HEARS. It was
        // `gamepad_only()` for every non-primary seat, which encoded "player 1
        // is on the keyboard" — so a couch where a PAD claimed card 0 and the
        // KEYBOARD claimed card 1 gave seat 1 no controls at all, while the
        // keyboard went on driving seat 0 as an unintended second controller.
        // `LocalChannelPlan` has recorded the truth since character select; this
        // is the layer that had stopped reading it.
        let recipe = defaults.as_deref().cloned().unwrap_or_default().recipe(preset_id)
            .with_sources(sources_for_channel(roster.as_deref(), id));
        let (map, table) = recipe.resolve();
        commands.spawn((
            InputParticipant::with_id(id),
            ParticipantContexts::default(),
            ActionState::<InputAction>::default(),
            map,
            table,
            recipe,
            SeatSourceEdges::default(),
        ));
    }
}

/// The session lifecycle's context claim: a live gameplay session owns the
/// participant's actions.
///
/// ⛔ [`LiveSessionScope`], the resolver `session_world_exists` uses, and not
/// a restatement of it: a shell-routed host selects its root BY SCOPE, so a
/// retired root that has not been despawned yet is not a candidate. A
/// `roots.single()` here reads that frame as "no session" and drops the claim
/// while the simulation it feeds is authorized. The SESSION is the surface that
/// owns gameplay input, so the claim follows the session — never `GameMode`,
/// never controlled-body presence.
pub fn declare_gameplay_input_context(
    live: LiveSessionScope,
    mut participants: Query<&mut ParticipantContexts, With<InputParticipant>>,
) {
    let session_live = live.get().is_some();
    for mut contexts in &mut participants {
        // Touch the component only when the claim actually moves.
        if contexts.is_declared(GAMEPLAY_CONTEXT) != session_live {
            contexts.sync(
                ContextClaim::capturing(GAMEPLAY_CONTEXT, context_priority::GAMEPLAY),
                session_live,
            );
        }
    }
}

/// Declare the dialogue input context from its authoritative owner.
/// Conversation capture is attributed by `InputOwner`; absent attribution
/// captures nobody. Pause remains separate because it routes menu input rather than a
/// neutral gameplay frame. Another in-session surface declares its own context
/// in the same set (cutscene playback does).
pub fn declare_in_session_input_contexts(
    // `Option`: a missing authority means no conversation rather than an
    // error.
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    mut participants: Query<(&InputParticipant, &mut ParticipantContexts)>,
) {
    // Each seat answers its own conversation, if any (every seat talks in its own).
    #[cfg(feature = "dialogue")]
    let owners: Vec<ambition_input::InputOwner> = conversation
        .as_deref()
        .map(|conversation| conversation.conversations().map(|live| live.input_owner).collect())
        .unwrap_or_default();
    #[cfg(not(feature = "dialogue"))]
    let owners: Vec<ambition_input::InputOwner> = Vec::new();
    for (participant, mut contexts) in &mut participants {
        let in_dialogue = owners.iter().any(|owner| owner.accepts(participant.id));
        // Touch the component only when a claim actually moves, so a quiet
        // frame is not a change-detection event for every reader downstream.
        if contexts.is_declared(DIALOGUE_CONTEXT) != in_dialogue {
            contexts.sync(
                ContextClaim::capturing(DIALOGUE_CONTEXT, context_priority::DIALOGUE),
                in_dialogue,
            );
        }
    }
}

/// Toggle player-trail emission from the logical input action.
///
/// The physical key or button belongs to `KeyboardPreset::input_map`; this bridge
/// only consumes the semantic `InputAction` and flips the simulation resource
/// that the trail system reads.
pub fn toggle_player_trail_emission_from_actions(
    mode: Res<State<GameMode>>,
    active_context: Res<SeatInputContexts>,
    player_input: Query<(
        &InputParticipant,
        &ActionState<InputAction>,
    )>,
    enabled: Option<ResMut<ambition_platformer2d_actor::avatar::trail::PlayerTrailEnabled>>,
) {
    // The participant exists at the launcher too; only a session that owns
    // input (and is actually in a gameplay mode) may consume the toggle.
    if !active_context.primary().gameplay_owned() || !mode.get().allows_gameplay() {
        return;
    }
    let Some(mut enabled) = enabled else {
        return;
    };
    let Some(actions) = player_input
        .iter()
        .find(|(participant, _)| participant.id == ambition_input::ParticipantId::PRIMARY)
        .map(|(_, actions)| actions)
    else {
        return;
    };
    if actions.just_pressed(&ambition_input::verbs::TRAIL_TOGGLE) {
        enabled.enabled = !enabled.enabled;
    }
}

/// One seat's source history: analog edges and the pad modifier toggle
/// used to build its gameplay frame.
///
/// It follows the PHYSICAL samples, not gameplay delivery. A control held
/// while gameplay input is captured resumes held, not newly pressed, and a
/// release and press entirely inside the capture do not leak a press on
/// return. A sample that observes nothing (the zeroed state of a rebind, or
/// a window that delivers nothing while unfocused) is not a release: it
/// leaves the history to be seeded by the next valid sample, which then
/// carries no press of its own, as `swallow_the_rebinds_own_edges` does for
/// buttons.
///
/// Every seat carries its own on its participant entity, seat zero included.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct SeatSourceEdges {
    edges: ambition_persistence::settings::GameplayEdgeState,
    modifier: PadModifierLatch,
    /// The verb buttons pressed while a menu or a conversation owned the seat,
    /// and not let go since: each press belongs to that surface to its end. A
    /// button held from before the surface opened is not here, so a run goes on
    /// after a pause.
    surface_presses: u32,
    /// No valid sample since the last invalid one.
    resync: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct PadModifierLatch {
    pad: Option<Entity>,
    down: bool,
    on: bool,
    held: bool,
    resync: bool,
}

impl PadModifierLatch {
    fn read(
        &mut self,
        pad: Option<Entity>,
        down: bool,
        held: bool,
        gameplay: bool,
        valid: bool,
    ) -> (bool, bool) {
        if self.pad != pad {
            *self = Self {
                pad,
                down,
                resync: true,
                ..default()
            };
        }
        if !valid {
            self.resync = true;
            return (self.on || held, false);
        }
        let resync = std::mem::take(&mut self.resync);
        if gameplay && !resync && down && !self.down {
            self.on = !self.on;
        }
        let next = self.on || held;
        let pressed = !resync && next && !self.held;
        self.down = down;
        self.held = next;
        (next, pressed)
    }
}

/// Read the same bindings and input cache as Leafwing. Pad controls toggle;
/// keyboard and virtual controls retain their hold behavior.
fn modifier_sources(
    map: Option<&InputMap<InputAction>>,
    store: Option<&leafwing_input_manager::user_input::updating::CentralInputStore>,
    pads: &mut Query<Entity, With<Gamepad>>,
) -> Option<(Option<Entity>, bool, bool)> {
    let (map, store) = (map?, store?);
    let pad = map.gamepad().unwrap_or_else(|| {
        leafwing_input_manager::user_input::gamepad::find_gamepad(Some(pads.reborrow()))
    });
    let connected = pads.contains(pad).then_some(pad);
    let mut down = false;
    let mut held = false;
    for input in map
        .get_buttonlike(&ambition_input::verbs::MODIFIER)
        .into_iter()
        .flatten()
    {
        let pressed = input.pressed(store, pad);
        if ambition_input::gamepad_button_of(input.as_ref()).is_some() {
            down |= connected.is_some() && pressed;
        } else {
            held |= pressed;
        }
    }
    Some((connected, down, held))
}

impl SeatSourceEdges {
    /// Follow a sample that reaches no gameplay. `valid` is whether it
    /// observed the device at all.
    fn observe(
        &mut self,
        actions: &ActionState<InputAction>,
        filters: ambition_input::ControlFilters,
        valid: bool,
    ) {
        if valid {
            let (frame, next) = read_gameplay_control_frame_with_settings(actions, filters, self.edges);
            self.edges = next;
            self.resync = false;
            self.surface_presses = (self.surface_presses | frame.buttons.pressed) & frame.buttons.held;
        } else {
            self.resync = true;
        }
    }

    /// The gameplay frame of this sample, and the history after it.
    fn read(
        &mut self,
        actions: &ActionState<InputAction>,
        filters: ambition_input::ControlFilters,
        valid: bool,
    ) -> ambition_platformer2d_core::ControlFrame {
        if !valid {
            self.resync = true;
            return read_gameplay_control_frame_with_settings(actions, filters, self.edges).0;
        }
        // Seeding is folding the sample once: read against the seeded history,
        // a control already held is held, not newly pressed.
        let from = if std::mem::take(&mut self.resync) {
            read_gameplay_control_frame_with_settings(actions, filters, self.edges).1
        } else {
            self.edges
        };
        let (mut frame, next) = read_gameplay_control_frame_with_settings(actions, filters, from);
        self.edges = next;
        if self.surface_presses != 0 {
            // Its release is the surface's too: a blink goes off on the release.
            let still_held = self.surface_presses & frame.buttons.held;
            frame.buttons.pressed &= !self.surface_presses;
            frame.buttons.held &= !self.surface_presses;
            frame.buttons.released &= !self.surface_presses;
            self.surface_presses = still_held;
        }
        frame
    }
}

/// EVERY SEAT'S CONTROL FRAME, DECIDED IN ONE PLACE. (C4 couch versus)
///
/// there were TWO of these and they had drifted six ways — seat zero's own producer and
/// this one, registered adjacently under a comment claiming they were interchangeable.
///
/// the FILTERS row moved seat zero, deliberately. Filtering is per PAD and
/// bindings are shared — a deadzone is a fact about the stick in somebody's
/// hands — and seat zero predated that rule. `filters_for_seat` falls back to
/// the machine-wide sliders when no device detector exists, so a headless
/// fixture is unchanged.
///
/// While gameplay input is captured, each seat retains its menu controls.
/// Menu edges stay in the latch until a simulation tick consumes them.
///
/// ✔ Latched. Every seat's frame folds into `SlotControlLatches` on the FEEL clock and drains
/// on the TICK clock, so a tap that opens and closes between two ticks reaches the sim.
///
/// ⛔ GATED, and it was the one system in this module that was NOT. The module
/// header states the rule -- *"All gated behind the `input` feature except the
/// context claim"* -- `schedule/mod.rs` already re-exports it under the gate,
/// and its sibling `project_primary_menu_frame` carries the
/// attribute. Without it `--no-default-features` failed with seven errors, all
/// of them in this one body: `ActionState`,
/// `InputAction`, `SeatSourceEdges` and the four
/// `ambition_input` readers are every one of them behind `input` at the `use`
/// site. Found by the exhaustive plan 2026-09-03; nothing but that lane builds
/// this crate without its defaults.
pub fn populate_seat_control_frames(
    parties: Query<(&ambition_platformer2d_session::party_travel::PartyTravel,
        &ambition_platformer2d_session::participants::SessionParticipants),
        With<ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>>,
    mode: Res<State<GameMode>>,
    // Whether a conversation stops the world for everybody. Default `false`
    // ; an experience that wants the modal beat sets it.
    dialogue_policy: Option<Res<DialogueStopsTheWorld>>,
    active_context: Res<SeatInputContexts>,
    menu_frames: Option<Res<ambition_input::SeatMenuFrames>>,
    user_settings: Res<ambition_persistence::settings::UserSettings>,
    // Which pad each seat is holding, so its FILTERING is that pad's. Optional
    // for the same reason every device resource here is: a headless fixture
    // installs no detector, and absent, every seat falls back to the
    // machine-wide values — which is what it did for all of them before.
    devices: Option<Res<ambition_input::SeatActiveDevices>>,
    input_store: Option<Res<leafwing_input_manager::user_input::updating::CentralInputStore>>,
    mut pads: Query<Entity, With<Gamepad>>,
    mut seats: Query<(
        &InputParticipant,
        &ActionState<InputAction>,
        &mut SeatSourceEdges,
        // The map was rewritten this frame and the action state zeroed: this
        // sample observed nothing.
        Has<ambition_input::Rebound>,
        Option<&InputMap<InputAction>>,
    )>,
    // EVERY SEAT'S DESTINATION, and there is only one now. A raw frame goes here to be shaped;
    // the commit stage folds it into that seat's latch after every shaping stage has run.
    mut raw: ResMut<ambition_characters::control::SeatRawFrames>,
    // The one evaluation of the frame-mode policy; simulation reads this table.
    mut seat_modes: ResMut<ambition_characters::control::SeatControlFrameModes>,
    (mut latches, mut activity): (
        Option<ResMut<ambition_characters::control::SlotControlLatches>>,
        Option<ResMut<ambition_characters::control::SeatActivityPresses>>,
    ),
    // That is the shape this fork kept producing: not two implementations, one implementation
    // with one caller.
    windows: Query<&Window>,
) {
    // THIS SEAT'S context, not the primary's. Reading one folded answer here is what made a
    // per-seat surface inexpressible: seat N declaring a claim could not reach this router, and
    // seat 0 declaring one silently took gameplay away from everybody else. `mode` stays global on
    // purpose — the world being paused is not a per-seat fact. `stops_the_world`, not
    // `allows_gameplay`. Whether this seat's input routes is the CONTEXT's answer, checked per
    // seat below; this asks only whether the world is running at all.
    // An unfocused window that suppresses input observes nothing: its samples
    // are not releases.
    let observing = !input_suppressed_by_unfocus(&user_settings, windows.iter().map(|w| w.focused));
    let world_running = !mode
        .get()
        .stops_the_world(dialogue_policy.map(|p| *p).unwrap_or_default())
        && observing;
    for (participant, actions, mut history, rebound, map) in &mut seats {
        let menu = menu_frames.as_deref().map(|frames| frames.for_seat(participant.id.slot()));
        let opens_menu = menu.is_some_and(|frame| frame.start || frame.inventory || frame.map);
        let gameplay = world_running && active_context.gameplay_owned(participant.id.slot()) && !opens_menu;
        if rebound {
            history.modifier = PadModifierLatch {
                resync: true,
                ..default()
            };
        }
        let modifier = modifier_sources(map, input_store.as_deref(), &mut pads)
            .map(|(pad, down, held)| {
                history.modifier.read(pad, down, held, gameplay, observing && !rebound)
            });
        // through the SEAM rather than by arithmetic (R5). This line is the
        // exact shape the reviewer asked new code to stop writing — a bare
        // `PlayerSlot(id.slot())` asserts the two numberings are the same thing,
        // and they are two lifecycles that happen to agree today.
        let slot = ambition_platformer2d_actor::participant_seat::player_slot_of(participant.id);
        // ⛔⛤ **THE FRAME-MODE POLICY IS RESOLVED HERE, AT CAPTURE, AND NOWHERE
        // ELSE.** It is published BEFORE the `!gameplay` early-out on purpose: a
        // paused seat still has a preference, and a row that went stale while the
        // world was stopped would be read by the first tick after it resumes.
        // Three simulation systems used to evaluate
        // `settings.gameplay.resolved_movement_frame_mode()` themselves, which
        // put an App-local, menu-mutable resource inside deterministic
        // simulation — see `SeatControlFrameModes`.
        //
        // ⚠ **EVERY SEAT GETS THE MACHINE-WIDE VALUE, WHICH IS WHAT THEY GOT
        // BEFORE.** Unlike the deadzone below, the frame mode has no per-seat
        // source to read yet; the three readers each asked the one global
        // setting. So this is the same answer in a per-seat table, and the table
        // is the seam a per-seat (or per-peer) source plugs into.
        let party = parties.single().ok();
        let preference = party.filter(|(party, admitted)|
            party.rules().accept_preferences && party.rules().leader == slot
                && party.contains(admitted, slot))
            .map(|_| ambition_platformer2d_core::party_controls::PartyControlPreference::new(
                user_settings.gameplay.party_travel, user_settings.gameplay.party_return))
            .unwrap_or_default();
        let can_return = party.is_some_and(|(party, admitted)|
            party.rules().return_to_leader && party.rules().leader != slot
                && party.contains(admitted, slot));
        let modes = user_settings.gameplay.control_frame_modes();
        seat_modes.set(slot, modes);
        // NOT the machine-wide sliders. A couch seat cannot reach the settings screen — it
        // belongs to the primary — so reading their hand-tuned deadzone here meant player two's
        // drifty 360 pad ran on whatever suited player one's DualSense. A deadzone is a fact
        // about the stick in somebody's hands.
        let filters = filters_for_seat(&user_settings, devices.as_deref(), participant.id.slot());
        if !gameplay {
            // The history keeps following the device; the gameplay edges of
            // this sample go nowhere (the latch suppression below).
            history.observe(actions, filters, observing && !rebound);
            // Each seat retains its menu controls while gameplay input is captured.
            let mut paused_frame = read_menu_control_frame(actions);
            if let Some(menu) = menu {
                paused_frame.start_pressed = menu.start;
                let cutscene = active_context.for_seat(participant.id.slot()).allows(CUTSCENE_CONTEXT);
                paused_frame.confirm_pressed = cutscene && menu.select;
                paused_frame.cancel_held = cutscene && menu.back_held;
            } else if map.is_some() {
                paused_frame.start_pressed = false;
                paused_frame.confirm_pressed = false;
                paused_frame.cancel_held = false;
            }
            paused_frame.control_frame_modes = modes;
            paused_frame.party_preference = preference;
            // The supply is interrupted (IN5): a continuation that needs it
            // is withdrawn, on the latchless road as on the latch's.
            paused_frame.input_interrupted = true;
            // An activity has the seat's input while its body sits, so its
            // presses are made here and on no other branch.
            if let Some(activity) = activity.as_deref_mut() {
                paused_frame.activity = activity.take(slot);
            }
            raw.set(slot, paused_frame);
            // Menu edges must survive rendered frames with no simulation tick.
            // Gameplay edges and held movement must not cross the capture boundary.
            if let Some(latches) = latches.as_deref_mut() {
                latches.suppress_gameplay(slot);
            }
            continue;
        }
        // The activity ended before its last press was taken.
        if let Some(activity) = activity.as_deref_mut() {
            activity.take(slot);
        }
        let mut next_frame = history.read(actions, filters, !rebound);
        if map.is_some() || menu.is_some() {
            next_frame.start_pressed = menu.is_some_and(|menu| menu.start);
            next_frame.confirm_pressed = false;
            next_frame.cancel_held = false;
        }
        if let Some((held, pressed)) = modifier {
            next_frame.set_held(ControlButton::MODIFIER, held);
            next_frame.set_pressed(ControlButton::MODIFIER, pressed);
        }
        // ⛔⛤ STAMPED ONTO THE FRAME, which is what makes it deterministic. The
        // table below is still written for anything that wants to ask the
        // CURRENT policy; what a body resolves a gesture with now travels with
        // the input GGRS replays, so a resimulation of frame N cannot read a
        // preference the settings screen changed since.
        next_frame.control_frame_modes = modes;
        next_frame.party_preference = preference;
        next_frame.return_to_leader_pressed &= can_return;
        // THE ASYMMETRY IS GONE: every seat's raw frame lands in one table, and the shaping
        // stages run over it before anything is committed.
        raw.set(slot, next_frame);
    }
}

/// COMMIT EVERY SEAT'S SHAPED FRAME, once the shaping stages have all run.
///
/// Anything that ran after it would be shaping the frame the latch has already taken, which
/// under GGRS means each peer deriving a flag from its own wall clock.
///
/// it replaces `accumulate_control_frame_latch`, which folded exactly one
/// seat's shaped frame in — because exactly one seat had anywhere for shaping to
/// happen.
pub fn commit_seat_raw_frames(
    raw: Res<ambition_characters::control::SeatRawFrames>,
    latches: Option<ResMut<ambition_characters::control::SlotControlLatches>>,
) {
    // `Option`, because the host registers this unconditionally and a
    // frame-stepped composition installs no latch. There it is
    // `publish_seat_controls_when_nobody_else_does` in the sim that commits.
    let Some(mut latches) = latches else {
        return;
    };
    for (slot, frame) in raw.seats() {
        latches.accumulate(slot, frame);
    }
}


/// TICK clock: publish EVERY seat's latched frame.
///
/// Not during a REPLAY pass. Under a rollback host the sim schedule is the
/// GGRS schedule, and a resimulated tick re-runs it. Draining a latch there
/// would CONSUME fresh device input on a frame that is supposed to be replaying
/// history — the second drain finds it empty and the seat goes neutral on the
/// replayed tick but not the original, which is a desync the sim itself
/// manufactures.
///
/// The primary seat has no equivalent hazard because GGRS overwrites
/// `ControlFrame` from the session's confirmed inputs after it drains.
pub fn publish_latched_slot_controls(
    replay: Option<Res<ambition_platformer2d_shared_tangle::schedule::SimulationReplayState>>,
    mut latches: ResMut<ambition_characters::control::SlotControlLatches>,
    mut slots: ResMut<ambition_characters::control::SlotControls>,
) {
    if replay.is_some_and(|replay| replay.replaying_history) {
        return;
    }
    for slot in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
        let slot = ambition_characters::control::PlayerSlot(slot as u8);
        slots.set(slot, latches.take(slot));
    }
}

/// MIRROR SEAT ZERO'S CONFIRMED FRAME INTO THE GLOBAL `ControlFrame`.
///
/// Shaping happens in `SeatRawFrames` now; what is left of this resource is a READ-ONLY MIRROR of
/// what seat zero actually received, for the consumers that legitimately want it: the forensic
/// trace codec, the harness's action encoder, and the diagnostics that ask whether a driver wrote
/// to the wrong seam.
///
/// Drive input with `drive_slot_frame`.
pub fn mirror_primary_slot_to_control_frame(
    slots: Res<ambition_characters::control::SlotControls>,
    mut frame: ResMut<ControlFrame>,
) {
    *frame = slots.get(ambition_characters::control::PlayerSlot::PRIMARY);
}

/// Install the roster-driven seating pair, ordered.
///
/// Extra local seats come and go with the match roster, so unlike the primary they
/// are a per-frame reconciliation rather than a boot-time spawn. `Collect` because
/// a seat is a device source: it has to exist before bindings resolve anything for
/// it.
///
/// The seating is frozen from the ROSTER before the seats it describes
/// materialize, so nothing downstream sees a frame where participants exist and the
/// topology does not — which is why the two are CHAINED and not merely co-located.
///
/// ⭐ THE ORDER IS THIS CRATE'S FACT, NOT THE COMPOSITION'S. Both systems live
/// here and `ambition_input` is a dependency of this crate, so nothing about this
/// arrangement needs a host to know it. A composition that called
/// `add_systems` itself would be re-deciding, every time, something only this
/// module can be wrong about.
pub fn install_roster_seating(app: &mut bevy::prelude::App) {
    use bevy::prelude::IntoScheduleConfigs;
    app.add_systems(
        bevy::prelude::Update,
        (
            freeze_local_seating_for_the_decided_match,
            seat_input_participants_for_roster,
        )
            .chain()
            .in_set(ambition_input::InputSet::Collect),
    );
}

/// Install the frame-to-tick latch drain, in the sim phase and order it belongs to.
///
/// ⭐ THE SAME ARGUMENT [`install_roster_seating`] MAKES, one seam over. The
/// system, the phase (`Platformer2dSimulationPhase::PlayerInput`) and the
/// `ambition_input::InputSet::Route` edge it must precede are all THIS crate's
/// facts: the latch and its destination are `ambition_characters::control`'s, the
/// phase enum is ours, and `ambition_input` is a dependency. A composition that
/// spelled the three out was re-deciding, every time, something only this module
/// can be wrong about — and `ambition_platformer2d_host` spelled all three,
/// including reaching for `app.sim_schedule()` to do it.
///
/// ⛔ THE FIXED-TICK CONDITION RIDES ALONG, and it is not the composition's
/// either: a variable-timestep host has no tick edge for a latch to publish ON,
/// and `capture_latched_local_input` drains the same latches at `ReadInputs`
/// where a rollback host asks. Leaving the condition at the call site made the
/// installer look optional when what is conditional is the SCHEDULE, not the
/// choice.
pub fn install_latched_slot_publication(app: &mut bevy::prelude::App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
    use bevy::prelude::IntoScheduleConfigs;
    if !app.sim_is_fixed_tick() {
        return;
    }
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        publish_latched_slot_controls
            .in_set(crate::input_sampling::LocalInputPublication)
            .in_set(
                ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput,
            )
            .before(ambition_input::InputSet::Route),
    );
}

/// Bridge keyboard/gamepad/menu-wheel input into the device-agnostic menu frame.
///
/// Menu systems should read this resource instead of reading raw
/// `ActionState<InputAction>`. Keyboard, gamepad, and virtual touch controls
/// are already unified in the participant's action state; mouse-wheel and
/// pointer-drag gestures add their scroll contribution before consumers run.
pub fn project_primary_menu_frame(
    frames: Res<ambition_input::SeatMenuFrames>,
    mut menu_frame: ResMut<MenuControlFrame>,
    user_settings: Res<ambition_persistence::settings::UserSettings>,
    mut mouse_wheel: MessageReader<MouseWheel>,
    windows: Query<&Window>,
) {
    let enabled = !input_suppressed_by_unfocus(&user_settings, windows.iter().map(|window| window.focused));
    let mut next = frames.for_seat(ambition_input::ParticipantId::PRIMARY.slot());
    for event in mouse_wheel.read() {
        if enabled { next.scroll_y += event.y; }
    }
    *menu_frame = next;
}

/// Read each physical control through the same cache as Leafwing.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MenuButtonSources<'w, 's> {
    store: Option<Res<'w, leafwing_input_manager::user_input::updating::CentralInputStore>>,
    pages: Option<Res<'w, ambition_input::MenuShortcutPages>>,
    pads: Query<'w, 's, Entity, With<Gamepad>>,
    devices: Query<'w, 's, &'static Gamepad>,
}

impl MenuButtonSources<'_, '_> {
    fn resolve(&mut self, actions: &ActionState<InputAction>,
        map: Option<Ref<InputMap<InputAction>>>,
        contexts: Option<&ParticipantContexts>, table: Option<Ref<BindingTable>>, history: &mut ambition_input::ContextualButtonHistory,
        enabled: bool, frame: &mut MenuControlFrame)
    {
        // ActionState-only fixtures provide semantic edges without a device map.
        let Some(map) = map else {
            if !enabled { *frame = MenuControlFrame::default(); }
            return;
        };
        let Some(store) = self.store.as_deref() else {
            *frame = MenuControlFrame::default();
            return;
        };
        let pad = map.gamepad().unwrap_or_else(|| {
            leafwing_input_manager::user_input::gamepad::find_gamepad(Some(self.pads.reborrow()))
        });
        let route = ambition_input::ButtonRoute::from_contexts(contexts);
        let pages = self.pages.as_deref().copied().unwrap_or_default();
        let table_changed = table.as_ref().is_some_and(|table| table.is_changed());
        let fallback;
        let table = match table.as_deref() {
            Some(table) => table,
            None => { fallback = BindingTable::from_action_map(&map); &fallback }
        };
        let device = self.devices.get(pad).ok();
        history.sample(table, actions, store, pad, device, route, map.is_changed() || table_changed, enabled, pages, frame);
    }
}

/// Which filters apply to the stick in THIS seat's hands.
///
/// `None` — a headless fixture with no device tracking — reads the machine-wide
/// sliders, which is the honest answer when nothing is known about the device.
fn filters_for_seat(
    settings: &ambition_persistence::settings::UserSettings,
    devices: Option<&ambition_input::SeatActiveDevices>,
    slot: u8,
) -> ambition_input::ControlFilters {
    match devices {
        Some(devices) => ambition_input::ControlFilters::for_pad(
            &settings.controls,
            devices.gamepad_style_for(slot),
        ),
        None => ambition_input::ControlFilters::from_settings(&settings.controls),
    }
}

/// One decode, so the global menu frame and every seat's frame agree.
pub fn decode_menu_frame(
    actions: &ActionState<InputAction>,
    menu_input_state: &mut MenuInputState,
    user_settings: &ambition_persistence::settings::UserSettings,
    // RESOLVED by the caller, which is the only place that knows the seat.
    // Passing `UserSettings` alone is what made every seat share one deadzone:
    // this function cannot ask "whose stick is this" and should not try.
    filters: ambition_input::ControlFilters,
    wall_dt: f32,
) -> MenuControlFrame {
    let edge_up = actions.just_pressed(&InputAction::MenuNavigateUp);
    let edge_down = actions.just_pressed(&InputAction::MenuNavigateDown);
    let edge_left = actions.just_pressed(&InputAction::MenuNavigateLeft);
    let edge_right = actions.just_pressed(&InputAction::MenuNavigateRight);

    let raw = actions.clamped_axis_pair(&InputAction::MenuStick);
    // the seat's OWN deadzone, not the machine-wide slider. A couch seat
    // cannot reach the settings screen — it belongs to the primary — so reading
    // that slider here meant player two's pad was filtered by whatever suited
    // player one's.
    let (sx, sy) = ambition_persistence::settings::ControlSettings::apply_deadzone(
        raw.x,
        raw.y,
        filters.left_stick_deadzone,
    );
    let analog_dir = analog_to_dir(sx, sy, 0.5);

    let input = menu_input_state.step(
        edge_up,
        edge_down,
        edge_left,
        edge_right,
        analog_dir,
        actions.just_pressed(&InputAction::MenuSelect),
        actions.just_pressed(&InputAction::MenuBack),
        actions.just_pressed(&InputAction::Start),
        wall_dt,
        user_settings.controls.menu_repeat_initial_delay,
        user_settings.controls.menu_repeat_interval,
    );
    let mut next = MenuControlFrame::from_menu_input(input);
    next.select_held = actions.pressed(&InputAction::MenuSelect);
    next.back_held = actions.pressed(&InputAction::MenuBack);
    next.inventory = actions.just_pressed(&InputAction::Inventory);
    next.map = actions.just_pressed(&InputAction::Map);
    // Paged-menu page-turn bumpers (Fix 2): just-pressed edge so one bumper tap
    // turns exactly one page, independent of the arrow/d-pad item cursor.
    next.page_left = actions.just_pressed(&InputAction::MenuPageLeft);
    next.map_zoom_in = actions.just_pressed(&InputAction::MenuMapZoomIn);
    next.map_zoom_out = actions.just_pressed(&InputAction::MenuMapZoomOut);
    next.map_home = actions.just_pressed(&InputAction::MenuMapHome);
    next.map_places = actions.just_pressed(&InputAction::MenuMapPlaces);
    next.map_search = actions.just_pressed(&InputAction::MenuMapSearch);
    next.map_star = actions.just_pressed(&InputAction::MenuMapStar);
    next.map_places_held = actions.pressed(&InputAction::MenuMapPlaces);
    next.page_right = actions.just_pressed(&InputAction::MenuPageRight);
    // THE STICK'S HELD DEFLECTION — see `MenuControlFrame::analog`. Everything
    // above is an EDGE, which is what a list wants and what a free cursor
    // cannot be built from; this is the same stick, undecided, so a screen that
    // wants to roam can integrate it.
    //
    // the deadzoned pair, not the raw one. `sx`/`sy` have already been
    // through the SEAT's own deadzone a few lines up, so a drifting stick that
    // cannot pick a `MenuDir` cannot creep a cursor either — one filter, one
    // answer, and the two can never disagree about whether the stick is idle.
    //
    // ⛔⛔ AND THE HELD D-PAD IS NOT FOLDED IN. It was, and that is what made a
    // pointer and a list indistinguishable downstream: a direction EDGE implies
    // the same direction is held on that frame, so the select screen snapped to
    // a portrait and then roamed away from it on the very next frame. The d-pad
    // and the arrow keys already speak through `up`/`down`/`left`/`right` with
    // repeat, which is the whole vocabulary a list navigator needs.
    //
    // `sy` is negated. A stick reports `+y` UP and `analog` is screen space,
    // where `+y` is DOWN.
    next.direction_pressed = edge_up || edge_down || edge_left || edge_right;
    next.elapsed = wall_dt;
    next.analog = bevy::math::Vec2::new(sx, -sy).clamp_length_max(1.0);
    next
}

/// Fill one menu frame PER SEAT.
///
/// The global [`MenuControlFrame`] folds every participant into one answer via
/// `single()`, which is right for a pause menu and useless for a character
/// select screen: four people navigating four cursors need four frames, and the
/// question "who pressed lock-in" has no answer in a folded one.
///
/// Repeat state is per seat too.
pub fn populate_seat_menu_frames(
    // The clock of the drawn frame: this runs once for each one, not for each
    // simulation step.
    time: Option<Res<Time>>,
    // the whole point of a per-seat frame: each seat's stick is filtered by
    // the pad actually in that seat's hands.
    devices: Option<Res<ambition_input::SeatActiveDevices>>,
    participants: Query<(
        &InputParticipant,
        &ActionState<InputAction>,
        Option<Ref<InputMap<InputAction>>>,
        Option<&ParticipantContexts>,
        Option<Ref<BindingTable>>,
        Has<BindingRecipe>,
    )>,
    mut button_sources: MenuButtonSources,
    mut histories: Local<std::collections::BTreeMap<u8, ambition_input::ContextualButtonHistory>>,
    mut frames: ResMut<ambition_input::SeatMenuFrames>,
    mut states: Local<std::collections::BTreeMap<u8, MenuInputState>>,
    user_settings: Res<ambition_persistence::settings::UserSettings>,
    windows: Query<&Window>,
) {
    frames.clear();
    let enabled = !input_suppressed_by_unfocus(&user_settings, windows.iter().map(|w| w.focused));
    let wall_dt = time.as_deref().map_or(0.0, Time::delta_secs);
    // Sorted by slot so the order this writes in is the order it reads in — a
    // menu whose seats resolve in query order is a menu that resolves
    // differently between runs (ADR 0023).
    let mut rows: Vec<_> = participants
        .iter()
        .map(|(participant, actions, map, contexts, table, has_recipe)| (participant.id.slot(), actions, map, contexts, table, has_recipe))
        .collect();
    rows.sort_by_key(|(slot, ..)| *slot);
    histories.retain(|slot, _| rows.iter().any(|row| row.0 == *slot));
    states.retain(|slot, _| rows.iter().any(|row| row.0 == *slot));
    for (slot, actions, map, contexts, table, has_recipe) in rows {
        let state = states.entry(slot).or_default();
        let filters = filters_for_seat(&user_settings, devices.as_deref(), slot);
        let mut scratch = MenuInputState::default();
        let mut frame = decode_menu_frame(actions, &mut scratch, &user_settings, filters, 0.0);
        let physical = map.is_some();
        if has_recipe && table.is_none() {
            // A recipe-backed seat must have its effective table. Do not
            // reconstruct policy from its union acquisition map.
            frame = MenuControlFrame::default();
        } else {
            button_sources.resolve(actions, map, contexts, table, histories.entry(slot).or_default(), enabled, &mut frame);
        }
        if physical {
            frame.elapsed = wall_dt;
            // Only a list repeats a held digital direction.
            let dir = analog_to_dir(frame.analog.x, -frame.analog.y, 0.5);
            let list_dir = match frame.list_direction.signum() {
                -1 => Some(ambition_input::MenuDir::Up),
                1 => Some(ambition_input::MenuDir::Down),
                _ => None,
            };
            let repeated = state.step(frame.up, frame.down, frame.left, frame.right, list_dir.or(dir),
                frame.select, frame.back, frame.start, wall_dt,
                user_settings.controls.menu_repeat_initial_delay, user_settings.controls.menu_repeat_interval);
            if !(frame.start || frame.inventory || frame.map) {
                if list_dir.is_some() {
                    frame.list_direction = i8::from(repeated.down) - i8::from(repeated.up);
                } else {
                    frame.up = repeated.up;
                    frame.down = repeated.down;
                }
                frame.left = repeated.left;
                frame.right = repeated.right;
            }
        } else if !has_recipe {
            frame = decode_menu_frame(actions, state, &user_settings, filters, wall_dt);
            if !enabled { frame = MenuControlFrame::default(); }
        } else {
            frame = MenuControlFrame::default();
        }
        frames.set(slot, frame);
    }
}

#[cfg(test)]
mod focus_gate_tests {
    use ambition_platformer2d_core::ControlButton;
    use super::{
        declare_gameplay_input_context,
        input_suppressed_by_unfocus, spawn_primary_input_participant,
    };
    use ambition_input::{
        resolve_active_input_context, InputParticipant, MenuControlFrame, ParticipantContexts,
        ParticipantId, InputAction, SeatInputContexts,
    };
    use ambition_persistence::settings::UserSettings;
    use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, SessionScopeId};
    use bevy::prelude::*;
    use leafwing_input_manager::prelude::{ActionState, InputMap};

    #[test]
    fn the_participant_spawns_once_and_owns_device_state() {
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.add_systems(Update, spawn_primary_input_participant);

        app.update();
        app.update();

        let mut participants = app
            .world_mut()
            .query_filtered::<Entity, With<InputParticipant>>();
        let all: Vec<Entity> = participants.iter(app.world()).collect();
        assert_eq!(all.len(), 1, "the spawn is idempotent across frames");
        let participant = all[0];
        assert!(
            app.world()
                .entity(participant)
                .contains::<ActionState<InputAction>>(),
            "the participant owns the leafwing action state"
        );
        assert!(
            app.world()
                .entity(participant)
                .contains::<InputMap<InputAction>>(),
            "the participant owns the active input map"
        );
    }

    /// A preset change reaches EVERY seat's recipe-derived map, not "the" seat.
    ///
    /// The app-side resync this replaced read its participant with
    /// `single_mut()`, so the moment a second seat existed a preset change
    /// silently reached nobody. The engine path is per-recipe: the primary's
    /// map follows the persisted preset, and a couch seat's gamepad-only map
    /// is not touched by what the keyboard player picked.
    #[test]
    fn a_preset_change_reaches_the_primary_beside_a_second_seat() {
        use ambition_input::{ActionBindings, PhysicalControl};
        use ambition_match::{ControllerBinding, MatchParticipant, MatchParticipantRoster};

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.insert_resource(UserSettings::default());
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                super::seat_input_participants_for_roster,
                super::sync_primary_recipe_from_settings,
                ambition_input::rebuild_maps_from_recipes,
            )
                .chain(),
        );
        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    // ⭐ THE KEYBOARD, because this fixture is about a KEYBOARD
                    // preset reaching the primary's map. It declared `Pad(0)`
                    // here until 2026-08-25, when a seat's device scope started
                    // following the roster — under which an all-pad roster means
                    // the primary has no keyboard bindings at all, and a keyboard
                    // preset has nowhere to land. That is correct behaviour, and
                    // this fixture was quietly asking for the opposite.
                    source: ambition_input::LocalInputSource::Keyboard,
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(1),
                }),
            ],
            ..Default::default()
        });
        app.update();
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0, 1], "two seats exist");

        app.world_mut()
            .resource_mut::<UserSettings>()
            .controls
            .keyboard_preset_index = 1; // wasd_jkl
        app.update();

        let mut maps = app.world_mut().query::<(
            &InputParticipant,
            &InputMap<InputAction>,
        )>();
        for (participant, map) in maps.iter(app.world()) {
            let bindings = ActionBindings::from_map(map);
            if participant.id == ParticipantId::PRIMARY {
                assert_eq!(
                    bindings
                        .label(&ambition_input::verbs::JUMP)
                        .as_deref(),
                    Some("Space"),
                    "the primary's live map follows the preset (WASD binds Jump to Space)"
                );
            } else {
                assert!(
                    !bindings
                        .controls(&ambition_input::verbs::JUMP)
                        .iter()
                        .any(|control| matches!(control, PhysicalControl::Key(_))),
                    "a couch seat's map binds no key, whatever preset the keyboard player picked"
                );
            }
        }
    }

    /// Changing ONE binding reaches behaviour and glyphs in the same frame,
    /// and only the seat that changed it.
    ///
    /// `F13` is deliberate: no preset binds it, so this cannot pass on a map
    /// nobody overrode.
    #[test]
    fn a_binding_override_reaches_the_primarys_map_and_labels_beside_a_second_seat() {
        use ambition_input::{ActionBindings, BindingOverride, PhysicalControl, SeatBindings};
        use ambition_match::{ControllerBinding, MatchParticipant, MatchParticipantRoster};

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.insert_resource(UserSettings::default());
        app.init_resource::<SeatBindings>();
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                super::seat_input_participants_for_roster,
                super::sync_primary_recipe_from_settings,
                ambition_input::rebuild_maps_from_recipes,
                ambition_input::publish_seat_bindings,
            )
                .chain(),
        );
        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    // ⭐ THE KEYBOARD, because this fixture is about a KEYBOARD
                    // preset reaching the primary's map. It declared `Pad(0)`
                    // here until 2026-08-25, when a seat's device scope started
                    // following the roster — under which an all-pad roster means
                    // the primary has no keyboard bindings at all, and a keyboard
                    // preset has nowhere to land. That is correct behaviour, and
                    // this fixture was quietly asking for the opposite.
                    source: ambition_input::LocalInputSource::Keyboard,
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(1),
                }),
            ],
            ..Default::default()
        });
        app.update();
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0, 1], "two seats exist");
        let before = app
            .world()
            .resource::<SeatBindings>()
            .label(0, &ambition_input::verbs::JUMP);
        assert_ne!(
            before.as_deref(),
            Some("F13"),
            "no preset binds F13 — the assertion below cannot pass by accident"
        );

        app.world_mut()
            .resource_mut::<UserSettings>()
            .controls
            .set_binding_override(BindingOverride::key("Jump", KeyCode::F13));
        app.update();

        // Glyphs: the projection every prompt reads names the new key FIRST,
        // which is what a prompt actually prints.
        assert_eq!(
            app.world()
                .resource::<SeatBindings>()
                .label(0, &ambition_input::verbs::JUMP)
                .as_deref(),
            Some("F13"),
            "the primary's published label is the key the player just bound"
        );

        let mut maps = app.world_mut().query::<(
            &InputParticipant,
            &InputMap<InputAction>,
        )>();
        for (participant, map) in maps.iter(app.world()) {
            let bindings = ActionBindings::from_map(map);
            let jump = bindings.controls(&ambition_input::verbs::JUMP);
            if participant.id == ParticipantId::PRIMARY {
                // Behaviour: the map the router reads, not just the read-model.
                assert_eq!(
                    jump.iter()
                        .filter(|control| matches!(control, PhysicalControl::Key(_)))
                        .collect::<Vec<_>>(),
                    vec![&PhysicalControl::Key(KeyCode::F13)],
                    "the live map binds Jump to the override and to no other key"
                );
                // ⭐ AND THE OVERRIDE DISPLACED ONLY THE KEYBOARD HALF. This
                // arm used to assert the PRIMARY still had a pad Jump, which
                // said "a keyboard remap is not a pad remap" only while every
                // primary seat was keyboard-AND-pad by construction. This
                // roster declares the primary on the KEYBOARD, so it has no pad
                // bindings to keep — and the claim now lives where it is real:
                // the pad seat below, whose button Jump must be untouched.
                assert_eq!(
                    jump.iter()
                        .filter(|control| matches!(control, PhysicalControl::Button(_)))
                        .count(),
                    0,
                    "a seat the roster puts on the KEYBOARD is still hearing a pad"
                );
            } else {
                assert!(
                    !jump.contains(&PhysicalControl::Key(KeyCode::F13)),
                    "the couch seat's bindings are its own"
                );
                // ⛔ A KEYBOARD REMAP IS NOT A PAD REMAP — the claim the primary
                // arm above used to carry. This seat is on a pad, and its button
                // Jump must survive somebody else rebinding a key.
                assert!(
                    jump.iter()
                        .any(|control| matches!(control, PhysicalControl::Button(_))),
                    "the pad seat lost its button Jump to a KEYBOARD override"
                );
            }
        }
    }

    /// The roster is the authority on how many people are playing.
    ///
    /// Not connected hardware: a controller left plugged into a machine must not
    /// silently become a second player in every game on it.
    #[test]
    fn declaring_a_human_seat_creates_it_and_undeclaring_it_takes_it_away() {
        use ambition_match::{ControllerBinding, MatchParticipant, MatchParticipantRoster};

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                super::seat_input_participants_for_roster,
            )
                .chain(),
        );
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0], "boot seats player one only");

        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(0),
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(1),
                }),
            ],
            ..Default::default()
        });
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0, 1]);

        // A CPU opponent is not a seat: nobody is holding a controller for it.
        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(0),
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Cpu {
                    brain_profile: Some("medium_striker".into()),
                }),
            ],
            ..Default::default()
        });
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0]);

        // And the match ending takes the seat with it. A participant with no
        // seat still holds an `ActionState` that keeps writing its slot, so the
        // next game would start with a ghost second player in it.
        app.world_mut().remove_resource::<MatchParticipantRoster>();
        app.update();
        assert_eq!(
            seat_slots(&mut app),
            vec![0],
            "the primary seat outlives every match; it is the launcher's driver"
        );
    }

    /// A LOBBY seats its pads before any roster exists.
    ///
    /// The roster is the authority on who is PLAYING, and a character select is
    /// what produces the roster — so the screen that asks the question cannot be
    /// seated by the answer. Four people at four pads found one cursor between
    /// them: three panels said "press confirm to join" at chairs no controller
    /// could reach.
    #[test]
    fn a_declared_lobby_seats_its_pads_and_closing_it_takes_them_back() {
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                super::seat_input_participants_for_roster,
            )
                .chain(),
        );
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0], "boot seats player one only");

        // The select screen opens with three pads plugged in.
        app.world_mut()
            .insert_resource(ambition_input::LocalSeatOffer::offered(
                "a test lobby",
                3,
                Default::default(),
            ));
        app.update();
        assert_eq!(
            seat_slots(&mut app),
            vec![0, 1, 2],
            "a pad at an offered seat has nothing driving it, so nobody can join"
        );

        // …and leaving the screen takes them back. A participant with no surface
        // still holds an `ActionState` that keeps writing its slot.
        app.world_mut()
            .insert_resource(ambition_input::LocalSeatOffer::default());
        app.update();
        assert_eq!(seat_slots(&mut app), vec![0]);
    }

    /// Player two's bindings must not include player one's keyboard.
    #[test]
    fn a_declared_seat_is_bound_to_a_controller_and_not_the_keyboard() {
        use ambition_match::{ControllerBinding, MatchParticipant, MatchParticipantRoster};

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        // Channels are dense now, so one person is one seat however many controllers are in the
        // room, and asking for `SECONDARY` from a one-person roster would be asking for a chair
        // nobody is sitting in.
        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(0),
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(1),
                }),
            ],
            ..Default::default()
        });
        app.add_systems(Update, super::seat_input_participants_for_roster);
        app.update();

        let world = app.world_mut();
        let mut seats = world.query::<(
            &InputParticipant,
            &InputMap<InputAction>,
        )>();
        let (_, map) = seats
            .iter(world)
            .find(|(seat, _)| seat.id == ParticipantId::SECONDARY)
            .expect("the declared seat exists");
        for (action, binding) in map.buttonlike_bindings() {
            assert!(
                !binding.as_reflect().reflect_type_path().contains("KeyCode"),
                "{action:?} is bound to a key on the second seat — player one is \
                 typing on that keyboard"
            );
        }
    }

    /// A COUCH SEATS ONE PARTICIPANT PER PERSON, not one per controller
    /// NUMBER.
    ///
    /// the shipped Smash couch, exactly: under `JoinToClaim` the select
    /// screen offers the keyboard as source 0 and each pad after it, so two
    /// people on two pads publish a roster of `Pad(0)` and `Pad(1)`… and this
    /// collected the SOURCE numbers. Add the boot-time primary and that is three
    /// participants for a two-handle session — with the third writing a
    /// `PlayerSlot` no GGRS handle ever publishes.
    ///
    /// the roster's channel plan is dense by construction, and it is the same
    /// plan the session is sized from.
    #[test]
    fn a_sparse_couch_seats_one_participant_per_person() {
        use ambition_match::{ControllerBinding, MatchParticipant, MatchParticipantRoster};

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                super::seat_input_participants_for_roster,
            )
                .chain(),
        );
        // Two people, holding the second and fourth controllers in the room.
        app.world_mut().insert_resource(MatchParticipantRoster {
            participants: vec![
                MatchParticipant::new("mary_o").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(1),
                }),
                MatchParticipant::new("sanic").driven_by(ControllerBinding::Human {
                    source: ambition_input::LocalInputSource::Pad(3),
                }),
            ],
            ..Default::default()
        });
        app.update();
        assert_eq!(
            seat_slots(&mut app),
            vec![0, 1],
            "two people are two participants — seats 1 and 3 would be two chairs \
             nobody is in, plus a session handle that never arrives"
        );
    }

    /// Each seat routes through ITS OWN context.
    ///
    /// The claims were always per-participant; the resolved answer was one
    /// global fold of `ParticipantId::PRIMARY`, and every router read the fold.
    /// So a surface could not give seat 1 a context of its own — seat 1's claim
    /// reached nothing — and seat 0 declaring one silently took gameplay away
    /// from every other seat. That is the shape a character-select screen needs
    /// and could not have.
    ///
    /// this is not the pause case. Pausing is a `GameMode` transition and
    /// stays global; `world_running` below is what expresses it, and the second
    /// half of this test pins that the two gates are independent.
    #[test]
    fn a_seat_browsing_a_menu_stops_driving_its_slot_and_the_others_keep_playing() {
        use ambition_characters::control::{PlayerSlot, SlotControls};
        use ambition_input::participant::context_priority;
        use ambition_input::{ContextClaim, GAMEPLAY_CONTEXT, LAUNCHER_CONTEXT};
        use ambition_platformer2d_shared_tangle::schedule::GameMode;

        fn seat(slot: u8, context: ambition_input::InputContextId, priority: i32) -> impl Bundle {
            let mut contexts = ParticipantContexts::default();
            contexts.declare(ContextClaim::capturing(context, priority));
            let mut actions = ActionState::<InputAction>::default();
            // Hold JUMP on every seat, so the only thing that can differ
            // downstream is the context — not what the player is doing. (Held
            // rather than an edge: `just_pressed` needs a tick this bare
            // `ActionState` never gets, and the question here is routing.)
            actions.press(&ambition_input::verbs::JUMP);
            (
                InputParticipant {
                    id: ParticipantId(slot),
                },
                contexts,
                actions,
                super::SeatSourceEdges::default(),
            )
        }

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        // and the table it is committed FROM. These are one model:
        // `BrainPlugin` installs both, and a hand-built fixture that takes
        // only the destination is describing a composition that cannot exist.
        app.init_resource::<ambition_characters::control::SeatRawFrames>();
        // Seat zero's destination: every real composition has it, and the merged
        // producer writes row zero there. See its delivery branch.
        app.init_resource::<ambition_platformer2d_core::ControlFrame>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.insert_state(GameMode::Playing);
        app.world_mut()
            .spawn(seat(0, GAMEPLAY_CONTEXT, context_priority::GAMEPLAY));
        // Seat 1 is at a menu: its OWN claim captures above gameplay.
        app.world_mut()
            .spawn(seat(1, LAUNCHER_CONTEXT, context_priority::LAUNCHER));
        // Seat 2 is playing, like seat 0.
        app.world_mut()
            .spawn(seat(2, GAMEPLAY_CONTEXT, context_priority::GAMEPLAY));
        app.add_systems(
            Update,
            (
                resolve_active_input_context,
                super::populate_seat_control_frames,
                // the COMMIT, because the producer no longer publishes.
                // It fills every seat's raw row and one stage commits them;
                // a fixture that ran only the producer and then read
                // `SlotControls` would be asserting against a table nothing
                // had written this frame.
                ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does,
            )
                .chain(),
        );
        app.update();

        let slots = app.world().resource::<SlotControls>();
        assert_eq!(
            slots.get(PlayerSlot(1)).held(ControlButton::JUMP),
            false,
            "the seat holding a menu claim must not drive its body — under the \
             global fold seat 1's own claim reached no router at all"
        );
        assert_ne!(
            slots.get(PlayerSlot(2)).held(ControlButton::JUMP),
            false,
            "a seat that IS playing keeps playing while another seat browses"
        );

        // Pausing is global and independent: it stops the seats that were
        // playing, without needing anybody's context to move.
        app.insert_state(GameMode::Paused);
        app.update();
        assert_eq!(
            app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(2))
                .held(ControlButton::JUMP),
            false,
            "a paused world stops every seat, whatever context each one owns"
        );
    }

    /// ALT-TAB STOPS EVERY SEAT, NOT JUST SEAT ZERO.
    ///
    /// `pause_input_when_unfocused` is an opt-in that clears the device-agnostic
    /// frames while no window reports focus. Seat zero's producer applied it;
    /// the one every other seat used did not — it never took a
    /// `Query<&Window>` at all, so it could not have. Two people on a couch, the
    /// window loses focus, and player one freezes while player two keeps walking
    /// on a held stick.
    ///
    /// the existing unfocus tests could not see this and were right not to: they exercise
    /// `input_suppressed_by_unfocus` as a pure predicate, which was always correct.
    ///
    /// the control is inside the test: with the setting OFF, the same
    /// unfocused window must leave the seat driving, or this would pass against a
    /// build that had simply stopped seat one for some other reason.
    #[test]
    fn an_unfocused_window_stops_a_secondary_seat_too() {
        use ambition_characters::control::{PlayerSlot, SlotControls};
        use ambition_input::participant::context_priority;
        use ambition_input::{ContextClaim, GAMEPLAY_CONTEXT};
        use ambition_platformer2d_shared_tangle::schedule::GameMode;

        fn app_with(pause_when_unfocused: bool) -> App {
            let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
            app.init_resource::<SeatInputContexts>();
            app.init_resource::<SlotControls>();
            // The seat's frame-mode policy, beside the seat table it interprets.
            app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
            // and the table it is committed FROM. These are one model:
            // `BrainPlugin` installs both, and a hand-built fixture that takes
            // only the destination is describing a composition that cannot exist.
            app.init_resource::<ambition_characters::control::SeatRawFrames>();
            app.init_resource::<ambition_platformer2d_core::ControlFrame>();
            // Seat zero's destination: every real composition has it, and the merged
            // producer writes row zero there. See its delivery branch.
            app.init_resource::<ambition_platformer2d_core::ControlFrame>();
            let mut settings = ambition_persistence::settings::UserSettings::default();
            settings.gameplay.pause_input_when_unfocused = pause_when_unfocused;
            app.insert_resource(settings);
            app.add_plugins(bevy::state::app::StatesPlugin);
            app.insert_state(GameMode::Playing);
            for slot in [0u8, 1] {
                let mut contexts = ParticipantContexts::default();
                contexts.declare(ContextClaim::capturing(
                    GAMEPLAY_CONTEXT,
                    context_priority::GAMEPLAY,
                ));
                let mut actions = ActionState::<InputAction>::default();
                actions.press(&ambition_input::verbs::JUMP);
                app.world_mut().spawn((
                    InputParticipant {
                        id: ParticipantId(slot),
                    },
                    contexts,
                    actions,
                    super::SeatSourceEdges::default(),
                ));
            }
            // A window that is NOT focused — the whole subject.
            app.world_mut().spawn(bevy::prelude::Window {
                focused: false,
                ..Default::default()
            });
            app.add_systems(
                Update,
                (
                    resolve_active_input_context,
                    super::populate_seat_control_frames,
                    ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does,
                    // the COMMIT, because the producer no longer publishes.
                    // It fills every seat's raw row and one stage commits them;
                    // a fixture that ran only the producer and then read
                    // `SlotControls` would be asserting against a table nothing
                    // had written this frame.
                    ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does,
                )
                    .chain(),
            );
            app
        }

        let mut off = app_with(false);
        off.update();
        assert!(
            off.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "precondition: with the guard OFF an unfocused window changes nothing, \
             so seat one is driving and the assertion below is about the guard",
        );

        let mut on = app_with(true);
        on.update();
        assert!(
            !on.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "the window is unfocused and `pause_input_when_unfocused` is on, and \
             seat one is still holding jump. Seat zero stopped; a couch game just \
             kept walking player two into a pit while the player was reading their \
             email",
        );
    }

    /// A UI surface is a CLAIM now, not a `GameMode` match in every router.
    ///
    /// `participant.rs` has always said *"nothing derives input ownership from
    /// `GameMode`"*, and this crate derived exactly that in two places. The
    /// first half of this test pins that moving them changed nothing; the
    /// second pins what the move BUYS, which is the reason to make it.
    /// ⛔⛤ THE ROAD FROM THE SETTINGS SCREEN INTO THE TABLE SIMULATION READS.
    ///
    /// Four simulation systems used to hold `Res<UserSettings>` and evaluate
    /// `gameplay.control_frame_modes()` themselves; a fifth,
    /// `tick_controlled_brains`, was found still doing it by the architecture
    /// review of 2026-09-14 after a census had reported zero. All five now read
    /// `SeatControlFrameModes`, and **this is the only arm that witnesses how a
    /// value gets INTO it** — the consumers' own fixtures set the table directly,
    /// which is correct for what they test and proves nothing about capture.
    /// Without this, deleting the publish line would leave every one of them green
    /// while the settings screen stopped reaching the game.
    #[test]
    fn a_seats_frame_policy_is_published_from_the_settings() {
        use ambition_characters::control::{PlayerSlot, SeatControlFrameModes, SlotControls};
        use ambition_input::participant::context_priority;
        use ambition_input::{ContextClaim, GAMEPLAY_CONTEXT};
        use ambition_platformer2d_shared_tangle::schedule::GameMode;

        fn seat(slot: u8) -> impl Bundle {
            let mut contexts = ParticipantContexts::default();
            contexts.declare(ContextClaim::capturing(
                GAMEPLAY_CONTEXT,
                context_priority::GAMEPLAY,
            ));
            (
                InputParticipant {
                    id: ParticipantId(slot),
                },
                contexts,
                ActionState::<InputAction>::default(),
                super::SeatSourceEdges::default(),
            )
        }

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<SlotControls>();
        app.init_resource::<SeatControlFrameModes>();
        app.init_resource::<ambition_characters::control::SeatRawFrames>();
        app.init_resource::<ambition_platformer2d_core::ControlFrame>();
        let mut settings = ambition_persistence::settings::UserSettings::default();
        settings.gameplay.movement_frame_mode =
            ambition_platformer2d_core::InputFrameMode::BodyRelativeStrict;
        settings.gameplay.aim_frame_mode =
            ambition_platformer2d_core::InputFrameMode::BodyRelativeStrict;
        app.insert_resource(settings);
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.insert_state(GameMode::Playing);
        app.world_mut().spawn(seat(0));
        app.add_systems(
            Update,
            (
                resolve_active_input_context,
                super::populate_seat_control_frames,
            )
                .chain(),
        );

        // ⭐ THE PREMISE FIRST: the table starts at the default, so a fixture that
        // never ran capture cannot pass by agreeing with itself.
        assert_eq!(
            app.world().resource::<SeatControlFrameModes>().movement(PlayerSlot::PRIMARY),
            ambition_platformer2d_core::InputFrameMode::DEFAULT_MOVEMENT,
            "the seat table did not start at its default, so the assertion below \
             would hold whether or not capture published anything",
        );

        app.update();

        let modes = app.world().resource::<SeatControlFrameModes>().get(PlayerSlot::PRIMARY);
        assert_eq!(
            modes.movement,
            ambition_platformer2d_core::InputFrameMode::BodyRelativeStrict,
            "the locomotion frame mode chosen in the settings never reached the \
             seat table, so nothing in deterministic simulation can see it",
        );
        assert_eq!(
            modes.aim,
            ambition_platformer2d_core::InputFrameMode::BodyRelativeStrict,
            "the AIM mode did not travel with it -- `control_frame_modes()` \
             carries both and the publish must not drop one",
        );
    }

    /// What was just pressed is held, and what was just released is up. The time
    /// itself does not matter, so no clock is read.
    fn next_device_frame(actions: &mut ActionState<InputAction>) {
        let at = Time::<Real>::default().startup();
        actions.tick(at, at);
    }

    /// The press that leaves a conversation is the conversation's until it is
    /// let go: one physical button is Back there and Blink in play, and a held
    /// or released Blink would blink. A button held from before stays held.
    #[test]
    fn a_press_made_in_a_menu_does_not_go_on_into_play() {
        use ambition_input::verbs::{BLINK, SHIELD};
        let filters = ambition_input::ControlFilters::from_settings(&Default::default());
        let mut edges = super::SeatSourceEdges::default();
        let mut actions = ActionState::<InputAction>::default();

        actions.press(&SHIELD);
        assert!(edges.read(&actions, filters, true).held(ControlButton::SHIELD));
        // The surface opens, and Blink's button goes down in it.
        next_device_frame(&mut actions);
        actions.press(&BLINK);
        edges.observe(&actions, filters, true);
        // It closes with the button still down.
        next_device_frame(&mut actions);
        let frame = edges.read(&actions, filters, true);
        assert!(!frame.held(ControlButton::BLINK) && !frame.pressed(ControlButton::BLINK));
        assert!(frame.held(ControlButton::SHIELD), "a button held from before the surface goes on");
        actions.release(&BLINK);
        let frame = edges.read(&actions, filters, true);
        assert!(!frame.released(ControlButton::BLINK), "the release is the surface's too");
        // The next press is the player's own.
        next_device_frame(&mut actions);
        actions.press(&BLINK);
        assert!(edges.read(&actions, filters, true).pressed(ControlButton::BLINK));
    }

    // Its first claimant is a conversation.
    #[cfg(feature = "dialogue")]
    #[test]
    fn an_in_session_surface_claims_input_and_can_claim_it_for_one_seat() {
        use ambition_characters::control::{PlayerSlot, SlotControls};
        use ambition_input::participant::context_priority;
        use ambition_input::{ContextClaim, DIALOGUE_CONTEXT, GAMEPLAY_CONTEXT};
        use ambition_platformer2d_shared_tangle::schedule::GameMode;

        fn seat(slot: u8) -> impl Bundle {
            let mut contexts = ParticipantContexts::default();
            contexts.declare(ContextClaim::capturing(
                GAMEPLAY_CONTEXT,
                context_priority::GAMEPLAY,
            ));
            let mut actions = ActionState::<InputAction>::default();
            actions.press(&ambition_input::verbs::JUMP);
            (
                InputParticipant {
                    id: ParticipantId(slot),
                },
                contexts,
                actions,
                super::SeatSourceEdges::default(),
            )
        }

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        // and the table it is committed FROM. These are one model:
        // `BrainPlugin` installs both, and a hand-built fixture that takes
        // only the destination is describing a composition that cannot exist.
        app.init_resource::<ambition_characters::control::SeatRawFrames>();
        // Seat zero's destination: every real composition has it, and the merged
        // producer writes row zero there. See its delivery branch.
        app.init_resource::<ambition_platformer2d_core::ControlFrame>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.init_resource::<ambition_conversation::ActiveConversation>();
        app.init_resource::<ambition_conversation::PresentedConversation>();
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.insert_state(GameMode::Playing);
        app.world_mut().spawn(seat(0));
        app.world_mut().spawn(seat(1));
        app.add_systems(
            Update,
            (
                super::declare_in_session_input_contexts,
                resolve_active_input_context,
                super::populate_seat_control_frames,
                // the COMMIT, because the producer no longer publishes.
                // It fills every seat's raw row and one stage commits them;
                // a fixture that ran only the producer and then read
                // `SlotControls` would be asserting against a table nothing
                // had written this frame.
                ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does,
            )
                .chain(),
        );
        app.update();
        assert!(
            app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "baseline: a seat that owns gameplay drives its body"
        );
        // The jump is held from now on, not pressed again on each frame.
        let mut devices = app.world_mut().query::<&mut ActionState<InputAction>>();
        for mut actions in devices.iter_mut(app.world_mut()) {
            next_device_frame(&mut actions);
        }

        // 1. A conversation this seat is in suppresses its input — through a
        //    declared claim, and with no router matching `GameMode` any more.
        app.world_mut()
            .resource_mut::<ambition_conversation::ActiveConversation>()
            .open(ambition_conversation::LiveConversation::for_test(
                None,
                None,
                "chat",
                ambition_input::InputOwner::Participant(ParticipantId(1)),
            ));
        app.update();
        let seats = app.world().resource::<SeatInputContexts>();
        assert_eq!(
            seats.for_seat(1).owner(),
            Some(DIALOGUE_CONTEXT),
            "the surface OWNS the seat's input; it does not merely stop the world"
        );
        assert!(!seats.gameplay_owned(1));
        assert!(
            !app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "and the router honours it without knowing what dialogue is"
        );

        // 2. What the move buys, proved on a running world through the
        //    PRODUCTION declarer. Seat 0 is in the conversation, seat 1 is not,
        //    and seat 1 keeps driving its body.
        //
        // The whole chain runs now, and the conversation's own owner is what makes seat 1 keep
        // playing. Seat 1's talk ends first: each seat talks in its own.
        app.world_mut()
            .resource_mut::<ambition_conversation::ActiveConversation>()
            .close_owned_by(ambition_input::InputOwner::Participant(ParticipantId(1)));
        app.world_mut()
            .resource_mut::<ambition_conversation::ActiveConversation>()
            .open(ambition_conversation::LiveConversation::for_test(
                None,
                None,
                "chat",
                ambition_input::InputOwner::Participant(ParticipantId(0)),
            ));
        app.update();

        let seats = app.world().resource::<SeatInputContexts>();
        assert_eq!(
            seats.for_seat(0).owner(),
            Some(DIALOGUE_CONTEXT),
            "seat 0 is in the conversation"
        );
        assert!(seats.gameplay_owned(1), "seat 1 is not");
        assert!(
            app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "ONE PLAYER READS A DIALOGUE BOX WHILE THE OTHER KEEPS RUNNING — the thing the \
             GameMode gate could not express, and the reason this moved"
        );
    }

    /// ✔ The split is DONE, and this is the half that was left.
    ///
    /// The context claim carries ownership; `stops_the_world` carries the clock; and dialogue now
    /// says only the first.
    ///
    /// the repair was NOT "delete the mode gate". Pausing must keep stopping
    /// everybody, and it does — `Paused`, `RoomTransition` and `Cutscene` still
    /// answer `stops_the_world`, which the second half of this test pins.
    #[test]
    fn dialogue_claims_the_talker_while_a_pause_still_stops_everybody() {
        use ambition_characters::control::{PlayerSlot, SlotControls};
        use ambition_input::participant::context_priority;
        use ambition_input::{ContextClaim, GAMEPLAY_CONTEXT};
        use ambition_platformer2d_shared_tangle::schedule::GameMode;

        let mut contexts = ParticipantContexts::default();
        contexts.declare(ContextClaim::capturing(
            GAMEPLAY_CONTEXT,
            context_priority::GAMEPLAY,
        ));
        let mut actions = ActionState::<InputAction>::default();
        actions.press(&ambition_input::verbs::JUMP);

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        // and the table it is committed FROM. These are one model:
        // `BrainPlugin` installs both, and a hand-built fixture that takes
        // only the destination is describing a composition that cannot exist.
        app.init_resource::<ambition_characters::control::SeatRawFrames>();
        // Seat zero's destination: every real composition has it, and the merged
        // producer writes row zero there. See its delivery branch.
        app.init_resource::<ambition_platformer2d_core::ControlFrame>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.add_plugins(bevy::state::app::StatesPlugin);
        app.insert_state(GameMode::Dialogue);
        app.world_mut().spawn((
            InputParticipant {
                id: ParticipantId(1),
            },
            contexts,
            actions,
            super::SeatSourceEdges::default(),
        ));
        app.add_systems(
            Update,
            (
                resolve_active_input_context,
                super::populate_seat_control_frames,
                // the COMMIT, because the producer no longer publishes.
                // It fills every seat's raw row and one stage commits them;
                // a fixture that ran only the producer and then read
                // `SlotControls` would be asserting against a table nothing
                // had written this frame.
                ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does,
            )
                .chain(),
        );
        app.update();

        assert!(
            app.world()
                .resource::<SeatInputContexts>()
                .gameplay_owned(1),
            "this seat's CONTEXT is gameplay — no surface claimed it"
        );
        assert!(
            app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "and it KEEPS PLAYING: a conversation claims the talker's attention, not the \
             world's clock. This assertion was inverted until 2026-08-06."
        );

        // the half that must NOT move. A pause stops everybody, including a
        // seat with an untouched gameplay context — otherwise this change would
        // have deleted the pause instead of narrowing dialogue.
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Paused);
        app.update();
        assert!(
            !app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "a PAUSE still stops the world for every seat"
        );

        // And the per-experience opt-in restores the modal beat exactly.
        app.world_mut()
            .resource_mut::<NextState<GameMode>>()
            .set(GameMode::Dialogue);
        app.insert_resource(
            ambition_platformer2d_shared_tangle::schedule::DialogueStopsTheWorld(true),
        );
        app.update();
        assert!(
            !app.world()
                .resource::<SlotControls>()
                .get(PlayerSlot(1))
                .held(ControlButton::JUMP),
            "an experience that asks for a world-stopping conversation gets the old behaviour \
             back — Jon's 2026-08-03 ruling was that BOTH must be expressible"
        );
    }

    /// A SECOND PLAYER MUST NOT SILENCE THE PAUSE MENU.
    ///
    /// `project_primary_menu_frame` folded participants with `single()`, which
    /// returns `Err` the moment there are two — so the global `MenuControlFrame` went neutral
    /// for everybody and pressing Start opened nothing.
    ///
    /// The policy is explicit now: the primary seat owns the global shell
    /// controls. A per-seat surface reads `SeatMenuFrames` instead.
    #[test]
    fn a_second_participant_does_not_silence_the_global_menu_frame() {
        fn seat(slot: u8, press: InputAction) -> impl Bundle {
            let mut actions = ActionState::<InputAction>::default();
            actions.press(&press);
            (
                InputParticipant {
                    id: ParticipantId(slot),
                },
                ParticipantContexts::default(),
                actions,
            )
        }

        for seats in [1usize, 2, 4] {
            let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
            app.init_resource::<MenuControlFrame>();
            app.init_resource::<ambition_input::SeatMenuFrames>();
            app.init_resource::<ambition_persistence::settings::UserSettings>();
            app.add_message::<bevy::input::mouse::MouseWheel>();
            app.world_mut()
                .spawn(seat(0, InputAction::MenuSelect));
            // Every other seat holds something DIFFERENT, so a fold that mixed
            // them would be visible rather than accidentally agreeing.
            for slot in 1..seats as u8 {
                app.world_mut()
                    .spawn(seat(slot, InputAction::MenuBack));
            }
            app.add_systems(Update, (super::populate_seat_menu_frames, super::project_primary_menu_frame).chain());
            app.update();

            let frame = *app.world().resource::<MenuControlFrame>();
            assert!(
                frame.select,
                "with {seats} participant(s), the primary's Select must reach the global menu \
                 frame — a couch game whose pause menu stops working when player two joins is \
                 the defect this pins"
            );
            assert!(
                !frame.back,
                "and seat 1's Back must NOT: the primary OWNS this resource, it is not a fold"
            );
        }
    }

    /// A seat's MENU deadzone comes from the pad in that seat's hands.
    ///
    /// So one couch seat could have its own calibration while driving and player one's while
    /// navigating — the same stick answering two ways depending on which screen is up.
    ///
    /// the magnitude is CHOSEN, not guessed. After the deadzone rescale
    /// `(m - d) / (1 - d)`, a direction needs to clear 0.5. At `m = 0.58`:
    /// PlayStation (`d = 0.14`) gives 0.512 and registers; the Xbox/baseline
    /// table (`d = 0.18`) gives 0.488 and does not. Both sides sit off the
    /// threshold by more than 1%, so this is a real discrimination rather than a
    /// float coin-flip.
    ///
    /// `controller_profile` MUST stay `Default` or this test proves nothing.
    /// `ControlFilters::for_pad` returns the machine values unchanged when somebody has
    /// explicitly picked a profile — an explicit choice is a decision, and detection does not
    /// overrule it.
    #[test]
    fn a_couch_seats_menu_reads_its_own_pads_calibration() {
        use ambition_input::{ActiveDevice, GamepadStyle, SeatActiveDevices, SeatMenuFrames};

        fn seat(slot: u8) -> impl Bundle {
            let mut actions = ActionState::<InputAction>::default();
            // The SAME physical push for both seats — so any difference in the
            // frames is a difference in calibration and nothing else.
            actions.set_axis_pair(
                &InputAction::MenuStick,
                bevy::math::Vec2::new(0.0, 0.58),
            );
            (
                InputParticipant {
                    id: ParticipantId(slot),
                },
                ParticipantContexts::default(),
                actions,
            )
        }

        let settings = ambition_persistence::settings::UserSettings::default();
        assert_eq!(
            settings.controls.controller_profile,
            ambition_persistence::settings::controls::ControllerProfileId::Default,
            "precondition: an explicitly chosen profile makes `for_pad` a no-op, \
             which would make this test green without testing anything"
        );

        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.insert_resource(settings);
        app.init_resource::<SeatMenuFrames>();
        let mut devices = SeatActiveDevices::default();
        devices.mark(0, ActiveDevice::Gamepad(GamepadStyle::XboxLike));
        devices.mark(1, ActiveDevice::Gamepad(GamepadStyle::PlayStation));
        app.insert_resource(devices);
        app.world_mut().spawn(seat(0));
        app.world_mut().spawn(seat(1));
        app.add_systems(Update, super::populate_seat_menu_frames);
        app.update();

        let frames = app.world().resource::<SeatMenuFrames>();
        let dualsense = frames.for_seat(1);
        assert!(
            dualsense.up || dualsense.down,
            "the DualSense seat's tighter stick cleared its own deadzone and the \
             menu did not notice — it was filtered by whatever the machine-wide \
             slider says, which belongs to a different person's controller"
        );
        let xbox = frames.for_seat(0);
        assert!(
            !xbox.up && !xbox.down,
            "and the seat on the wider table must NOT register the same push — \
             otherwise this passes because both seats got the tight deadzone, \
             which is the same bug facing the other way"
        );
    }

    fn seat_slots(app: &mut App) -> Vec<u8> {
        let world = app.world_mut();
        let mut seats = world.query::<&InputParticipant>();
        let mut slots: Vec<u8> = seats.iter(world).map(|seat| seat.id.slot()).collect();
        slots.sort();
        slots
    }

    #[test]
    fn a_secondary_participant_does_not_suppress_the_primary_boot_seat() {
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.world_mut().spawn((
            InputParticipant {
                id: ParticipantId(1),
            },
            ParticipantContexts::default(),
        ));
        app.add_systems(Update, spawn_primary_input_participant);
        app.update();

        let mut participants = app.world_mut().query::<&InputParticipant>();
        let mut ids: Vec<u8> = participants.iter(app.world()).map(|p| p.id.0).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![0, 1]);
    }

    #[test]
    fn the_session_lifecycle_claims_and_releases_the_gameplay_context() {
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                declare_gameplay_input_context,
                resolve_active_input_context,
            )
                .chain(),
        );

        // Before any session (startup cards, launcher): nothing claims
        // gameplay, so the participant's actions do not route to the sim.
        app.update();
        assert!(
            !app.world()
                .resource::<SeatInputContexts>()
                .primary()
                .gameplay_owned(),
            "no session -> gameplay context is not owned"
        );

        // A live session claims the context; teardown releases it. The
        // participant entity itself is untouched either way.
        let root = app.world_mut().spawn(SessionRoot(SessionScopeId(7))).id();
        app.update();
        assert!(app
            .world()
            .resource::<SeatInputContexts>()
            .primary()
            .gameplay_owned());
        let participant = {
            let mut q = app
                .world_mut()
                .query_filtered::<Entity, With<InputParticipant>>();
            q.single(app.world()).expect("participant exists")
        };
        app.world_mut().despawn(root);
        app.update();
        assert!(
            !app.world()
                .resource::<SeatInputContexts>()
                .primary()
                .gameplay_owned(),
            "session teardown retracts the gameplay claim"
        );
        assert!(
            app.world().get_entity(participant).is_ok(),
            "destroying the session does not destroy the participant"
        );
        assert!(
            app.world()
                .entity(participant)
                .contains::<ActionState<InputAction>>(),
            "participant device state survives session teardown"
        );
    }

    #[test]
    fn a_shell_host_still_holding_a_retired_root_claims_gameplay_for_the_live_one() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            ActiveSessionScope, SessionGatedSimulation,
        };
        let owned = |app: &App| {
            app.world()
                .resource::<SeatInputContexts>()
                .primary()
                .gameplay_owned()
        };
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.init_resource::<SeatInputContexts>();
        app.insert_resource(SessionGatedSimulation);
        let mut scopes = ActiveSessionScope::default();
        let retired = scopes.begin();
        let live = scopes.begin();
        app.insert_resource(scopes);
        app.add_systems(
            Update,
            (
                spawn_primary_input_participant,
                declare_gameplay_input_context,
                resolve_active_input_context,
            )
                .chain(),
        );
        app.world_mut().spawn(SessionRoot(retired));
        let live_root = app.world_mut().spawn(SessionRoot(live)).id();
        app.update();
        assert!(
            owned(&app),
            "the active scope names its root; a retired root not yet despawned is not a candidate"
        );

        app.world_mut().despawn(live_root);
        app.update();
        assert!(
            !owned(&app),
            "a retired root alone is not a live session on a shell host"
        );
    }

    #[test]
    fn unfocus_gate_is_off_by_default() {
        let settings = UserSettings::default();
        assert!(!settings.gameplay.pause_input_when_unfocused);
        // With the setting OFF, input is never suppressed regardless of focus.
        assert!(!input_suppressed_by_unfocus(&settings, [false]));
        assert!(!input_suppressed_by_unfocus(&settings, [true]));
        assert!(!input_suppressed_by_unfocus(&settings, std::iter::empty()));
    }

    #[test]
    fn unfocus_gate_suppresses_only_when_on_and_no_window_focused() {
        let mut settings = UserSettings::default();
        settings.gameplay.pause_input_when_unfocused = true;
        // Some window focused → not suppressed.
        assert!(!input_suppressed_by_unfocus(&settings, [false, true]));
        assert!(!input_suppressed_by_unfocus(&settings, [true]));
        // No window focused → suppressed.
        assert!(input_suppressed_by_unfocus(&settings, [false, false]));
        // No window at all (headless) → suppressed (safe direction for the opt-in).
        assert!(input_suppressed_by_unfocus(&settings, std::iter::empty()));
    }
}

/// Freeze the local seating once a MATCH has been decided.
///
/// Nothing in a shipped build has ever created [`ambition_input::LocalSeatTopology`]. The only
/// non-test caller is the rollback observatory, behind `#[cfg(feature = "dev_tools")]` — a feature
/// the `android` persona omits and desktop only exercises when somebody presses F9 . Every consumer
/// takes `Option<Res<..>>` and returns early without it, so `reconcile_roster_with_frozen_topology`
/// returned on its first line every frame and `assign_local_seat_devices` always used live
/// discovery.
///
/// and it declares the ROSTER'S seat count (`capture_for_roster`), not the
/// device count, because those are two different authorities and the device one
/// was wrong in both directions.
pub fn freeze_local_seating_for_the_decided_match(
    mut commands: Commands,
    roster: Option<Res<ambition_match::MatchParticipantRoster>>,
    order: Res<ambition_input::LocalDeviceOrder>,
    existing: Option<Res<ambition_input::LocalSeatTopology>>,
    seating: Option<Res<ambition_input::SessionSeatingSource>>,
) {
    let Some(roster) = roster else {
        // No match. A topology that outlives the roster it describes is the
        // previous match's seating presented to the next one as a frozen fact.
        //
        // ⛔ Only a ROSTER'S topology goes. With no roster, the local session
        // owner freezes device seating and sizes the session from it. If this
        // removed that topology too, the owner would read "no stated seats" on
        // the next frame and install a new session. Each install resets the
        // input latches, so the seat's keys would never reach the simulation.
        //
        // ⛔ AND A ROUTE'S DECIDED PLAN IS NOT A ROSTER'S. A route that decides
        // its channels (Ambition's single-player and second-player plans) has
        // the session owner freeze that plan with no roster at all. Removing it
        // left the seats on the no-plan road, where the first pad drove seat 1.
        let decided = seating.as_deref().and_then(ambition_input::SessionSeatingSource::channel_plan);
        if existing.is_some_and(|topology| {
            topology.declared_channels().is_some() && topology.declared_channels() != decided
        }) {
            commands.remove_resource::<ambition_input::LocalSeatTopology>();
        }
        return;
    };
    // HUMANS, not participants. This counted every seat in the roster,
    // CPUs included, and `declared_seats` is read for two things that both mean
    // "how many people are playing on this machine":
    //
    // - it sizes the ggrs session's LOCAL HANDLES, so a one-human-one-CPU smash
    //   match built a two-handle session whose second handle nothing ever wrote;
    // - it is the number of players `assign_local_seat_devices` seats. Each
    //   seat hears the pad its channel names in the plan, also when one
    //   person plays a CPU on the second pad.
    //
    // A CPU seat needs a body and a brain. It does not need a device or a
    // rollback handle, and counting it as though it did is what made the two
    // authorities that size a session disagree.
    // through the roster's own accessor, so this and the session's handle
    // count are ONE definition rather than two that agree by inspection. They
    // did not agree: this counted humans and `SessionSeatingSource::decided` was
    // handed `participants.len()`.
    let plan = roster.local_channel_plan();
    if plan.is_empty() {
        return;
    }
    // Already frozen for THIS roster's shape: leave it exactly as it is. A
    // recapture would advance the generation and every consumer that keys off it
    // would rebuild for no reason.
    //
    // the whole PLAN, not its size. Two rosters can want the same number
    // of channels and a different controller behind each: flip seat one from a
    // pad to a CPU and seat two from a CPU to a pad and the count never moves,
    // while every seat's device does.
    if existing
        .as_deref()
        .is_some_and(|topology| topology.is_frozen() && topology.declared_channels() == Some(&plan))
    {
        return;
    }
    // CARRY THE GENERATION FORWARD, do not restart it. This built a fresh
    // `LocalSeatTopology::default()`, so its counter began at 0 and reached 1 on
    // capture — colliding with the generation the session maintainer had already
    // published from its own device-derived capture. `generation` exists so a
    // consumer can notice a rebuild *"rather than compare vectors"*, and two
    // independent topologies both calling themselves generation 1 is exactly the
    // thing it cannot then notice.
    //
    // It means HUMANS now — which is what `versus_roster_from`'s own parameter is called — so
    // the rebuild it was suppressing produces the right answer, and suppressing it is no longer
    // doing anyone a favour.
    let mut topology = existing.as_deref().cloned().unwrap_or_default();
    topology.capture_for_roster(&order, plan);
    commands.insert_resource(topology);
}

#[cfg(test)]
mod binding_scope_tests {
    use super::*;
    use ambition_input::{BindingSources, LocalInputSource, ParticipantId};

    /// ⭐ THE THREE ANSWERS, and the middle one is the whole bug: a keyboard that
    /// claimed a NON-PRIMARY card must give that seat keyboard bindings.
    #[test]
    fn a_seats_devices_come_from_the_plan_that_seated_it() {
        let plan = ambition_input::LocalChannelPlan::from_sources([
            LocalInputSource::Pad(0),
            LocalInputSource::Keyboard,
        ]);
        assert_eq!(
            plan.source_for(ParticipantId(0)),
            Some(LocalInputSource::Pad(0)),
            "the fixture is not the reversed arrangement it exists to test"
        );
        assert_eq!(
            scope_for_source(plan.source_for(ParticipantId(0))),
            BindingSources::GamepadOnly
        );
        assert_eq!(
            scope_for_source(plan.source_for(ParticipantId(1))),
            BindingSources::KeyboardOnly,
            "a keyboard player in seat two was given a pad-only seat, which is no \
             controls at all"
        );
    }

    /// ⛔⛔ TWO PADS AND NOBODY ON THE KEYBOARD. The primary seat must LOSE its
    /// keyboard here: leaving it is an unintended second controller for player
    /// one, and it is invisible until someone rests a hand on the keys.
    ///
    /// ⚠ WHAT THIS ARM ACTUALLY PINS is that a PAD source scopes a seat to pads
    /// even when that seat is channel ZERO — the primary's `Unified` default is
    /// overridden by any source the plan names for it. A poison on the no-plan
    /// arm passes here, because in an all-pad match every channel IS named.
    #[test]
    fn a_two_pad_match_leaves_the_keyboard_driving_nobody() {
        let plan = ambition_input::LocalChannelPlan::from_sources([
            LocalInputSource::Pad(0),
            LocalInputSource::Pad(1),
        ]);
        assert_eq!(
            plan.keyboard_channel(),
            None,
            "the fixture seats a keyboard"
        );
        for channel in [ParticipantId(0), ParticipantId(1)] {
            assert_eq!(
                scope_for_source(plan.source_for(channel)),
                BindingSources::GamepadOnly,
                "channel {channel:?} still hears the keyboard in an all-pad match"
            );
        }
    }
}

#[cfg(test)]
mod modifier_toggle_tests {
    use super::*;
    use ambition_characters::control::{PlayerSlot, SeatRawFrames};
    use bevy::input::gamepad::{RawGamepadButtonChangedEvent, RawGamepadEvent};
    use leafwing_input_manager::prelude::Buttonlike;

    fn button(app: &mut App, pad: Entity, button: GamepadButton, value: f32) {
        app.world_mut()
            .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
                pad, button, value,
            )));
        app.update();
    }

    fn frame(app: &App, seat: u8) -> ControlFrame {
        app.world()
            .resource::<SeatRawFrames>()
            .get(PlayerSlot(seat))
    }

    #[test]
    fn pad_modifier_toggles_per_seat_and_keyboard_keeps_hold_behavior() {
        let mut app = App::new();
        crate::fixture_catalog::install(&mut app);
        app.add_plugins((
            bevy::time::TimePlugin,
            bevy::input::InputPlugin,
            bevy::state::app::StatesPlugin,
            leafwing_input_manager::plugin::InputManagerPlugin::<InputAction>::default(),
        ));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
        app.insert_state(GameMode::Playing);
        app.init_resource::<SeatInputContexts>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.init_resource::<SeatRawFrames>();
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        let mut seats = Vec::new();
        let mut pads = Vec::new();
        for seat in 0..2 {
            let pad = app.world_mut().spawn(Gamepad::default()).id();
            let preset = crate::fixture_catalog::recipe(ambition_input::PresetId::ArrowsZxc);
            let mut map = preset.with_sources(if seat == 0 {
                ambition_input::BindingSources::Unified
            } else {
                ambition_input::BindingSources::GamepadOnly
            }).build();
            map.insert(ambition_input::verbs::MODIFIER, GamepadButton::C);
            map.set_gamepad(pad);
            let mut contexts = ParticipantContexts::default();
            contexts.declare(ContextClaim::capturing(
                GAMEPLAY_CONTEXT,
                context_priority::GAMEPLAY,
            ));
            seats.push(
                app.world_mut()
                    .spawn((
                        InputParticipant::with_id(ambition_input::ParticipantId(seat)),
                        contexts,
                        ActionState::<InputAction>::default(),
                        map,
                        SeatSourceEdges::default(),
                    ))
                    .id(),
            );
            pads.push(pad);
        }
        app.add_systems(
            Update,
            (
                ambition_input::resolve_active_input_context,
                populate_seat_control_frames,
            )
                .chain(),
        );
        app.update();

        button(&mut app, pads[0], GamepadButton::RightThumb, 1.0);
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));
        assert!(app.world().get::<ActionState<InputAction>>(seats[0]).unwrap()
            .just_pressed(&InputAction::Inventory));
        button(&mut app, pads[0], GamepadButton::RightThumb, 0.0);

        button(&mut app, pads[0], GamepadButton::C, 1.0);
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        assert!(frame(&app, 0).pressed(ControlButton::MODIFIER));
        assert!(
            !app.world()
                .get::<ActionState<InputAction>>(seats[0])
                .unwrap()
                .just_pressed(&InputAction::Inventory)
        );
        assert!(!frame(&app, 1).held(ControlButton::MODIFIER));
        app.update();
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        assert!(!frame(&app, 0).pressed(ControlButton::MODIFIER));
        button(&mut app, pads[0], GamepadButton::C, 0.0);
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        button(&mut app, pads[0], GamepadButton::C, 1.0);
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));
        button(&mut app, pads[0], GamepadButton::C, 0.0);

        let key = crate::fixture_catalog::arrows_zxc().actions.modifier;
        key.press(app.world_mut());
        app.update();
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        key.release(app.world_mut());
        app.update();
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));

        button(&mut app, pads[0], GamepadButton::Select, 1.0);
        assert!(frame(&app, 0).reset_pressed);
        assert!(!frame(&app, 0).return_to_leader_pressed);
        button(&mut app, pads[0], GamepadButton::Select, 0.0);
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));

        button(&mut app, pads[1], GamepadButton::C, 1.0);
        button(&mut app, pads[1], GamepadButton::C, 0.0);
        assert!(frame(&app, 1).held(ControlButton::MODIFIER));
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));

        button(&mut app, pads[0], GamepadButton::C, 1.0);
        button(&mut app, pads[0], GamepadButton::C, 0.0);
        app.world_mut()
            .get_mut::<ParticipantContexts>(seats[0])
            .unwrap()
            .declare(ContextClaim::capturing(
                ambition_input::LAUNCHER_CONTEXT,
                context_priority::LAUNCHER,
            ));
        app.update();
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));
        button(&mut app, pads[0], GamepadButton::C, 1.0);
        button(&mut app, pads[0], GamepadButton::C, 0.0);
        app.world_mut()
            .get_mut::<ParticipantContexts>(seats[0])
            .unwrap()
            .retract(ambition_input::LAUNCHER_CONTEXT);
        app.update();
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        assert!(!frame(&app, 0).pressed(ControlButton::MODIFIER));
        app.world_mut()
            .entity_mut(seats[0])
            .insert(ambition_input::Rebound);
        button(&mut app, pads[0], GamepadButton::C, 1.0);
        app.world_mut()
            .entity_mut(seats[0])
            .remove::<ambition_input::Rebound>();
        app.update();
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));
        button(&mut app, pads[0], GamepadButton::C, 0.0);
        button(&mut app, pads[0], GamepadButton::C, 1.0);
        button(&mut app, pads[0], GamepadButton::C, 0.0);
        assert!(frame(&app, 0).held(ControlButton::MODIFIER));
        app.world_mut().entity_mut(pads[0]).despawn();
        app.update();
        assert!(!frame(&app, 0).held(ControlButton::MODIFIER));
        assert!(frame(&app, 1).held(ControlButton::MODIFIER));
    }
}
