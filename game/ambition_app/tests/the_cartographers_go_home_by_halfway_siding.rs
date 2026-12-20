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

/// The save after the bear: Garrett is dead, Bob is free, both know, Scout
/// agreed to go with them, and the bear has smashed the dial.
fn after_the_bear() -> ambition_platformer2d::session::AmbitionGameSaveData {
    let mut data = ambition_platformer2d::session::AmbitionGameSaveData::default();
    for flag in [
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
        "bob_knows_dennis", "intro_departure_begun", "intro_bear_on_the_dial_seen",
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
    for frame in 0..60 * 180 {
        if flag(&mut sim, "intro_arrived_siding") {
            break;
        }
        sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..crate::common::base() });
    }
    let journeys = format!("{:?}", sim.world_mut().resource::<ambition_platformer2d::actors::body::journey::Journeys>().records);
    let bodies = {
        use ambition_platformer2d::actors::body::{direction::{Leaving, Posed}, journey::Journey, visit::Visit};
        let world = sim.world_mut();
        world
            .query::<(&ambition_platformer2d::characters::actor::CharacterForm, &ambition_platformer2d::engine_core::BodyKinematics, Option<&Journey>, Option<&Visit>, Option<&Leaving>, bevy::prelude::Has<Posed>)>()
            .iter(world)
            .filter(|(form, ..)| matches!(form.id(), "npc_alice" | "npc_bob"))
            .map(|(form, kin, journey, visit, leaving, posed)| {
                format!("{} at {:?} vel {:?} posed {posed}; {journey:?}; {:?}; {:?}", form.id(), kin.pos, kin.vel, visit.map(|v| (v.place, v.outcome, v.owner)), leaving.map(|l| (&l.zone, l.refused)))
            })
            .collect::<Vec<_>>()
            .join(" | ")
    };
    assert_eq!(
        ["intro_departed", "intro_siding_arrival_seen", "intro_arrived_siding"].map(|id| flag(&mut sim, id)),
        [true; 3],
        "(came out, arrival played, at the inn) at Halfway Siding; journeys {journeys}; bodies {bodies}"
    );
    assert_eq!(room_id(&mut sim), STATION, "Scout stays where the ring put it");
}

/// The cartographers set off after Scout accepts at the inn. At the gate
/// a bear falls into the precinct. Scout walks from the road to the
/// precinct, where a swipe can land. At half its
/// health (here the test takes it there), it runs off, and the dial is
/// smashed. The address it keeps is known after (`gate.known.SIDING`), and
/// the bear is not in the clearing.
#[test]
fn the_bear_smashes_the_dial_as_the_cartographers_set_off() {
    use crate::alices_reading_reaches_bob::{a_scene_holds, converse, flag, tap, the_shipped_session};
    use crate::dev_checks::the_opening_is_played_to_the_inn::{dial_and_go, press_until};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::actor::CharacterForm;
    use bevy::prelude::KeyCode;

    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    use crate::the_barrow_king_keeps_a_cartographer::{bob_walks_home, set_flags};
    set_flags(&mut app, &[
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "alice_knows_dennis",
        "bob_knows_dennis", "hobford_ga_survey_pass",
    ]);
    bob_walks_home(&mut app);
    cross(&mut app, body, ambition_platformer2d::characters::control::PlayerSlot(0), "hobford_plough");
    let bears = |app: &mut bevy::prelude::App| {
        let world = app.world_mut();
        world.query::<&CharacterForm>().iter(world).filter(|worn| worn.id() == "npc_bear_mauler").count()
    };
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_alice");
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
    assert_eq!(bears(&mut app), 0, "control: no bear before they set off");
    converse(&mut app, "npc_alice", &[]);
    assert!(flag(&app, "intro_cartographers_informed"));
    assert!(!flag(&app, "intro_departure_begun"));
    for _ in 0..600 {
        app.update();
        if flag(&app, "intro_cartographers_departure_sent") { break; }
    }
    assert!(flag(&app, "intro_cartographers_departure_sent"));
    cross(&mut app, body, ambition_platformer2d::characters::control::PlayerSlot(0), CLEARING);
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_alice");
    crate::alices_reading_reaches_bob::wait_for_speaker(&mut app, "npc_bob");
    assert!(flag(&app, "alice_at_the_gate") && flag(&app, "bob_at_the_gate"));
    assert_eq!(bears(&mut app), 0);
    converse(&mut app, "npc_alice", &["Not yet."]);
    assert!(flag(&app, "intro_departure_deferred"));
    assert!(!flag(&app, "intro_departure_begun"));
    assert_eq!(bears(&mut app), 0);
    converse(&mut app, "npc_alice", &["I'll come."]);
    assert!(flag(&app, "intro_departure_begun"));
    assert!(!flag(&app, "hobford_barrier_lifted"), "the service incline leads to their waiting places with the ring barrier shut");
    use ambition_platformer2d::characters::actor::BodyHealth;
    let scout_health = |app: &mut bevy::prelude::App| app.world().get::<BodyHealth>(body).map_or(0, |health| health.current());
    let mut saw_the_bear = false;
    for frame in 0..1800 {
        saw_the_bear |= bears(&mut app) > 0;
        if flag(&app, "intro_bear_fight_begun") && !a_scene_holds(&app) {
            break;
        }
        if a_scene_holds(&app) && frame % 10 == 0 {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert!(saw_the_bear, "a bear came down into the clearing");
    assert!(flag(&app, "intro_bear_fight_begun"), "the bear goes for Scout");
    press_until(&mut app, "hobford_barrier_lever", |app| flag(app, "hobford_barrier_lifted"));
    use crate::common::walk::{walk_to, Keys};
    let before = scout_health(&mut app);
    walk_to(&mut Keys::new(&mut app), ambition_platformer2d::engine_core::Vec2::new(1320.0, 672.0))
        .expect("Scout can approach the bear from the road");
    let mut track = Vec::new();
    for frame in 0..60 * 15 {
        app.update();
        if frame % 60 == 0 {
            use ambition_platformer2d::engine_core::BodyKinematics;
            let scout = app.world().get::<BodyKinematics>(body).map(|kin| kin.pos.x.round());
            let world = app.world_mut();
            let bear = world
                .query::<(&CharacterForm, &BodyKinematics, Option<&ambition_platformer2d::combat::components::ActorAggression>)>()
                .iter(world)
                .find(|(worn, ..)| worn.id() == "npc_bear_mauler")
                .map(|(_, kin, aggression)| (kin.pos.round(), aggression.map(|a| (a.mode, a.target))));
            track.push(format!("{}s scout {scout:?} bear {bear:?}", frame / 60));
        }
        if scout_health(&mut app) < before {
            break;
        }
    }
    assert!(scout_health(&mut app) < before, "the bear's swipe hurts Scout ({before} before): {track:#?}");
    assert!(!flag(&app, "hobford_dial_smashed"), "the bear does not run before it is hurt");
    {
        let world = app.world_mut();
        let mut bodies = world.query::<(&CharacterForm, &mut BodyHealth)>();
        for (worn, mut health) in bodies.iter_mut(world) {
            if worn.id() == "npc_bear_mauler" {
                let half = health.max() / 2 + 1;
                health.damage(half);
            }
        }
    }
    for frame in 0..1800 {
        if flag(&app, "hobford_dial_smashed") && !a_scene_holds(&app) {
            break;
        }
        if a_scene_holds(&app) && frame % 10 == 0 {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert!(flag(&app, "hobford_dial_smashed"), "the bear smashed the dial");
    assert!(flag(&app, "gate.known.SIDING"), "Scout knows the address the dial keeps");
    assert_eq!(bears(&mut app), 0, "the bear is gone from the clearing");
    // The bear's fight is with Scout: Alice and Bob come out of it whole.
    let world = app.world_mut();
    let hurt: Vec<(String, i32, i32)> = world
        .query::<(&CharacterForm, &BodyHealth)>()
        .iter(world)
        .filter(|(worn, health)| matches!(worn.id(), "npc_alice" | "npc_bob") && health.current() < health.max())
        .map(|(worn, health)| (worn.id().to_string(), health.current(), health.max()))
        .collect();
    assert!(hurt.is_empty(), "the cartographers are hurt in the bear's fight: {hurt:?}");
    assert_eq!(dial_and_go(&mut app, TERMINAL, RING, "SIDING"), STATION);
}

