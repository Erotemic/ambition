//! Bob walks home after the rescue. The cartographers offer passage at the inn.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use bevy::prelude::{App, KeyCode};

use crate::alices_reading_reaches_bob::{a_scene_holds, converse, flag, tap, the_shipped_session};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

const GAOL: &str = "intro_barrow_gaol";
const PLOUGH: &str = "hobford_plough";
const CRYPT_KEY: &str = "barrowcryptkey";

pub(crate) fn set_flags(app: &mut App, flags: &[&str]) {
    {
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        for id in flags {
            save.data_mut().set_flag(*id, true);
        }
        // The points of the story that play comes to before each of these facts.
        for (fact, before) in [
            ("intro_raid_ready", &["act0.day", "act0.night"][..]),
            ("intro_creator_dead", &["act0.day", "act0.night", "act0.raid"]),
            ("bob_freed", &["act0.bob_is_held", "act0.bob_is_out"]),
            ("intro_departure_begun", &["act0.together", "act0.all_know"]),
        ] {
            if flags.contains(&fact) {
                for id in before {
                    save.data_mut().set_flag(ambition_platformer2d::persistence::story::milestone_flag(id), true);
                }
            }
        }
    }
    if flags.contains(&"intro_raid_ready") {
        crate::alices_reading_reaches_bob::run_line(app, "actor.stage_offscreen npc_bob intro_barrow_gaol bob_cell_cot");
    }
    if flags.contains(&"alice_left_workshop") {
        use crate::alices_reading_reaches_bob::{hurry_unseen_travelers, run_line};
        hurry_unseen_travelers(app);
        run_line(app, "actor.travel_to npc_alice hobford_plough alice_lodging goes_on_its_way alice_back_at_the_plough");
    }
}

pub(crate) fn give(app: &mut App, dialog_id: &str) {
    let catalog = ambition_platformer2d::items::item_catalog(app.world()).clone();
    let item = catalog.item_by_dialog_id(dialog_id).unwrap_or_else(|| panic!("the catalog names `{dialog_id}`"));
    app.world_mut().resource_mut::<ambition_platformer2d::item::OwnedItems>().grant(&catalog, item, 1);
}

/// What the rescue scene starts (`intro_bob_freed`): Bob walks from the
/// gaol to the Plough, where Alice is.
pub(crate) fn bob_walks_home(app: &mut App) {
    use crate::alices_reading_reaches_bob::run_line;
    crate::alices_reading_reaches_bob::hurry_unseen_travelers(app);
    run_line(app, "actor.travel_to npc_bob hobford_plough bob_lodging keeps_to_its_tasks bob_back_at_the_plough");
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

#[test]
fn bob_resumes_his_return_to_the_inn_after_loading() {
    use ambition_platformer2d::actors::body::journey::Journeys;
    use ambition_platformer2d::platformer::sim_id::SimId;
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    let mut app = the_shipped_session();
    let player = primary_body(&mut app);
    let meeting_bob = ambition_platformer2d::actors::body::journey::canonical_occurrence(app.world_mut(), "npc_bob")
        .expect("Bob has one occurrence before the raid");
    // Scout delivered the map and left before Bob could reach the tomb.
    set_flags(&mut app, &[
        "survey_joined", "bob_map_delivered", "bob_measured_the_vault",
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead",
    ]);
    cross(&mut app, player, PlayerSlot(0), GAOL);
    let bob = crate::alices_reading_reaches_bob::npc(&mut app, "npc_bob");
    let identity = app.world().get::<SimId>(bob).expect("Bob has a placement identity").clone();
    assert_eq!(identity, meeting_bob);
    give(&mut app, CRYPT_KEY);
    let lines = crate::alices_reading_reaches_bob::converse_walked(&mut app, "npc_bob", &["‹unlock the cell›"]);
    assert!(lines.iter().any(|line| line.contains("vault")), "Bob remembers the survey: {lines:?}");
    for frame in 0..600 {
        if flag(&app, "bob_freed") && app.world().resource::<Journeys>().records.contains_key(&identity) {
            break;
        }
        if frame % 10 == 0 && a_scene_holds(&app) {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert_eq!(app.world().resource::<Journeys>().records[&identity].room, PLOUGH);
    for _ in 0..1200 {
        if app.world().resource::<Journeys>().records[&identity].dormant.is_some() {
            break;
        }
        app.update();
    }
    let leg = app.world().resource::<Journeys>().records[&identity].dormant.as_ref()
        .expect("Bob has left the gaol for the inn").clone();
    let save = app.world().resource::<AmbitionGameSave>().data().clone();
    assert!(save.flag("bob_freed") && !save.flag("bob_back_at_the_plough"));
    drop(app);

    let mut sim = crate::the_gate_network::room_with(GAOL, save);
    let resumed = &sim.world().resource::<Journeys>().records[&identity];
    assert_eq!(resumed.room, PLOUGH);
    assert_eq!(resumed.dormant.as_ref().map(|trip| trip.room.as_str()), Some(leg.room.as_str()));
    sim.world_mut().insert_resource(DormantJourneyPace(48));
    let scout = crate::common::walk::the_player(sim.world_mut());
    cross(sim.app_mut(), scout, PlayerSlot(0), PLOUGH);
    for _ in 0..3600 {
        if sim.world().resource::<AmbitionGameSave>().data().flag("intro_reunited") {
            break;
        }
        sim.step(crate::common::base());
    }
    let world = sim.world_mut();
    let saved = world.resource::<AmbitionGameSave>().data();
    assert!(saved.flag("bob_back_at_the_plough") && saved.flag("intro_reunited"));
    assert!(!saved.flag("knows.npc_alice.dennis") && !saved.flag("knows.npc_bob.dennis"));
    assert!(!saved.flag("intro_departure_begun"));
    let mut cast = world.query::<(bevy::prelude::Entity, &SimId, &CharacterForm)>();
    let survivors: Vec<_> = cast.iter(world).filter(|(_, _, form)| form.id() == "npc_bob")
        .map(|(body, id, _)| (body, id)).collect();
    let [(body, id)] = survivors.as_slice() else { panic!("Bob has one live body after his return") };
    assert_eq!(*id, &identity);
    assert_eq!(ambition_platformer2d::world::rooms::live_room_spec_of(world, *body).map(|room| room.id.as_str()), Some(PLOUGH));
}

/// ⭐ BOB WALKS OUT OF THE CELL, AND THE NEWS GOES BETWEEN THEM. The cell
/// opens only for the key, Bob leaves through the gaol's door (he walks
/// there: he is not removed where he stands), and he is not built again in
/// the gaol: he walks home to the Plough, where Alice waits. There Scout's
/// news reaches them together; then both walk to the gate to wait for Scout,
/// and there Scout agrees to go with them.
#[test]
fn the_cartographer_walks_home_and_hears_the_news_at_the_plough() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    // The morning after the raid: the night came (Alice is at the Plough,
    // her lodging), Garrett is dead, and Scout lifted the barrier on the way.
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "hobford_barrier_lifted"]);
    crate::alices_reading_reaches_bob::hurry_unseen_travelers(&mut app);
    cross(&mut app, body, PlayerSlot(0), GAOL);
    let caged_at = stands(&mut app, "npc_bob").expect("Bob is in the king's gaol after the raid");

    let lines = converse(&mut app, "npc_bob", &["Why did he lock you up?"]);
    assert!(lines.iter().any(|line| line.contains("He took exception to that.")), "Bob explains the cell: {lines:?}");
    assert!(!lines.iter().any(|line| line.contains("cryptographer")), "The joke belongs to Bob after the rescue: {lines:?}");
    assert!(!flag(&app, "bob_cage_unlocked"), "control: without the key, the talk does not open the cell");

    give(&mut app, CRYPT_KEY);
    converse(&mut app, "npc_bob", &["‹unlock the cell›"]);
    let mut westmost = caged_at;
    let mut rescue_lines = Vec::new();
    // The rescue holds the room for its talk only: Scout is free while Bob
    // is still in the gaol on his way out.
    let mut free_while_bob_walks_out = false;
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
        let bob_here = stands(&mut app, "npc_bob").is_some();
        if flag(&app, "bob_freed") && !a_scene_holds(&app) {
            free_while_bob_walks_out |= bob_here;
            if !bob_here {
                break;
            }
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
    }), "Bob makes the joke himself after the cell opens: {rescue_lines:?}");
    assert!(rescue_lines.iter().any(|line| line.contains("I'll be at the inn.")),
        "Bob gives a meeting place, not a departure promise, before he hears the news: {rescue_lines:?}");
    assert!(!flag(&app, "knows.npc_bob.dennis"), "The rescue does not tell Bob the news");
    assert!(flag(&app, "bob_freed"), "the rescue scene records that Bob is free");
    assert!(free_while_bob_walks_out, "the rescue does not hold Scout while Bob walks out of the gaol");
    assert!(westmost < 160.0, "Bob walks to the gaol's door (from {caged_at}, got to {westmost})");
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is gone from the gaol");

    cross(&mut app, body, PlayerSlot(0), GAOL);
    assert_eq!(stands(&mut app, "npc_bob"), None, "Bob is not built in the gaol again");

    // Bob walks home (`actor.travel_to`); Scout waits for him at the Plough.
    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
    assert!(flag(&app, "bob_back_at_the_plough"), "Bob walked home to the Plough");
    let lines = converse(&mut app, "npc_alice", &["‹say nothing›"]);
    assert!(!lines.iter().any(|line| line.contains("We'll take the notes to HQ")), "Alice has not heard the news: {lines:?}");
    assert_eq!(
        ["knows.npc_alice.dennis", "knows.npc_bob.dennis", "intro_cartographers_informed", "intro_departure_deferred", "intro_departure_begun"].map(|id| flag(&app, id)),
        [false; 5],
        "Withholding the news does not arrange departure"
    );
    let lines = converse(&mut app, "npc_bob", &["‹go›"]);
    assert!(!lines.iter().any(|line| line.contains("get back to HQ")), "Bob has not heard the news: {lines:?}");
    assert!(!flag(&app, "knows.npc_bob.dennis"), "Leaving Bob's conversation does not tell him the news");
    let lines = converse(&mut app, "npc_alice", &["Garrett is dead."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it: {lines:?}");
    assert!(lines.iter().any(|line| line.contains("We'll take the notes to HQ")), "Alice wants to go home: {lines:?}");
    assert_eq!(
        ["knows.npc_alice.dennis", "knows.npc_bob.dennis", "intro_cartographers_informed", "intro_departure_deferred", "intro_departure_begun"].map(|id| flag(&app, id)),
        [true, true, true, false, false],
        "They know. Scout has not decided yet"
    );
    assert!(!flag(&app, "alice_at_the_gate") && !flag(&app, "bob_at_the_gate"));
    assert!(lines.iter().any(|line| line.contains("gate office")));

}

/// Scout can give Bob the news even when Scout gets the key before the first talk.
#[test]
fn bob_can_hear_the_news_with_the_key_in_hand() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
    cross(&mut app, body, PlayerSlot(0), GAOL);
    give(&mut app, CRYPT_KEY);
    let lines = converse(&mut app, "npc_bob", &["Garrett is dead.", "Raiders. At first light.", "‹not yet›"]);
    assert!(lines.iter().any(|line| line.contains("She has to hear it from one of us.")), "Bob hears the news: {lines:?}");
    assert!(lines.iter().any(|line| line.contains("stuck behind these bars")), "Bob knows he is still in the cell: {lines:?}");
    assert!(flag(&app, "knows.npc_bob.dennis"));
    assert!(flag(&app, "bob_met_in_crypt"));
    assert!(!flag(&app, "bob_cage_unlocked"), "The news does not open the cell");
    assert!(!flag(&app, "knows.npc_alice.dennis"), "Alice has not heard the news yet");
    assert!(!flag(&app, "intro_departure_begun"));
    converse(&mut app, "npc_bob", &["‹unlock the cell›"]);
    assert!(flag(&app, "bob_cage_unlocked"));
}

/// Either cartographer can pass the news at the reunion.
#[test]
fn the_cartographers_share_the_news_at_the_inn() {
    for known in ["knows.npc_alice.dennis", "knows.npc_bob.dennis"] {
        let mut app = the_shipped_session();
        let body = primary_body(&mut app);
        set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", known]);
        cross(&mut app, body, PlayerSlot(0), PLOUGH);
        bob_walks_home(&mut app);
        crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
        for _ in 0..180 {
            app.update();
            if flag(&app, "intro_reunited") { break; }
        }
        assert!(flag(&app, "intro_reunited"));
        assert!(flag(&app, "knows.npc_alice.dennis"));
        assert!(flag(&app, "knows.npc_bob.dennis"));
        converse(&mut app, "npc_alice", &[]);
        assert!(flag(&app, "intro_cartographers_informed"));
        assert!(!flag(&app, "intro_departure_begun"));
    }
}

/// Scout can tell Bob at the inn without agreeing to leave.
#[test]
fn bob_can_receive_the_news_at_the_inn() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed"]);
    cross(&mut app, body, PlayerSlot(0), PLOUGH);
    bob_walks_home(&mut app);
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
    for _ in 0..180 {
        app.update();
        if flag(&app, "intro_reunited") { break; }
    }
    let lines = converse(&mut app, "npc_bob", &["Garrett is dead."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears the news: {lines:?}");
    assert!(flag(&app, "knows.npc_alice.dennis"));
    assert!(flag(&app, "knows.npc_bob.dennis"));
    assert!(flag(&app, "intro_cartographers_informed"));
    assert!(!flag(&app, "intro_departure_begun"));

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
    let lines = converse(&mut app, "npc_valley_miller", &["Garrett is dead."]);
    assert!(lines.iter().any(|line| line.contains("Poor man.")), "Rusk reacts: {lines:?}");
    assert!(flag(&app, "valley_miller_knows_dennis"));
    assert!(!flag(&app, "knows.npc_alice.dennis"));
    assert!(!flag(&app, "knows.npc_bob.dennis"));
    assert!(!flag(&app, "intro_departure_begun"));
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
        let lines = converse(&mut app, "npc_valley_innkeeper", &["Garrett is dead."]);
        assert!(lines.iter().any(|line| line.contains("Garrett from up the hill?")), "Tallow reacts in stage {stage}: {lines:?}");
        assert!(flag(&app, "valley_innkeeper_knows_dennis"));
        assert_eq!(hen_flags.map(|id| flag(&app, id)), [stage >= 1, stage >= 2, stage >= 3]);
        assert!(!flag(&app, "knows.npc_alice.dennis"));
    }
}

/// Scout can tell Alice where Bob is after finding his cell.
#[test]
fn alice_only_offers_the_found_bob_report_after_meeting_him() {
    use crate::alices_reading_reaches_bob::{converse_without_options, run_line};
    const BARROW: &str = "intro_barrow";
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    run_line(&mut app, "actor.stage_offscreen npc_alice intro_barrow alice_barrow_search");
    // Keep Alice at the stairs for both conversations. In a live search she
    // can reach Bob before Scout returns from the cell.
    set_flags(&mut app, &["intro_raid_ready", "intro_creator_dead", "intro_alice_search_begun", "alice_reached_barrow", "alice_searching_vault"]);
    run_line(&mut app, "world.set_flag alice_left_workshop true");
    cross(&mut app, body, PlayerSlot(0), BARROW);
    let claim = "The King locked Bob in the gaol.";
    converse_without_options(&mut app, "npc_alice", &["Garrett is dead.", "I'll look below."], &[claim]);
    assert!(!flag(&app, "bob_met_in_crypt"));
    assert!(flag(&app, "knows.npc_alice.dennis"));
    cross(&mut app, body, PlayerSlot(0), GAOL);
    converse(&mut app, "npc_bob", &["I'll get the key."]);
    assert!(flag(&app, "bob_met_in_crypt"));
    assert!(!flag(&app, "bob_cage_unlocked"));
    cross(&mut app, body, PlayerSlot(0), BARROW);
    let lines = converse(&mut app, "npc_alice", &[claim]);
    assert!(lines.iter().any(|line| line.contains("Then the King has the key.")), "Alice learns Bob's whereabouts: {lines:?}");
}

/// When Scout comes into the gaol, Bob walks from his cot to the bars
/// (`bob_comes_to_the_bars`), so Scout can talk to him through them. A visit
/// before Bob is held does not use the scene up.
#[test]
fn bob_comes_to_the_bars_when_scout_walks_up() {
    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), GAOL);
    for _ in 0..60 {
        app.update();
    }
    assert!(!crate::alices_reading_reaches_bob::flag(&app, "bob_came_to_the_bars"), "Bob is not held yet");
    cross(&mut app, body, PlayerSlot(0), "intro_barrow");
    set_flags(&mut app, &["alice_left_workshop", "intro_raid_ready", "intro_creator_dead"]);
    cross(&mut app, body, PlayerSlot(0), GAOL);
    for _ in 0..10 {
        app.update();
    }
    let waits_at = stands(&mut app, "npc_bob").expect("Bob is in the king's gaol after the raid");
    // The player walks in from the door to the bars by keys.
    let mut keys = crate::common::walk::Keys::new(&mut app);
    crate::common::walk::walk_to(&mut keys, ambition_platformer2d::engine_core::Vec2::new(700.0, 416.0))
        .expect("Scout walks up to the cell");
    drop(keys);
    for _ in 0..60 * 12 {
        app.update();
    }
    assert!(crate::alices_reading_reaches_bob::flag(&app, "bob_came_to_the_bars"));
    let comes_to = stands(&mut app, "npc_bob").expect("Bob is still in his cell");
    assert!(waits_at > 860.0 && comes_to < 800.0, "Bob comes from his cot (x {waits_at}) to the bars (x {comes_to})");
    let lines = crate::alices_reading_reaches_bob::converse_walked(&mut app, "npc_bob", &["I'll get the key."]);
    assert!(lines.iter().any(|line| line.contains("Can you get me out of here?")), "Bob talks through the bars: {lines:?}");
}

/// A clear just before rest and a lost rematch after an earlier victory
/// both send the original surveyor home without a rescue.
#[test]
fn bob_returns_uncaptured_after_an_early_victory() {
    use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::actors::body::journey::{canonical_occurrence, Journeys};
    use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
    use crate::common::{base, fixed_60hz_room_options, walk::rest_for_the_night};

    for rematch in [false, true] {
        let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
        save.set_flag("intro_wake_seen", true);
        save.set_flag("alice_left_workshop", true);
        save.set_flag("intro_barrow_king_fell", rematch);
        save.set_boss("intro_barrow_king_vigil", if rematch {
            PersistedEncounterState::Failed
        } else {
            PersistedEncounterState::Cleared
        });
        let options = fixed_60hz_room_options("intro_wake_room").with_save(save);
        let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the workshop opens");
        sim.step_n(base(), 30);
        let bob = canonical_occurrence(sim.world_mut(), "npc_bob").unwrap();
        rest_for_the_night(&mut sim);
        for _ in 0..1200 {
            sim.step(base());
            if sim.world().resource::<AmbitionGameSave>().data().flag("intro_raid_ready") {
                break;
            }
        }
        let save = sim.world().resource::<AmbitionGameSave>().data();
        assert!(save.flag("intro_raid_ready") && save.flag("bob_avoided_capture"));
        assert!(!save.flag("intro_bob_capture_pending") && !save.flag("bob_cage_unlocked"));
        let home = sim.world().resource::<Journeys>().records.get(&bob);
        assert!(save.flag("bob_back_at_the_plough") || home.is_some_and(|trip| trip.room == PLOUGH),
            "Bob should head home on the first night, rematch={rematch}, journey={home:?}");
    }
}
