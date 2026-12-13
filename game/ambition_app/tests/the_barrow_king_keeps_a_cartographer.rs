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
/// the tomb. He fetches Alice from the Plough, they wait at the gate, and
/// there Scout's news reaches them together.
#[test]
fn the_cartographer_walks_out_and_hears_the_news_at_the_gate() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    // The morning after the raid: the night came (Alice went back to the
    // Plough at nightfall), and Dennis is dead.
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
    assert!(!flag(&app, "bob_knows_dennis"), "The rescue does not tell Bob the news");
    assert!(flag(&app, "bob_freed"), "the rescue scene records that Bob is free");
    assert!(westmost < 64.0, "Bob walks to the tomb's west edge (from {caged_at}, got to {westmost})");
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is gone from the tomb");

    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    assert_eq!(stands(&mut app, "npc_alice"), None, "Bob has fetched Alice from the Plough");
    cross(&mut app, body, PlayerSlot(0), TOMB);
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is not built in the tomb again");

    cross(&mut app, body, PlayerSlot(0), CLEARING);
    assert!(stands(&mut app, "npc_bob").is_some(), "Bob waits at the gate");
    let lines = converse(&mut app, "npc_alice", &["‹say nothing›"]);
    assert!(!lines.iter().any(|line| line.contains("We need to go home.")), "Alice has not heard the news: {lines:?}");
    assert_eq!(
        ["alice_knows_dennis", "bob_knows_dennis", "intro_cartographers_informed", "intro_departure_agreed", "intro_departure_begun"].map(|id| flag(&app, id)),
        [false; 5],
        "Withholding the news does not arrange departure"
    );
    let lines = converse(&mut app, "npc_bob", &[]);
    assert!(!lines.iter().any(|line| line.contains("go home")), "Bob has not heard the news: {lines:?}");
    let lines = converse(&mut app, "npc_alice", &["Dennis is dead.", "Not yet."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it: {lines:?}");
    assert!(lines.iter().any(|line| line.contains("We need to go home.")), "Alice wants to go home: {lines:?}");
    assert_eq!(
        ["alice_knows_dennis", "bob_knows_dennis", "intro_cartographers_informed", "intro_departure_agreed", "intro_departure_begun"].map(|id| flag(&app, id)),
        [true, true, true, false, false],
        "They know, but Scout has postponed departure"
    );
    let lines = converse(&mut app, "npc_alice", &["I'll come."]);
    assert!(!lines.iter().any(|line| line.contains("I was only just there.") || line.contains("We need to go home.")), "Alice does not hear the news or announce the decision a second time: {lines:?}");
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
