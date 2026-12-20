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
        "hobford_dial_smashed", "intro_bear_runs_seen", "hobford_barrier_lifted",
    ] {
        data.set_flag(flag, true);
    }
    data
}

/// ⭐ THE SMASHED DIAL GOES ONE WAY, AND THEY ARRIVE. LEGAL is refused at
/// the smashed dial, SIDING opens, and at Halfway Siding the arrival plays
/// and each cartographer reaches a cot at the inn.
#[test]
fn the_smashed_dial_takes_the_cartographers_to_halfway_siding() {
    let mut sim = room_with(CLEARING, after_the_bear());
    open_terminal(&mut sim, TERMINAL, RING);
    assert_eq!(dial(&mut sim, RING, "LEGAL"), "offline", "the smashed dial does not take the home address");
    ask(&mut sim, RING, GateTerminalAction::Close);
    assert_eq!(travel(&mut sim, TERMINAL, RING, "SIDING"), STATION);

    let flag = |sim: &mut ambition_app::Platformer2dSimHarness, id: &str| save(sim).flag(id);
    for frame in 0..60 * 180 {
        if flag(&mut sim, "intro_arrived_siding") && flag(&mut sim, "intro_bob_at_the_inn") {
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
        ["intro_departed", "intro_siding_arrival_seen", "intro_siding_walk_begun", "intro_arrived_siding", "intro_bob_at_the_inn"]
            .map(|id| flag(&mut sim, id)),
        [true; 5],
        "(came out, arrival played, walk started, Alice at the inn, Bob at the inn) at Halfway Siding; journeys {journeys}; bodies {bodies}"
    );
    assert_eq!(room_id(&mut sim), STATION, "Scout stays where the ring put it");

    // Rebuild the inn from the saved journeys after both travelers arrived offscreen.
    let saved = save(&mut sim);
    drop(sim);
    let mut restored = room_with("frontier_lie_down_inn", saved);
    let world = restored.world_mut();
    let mut occupants = world.query::<&ambition_platformer2d::characters::actor::CharacterForm>();
    for name in ["npc_alice", "npc_bob"] {
        assert_eq!(occupants.iter(world).filter(|form| form.id() == name).count(), 1, "{name} after load");
    }

    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
    use ambition_platformer2d::world::rest_points::HealShrine;
    use crate::common::walk::{Pad, walk_to};
    let dock = world.query::<&HealShrine>().iter(world).next().expect("the inn has a charger").pos;
    let scout = world.query_filtered::<bevy::prelude::Entity, PrimaryPlayerOnly>().iter(world).next().unwrap();
    world.get_mut::<BodyHealth>(scout).unwrap().damage(1);
    restored.rebase_rollback_history().expect("start the walk with a damaged Scout");
    walk_to(&mut Pad::new(&mut restored), dock).expect("reach the charger past the cots");
    restored.step(ambition_app::AgentAction { interact: true, interact_held: true, ..crate::common::base() });
    for _ in 0..6 {
        restored.step(crate::common::base());
    }
    let health = restored.world().get::<BodyHealth>(scout).unwrap();
    assert_eq!(health.current(), health.max());
    assert_eq!(save(&mut restored).checkpoint().unwrap().room_id, "frontier_lie_down_inn");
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
    use crate::dev_checks::the_opening_is_played_to_the_inn::dial_and_go;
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
    assert!(flag(&app, "hobford_dial_smashed"));
    assert!(flag(&app, "hobford_barrier_lifted"));
    assert!(!flag(&app, "intro_bear_runs_seen"));
    {
        use ambition_platformer2d::combat::components::ActorAggression;
        let world = app.world_mut();
        let mut cast = world.query::<(bevy::prelude::Entity, &CharacterForm, &ActorAggression)>();
        let bear = cast.iter(world).find(|(_, form, _)| form.id() == "npc_bear_mauler").unwrap().0;
        for ally in ["npc_alice", "npc_bob"] {
            let (_, _, mind) = cast.iter(world).find(|(_, form, _)| form.id() == ally).unwrap();
            assert_eq!(mind.target, Some(bear), "{ally} joins against the bear");
        }
    }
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
        if flag(&app, "intro_bear_runs_seen") && !a_scene_holds(&app) {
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
    assert_eq!(dial_and_go(&mut app, TERMINAL, RING, "SIDING"), STATION);
}

