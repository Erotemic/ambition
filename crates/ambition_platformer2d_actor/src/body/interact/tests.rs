use super::*;
use ambition_vfx::vfx::VfxInRoom;
use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_platformer2d_interaction::switches::SwitchFeature;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use bevy::prelude::{App, NextState, Update};

/// One room with no doors, the room every body here is in: the interaction
/// asks the live room whether a door is nearer than a body to talk to, and
/// production installs the room set with the session.
pub(super) fn install_a_room_without_doors(app: &mut App) {
    // And the selection the executor follows, which production installs
    // beside the room set.
    app.init_resource::<ambition_platformer2d_interaction::InteractSelection>();
    let world = ae::World::new("room", ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, Vec::new());
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "room",
            vec![ambition_platformer2d_world::rooms::RoomSpec::new("room", world)],
            Vec::new(),
        ),
    );
}

/// The switch ids this tick's interactions activated.
///
/// Not the switch's state, which is the save's: the interaction's own output is
/// the `SwitchActivated` message, and the toggle happens downstream when it is
/// drained.
fn activated(app: &App) -> Vec<String> {
    app.world()
        .resource::<bevy::ecs::message::Messages<SwitchActivated>>()
        .iter_current_update_messages()
        .map(|m| m.activation.id.clone())
        .collect()
}

fn spawn_interaction_player(app: &mut App, pos: ae::Vec2) -> Entity {
    let scratch = ambition_platformer2d_core::BodyClusterScratch::new_with_abilities(pos, ae::AbilitySet::sandbox_all());
    let bundle = crate::avatar::PlayerSimulationBundle::from_scratch(
        scratch,
        ambition_characters::actor::Health::new(10),
    );
    let player = app.world_mut().spawn(bundle).id();
    // The interact buffer is SLOT state now (published from the device); prime
    // the primary controller's slot so the system sees a live buffered interact.
    app.world_mut()
        .get_resource_or_insert_with(ambition_characters::control::SlotInteractionState::default)
        .primary_mut()
        .interact_buffer_timer = 0.15;
    player
}

/// Like [`spawn_interaction_player`], but also gives the home avatar the canonical
/// `CharacterForm` identity `simulation_world` attaches in production — so dialogue
/// speaks as the ENTITY's worn character, not an app-local resource.
fn spawn_interaction_player_wearing(app: &mut App, pos: ae::Vec2, worn: &str) -> Entity {
    let player = spawn_interaction_player(app, pos);
    app.world_mut()
        .entity_mut(player)
        .insert(ambition_characters::actor::CharacterForm::new(worn));
    player
}

#[test]
fn buffered_interact_toggles_an_adjacent_switch() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = App::new();
    install_a_room_without_doors(&mut app);
    app.insert_resource(GameplayBanner::default());
    app.insert_resource(ambition_dialog::DialogState::default());
    //  the AUTHORITY travels with the read-model. `interact_ecs_actors_and_
    // switches` opens a conversation in the simulation and shows it in the UI,
    // so a fixture with only the second half fails Bevy's param validation.
    //  NOT solved by making the param `Option`: that waiver would answer "may
    // this be absent" when the question is who OWNS registering it, and in
    // production the feature plugin does.
    app.init_resource::<ambition_conversation::ActiveConversation>();
    app.init_resource::<ambition_conversation::PresentedConversation>();
    app.init_resource::<ambition_dialog::DialogueNodeIndex>();
    app.insert_resource(NextState::<
        ambition_platformer2d_shared_tangle::schedule::GameMode,
    >::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<QuestAdvanceRequested>();
    app.add_message::<SwitchActivated>();
    app.add_message::<ambition_platformer2d_interaction::ActivationCommitted>();
    app.add_message::<VfxInRoom>();
    spawn_interaction_player(&mut app, center);

    let _switch = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            FeatureId::new("gate_switch"),
            FeatureName::new("Gate Switch"),
            CenteredAabb::from_center_size(center, ae::Vec2::new(24.0, 24.0)),
            SwitchFeature::new(ambition_platformer2d_interaction::switches::SwitchActivation {
                id: "gate_switch".into(),
                action: "open".into(),
                target_encounter: String::new(),
            }),
        ))
        .id();

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    assert!(
        activated(&app) == ["gate_switch"],
        "a buffered interact on an adjacent switch should activate it"
    );
}

#[test]
fn interact_lands_on_the_controlled_subject_not_the_vacated_home_avatar() {
    use ambition_platformer2d_core::BodyKinematics;
    use ambition_platformer2d_shared_tangle::markers::ControlledSubject;

    let home_pos = ae::Vec2::new(0.0, 0.0);
    let subject_pos = ae::Vec2::new(600.0, 0.0);

    let mut app = App::new();
    install_a_room_without_doors(&mut app);
    app.insert_resource(GameplayBanner::default());
    app.insert_resource(ambition_dialog::DialogState::default());
    //  the AUTHORITY travels with the read-model. `interact_ecs_actors_and_
    // switches` opens a conversation in the simulation and shows it in the UI,
    // so a fixture with only the second half fails Bevy's param validation.
    //  NOT solved by making the param `Option`: that waiver would answer "may
    // this be absent" when the question is who OWNS registering it, and in
    // production the feature plugin does.
    app.init_resource::<ambition_conversation::ActiveConversation>();
    app.init_resource::<ambition_conversation::PresentedConversation>();
    app.init_resource::<ambition_dialog::DialogueNodeIndex>();
    app.insert_resource(NextState::<
        ambition_platformer2d_shared_tangle::schedule::GameMode,
    >::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<QuestAdvanceRequested>();
    app.add_message::<SwitchActivated>();
    app.add_message::<ambition_platformer2d_interaction::ActivationCommitted>();
    app.add_message::<VfxInRoom>();

    // Slot-0 input surface: the home avatar, far from the switch, with a
    // buffered interact press from the device.
    spawn_interaction_player(&mut app, home_pos);

    // The possessed body the player is DRIVING, standing on the switch.
    let subject = app
        .world_mut()
        .spawn(BodyKinematics { material: Default::default(),
            pos: subject_pos,
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(24.0, 40.0),
            facing: 1.0,
        })
        .id();
    app.insert_resource(ControlledSubject(Some(subject)));

    // A switch next to the DRIVEN body...
    let _near_subject = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            FeatureId::new("subject_switch"),
            FeatureName::new("Subject Switch"),
            CenteredAabb::from_center_size(subject_pos, ae::Vec2::new(24.0, 24.0)),
            SwitchFeature::new(ambition_platformer2d_interaction::switches::SwitchActivation {
                id: "subject_switch".into(),
                action: "open".into(),
                target_encounter: String::new(),
            }),
        ))
        .id();

    // ...and a decoy next to the vacated home avatar, which must NOT fire.
    let _near_home = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            FeatureId::new("home_switch"),
            FeatureName::new("Home Switch"),
            CenteredAabb::from_center_size(home_pos, ae::Vec2::new(24.0, 24.0)),
            SwitchFeature::new(ambition_platformer2d_interaction::switches::SwitchActivation {
                id: "home_switch".into(),
                action: "open".into(),
                target_encounter: String::new(),
            }),
        ))
        .id();

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    assert_eq!(
        activated(&app),
        ["subject_switch"],
        "interact should activate the switch next to the CONTROLLED body, and \
         must NOT reach the switch next to the vacated home avatar"
    );
}

/// Spawn a talkable Hall-style pedestal: a peaceful actor that IS a catalog
/// character (`character_id`) and offers a dialogue node.
fn spawn_pedestal(app: &mut App, pos: ae::Vec2, character_id: &str, dialogue_id: &str) -> Entity {
    let interactable = ambition_interaction::Interactable::new(
        "hall_pedestal_placement",
        "Talk",
        ae::Aabb::new(pos, ae::Vec2::new(24.0, 40.0)),
        ambition_interaction::InteractionKind::Npc {
            character_id: Some(character_id.to_string()),
            dialogue_id: Some(dialogue_id.to_string()),
            patrol_radius: 0.0,
            patrol_path_id: None,
            brain_override: None,
        },
    );
    app.world_mut()
        .spawn((
            FeatureSimEntity,
            CenteredAabb::from_center_size(pos, ae::Vec2::new(24.0, 40.0)),
            ActorDisposition::Peaceful,
            ActorIdentity::new("hall_pedestal_placement", "Player"),
            ActorInteraction {
                interactable,
            },
        ))
        .id()
}

fn dialogue_app(nodes: &[&str]) -> App {
    let mut app = App::new();
    install_a_room_without_doors(&mut app);
    app.insert_resource(GameplayBanner::default());
    app.insert_resource(ambition_dialog::DialogState::default());
    //  the AUTHORITY travels with the read-model. `interact_ecs_actors_and_
    // switches` opens a conversation in the simulation and shows it in the UI,
    // so a fixture with only the second half fails Bevy's param validation.
    //  NOT solved by making the param `Option`: that waiver would answer "may
    // this be absent" when the question is who OWNS registering it, and in
    // production the feature plugin does.
    app.init_resource::<ambition_conversation::ActiveConversation>();
    app.init_resource::<ambition_conversation::PresentedConversation>();
    let mut index = ambition_dialog::DialogueNodeIndex::default();
    index.populate(nodes.iter().map(|n| (*n).to_string()));
    app.insert_resource(index);
    app.insert_resource(NextState::<
        ambition_platformer2d_shared_tangle::schedule::GameMode,
    >::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<QuestAdvanceRequested>();
    app.add_message::<SwitchActivated>();
    app.add_message::<ambition_platformer2d_interaction::ActivationCommitted>();
    app.add_message::<VfxInRoom>();
    app
}

/// Wearing a DIFFERENT character: an ordinary conversation, on the node the
/// pedestal authored.
#[test]
fn a_visitor_gets_the_pedestals_ordinary_node() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_player", "hall_player__self"]);
    spawn_interaction_player_wearing(&mut app, center, "goblin");
    spawn_pedestal(&mut app, center, "player_robot_v3", "hall_player");

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let state = app.world().resource::<ambition_dialog::DialogState>();
    assert!(state.active());
    assert_eq!(state.dialogue_id(), "hall_player");
}

/// Wearing the pedestal's OWN character, with a self branch authored: the
/// engine enters that branch instead.
#[test]
fn wearing_the_pedestals_character_enters_the_self_branch() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_player", "hall_player__self"]);
    spawn_interaction_player_wearing(&mut app, center, "player_robot_v3");
    spawn_pedestal(&mut app, center, "player_robot_v3", "hall_player");

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let state = app.world().resource::<ambition_dialog::DialogState>();
    assert!(state.active());
    assert_eq!(
        state.dialogue_id(),
        "hall_player__self",
        "the speaker IS the listener, and content authored a self branch"
    );
}

/// The engine default. Wearing the pedestal's character with NO self branch
/// authored: the interaction never happens — and leaves no trace. Not a
/// dialogue that opens and closes, not a consumed press, not a quest event.
#[test]
fn self_talk_without_a_self_branch_is_suppressed_without_a_trace() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_player"]);
    spawn_interaction_player_wearing(&mut app, center, "player_robot_v3");
    spawn_pedestal(&mut app, center, "player_robot_v3", "hall_player");

    // Pre-poison: if the system returns early for the WRONG reason, these
    // stay as-set and the assertions below would pass vacuously.
    app.world_mut()
        .resource_mut::<GameplayBanner>()
        .show("sentinel", 9.0);

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let world = app.world();
    assert!(
        !world.resource::<ambition_dialog::DialogState>().active(),
        "no conversation may open"
    );
    // Every banner, a room's too: an interaction shows its banner in its room.
    assert_eq!(
        world.resource::<GameplayBanner>().shown().collect::<Vec<_>>(),
        ["sentinel"],
        "no banner may be shown — the interaction did not happen"
    );
    assert!(
        world
            .resource::<ambition_characters::control::SlotInteractionState>()
            .primary()
            .buffered(),
        "the buffered press is NOT consumed: the player may still interact \
         with something else"
    );
    let quests = world.resource::<bevy::ecs::message::Messages<QuestAdvanceRequested>>();
    assert_eq!(quests.len(), 0, "no `NpcTalked` may fire");
    let flags = world.resource::<bevy::ecs::message::Messages<SetFlagsRequested>>();
    assert_eq!(flags.len(), 0, "no `..._talked` flag may be set");
}

/// An index that never saw a compiled Yarn project (headless, RL, the frames
/// before the runner spawns) must not swallow interactions.
#[test]
fn an_unpopulated_node_index_never_suppresses() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&[]);
    app.insert_resource(ambition_dialog::DialogueNodeIndex::default());
    spawn_interaction_player_wearing(&mut app, center, "player_robot_v3");
    spawn_pedestal(&mut app, center, "player_robot_v3", "hall_player");

    //  the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let state = app.world().resource::<ambition_dialog::DialogState>();
    assert!(state.active(), "not knowing is not grounds for suppressing");
    assert_eq!(state.dialogue_id(), "hall_player");
}

// The geometry half was already right — `interact_lands_on_the_controlled_
// subject_not_the_vacated_home_avatar` above pins it. Two halves were not: the interaction POSE
// was written unconditionally to whatever carried `PrimaryPlayer`, and the buffered press was
// read from and cleared on SLOT 0 whichever seat was actually driving.

/// The resources `interact_ecs_actors_and_switches` needs, and nothing else.
fn interaction_app() -> App {
    let mut app = App::new();
    install_a_room_without_doors(&mut app);
    app.insert_resource(GameplayBanner::default());
    app.insert_resource(ambition_dialog::DialogState::default());
    app.init_resource::<ambition_conversation::ActiveConversation>();
    app.init_resource::<ambition_conversation::PresentedConversation>();
    app.init_resource::<ambition_dialog::DialogueNodeIndex>();
    app.insert_resource(NextState::<
        ambition_platformer2d_shared_tangle::schedule::GameMode,
    >::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<QuestAdvanceRequested>();
    app.add_message::<SwitchActivated>();
    app.add_message::<ambition_platformer2d_interaction::ActivationCommitted>();
    app.add_message::<VfxInRoom>();
    //  the SEAT is spawned on the body, because it IS the input road. `ActingParticipant`
    // answers *which seat drives this body* off `DrivingParticipant`, and a fixture whose
    // bodies carried no seat would hand every reader `None` — which `acting_slot` turns into
    // `PRIMARY`.
    //
    //  the possession reconcile is deliberately NOT here: it only moves the
    // primary seat between a home avatar and a possessed body, and no possession
    // happens in this fixture.
    app.add_systems(Update, (selection::select_interactions, interact_ecs_actors_and_switches).chain());
    app
}

fn spawn_switch(app: &mut App, id: &str, pos: ae::Vec2) -> Entity {
    app.world_mut()
        .spawn((
            FeatureSimEntity,
            FeatureId::new(id),
            FeatureName::new(id),
            CenteredAabb::from_center_size(pos, ae::Vec2::new(24.0, 24.0)),
            SwitchFeature::new(ambition_platformer2d_interaction::switches::SwitchActivation {
                id: id.into(),
                action: "open".into(),
                target_encounter: String::new(),
            }),
        ))
        .id()
}

/// A body a seat is driving: kinematics, a pose to play, and the seat that says
/// WHOSE body it is.
fn spawn_driven_body(app: &mut App, pos: ae::Vec2, slot: u8) -> Entity {
    app.world_mut()
        .spawn((
            ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(24.0, 40.0),
                facing: 1.0,
            },
            ambition_characters::actor::BodyAnimFacts::default(),
            ambition_characters::control::DrivingParticipant(
                ambition_characters::control::PlayerSlot(slot),
            ),
        ))
        .id()
}

fn buffer_interact(app: &mut App, slot: u8, secs: f32) {
    let mut state = app
        .world_mut()
        .get_resource_or_insert_with(ambition_characters::control::SlotInteractionState::default);
    state
        .get_mut(ambition_characters::control::PlayerSlot(slot))
        .expect("slot is in range")
        .interact_buffer_timer = secs;
}

fn buffered_secs(app: &App, slot: u8) -> f32 {
    app.world()
        .resource::<ambition_characters::control::SlotInteractionState>()
        .get(ambition_characters::control::PlayerSlot(slot))
        .interact_buffer_timer
}

/// The body that acted plays the pose; the body left behind plays nothing.
#[test]
fn the_interact_pose_lands_on_the_body_that_acted() {
    use ambition_platformer2d_shared_tangle::markers::ControlledSubject;

    let home_pos = ae::Vec2::new(0.0, 0.0);
    let subject_pos = ae::Vec2::new(600.0, 0.0);

    let mut app = interaction_app();
    let home = spawn_interaction_player(&mut app, home_pos);
    let subject = spawn_driven_body(&mut app, subject_pos, 0);
    app.insert_resource(ControlledSubject(Some(subject)));
    spawn_switch(&mut app, "subject_switch", subject_pos);

    app.update();

    assert!(
        activated(&app) == ["subject_switch"],
        "the interaction did not happen at all, so neither pose assertion below \
         could have failed"
    );
    assert!(
        app.world()
            .get::<ambition_characters::actor::BodyAnimFacts>(subject)
            .unwrap()
            .interact_anim_timer
            > 0.0,
        "the possessed body did the interacting and plays no reach-and-open pose"
    );
    assert_eq!(
        app.world()
            .get::<ambition_characters::actor::BodyAnimFacts>(home)
            .unwrap()
            .interact_anim_timer,
        0.0,
        "the VACATED home avatar played the interaction animation: the pose was \
         written to whatever carries `PrimaryPlayer` rather than to the body that acted"
    );
}

/// A second seat interacts with its OWN press.
///
///  the discriminating half is what is left behind: seat 0's press is still
/// buffered afterwards, because seat 1 spent seat 1's.
#[test]
fn a_second_seat_spends_its_own_buffered_interact() {
    use ambition_platformer2d_shared_tangle::markers::ControlledSubject;

    let subject_pos = ae::Vec2::new(600.0, 0.0);
    let mut app = interaction_app();
    // The home avatar exists and is holding a press of its own, which must
    // survive untouched.
    spawn_interaction_player(&mut app, ae::Vec2::new(0.0, 0.0));
    buffer_interact(&mut app, 0, 0.15);
    buffer_interact(&mut app, 1, 0.15);

    let subject = spawn_driven_body(&mut app, subject_pos, 1);
    app.insert_resource(ControlledSubject(Some(subject)));
    spawn_switch(&mut app, "subject_switch", subject_pos);

    app.update();

    assert!(
        activated(&app) == ["subject_switch"],
        "seat 1's body was in reach with a live buffered press and nothing happened"
    );
    assert_eq!(
        buffered_secs(&app, 1),
        0.0,
        "the acting seat's press was not spent"
    );
    assert_eq!(
        buffered_secs(&app, 0),
        0.15,
        "seat 1's interaction consumed SEAT 0's buffered press — the system read and \
         cleared slot 0 whichever seat was actually driving, so a co-op partner's \
         queued interact vanished when somebody else opened a door"
    );
}

/// The negative direction, with positive evidence that the road is live.
#[test]
fn a_seat_that_pressed_nothing_does_not_interact_on_another_seats_press() {
    use ambition_platformer2d_shared_tangle::markers::ControlledSubject;

    let subject_pos = ae::Vec2::new(600.0, 0.0);
    let mut app = interaction_app();
    spawn_interaction_player(&mut app, ae::Vec2::new(0.0, 0.0));
    buffer_interact(&mut app, 0, 0.15);
    buffer_interact(&mut app, 1, 0.0);

    let subject = spawn_driven_body(&mut app, subject_pos, 1);
    app.insert_resource(ControlledSubject(Some(subject)));
    spawn_switch(&mut app, "subject_switch", subject_pos);

    app.update();

    assert!(
        activated(&app).is_empty(),
        "seat 0's press worked a switch that only seat 1's body was standing on"
    );

    //  the road is live: the same fixture, with seat 1 pressing, DOES fire.
    // Without this the assertion above would also pass on a world where the
    // press could never reach the simulation at all.
    buffer_interact(&mut app, 1, 0.15);
    app.update();
    assert!(
        activated(&app) == ["subject_switch"],
        "seat 1's own press did not work its own switch either, so the assertion \
         above proved nothing about WHOSE press was read"
    );
}

/// ⭐⭐ TWO DRIVEN BODIES EACH FLIP THEIR OWN SWITCH, IN ONE TICK.
///
/// ⛔⛔ THIS SYSTEM RESOLVED ONE `ControlledSubject`, so on a couch stage the
/// second seat could stand on a switch and press interact forever. The gesture
/// half was already per-body — `ActingParticipant` keys the buffered interact
/// off the body's own driving slot — and only the SUBJECT was singular.
///
/// ⛔ AND THE SWITCH LOOP'S `return` ENDED THE SYSTEM. "Once we flip one we
/// stop" is right PER BODY and wrong for the population: seat a flipping its
/// switch would have stopped seat b flipping a different one. It is a `break`
/// out of the switch loop now.
#[test]
fn two_driven_bodies_each_flip_their_own_switch() {
    use ambition_characters::control::{PlayerSlot, SlotInteractionState};

    let mut app = interaction_app();
    app.insert_resource(ambition_platformer2d_shared_tangle::markers::ControlledSubject(None));
    {
        let mut gestures = app
            .world_mut()
            .get_resource_or_insert_with(SlotInteractionState::default);
        gestures.primary_mut().interact_buffer_timer = 0.5;
        if let Some(second) = gestures.get_mut(PlayerSlot(1)) {
            second.interact_buffer_timer = 0.5;
        }
    }

    let _a = spawn_driven_body(&mut app, ae::Vec2::new(100.0, 100.0), 0);
    let _b = spawn_driven_body(&mut app, ae::Vec2::new(900.0, 100.0), 1);
    spawn_switch(&mut app, "switch_a", ae::Vec2::new(100.0, 100.0));
    spawn_switch(&mut app, "switch_b", ae::Vec2::new(900.0, 100.0));

    app.update();

    let mut fired = activated(&app);
    fired.sort();
    assert_eq!(fired, ["switch_a", "switch_b"], "each seat activates its own switch");
}

/// OW1 cut 7b: a body presses only a switch in its own live room.
///
/// Alice (slot 0) is in live room #0 and Bob (slot 1) in #1, at one
/// position, and a switch stands there in each room. Each press activates
/// only the switch of the presser's own room, and the activation names that
/// room. When the loop did not ask the rooms, both bodies reached the first
/// switch found. The control, one room with no stamps, is
/// `two_driven_bodies_each_flip_their_own_switch`.
#[test]
fn a_body_presses_only_the_switch_in_its_own_live_room() {
    use ambition_characters::control::{PlayerSlot, SlotInteractionState};
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};

    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    let mut app = interaction_app();
    app.insert_resource(ambition_platformer2d_shared_tangle::markers::ControlledSubject(None));
    {
        let mut gestures = app
            .world_mut()
            .get_resource_or_insert_with(SlotInteractionState::default);
        gestures.primary_mut().interact_buffer_timer = 0.5;
        if let Some(second) = gestures.get_mut(PlayerSlot(1)) {
            second.interact_buffer_timer = 0.5;
        }
    }
    let at = ae::Vec2::new(100.0, 100.0);
    for (slot, switch, room) in [(0, "switch_a", first), (1, "switch_b", second)] {
        app.world_mut().spawn((RoomInstanceRoot, room));
        let body = spawn_driven_body(&mut app, at, slot);
        app.world_mut().entity_mut(body).insert(InRoomInstance(room));
        let switch = spawn_switch(&mut app, switch, at);
        app.world_mut().entity_mut(switch).insert(InRoomInstance(room));
    }

    app.update();

    let mut fired: Vec<(String, Option<LiveRoomInstance>)> = app
        .world()
        .resource::<bevy::ecs::message::Messages<SwitchActivated>>()
        .iter_current_update_messages()
        .map(|message| (message.activation.id.clone(), message.room))
        .collect();
    fired.sort();
    assert_eq!(
        fired,
        [("switch_a".to_string(), Some(first)), ("switch_b".to_string(), Some(second))],
        "each body did not press only the switch in its own live room"
    );
}

/// A body talks only to the NPC of its own live room. Two live rooms each
/// hold an NPC at one position, each with its own dialogue, and the player
/// stands there, in the second room, and presses interact. The conversation
/// that opens is the one of the NPC in the second room. Two live rooms share
/// one coordinate space, so the position alone does not say which NPC the
/// body reaches. When the loop did not ask the rooms, the body reached the
/// first NPC found.
#[test]
fn a_body_talks_only_to_the_npc_of_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_first", "hall_second"]);
    for (room, dialogue) in rooms.into_iter().zip(["hall_first", "hall_second"]) {
        app.world_mut().spawn((RoomInstanceRoot, room));
        let npc = spawn_pedestal(&mut app, center, "player_robot_v3", dialogue);
        app.world_mut().entity_mut(npc).insert(InRoomInstance(room));
    }
    let player = spawn_interaction_player_wearing(&mut app, center, "goblin");
    app.world_mut().entity_mut(player).insert(InRoomInstance(rooms[1]));
    app.add_systems(
        Update,
        (
            // The press goes to what it is selected for: the selection runs first.
            selection::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let state = app.world().resource::<ambition_dialog::DialogState>();
    assert_eq!(
        (state.active(), state.dialogue_id()),
        (true, "hall_second"),
        "(a conversation opened, its dialogue): the player is in the second room"
    );
}

/// Interaction reach follows the physical body envelope.
#[test]
fn a_body_in_sideways_gravity_reaches_the_switch_its_own_box_touches() {
    let reaches = |offset: ae::Vec2| {
        let mut app = interaction_app();
        let center = ae::Vec2::new(100.0, 100.0);
        let body = spawn_driven_body(&mut app, center, 0);
        app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap().material =
            ae::frame::BodyMaterial::default().turned(-std::f64::consts::FRAC_PI_2).unwrap();
        spawn_switch(&mut app, "gate_switch", center + offset);
        buffer_interact(&mut app, 0, 0.5);
        app.update();
        activated(&app) == ["gate_switch"]
    };
    assert!(
        reaches(ae::Vec2::new(26.0, 0.0)),
        "the switch past the end of the body is in its reach, and the press must activate it"
    );
    assert!(
        !reaches(ae::Vec2::new(0.0, 26.0)),
        "the switch beside the body is not in its reach, and the press must not activate it"
    );
}

/// ⭐ Q63: A FACING-GATED SWITCH REFUSES A BODY THAT FACES AWAY. The body faces
/// right. A gated switch on its left is not activated; the controls are the
/// same gated switch on its right, and an ungated switch on its left.
#[test]
fn a_facing_gated_switch_refuses_a_body_that_faces_away() {
    let activated_by_a_press = |offset: f32, gated: bool| -> Vec<String> {
        let mut app = interaction_app();
        spawn_driven_body(&mut app, ae::Vec2::ZERO, 0);
        buffer_interact(&mut app, 0, 0.15);
        let switch = spawn_switch(&mut app, "gate", ae::Vec2::new(offset, 0.0));
        if gated {
            app.world_mut()
                .entity_mut(switch)
                .insert(ambition_combat::components::RequiresFacing);
        }
        app.update();
        activated(&app)
    };
    assert_eq!(
        (
            activated_by_a_press(-10.0, true),
            activated_by_a_press(10.0, true),
            activated_by_a_press(-10.0, false),
        ),
        (Vec::<String>::new(), vec!["gate".to_string()], vec!["gate".to_string()]),
        "(gated behind, gated ahead, ungated behind): the switches a press activated"
    );
}

/// ⭐ Q63: A FACING-GATED PERSON IS NOT TALKED TO FROM BEHIND. The control is
/// the same person in front of the body.
#[test]
fn a_facing_gated_person_is_not_talked_to_from_behind() {
    let talks = |offset: f32| -> bool {
        let center = ae::Vec2::new(100.0, 100.0);
        let mut app = dialogue_app(&["hall_player", "hall_player__self"]);
        let player = spawn_interaction_player_wearing(&mut app, center, "goblin");
        app.world_mut()
            .get_mut::<ambition_platformer2d_core::BodyKinematics>(player)
            .expect("the player has a body")
            .facing = 1.0;
        let pedestal = spawn_pedestal(
            &mut app,
            center + ae::Vec2::new(offset, 0.0),
            "player_robot_v3",
            "hall_player",
        );
        app.world_mut()
            .entity_mut(pedestal)
            .insert(ambition_combat::components::RequiresFacing);
        app.add_systems(
            Update,
            (
                selection::select_interactions,
                interact_ecs_actors_and_switches,
                ambition_conversation::project_the_dialog_ui_from_the_conversation,
            )
                .chain(),
        );
        app.update();
        app.world().resource::<ambition_dialog::DialogState>().active()
    };
    assert_eq!(
        (talks(-10.0), talks(10.0)),
        (false, true),
        "(behind the body, in front of it): a conversation opened"
    );
}

/// ISL-2d: a talk is its talker's room's act. Its flags are dated in that
/// room at this tick, and its `NpcTalked` step is queued under a cause the
/// room's rewind can take back.
#[test]
fn a_talk_is_dated_in_the_talkers_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot, RoomWrite};
    let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_first", "hall_second"]);
    app.insert_resource(ambition_time::SimTick(7));
    for (room, dialogue) in rooms.into_iter().zip(["hall_first", "hall_second"]) {
        app.world_mut().spawn((RoomInstanceRoot, room));
        let npc = spawn_pedestal(&mut app, center, "player_robot_v3", dialogue);
        app.world_mut().entity_mut(npc).insert(InRoomInstance(room));
    }
    let player = spawn_interaction_player_wearing(&mut app, center, "goblin");
    app.world_mut().entity_mut(player).insert(InRoomInstance(rooms[1]));
    app.add_systems(Update, (selection::select_interactions, interact_ecs_actors_and_switches).chain());
    app.update();

    let dated = Some(RoomWrite { room: rooms[1], tick: 7 });
    let flags: Vec<_> = app
        .world()
        .resource::<bevy::ecs::message::Messages<SetFlagsRequested>>()
        .iter_current_update_messages()
        .map(|flag| flag.written)
        .collect();
    assert!(!flags.is_empty() && flags.iter().all(|written| *written == dated), "the talk's flags were not dated in the talker's room: {flags:?}");
    let dated_events: Vec<_> = app
        .world()
        .resource::<bevy::ecs::message::Messages<QuestAdvanceRequested>>()
        .iter_current_update_messages()
        .map(|request| request.1)
        .collect();
    assert_eq!(dated_events, [Some((rooms[1].ordinal(), 7))], "the talk's quest step was not dated in the talker's room");
}

/// The response belongs to the character's voice, not its placement kind.
fn install_reply_cast(app: &mut App) {
    use ambition_characters::actor::character_catalog::{CharacterCatalog, parse_catalog};
    let catalog = CharacterCatalog::from_data(parse_catalog(r#"(
        brain_presets: { "idle": StandStill },
        action_set_presets: { "peaceful": (move_style: Walk) },
        characters: {
            "creature": (
                display_name: "Creature", manifest: "c_spritesheet.ron",
                tier: MainHall, body_kind: Standard, composition: None,
                default_brain: "idle", default_action_set: "peaceful", tags: [],
                barks: (on_interact: ["Ribbit"]),
            ),
            "silent": (
                display_name: "Silent", manifest: "s_spritesheet.ron",
                tier: MainHall, body_kind: Standard, composition: None,
                default_brain: "idle", default_action_set: "peaceful", tags: [],
                fallback_dialogue: ["Not an interaction response."],
            ),
        },
    )"#));
    app.insert_resource(ambition_characters::prepared::prepare_cast_for_test(&catalog, []));
}

fn spawn_reply_body(app: &mut App, pos: ae::Vec2, worn: &str) -> Entity {
    app.world_mut().spawn((
        FeatureSimEntity,
        CenteredAabb::from_center_size(pos, ae::Vec2::new(16.0, 16.0)),
        ActorDisposition::Peaceful,
        ActorIdentity::new("creature_placement", "Creature"),
        CharacterForm::new(worn),
        ambition_combat::components::ActorAggression::passive(),
        ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(3)),
    )).id()
}

#[derive(Resource, Default)]
struct CapturedReplies(Vec<String>);

fn capture_replies(mut reader: MessageReader<VfxInRoom>, mut replies: ResMut<CapturedReplies>) {
    for message in reader.read() {
        if let VfxMessage::SpeechBubble { text, .. } = &message.vfx {
            replies.0.push(text.clone());
        }
    }
}

fn install_reply_capture(app: &mut App) {
    app.init_resource::<CapturedReplies>();
    app.add_systems(Update, capture_replies.after(interact_ecs_actors_and_switches));
}

#[test]
fn a_short_reply_consumes_only_the_acting_seats_press() {
    let mut app = interaction_app();
    install_reply_cast(&mut app);
    install_reply_capture(&mut app);
    let pos = ae::Vec2::new(100.0, 100.0);
    let player = spawn_driven_body(&mut app, pos, 0);
    let other = spawn_driven_body(&mut app, pos + ae::Vec2::new(300.0, 0.0), 1);
    let creature = spawn_reply_body(&mut app, pos, "creature");
    buffer_interact(&mut app, 0, 0.15);
    buffer_interact(&mut app, 1, 0.15);
    app.update();

    let choice = app.world().resource::<ambition_platformer2d_interaction::InteractSelection>()
        .of(player).expect("the reply is offered to the player");
    assert_eq!(choice.operation, InteractOperation::Talk);
    assert_eq!(choice.target, Some(creature));
    assert_eq!(app.world().resource::<CapturedReplies>().0, ["Ribbit"]);
    assert_eq!(buffered_secs(&app, 0), 0.0);
    assert_eq!(buffered_secs(&app, 1), 0.15);
    assert!(!app.world().resource::<ambition_conversation::ActiveConversation>().is_live());
    assert!(!app.world().resource::<ambition_dialog::DialogState>().active());
    assert!(matches!(app.world().resource::<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>(), NextState::Unchanged));
    assert!(app.world().get::<ambition_characters::control::ControlHolds>(player).is_none());
    assert!(app.world().get::<ambition_characters::control::ControlHolds>(creature).is_none());
    assert_eq!(app.world().get::<ambition_characters::actor::BodyAnimFacts>(player).unwrap().interact_anim_timer, 0.0);
    assert!(app.world().resource::<bevy::ecs::message::Messages<SetFlagsRequested>>().iter_current_update_messages().next().is_none());
    assert!(app.world().resource::<bevy::ecs::message::Messages<QuestAdvanceRequested>>().iter_current_update_messages().next().is_none());

    // No new press, no reply. A different seat may interact on its own.
    app.update();
    assert_eq!(app.world().resource::<CapturedReplies>().0, ["Ribbit"]);
    app.world_mut().get_mut::<ambition_platformer2d_core::BodyKinematics>(other).unwrap().pos = pos;
    app.update();
    assert_eq!(app.world().resource::<CapturedReplies>().0, ["Ribbit", "Ribbit"]);
    assert_eq!(buffered_secs(&app, 1), 0.0);
    buffer_interact(&mut app, 0, 0.15);
    app.update();
    assert_eq!(app.world().resource::<CapturedReplies>().0, ["Ribbit", "Ribbit", "Ribbit"]);
}

#[test]
fn a_short_reply_requires_a_reachable_living_willing_authored_body() {
    for refusal in ["fallback", "hostile", "dead", "distant"] {
        let mut app = interaction_app();
        install_reply_cast(&mut app);
        install_reply_capture(&mut app);
        let pos = ae::Vec2::new(100.0, 100.0);
        let player = spawn_driven_body(&mut app, pos, 0);
        let creature = spawn_reply_body(
            &mut app,
            if refusal == "distant" { pos + ae::Vec2::new(300.0, 0.0) } else { pos },
            if refusal == "fallback" { "silent" } else { "creature" },
        );
        if refusal == "hostile" {
            app.world_mut().entity_mut(creature).insert((ActorDisposition::Hostile,
                ambition_combat::components::ActorAggression::hostile()));
        }
        if refusal == "dead" {
            app.world_mut().get_mut::<ambition_characters::actor::BodyHealth>(creature).unwrap().health.current = 0;
        }
        buffer_interact(&mut app, 0, 0.15);
        app.update();
        assert!(app.world().resource::<ambition_platformer2d_interaction::InteractSelection>().of(player).is_none(), "{refusal}");
        assert!(app.world().resource::<CapturedReplies>().0.is_empty(), "{refusal}");
        assert_eq!(buffered_secs(&app, 0), 0.15, "{refusal}");
    }
}

#[test]
fn an_explicit_conversation_takes_precedence_over_a_short_reply() {
    let pos = ae::Vec2::new(100.0, 100.0);
    let mut app = dialogue_app(&["hall_creature"]);
    install_reply_cast(&mut app);
    install_reply_capture(&mut app);
    spawn_interaction_player_wearing(&mut app, pos, "goblin");
    let creature = spawn_pedestal(&mut app, pos, "creature", "hall_creature");
    app.world_mut().entity_mut(creature).insert(CharacterForm::new("creature"));
    app.add_systems(Update, (
        selection::select_interactions,
        interact_ecs_actors_and_switches,
        ambition_conversation::project_the_dialog_ui_from_the_conversation,
    ).chain());
    app.update();
    assert!(app.world().resource::<CapturedReplies>().0.is_empty());
    let state = app.world().resource::<ambition_dialog::DialogState>();
    assert!(state.active());
    assert_eq!(state.dialogue_id(), "hall_creature");
}
