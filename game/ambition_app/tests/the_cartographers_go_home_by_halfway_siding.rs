//! The bear smashes Hobford's dial as the cartographers set off for home: the
//! dial keeps only the freight route's address, SIDING. Scout dials it, comes
//! out at Halfway Siding with Alice and Bob behind, gate-sick, and they walk
//! into town to the Lie-Down Inn and stay there.
//!
//! A terminal's requests are host intents, as its panel writes them; the
//! rest is the player's own input on the shipped simulation.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::world::rooms::GateTerminalAction;
use bevy::prelude::{App, KeyCode};

use crate::the_gate_network::{ask, dial, open_terminal, room_id, room_with, save, travel};

const CLEARING: &str = "intro_gate_clearing";
const RING: &str = "hobford_gate_zone";
const TERMINAL: &str = "hobford_gate_terminal";
const STATION: &str = "frontier_siding_station";

/// The save after the bear: Garrett is dead, Bob is free, both know, Scout
/// agreed to go with them, and the bear has smashed the dial.
fn after_the_bear() -> ambition_platformer2d::session::AmbitionGameSaveData {
    let mut stage = crate::common::scenario::Scenario::in_room("intro_moor");
    for name in ["alice", "bob"] {
        stage.run(&format!("actor.stage_offscreen npc_{name} {CLEARING} {name}_gate_defense")).unwrap();
    }
    stage.sim.step_n(crate::common::base(), 3);
    let mut data = save(&mut stage.sim);
    for flag in [
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "knows.npc_alice.dennis",
        "knows.npc_bob.dennis", "intro_departure_begun", "intro_bear_on_the_dial_seen",
        "hobford_dial_smashed", "intro_bear_runs_seen", "hobford_barrier_lifted",
    ] {
        data.set_flag(flag, true);
    }
    for id in ["day", "night", "raid", "bob_is_out", "together", "all_know", "departure", "the_bear", "freight_run"] {
        data.set_flag(ambition_platformer2d::persistence::story::milestone_flag(&format!("act0.{id}")), true);
    }
    data
}

/// Which of the arrival's milestones the story is at.
fn story(sim: &ambition_app::Platformer2dSimHarness) -> [bool; 4] {
    use ambition_platformer2d::authored_logic::{AuthoredAsk, ConditionCatalog};
    let catalog = sim.world().resource::<ConditionCatalog>();
    ["story.now west.arrival", "story.now west.walk_to_the_inn", "story.now west.at_the_inn", "story.reached west.arrival"]
        .map(|line| catalog.holds(sim.world(), &catalog.prepare_line(line).unwrap(), None, &AuthoredAsk::new("test", "west")))
}

/// A run can begin at each point of the arrival. From the first one it plays
/// on to the last, and at the last both have their cots.
#[test]
fn a_run_begins_at_each_milestone_of_the_arrival() {
    let pack = ambition_content::pack::shipped();
    let manifest = ambition_content::worlds::world_manifest();
    let vocabulary = ambition_platformer2d::ldtk_map::LdtkVocabulary::engine();
    let (rooms, _) = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&manifest).unwrap().to_room_parts(&manifest, &vocabulary).unwrap();
    let begin = |id: &str| {
        let (save, room) = ambition_content::start_profile::milestone_save(pack, &rooms, id).unwrap();
        room_with(&room, save)
    };
    let cast = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut here: Vec<String> = world.query::<&CharacterForm>().iter(world).map(|form| form.id().to_owned())
            .filter(|id| matches!(id.as_str(), "npc_alice" | "npc_bob")).collect();
        here.sort();
        here
    };
    let mut inn = begin("west.at_the_inn");
    assert_eq!((story(&inn), room_id(&mut inn).as_str()), ([false, false, true, true], "frontier_lie_down_inn"));
    assert_eq!(cast(&mut inn), ["npc_alice", "npc_bob"]);
    drop(inn);
    let mut walk = begin("west.walk_to_the_inn");
    assert_eq!((story(&walk), cast(&mut walk).len()), ([false, true, false, true], 2));
    drop(walk);
    let mut sim = begin("west.arrival");
    assert_eq!((story(&sim), cast(&mut sim).len()), ([true, false, false, true], 2));
    for frame in 0..60 * 180 {
        if save(&mut sim).flag("milestone.west.at_the_inn") {
            break;
        }
        sim.step(ambition_app::AgentAction { confirm: frame % 10 == 0, ..crate::common::base() });
    }
    assert!(save(&mut sim).flag("milestone.west.at_the_inn"), "the arrival plays on to the inn: {:?}", story(&sim));
}

/// A run can begin at each point of Act Zero, and it is at that point: no
/// scene of another point starts in it and moves the story or its cast.
#[test]
fn a_run_begins_at_each_milestone_of_act_zero() {
    use ambition_platformer2d::authored_logic::{AuthoredAsk, ConditionCatalog};
    let pack = ambition_content::pack::shipped();
    let manifest = ambition_content::worlds::world_manifest();
    let vocabulary = ambition_platformer2d::ldtk_map::LdtkVocabulary::engine();
    let (rooms, _) = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&manifest).unwrap().to_room_parts(&manifest, &vocabulary).unwrap();
    // The scenes that can begin in the first second at each point.
    for (id, own) in [
        ("day", &[][..]),
        ("night", &["intro_close_the_workshop", "intro_nightfall", "intro_survey_meeting_ends"]),
        ("raid", &["intro_raid_at_the_door", "intro_brute_takes_the_case"]),
        ("bob_is_held", &[]),
        ("bob_is_out", &["intro_bob_freed"]),
        ("together", &["intro_reunion", "intro_reunion_hello"]),
        ("all_know", &["intro_cartographers_set_out"]),
        ("departure", &["intro_bear_on_the_dial"]),
        ("the_bear", &["intro_bear_engage", "intro_bear_rejoin"]),
        ("freight_run", &["intro_board_freight"]),
    ] {
        let (data, room) = ambition_content::start_profile::milestone_save(pack, &rooms, &format!("act0.{id}")).unwrap();
        let mut sim = room_with(&room, data);
        let now = |sim: &ambition_app::Platformer2dSimHarness| {
            let catalog = sim.world().resource::<ConditionCatalog>();
            catalog.holds(sim.world(), &catalog.prepare_line(&format!("story.now act0.{id}")).unwrap(), None, &AuthoredAsk::new("test", "act0"))
        };
        assert!(now(&sim), "the run is at act0.{id}");
        let mut played = std::collections::BTreeSet::new();
        for _ in 0..60 {
            sim.step(crate::common::base());
            let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
            played.extend(active.iter().map(|run| run.script_id().to_owned()));
        }
        assert!(played.iter().all(|scene| own.contains(&scene.as_str())), "act0.{id} started {played:?}");
    }
}

/// ⭐ THE SMASHED DIAL GOES ONE WAY, AND THEY ARRIVE. LEGAL is refused at
/// the smashed dial, SIDING opens, and at Halfway Siding the arrival plays
/// and each cartographer reaches a cot at the inn.
#[test]
fn the_smashed_dial_takes_the_cartographers_to_halfway_siding() {
    let mut sim = room_with(CLEARING, after_the_bear());
    use ambition_platformer2d::platformer::sim_id::SimId;
    let identity = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut bodies = world.query::<(&CharacterForm, &SimId)>();
        ["npc_alice", "npc_bob"].map(|name| {
            let ids = bodies.iter(world).filter(|(form, _)| form.id() == name)
                .map(|(_, id)| id.clone()).collect::<Vec<_>>();
            assert_eq!(ids.len(), 1, "one {name} in the room");
            ids[0].clone()
        })
    };
    let original = identity(&mut sim);
    sim.step_n(crate::common::base(), 60);
    let snapshot = save(&mut sim);
    let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
    assert!(snapshot.flag("intro_boarding_started"), "smashed={} fled={} active={:?} failed={:?}",
        snapshot.flag("hobford_dial_smashed"), snapshot.flag("intro_bear_runs_seen"),
        active.iter().map(|s| s.script_id()).collect::<Vec<_>>(), active.failures());
    open_terminal(&mut sim, TERMINAL, RING);
    assert_eq!(dial(&mut sim, RING, "LEGAL"), "offline", "the smashed dial does not take the home address");
    assert_eq!(dial(&mut sim, RING, "SIDING"), "link");
    ask(&mut sim, RING, GateTerminalAction::Hangup);
    ask(&mut sim, RING, GateTerminalAction::Close);
    sim.step_n(crate::common::base(), 90);
    assert_eq!(identity(&mut sim), original);
    let before = save(&mut sim);
    drop(sim);
    let mut sim = room_with(CLEARING, before);
    assert_eq!(identity(&mut sim), original);
    assert_eq!(travel(&mut sim, TERMINAL, RING, "SIDING"), STATION);

    let flag = |sim: &mut ambition_app::Platformer2dSimHarness, id: &str| save(sim).flag(id);
    for frame in 0..60 * 180 {
        if flag(&mut sim, "milestone.west.at_the_inn") {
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
    assert_eq!(story(&sim), [false, false, true, true], "each milestone of the arrival replaced the one before it");
    assert_eq!(room_id(&mut sim), STATION, "Scout stays where the ring put it");

    // Rebuild the inn from the saved journeys after both travelers arrived offscreen.
    let saved = save(&mut sim);
    drop(sim);
    let mut restored = room_with("frontier_lie_down_inn", saved);
    assert_eq!(identity(&mut restored), original);
    let world = restored.world_mut();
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
    use bevy::prelude::KeyCode;

    let mut app = the_shipped_session();
    let body = primary_body(&mut app);
    use crate::the_barrow_king_keeps_a_cartographer::{bob_walks_home, set_flags};
    set_flags(&mut app, &[
        "alice_left_workshop", "intro_raid_ready", "intro_creator_dead", "bob_freed", "knows.npc_alice.dennis",
        "knows.npc_bob.dennis", "hobford_ga_survey_pass",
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
    assert!(!flag(&app, "hobford_barrier_lifted"), "the pass works without the manual release");
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::engine_core::BodyKinematics;
    let mut falling = false;
    let mut landed = false;
    for frame in 0..1800 {
        let smashed = flag(&app, "hobford_dial_smashed");
        let world = app.world_mut();
        if let Some((_, k)) = world.query::<(&CharacterForm, &BodyKinematics)>()
            .iter(world).find(|(form, _)| form.id() == "npc_bear_mauler")
        {
            falling |= !smashed && k.vel.y > 0.0;
            landed |= falling && smashed && k.vel.y == 0.0;
        }
        if flag(&app, "intro_bear_fight_begun") && !a_scene_holds(&app) {
            break;
        }
        if a_scene_holds(&app) && frame % 10 == 0 {
            tap(&mut app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    assert!(landed, "the bear must fall before the dial breaks");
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

/// A second observer keeps the clearing live while the last traveler crosses.
#[test]
#[ignore = "dev check: save with one traveler at each end of the ring"]
fn the_freight_party_can_resume_between_crossings() {
    use ambition_app::AmbitionSim;
    use ambition_platformer2d::{
        actors::body::journey::canonical_occurrence,
        characters::control::PlayerSlot,
        platformer::lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts},
    };
    use crate::common::{base, fixed_60hz_room_options};
    use crate::two_players_two_live_rooms::{bob_beside_alice, live_rooms};
    let mut sim = room_with(CLEARING, after_the_bear());
    let ids = ["npc_alice", "npc_bob"].map(|name| canonical_occurrence(sim.world_mut(), name).unwrap());
    let locations = |sim: &ambition_app::Platformer2dSimHarness| {
        let ledger = sim.world().resource::<AuthoredOccurrences>();
        ids.each_ref().map(|id| match ledger.whereabouts(id) {
            Some(OccurrenceWhereabouts::Placed { room, .. }) => room.clone(),
            other => panic!("no placement for {id:?}: {other:?}"),
        })
    };
    open_terminal(&mut sim, TERMINAL, RING);
    assert_eq!(dial(&mut sim, RING, "SIDING"), "link");
    ask(&mut sim, RING, GateTerminalAction::Close);
    for _ in 0..600 {
        sim.step(base());
        if locations(&sim).iter().any(|room| room == STATION) {
            break;
        }
    }
    let split = locations(&sim);
    assert!(split.iter().any(|r| r == STATION) && split.iter().any(|r| r == CLEARING), "{split:?}");
    let saved = save(&mut sim);
    drop(sim);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options(CLEARING).with_save(saved).with_rollback_players(2),
    ).unwrap();
    bob_beside_alice(&mut sim, CLEARING, Some(PlayerSlot(1)));
    assert_eq!(locations(&sim), split);
    assert_eq!(travel(&mut sim, TERMINAL, RING, "SIDING"), STATION);
    for _ in 0..600 {
        if save(&mut sim).flag("intro_departed") {break;}
        sim.step(base());
    }
    assert_eq!(live_rooms(&mut sim).len(), 2);
    assert_eq!(locations(&sim), [STATION, STATION]);
    assert!(save(&mut sim).flag("intro_departed"));
}

/// The mine device and a known address let Scout leave before the first night.
/// Stage the two approaches. Keep the pickup and the crossing in the simulation.
#[test]
#[ignore = "two room boots and a gate crossing"]
fn the_mine_traveler_can_leave_before_the_first_night() {
    let mut mine = crate::common::scenario::Scenario::in_room("intro_salt_run");
    mine.sim.teleport_player((3280.0, 90.0));
    mine.until("inventory.holds gateauthorization", 2.0).unwrap();
    let data = save(&mut mine.sim);
    drop(mine);

    let mut sim = room_with(CLEARING, data);
    assert_eq!(travel(&mut sim, TERMINAL, RING, "LEGACY"), "boss_lobby");
    let after = save(&mut sim);
    for flag in ["intro_raid_ready", "intro_creator_dead", "intro_departure_begun", "hobford_dial_smashed"] {
        assert!(!after.flag(flag), "independent travel set {flag}");
    }
}

/// Bob walks Scout onto the trestle, three railway people stop them, and
/// Scout goes through the loose planks onto Rocq's robbery. Rocq throws them
/// off, whoever has the better of the fight, and they wake two days later on
/// Fia's bench, whole. The search for them is over by then.
#[test]
fn scout_falls_onto_the_freight_and_wakes_in_the_workshop() {
    use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    let pack = ambition_content::pack::shipped();
    let manifest = ambition_content::worlds::world_manifest();
    let vocabulary = ambition_platformer2d::ldtk_map::LdtkVocabulary::engine();
    let (rooms, _) = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&manifest).unwrap().to_room_parts(&manifest, &vocabulary).unwrap();
    let (data, room) = ambition_content::start_profile::milestone_save(pack, &rooms, "west.bob_at_the_trestle").unwrap();
    let mut sim = room_with(&room, data);
    let cast = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut here: Vec<String> = world.query::<&CharacterForm>().iter(world).map(|form| form.id().to_owned())
            .filter(|id| id.starts_with("npc_")).collect();
        here.sort();
        here
    };
    let health = |sim: &mut ambition_app::Platformer2dSimHarness, who: &str| {
        let world = sim.world_mut();
        let found = world.query::<(&CharacterForm, &BodyHealth)>().iter(world).find(|(form, _)| form.id() == who)
            .map(|(_, health)| (health.current(), health.max()));
        found
    };
    // Play on, with the stick held to `axis` and every line of a scene confirmed.
    let until = |sim: &mut ambition_app::Platformer2dSimHarness, axis: f32, seconds: usize, flag: &str| {
        for frame in 0..60 * seconds {
            if save(sim).flag(flag) {
                return;
            }
            sim.step(ambition_app::AgentAction { move_x: axis, confirm: frame % 10 == 0, ..crate::common::base() });
        }
        let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        let playing = active.iter().map(|run| run.script_id().to_owned()).collect::<Vec<_>>();
        let failures = format!("{:?}", active.failures());
        let seen = sim.observation();
        panic!("no `{flag}`: {} at {:?}, playing {playing:?}, failures {failures}", seen.active_room, seen.player_pos);
    };
    sim.step_n(crate::common::base(), 60);
    assert_eq!(cast(&mut sim), ["npc_bob", "npc_frontier_coal_heaver", "npc_frontier_engine_driver", "npc_frontier_engine_fireman"]);
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("bridge_outing_accepted", true);
    until(&mut sim, 1.0, 20, "west_on_the_planks");
    until(&mut sim, 0.0, 60, "west_fell_from_the_bridge");
    until(&mut sim, 0.0, 60, "west_rocq_fight");
    assert_eq!(room_id(&mut sim), "frontier_freight_tail");
    let rocq = health(&mut sim, "npc_rocq").expect("Rocq is on the roof");
    // Scout only stands there: his time is up, and no hit is the last one.
    until(&mut sim, 0.0, 90, "west_rocq_fight_over");
    assert_eq!(health(&mut sim, "npc_rocq"), Some(rocq));
    until(&mut sim, 0.0, 90, "west_repaired");
    until(&mut sim, 0.0, 20, "west_search_over");
    sim.step_n(crate::common::base(), 30);
    assert_eq!(room_id(&mut sim), "frontier_capital_workshop");
    let (now, whole) = health(&mut sim, "player_robot_v3").expect("Scout is up");
    assert_eq!(now, whole, "Fia repaired them");
    let after = save(&mut sim);
    assert_eq!((after.flag("milestone.west.repaired"), after.flag("erased_trestle_loose_planks")), (true, false), "the bridge is mended");
    drop(sim);
    // Two of the three are home in their empty bay, and the cartographers have gone.
    let mut bay = room_with("frontier_siding_rail_station", after.clone());
    bay.step_n(crate::common::base(), 30);
    assert_eq!(cast(&mut bay), ["npc_frontier_engine_driver", "npc_frontier_engine_fireman"]);
    drop(bay);
    let mut inn = room_with("frontier_lie_down_inn", after.clone());
    inn.step_n(crate::common::base(), 30);
    // The people of the siding come in for the evening.
    let guests = cast(&mut inn);
    assert!(guests.iter().any(|who| who == "npc_frontier_innkeeper"), "{guests:?}");
    assert!(!guests.iter().any(|who| who == "npc_alice" || who == "npc_bob"), "{guests:?}");
    drop(inn);

    // The line is closed: its train stands at Halfway Siding, and Abel stands
    // to the coal at Cinder Reach. The coal comes off, and the line opens.
    // Cinder Reach is the second stretch of the belt's stage.
    let reach = 4096.0;
    let mut sim = room_with("frontier_belt", after);
    crate::common::walk::stand_at_the_arrival(sim.world_mut(), "frontier_belt_cinder_reach");
    let coach = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let world = sim.world_mut();
        let x = world.query::<&ambition_platformer2d::world::collision::MovingPlatformSet>().iter(world)
            .find_map(|set| set.0.iter().find(|car| car.id == "frontier_siding_line_coach_1"))
            .expect("the stage has the train").pos.x;
        x
    };
    let at_the_siding = 790.0 + 304.0;
    for _ in 0..5 {
        sim.step_n(crate::common::base(), 60);
        assert_eq!(coach(&mut sim), at_the_siding, "a closed line's train stands at its first station");
    }
    assert!(cast(&mut sim).contains(&"npc_frontier_coal_heaver".to_owned()));
    for frame in 0..60 * 60 {
        if save(&mut sim).flag("west_line_clear") {
            break;
        }
        let along = sim.observation().player_pos.0 < reach + 1500.0;
        sim.step(ambition_app::AgentAction {
            move_x: if along { 0.6 } else { 0.0 }, attack: frame % 20 == 0, confirm: frame % 10 == 0, ..crate::common::base()
        });
    }
    let opened = save(&mut sim);
    if !opened.flag("west_line_clear") {
        let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        let playing = active.iter().map(|run| run.script_id().to_owned()).collect::<Vec<_>>();
        panic!("the coal is not off: {playing:?}, failures {:?}", active.failures());
    }
    assert!(!opened.flag("region.rail_frontier_siding_line.closed"));
    let came = (0..60 * 260).any(|_| {
        sim.step(crate::common::base());
        (coach(&mut sim) - (reach + 264.0 + 304.0)).abs() < 1.0
    });
    assert!(came, "the train comes to Cinder Reach: {}", coach(&mut sim));
}

/// The sheriff's case, in its order.
const STEPS: [&str; 9] = ["west_line_clear", "west_witnesses_wanted", "west_witnesses_agreed", "west_warrant_read",
    "west_bear_beaten", "west_bear_in_custody", "west_bear_away", "west_rode_the_mary", "west_bear_acquitted"];

pub(crate) fn has(app: &App, flag: &str) -> bool {
    app.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(flag)
}

/// A session in `room` that knows `facts`, of a player who came to the West by
/// Halfway Siding.
pub(crate) fn begin(room: &str, facts: &[&str]) -> App {
    use crate::common::world::settle;
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session();
    for fact in facts.iter().chain(&["intro_siding_arrival_seen"]) {
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(*fact, true);
    }
    // The room reads the facts when it is built.
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), room);
    settle(&mut app);
    app
}

/// The characters of the live room, but the player's.
pub(crate) fn residents(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut here: Vec<String> = world.query::<&CharacterForm>().iter(world).map(|form| form.id().to_owned()).filter(|id| id.starts_with("npc_")).collect();
    here.sort();
    here
}

/// Play on, and press Confirm for each line and each first choice.
pub(crate) fn play_until(app: &mut App, seconds: usize, what: &str, done: impl Fn(&mut App) -> bool) {
    use crate::alices_reading_reaches_bob::{dialog_active, tap};
    for frame in 0..60 * seconds {
        if done(app) {
            return;
        }
        if frame % 6 == 0 { tap(app, KeyCode::Space) } else { app.update() }
    }
    let room = crate::common::world::live_room(app);
    let world = app.world_mut();
    let here: Vec<_> = world.query::<(&CharacterForm, &ambition_platformer2d::engine_core::BodyKinematics)>().iter(world)
        .map(|(form, body)| format!("{} at {:.0}", form.id(), body.pos)).collect();
    let active = app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
    let called: Vec<_> = STEPS.into_iter().filter(|flag| has(app, flag)).collect();
    // A test that wants what a failed scene asked for puts in the log.
    use ambition_platformer2d::authored_logic::{AuthoredVerdict, AuthoredVerdictLog};
    let failed: Vec<_> = active.failures().iter().map(|run| run.script.clone()).collect();
    if let Some(log) = app.world().get_resource::<AuthoredVerdictLog>() {
        for entry in log.recent() {
            if let AuthoredVerdict::Ran(run) = &entry {
                if failed.iter().any(|script| script == run.asked_by.subject()) || run.refusal().is_some() { eprintln!("RAN {run:?}") }
            }
        }
    }
    panic!("{what}: in {room} with {here:?}, after {called:?}, talk {}, playing {:?}, failures {:?}", dialog_active(app),
        active.iter().map(|run| (run.script_id().to_owned(), format!("{:?}", run.runtime.current_beat()))).collect::<Vec<_>>(), active.failures());
}

/// The sheriff asks for two witnesses, Rocq and Lean say yes in Sage Basin,
/// and Papa Bear answers the warrant with his furnace. The salt line is
/// closed from her visit until he is in custody.
#[test]
fn papa_bear_answers_a_warrant_and_the_salt_line_opens() {
    use crate::alices_reading_reaches_bob::tap;
    use crate::common::world::stand_primary_at;
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::engine_core as ae;
    const SHUT: &str = "region.rail_frontier_salt_line.closed";

    let mut shop = begin("frontier_capital_workshop", &["west_line_clear"]);
    stand_primary_at(&mut shop, ae::Vec2::new(900.0, 1032.0));
    play_until(&mut shop, 60, "the sheriff asks for her witnesses", |app| has(app, "west_witnesses_wanted"));
    assert!(has(&shop, SHUT), "no train runs on the salt line");
    drop(shop);

    let mut basin = begin("frontier_belt", &["west_line_clear", "west_witnesses_wanted"]);
    // Sage Basin is the fourth stretch of the belt's stage.
    stand_primary_at(&mut basin, ae::Vec2::new(3.0 * 4096.0 + 3225.0, 1950.0));
    for _ in 0..30 {
        basin.update();
    }
    tap(&mut basin, KeyCode::KeyF);
    play_until(&mut basin, 60, "Rocq and Lean say yes", |app| has(app, "west_witnesses_agreed"));
    drop(basin);

    let mut yard = begin("frontier_capital_salvage", &["west_line_clear", "west_witnesses_wanted", "west_witnesses_agreed", SHUT]);
    assert_eq!(residents(&mut yard), ["npc_capital_salvager", "npc_coal_bear", "npc_frontier_sheriff", "npc_peyote_lean", "npc_rocq"]);
    stand_primary_at(&mut yard, ae::Vec2::new(1600.0, 610.0));
    play_until(&mut yard, 60, "the warrant is read", |app| has(app, "west_warrant_read"));
    let bear = |app: &mut App, set: Option<f32>| {
        let world = app.world_mut();
        let mut bodies = world.query::<(&CharacterForm, &mut BodyHealth)>();
        let found = bodies.iter_mut(world).find(|(form, _)| form.id() == "npc_coal_bear_elemental").map(|(_, mut health)| {
            if let Some(share) = set {
                health.health.current = (health.max() as f32 * share).ceil() as i32;
            }
            (health.current(), health.max())
        });
        found
    };
    let scout = |app: &mut App| {
        let world = app.world_mut();
        let found = world.query::<(&CharacterForm, &BodyHealth)>().iter(world).find(|(form, _)| form.id() == "player_robot_v3").map(|(_, health)| health.current());
        found.expect("Scout is in the yard")
    };
    let whole = scout(&mut yard);
    for _ in 0..60 * 30 {
        if bear(&mut yard, None).is_some() {
            break;
        }
        tap(&mut yard, KeyCode::Space);
    }
    let furnace = bear(&mut yard, None).expect("he turns the furnace up");
    assert_eq!(furnace, (60, 60), "he begins whole");
    // Scout only stands there.
    let hurt = (0..60 * 40).any(|_| {
        yard.update();
        scout(&mut yard) < whole
    });
    assert!(hurt, "he lands a blow");
    bear(&mut yard, Some(0.2));
    play_until(&mut yard, 20, "he stops", |app| has(app, "west_bear_beaten"));
    let spot = {
        let world = yard.world_mut();
        let found = world.query::<(&CharacterForm, &ae::BodyKinematics)>().iter(world).find(|(form, _)| form.id() == "npc_coal_bear_elemental").map(|(_, body)| body.pos);
        found.expect("he is in the yard")
    };
    stand_primary_at(&mut yard, ae::Vec2::new(spot.x - 90.0, 610.0));
    play_until(&mut yard, 90, "he goes with the sheriff", |app| has(app, "west_bear_in_custody"));
    assert!(!has(&yard, SHUT), "the salt line is open");
    for _ in 0..30 {
        yard.update();
    }
    assert_eq!(residents(&mut yard), ["npc_capital_salvager"], "the witnesses have gone too");
}

/// The judge lets Papa Bear go, he is back at his wagon, and Oiler goes out to
/// the yard for his jack.
#[test]
fn papa_bear_is_acquitted_and_oiler_finds_his_jack() {
    use crate::alices_reading_reaches_bob::dialog_active;
    use crate::common::world::{settle, stand_primary_at};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core as ae;
    let mut home = begin("frontier_capital_workshop", &STEPS[..8]);
    stand_primary_at(&mut home, ae::Vec2::new(900.0, 1032.0));
    play_until(&mut home, 90, "the sheriff has the verdict", |app| has(app, "west_bear_acquitted"));
    play_until(&mut home, 20, "the talk ends", |app| !dialog_active(app));
    let body = primary_body(&mut home);
    cross(&mut home, body, PlayerSlot(0), "frontier_capital_salvage");
    settle(&mut home);
    assert_eq!(residents(&mut home)[..2], ["npc_capital_salvager", "npc_coal_bear"]);
    play_until(&mut home, 60, "Oiler comes out", |app| residents(app).contains(&"npc_oiler".to_owned()));
    stand_primary_at(&mut home, ae::Vec2::new(1600.0, 610.0));
    play_until(&mut home, 90, "Oiler sends him over the horizon", |app| has(app, "west_bear_over_the_horizon"));
    play_until(&mut home, 40, "Oiler goes back to the shop", |app| residents(app) == ["npc_capital_salvager"]);
}

/// Galwah asks Fia out, Scout goes with them, one of the three wins the last
/// hand, the sharks fight about it, and everybody goes home.
#[test]
fn fia_and_galwah_go_to_the_whistle_and_scout_goes_too() {
    use crate::alices_reading_reaches_bob::dialog_active;
    use crate::common::world::{live_room, settle, stand_primary_at};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::control::{PlayerSlot, SeatActivityPresses};
    use ambition_platformer2d::engine_core as ae;
    use ambition_tables::poker::{rules::{PlayerAction, TablePhase}, Ask, PokerGame, PokerGames};
    const TABLE: &str = "wet_whistle_date";
    fn table(app: &App) -> Option<std::sync::Arc<PokerGame>> {
        ambition_tables::claim::games_everywhere::<PokerGames>(app.world()).into_iter().find_map(|games| games.0.get(TABLE).cloned())
    }
    let go = |app: &mut App, room: &str| {
        let body = primary_body(app);
        cross(app, body, PlayerSlot(0), room);
        settle(app);
    };
    let mut app = begin("frontier_capital_salvage", &[&STEPS[..], &["west_bear_over_the_horizon", "west_bear_away", "west_oiler_went_home"]].concat());
    play_until(&mut app, 5, "Galwah climbs up", |app| has(app, "west_galwah_at_the_window"));
    go(&mut app, "frontier_capital_workshop");
    assert!(residents(&mut app).contains(&"npc_galwah".to_owned()), "{:?}", residents(&mut app));
    stand_primary_at(&mut app, ae::Vec2::new(800.0, 1032.0));
    play_until(&mut app, 60, "Fia takes Scout along", |app| has(app, "west_date_agreed"));
    play_until(&mut app, 10, "they go to Dry Dock", |app| live_room(app) == "frontier_main_street");
    play_until(&mut app, 5, "the two go in", |app| has(app, "west_date_at_the_whistle"));
    go(&mut app, "frontier_wet_whistle");
    let here = residents(&mut app);
    assert!(["npc_fia", "npc_galwah"].iter().all(|who| here.contains(&(*who).to_owned())), "{here:?}");
    stand_primary_at(&mut app, ae::Vec2::new(640.0, 480.0));
    play_until(&mut app, 90, "the cards are dealt", |app| has(app, "west_date_dealt") && table(app).is_some());
    for _ in 0..60 * 400 {
        let Some(game) = table(&app) else { break };
        let press = match game.table.phase() {
            TablePhase::Over(_) => Some(ae::ActivityPress::LEAVE),
            _ => game.waits_for().map(|legal| Ask::Act(if legal.can_check { PlayerAction::Check } else { PlayerAction::Call }).press()),
        };
        if let Some(press) = press {
            app.world_mut().resource_mut::<SeatActivityPresses>().press(PlayerSlot(0), press);
        }
        app.update();
    }
    assert!(table(&app).is_none(), "the game ends");
    let winner = ["player", "npc_fia", "npc_galwah"].into_iter().find(|who| has(&app, &ambition_platformer2d::persistence::story::activity_fact(&format!("poker.{TABLE}.last_hand"), who)));
    eprintln!("DATE: the last hand goes to {winner:?}");
    play_until(&mut app, 60, "the brawl begins", |app| has(app, "west_whistle_fight"));
    let from = app.world().resource::<ambition_platformer2d::time::SimTick>().0;
    play_until(&mut app, 80, "the brawl ends", |app| has(app, "west_whistle_quiet"));
    let ticks = app.world().resource::<ambition_platformer2d::time::SimTick>().0 - from;
    eprintln!("DATE: the brawl takes {} s", ticks / 60);
    play_until(&mut app, 20, "the sharks leave", |app| has(app, "west_sharks_gone"));
    stand_primary_at(&mut app, ae::Vec2::new(640.0, 480.0));
    play_until(&mut app, 90, "Fia and Galwah stay for their coffee", |app| has(app, "west_date_over") && !dialog_active(app));
    go(&mut app, "frontier_main_street");
    play_until(&mut app, 5, "they go home", |app| has(app, "west_date_home"));
    go(&mut app, "frontier_capital_workshop");
    stand_primary_at(&mut app, ae::Vec2::new(560.0, 1032.0));
    play_until(&mut app, 30, "Oiler mentions the door", |app| has(app, "west_front_door"));
}

/// Oiler asks the Contrary Mary for a speed, Scout goes along the roofs to the
/// end of the box car that shakes, two bandits want her washers, and the
/// damper is mended.
#[test]
fn scout_and_oiler_mend_the_wagon_that_hums() {
    use crate::common::{base, walk};
    use ambition_app::{AgentAction, Platformer2dSimHarness};
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    let pack = ambition_content::pack::shipped();
    let manifest = ambition_content::worlds::world_manifest();
    let vocabulary = ambition_platformer2d::ldtk_map::LdtkVocabulary::engine();
    let (rooms, _) = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&manifest).unwrap().to_room_parts(&manifest, &vocabulary).unwrap();
    let (begun, room) = ambition_content::start_profile::milestone_save(pack, &rooms, "west.on_the_line").unwrap();
    let mut sim = room_with(&room, begun);
    walk::stand_at_the_arrival(sim.world_mut(), "frontier_belt_capital_platform");

    let west_end = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let west = world.query::<&MovingPlatformSet>().iter(world)
            .find_map(|set| set.0.iter().find(|car| car.id == "frontier_salt_line_coach_1")).expect("the train").pos.x - 304.0;
        west
    };
    // Scout's place along the train, from its west end.
    let along = |sim: &mut Platformer2dSimHarness| sim.observation().player_pos.0 - west_end(sim);
    // Scout crouches on a roof while the freight yard's low bridge comes.
    let duck = |sim: &mut Platformer2dSimHarness, act: AgentAction| {
        let (x, y) = sim.observation().player_pos;
        let bridge = 8.0 * 4096.0 + 3000.0;
        if y < 480.0 && (bridge - 330.0..bridge + 110.0).contains(&x) { AgentAction { move_y: 1.0, ..base() } } else { act }
    };
    let play = |sim: &mut Platformer2dSimHarness, seconds: usize, flag: &str, act: &mut dyn FnMut(&mut Platformer2dSimHarness, usize) -> AgentAction| {
        for frame in 0..60 * seconds {
            if save(sim).flag(flag) {
                eprintln!("RIDE: {flag} after {} s", frame / 60);
                return;
            }
            let act = act(sim, frame);
            let act = duck(sim, act);
            sim.step(AgentAction { confirm: frame % 10 == 0, ..act });
        }
        let at = (sim.observation().player_pos, along(sim));
        let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        let playing = active.iter().map(|run| (run.script_id().to_owned(), format!("{:?}", run.runtime.current_beat()))).collect::<Vec<_>>();
        let failures = format!("{:?}", active.failures());
        let known: Vec<String> = ["west_ride_began", "west_on_the_mary", "west_hum_found", "west_mary_at_copper", "west_copper_quiet", "west_wagon_mended", "west_ride_over"]
            .into_iter().filter(|flag| save(sim).flag(flag)).map(str::to_owned).collect();
        let world = sim.world_mut();
        let here: Vec<_> = world.query::<(&CharacterForm, &ambition_platformer2d::engine_core::BodyKinematics)>().iter(world)
            .map(|(form, body)| (form.id().to_owned(), body.pos.x as i32, body.pos.y as i32)).collect();
        panic!("no `{flag}`: Scout is at {at:?}, after {known:?} with {here:?}, playing {playing:?}, failures {failures}");
    };
    let stay = &mut |_: &mut Platformer2dSimHarness, _: usize| base();
    // This harness has no Yarn runner, so the test gives the answer of the talk.
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data_mut().set_flag("west_ride_began", true);
    play(&mut sim, 20, "west_on_the_mary", stay);
    play(&mut sim, 30, "west_wagon_looked_for", stay);
    assert!((620.0..1180.0).contains(&along(&mut sim)), "on the roof of the second coach: {}", along(&mut sim));
    // Along the roofs: down to the flat car, up on its crates, and from them
    // to the roof of the box car.
    let run_to = |sim: &mut Platformer2dSimHarness, to: f32, seconds: usize| {
        let mut held = 0usize;
        for frame in 0..60 * seconds {
            let at = along(sim);
            if (at - to).abs() < 24.0 {
                sim.step_n(base(), 20);
                return;
            }
            let middle = sim.observation().player_pos.1;
            let jump = held == 0 && to > at && walk::jumps_along_the_train(at, middle);
            held = if jump { 24 } else { held.saturating_sub(1) };
            let act = duck(sim, AgentAction { move_x: (to - at).signum() * if (at - to).abs() < 120.0 { 0.4 } else { 1.0 }, jump, jump_held: held > 0, ..base() });
            sim.step(act);
        }
        panic!("Scout does not come to {to} along the train: {}", along(sim));
    };
    run_to(&mut sim, 1830.0, 20);
    for _ in 0..60 * 4 {
        let act = duck(&mut sim, base());
        sim.step(act);
    }
    assert!(!save(&mut sim).flag("west_hum_found"), "the west end is still");
    run_to(&mut sim, 2160.0, 20);
    play(&mut sim, 10, "west_hum_found", stay);
    play(&mut sim, 300, "west_mary_at_copper", stay);
    play(&mut sim, 60, "west_copper_fight", stay);
    play(&mut sim, 120, "west_copper_quiet", stay);
    play(&mut sim, 60, "west_wagon_shown", stay);
    // The damper is by the track, at the east truck of the box car.
    let pin = 1744.0 + 480.0 - 70.0;
    let feet = ambition_platformer2d::engine_core::Vec2::new(10.0 * 4096.0 + 214.0 + pin - 46.0, 720.0);
    walk::put_feet_on(sim.world_mut(), feet);
    let stop = west_end(&mut sim);
    play(&mut sim, 30, "west_wagon_mended", &mut |_, frame| AgentAction { move_x: if frame % 60 < 3 { 0.4 } else { 0.0 }, attack: frame % 24 == 0, ..base() });
    let came = (0..60 * 20).any(|frame| {
        sim.step(AgentAction { confirm: frame % 10 == 0, ..base() });
        along(&mut sim) > 0.0 && west_end(&mut sim) != stop
    });
    assert!(came, "the train goes on with the two of them on the flat car");
}

/// The talks of Oiler's ride, the way home and the morning after it.
#[test]
fn oiler_takes_scout_out_on_the_line_and_tells_the_others_at_home() {
    use crate::common::world::{live_room, settle, stand_primary_at};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::{characters::control::PlayerSlot, engine_core as ae, persistence::save::AmbitionGameSave};
    let go = |app: &mut App, room: &str| {
        let body = primary_body(app);
        cross(app, body, PlayerSlot(0), room);
        settle(app);
    };
    let mut app = begin("frontier_capital_terminus", &[&STEPS[..], &["west_bear_over_the_horizon", "west_bear_away", "west_oiler_went_home",
        "west_galwah_at_the_window", "west_date_asked", "west_ride_agreed", "west_left_for_the_mary"]].concat());
    play_until(&mut app, 5, "Oiler goes down to the platform", |app| has(app, "west_oiler_on_the_platform"));
    go(&mut app, "frontier_belt");
    stand_primary_at(&mut app, ae::Vec2::new(7.0 * 4096.0 + 1120.0, 590.0));
    play_until(&mut app, 60, "they board the Mary", |app| has(app, "west_on_the_mary"));
    // The ride itself is `scout_and_oiler_mend_the_wagon_that_hums`.
    for fact in ["west_wagon_looked_for", "west_low_bridge_called", "west_hum_found", "west_mary_at_copper", "west_copper_fight", "west_copper_quiet",
        "west_bandits_went_home", "west_wagon_shown", "west_wagon_mended", "west_ride_over"] {
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(fact, true);
    }
    play_until(&mut app, 30, "they go home", |app| live_room(app) == "frontier_capital_terminus");
    play_until(&mut app, 10, "it is morning", |app| has(app, "west_ride_morning"));
    go(&mut app, "frontier_capital_workshop");
    let here = residents(&mut app);
    assert!(["npc_fia", "npc_galwah", "npc_oiler"].iter().all(|who| here.contains(&(*who).to_owned())), "{here:?}");
    stand_primary_at(&mut app, ae::Vec2::new(800.0, 1032.0));
    play_until(&mut app, 60, "Oiler tells them of the hum", |app| has(app, "west_ride_told"));
}

/// After a while in town Oiler asks Scout up to supper, the four of them have
/// it on the loft, Galwah goes home, and the household keeps its hours.
#[test]
fn oiler_asks_scout_up_to_supper_and_the_household_keeps_its_hours() {
    use crate::alices_reading_reaches_bob::dialog_active;
    use crate::common::world::{live_room, settle, stand_primary_at};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core::{self as ae, BodyKinematics};
    use ambition_platformer2d::time::{DayClock, DayCycle};
    const SHOP: &str = "frontier_capital_workshop";
    const LOFT: f32 = 512.0;
    let go = |app: &mut App, room: &str| {
        let body = primary_body(app);
        cross(app, body, PlayerSlot(0), room);
        settle(app);
    };
    let feet = |app: &mut App, who: &str| {
        let world = app.world_mut();
        world.query::<(&CharacterForm, &BodyKinematics)>().iter(world).find(|(form, _)| form.id() == who)
            .map(|(_, body)| body.pos.y + body.size().y / 2.0)
    };
    let hour = |app: &mut App, hour: f32| {
        let cycle = *app.world().resource::<DayCycle>();
        let day = app.world().resource::<DayClock>().day;
        *app.world_mut().resource_mut::<DayClock>() = DayClock { day: day + 1, ..DayClock::at_hour(&cycle, hour) };
    };
    let mut app = begin("frontier_capital_market", &[&STEPS[..], &["west_bear_over_the_horizon", "west_oiler_went_home", "west_galwah_at_the_window",
        "west_date_asked", "west_date_agreed", "west_left_for_the_whistle", "west_date_at_the_whistle", "west_date_talked", "west_date_dealt",
        "west_whistle_fight", "west_whistle_quiet", "west_sharks_gone", "west_date_over", "west_date_home", "west_front_door",
        "milestone.west.bear_over_the_horizon"]].concat());
    play_until(&mut app, 5, "Scout is in town", |app| has(app, "west_day_in_town"));
    go(&mut app, SHOP);
    stand_primary_at(&mut app, ae::Vec2::new(520.0, 1032.0));
    play_until(&mut app, 30, "Oiler asks Scout up", |app| has(app, "west_dinner_agreed"));
    let from = app.world().resource::<ambition_platformer2d::time::SimTick>().0;
    play_until(&mut app, 30, "they are at the table", |app| has(app, "west_went_up"));
    eprintln!("SUPPER: the cut to the table takes {} ticks", app.world().resource::<ambition_platformer2d::time::SimTick>().0 - from);
    play_until(&mut app, 60, "they have supper", |app| has(app, "west_supper_over") && !dialog_active(app));
    play_until(&mut app, 20, "Galwah goes home", |app| has(app, "west_galwah_said_good_night") && !residents(app).contains(&"npc_galwah".to_owned()));
    assert_eq!(live_room(&mut app), SHOP);
    assert!(has(&app, "milestone.west.at_home"));
    // By day at the benches, in the evening on the loft.
    for (at, floor) in [(10.0, 1072.0), (19.0, LOFT)] {
        go(&mut app, "frontier_capital_market");
        hour(&mut app, at);
        for _ in 0..120 { app.update() }
        go(&mut app, SHOP);
        // The clock jumped, so they can still be on the way.
        play_until(&mut app, 90, &format!("the household is in its place at {at}"), |app| {
            ["npc_oiler", "npc_fia"].iter().all(|who| feet(app, who).is_some_and(|y| (y - floor).abs() < 24.0))
        });
    }
    // The neighbors go home too.
    for (who, room) in [("npc_capital_vendor", "frontier_capital_lobby_arcade_grocer"), ("npc_capital_dispatcher", "frontier_capital_lobby_arcade_lodging"),
        ("npc_capital_salvager", "frontier_capital_lobby_cliff_block_1_0")] {
        go(&mut app, room);
        play_until(&mut app, 60, &format!("{who} is at home"), |app| residents(app).contains(&who.to_owned()));
    }
}

/// Scout throws the samples at the site into the outcrop. A thing of one stuff
/// goes whole, a joined thing loses one part, and a part of a gate's
/// controller comes out as clean brass. Then Fia and Galwah go home and tell
/// Oiler.
#[test]
fn the_outcrop_takes_one_part_of_a_joined_thing() {
    use crate::alices_reading_reaches_bob::{dialog_active, tap};
    use crate::common::world::{settle, stand_primary_at};
    use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core::{self as ae, BodyKinematics};
    use ambition_platformer2d::held_items::{GroundItem, ItemCustody};
    const SITE: &str = "frontier_high_country";
    const FLOOR: f32 = 1424.0;
    let go = |app: &mut App, room: &str| {
        let body = primary_body(app);
        cross(app, body, PlayerSlot(0), room);
        settle(app);
    };
    let lying = |app: &mut App, kind: &str| {
        let world = app.world_mut();
        world.query::<(&GroundItem, &ItemCustody, &BodyKinematics)>().iter(world)
            .find(|(item, custody, body)| item.spec.id == kind && custody.in_world() && body.vel == ae::Vec2::ZERO).map(|(_, _, body)| body.pos)
    };
    let in_hand = |app: &mut App, kind: &str| {
        let world = app.world_mut();
        world.query::<(&GroundItem, &ItemCustody)>().iter(world).any(|(item, custody)| item.spec.id == kind && !custody.in_world())
    };
    let throw = |app: &mut App, kind: &str| {
        play_until(app, 20, &format!("a {kind} lies there and nobody is talking"), |app| lying(app, kind).is_some() && !dialog_active(app));
        let at = lying(app, kind).unwrap();
        stand_primary_at(app, ae::Vec2::new(at.x, FLOOR - 40.0));
        for _ in 0..20 { app.update() }
        tap(app, KeyCode::KeyX);
        for _ in 0..30 { app.update() }
        assert!(in_hand(app, kind), "Scout takes the {kind} at {at}");
        stand_primary_at(app, ae::Vec2::new(5180.0, FLOOR - 40.0));
        tap(app, KeyCode::ArrowRight);
        for _ in 0..20 { app.update() }
        tap(app, KeyCode::KeyX);
        let fact = format!("west_outcrop_{kind}");
        play_until(app, 6, &format!("the outcrop takes the {kind}"), |app| has(app, &fact) || has(app, &format!("{fact}_again")));
    };
    let mut app = begin("frontier_capital_market", &[&STEPS[..], &["west_bear_over_the_horizon", "west_oiler_went_home", "west_galwah_at_the_window",
        "west_date_asked", "west_date_agreed", "west_left_for_the_whistle", "west_date_at_the_whistle", "west_date_talked", "west_date_dealt",
        "west_whistle_fight", "west_whistle_quiet", "west_sharks_gone", "west_date_over", "west_date_home", "west_front_door",
        "west_day_in_town", "west_day_after_the_whistle", "west_dinner_asked", "west_dinner_agreed", "west_went_up", "west_supper_over",
        "west_galwah_said_good_night", "milestone.west.bear_over_the_horizon", "milestone.west.at_home"]].concat());
    play_until(&mut app, 5, "another day", |app| has(app, "west_field_day"));
    go(&mut app, "frontier_capital_workshop");
    let fia = |app: &mut App| {
        let world = app.world_mut();
        world.query::<(&CharacterForm, &BodyKinematics)>().iter(world).find(|(form, _)| form.id() == "npc_fia").map(|(_, body)| body.pos)
    };
    let at = fia(&mut app).expect("Fia is in the shop");
    stand_primary_at(&mut app, at - ae::Vec2::new(60.0, 0.0));
    play_until(&mut app, 60, "Scout says yes", |app| has(app, "west_fia_set_out"));
    go(&mut app, "frontier_capital_terminus");
    play_until(&mut app, 10, "they are ahead", |app| has(app, "west_fia_went_ahead"));
    go(&mut app, SITE);
    crate::common::world::clear_the_foes(&mut app);
    stand_primary_at(&mut app, ae::Vec2::new(5130.0, FLOOR - 40.0));
    play_until(&mut app, 60, "Scout is at the site", |app| has(app, "west_research_began") && !dialog_active(app));
    for kind in ["field_stone", "glass_jar", "mine_lantern", "rock_hammer"] {
        throw(&mut app, kind);
        let left = match kind { "mine_lantern" => Some("lantern_frame"), "rock_hammer" => Some("hammer_handle"), _ => None };
        for _ in 0..60 { app.update() }
        for remains in ["lantern_frame", "hammer_handle"] {
            assert!(left != Some(remains) || lying(&mut app, remains).is_some(), "the {kind} leaves a {remains}");
        }
    }
    play_until(&mut app, 60, "Fia brings out the part", |app| has(app, "west_part_brought_out"));
    throw(&mut app, "gate_part");
    play_until(&mut app, 60, "they talk about it", |app| has(app, "west_research_over"));
    assert!(lying(&mut app, "gate_part_clean").is_some(), "the brass is left");
    play_until(&mut app, 10, "they set out for home", |app| has(app, "west_left_the_site"));
    go(&mut app, "frontier_capital_terminus");
    play_until(&mut app, 10, "they are home", |app| has(app, "west_home_before_scout"));
    go(&mut app, "frontier_capital_workshop");
    play_until(&mut app, 90, "Oiler hears it", |app| has(app, "west_research_told") && !dialog_active(app));
    play_until(&mut app, 5, "the milestone is reached", |app| has(app, "milestone.west.the_part_is_clean"));
}
