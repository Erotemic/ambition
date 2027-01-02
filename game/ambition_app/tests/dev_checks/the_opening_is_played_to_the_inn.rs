//! LEVEL ZERO, PLAYED THROUGH: the whole opening in the shipped App, from
//! the charging cart in the workshop to the Lie-Down Inn at Halfway Siding,
//! by the player's own keys. Each talk is walked to and answered by its menu
//! (`converse_walked`), and each fight is fought (`common::walk::fight`).
//! Nothing writes a story fact, and no room is entered but by its exit.
//!
//! By default the play is short-cut where it would only repeat a room's
//! own walked check: between the beats, the player is put beside each exit
//! and crosses by keys (`common::walk::pass_through`), and an unseen
//! traveler walks its legs faster (`hurry_unseen_travelers`). The talks,
//! fights, keys and scenes are played as before. `AMBITION_WALK_EVERY_ROOM=1`
//! plays every room at a player's pace, as a run once in a while.
//!
//! Play both orders. Scout can tell Alice at the Barrow entrance or free
//! Bob before either cartographer hears the news.

use std::time::Instant;

use ambition_platformer2d::engine_core::AabbExt as _;
use ambition_platformer2d::engine_core::{Aabb, Vec2};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_content::gate_terminal::{ListRow, TerminalUi};
use ambition_platformer2d::world::rooms::{GateNetworkState, GatePortalPhases};
use bevy::prelude::{App, KeyCode, World};

use crate::a_playthrough_of_the_persistent_world::{go_route, live_room};
use crate::alices_reading_reaches_bob::{
    a_scene_holds, converse_walked, flag, tap, the_player_enters, ACCEPT_CHOICE, ALICE, BOB, MAP_CHOICE,
};
use crate::common::walk::{fight, the_player, through_the_raid, walk_through, walk_to, Keys, Press, Walker as _};
use crate::dev_checks::the_fantasy_country::{defeat_barrow_king, gate_stands, has_key, use_at};

const PLOUGH: &str = "hobford_plough";
const CLEARING: &str = "intro_gate_clearing";
const RING: &str = "hobford_gate_zone";
const TERMINAL: &str = "hobford_gate_terminal";
const STATION: &str = "frontier_siding_station";
const INN: &str = "frontier_lie_down_inn";
const WORKSHOP_TO_BOB: &[&str] = &["intro_woods", "intro_high_meadow", BOB];
const LANE_TO_HOBFORD: &[&str] = &["intro_woods", "intro_high_meadow", BOB, "intro_hobford"];
const HOBFORD_TO_BARROWS: &[&str] = &["hobford_east_farm", "intro_fell", "intro_moor", "intro_barrow"];

#[test]
#[ignore = "dev check: walk both return routes after changing the survey pass or the valley"]
fn the_survey_pass_opens_the_high_road() {
    fn walk_back(pass: bool, route: &[&str]) -> usize {
        let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
        save.set_flag("hobford_ga_survey_pass", pass);
        let mut sim = crate::the_gate_network::room_with(BOB, save);
        sim.world_mut().remove_resource::<ambition_content::content_watch::ContentSourceWatch>();
        sim.world_mut().remove_resource::<ambition_content::content_watch::YarnSourceWatch>();
        let bob = crate::alices_reading_reaches_bob::npc(sim.app_mut(), "npc_bob");
        let meet = sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(bob).unwrap().pos;
        let mut pad = crate::common::walk::Pad::new(&mut sim);
        crate::common::walk::the_designed_kit(&mut pad);
        walk_to(&mut pad, meet).expect("Scout can walk to the meeting place");
        route
            .iter()
            .map(|room| {
                // The pass is for the lift beside Bob. The climbs at the ends of
                // the meadow need no pass, and the first is far to the west.
                let leg = if *room == CLEARING {
                    crate::common::walk::walk_through_zone(&mut pad, room, "meadow_lift_up")
                } else {
                    walk_through(&mut pad, room)
                };
                leg.unwrap_or_else(|why| panic!("walking to {room}: {why}"))
            })
            .sum()
    }

    let road = walk_back(false, &["intro_high_meadow", "intro_woods", ALICE]);
    let shortcut = walk_back(true, &[CLEARING, "intro_high_meadow", "hobford_ga_viaduct", ALICE]);
    eprintln!("[walk] public road: {road} frames, high road: {shortcut} frames");
    assert!(shortcut < road, "the pass must shorten the trip home");
}

/// Use the same device path as play when recording with capture_native_audio.py.
fn review_audio(_app: &mut App) {
    #[cfg(all(feature = "audio", not(target_arch = "wasm32")))]
    if std::env::var_os("AMBITION_OPENING_AUDIO").is_some() {
        _app.insert_resource(ambition_platformer2d::audio::AudioOutputMode::Device);
    }
}

use crate::common::opening_review;

/// A new story game: the workshop, and only the kit Scout wakes with. The
/// inn and the West withhold no verb, so the bag must.
fn story_start(app: &mut App) {
    ambition_content::start_profile::apply(app, Some("story")).expect("the pack states the story start");
}

fn new_game() -> App {
    workshop(true)
}

pub(super) fn workshop(show_startup: bool) -> App {
    use ambition_app::app::{build_visible_app_with, StartRoomMustResolve, StartRoomOverride, VisibleRenderMode};

    let mut app = if let Some(dir) = opening_review::directory() {
        opening_review::app(dir, Some(ALICE), |app| {
            story_start(app);
            review_audio(app);
        })
    } else {
        let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, |app| {
            review_audio(app);
            story_start(app);
            app.insert_resource(StartRoomOverride(ALICE.into()));
            app.insert_resource(StartRoomMustResolve);
        });
        app.finish();
        app
    };
    if opening_review::directory().is_some() || std::env::var_os("AMBITION_OPENING_READ").is_some() {
        app.init_resource::<opening_review::Reader>();
        if show_startup {
            opening_review::watch_startup(&mut app);
        }
    }
    // Use one content generation from the workshop to the station.
    app.world_mut().remove_resource::<ambition_content::content_watch::ContentSourceWatch>();
    app.world_mut().remove_resource::<ambition_content::content_watch::YarnSourceWatch>();
    let mut app = the_player_enters(app, false);
    // God mode reads the bag as holding every item, which opens every verb.
    app.world_mut().resource_mut::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>().god_mode.enabled = false;
    app.update();
    assert_eq!(live_room(&mut app), ALICE, "a new game starts in the workshop");
    app
}

/// Run frames until `done`, pressing Space through each scene and talk
/// line that holds the player. False if `frames` pass first.
fn take_beats(app: &mut App, done: impl Fn(&App) -> bool, frames: usize) -> bool {
    for frame in 0..frames {
        if done(app) {
            return true;
        }
        if a_scene_holds(app) && frame % 10 == 0 {
            tap(app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    done(app)
}

fn cleared(world: &World, encounter: &str) -> bool {
    world.resource::<AmbitionGameSave>().data().encounter(encounter) == PersistedEncounterState::Cleared
}

/// The box of the loading zone `id` in the live room.
fn zone(world: &mut World, id: &str) -> Aabb {
    let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(world).cloned().expect("one live room");
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(world)
    .expect("the session keeps its room set");
    rooms.spec(&definition).loading_zones.iter().find(|zone| zone.id == id).map(|zone| zone.aabb)
        .unwrap_or_else(|| panic!("the live room has no zone `{id}`"))
}

/// The centre of the switch `id` in the live room.
fn switch_at(world: &mut World, id: &str) -> Vec2 {
    world
        .query::<(
            &ambition_platformer2d::interaction_runtime::switches::SwitchFeature,
            &ambition_platformer2d::engine_core::geometry::CenteredAabb,
        )>()
        .iter(world)
        .find(|(feature, _)| feature.activation.id == id)
        .map(|(_, aabb)| aabb.center)
        .unwrap_or_else(|| panic!("the live room has no switch `{id}`"))
}

fn subject(world: &mut World) -> ambition_platformer2d::platformer::lifecycle::LiveBodyId {
    let player = the_player(world);
    ambition_platformer2d::platformer::lifecycle::LiveBodyId::of_entity(world, player).expect("the player is live")
}

/// Walk to the switch `id` and press Interact until `done`.
pub(crate) fn press_until(app: &mut App, id: &str, done: impl Fn(&mut App) -> bool) {
    for _ in 0..6 {
        let at = switch_at(app.world_mut(), id);
        walk_to(&mut Keys::new(app), at).unwrap_or_else(|why| panic!("to the switch `{id}`: {why}"));
        tap(app, KeyCode::KeyF);
        for _ in 0..30 {
            app.update();
        }
        if done(app) {
            return;
        }
    }
    panic!("pressing `{id}` did not do what it should");
}

pub(crate) fn charge(app: &mut App, choices: &[&str]) -> Vec<String> {
    use crate::alices_reading_reaches_bob::{answer, dialog_active};
    use ambition_platformer2d::{interaction_runtime::PropTalk, world::rest_points::HealShrine};
    let world = app.world_mut();
    let at = world.query::<(&PropTalk, &HealShrine)>().iter(world)
        .find(|(talk, _)| talk.node == "intro_charger").expect("the workshop dock").1.pos;
    walk_to(&mut Keys::new(app), at).expect("reach the dock");
    tap(app, KeyCode::KeyF);
    for _ in 0..60 {
        app.update();
        if dialog_active(app) {
            return answer(app, "intro_charger", choices, &[]);
        }
    }
    panic!("the charger did not answer");
}

fn choose_terminal_row(app: &mut App, ring: &str, matches: impl Fn(&ListRow) -> bool) {
    use ambition_content::gate_network::{GateDirectoryResource, GateWordsResource};
    use ambition_platformer2d::world::rooms::{GateNetworkCatalog, GateRingPositions};

    let world = app.world_mut();
    let ui = world.query::<&TerminalUi>().iter(world).find(|ui| ui.ring.as_deref() == Some(ring))
        .expect("the gate terminal is open");
    let catalog = world.resource::<GateNetworkCatalog>();
    let words = &world.resource::<GateWordsResource>().0;
    let directory = &world.resource::<GateDirectoryResource>().0;
    let positions = world.resource::<GateRingPositions>();
    let save = world.resource::<AmbitionGameSave>().data();
    let known = ambition_content::gate_terminal::known_addresses(catalog, words, directory, positions, ring, |flag| save.flag(flag));
    let rows = ui.list(catalog, words, &directory.pages, world.resource::<GateNetworkState>(), &known);
    let index = rows.iter().position(matches).unwrap_or_else(|| panic!("the terminal has no such row: {rows:?}"));
    let from = ui.list_cursor;
    let key = if index < from { KeyCode::ArrowUp } else { KeyCode::ArrowDown };
    for _ in 0..from.abs_diff(index) {
        tap(app, key);
        app.update();
    }
    tap(app, KeyCode::Space);
    for _ in 0..6 {
        app.update();
    }
}

/// Dial `address` at the terminal of `ring`, close the panel, wait for the
/// ring, walk into it and press Interact until the room changes.
pub(crate) fn dial_and_go(app: &mut App, terminal: &str, ring: &str, address: &str) -> String {
    press_until(app, terminal, |app| {
        let subject = subject(app.world_mut());
        app.world().resource::<GateNetworkState>().terminals.get(&subject).map(String::as_str) == Some(ring)
    });
    for _ in 0..6 {
        app.update();
    }
    choose_terminal_row(app, ring, |row| matches!(row, ListRow::Dimension { id, .. } if id == "frontier"));
    choose_terminal_row(app, ring, |row| matches!(row, ListRow::Address { word, .. } if word == address));
    let subject = subject(app.world_mut());
    let report = app.world().resource::<GateNetworkState>().report_for(&subject, ring).cloned().expect("the dial is answered");
    assert!(report.outcome.is_ok(), "`{address}` answers from `{ring}`: {:?}", report.outcome.err().map(|why| why.kind()));
    for _ in 0..360 {
        if app.world().resource::<GatePortalPhases>().is_open(ring) {
            break;
        }
        app.update();
    }
    assert!(app.world().resource::<GatePortalPhases>().is_open(ring), "the ring `{ring}` opens");
    let from = live_room(app);
    let opening = zone(app.world_mut(), ring);
    walk_to(&mut Keys::new(app), opening.center()).unwrap_or_else(|why| panic!("into the ring `{ring}`: {why}"));
    for frame in 0..240 {
        if live_room(app) != from {
            break;
        }
        if frame % 10 == 0 {
            tap(app, KeyCode::KeyF);
        } else {
            app.update();
        }
    }
    for _ in 0..120 {
        app.update();
    }
    live_room(app)
}

/// Fight every foe of the live room that `foe` names until `done`.
fn fight_here(app: &mut App, foe: &[&str], done: impl Fn(&World) -> bool, rally: Vec2) {
    use ambition_platformer2d::characters::actor::CharacterForm;
    let foe: Vec<String> = foe.iter().map(|id| id.to_string()).collect();
    let room = live_room(app);
    fight(
        &mut Keys::new(app),
        |world, body| world.get::<CharacterForm>(body).is_some_and(|form| foe.iter().any(|id| id == form.id())),
        done,
        rally,
        crate::common::walk::FRAMES_FOR_A_ROOM * 2,
    )
    .unwrap_or_else(|why| panic!("the fight in `{room}`: {why}"));
}

/// [`go_route`], as a player who can die on the way: after a death the
/// player gets up at the last checkpoint, and the route goes on from the
/// room the body is in (from its start if that room is not on the route).
/// The walk does not fight what it meets on the way, so it dies more often
/// than a person who fights back; each setback is printed.
fn go_route_again_after_a_death(app: &mut App, rooms: &[&str]) {
    let mut route: Vec<String> = rooms.iter().map(|room| room.to_string()).collect();
    let mut next = 0;
    let mut deaths = 0;
    while next < route.len() {
        let target = route[next].clone();
        let walked = crate::common::walk::pass_through(&mut Keys::new(app), &target);
        for _ in 0..30 {
            app.update();
        }
        let here = live_room(app);
        if here == target {
            next += 1;
            continue;
        }
        deaths += 1;
        assert!(deaths <= 8, "the walk to `{target}` failed eight times; last: {walked:?}");
        eprintln!("[opening] back at `{here}` on the way to `{target}`; the route goes on from there");
        take_beats(app, |app| !a_scene_holds(app), 600);
        // On from where the death put the player: along the route if it is
        // on it, else by the room graph to the route's end.
        match route.iter().position(|room| *room == here) {
            Some(at) => next = at + 1,
            None => {
                route = rooms_from(app, &here, route.last().expect("a route has an end"));
                next = 0;
            }
        }
    }
}

/// The rooms from `from` to `to` by the room graph, `to` last.
fn rooms_from(app: &App, from: &str, to: &str) -> Vec<String> {
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(app.world())
    .expect("the session keeps its room set");
    let (Some(a), Some(b)) = (rooms.room_index_by_id(from), rooms.room_index_by_id(to)) else {
        panic!("`{from}` or `{to}` is not a room");
    };
    let hops = rooms.route(a, b).unwrap_or_else(|| panic!("no route of rooms from `{from}` to `{to}`"));
    hops.iter().map(|hop| rooms.spec_at(hop.to).expect("a hop's room is authored").id.clone()).collect()
}

/// A clock for the phases of one play, printed as each ends.
struct Phases(Instant);

impl Phases {
    /// Print the phase's end, with the player's health then: how much each
    /// part of the opening costs a player who fights back plainly.
    fn done(&self, app: &mut App, name: &str) {
        let player = the_player(app.world_mut());
        let health = app.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(player)
            .map(|health| format!("{}/{}", health.current(), health.max()));
        eprintln!("[opening] {name} at {:.0} s, health {}", self.0.elapsed().as_secs_f32(), health.unwrap_or_default());
    }
}

/// From the cart to the moment that Garrett greets Alice.
fn stop_the_practice_for_alice(app: &mut App) {
    if !crate::common::walk::walks_every_room() {
        crate::alices_reading_reaches_bob::hurry_unseen_travelers(app);
    }
    // Pressing through the opening accepts the practice. Scout stops it to
    // meet Alice, and Garrett comes over.
    assert!(take_beats(app, |app| flag(app, "intro_training_active") && !a_scene_holds(app), 60 * 40),
        "Scout leaves the cart");
    converse_walked(app, "npc_alice", &["We can stop here for now."]);
    assert!(take_beats(app, |app| flag(app, "intro_greeting_started") && !a_scene_holds(app), 60 * 20),
        "Garrett comes to meet Alice");
}

/// The first day and the night: the map errand, the
/// rest, the raid and Garrett's death. Scout is in the workshop at its end.
fn the_first_day_and_the_raid(app: &mut App, phases: &Phases, do_errand: bool) {
    stop_the_practice_for_alice(app);
    if do_errand {
        converse_walked(app, "npc_alice", &[ACCEPT_CHOICE]);
        go_route(app, WORKSHOP_TO_BOB);
        converse_walked(app, "npc_bob", &[MAP_CHOICE]);
        assert!(flag(app, "hobford_ga_survey_pass"));
        walk_through(&mut Keys::new(app), CLEARING).expect("Scout takes the freight lift from the meadow");
        go_route(app, &["intro_high_meadow", "hobford_ga_viaduct", ALICE]);
        converse_walked(app, "npc_alice", &["‹go›"]);
    } else {
        converse_walked(app, "npc_alice", &["Not today.", "I'll stay here today.", "‹go›"]);
    }
    assert!(flag(app, "intro_recharge_ready"));
    assert_eq!(crate::alices_reading_reaches_bob::bag(app, "fieldsurvey"), 1);
    assert_eq!(flag(app, "alice_errand_accepted"), do_errand);
    assert_eq!(flag(app, "bob_map_delivered"), do_errand);
    charge(app, &["Turn in for the night."]);
    assert!(flag(app, "intro_rest_requested"));
    phases.done(app, "the first day");

    through_the_raid(&mut Keys::new(app)).unwrap_or_else(|why| panic!("the raid: {why}"));
    assert!(take_beats(app, |app| flag(app, "intro_creator_dead") && !a_scene_holds(app), 60 * 120), "Garrett dies");
    phases.done(app, "the raid");
}

const VAULT: &str = "intro_barrow_tally_vault";
const WORKS: &str = "intro_barrow_wheelworks";
const RELIQUARY: &str = "intro_barrow_reliquary";
const TOMB: &str = "intro_barrow_royal_tomb";
const GAOL: &str = "intro_barrow_gaol";

/// Take the Barrow King's key ring through the normal dungeon route.
fn the_barrows(app: &mut App) {
    reach_the_seals(app);
    take_the_royal_key(app);
}

fn reach_the_seals(app: &mut App) {
    {
        let mut keys = Keys::new(app);
        walk_through(&mut keys, "intro_barrow_votive").expect("take the votive passage");
        walk_to(&mut keys, Vec2::new(840.0, 352.0)).expect("reach the warden's shelf");
        assert!(has_key(keys.world(), "barrowwardkey"), "the warden's key");
        walk_through(&mut keys, "intro_barrow").expect("back by the votive passage");
        walk_through(&mut keys, VAULT).expect("down to the seals");
        walk_through(&mut keys, WORKS).expect("into the wheelworks");
        use_at(&mut keys, 276.0, 512.0);
        use_at(&mut keys, 922.0, 512.0);
        use_at(&mut keys, 276.0, 512.0);
        walk_through(&mut keys, RELIQUARY).expect("over the high passage to the reliquary");
        walk_to(&mut keys, Vec2::new(302.0, 464.0)).expect("to the wardens");
    }
    fight_here(
        app,
        &["barrow_wight", "barrow_shambler", "barrow_crawler"],
        |world| cleared(world, "intro_barrow_reliquary_watch"),
        Vec2::new(302.0, 464.0),
    );
    {
        let mut keys = Keys::new(app);
        for _ in 0..20 {
            keys.step(Press::default());
        }
        use_at(&mut keys, 1488.0, 464.0);
        assert!(has_key(keys.world(), "barrowcrownkey"), "the crown key");
        walk_through(&mut keys, WORKS).expect("out of the reliquary");
        walk_through(&mut keys, VAULT).expect("both keys to the seals");
        assert!(!gate_stands(keys.world_mut(), "barrow_crown_seal"), "the crown seal opens");
    }
}

fn take_the_royal_key(app: &mut App) {
    let mut keys = Keys::new(app);
    walk_through(&mut keys, TOMB).expect("into the royal tomb");
    // The room's gates are built a few frames after the arrival.
    for _ in 0..30 {
        keys.step(Press::default());
    }
    defeat_barrow_king(&mut keys);
    walk_to(&mut keys, Vec2::new(1462.0, 432.0)).expect("to the key ring among the grave goods");
    for _ in 0..20 {
        keys.step(Press::default());
    }
    assert!(has_key(keys.world(), "barrowcryptkey"), "the king's key ring");
}

/// Give Bob time to finish his own survey before Scout wakes the King.
#[test]
#[ignore = "dev check: follow the survey into the tomb before the first night"]
fn bob_joins_the_early_fight_in_the_tomb() {
    let mut app = new_game();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    stop_the_practice_for_alice(&mut app);
    converse_walked(&mut app, "npc_alice", &[ACCEPT_CHOICE]);
    go_route(&mut app, WORKSHOP_TO_BOB);
    converse_walked(&mut app, "npc_bob", &[MAP_CHOICE]);
    go_route(&mut app, &["intro_hobford"]);
    go_route_again_after_a_death(&mut app, HOBFORD_TO_BARROWS);
    reach_the_seals(&mut app);
    assert!(take_beats(&mut app, |app| flag(app, "bob_reached_royal_tomb"), 60 * 60 * 4),
        "Bob follows Scout through the open seals");
    take_the_royal_key(&mut app);
    assert!(flag(&app, "bob_fought_the_king"));
    assert!(!flag(&app, "intro_rest_requested") && !flag(&app, "bob_cage_unlocked"));
}

/// Free Bob. The reunion and the passage offer take place at the inn.
fn the_cage_and_back_to_the_gate(app: &mut App, phases: &Phases, report_at_inn: bool) {
    go_route(app, &[VAULT, GAOL]);
    converse_walked(app, "npc_bob", &["‹unlock the cell›"]);
    assert!(take_beats(app, |app| flag(app, "bob_freed") && !a_scene_holds(app), 60 * 60), "the cell is open");
    phases.done(app, "the crypt");
    go_route_again_after_a_death(app, &[
        VAULT, "intro_barrow", "intro_moor", "intro_fell", "hobford_east_farm", "intro_hobford", PLOUGH,
    ]);
    assert!(take_beats(app, |app| flag(app, "intro_reunited"), 60 * 60 * 10), "both cartographers come home");

    if report_at_inn {
        assert!(!flag(app, "knows.npc_alice.dennis") && !flag(app, "knows.npc_bob.dennis"));
        let lines = converse_walked(app, "npc_alice", &["Garrett is dead."]);
        assert!(lines.iter().any(|line| line.contains("I was only just there.")), "both get the news: {lines:?}");
        assert_eq!(crate::alices_reading_reaches_bob::bag(app, "fieldsurvey"), 1);
    } else {
        converse_walked(app, "npc_alice", &[]);
    }
    assert!(flag(app, "knows.npc_alice.dennis") && flag(app, "knows.npc_bob.dennis"));
    assert!(flag(app, "intro_cartographers_informed") && !flag(app, "intro_departure_begun"));
    assert!(take_beats(app, |app| flag(app, "intro_cartographers_departure_sent"), 60 * 20));

    go_route_again_after_a_death(app, &["intro_hobford", BOB, "intro_high_meadow", CLEARING]);
    phases.done(app, "back at the gate");
    assert!(
        take_beats(app, |app| flag(app, "alice_at_the_gate") && flag(app, "bob_at_the_gate"), 60 * 60 * 10),
        "both cartographers walk to the gate before Scout decides"
    );
    assert!(flag(app, "bob_back_at_the_plough"));
    converse_walked(app, "npc_alice", &["Not yet."]);
    assert!(flag(app, "intro_departure_deferred") && !flag(app, "intro_departure_begun"));
    converse_walked(app, "npc_alice", &["I'll come."]);
    phases.done(app, "they are at the gate");
}

/// Play the bear encounter and ring transit, then find the cartographers at the inn.
fn the_departure(app: &mut App, phases: &Phases) {
    assert!(flag(app, "intro_departure_begun"), "Scout goes with them");
    assert!(
        take_beats(app, |app| flag(app, "intro_bear_fight_begun") && !a_scene_holds(app), 60 * 60),
        "the bear falls and goes for Scout"
    );
    repel_bear(app);
    phases.done(app, "the bear");

    // The smashed dial keeps only SIDING; at Halfway Siding they walk to the
    // inn, and Scout follows them there.
    assert_eq!(dial_and_go(app, TERMINAL, RING, "SIDING"), STATION);
    // Follow the travelers while the street is live. Each has a separate walk.
    assert!(take_beats(app, |app| flag(app, "intro_siding_walk_begun") && !a_scene_holds(app), 60 * 60),
        "the travelers leave the station");
    go_route(app, &["frontier_siding_street", INN]);
    assert!(take_beats(app, |app| flag(app, "intro_arrived_siding") && flag(app, "intro_bob_at_the_inn"), 60 * 180),
        "both travelers reach the inn");
    let lines = converse_walked(app, "npc_alice", &["I'll wait with you."]);
    assert!(lines.iter().any(|line| line.contains("about an hour before we can face another gate")), "Alice at the inn: {lines:?}");
    phases.done(app, "the inn");

    // A stable state: out to the street and back, they are still there.
    go_route(app, &["frontier_siding_street", INN]);
    crate::alices_reading_reaches_bob::npc(app, "npc_alice");
    crate::alices_reading_reaches_bob::npc(app, "npc_bob");
    assert_eq!(
        ["intro_creator_dead", "bob_freed", "knows.npc_alice.dennis",
            "intro_departure_begun", "hobford_dial_smashed", "intro_departed", "intro_arrived_siding"]
            .map(|id| flag(app, id)),
        [true; 7],
        "each fact of the opening's chronology is in the save"
    );
    phases.done(app, "done");
}

fn reopen_inn(mut app: App) {
    use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
    use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};

    let (root, written) = crate::a_playthrough_of_the_persistent_world::the_save_file(&mut app);
    assert_eq!(written.checkpoint().unwrap().room_id, INN);
    drop(app);

    let mut restored = if let Some(dir) = opening_review::directory() {
        opening_review::app(dir, None, story_start)
    } else {
        let mut restored = build_visible_app_with(VisibleRenderMode::NoWindow, true, story_start);
        restored.finish();
        restored
    };
    restored.insert_resource(root);
    restored.update();
    assert_eq!(restored.world().resource::<AmbitionGameSave>().data(), &written);
    restored.world_mut().write_message(ShellCommand::ReplaceWith {
        route: ShellRouteId::new("ambition_gameplay"),
        request: None,
    });
    crate::common::step_until_route_is_active_and_settled(&mut restored, "ambition_gameplay");
    restored.world_mut().resource_mut::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>().god_mode.enabled = false;
    restored.update();
    assert_eq!(live_room(&mut restored), INN);
    for id in ["npc_bob", "npc_alice"] {
        crate::alices_reading_reaches_bob::npc(&mut restored, id);
    }
    assert!(!a_scene_holds(&restored));
    if opening_review::directory().is_some() {
        for _ in 0..120 { restored.update(); }
    }
}

/// Deliver the map and tell Alice at the inn before freeing Bob.
/// The opening ends with Scout, Alice and Bob at the Lie-Down Inn.
#[test]
#[ignore = "dev check: change any room, talk, scene or fight of the opening (Level Zero)"]
fn the_opening_is_played_from_the_cart_to_the_inn() {
    let phases = Phases(Instant::now());
    let mut app = new_game();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    the_first_day_and_the_raid(&mut app, &phases, true);

    go_route(&mut app, LANE_TO_HOBFORD);
    go_route(&mut app, &[PLOUGH]);
    // The inn withholds no verb, so this is the bag's answer.
    let scout = the_player(app.world_mut());
    let kit = app.world().get::<ambition_platformer2d::engine_core::BodyAbilities>(scout).expect("Scout's abilities").abilities;
    assert!(!kit.dash && !kit.blink && !kit.double_jump, "the story start lends no later move: {kit:?}");
    assert!(!flag(&app, "intro_alice_search_begun"));
    let lines = converse_walked(&mut app, "npc_alice", &["Garrett is dead."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it at the inn: {lines:?}");
    go_route(&mut app, &["intro_hobford"]);
    go_route_again_after_a_death(&mut app, HOBFORD_TO_BARROWS);
    assert!(take_beats(&mut app, |app| flag(app, "alice_reached_barrow"), 60 * 60 * 8), "Alice reaches the Barrow");
    go_route(&mut app, &[VAULT]);
    for gate in ["barrow_bronze_seal", "barrow_crown_seal"] {
        assert!(gate_stands(app.world_mut(), gate), "{gate} still blocks the tomb");
    }
    go_route(&mut app, &[GAOL]);
    assert!(take_beats(&mut app, |app| flag(app, "alice_found_bob"), 60 * 60 * 3), "Alice reaches the bars");
    converse_walked(&mut app, "npc_alice", &[]);
    converse_walked(&mut app, "npc_bob", &["Why did he lock you up?"]);
    assert!(!flag(&app, "bob_cage_unlocked"), "Bob still needs the King's key");
    phases.done(&mut app, "Alice at the cell");
    go_route(&mut app, &[VAULT, "intro_barrow"]);

    the_barrows(&mut app);
    phases.done(&mut app, "the king");
    the_cage_and_back_to_the_gate(&mut app, &phases, false);
    the_departure(&mut app, &phases);
    reopen_inn(app);
}

/// Scout frees Bob before either cartographer hears the news.
#[test]
#[ignore = "dev check: change any room, talk, scene or fight of the opening (Level Zero)"]
fn the_opening_is_played_the_barrows_first() {
    let phases = Phases(Instant::now());
    let mut app = new_game();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    the_first_day_and_the_raid(&mut app, &phases, false);

    go_route(&mut app, LANE_TO_HOBFORD);
    go_route_again_after_a_death(&mut app, HOBFORD_TO_BARROWS);
    phases.done(&mut app, "the moor");

    the_barrows(&mut app);
    phases.done(&mut app, "the king");
    the_cage_and_back_to_the_gate(&mut app, &phases, true);
    the_departure(&mut app, &phases);
    reopen_inn(app);
}

/// Start at the decision to rest. Keep the normal raid inputs and camera.
#[test]
#[ignore = "dev check: record the workshop fight and the farewell"]
fn scout_defends_the_workshop_at_night() {
    let mut app = workshop(false);
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(crate::common::walk::REST_REQUESTED, true);
    let hens = |app: &mut App| app.world_mut().query::<&ambition_platformer2d::characters::actor::CharacterForm>().iter(app.world()).filter(|form| form.id() == "farm_hen").count();
    assert_eq!(hens(&mut app), 2, "the hens are in the yard on the first day");
    through_the_raid(&mut Keys::new(&mut app)).expect("Scout fights off the raid");
    assert_eq!(hens(&mut app), 0, "no hen walks through Garrett's last scene");
    assert!(take_beats(&mut app, |app| flag(app, "intro_creator_fragment_seen"), 60 * 120));
    assert!(flag(&app, "intro_dennis_wounded") && flag(&app, "intro_case_in_transit"));
}

/// Start with the two travelers at the office. Play the fight with normal inputs.
#[test]
#[ignore = "dev check: plays the encounter on the shipped simulation"]
fn the_party_drives_off_the_bear() {
    use crate::alices_reading_reaches_bob::run_line;
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use crate::the_barrow_king_keeps_a_cartographer::set_flags;
    use ambition_platformer2d::characters::control::PlayerSlot;

    let app = if let Some(dir) = opening_review::directory() {
        let mut app = opening_review::app(dir, Some(crate::common::SANDBOX_HUB), review_audio);
        app.init_resource::<opening_review::Reader>();
        app
    } else {
        let mut app = ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, |app| {
            review_audio(app);
            crate::common::in_the_sandbox_hub(app);
        });
        app.finish();
        app
    };
    let mut app = the_player_enters(app, false);
    let body = primary_body(&mut app);
    run_line(&mut app, "actor.stage_offscreen npc_alice intro_gate_clearing alice_gate_wait");
    run_line(&mut app, "actor.stage_offscreen npc_bob intro_gate_clearing bob_gate_wait");
    set_flags(&mut app, &[
        "intro_creator_dead", "bob_freed", "knows.npc_alice.dennis", "knows.npc_bob.dennis",
        "intro_cartographers_informed", "intro_cartographers_departure_sent",
        "alice_at_the_gate", "bob_at_the_gate", "intro_departure_begun",
    ]);
    cross(&mut app, body, PlayerSlot(0), CLEARING);
    assert!(take_beats(&mut app, |app| flag(app, "intro_bear_fight_begun") && !a_scene_holds(app), 600));
    assert!(flag(&app, "hobford_dial_smashed"));
    // In ordinary play Scout has just spoken to Alice at the office.
    crate::alices_reading_reaches_bob::put_body_at(&mut app, body, Vec2::new(1112.0, 648.0));
    let attackers = repel_bear(&mut app);
    for member in ["player_robot_v3", "npc_alice", "npc_bob"] {
        assert!(attackers.iter().any(|id| id == member), "{member} must land a blow alongside {attackers:?}");
    }
    assert!(flag(&app, "gate.known.SIDING"));
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
    let world = app.world_mut();
    use ambition_platformer2d::combat::targeting::MatchTeam;
    let mut members = world.query::<(&CharacterForm, &MatchTeam)>();
    assert!(!members.iter(world).any(|(form, _)| matches!(form.id(), "player_robot_v3" | "npc_bob" | "npc_alice")));
    use ambition_platformer2d::damage::wounds::WoundedBy;
    use ambition_platformer2d::platformer::sim_id::SimId;
    let scout = world.get::<SimId>(body).unwrap().clone();
    let mut cast = world.query::<(&CharacterForm, &BodyHealth, Option<&WoundedBy>)>();
    for ally in ["npc_alice", "npc_bob"] {
        let (_, hp, wounds) = cast.iter(world).find(|(form, ..)| form.id() == ally).unwrap();
        assert!(hp.alive(), "{ally} survived");
        assert!(!wounds.is_some_and(|record| record.by(&scout)), "Scout struck {ally}");
    }
    assert!(!cast.iter(world).any(|(form, ..)| form.id() == "npc_bear_mauler"));
}

fn repel_bear(app: &mut App) -> Vec<String> {
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
    use ambition_platformer2d::damage::wounds::WoundedBy;
    use ambition_platformer2d::platformer::sim_id::SimId;

    fight_here(
        app,
        &["npc_bear_mauler"],
        |world| world.resource::<AmbitionGameSave>().data().flag("intro_bear_retreating"),
        Vec2::new(1900.0, 672.0),
    );
    let world = app.world_mut();
    let mut cast = world.query::<(&CharacterForm, &SimId, &BodyHealth, Option<&WoundedBy>)>();
    let bear = cast.iter(world).find(|(form, ..)| form.id() == "npc_bear_mauler").unwrap();
    let mut attackers = Vec::new();
    for (form, id, health, wounds) in cast.iter(world) {
        if matches!(form.id(), "npc_bear_mauler" | "npc_alice" | "npc_bob" | "player_robot_v3") {
            eprintln!("[opening] {} at retreat, {} HP, hit by {wounds:?}", form.id(), health.current());
            if bear.3.is_some_and(|record| record.by(id)) {
                attackers.push(form.id().to_owned());
            }
        }
    }
    assert!(take_beats(app, |app| flag(app, "intro_bear_runs_seen") && !a_scene_holds(app), 60 * 60), "the bear leaves the clearing");
    attackers
}
