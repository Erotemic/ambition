//! Exercise room commits, survey facts, and item custody in the shipped game.
//! The fixtures start near the operations they check.
//! The route helpers also serve longer playthroughs.

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{App, Entity, KeyCode};

use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, room_of};
use crate::alices_reading_reaches_bob::{
    the_player_enters, the_shipped_session, bag, flag, quest_step, talk_and_choose, ALICE_CHOICE, BOB_CHOICE,
    NOTE_FLAG, SURVEY_FLAG,
};

/// The rooms from the hub to Alice, each through an exit of the room before:
/// she is in the lane outside the workshop.
pub(crate) const ROUTE_TO_ALICE: &[&str] = &["intro_wake_room", ALICE];
/// Alice's room and Bob's.
pub(crate) const ALICE: &str = "intro_hobford_lane";
pub(crate) const BOB: &str = "intro_woods";
/// From Alice to Bob: down the bank path to the millstream, through Hobford,
/// into the woods; and back.
pub(crate) const TO_BOB: &[&str] = &["intro_millstream", "intro_hobford", BOB];
pub(crate) const BACK_TO_ALICE: &[&str] = &["intro_hobford", "intro_millstream", ALICE];

/// The Blink lying in the hub's basement: a held item, so it has one identity
/// and one custody wherever it goes.
pub(crate) const BLINK: &str = "ground_blink";

pub(crate) type Custody = ambition_platformer2d::held_items::ItemCustody;

/// Every live occurrence of `id`, and its custody. A count, not a lookup: a
/// copy and a loss are both failures.
pub(crate) fn occurrences(app: &mut App, id: &SimId) -> Vec<(Entity, Custody)> {
    let world = app.world_mut();
    world
        .query::<(Entity, &SimId, &Custody)>()
        .iter(world)
        .filter(|(_, sim_id, _)| *sim_id == id)
        .map(|(entity, _, custody)| (entity, *custody))
        .collect()
}

/// Does the player hold the one occurrence of `id`?
pub(crate) fn the_player_holds(app: &mut App, id: &SimId) -> bool {
    let player = primary_body(app);
    matches!(occurrences(app, id).as_slice(), [(_, Custody::Held { holder })] if *holder == player)
}

fn ground_position(app: &mut App, id: &SimId) -> ae::Vec2 {
    let world = app.world_mut();
    let found: Vec<ae::Vec2> = world
        .query::<(&SimId, &ambition_platformer2d::engine_core::BodyKinematics, &Custody)>()
        .iter(world)
        .filter(|(sim_id, _, custody)| *sim_id == id && custody.in_world())
        .map(|(_, ground, _)| ground.pos)
        .collect();
    assert_eq!(found.len(), 1, "exactly one `{}` lies in the world", id.as_str());
    found[0]
}

/// Walk to the item and press Attack to take it.
pub(crate) fn take(app: &mut App, id: &SimId) -> ae::Vec2 {
    let at = ground_position(app, id);
    if let Err(why) = crate::common::walk::walk_to(&mut crate::common::walk::Keys::new(app), at) {
        panic!("the player did not walk to `{}`: {why}", id.as_str());
    }
    press_to_take(app, id);
    at
}

fn take_at_fixture_start(app: &mut App, id: &SimId) -> ae::Vec2 {
    let at = ground_position(app, id);
    crate::common::world::stand_primary_at(app, at);
    press_to_take(app, id);
    at
}

fn press_to_take(app: &mut App, id: &SimId) {
    for _ in 0..40 {
        crate::alices_reading_reaches_bob::tap(app, KeyCode::KeyX);
        if the_player_holds(app, id) {
            return;
        }
    }
    panic!("pressed Attack on `{}` for 40 taps and never held it", id.as_str());
}

/// The survey line across the ridge path above Alice's station
/// (`intro_hobford_lane`): it comes down when Bob has moved his camp and
/// closed his end of the survey (`gated_by`).
pub(crate) const RETURN_LOCK: &str = "alice_survey_line";

/// Is a conversation or a cutscene holding the player?
pub(crate) fn a_scene_holds_the_player(app: &App) -> bool {
    let world = app.world();
    world.get_resource::<ambition_platformer2d::dialog::DialogState>().is_some_and(|dialog| dialog.active())
        || world.get_resource::<ambition_platformer2d::cutscene::ActiveCutscene>().is_some_and(|scene| scene.is_playing())
}

pub(crate) fn live_room(app: &mut App) -> String {
    let body = primary_body(app);
    room_of(app, body).expect("the player is in a live room")
}

/// Leave the live room through its exit to `target`: the player walks there
/// by keys, the way a player at the keyboard does (`common::walk`), and a
/// door takes Interact. The crossing is the shipped room transition.
pub(crate) fn go_through(app: &mut App, target: &str) {
    let from = live_room(app);
    if from == "intro_wake_room" && !flag(app, "intro_creator_fragment_seen") {
        // With the Blink in hand, Attack is a blink and strikes nothing, and
        // the raid's brute has to be beaten: set it aside first (Shield and
        // Attack throws what the hand holds), as a player does, and take it
        // up again when the raid is won.
        let blink = SimId::placement(BLINK);
        let carried = the_player_holds(app, &blink);
        if carried {
            // The workshop's arrival is a scene, and a press while it holds
            // the player is the scene's: take its beats first.
            for _ in 0..240 {
                if !a_scene_holds_the_player(app) {
                    break;
                }
                crate::alices_reading_reaches_bob::tap(app, KeyCode::Space);
                for _ in 0..8 {
                    app.update();
                }
            }
            assert!(!a_scene_holds_the_player(app), "the workshop's arrival scene ended");
            for _ in 0..3 {
                if !the_player_holds(app, &blink) {
                    break;
                }
                leafwing_input_manager::prelude::Buttonlike::press(&KeyCode::KeyE, app.world_mut());
                app.update();
                crate::alices_reading_reaches_bob::tap(app, KeyCode::KeyX);
                leafwing_input_manager::prelude::Buttonlike::release(&KeyCode::KeyE, app.world_mut());
                for _ in 0..10 {
                    app.update();
                }
            }
            assert!(
                matches!(occurrences(app, &blink).as_slice(), [(_, Custody::InWorld)]),
                "Shield and Attack throw the Blink down: {:?}",
                occurrences(app, &blink)
            );
        }
        if let Err(why) = crate::common::walk::through_the_raid(&mut crate::common::walk::Keys::new(app), crate::common::walk::RaidStart::Talk) {
            panic!("the player did not get through the raid: {why}");
        }
        if carried {
            take(app, &blink);
        }
    }
    if let Err(why) = crate::common::walk::walk_through(&mut crate::common::walk::Keys::new(app), target) {
        panic!("the player did not walk from `{from}` to `{target}`: {why}");
    }
    for _ in 0..30 {
        app.update();
    }
}

/// [`go_through`] each room of `rooms` in turn.
pub(crate) fn go_route(app: &mut App, rooms: &[&str]) {
    for room in rooms {
        go_through(app, room);
    }
}

/// Is `block` a standing gate solid of the live room?
pub(crate) fn gate_stands(app: &App, block: &str) -> bool {
    ambition_platformer2d::platformer::lifecycle::sole_live_room_component::<
        ambition_platformer2d::world::FeatureEcsWorldOverlay,
    >(app.world())
    .expect("the live room has a collision overlay")
    .gate_solids
    .iter()
    .any(|solid| solid.name.contains(block))
}

/// Move the player through a room commit at the fixture's arrival point.
fn arrive_in(app: &mut App, room: &str) {
    let body = primary_body(app);
    crate::neighbor_prefetch_prepares_rooms::cross(
        app, body, ambition_platformer2d::characters::control::PlayerSlot(0), room,
    );
    crate::common::world::settle(app);
    assert_eq!(live_room(app), room);
}

/// Save the survey and the held item, then load both in a new App.
#[test]
pub(crate) fn the_note_reaches_bob_and_opens_alices_return() {
    let mut app = the_shipped_session();
    assert_eq!(live_room(&mut app), "central_hub_complex");
    let step0 = quest_step(&app).expect("the intro quest starts by itself");
    let blink = SimId::placement(BLINK);
    take_at_fixture_start(&mut app, &blink);

    arrive_in(&mut app, ALICE);
    assert!(gate_stands(&app, RETURN_LOCK));
    assert!(the_player_holds(&mut app, &blink));
    talk_and_choose(&mut app, "npc_alice", ALICE_CHOICE);
    assert_eq!((flag(&app, NOTE_FLAG), quest_step(&app)), (true, Some(step0 + 1)));

    arrive_in(&mut app, BOB);
    talk_and_choose(&mut app, "npc_bob", BOB_CHOICE);
    assert_eq!(
        (bag(&app, "fieldsurvey"), flag(&app, SURVEY_FLAG), quest_step(&app)),
        (1, true, Some(step0 + 2)),
    );
    arrive_in(&mut app, ALICE);
    assert!(!gate_stands(&app, RETURN_LOCK));
    arrive_in(&mut app, "intro_millstream");
    let (root, written) = the_save_file(&mut app);
    drop(app);

    let mut app = a_session_loaded_from(&root);
    assert_eq!(
        app.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data(),
        &written,
    );
    assert_eq!(live_room(&mut app), "central_hub_complex");
    assert_eq!(
        (bag(&app, "fieldsurvey"), flag(&app, NOTE_FLAG), flag(&app, SURVEY_FLAG), quest_step(&app)),
        (1, true, true, Some(step0 + 2)),
    );
    arrive_in(&mut app, ALICE);
    assert!(!gate_stands(&app, RETURN_LOCK), "the loaded survey must open the gate");
    assert!(the_player_holds(&mut app, &blink));
    talk_and_choose(&mut app, "npc_alice", "Which paths should I trust on the survey?");
}

/// The save file the autosave wrote for `app`, read back from disk, and the
/// persistence root it is under. Asserts that the bytes on disk are the live
/// save: what a new App reads is what this App held.
///
/// The root is the App's own resource, cloned: an isolated root is removed
/// with its last holder, and this one must be there after the App is dropped.
pub(crate) fn the_save_file(
    app: &mut App,
) -> (ambition_platformer2d::persistence::PersistenceRoot, ambition_platformer2d::persistence::save_data::AmbitionGameSaveData) {
    use ambition_platformer2d::persistence::save;
    // The autosave runs in `Update`; give it frames to see the last change.
    for _ in 0..5 {
        app.update();
    }
    let world = app.world();
    let root = world.resource::<ambition_platformer2d::persistence::PersistenceRoot>().clone();
    let owner = world.resource::<save::SaveOwner>().current().to_owned();
    let path = save::save_path_for(&root.0, &owner).expect("the live save's owner has a file of its own");
    let loaded = save::load_save(&path);
    assert!(loaded.present, "the autosave wrote no file at {}", path.display());
    assert_eq!(
        &loaded.data,
        world.resource::<save::AmbitionGameSave>().data(),
        "the file at {} is not the live save",
        path.display()
    );
    (root, loaded.data)
}

/// The shipped game with a render app: `OffscreenGpu`, a real wgpu backend
/// (a software adapter is enough) and no window. `NoWindow` has no render
/// app, so nothing in it is drawn.
pub(crate) fn a_rendered_shipped_session() -> App {
    let mut app = crate::shell_host_rendered::rendered_app_with(
        ambition_app::app::VisibleRenderMode::OffscreenGpu,
    );
    app.insert_resource(ambition_platformer2d::host::gameplay_presentation::HeadlessDisplaySurface(
        ae::Vec2::new(960.0, 540.0),
    ));
    the_player_enters(app, false)
}

/// A new App, in this process, whose persistence root is `root`: its Startup
/// reads the save file there (`load_save_at_startup`), before the gameplay
/// route starts.
pub(crate) fn a_session_loaded_from(root: &ambition_platformer2d::persistence::PersistenceRoot) -> App {
    use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
    use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    app.insert_resource(root.clone());
    app.finish();
    app.update();
    app.world_mut().write_message(ShellCommand::ReplaceWith {
        route: ShellRouteId::new("ambition_gameplay"),
        request: None,
    });
    crate::common::step_until_route_is_active_and_settled(&mut app, "ambition_gameplay");
    app
}

/// The seat a second participant joins on.
pub(crate) const SECOND_SEAT: ambition_platformer2d::characters::control::PlayerSlot =
    ambition_platformer2d::characters::control::PlayerSlot(1);

/// The body seat `SECOND_SEAT` drives, if it has one.
pub(crate) fn the_second_body(app: &mut App) -> Option<Entity> {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    let world = app.world_mut();
    world
        .query_filtered::<(Entity, &DrivingParticipant), bevy::prelude::With<ambition_platformer2d::platformer::markers::PlayerEntity>>()
        .iter(world)
        .find(|(_, driver)| driver.0 == SECOND_SEAT)
        .map(|(entity, _)| entity)
}

/// The second seat presses Start until it has a body (the Q153 join gesture).
pub(crate) fn join_the_second_seat(app: &mut App) -> Entity {
    let start = ae::ControlFrame {
        start_pressed: true,
        ..ae::ControlFrame::default()
    };
    for frame in 0..120 {
        let press = if frame % 4 == 0 { start } else { ae::ControlFrame::default() };
        ambition_platformer2d::rollback::drive_slot_frame(app.world_mut(), SECOND_SEAT, press);
        app.update();
        if let Some(body) = the_second_body(app) {
            for _ in 0..30 {
                app.update();
            }
            return body;
        }
    }
    panic!("the second seat pressed Start for 120 frames and got no body");
}

/// The live rooms by id, each with whether `block` stands as a gate solid in
/// it. One row per live room, so a room live twice is visible.
pub(crate) fn gates_by_live_room(app: &mut App, block: &str) -> Vec<(String, bool)> {
    use ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot;
    use ambition_platformer2d::world::rooms::LiveRoomDefinition;
    let world = app.world_mut();
    let rooms: Vec<(LiveRoomDefinition, bool)> = world
        .query_filtered::<(&LiveRoomDefinition, &ambition_platformer2d::world::FeatureEcsWorldOverlay), bevy::prelude::With<RoomInstanceRoot>>()
        .iter(world)
        .map(|(definition, overlay)| (definition.clone(), overlay.gate_solids.iter().any(|solid| solid.name.contains(block))))
        .collect();
    let set = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(world)
    .expect("the session keeps its room set");
    let mut named: Vec<(String, bool)> =
        rooms.into_iter().map(|(definition, stands)| (set.spec(&definition).id.clone(), stands)).collect();
    named.sort();
    named
}

/// ⭐ TWO PARTICIPANTS, APART: a second seat joins beside the player at Alice
/// and stays there while the player carries the message to Bob in the woods.
/// The hand-over opens Alice's survey line in the second participant's live
/// room, while the two rooms are live at once and neither body moves between
/// them.
#[test]
pub(crate) fn the_hand_over_opens_the_wall_in_the_other_participants_room() {
    // The setting on, so the session holds a seat for a second player.
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session_accepting_joins(true);
    arrive_in(&mut app, ALICE);
    talk_and_choose(&mut app, "npc_alice", ALICE_CHOICE);

    let second = join_the_second_seat(&mut app);
    assert_eq!(room_of(&app, second).as_deref(), Some(ALICE), "the second seat joins in the player's room");

    arrive_in(&mut app, BOB);
    assert_eq!(room_of(&app, second).as_deref(), Some(ALICE), "the second participant stayed at Alice");
    let apart = gates_by_live_room(&mut app, RETURN_LOCK);
    assert_eq!(
        apart,
        vec![(ALICE.to_string(), true), (BOB.to_string(), false)],
        "(live room, survey line stands) with the two participants apart, before the hand-over"
    );

    talk_and_choose(&mut app, "npc_bob", BOB_CHOICE);
    assert_eq!(flag(&app, SURVEY_FLAG), true, "Bob took the reading");
    for _ in 0..10 {
        app.update();
    }
    let player = primary_body(&mut app);
    assert_eq!(
        (room_of(&app, player).as_deref(), room_of(&app, second).as_deref()),
        (Some(BOB), Some(ALICE)),
        "the two participants are still apart"
    );
    assert_eq!(
        gates_by_live_room(&mut app, RETURN_LOCK),
        vec![(ALICE.to_string(), false), (BOB.to_string(), false)],
        "(live room, survey line stands) after the hand-over in the other room"
    );
}

/// The player dies (a hazard), and the death beat runs until the body is back
/// in play.
pub(crate) fn die(app: &mut App) {
    use ambition_platformer2d::combat::death_rules::{ActorDiedMessage, DeathCause, OutOfPlay};
    let body = primary_body(app);
    let pos = app.world().get::<ae::BodyKinematics>(body).expect("a body").pos;
    app.world_mut().write_message(ActorDiedMessage {
        victim: body,
        pos,
        cause: DeathCause {
            source: ambition_platformer2d::combat::HitSource::Hazard,
            attacker: None,
        },
    });
    app.update();
    assert!(app.world().entity(body).contains::<OutOfPlay>(), "control: the dead player is out of play");
    for _ in 0..600 {
        app.update();
        let body = primary_body(app);
        if !app.world().entity(body).contains::<OutOfPlay>() {
            for _ in 0..60 {
                app.update();
            }
            return;
        }
    }
    panic!("the player never came back into play after the death");
}

/// A death restores the unbanked item location and closes the flag's gate.
#[test]
pub(crate) fn a_death_sends_the_blink_back_to_where_it_lay() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;

    let mut app = the_shipped_session();
    let blink = SimId::placement(BLINK);
    let found_at = take_at_fixture_start(&mut app, &blink);
    arrive_in(&mut app, ALICE);
    assert!(gate_stands(&app, RETURN_LOCK));
    assert!(!flag(&app, SURVEY_FLAG));
    app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(SURVEY_FLAG, true);
    for _ in 0..2 {
        app.update();
    }
    assert!(!gate_stands(&app, RETURN_LOCK), "the survey flag must first open the gate");
    assert!(the_player_holds(&mut app, &blink));

    die(&mut app);
    assert_eq!(live_room(&mut app), ALICE);
    assert!(occurrences(&mut app, &blink).is_empty(), "the item belongs back in its home room");
    assert!(!flag(&app, SURVEY_FLAG), "death must remove the survey flag");
    assert!(gate_stands(&app, RETURN_LOCK), "the gate must close when the flag is removed");

    arrive_in(&mut app, "intro_millstream");
    let (root, _) = the_save_file(&mut app);
    drop(app);
    let mut app = a_session_loaded_from(&root);
    assert_eq!(live_room(&mut app), "central_hub_complex");
    assert_eq!(take_at_fixture_start(&mut app, &blink), found_at, "the saved Blink must return to its home position");
}

/// Read the incoming door on its live room's passage view.
#[test]
fn an_arrival_opens_the_destination_door_until_the_passage_ends() {
    let mut app = the_shipped_session();
    let target = ROUTE_TO_ALICE[0];
    crate::a_ready_room_shows_no_loading_screen::stand_at_the_door_to(&mut app, target);
    come_out_of_the_door_to(&mut app, target);
}

/// The passage the player is in, and whether its control is held.
pub(crate) fn passage(app: &mut App) -> Option<(ambition_platformer2d::session::rooms::passage::ZonePassage, bool)> {
    let body = primary_body(app);
    let world = app.world();
    let held = world
        .get::<ambition_platformer2d::characters::control::ControlHolds>(body)
        .is_some_and(|holds| holds.holds(ambition_platformer2d::characters::control::ControlHold::Transit));
    world.get::<ambition_platformer2d::session::rooms::passage::ZonePassage>(body).map(|passage| (passage.clone(), held))
}

/// Through `target`'s door: the player comes out of the far door in its
/// passage, with the door open, and then is free, the door shut behind it.
pub(crate) fn come_out_of_the_door_to(app: &mut App, target: &str) {
    use ambition_platformer2d::session::rooms::passage::{PassageKind, PassageStage};
    if let Err(why) = crate::common::walk::walk_through(&mut crate::common::walk::Keys::new(app), target) {
        panic!("the player did not walk through to `{target}`: {why}");
    }
    let (arrived, held) = passage(app).unwrap_or_else(|| panic!("into `{target}`, the player arrived with no passage"));
    assert_eq!((arrived.kind, arrived.stage), (PassageKind::Door, PassageStage::Exiting), "into `{target}`: {arrived:?}");
    assert!(held, "the player coming out of the door is not held by its passage");
    // The views are of the last tick; the arrival was in this one.
    app.update();
    // The door is the one of the room the player arrived in.
    let body = primary_body(app);
    let room = app
        .world()
        .get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(body)
        .map(|room| room.0);
    let open = app.world().resource::<ambition_platformer2d::sim_view::PassageViews>().door_open(room, &arrived.zone);
    assert_eq!(open, Some(1.0), "the door `{}` is not open as the player comes out of it", arrived.zone);
    for _ in 0..90 {
        app.update();
    }
    assert!(passage(app).is_none(), "the passage out of `{}` never ended", arrived.zone);
    let shut = app.world().resource::<ambition_platformer2d::sim_view::PassageViews>().door_open(room, &arrived.zone);
    assert_eq!(shut, None, "the door `{}` did not shut", arrived.zone);
}
