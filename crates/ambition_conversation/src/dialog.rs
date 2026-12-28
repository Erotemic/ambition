//! Sim-side dialogue glue.
//!
//! The reusable dialogue runtime — the [`ambition_dialog::DialogState`] view
//! model, typewriter reveal/input systems, and the `bevy_yarnspinner` bridge —
//! lives in the `ambition_dialog` crate. This module keeps only what is genuinely
//! Ambition-side:
//!
//! - [`sync_dialogue_game_mode`] — the one host↔runtime coupling: the dialogue
//!   runtime owns no session `GameMode`, it just flips
//!   [`ambition_dialog::DialogState::active`]. This system maps "dialogue ended"
//!   back onto `GameMode::Playing`.

use bevy::prelude::*;

/// Host-side dialogue bindings plugin: brings up the reusable binding
/// resources ([`ambition_dialog::YarnBindingsPlugin`]) and the dialogue
/// input/reveal presentation pair.
///
/// it registers no GAME vocabulary. A game pushes its own commands and its
/// own state-mirror refresh through `ambition_dialog::YarnContentBindings` and
/// `YarnStateMirrorRefreshed`; this plugin only guarantees both seams exist.
///
/// it does register exactly one ENGINE verb, [`authored_conditions`]'s
/// `condition(…)`, which names no game content and no particular question — it
/// forwards whatever authored dialogue asks to whichever domain published the
/// answer. See that module for why one generic verb is not the same kind of
/// thing as a vocabulary table.
pub struct YarnBindingsPlugin;

impl Plugin for YarnBindingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ambition_dialog::YarnBindingsPlugin);
        // Ensuring it is the established pattern in this repo — `basic_presentation`, `pause_menu`
        // and `deterministic_activity` each do the same — and it is order-independent, which a run
        // condition would not be: "no menu frame" would then silently mean "dialogue accepts no
        // input".
        app.init_resource::<ambition_input::MenuControlFrame>();
        app.init_resource::<ambition_input::SeatMenuFrames>();
        // CHAINED, and that is a fix rather than a transcription: both take
        // `ResMut<DialogState>`, and they sat in two different `Update` blocks with nothing
        // ordering them.
        //
        // the `.after(CoreSimulation)` pin is kept because it is load-bearing
        // under the `RenderFrame` host, where `sim_schedule()` IS `Update`. It is
        // VACUOUS under `Fixed60Hz` and `Ggrs` — that set lives only in the sim
        // schedule — but the ordering still holds there, because Bevy runs
        // `PreUpdate` → `RunFixedMainLoop` → `Update` and both hosts put the sim
        // ahead of `Update`. Correct in all three, load-bearing in one.
        let dialog_systems = (ambition_dialog::dialog_input, ambition_dialog::dialog_reveal_tick)
            .chain()
            .after(
                ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::CoreSimulation,
            )
            // After this frame's claims are declared, so an overlay opened
            // over the conversation captures its input from the next frame on.
            .after(ambition_input::InputSet::ResolveContext)
            .in_set(ambition_input::MenuFrameConsume)
            .in_set(ambition_dialog::DialogFrameSet::Input)
            .in_set(ambition_dialog::DialogFrameSet::MainInput)
            .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists)
            .run_if(ambition_dialog::a_conversation_is_open_or_held)
            .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                ambition_platformer2d_shared_tangle::capability::Capability::Dialogue,
            ));
        app.add_systems(Update, dialog_systems);
        // The same for each conversation beside the main one, from its own
        // seat (SIMULATION-ISLANDS N2).
        app.add_systems(
            Update,
            (ambition_dialog::slot_dialog_input, ambition_dialog::slot_dialog_reveal_tick)
                .chain()
                .after(ambition_dialog::DialogFrameSet::MainInput)
                .after(ambition_input::InputSet::ResolveContext)
                .in_set(ambition_input::MenuFrameConsume)
                .in_set(ambition_dialog::DialogFrameSet::Input)
                .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists)
                .run_if(ambition_dialog::a_slot_conversation_is_open_or_held)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Dialogue,
                )),
        );
        // no GAME installer is pushed from here any more. A game's
        // vocabulary arrives through `YarnContentBindings` from the crate that
        // owns the content — see `ambition_content::yarn_vocabulary`.
        //
        // what IS pushed from here is the one engine verb that lets
        // authored dialogue ask the condition catalog anything any installed
        // domain published. It travels the same installer seam a game's
        // vocabulary does, because the seam is how anything reaches the runner —
        // but it names no question, so a domain publishing a new one never
        // touches this line. See [`authored_conditions`].
        //
        // and its COMMAND twin, pushed the same way. Between them,
        // authored dialogue can ask any published question and ask for any
        // published verb — two lines here, forever, however many either domain
        // grows.
        use ambition_dialog::YarnBindingsAppExt as _;
        app.add_yarn_binding(authored_conditions::install_condition_binding)
            .add_yarn_binding(authored_commands::install_command_binding);
    }
}

pub mod authored_commands;
pub mod authored_conditions;

/// Why authored dialogue cannot pass a [`ParamKind::Reference`], in the one
/// place both of its surfaces read it from.
///
/// ⛔ **ONE SENTENCE, ONE COPY.** The condition and command surfaces refuse a
/// reference for the SAME reason and were saying so in two identical string
/// literals — which is a sentence that can be improved in one place and stay
/// stale in the other. The refusal itself stays with dialogue rather than moving
/// to the shared preparation road, because it is a CAPABILITY statement about
/// this surface: Yarn hands a parameter as quoted text or a typed scalar, and
/// neither is an identity. A road that can mint references says something else.
///
/// [`ParamKind::Reference`]: ambition_authored_logic::ParamKind::Reference
pub(crate) fn reference_is_not_authorable_by_dialogue(id: &str, param_name: &str) -> String {
    format!(
        "`{id}` argument `{param_name}` is a prepared reference to an occurrence, \
         and authored dialogue can only pass names, numbers and truths — a quoted \
         string is not an identity; a parameter that takes one body names it by \
         the conversation's role (`@talker`, `@initiator`)"
    )
}

/// The roles a conversation binds for its authored calls: `@talker`, the
/// body spoken to, and `@initiator`, the body that opened it, each when it
/// has an identity. A scripted conversation with neither binds none, and a
/// call naming a role it lacks is refused. A conversation opened in a live
/// room binds each role to its body in that room, so the same placement in
/// another live instance of the room is not asked or directed.
pub(crate) fn conversation_roles(
    instance: Option<&crate::ConversationInstanceId>,
) -> ambition_authored_logic::RoleBindings {
    let mut roles = ambition_authored_logic::RoleBindings::default();
    if let Some(talker) = instance.and_then(|instance| instance.talker()) {
        roles = roles.bind("talker", talker.clone());
    }
    if let Some(initiator) = instance.and_then(|instance| instance.initiator()) {
        roles = roles.bind("initiator", initiator.clone());
    }
    roles.in_room(
        instance
            .and_then(|instance| instance.room())
            .map(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::from_ordinal),
    )
}

#[cfg(test)]
mod yarn_harness;

/// Host-side dialogue bridge plugin: the reusable
/// [`ambition_dialog::YarnBridgePlugin`] plus the [`sync_dialogue_game_mode`]
/// coupling that maps the runtime's `active` flag onto Ambition's `GameMode`.
pub struct YarnBridgePlugin;

impl Plugin for YarnBridgePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ambition_dialog::YarnBridgePlugin);
        // The variables of the last session's talks go with it.
        app.add_message::<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeRetired>();
        app.add_systems(
            Update,
            ambition_dialog::retire_dialogue_runner
                .run_if(on_message::<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeRetired>),
        );
        // It acts only in the dialogue mode, so it runs only there.
        app.add_systems(
            Update,
            sync_dialogue_game_mode.run_if(bevy::prelude::in_state(
                ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue,
            )),
        );
    }
}

/// Map the reusable runtime's `DialogState.active` onto Ambition's session
/// `GameMode`. Entering `Dialogue` stays the interaction system's job (it sets
/// the mode when it starts a conversation); this closes the loop by returning
/// to `Playing` the moment the conversation ends.
fn sync_dialogue_game_mode(
    dialogue: Res<ambition_dialog::DialogState>,
    mode: Res<State<ambition_platformer2d_shared_tangle::schedule::GameMode>>,
    mut next_mode: ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>,
) {
    if matches!(
        mode.get(),
        ambition_platformer2d_shared_tangle::schedule::GameMode::Dialogue
    ) && !dialogue.active()
    {
        ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
            ambition_platformer2d_shared_tangle::schedule::GameMode::Playing,
            "dialogue_closed",
        );
        next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Playing);
    }
}

#[cfg(test)]
mod role_room_tests {
    use ambition_authored_logic::AuthoredArg;
    use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    /// SS7: a conversation opened in a live room binds `@talker` to its body
    /// THERE (the same placement can live in another instance of the room);
    /// a scripted conversation with no room binds the bare id.
    #[test]
    fn a_conversation_binds_its_roles_in_the_room_it_opened_in() {
        let context = ambition_dialog::DialogueContext::default();
        let talker = SimId::placement("npc_alice");
        let args = [AuthoredArg::Role("talker".into())];
        let opened = crate::ConversationInstanceId::mint_in_room(Some(3), 7, "chat", None, Some(talker.clone()), &context);
        assert_eq!(
            super::conversation_roles(Some(&opened)).bind_args(&args).unwrap(),
            [AuthoredArg::Occupant(talker.clone(), LiveRoomInstance::from_ordinal(3))]
        );
        let scripted = crate::ConversationInstanceId::mint(7, "chat", None, Some(talker.clone()), &context);
        assert_eq!(super::conversation_roles(Some(&scripted)).bind_args(&args).unwrap(), [AuthoredArg::Reference(talker)]);
    }
}
