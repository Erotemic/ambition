//! Alice's optional survey errand, driven by the player's dialogue inputs.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::schedule::GameMode;
use bevy::prelude::{App, Entity, KeyCode};
use leafwing_input_manager::prelude::Buttonlike;

use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross, room_of};

pub(crate) const ALICE: &str = "intro_wake_room";
pub(crate) const BOB: &str = "hobford_lower_meadow";
pub(crate) const ACCEPT_CHOICE: &str = "I'll take it.";
pub(crate) const ERRAND_FLAG: &str = "alice_errand_accepted";
pub(crate) const MAP_CHOICE: &str = "Alice sent this map for you.";
/// In a script of choices: take the option the dialogue tags `#route`, the
/// intended story choice (story mechanics SM22), whatever its words.
pub(crate) const ROUTE: &str = "#route";
pub(crate) const DELIVERED_FLAG: &str = "bob_map_delivered";
pub(crate) const FIELD_SURVEY: &str = "fieldsurvey";

pub(crate) fn send_alice_to_workshop(app: &mut App) {
    hurry_unseen_travelers(app);
    run_line(app, "actor.travel_to npc_alice intro_wake_room alice_visit goes_on_its_way alice_at_the_workshop");
}

/// Wait until Garrett has walked up to Alice and they greet each other. Alice is at
/// the desk first: who talks to her before he comes hears her call him over.
pub(crate) fn wait_for_the_greeting(app: &mut App) {
    press_through_scenes(app, "npc_alice");
    let mut trail = Vec::new();
    for tick in 0..60 * 20 {
        if flag(app, "intro_greeting_started") {
            return;
        }
        app.update();
        if tick % 10 == 0 {
            let (host, guest) = (npc(app, "npc_creator"), npc(app, "npc_alice"));
            let at = |body| { let kin = app.world().get::<BodyKinematics>(body).unwrap(); (kin.pos.x.round(), kin.pos.y.round()) };
            trail.push((at(host), at(guest)));
        }
    }
    panic!("Garrett and Alice did not greet each other in 20 s: {trail:?}");
}

/// The shipped shell session, in the hub.
pub(crate) fn the_shipped_session() -> App {
    the_shipped_session_accepting_joins(false)
}

/// [`the_shipped_session`] with the second-player setting `accept`.
/// On, the session holds a claimable seat for a second player from its start
/// (`declare_ambition_seating`).
pub(crate) fn the_shipped_session_accepting_joins(accept: bool) -> App {
    use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.finish();
    the_player_enters(app, accept)
}

/// The gameplay route of `app`, an App whose plugins are finished, with the
/// second-player setting `accept`.
pub(crate) fn the_player_enters(mut app: App, accept: bool) -> App {
    use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};
    app.update();
    app.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::settings::UserSettings>()
        .gameplay
        .accept_local_joins = accept;
    app.world_mut().write_message(ShellCommand::ReplaceWith {
        route: ShellRouteId::new("ambition_gameplay"),
        request: None,
    });
    crate::common::step_until_route_is_active_and_settled(&mut app, "ambition_gameplay");
    crate::common::scene_trace::install(&mut app);
    app
}

pub(crate) fn tap(app: &mut App, key: KeyCode) {
    if key == KeyCode::Space { crate::common::opening_review::read(app); }
    Buttonlike::press(&key, app.world_mut());
    app.update();
    Buttonlike::release(&key, app.world_mut());
    app.update();
}

/// The live body of the character `id`. `id@x` is the one nearest to `x`,
/// where a room has two bodies of one character.
pub(crate) fn npc(app: &mut App, id: &str) -> Entity {
    let (who, x) = named_near(id);
    let world = app.world_mut();
    world
        .query::<(Entity, &CharacterForm, &BodyKinematics)>()
        .iter(world)
        .filter(|(_, worn, _)| worn.id() == who)
        .min_by(|(.., a), (.., b)| match x {
            Some(x) => (a.pos.x - x).abs().total_cmp(&(b.pos.x - x).abs()),
            None => std::cmp::Ordering::Equal,
        })
        .map(|(entity, ..)| entity)
        .unwrap_or_else(|| panic!("the room stages `{id}`"))
}

fn named_near(id: &str) -> (&str, Option<f32>) {
    id.split_once('@').map_or((id, None), |(who, x)| (who, Some(x.parse().expect("`id@x` has a number"))))
}

/// Unseen travelers walk their legs eight times as fast
/// (`DormantJourneyPace`): a test that waits for a walk across many rooms
/// spends fewer frames on it. The rooms, rows and arrivals are the same.
pub(crate) fn hurry_unseen_travelers(app: &mut App) {
    app.world_mut().insert_resource(ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace(8));
}

/// Wait for a traveler to reach the destination. A follower can speak
/// as soon as the follower and the visitor are in the same room.
pub(crate) fn wait_for_speaker(app: &mut App, id: &str) {
    use ambition_platformer2d::actors::body::{follow::followed, journey::Journeys};
    use ambition_platformer2d::platformer::sim_id::SimId;
    let (id, _) = named_near(id);
    let visitor = primary_body(app);
    // Bob can cross fourteen rooms before he reaches the gate.
    for _ in 0..60 * 600 {
        let mut bodies = app.world_mut().query::<(Entity, &CharacterForm, Option<&SimId>)>();
        let journeys = app.world().resource::<Journeys>();
        for (body, worn, sim) in bodies.iter(app.world()) {
            if worn.id() != id {
                continue;
            }
            let Some(trip) = sim.and_then(|id| journeys.records.get(id)) else {
                return;
            };
            // A follower keeps the journey while the visitor asks questions.
            if followed(&trip.place).is_some() && room_of(app, body).is_some_and(|here| Some(here) == room_of(app, visitor)) {
                return;
            }
        }
        app.update();
    }
    let records = format!("{:?}", app.world().resource::<Journeys>().records);
    let occurrences = app.world().resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>();
    let rows: Vec<String> = occurrences.rows().map(|(sim, row)| format!("{} {row:?}", sim.as_str())).collect();
    panic!("`{id}` did not come to stand in the live rooms in ten minutes; journeys {records}; rows {rows:?}");
}

/// Run one authored command line as a scene's `Command` beat does
/// (`actor.travel_to npc_alice ...`), and update once. A line that does not
/// prepare is a broken test and panics.
pub(crate) fn run_line(app: &mut App, line: &str) {
    use ambition_platformer2d::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
    let prepared = app
        .world()
        .resource::<CommandCatalog>()
        .prepare_line(line)
        .unwrap_or_else(|problem| panic!("`{line}` does not prepare: {problem}"));
    app.world_mut().write_message(RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("test", line)));
    app.update();
}

pub(crate) fn put_body_at(app: &mut App, body: Entity, at: ambition_platformer2d::engine_core::Vec2) {
    use ambition_platformer2d::engine_core as ae;
    let mut state = bevy::ecs::system::SystemState::<
        bevy::prelude::Query<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel)>,
    >::new(app.world_mut());
    let mut bodies = state.get_mut(app.world_mut()).expect("the body query is valid");
    let (mut clusters, mut model) = bodies.get_mut(body).expect("the player has a body");
    let mut clusters = clusters.as_clusters_mut();
    ae::movement::transit_body(&mut model, &mut clusters, at, ae::movement::TransitVelocity::Zero);
    state.apply(app.world_mut());
}

pub(crate) fn dialog_active(app: &App) -> bool {
    app.world()
        .resource::<ambition_platformer2d::dialog::DialogState>()
        .active()
}

pub(crate) fn first_choice(app: &App) -> Option<String> {
    app.world()
        .resource::<ambition_platformer2d::dialog::DialogState>()
        .options()
        .first()
        .map(|choice| choice.label.clone())
}

/// Stand beside `npc_id`, press Interact, take the choice labelled `choice`,
/// and press through the rest of the conversation.
pub(crate) fn talk_and_choose(app: &mut App, npc_id: &str, choice: &str) {
    converse(app, npc_id, &[choice]);
}

/// Is a conversation or a cutscene holding the player?
pub(crate) fn a_scene_holds(app: &App) -> bool {
    dialog_active(app)
        || app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>().is_playing()
}

/// A conversation by its script: stand beside `npc_id`, press Interact, and
/// at each menu take the next of `choices`, by its label. Lines between the
/// menus are pressed through, and so is a menu whose one option is a stage
/// direction (`‹take the map›`): it moves the talk on and says nothing. A
/// menu after the last choice, or a choice that a menu does not offer,
/// fails: the test says every answer it gives. Returns each line the
/// conversation showed, in order.
///
/// A scene that already holds the player (a room's arrival scene) is
/// pressed through first. A scene that the talk starts ends the talk.
pub(crate) fn converse(app: &mut App, npc_id: &str, choices: &[&str]) -> Vec<String> {
    converse_from(app, npc_id, choices, Approach::Placed, &[])
}

/// [`converse`], but the player walks to `npc_id` by keys first
/// (`common::walk::walk_to`), to its feet or, where a wall stands between
/// (a cage), to the nearest place beside it. Nothing puts the body there.
pub(crate) fn converse_walked(app: &mut App, npc_id: &str, choices: &[&str]) -> Vec<String> {
    converse_from(app, npc_id, choices, Approach::Walked, &[])
}

/// How the player gets beside the speaker before Interact.
#[derive(Clone, Copy, PartialEq)]
enum Approach {
    /// The body is put at the speaker's feet: a fixture, not a player.
    Placed,
    /// The player walks there by keys.
    Walked,
}

/// Drive a conversation and fail if a forbidden option appears in any menu.
pub(crate) fn converse_without_options(
    app: &mut App,
    npc_id: &str,
    choices: &[&str],
    forbidden: &[&str],
) -> Vec<String> {
    converse_from(app, npc_id, choices, Approach::Placed, forbidden)
}

/// Let the scenes that hold the player play, pressing through their lines.
/// A scene starts a few frames after what starts it.
pub(crate) fn press_through_scenes(app: &mut App, npc_id: &str) {
    for _ in 0..30 {
        app.update();
    }
    for _ in 0..60 {
        if !a_scene_holds(app) {
            break;
        }
        tap(app, KeyCode::Space);
        for _ in 0..8 {
            app.update();
        }
    }
    assert!(!a_scene_holds(app), "a scene still holds the player before the talk with `{npc_id}`");
}

fn converse_from(app: &mut App, npc_id: &str, choices: &[&str], approach: Approach, forbidden: &[&str]) -> Vec<String> {
    // A room's arrival scene.
    press_through_scenes(app, npc_id);
    wait_for_speaker(app, npc_id);
    // The speaker's own arrival can start a scene: two who meet greet each
    // other (`intro_reunion_hello`), and the scene holds them both.
    press_through_scenes(app, npc_id);
    // A room's cover stays down until each body in it is drawn, and a press
    // under the cover does nothing: wait for play, as a player does.
    for _ in 0..60 * 20 {
        let covered = app
            .world()
            .resource::<ambition_platformer2d::runtime::room_transition::RoomTransitionLoadState>()
            .presentations()
            .next()
            .is_some();
        if !covered && *app.world().resource::<bevy::prelude::State<GameMode>>().get() == GameMode::Playing {
            break;
        }
        app.update();
    }
    let npc = npc(app, npc_id);
    let at = app.world().get::<BodyKinematics>(npc).expect("a live NPC").pos;
    let body = primary_body(app);
    match approach {
        Approach::Placed => put_body_at(app, body, at),
        Approach::Walked => {
            let mut walked = Err(String::new());
            // The last two: the near side of a cell's bars, for a speaker
            // who waits at the back of the cell.
            for dx in [0.0, 56.0, -56.0, 88.0, -88.0, -192.0, 192.0] {
                let beside = ambition_platformer2d::engine_core::Vec2::new(at.x + dx, at.y);
                walked = crate::common::walk::walk_to(&mut crate::common::walk::Keys::new(app), beside).map(|_| ());
                if walked.is_ok() {
                    break;
                }
            }
            walked.unwrap_or_else(|why| panic!("the player did not walk to `{npc_id}`: {why}"));
            // Then up to the speaker, as a player does: a walk ends where
            // the floor's graph puts it, short of the bars of a cage.
            use crate::common::walk::Walker as _;
            let mut keys = crate::common::walk::Keys::new(app);
            for _ in 0..60 {
                let world = keys.world_mut();
                let me = world.get::<BodyKinematics>(body).expect("the player has a body").pos;
                let walled = world.get::<ambition_platformer2d::engine_core::BodyWallState>(body).is_some_and(|wall| wall.on_wall);
                let dx = at.x - me.x;
                if dx.abs() < 40.0 || walled {
                    break;
                }
                keys.step(crate::common::walk::Press { axis: dx.signum(), ..Default::default() });
            }
            drop(keys);
            // A speaker who comes to meet the player (Bob to his cell's
            // bars) is let arrive, as a player lets him: at most five seconds.
            let mut still = 0;
            for _ in 0..60 * 5 {
                let moving = app.world().get::<BodyKinematics>(npc).is_some_and(|kin| kin.vel.x.abs() > 1.0);
                still = if moving { 0 } else { still + 1 };
                if still >= 20 {
                    break;
                }
                app.update();
            }
        }
    }
    for _ in 0..10 {
        app.update();
    }
    // Someone on a round (Mrs. Tallow between her counter and her table) can
    // pass in front of the player: wait, as a player does, until the press
    // reaches the speaker. At most ten seconds.
    let selected = |app: &App| {
        app.world()
            .get_resource::<ambition_platformer2d::interaction_runtime::InteractSelection>()
            .and_then(|selection| selection.of(body))
            .and_then(|selected| selected.target)
    };
    // A speaker who walks on to their place in the room is followed.
    let placed = matches!(approach, Approach::Placed);
    // Someone else is walking past the speaker: the press could reach them.
    let passed_by = |app: &mut App| {
        let world = app.world_mut();
        let Some(at) = world.get::<BodyKinematics>(npc).map(|kin| kin.pos) else { return false };
        world
            .query::<(Entity, &ambition_platformer2d::characters::actor::CharacterForm, &BodyKinematics)>()
            .iter(world)
            .any(|(other, _, kin)| other != npc && other != body && kin.vel.x.abs() > 1.0 && kin.pos.distance(at) < 80.0)
    };
    // Held for a moment, so nobody walking past takes the press.
    let mut held = 0;
    for frame in 1..=60 * 10 {
        held = if selected(app) == Some(npc) && !passed_by(app) { held + 1 } else { 0 };
        if held >= 20 {
            break;
        }
        if placed && frame % 30 == 0 {
            let at = app.world().get::<BodyKinematics>(npc).expect("a live NPC").pos;
            put_body_at(app, body, at);
        }
        app.update();
    }
    tap(app, KeyCode::KeyF);
    let mut opened = false;
    for _ in 0..30 {
        app.update();
        if dialog_active(app) {
            opened = true;
            break;
        }
    }
    if !opened {
        let player = app.world().get::<BodyKinematics>(body).map(|kin| kin.pos);
        let speaker = app.world().get::<BodyKinematics>(npc).map(|kin| kin.pos);
        let room = room_of(app, body);
        use ambition_platformer2d::geometry_observation::{ObservationQuery, observe_all};
        let reach = observe_all(app.world_mut(), ObservationQuery { room: None, subject: Some(body) }, |name| name == "interaction.reach");
        let mode = *app.world().resource::<bevy::prelude::State<GameMode>>().get();
        let selected = app.world().get_resource::<ambition_platformer2d::interaction_runtime::InteractSelection>().map(|selection| selection.of(body));
        panic!("Interact beside `{npc_id}` ({npc:?}) did not open its dialogue: player {player:?} in {room:?}, `{npc_id}` at {speaker:?}; mode {mode:?}; selected {selected:?}; reach {reach:?}");
    }
    answer(app, npc_id, choices, forbidden)
}

pub(crate) fn answer(app: &mut App, npc_id: &str, choices: &[&str], forbidden: &[&str]) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut next = choices.iter();
    let scene_plays = |app: &App| app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
        .iter().any(|scene| scene.runtime.script.holds.is_room());
    for _ in 0..200 {
        // A talk that starts a scene hands the player to it: the scene's
        // lines are not the talk's.
        if !dialog_active(app) || scene_plays(app) {
            break;
        }
        crate::common::opening_review::read(app);
        let dialog = app.world().resource::<ambition_platformer2d::dialog::DialogState>();
        let body_text = dialog.body();
        // A line reveals letter by letter: a longer reading of the same line
        // replaces the shorter one.
        match lines.last_mut() {
            Some(last) if body_text.starts_with(last.as_str()) => *last = body_text,
            _ if !body_text.is_empty() => lines.push(body_text),
            _ => {}
        }
        let offered: Vec<String> = dialog.options().iter().map(|choice| choice.label.clone()).collect();
        let route = dialog.route_option();
        if offered.iter().any(|label| label == "What are you doing?" || label == MAP_CHOICE) && npc_id == "npc_bob" {
            assert_eq!(dialog.speaker_character_id(), "npc_bob");
            assert_eq!(dialog.speaker_label(), "Bob");
        }
        for label in forbidden {
            assert!(!offered.iter().any(|choice| choice.as_str() == *label),
                "`{npc_id}` offered forbidden choice {label:?}: {offered:?}");
        }
        let stage_direction = matches!(offered.as_slice(), [only] if only.starts_with('‹'));
        if offered.is_empty() || stage_direction {
            tap(app, KeyCode::Space);
            continue;
        }
        let Some(choice) = next.next() else {
            panic!("`{npc_id}` offered {offered:?} after the script's last choice; lines {lines:?}");
        };
        let index = if *choice == ROUTE { route } else { offered.iter().position(|label| label == choice) }
            .unwrap_or_else(|| panic!("`{npc_id}` did not offer {choice:?}: it offered {offered:?}; lines {lines:?}"));
        let selected = |app: &App| app.world().resource::<ambition_platformer2d::dialog::DialogState>().selected_option();
        for _ in 0..offered.len() {
            if selected(app) == index {
                break;
            }
            tap(app, KeyCode::ArrowDown);
        }
        assert_eq!(selected(app), index, "the keys did not select {choice:?}");
        crate::common::scene_trace::chosen(app, choice);
        tap(app, KeyCode::Space);
    }
    assert!(!dialog_active(app) || scene_plays(app), "the conversation with `{npc_id}` did not end; lines {lines:?}");
    assert!(next.next().is_none(), "the conversation with `{npc_id}` ended before the script's last choice; lines {lines:?}");
    for _ in 0..5 {
        app.update();
    }
    lines
}

pub(crate) fn flag(app: &App, id: &str) -> bool {
    app.world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data()
        .flag(id)
}

pub(crate) fn bag(app: &App, dialog_id: &str) -> u32 {
    let item = ambition_platformer2d::items::item_catalog(app.world())
        .item_by_dialog_id(dialog_id)
        .unwrap_or_else(|| panic!("the catalog names `{dialog_id}`"));
    app.world()
        .resource::<ambition_platformer2d::item::OwnedItems>()
        .count(item)
}

#[test]
fn alice_survey_map_reaches_bob() {
    use ambition_platformer2d::menu::map::{view::MapPinKind, MapMenuState};
    let marked = |app: &App, id: &str| {
        let map = app.world().resource::<MapMenuState>();
        let room = map.rooms.iter().find(|room| room.id == id).unwrap();
        room.charted && room.pins.iter().any(|pin| pin.kind == MapPinKind::Survey)
    };
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), BOB);
    assert_eq!(room_of(&app, body).as_deref(), Some(BOB));
    assert_eq!(bag(&app, FIELD_SURVEY), 0);
    converse_without_options(&mut app, "npc_bob", &["What are you doing?"], &[MAP_CHOICE]);
    assert!(!flag(&app, "hobford_ga_survey_pass"));

    cross(&mut app, body, PlayerSlot(0), ALICE);
    send_alice_to_workshop(&mut app);
    wait_for_the_greeting(&mut app);
    converse(&mut app, "npc_alice", &["Not today.", "‹go›"]);
    assert_eq!(bag(&app, FIELD_SURVEY), 1);
    assert!(marked(&app, BOB));
    converse(&mut app, "npc_alice", &["What are you working on?", ACCEPT_CHOICE]);
    assert!(flag(&app, ERRAND_FLAG));
    assert_eq!(bag(&app, FIELD_SURVEY), 1, "Alice gave Scout the map before delivery");

    cross(&mut app, body, PlayerSlot(0), BOB);
    let lines = converse(&mut app, "npc_bob", &[MAP_CHOICE]);
    assert!(lines.iter().any(|line| line.contains("do come into Hobford")));
    assert!(flag(&app, DELIVERED_FLAG));
    assert!(flag(&app, "hobford_ga_survey_pass"));
    assert!(marked(&app, "intro_hobford"));
    assert_eq!(bag(&app, FIELD_SURVEY), 1);

    cross(&mut app, body, PlayerSlot(0), ALICE);
    converse(&mut app, "npc_alice", &["‹go›"]);
    assert!(!flag(&app, "alice_left_workshop"), "Alice can stay with Garrett after the errand");
}

/// Declining leaves the companions at their appointments and can be changed later.
#[test]
fn scout_can_decline_alices_errand() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), ALICE);
    send_alice_to_workshop(&mut app);
    wait_for_the_greeting(&mut app);
    let lines = converse(&mut app, "npc_alice", &["Not today.", "‹go›"]);
    assert!(lines.iter().any(|line| line.contains("That's all right.")));
    assert!(flag(&app, "map_survey.hobford_lower_meadow.npc_bob"));
    assert!(!flag(&app, ERRAND_FLAG));
    assert!(!flag(&app, "alice_left_workshop"));
    cross(&mut app, body, PlayerSlot(0), BOB);
    converse_without_options(&mut app, "npc_bob", &["What are you doing?"], &[MAP_CHOICE]);
    assert!(!flag(&app, DELIVERED_FLAG));
    assert_eq!(bag(&app, FIELD_SURVEY), 1);
}

#[test]
fn the_workshop_welcome_can_be_joined_through_garrett() {
    let mut app = the_shipped_session();
    hurry_unseen_travelers(&mut app);
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), ALICE);
    press_through_scenes(&mut app, "npc_creator");
    wait_for_the_greeting(&mut app);
    let garrett = npc(&mut app, "npc_creator");
    let alice = npc(&mut app, "npc_alice");
    use ambition_platformer2d::actors::body::{direction::Posed, furniture::FurnitureUse};
    approach_exchange(&mut app, body, garrett, "workshop_crossing", "npc_creator");
    use ambition_platformer2d::sfx::{OwnedSfxMessage, SfxId, SfxMessage};
    use bevy::ecs::message::Messages;
    let mut cursor = app.world().resource::<Messages<OwnedSfxMessage>>().get_cursor_current();
    let mut voices = Vec::new();
    for _ in 0..600 {
        app.update();
        let view = &app.world().resource::<ambition_content::overheard::OverheardView>().0;
        assert!(view.active && !dialog_active(&app));
        let mut ticks = 0;
        for cue in cursor.read(app.world().resource::<Messages<OwnedSfxMessage>>()) {
            if let SfxMessage::Play { id, .. } = &cue.request {
                let voice = match view.speaker_character_id.as_str() {
                    "npc_creator" => "dialogue.blip.creator",
                    "npc_alice" => "dialogue.blip.alice",
                    _ => continue,
                };
                if *id == SfxId::new(voice) {
                    assert!(cue.space.is_some());
                    assert!(!view.body.is_empty());
                    ticks += 1;
                    if voices.last() != Some(&voice) {
                        voices.push(voice);
                    }
                }
            }
        }
        assert!(ticks <= 1);
        if voices.len() == 2 { break; }
    }
    assert_eq!(voices, ["dialogue.blip.creator", "dialogue.blip.alice"]);
    // The pause menu hides the talk and holds it.
    let set_mode = |app: &mut App, mode: GameMode| {
        app.world_mut().resource_mut::<bevy::prelude::NextState<GameMode>>().set(mode);
        app.update();
        app.update();
    };
    let view = |app: &App| app.world().resource::<ambition_content::overheard::OverheardView>().0.clone();
    let before = view(&app);
    set_mode(&mut app, GameMode::Paused);
    for _ in 0..600 {
        app.update();
        assert!(!view(&app).active, "the talk is drawn over the pause menu");
    }
    set_mode(&mut app, GameMode::Playing);
    let after = view(&app);
    assert_eq!((&after.dialogue_id, &after.speaker_label), (&before.dialogue_id, &before.speaker_label),
        "the talk went on under the pause menu");
    let host = app.world().get::<BodyKinematics>(garrett).unwrap();
    let guest = app.world().get::<BodyKinematics>(alice).unwrap();
    assert!(host.pos.x < guest.pos.x && host.facing > 0.0 && guest.facing < 0.0);
    assert!(app.world().get::<Posed>(alice).is_none());
    assert!(!flag(&app, "alice_met_scout"));
    let heard = converse(&mut app, "npc_creator", &["Not today.", "I'll stay here today.", "‹go›"]);
    assert!(heard.iter().any(|line| line.contains("Scout, this is Alice.")), "{heard:?}");
    assert!(flag(&app, "alice_met_scout"));
    for _ in 0..120 {
        app.update();
        if [garrett, alice].iter().all(|&body| app.world().get::<FurnitureUse>(body).is_some()) {
            break;
        }
    }
    assert!(app.world().get::<Posed>(alice).is_none());
    assert_eq!(app.world().get::<FurnitureUse>(alice).map(|seat| seat.slot.as_str()), Some("Alice's seat"));
    assert_eq!(app.world().get::<FurnitureUse>(garrett).map(|seat| seat.slot.as_str()), Some("Garrett's seat"),
        "Garrett at {:?}, Alice at {:?}", app.world().get::<BodyKinematics>(garrett).unwrap().pos,
        app.world().get::<BodyKinematics>(alice).unwrap().pos);
    assert!(!app.world().resource::<ambition_content::overheard::OverheardView>().0.active);
    let log = app.world().resource::<ambition_platformer2d::dialog::RecentDialogue>();
    let lines = log.lines(ambition_platformer2d::input::ParticipantId::PRIMARY).collect::<Vec<_>>();
    assert_eq!(lines.iter().filter(|line| line.contains("How was the crossing?")).count(), 1, "{lines:?}");
    assert!(lines.iter().any(|line| line.contains("I'll stay here today.")), "{lines:?}");
}

fn approach_exchange(app: &mut App, body: Entity, speaker: Entity, scene: &str, first: &str) {
    let at = app.world().get::<BodyKinematics>(speaker).unwrap().pos;
    put_body_at(app, body, at - ambition_platformer2d::engine_core::Vec2::new(32.0, 0.0));
    for _ in 0..600 {
        app.update();
        let view = app.world().resource::<ambition_content::overheard::OverheardView>();
        if view.0.active && view.1 {
            assert_eq!(view.0.dialogue_id, scene);
            assert_eq!(view.0.speaker_character_id, first);
            assert!(!dialog_active(app));
            return;
        }
    }
    let world = app.world_mut();
    let cast = world.query::<(&CharacterForm, &BodyKinematics)>().iter(world)
        .map(|(form, kin)| (form.id().to_owned(), kin.pos)).collect::<Vec<_>>();
    panic!("no join prompt for {scene} with {cast:?}: {:?}", world.resource::<ambition_content::overheard::OverheardView>());
}

#[test]
fn scout_joins_the_meadow_survey_through_the_mayor() {
    let mut app = the_shipped_session();
    // The meeting is on the first day, which starts when Scout is awake.
    app.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("intro_wake_seen", true);
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), BOB);
    let mayor = npc(&mut app, "npc_hobford_widdershins");
    approach_exchange(&mut app, body, mayor, "meadow_survey", "npc_hobford_widdershins");
    let bob = npc(&mut app, "npc_bob");
    assert!(app.world().get::<BodyKinematics>(bob).unwrap().facing > 0.0);
    assert!(app.world().get::<BodyKinematics>(mayor).unwrap().facing < 0.0);
    let lines = converse_without_options(&mut app, "npc_hobford_widdershins", &["What are you working on?"], &[MAP_CHOICE]);
    assert!(lines.iter().any(|line| line.contains("valley survey")), "{lines:?}");
    assert!(flag(&app, "survey_joined"));
    assert!(!flag(&app, "hobford_survey_meeting_done"));
    assert!(!app.world().resource::<ambition_content::overheard::OverheardView>().0.active);
}
