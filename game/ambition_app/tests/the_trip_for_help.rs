//! Galwah's declaration, the doctor's case, the outcrop, and the trip to Math
//! Town for Emmy (`cutscenes/west.ron`), played from the shop to the shop.

#![cfg(feature = "rl_sim")]

use crate::alices_reading_reaches_bob::{dialog_active, tap};
use crate::common::world::{live_room, settle, stand_primary_at};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
use crate::the_cartographers_go_home_by_halfway_siding::{has, play_until, residents};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core::{self as ae, BodyKinematics};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use bevy::prelude::*;

const SHOP: &str = "frontier_capital_workshop";
const MARKET: &str = "frontier_capital_market";
const GATE: &str = "frontier_capital_civic";
const TERMINUS: &str = "frontier_capital_terminus";
const SITE: &str = "frontier_high_country";
const CAFE: &str = "math_cafe";

fn go(app: &mut App, room: &str) {
    let body = primary_body(app);
    cross(app, body, PlayerSlot(0), room);
    settle(app);
}

fn beside(app: &mut App, who: &str) {
    within(app, who, 70.0);
}

fn within(app: &mut App, who: &str, reach: f32) {
    let world = app.world_mut();
    let at = world.query::<(&CharacterForm, &BodyKinematics)>().iter(world).find(|(form, _)| form.id() == who).map(|(_, body)| body.pos)
        .unwrap_or_else(|| panic!("{who} is not here"));
    stand_primary_at(app, at - ae::Vec2::new(reach, 0.0));
}

/// Strike the floodlight that stands at `x` on `floor` (`LAMPS` in
/// `generators/frontier/gate_night.py`) from its west side.
fn put_out(app: &mut App, (x, floor): (f32, f32)) {
    use crate::common::walk::{Keys, Press, Walker};
    stand_primary_at(app, ae::Vec2::new(x - 46.0, floor - 30.0));
    for _ in 0..12 { app.update() }
    let mut keys = Keys::new(app);
    keys.step(Press { axis: 1.0, ..Press::default() });
    for _ in 0..3 {
        keys.step(Press { attack: true, ..Press::default() });
        for _ in 0..24 { keys.step(Press::default()) }
    }
}

/// Stand by someone and ask: the first choice each time.
fn ask(app: &mut App, who: &str, fact: &str) {
    within(app, who, 34.0);
    for _ in 0..20 { app.update() }
    tap(app, KeyCode::ArrowRight);
    tap(app, KeyCode::KeyF);
    play_until(app, 30, &format!("{who} is asked for {fact}"), |app| has(app, fact) && !dialog_active(app));
}

fn at_milestone(id: &str) -> App {
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session();
    *app.world_mut().resource_mut::<AmbitionGameSave>().data_mut() = crate::the_western_fights_can_be_won::story_at(id, &[]);
    app.insert_resource(ambition_platformer2d::authored_logic::AuthoredVerdictLog::with_capacity(200_000));
    app
}

#[test]
fn galwah_is_shot_at_the_gate_and_the_case_is_not_in_time() {
    let app = &mut at_milestone("west.the_part_is_clean");
    // The declaration.
    go(app, MARKET);
    play_until(app, 20, "a day later", |app| has(app, "west_declaration_day"));
    beside(app, "npc_galwah");
    play_until(app, 30, "Galwah asks Scout along", |app| has(app, "west_galwah_set_out"));
    go(app, "frontier_capital_waterworks");
    play_until(app, 10, "he is ahead", |app| has(app, "west_galwah_went_ahead"));
    go(app, GATE);
    beside(app, "npc_galwah");
    play_until(app, 60, "it is on the board", |app| has(app, "west_declaration_posted"));
    play_until(app, 60, "he is shot", |app| has(app, "west_galwah_shot"));

    // The errand.
    play_until(app, 60, "the doctor asks for the case", |app| has(app, "west_errand_began") && !dialog_active(app));
    assert_eq!(live_room(app), SHOP);
    assert!(!residents(app).contains(&"npc_galwah".to_owned()), "he is in the bed");
    go(app, GATE);
    assert!(!residents(app).contains(&"npc_authority_soldier_female".to_owned()), "the lookout is gone");
    ask(app, "npc_authority_registrar", "west_errand_sent");
    go(app, TERMINUS);
    ask(app, "npc_capital_dispatcher", "west_errand_number");
    go(app, GATE);
    within(app, "npc_authority_registrar", 34.0);
    for _ in 0..20 { app.update() }
    tap(app, KeyCode::ArrowRight);
    tap(app, KeyCode::KeyF);
    play_until(app, 40, "the case is out", |app| has(app, "west_errand_case") && !dialog_active(app));
    go(app, SHOP);
    play_until(app, 90, "the morning after", |app| has(app, "west_morning_after"));
    play_until(app, 5, "the milestone", |app| has(app, "milestone.west.galwah_is_gone"));
}

#[test]
fn scout_goes_to_math_town_for_emmy_and_fia_comes_home() {
    let app = &mut at_milestone("west.galwah_is_gone");
    // The outcrop.
    go(app, MARKET);
    play_until(app, 10, "Fia goes out", |app| has(app, "west_day_without_him"));
    go(app, SHOP);
    stand_primary_at(app, ae::Vec2::new(470.0, 1032.0));
    play_until(app, 40, "Oiler looks for her", |app| has(app, "west_fia_looked_for"));
    go(app, SITE);
    crate::common::world::clear_the_foes(app);
    beside(app, "npc_fia");
    play_until(app, 90, "it is in her", |app| has(app, "west_fia_touched"));
    play_until(app, 60, "she asks for her dad", |app| has(app, "west_fia_asked_for_her_dad") && !dialog_active(app));
    assert!(residents(app).contains(&"npc_fia_touched".to_owned()) && !residents(app).contains(&"npc_fia".to_owned()));

    // The trip.
    go(app, SHOP);
    beside(app, "npc_oiler");
    play_until(app, 40, "Oiler sets out", |app| has(app, "west_oiler_set_out"));
    go(app, TERMINUS);
    play_until(app, 10, "he is ahead", |app| has(app, "west_oiler_went_ahead"));
    go(app, SITE);
    crate::common::world::clear_the_foes(app);
    beside(app, "npc_fia_touched");
    play_until(app, 90, "he sends Scout for Emmy", |app| has(app, "milestone.west.fetch_emmy") && !dialog_active(app));
    go(app, CAFE);
    beside(app, "npc_emmy_noether");
    play_until(app, 60, "Emmy comes", |app| has(app, "west_emmy_set_out"));
    play_until(app, 20, "she is ahead", |app| has(app, "west_emmy_went_ahead"));
    go(app, SITE);
    crate::common::world::clear_the_foes(app);
    beside(app, "npc_fia_touched");
    play_until(app, 90, "one step", |app| has(app, "west_going_home"));
    play_until(app, 90, "supper", |app| has(app, "west_supper_again") && !dialog_active(app));
    assert_eq!(live_room(app), SHOP);
    play_until(app, 5, "the milestone", |app| has(app, "milestone.west.fia_is_home"));
    go(app, CAFE);
    assert!(residents(app).contains(&"npc_emmy_noether".to_owned()), "Emmy is home too");
}

/// The four lamps go out, the Authority's part comes off, and Scout dials
/// Halfway Siding. In the morning both towns keep their gates.
#[test]
fn the_west_keeps_its_own_gates() {
    const NIGHT: &str = "frontier_gate_night";
    let app = &mut at_milestone("west.fia_is_home");
    go(app, MARKET);
    play_until(app, 10, "Fia gets ready", |app| has(app, "west_fia_got_ready"));
    go(app, SHOP);
    play_until(app, 60, "they ask Scout, and go at night", |app| has(app, "west_operation_running"));
    play_until(app, 10, "they are at the gate", |app| live_room(app) == NIGHT);
    settle(app);
    crate::common::world::clear_the_foes(app);
    for lamp in [(560.0, 640.0), (860.0, 448.0), (1290.0, 640.0), (1500.0, 448.0)] {
        put_out(app, lamp);
    }
    play_until(app, 60, "the part is off", |app| has(app, "west_gate_ready") && !dialog_active(app));
    stand_primary_at(app, ae::Vec2::new(1368.0, 612.0));
    for _ in 0..20 { app.update() }
    tap(app, KeyCode::KeyF);
    play_until(app, 20, "Scout dials", |app| has(app, "west_at_the_siding"));
    play_until(app, 90, "the towns are told", |app| has(app, "west_independent"));
    assert_eq!(live_room(app), "frontier_siding_station");
    play_until(app, 5, "the milestone", |app| has(app, "milestone.west.keeps_its_gates"));
    go(app, GATE);
    let here = residents(app);
    assert!(here.contains(&"npc_frontier_sheriff".to_owned()) && here.contains(&"npc_authority_registrar".to_owned()), "{here:?}");
    assert!(!here.contains(&"npc_authority_soldier".to_owned()) && !here.contains(&"npc_authority_patrol".to_owned()), "{here:?}");
}
