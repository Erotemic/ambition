//! The Barrow King keeps Bob in a cage in the royal tomb, the morning after
//! the raid. Scout takes the king's key ring, opens the cage, and Bob walks
//! out by himself; he is at the Plough with Alice after that. Scout tells
//! Alice that Dennis is dead, Bob hears it beside her, and Alice asks Scout
//! to come home with them.
//!
//! The test drives the shipped shell session with real key presses
//! ([`converse`]).

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use bevy::prelude::{App, KeyCode};

use crate::alices_reading_reaches_bob::{a_scene_holds, converse, flag, tap, the_shipped_session};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

const TOMB: &str = "intro_barrow_royal_tomb";
const PLOUGH: &str = "hobford_plough";
const CLEARING: &str = "intro_gate_clearing";
const CRYPT_KEY: &str = "barrowcryptkey";

fn set_flags(app: &mut App, flags: &[&str]) {
    let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
    for id in flags {
        save.data_mut().set_flag(*id, true);
    }
}

fn give(app: &mut App, dialog_id: &str) {
    let catalog = ambition_platformer2d::items::item_catalog(app.world()).clone();
    let item = catalog.item_by_dialog_id(dialog_id).unwrap_or_else(|| panic!("the catalog names `{dialog_id}`"));
    app.world_mut().resource_mut::<ambition_platformer2d::item::OwnedItems>().grant(&catalog, item, 1);
}

/// What the rescue scene starts (`intro_bob_freed`): Bob walks from the
/// tomb and Alice from the Plough to the gate clearing.
fn both_walk_to_the_gate(app: &mut App) {
    use crate::alices_reading_reaches_bob::run_line;
    run_line(app, "actor.travel_to npc_bob intro_gate_clearing bob_gate_wait keeps_to_its_tasks bob_at_the_gate");
    run_line(app, "actor.travel_to npc_alice intro_gate_clearing alice_gate_wait keeps_to_its_tasks alice_at_the_gate");
}

/// Where `id` stands in the live room, if it is there.
fn stands(app: &mut App, id: &str) -> Option<f32> {
    let world = app.world_mut();
    world
        .query::<(&CharacterForm, &BodyKinematics)>()
        .iter(world)
        .find(|(worn, _)| worn.id() == id)
        .map(|(_, kin)| kin.pos.x)
}

/// ⭐ BOB WALKS OUT OF THE CAGE, AND THE NEWS GOES BETWEEN THEM. The cage
/// opens only for the key, Bob leaves through the tomb's west edge (he walks
/// there: he is not removed where he stands), and he is not built again in
/// the tomb: he walks on to the gate clearing. Alice walks from the Plough
/// to the gate, they wait there, and there Scout's news reaches them
/// together.
#[test]
fn the_cartographer_walks_out_and_hears_the_news_at_the_gate() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    // The morning after the raid: the night came (Alice is at the Plough,
    // her lodging), and Dennis is dead.
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
    cross(&mut app, body, PlayerSlot(0), TOMB);
    let caged_at = stands(&mut app, "npc_bob").expect("Bob is in the royal tomb after the raid");

    let lines = converse(&mut app, "npc_bob", &["Why did he lock you up?"]);
    assert!(lines.iter().any(|line| line.contains("He took exception to that.")), "Bob explains the cage: {lines:?}");
    assert!(!lines.iter().any(|line| line.contains("cryptographer")), "The joke belongs to Bob after the rescue: {lines:?}");
    assert!(!flag(&app, "bob_cage_unlocked"), "control: without the key, the talk does not open the cage");

    give(&mut app, CRYPT_KEY);
    converse(&mut app, "npc_bob", &["‹unlock the cage›"]);
    let mut westmost = caged_at;
    let mut rescue_lines = Vec::new();
    for frame in 0..1800 {
        for scene in app.world().resource::<ActiveCutscene>().iter() {
            if scene.script_id() == "intro_bob_freed" {
                if let Some(CutsceneBeat::Dialogue { speaker_character_id, text, .. }) = scene.runtime.current_beat() {
                    if speaker_character_id == "npc_bob" && rescue_lines.last() != Some(text) {
                        rescue_lines.push(text.clone());
                    }
                }
            }
        }
        if let Some(x) = stands(&mut app, "npc_bob") {
            westmost = westmost.min(x);
        }
        if flag(&app, "bob_freed") && !a_scene_holds(&app) {
            break;
        }
        if a_scene_holds(&app) && frame % 10 == 0 {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert!(rescue_lines.windows(2).any(|lines| {
        lines[0].starts_with("Some cartographer I am.")
            && lines[1] == "I suppose that makes me a cryptographer."
    }), "Bob makes the joke himself after the cage opens: {rescue_lines:?}");
    assert!(rescue_lines.iter().any(|line| line.contains("I still have some measurements to take up by the gate.")),
        "Bob gives a meeting place, not a departure promise, before he hears the news: {rescue_lines:?}");
    assert!(!flag(&app, "bob_knows_dennis"), "The rescue does not tell Bob the news");
    assert!(flag(&app, "bob_freed"), "the rescue scene records that Bob is free");
    assert!(westmost < 64.0, "Bob walks to the tomb's west edge (from {caged_at}, got to {westmost})");
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is gone from the tomb");

    // Alice sets off from the Plough for the gate (`actor.travel_to`):
    // Scout finds her there and sees her walk out.
    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    assert!(stands(&mut app, "npc_alice").is_some(), "Alice is at the Plough as she sets off");
    let mut left = false;
    for _ in 0..60 * 60 {
        app.update();
        if stands(&mut app, "npc_alice").is_none() {
            left = true;
            break;
        }
    }
    assert!(left, "Alice walks out of the Plough for the gate");
    cross(&mut app, body, PlayerSlot(0), TOMB);
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is not built in the tomb again");

    // Both walk to the gate (`actor.travel_to`); Scout waits for them.
    cross(&mut app, body, PlayerSlot(0), CLEARING);
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
    assert!(flag(&app, "bob_at_the_gate"), "Bob walked to the gate");
    let lines = converse(&mut app, "npc_alice", &["‹say nothing›"]);
    assert!(!lines.iter().any(|line| line.contains("We need to get back to HQ.")), "Alice has not heard the news: {lines:?}");
    assert_eq!(
        ["alice_knows_dennis", "bob_knows_dennis", "intro_cartographers_informed", "intro_departure_agreed", "intro_departure_begun"].map(|id| flag(&app, id)),
        [false; 5],
        "Withholding the news does not arrange departure"
    );
    let lines = converse(&mut app, "npc_bob", &["‹go›"]);
    assert!(!lines.iter().any(|line| line.contains("get back to HQ")), "Bob has not heard the news: {lines:?}");
    assert!(!flag(&app, "bob_knows_dennis"), "Leaving Bob's conversation does not tell him the news");
    let lines = converse(&mut app, "npc_alice", &["Dennis is dead.", "Not yet."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it: {lines:?}");
    assert!(lines.iter().any(|line| line.contains("We need to get back to HQ.")), "Alice wants to go home: {lines:?}");
    assert_eq!(
        ["alice_knows_dennis", "bob_knows_dennis", "intro_cartographers_informed", "intro_departure_agreed", "intro_departure_begun"].map(|id| flag(&app, id)),
        [true, true, true, false, false],
        "They know, but Scout has postponed departure"
    );
    let lines = converse(&mut app, "npc_alice", &["I'll come."]);
    assert!(!lines.iter().any(|line| line.contains("I was only just there.") || line.contains("We need to get back to HQ.")), "Alice does not hear the news or announce the decision a second time: {lines:?}");
    assert_eq!(
        ["alice_knows_dennis", "bob_knows_dennis", "intro_departure_agreed", "intro_departure_begun"].map(|id| flag(&app, id)),
        [true; 4],
        "(Alice knows, Bob knows, departure agreed, they set off) after the talk at the gate"
    );
}

/// Scout can give Bob the news even when Scout gets the key before the first talk.
#[test]
fn bob_can_hear_the_news_with_the_key_in_hand() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
    cross(&mut app, body, PlayerSlot(0), TOMB);
    give(&mut app, CRYPT_KEY);
    let lines = converse(&mut app, "npc_bob", &["Dennis is dead.", "Raiders. In the night."]);
    assert!(lines.iter().any(|line| line.contains("I need to see Alice.")), "Bob hears the news: {lines:?}");
    assert!(flag(&app, "bob_knows_dennis"));
    assert!(flag(&app, "bob_met_in_crypt"));
    assert!(!flag(&app, "bob_cage_unlocked"), "The news does not open the cage");
    assert!(!flag(&app, "alice_knows_dennis"), "Alice has not heard the news yet");
    assert!(!flag(&app, "intro_departure_agreed"));
    converse(&mut app, "npc_bob", &["‹unlock the cage›"]);
    assert!(flag(&app, "bob_cage_unlocked"));
}

/// Either cartographer can tell the other. The first talk at the clearing
/// need not be with Alice.
#[test]
fn bob_first_at_the_clearing_can_acknowledge_shared_news() {
    for (known, expected) in [
        ("alice_knows_dennis", "Alice told me about Dennis."),
        ("bob_knows_dennis", "I told Alice about Dennis"),
    ] {
        let mut app = the_shipped_session();
        let body = primary_body(&mut app);
        set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", known]);
        cross(&mut app, body, PlayerSlot(0), CLEARING);
        both_walk_to_the_gate(&mut app);
        let lines = converse(&mut app, "npc_bob", &[]);
        assert!(lines.iter().any(|line| line.contains(expected)), "The news has a speaker: {lines:?}");
        assert!(flag(&app, "alice_knows_dennis"));
        assert!(flag(&app, "bob_knows_dennis"));
        assert!(!flag(&app, "intro_departure_begun"));
        converse(&mut app, "npc_alice", &["Not yet."]);
        assert!(flag(&app, "intro_cartographers_informed"));
        assert!(!flag(&app, "intro_departure_agreed"));
    }
}

/// Scout can tell Bob first even after the rescue. Alice hears the news in
/// the same conversation. Refusing departure does not repeat the news.
#[test]
fn bob_can_receive_the_news_at_the_clearing() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed"]);
    cross(&mut app, body, PlayerSlot(0), CLEARING);
    both_walk_to_the_gate(&mut app);
    let lines = converse(&mut app, "npc_bob", &["Dennis is dead.", "Not yet."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears the news: {lines:?}");
    assert!(flag(&app, "alice_knows_dennis"));
    assert!(flag(&app, "bob_knows_dennis"));
    assert!(flag(&app, "intro_cartographers_informed"));
    assert!(!flag(&app, "intro_departure_agreed"));
    assert!(!flag(&app, "intro_departure_begun"));
    let lines = converse(&mut app, "npc_alice", &["Not yet."]);
    assert!(!lines.iter().any(|line| line.contains("I was only just there.")), "The news is not repeated: {lines:?}");
}

/// Speaking to Rusk before the raid does not close the later report.
#[test]
fn a_pre_raid_visit_does_not_prevent_telling_the_miller() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), "intro_millstream");
    converse(&mut app, "npc_valley_miller", &["‹say nothing›"]);
    assert!(flag(&app, "valley_miller_met"));
    assert!(!flag(&app, "valley_miller_knows_dennis"));
    set_flags(&mut app, &["intro_raid_ready", "intro_creator_dead"]);
    let lines = converse(&mut app, "npc_valley_miller", &["Dennis is dead."]);
    assert!(lines.iter().any(|line| line.contains("Poor man.")), "Rusk reacts: {lines:?}");
    assert!(flag(&app, "valley_miller_knows_dennis"));
    assert!(!flag(&app, "alice_knows_dennis"));
    assert!(!flag(&app, "bob_knows_dennis"));
    assert!(!flag(&app, "intro_departure_agreed"));
}

/// Finding or returning the hen does not close the option to tell Tallow.
#[test]
fn the_hen_quest_does_not_control_whether_tallow_can_hear_the_news() {
    for stage in 0..4 {
        let mut app = the_shipped_session();
        let body = primary_body(&mut app);
        set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
        let hen_flags = ["valley_hen_asked", "valley_hen_found", "valley_hen_returned"];
        set_flags(&mut app, &hen_flags[..stage]);
        cross(&mut app, body, PlayerSlot(0), PLOUGH);
        let lines = converse(&mut app, "npc_valley_innkeeper", &["Dennis is dead."]);
        assert!(lines.iter().any(|line| line.contains("Dennis from up the hill?")), "Tallow reacts in stage {stage}: {lines:?}");
        assert!(flag(&app, "valley_innkeeper_knows_dennis"));
        assert_eq!(hen_flags.map(|id| flag(&app, id)), [stage >= 1, stage >= 2, stage >= 3]);
        assert!(!flag(&app, "alice_knows_dennis"));
    }
}

/// Reporting the raid does not give Scout knowledge of Bob's imprisonment.
#[test]
fn alice_only_offers_the_found_bob_report_after_meeting_him() {
    use crate::alices_reading_reaches_bob::converse_without_options;
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    let claim = "I found him. The Barrow King has him in a cage.";
    converse_without_options(&mut app, "npc_alice", &["Dennis is dead.", "I'll find him."], &[claim]);
    assert!(!flag(&app, "bob_met_in_crypt"));
    assert!(flag(&app, "alice_knows_dennis"));
    cross(&mut app, body, PlayerSlot(0), TOMB);
    converse(&mut app, "npc_bob", &["I'll get the key."]);
    assert!(flag(&app, "bob_met_in_crypt"));
    assert!(!flag(&app, "bob_cage_unlocked"));
    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    let lines = converse(&mut app, "npc_alice", &[claim]);
    assert!(lines.iter().any(|line| line.contains("In a cage?")), "Alice learns Bob's whereabouts: {lines:?}");
}
