//! LEVEL ZERO, PLAYED THROUGH: the whole opening in the shipped App, from
//! the charging cart in the workshop to the Lie-Down Inn at Halfway Siding,
//! by the player's own keys. Each room is walked (`common::walk`), each talk
//! is walked to and answered by its menu (`converse_walked`), and each fight
//! is fought (`common::walk::fight`). Nothing puts the body in a room or
//! writes a story fact.
//!
//! The one exception is the gate terminal: its requests are host intents, as
//! the terminal panel writes them (`write_host_intent`), the same as the
//! gate network's tests.
//!
//! The order is the Plough first: Alice hears the news from Scout and asks
//! Scout to find Bob; Scout takes the camp fight at the freight siding (the
//! revenge branch), goes through the Barrows to the king and the cage, and
//! comes back to the Plough, where Bob is.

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
    let mut next = 0;
    let mut deaths = 0;
    while next < rooms.len() {
        let target = rooms[next];
        let walked = walk_through(&mut Keys::new(app), target);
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
        next = rooms.iter().position(|room| *room == here).map_or(0, |at| at + 1);
    }
}

/// ⭐ THE OPENING, PLAYED FROM THE CART TO THE INN. Each fact the opening's
/// chronology names (`docs/planning/game/level-1.md`) is written by the play
/// itself, in order, and the opening ends with Scout, Alice and Bob at the
/// Lie-Down Inn.
#[test]
#[ignore = "dev check: change any room, talk, scene or fight of the opening (Level Zero)"]
fn the_opening_is_played_from_the_cart_to_the_inn() {
    let started = Instant::now();
    let phase = |name: &str| eprintln!("[opening] {name} at {:.0} s", started.elapsed().as_secs_f32());
    let mut app = the_shipped_session();
    crate::common::walk::the_designed_kit(&mut Keys::new(&mut app));

    // The first day: Alice's errand, the message to Bob, the rest.
    go_route(&mut app, ROUTE_TO_ALICE);
    converse_walked(&mut app, "npc_alice", &[ACCEPT_CHOICE]);
    go_through(&mut app, BOB);
    converse_walked(&mut app, "npc_bob", &[MESSAGE_CHOICE]);
    assert!(flag(&app, "bob_message_delivered"), "the message reached Bob");
    go_through(&mut app, ALICE);
    converse_walked(&mut app, "npc_creator", &["I don't need a lesson.", "I'd like to rest."]);
    phase("the first day");

    // The night: the raid, and Dennis's death.
    through_the_raid(&mut Keys::new(&mut app)).unwrap_or_else(|why| panic!("the raid: {why}"));
    assert!(take_beats(&mut app, |app| flag(app, "intro_creator_dead") && !a_scene_holds(app), 60 * 120), "Dennis dies");
    phase("the raid");

    // The morning: the Plough, where Alice hears it from Scout.
    go_route(&mut app, &[BOB, "intro_millstream", "intro_hobford", PLOUGH]);
    let lines = converse_walked(&mut app, "npc_alice", &["Dennis is dead.", "I'll find him."]);
    assert!(lines.iter().any(|line| line.contains("I was only just there.")), "Alice hears it: {lines:?}");
    phase("the Plough");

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
    fight_here(&mut app, &["npc_lab_raider", "npc_goblin_bruiser"], |world| cleared(world, "intro_freight_yard_fight"), rally);
    phase("the camp fight");
    go_route_again_after_a_death(&mut app, &["intro_fell", "intro_moor", "intro_barrow"]);
    phase("the moor");

    // The Barrows: the warden's key, the wheels, the reliquary's crown key,
    // the king, and the crypt key behind his grille.
    const VAULT: &str = "intro_barrow_tally_vault";
    const WORKS: &str = "intro_barrow_wheelworks";
    const RELIQUARY: &str = "intro_barrow_reliquary";
    const TOMB: &str = "intro_barrow_royal_tomb";
    {
        let mut keys = Keys::new(&mut app);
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
        let guard_approach = Vec2::new(302.0, 464.0);
        walk_to(&mut keys, guard_approach).expect("to the wardens");
    }
    fight_here(
        &mut app,
        &["barrow_wight", "barrow_shambler", "barrow_crawler"],
        |world| cleared(world, "intro_barrow_reliquary_watch"),
        Vec2::new(302.0, 464.0),
    );
    {
        let mut keys = Keys::new(&mut app);
        for _ in 0..20 {
            keys.step(Press::default());
        }
        use_at(&mut keys, 1488.0, 464.0);
        assert!(has_key(keys.world(), "barrowcrownkey"), "the crown key");
        walk_through(&mut keys, WORKS).expect("out of the reliquary");
        walk_through(&mut keys, VAULT).expect("both keys to the seals");
        assert!(!gate_stands(keys.world_mut(), "barrow_crown_seal"), "the crown seal opens");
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
    phase("the king");

    // The cage: Bob walks out by himself.
    converse_walked(&mut app, "npc_bob", &["‹unlock the cage›"]);
    assert!(take_beats(&mut app, |app| flag(app, "bob_freed") && !a_scene_holds(app), 60 * 60), "Bob walks out");
    phase("the cage");

    // Back to the Plough the way Scout came.
    go_route_again_after_a_death(&mut app, &[VAULT, "intro_barrow", "intro_moor", "intro_fell", YARD, CLEARING,
        "intro_high_meadow", "intro_woods", "intro_hobford", PLOUGH]);
    converse_walked(&mut app, "npc_alice", &["I'll come."]);
    assert!(flag(&app, "intro_departure_agreed"), "Scout goes with them");
    phase("the reunion");

    // The clearing: they set off, and the bear comes down on the dial.
    go_route_again_after_a_death(&mut app, PLOUGH_TO_CLEARING);
    converse_walked(&mut app, "npc_alice", &["Let's go home."]);
    assert!(take_beats(&mut app, |app| flag(app, "hobford_dial_smashed") && !a_scene_holds(app), 60 * 60), "the bear smashes the dial");
    phase("the bear");

    // The smashed dial keeps only SIDING; at Halfway Siding they walk to the
    // inn, and Scout follows them there.
    assert_eq!(dial_and_go(&mut app, TERMINAL, RING, "SIDING"), STATION);
    assert!(take_beats(&mut app, |app| flag(app, "intro_arrived_siding") && !a_scene_holds(app), 60 * 60), "they reach the inn");
    go_route(&mut app, &["frontier_siding_street", INN]);
    let lines = converse_walked(&mut app, "npc_alice", &["I'll wait with you."]);
    assert!(lines.iter().any(|line| line.contains("the dial would only take")), "Alice at the inn: {lines:?}");
    phase("the inn");

    // A stable state: out to the street and back, they are still there.
    go_route(&mut app, &["frontier_siding_street", INN]);
    crate::alices_reading_reaches_bob::npc(&mut app, "npc_alice");
    crate::alices_reading_reaches_bob::npc(&mut app, "npc_bob");
    assert_eq!(
        ["alice_errand_accepted", "bob_message_delivered", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
            "intro_departure_agreed", "hobford_dial_smashed", "intro_departed", "intro_arrived_siding"]
            .map(|id| flag(&app, id)),
        [true; 9],
        "each fact of the opening's chronology is in the save"
    );
    phase("done");
}
