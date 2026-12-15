//! LEVEL ZERO, PLAYED THROUGH: the whole opening in the shipped App, from
//! the charging cart in the workshop to the Lie-Down Inn at Halfway Siding,
//! by the player's own keys. Each talk is walked to and answered by its menu
//! (`converse_walked`), and each fight is fought (`common::walk::fight`).
//! Nothing writes a story fact, and no room is entered but by its exit.
//!
//! The one exception is the gate terminal: its requests are host intents, as
//! the terminal panel writes them (`write_host_intent`), the same as the
//! gate network's tests.
//!
//! By default the play is short-cut where it would only repeat a room's
//! own walked check: between the beats, the player is put beside each exit
//! and crosses by keys (`common::walk::pass_through`), and an unseen
//! traveler walks its legs faster (`hurry_unseen_travelers`). The talks,
//! fights, keys and scenes are played as before. `AMBITION_WALK_EVERY_ROOM=1`
//! plays every room at a player's pace, as a run once in a while.
//!
//! Two orders are played. The Plough first: Alice hears the news from Scout
//! and asks Scout to find Bob; Scout takes the camp fight at the freight
//! siding (the revenge branch), goes through the Barrows to the king and
//! Bob's cell, and comes back to the gate clearing: Bob has walked home to Alice
//! at the Plough, and they wait there for Scout. The Barrows first: Scout
//! crosses the siding on the gantry over the camp, tells Bob in his cell,
//! and Bob tells Alice when he gets home.

use std::time::Instant;

use ambition_platformer2d::engine_core::AabbExt as _;
use ambition_platformer2d::engine_core::{Aabb, Vec2};
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_platformer2d::world::rooms::{GateNetworkState, GatePortalPhases, GateTerminalAction, GateTerminalIntent};
use bevy::prelude::{App, KeyCode, World};

use crate::a_playthrough_of_the_persistent_world::{go_route, go_through, live_room, ROUTE_TO_ALICE};
use crate::alices_reading_reaches_bob::{
    a_scene_holds, converse_walked, flag, tap, the_shipped_session, ACCEPT_CHOICE, ALICE, BOB, MESSAGE_CHOICE,
};
use crate::common::walk::{fight, the_player, through_the_raid, walk_through, walk_to, Keys, Press, Walker as _};
use crate::dev_checks::the_fantasy_country::{defeat_barrow_king, gate_stands, has_key, use_at};

const PLOUGH: &str = "hobford_plough";
const CLEARING: &str = "intro_gate_clearing";
const YARD: &str = "intro_freight_yard";
const RING: &str = "hobford_gate_zone";
const TERMINAL: &str = "hobford_gate_terminal";
const STATION: &str = "frontier_siding_station";
const INN: &str = "frontier_lie_down_inn";
/// From the Plough out to the gate clearing.
const PLOUGH_TO_CLEARING: &[&str] = &["intro_hobford", "intro_woods", "intro_high_meadow", CLEARING];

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
fn press_until(app: &mut App, id: &str, done: impl Fn(&mut App) -> bool) {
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

/// Send one request to the open terminal of `ring`, as its panel does.
fn ask(app: &mut App, ring: &str, action: GateTerminalAction) {
    let subject = subject(app.world_mut());
    ambition_platformer2d::platformer::host_intents::write_host_intent(
        app.world_mut(),
        GateTerminalIntent { subject, ring: ring.to_string(), action },
    );
    for _ in 0..3 {
        app.update();
    }
}

/// Dial `address` at the terminal of `ring`, close the panel, wait for the
/// ring, walk into it and press Interact until the room changes.
fn dial_and_go(app: &mut App, terminal: &str, ring: &str, address: &str) -> String {
    press_until(app, terminal, |app| {
        let subject = subject(app.world_mut());
        app.world().resource::<GateNetworkState>().terminals.get(&subject).map(String::as_str) == Some(ring)
    });
    let chevrons = app.world().resource::<ambition_content::gate_network::GateWordsResource>().0.spell(address)
        .unwrap_or_else(|letter| panic!("`{address}` has '{letter}', on no chevron"));
    ask(app, ring, GateTerminalAction::Dial(chevrons));
    let subject = subject(app.world_mut());
    let report = app.world().resource::<GateNetworkState>().report_for(&subject, ring).cloned().expect("the dial is answered");
    assert!(report.outcome.is_ok(), "`{address}` answers from `{ring}`: {:?}", report.outcome.err().map(|why| why.kind()));
    ask(app, ring, GateTerminalAction::Close);
    for _ in 0..360 {
        if app.world().resource::<GatePortalPhases>().allows_traversal(ring) {
            break;
        }
        app.update();
    }
    assert!(app.world().resource::<GatePortalPhases>().allows_traversal(ring), "the ring `{ring}` opens");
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

/// Walk to the lever `id` and press Interact until `flag` is set.
fn pull(app: &mut App, id: &str, fact: &str) {
    press_until(app, id, |app| flag(app, fact));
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

/// The first day and the night: Alice's errand, the message to Bob, the
/// rest, the raid and Garrett's death. Scout is in the workshop at its end.
fn the_first_day_and_the_raid(app: &mut App, phases: &Phases) {
    // Alice walks up from the Plough unseen: the play does not wait for her
    // at a player's pace (`AMBITION_WALK_EVERY_ROOM` keeps it).
    if !crate::common::walk::walks_every_room() {
        crate::alices_reading_reaches_bob::hurry_unseen_travelers(app);
    }
    go_route(app, ROUTE_TO_ALICE);
    converse_walked(app, "npc_alice", &[ACCEPT_CHOICE]);
    go_through(app, BOB);
    converse_walked(app, "npc_bob", &[MESSAGE_CHOICE]);
    assert!(flag(app, "bob_message_delivered"), "the message reached Bob");
    go_through(app, ALICE);
    converse_walked(app, "npc_creator", &["Ignore Garrett.", "Ignore Garrett again."]);
    converse_walked(app, "npc_creator", &["I'd like to rest."]);
    phases.done(app, "the first day");

    through_the_raid(&mut Keys::new(app)).unwrap_or_else(|why| panic!("the raid: {why}"));
    assert!(take_beats(app, |app| flag(app, "intro_creator_dead") && !a_scene_holds(app), 60 * 120), "Garrett dies");
    phases.done(app, "the raid");
}

/// Across the freight yard on the loading gantry, over the goblin camp, and
/// down the drove road to the fell. The foreman does not see Scout.
fn over_the_camp(app: &mut App) {
    {
        let mut keys = Keys::new(app);
        walk_to(&mut keys, Vec2::new(240.0, 344.0 - 24.0)).expect("up the gantry's west steps");
        // The route graph plans a walk by the floor; a player keeps to the deck.
        for frame in 0..900 {
            let player = the_player(keys.world_mut());
            let at = keys.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(player).expect("Scout has a body").pos;
            if at.x >= 1600.0 {
                break;
            }
            let hop = frame < 20;
            keys.step(Press { axis: 1.0, jump_pressed: hop && frame % 10 == 0, jump_held: hop, ..Press::default() });
        }
        walk_through(&mut keys, "intro_fell").expect("down the drove road to the fell");
    }
    assert!(!flag(app, "foreman_siding_seen"), "the foreman did not see Scout");
    assert!(!cleared(app.world(), "intro_freight_yard_fight"), "the camp was not fought");
}

const VAULT: &str = "intro_barrow_tally_vault";
const WORKS: &str = "intro_barrow_wheelworks";
const RELIQUARY: &str = "intro_barrow_reliquary";
const TOMB: &str = "intro_barrow_royal_tomb";
const GAOL: &str = "intro_barrow_gaol";

/// The Barrows, from the mound to the king's key ring: the warden's key, the
/// wheels, the reliquary's crown key, the royal tomb and the king. With
/// `tell_bob`, Scout first goes into the king's gaol (its door is past the
/// crown seal), talks to Bob in his cell and tells him of Garrett.
fn the_barrows(app: &mut App, tell_bob: bool) {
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
    if tell_bob {
        go_route(app, &[GAOL]);
        let lines = converse_walked(app, "npc_bob", &["Garrett is dead.", "Raiders. In the night."]);
        assert!(lines.iter().any(|line| line.contains("She has to hear it from one of us.")), "Bob hears it: {lines:?}");
        assert!(flag(app, "bob_knows_dennis") && flag(app, "bob_met_in_crypt"), "Bob met and told");
        go_route(app, &[VAULT]);
    }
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

/// The cell, and the way back: Bob walks out by himself. If Scout told Alice
/// that Bob was missing, she waits at the gate clearing, on his way home,
/// and they meet there; if not, they meet at the Plough and go to the gate
/// together. Scout walks back the way Scout came, to the gate.
fn the_cage_and_back_to_the_gate(app: &mut App, phases: &Phases) {
    go_route(app, &[VAULT, GAOL]);
    converse_walked(app, "npc_bob", &["‹unlock the cell›"]);
    // His walk to the gate is seven rooms, unseen (the play hurries them
    // from its start, `the_first_day_and_the_raid`).
    assert!(take_beats(app, |app| flag(app, "bob_freed") && !a_scene_holds(app), 60 * 60), "Bob walks out");
    phases.done(app, "the cage");
    go_route_again_after_a_death(app, &[VAULT, "intro_barrow", "intro_moor", "intro_fell", YARD, CLEARING]);
    phases.done(app, "back at the gate");
    assert!(
        take_beats(app, |app| flag(app, "alice_at_the_gate") && flag(app, "bob_at_the_gate"), 60 * 60 * 10),
        "Bob walked to the gate, where Alice waits"
    );
    // The reunion is a world scene: it starts a few frames after both are there.
    assert!(take_beats(app, |app| flag(app, "intro_reunited"), 60 * 10), "they met");
    // Alice waits at the gate only when Scout told her Bob was missing; when
    // nobody told her, Bob walks home to the Plough, they meet there, and go
    // to the gate together.
    let met_at_the_gate = flag(app, "alice_waits_at_the_gate");
    assert_eq!(flag(app, "bob_back_at_the_plough"), !met_at_the_gate, "they met at the gate exactly when Alice waited there");
    phases.done(app, "they are at the gate");
}

/// From the talk at the gate to a stable state at the inn: Alice asks
/// Scout to come, "I'll come." sets them off, the bear falls on the dial,
/// Halfway Siding, the inn, and out to the street and back. `told` is a
/// line Alice says in the talk.
fn the_departure(app: &mut App, phases: &Phases, told: &str) {
    let lines = converse_walked(app, "npc_alice", &["I'll come."]);
    assert!(lines.iter().any(|line| line.contains(told)), "Alice at the gate: {lines:?}");
    assert!(flag(app, "intro_departure_agreed"), "Scout goes with them");
    assert!(
        take_beats(app, |app| flag(app, "intro_bear_fight_begun") && !a_scene_holds(app), 60 * 60),
        "the bear falls and goes for Scout"
    );
    // The bear fights until it is hurt to half its health, then runs.
    fight_here(
        app,
        &["npc_bear_mauler"],
        |world| world.resource::<AmbitionGameSave>().data().flag("hobford_dial_smashed"),
        Vec2::new(1900.0, 672.0),
    );
    assert!(take_beats(app, |app| flag(app, "hobford_dial_smashed") && !a_scene_holds(app), 60 * 60), "the bear smashes the dial");
    phases.done(app, "the bear");

    // The smashed dial keeps only SIDING; at Halfway Siding they walk to the
    // inn, and Scout follows them there.
    assert_eq!(dial_and_go(app, TERMINAL, RING, "SIDING"), STATION);
    assert!(take_beats(app, |app| flag(app, "intro_arrived_siding") && !a_scene_holds(app), 60 * 60), "they reach the inn");
    go_route(app, &["frontier_siding_street", INN]);
    let lines = converse_walked(app, "npc_alice", &["I'll wait with you."]);
    assert!(lines.iter().any(|line| line.contains("about an hour before we can face another gate")), "Alice at the inn: {lines:?}");
    phases.done(app, "the inn");

    // A stable state: out to the street and back, they are still there.
    go_route(app, &["frontier_siding_street", INN]);
    crate::alices_reading_reaches_bob::npc(app, "npc_alice");
    crate::alices_reading_reaches_bob::npc(app, "npc_bob");
    assert_eq!(
        ["alice_errand_accepted", "bob_message_delivered", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
            "intro_departure_agreed", "hobford_dial_smashed", "intro_departed", "intro_arrived_siding"]
            .map(|id| flag(app, id)),
        [true; 9],
        "each fact of the opening's chronology is in the save"
    );
    phases.done(app, "done");
}

/// ⭐ THE OPENING, PLAYED FROM THE CART TO THE INN, the Plough first. Each
/// fact the opening's chronology names (`docs/planning/game/level-1.md`) is
/// written by the play itself, in order, and the opening ends with Scout,
/// Alice and Bob at the Lie-Down Inn.
#[test]
#[ignore = "dev check: change any room, talk, scene or fight of the opening (Level Zero)"]
fn the_opening_is_played_from_the_cart_to_the_inn() {
    let phases = Phases(Instant::now());
    let mut app = the_shipped_session();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    the_first_day_and_the_raid(&mut app, &phases);

    // The morning: the Plough, where Alice hears it from Scout.
    go_route(&mut app, &[BOB, "intro_millstream", "intro_hobford", PLOUGH]);
    let lines = converse_walked(&mut app, "npc_alice", &["Garrett is dead.", "I'll find him."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it: {lines:?}");
    phases.done(&mut app, "the Plough");

    // Out to the gate: the barrier, then the camp at the siding (the revenge
    // branch: the fight), and up the fell to the moor.
    go_route_again_after_a_death(&mut app, PLOUGH_TO_CLEARING);
    pull(&mut app, "hobford_barrier_lever", "hobford_barrier_lifted");
    for _ in 0..30 {
        app.update();
    }
    go_through(&mut app, YARD);
    let rally = Vec2::new(472.0, 512.0 - 24.0);
    let _ = walk_to(&mut Keys::new(&mut app), rally);
    fight_here(&mut app, &["npc_lab_raider", "npc_goblin_bruiser", "npc_goblin_scavenger"], |world| cleared(world, "intro_freight_yard_fight"), rally);
    phases.done(&mut app, "the camp fight");
    go_route_again_after_a_death(&mut app, &["intro_fell", "intro_moor", "intro_barrow"]);
    phases.done(&mut app, "the moor");

    the_barrows(&mut app, false);
    phases.done(&mut app, "the king");
    the_cage_and_back_to_the_gate(&mut app, &phases);
    the_departure(&mut app, &phases, "You got him out.");
}

/// ⭐ THE OPENING, THE BARROWS FIRST. After the raid Scout does not go to the
/// Plough: Scout crosses the freight yard on the gantry over the goblin camp
/// (the camp is not fought), finds Bob in his cage and tells him of Garrett,
/// takes the king's key ring and lets him out. Bob tells Alice when he
/// gets home, and at the gate she asks Scout to come home with them.
#[test]
#[ignore = "dev check: change any room, talk, scene or fight of the opening (Level Zero)"]
fn the_opening_is_played_the_barrows_first_over_the_camp() {
    let phases = Phases(Instant::now());
    let mut app = the_shipped_session();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));
    the_first_day_and_the_raid(&mut app, &phases);

    go_route(&mut app, &[BOB, "intro_millstream", "intro_hobford"]);
    go_route_again_after_a_death(&mut app, &PLOUGH_TO_CLEARING[1..]);
    pull(&mut app, "hobford_barrier_lever", "hobford_barrier_lifted");
    for _ in 0..30 {
        app.update();
    }
    go_through(&mut app, YARD);
    over_the_camp(&mut app);
    phases.done(&mut app, "over the camp");
    go_route_again_after_a_death(&mut app, &["intro_moor", "intro_barrow"]);
    phases.done(&mut app, "the moor");

    the_barrows(&mut app, true);
    phases.done(&mut app, "the king");
    the_cage_and_back_to_the_gate(&mut app, &phases);
    assert!(flag(&app, "intro_bob_told_alice"), "Bob told Alice when he got home; Scout did not");
    assert!(!cleared(app.world(), "intro_freight_yard_fight"), "the camp is still there");
    the_departure(&mut app, &phases, "Bob told me.");
}
