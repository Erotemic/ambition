//! The bear smashes Hobford's dial as the cartographers set off for home: the
//! dial keeps only the freight route's address, SIDING. Scout dials it, comes
//! out at Halfway Siding with Alice and Bob behind, gate-sick, and they walk
//! into town to the Lie-Down Inn and stay there.
//!
//! A terminal's requests are host intents, as its panel writes them; the
//! rest is the player's own input on the shipped simulation.

use ambition_platformer2d::world::rooms::GateTerminalAction;

use crate::the_gate_network::{ask, dial, open_terminal, room_id, room_with, save, travel};

const CLEARING: &str = "intro_gate_clearing";
const RING: &str = "hobford_gate_zone";
const TERMINAL: &str = "hobford_gate_terminal";
const STATION: &str = "frontier_siding_station";

/// The save after the bear: Dennis is dead, Bob is free, both know, Scout
/// agreed to go with them, and the bear has smashed the dial.
fn after_the_bear() -> ambition_platformer2d::session::AmbitionGameSaveData {
    let mut data = ambition_platformer2d::session::AmbitionGameSaveData::default();
    for flag in [
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
        "bob_knows_dennis", "intro_departure_agreed", "intro_departure_begun", "intro_bear_on_the_dial_seen",
        "hobford_dial_smashed", "hobford_barrier_lifted",
    ] {
        data.set_flag(flag, true);
    }
    data
}

/// ⭐ THE SMASHED DIAL GOES ONE WAY, AND THEY ARRIVE. LEGAL is refused at
/// the smashed dial, SIDING opens, and at Halfway Siding the arrival plays
/// and both cartographers walk to the inn (`intro_arrived_siding`).
#[test]
fn the_smashed_dial_takes_the_cartographers_to_halfway_siding() {
    let mut sim = room_with(CLEARING, after_the_bear());
    open_terminal(&mut sim, TERMINAL, RING);
    assert_eq!(dial(&mut sim, RING, "LEGAL"), "offline", "the smashed dial does not take the home address");
    ask(&mut sim, RING, GateTerminalAction::Close);
    assert_eq!(travel(&mut sim, TERMINAL, RING, "SIDING"), STATION);

    let flag = |sim: &mut ambition_app::Platformer2dSimHarness, id: &str| save(sim).flag(id);
    for frame in 0..60 * 60 {
        if flag(&mut sim, "intro_arrived_siding") {
            break;
        }
        sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..crate::common::base() });
    }
    assert_eq!(
        ["intro_departed", "intro_siding_arrival_seen", "intro_arrived_siding"].map(|id| flag(&mut sim, id)),
        [true; 3],
        "(came out, arrival played, at the inn) at Halfway Siding"
    );
    assert_eq!(room_id(&mut sim), STATION, "Scout stays where the ring put it");
}

/// ⭐ THE BEAR FALLS AS THEY SET OFF. Scout says it will go with them; a bear
/// comes down onto the dialer, runs off, and the dial is smashed. The
/// address it keeps is known after (`gate.known.SIDING`), and the bear is
/// not in the clearing.
#[test]
fn the_bear_smashes_the_dial_as_the_cartographers_set_off() {
    use crate::alices_reading_reaches_bob::{a_scene_holds, converse, flag, tap, the_shipped_session};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::actor::CharacterForm;
    use bevy::prelude::KeyCode;

    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    {
        let mut game = app.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
        for id in ["alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
            "bob_knows_dennis"] {
            game.data_mut().set_flag(id, true);
        }
    }
    // Bob is free: Alice walks to the gate from the Plough, as the rescue
    // scene sends her. Scout waits there for her.
    cross(&mut app, body, ambition_platformer2d::characters::control::PlayerSlot(0), CLEARING);
    crate::alices_reading_reaches_bob::run_line(
        &mut app,
        "actor.travel_to npc_alice intro_gate_clearing alice_gate_wait keeps_to_its_tasks alice_at_the_gate",
    );
    let bears = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world.query::<&CharacterForm>().iter(world).filter(|worn| worn.id() == "npc_bear_mauler").count()
    };
    assert_eq!(bears(&mut app), 0, "control: no bear before they set off");

    converse(&mut app, "npc_alice", &["I'll come."]);
    let mut saw_the_bear = false;
    for frame in 0..1800 {
        saw_the_bear |= bears(&mut app) > 0;
        if flag(&app, "hobford_dial_smashed") && !a_scene_holds(&app) {
            break;
        }
        if a_scene_holds(&app) && frame % 10 == 0 {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert!(saw_the_bear, "a bear came down into the clearing");
    assert!(flag(&app, "hobford_dial_smashed"), "the bear smashed the dial");
    assert!(flag(&app, "gate.known.SIDING"), "Scout knows the address the dial keeps");
    assert_eq!(bears(&mut app), 0, "the bear is gone from the clearing");
}
