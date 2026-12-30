//! The Creator's displayed line responds to each confirm from the keyboard.

use ambition_app::app::{
    build_visible_app_with, StartRoomMustResolve, StartRoomOverride, VisibleRenderMode,
};
use ambition_platformer2d::cutscene::ActiveCutscene;
use ambition_platformer2d::sim_view::DialogView;
use bevy::prelude::*;
use leafwing_input_manager::prelude::Buttonlike;

fn opening(frame_hz: f64) -> App {
    opening_at(frame_hz, true)
}

fn opening_at(frame_hz: f64, complete: bool) -> App {
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, false, |app| {
        app.insert_resource(StartRoomOverride("intro_wake_room".to_owned()));
        app.insert_resource(StartRoomMustResolve);
    });
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / frame_hz),
    ));
    for _ in 0..600 {
        app.update();
        let view = app.world().resource::<DialogView>();
        if view.active && view.speaker_character_id == "npc_creator"
            && (!complete || view.body == "Hey you, you're finally awake.") {
            return app;
        }
    }
    panic!("the opening never showed the Creator's first line");
}

/// Garrett's offer of practice, as the conversation shows it.
const OFFER: [&str; 3] = ["Okay.", "Alice?", "Ignore Garrett."];

/// Press through the opening scene, one confirm per shown line, and answer
/// Garrett's first questions (a robot, no bow). It ends with his offer of
/// practice open. The tests that start after it need not know how many lines
/// it has.
fn finish_the_opening(app: &mut App) {
    finish_the_scene(app);
    answer_the_first_questions(app, "I'm a robot.", "No.", "No.");
}

/// Answer Garrett until he offers practice. Return the text of each line.
fn answer_the_first_questions(app: &mut App, who: &str, bow: &str, tie: &str) -> Vec<String> {
    let mut asked: Vec<Vec<String>> = Vec::new();
    let mut bodies = Vec::new();
    for _ in 0..2400 {
        let view = app.world().resource::<DialogView>();
        let labels = view.option_labels.clone();
        if view.active {
            bodies.push(view.body.clone());
        }
        if view.active && labels == OFFER {
            let mut expected = vec![vec!["I'm a robot.", "Boy.", "Girl."], vec!["Yes.", "No."]];
            if bow == "No." {
                expected.push(vec!["Yes.", "No."]);
            }
            assert_eq!(asked, expected);
            return bodies;
        }
        if view.active && !labels.is_empty() {
            let answer = [who, bow, tie][asked.len()];
            asked.push(labels);
            choose(app, answer);
        } else if view.active && view.confirm_action == ambition_platformer2d::dialog::DialogConfirmAction::Advance {
            confirm(app);
        } else {
            app.update();
        }
    }
    panic!("the first questions did not reach the offer: asked {asked:?}");
}

/// Give `answers` to the open conversation in turn, then press through its
/// last lines until it closes.
fn answer(app: &mut App, answers: &[&str]) {
    let mut left = answers.iter();
    let mut quiet = 0;
    for _ in 0..2400 {
        let view = app.world().resource::<DialogView>();
        quiet = if view.active { 0 } else { quiet + 1 };
        if quiet > 30 {
            assert_eq!(left.next(), None, "the conversation closed early");
            return;
        }
        if view.active && !view.option_labels.is_empty() {
            let label = left.next().unwrap_or_else(|| panic!("no answer for {:?}", view.option_labels));
            choose(app, label);
        } else if view.active && view.confirm_action == ambition_platformer2d::dialog::DialogConfirmAction::Advance {
            confirm(app);
        } else {
            app.update();
        }
    }
    panic!("the conversation did not close");
}

fn finish_the_scene(app: &mut App) {
    for _ in 0..12 {
        if !app.world().resource::<ActiveCutscene>().is_playing() {
            return;
        }
        wait_for_complete_line(app);
        confirm(app);
        wait(app, 12);
    }
    panic!("the opening did not end after twelve lines");
}

fn wait_for_complete_line(app: &mut App) {
    for _ in 0..600 {
        if app.world().resource::<DialogView>().confirm_action == ambition_platformer2d::dialog::DialogConfirmAction::Advance { return; }
        app.update();
    }
    panic!("the line did not finish revealing");
}

#[test]
fn the_creators_triggered_line_types_and_f_reveals_before_advancing() {
    let mut app = opening_at(60.0, false);
    wait(&mut app, 2);
    let first = "Hey you, you're finally awake.";
    let shown = &app.world().resource::<DialogView>().body;
    assert!(!shown.is_empty() && shown != first && first.starts_with(shown));
    assert_eq!(app.world().resource::<DialogView>().confirm_action, ambition_platformer2d::dialog::DialogConfirmAction::Reveal);
    confirm(&mut app);
    assert_eq!(app.world().resource::<DialogView>().body, first);
    confirm(&mut app);
    wait(&mut app, 12);
    assert!(!app.world().resource::<ActiveCutscene>().is_playing());
}

/// The look the player's body wears, and whether it faces Garrett.
fn scout(app: &mut App) -> (Option<String>, bool) {
    use ambition_platformer2d::characters::actor::WornSkin;
    use ambition_platformer2d::engine_core::BodyKinematics;
    let garrett = crate::alices_reading_reaches_bob::npc(app, "npc_creator");
    let at = app.world().get::<BodyKinematics>(garrett).unwrap().pos;
    let body = crate::neighbor_prefetch_prepares_rooms::alice(app);
    let kin = app.world().get::<BodyKinematics>(body).unwrap();
    (app.world().get::<WornSkin>(body).map(|skin| skin.id().to_owned()), kin.facing * (at.x - kin.pos.x) > 0.0)
}

/// Scout keeps both costumes and wears only the one they choose.
#[test]
fn garrett_asks_who_scout_is_and_offers_the_bow() {
    use crate::alices_reading_reaches_bob::flag;
    const FLAGS: [&str; 3] = ["scout_is_boy", "scout_is_girl", "scout_is_robot"];
    for (who, kept, bow, tie, look) in [
        ("Girl.", "scout_is_girl", "Yes.", "", Some("player_robot_v3_bow")),
        ("Boy.", "scout_is_boy", "No.", "No.", None),
        ("I'm a robot.", "scout_is_robot", "No.", "Yes.", Some("player_robot_v3_bow_tie")),
    ] {
        let mut app = opening(60.0);
        finish_the_scene(&mut app);
        assert!(scout(&mut app).1, "Scout looks at Garrett for the questions");
        answer_the_first_questions(&mut app, who, bow, tie);
        for name in FLAGS {
            assert_eq!(flag(&app, name), name == kept, "{who}: {name}");
        }
        assert!(flag(&app, "intro_first_questions_done"));
        assert_eq!(scout(&mut app).0.as_deref(), look, "{bow}");
        let bag = app.world().resource::<ambition_platformer2d::items::OwnedItems>();
        for id in ["scoutbow", "scoutbowtie"] {
            assert_eq!(bag.count(ambition_platformer2d::items::test_item(id)), 1, "{id}");
        }
    }
}

fn wait(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// The keyboard's stand-in for pad A (the default preset's Jump key, Z).
fn confirm(app: &mut App) {
    Buttonlike::press(&KeyCode::KeyZ, app.world_mut());
    app.update();
    Buttonlike::release(&KeyCode::KeyZ, app.world_mut());
    app.update();
}

fn assert_creator_portrait(app: &mut App) {
    let view = app.world().resource::<DialogView>();
    assert_eq!(view.speaker_character_id, "npc_creator");
    let cast = app.world().resource::<ambition_platformer2d::character::PreparedCharacterRegistry>();
    let creator = cast.get("npc_creator").unwrap();
    assert_eq!(view.speaker_label, creator.display_name);
    let world = app.world_mut();
    let image = world
        .query::<(&Name, &ImageNode)>()
        .iter(world)
        .find(|(name, _)| name.as_str() == "Dialogue Portrait Image")
        .map(|(_, image)| image.image.clone())
        .expect("the Creator's box shows a portrait image");
    let path = world
        .resource::<AssetServer>()
        .get_path(image.id())
        .expect("the portrait has an asset path");
    assert_eq!(
        path.path().file_stem().unwrap().to_str(),
        Some("dennis_finch_portraits")
    );
}

#[test]
fn the_creators_cutscene_uses_one_press_per_shown_line() {
    for frame_hz in [30.0, 60.0, 144.0] {
        let mut app = opening(frame_hz);
        assert_creator_portrait(&mut app);
        wait(&mut app, frame_hz as usize);
        confirm(&mut app);
        // A fifth of a second at each rate.
        wait(&mut app, (frame_hz / 5.0) as usize);
        assert!(
            !app.world().resource::<ActiveCutscene>().is_playing(),
            "{frame_hz} Hz: one confirm did not end the opening"
        );
    }
}

#[test]
fn the_creators_conversation_reveals_and_advances_the_shown_text() {
    let mut app = opening(60.0);
    finish_the_scene(&mut app);
    let bodies = answer_the_first_questions(&mut app, "I'm a robot.", "No.", "No.");
    let invitation = "Shall we get a little practice in before Alice arrives?";
    assert!(
        bodies.iter().any(|body| !body.is_empty()
            && invitation.starts_with(body.as_str()) && body != invitation),
        "no partial text reached the view: {bodies:?}"
    );
    assert_creator_portrait(&mut app);
    choose(&mut app, "Okay.");
    assert_ne!(app.world().resource::<DialogView>().body, invitation);
}

fn choose(app: &mut App, label: &str) {
    let choices = &app.world().resource::<DialogView>().option_labels;
    let index = choices
        .iter()
        .position(|text| text == label)
        .unwrap_or_else(|| panic!("no {label:?} in {choices:?}"));
    let selected = |app: &App| app.world().resource::<ambition_platformer2d::dialog::DialogState>().selected_option();
    for _ in 0..choices.len() {
        if selected(app) == index {
            break;
        }
        Buttonlike::press(&KeyCode::ArrowDown, app.world_mut());
        app.update();
        Buttonlike::release(&KeyCode::ArrowDown, app.world_mut());
        app.update();
    }
    assert_eq!(selected(app), index, "the keyboard selected {label:?}");
    Buttonlike::press(&KeyCode::Space, app.world_mut());
    app.update();
    Buttonlike::release(&KeyCode::Space, app.world_mut());
    app.update();
    wait(app, 120);
}

#[test]
fn the_creator_offers_optional_practice_before_the_raid() {
    use crate::alices_reading_reaches_bob::flag;
    for (answers, accept, asked_about_alice) in [
        (&["Okay."][..], true, false),
        (&["Alice?", "Okay."][..], true, true),
        (&["Ignore Garrett.", "Okay."][..], true, false),
        (&["Ignore Garrett.", "Ignore Garrett again."][..], false, false),
        (&["Alice?", "Ignore Garrett.", "Ignore Garrett again."][..], false, true),
        (&["Ignore Garrett.", "Alice?", "Ignore Garrett again."][..], false, true),
    ] {
        let mut app = opening(60.0);
        finish_the_opening(&mut app);
        answer(&mut app, answers);
        assert_eq!(flag(&app, "intro_training_active"), accept);
        assert_eq!(flag(&app, "intro_training_declined"), !accept);
        assert_eq!(flag(&app, "dennis_explained_commission"), asked_about_alice);
        assert!(flag(&app, "intro_creator_greeted"));
        assert!(!flag(&app, "intro_raiders_coming"));
        if !accept && !asked_about_alice {
            use crate::alices_reading_reaches_bob::converse_without_options;
            converse_without_options(
                &mut app,
                "npc_creator",
                &["‹look around›"],
                &["I'd like to rest."],
            );
            assert!(!flag(&app, "intro_rest_requested"));
        }
    }
}

#[test]
fn scout_can_meet_alice_during_practice_and_resume_the_lesson() {
    use crate::alices_reading_reaches_bob::{converse, flag, npc};
    use ambition_platformer2d::engine_core::BodyKinematics;

    let mut app = opening(60.0);
    crate::common::scene_trace::install(&mut app);
    finish_the_opening(&mut app);
    answer(&mut app, &["Okay."]);
    for _ in 0..900 {
        if flag(&app, "intro_alice_waited") { break; }
        app.update();
    }
    assert!(flag(&app, "alice_at_the_workshop") && flag(&app, "intro_alice_waited"), "Garrett asks Alice to wait");
    assert!(flag(&app, "intro_training_active"), "her arrival does not end the lesson");
    assert!(!flag(&app, "intro_greeting_started"));
    converse(&mut app, "npc_alice", &["‹keep practising›"]);
    assert!(flag(&app, "intro_training_active") && !flag(&app, "alice_met_scout"));
    let host = npc(&mut app, "npc_creator");
    let station = app.world().get::<BodyKinematics>(host).unwrap().pos;
    let lines = converse(&mut app, "npc_alice", &["We can stop here for now."]);
    assert!(lines.iter().any(|line| line.contains("Garrett, come over")), "{lines:?}");
    assert!(!flag(&app, "alice_met_scout"));
    assert!(!flag(&app, "intro_training_active"));
    for _ in 0..600 {
        if flag(&app, "intro_greeting_started") { break; }
        app.update();
    }
    assert!(flag(&app, "intro_greeting_started"));
    assert!(app.world().get::<BodyKinematics>(host).unwrap().pos.x > station.x);
    converse(&mut app, "npc_alice", &["Not today.", "‹go›"]);
    assert!(flag(&app, "alice_met_scout"));
    converse(&mut app, "npc_creator", &["Show me the basics."]);
    assert!(flag(&app, "intro_training_active"));
}

/// ⭐ Alice walks in while Garrett and Scout still talk, and the offer stays
/// open for either answer. After a yes he asks her to wait; after a no he
/// goes to meet her.
#[test]
fn alice_comes_in_during_the_first_conversation() {
    use crate::alices_reading_reaches_bob::flag;
    for (answers, waits) in [(&["Okay."][..], true), (&["Ignore Garrett.", "Ignore Garrett again."][..], false)] {
        let mut app = opening(60.0);
        finish_the_opening(&mut app);
        let mut frames = 0;
        while !flag(&app, "alice_at_the_workshop") {
            assert!(frames < 900, "she did not come in within 15 seconds of the offer");
            app.update();
            frames += 1;
        }
        println!("she came in {frames} frames after the offer opened");
        wait(&mut app, 60);
        let view = app.world().resource::<DialogView>();
        assert!(view.active && view.option_labels == OFFER, "her arrival closed the offer");
        assert!(!flag(&app, "intro_greeting_started"));
        answer(&mut app, answers);
        assert_eq!(flag(&app, "intro_training_active"), waits);
        for _ in 0..900 {
            if flag(&app, if waits { "intro_alice_waited" } else { "intro_greeting_started" }) { break; }
            app.update();
        }
        assert_eq!(flag(&app, "intro_alice_waited"), waits);
        assert_eq!(flag(&app, "intro_greeting_started"), !waits);
    }
}

#[test]
fn the_press_dyes_the_worn_tie_and_the_colour_crosses_the_door() {
    use ambition_platformer2d::{
        characters::{actor::PartDye, control::PlayerSlot},
        engine_core::CenteredAabb,
        interaction_runtime::PropTalk,
    };
    use crate::alices_reading_reaches_bob::{answer as choose, tap};
    use crate::common::walk::{walk_to, Keys};
    use crate::neighbor_prefetch_prepares_rooms::{alice, cross};

    let mut app = opening(60.0);
    finish_the_scene(&mut app);
    answer_the_first_questions(&mut app, "I'm a robot.", "No.", "Yes.");
    answer(&mut app, &["Ignore Garrett.", "Ignore Garrett again."]);
    let body = alice(&mut app);
    let rose = app.world().get::<PartDye>(body).unwrap().color;
    let world = app.world_mut();
    let press = world.query::<(&PropTalk, &CenteredAabb)>().iter(world)
        .find(|(talk, _)| talk.node == "workshop_dye").unwrap().1.center;
    walk_to(&mut Keys::new(&mut app), press).expect("reach the press");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..60 {
        app.update();
        if app.world().resource::<DialogView>().active { break; }
    }
    choose(&mut app, "workshop_dye", &["Bow Tie", "Blue"], &[]);
    wait(&mut app, 50);
    let dye = app.world().get::<PartDye>(body).unwrap().clone();
    assert_ne!(dye.color, rose);
    assert!(dye.color[2] > dye.color[0]);
    cross(&mut app, body, PlayerSlot(0), "intro_woods");
    wait(&mut app, 20);
    let arrived = alice(&mut app);
    assert_eq!(app.world().get::<PartDye>(arrived), Some(&dye));
}
