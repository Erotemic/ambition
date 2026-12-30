//! A JOURNEY OVER ROOMS (`body/journey.rs`,
//! `docs/systems/character-journeys.md`): Alice lodges at
//! the Plough in Hobford. From there she walks up to Garrett's workshop by
//! Hobford, the millstream and the lane; when her visit ends she walks home
//! the same way. She is live where a room is live and walks in simulation
//! time where none is. She is one occurrence: the Alice that Scout meets
//! anywhere on the way is the one who walks.
//!
//! The game begins with Alice on the lane, at her survey station. A test of
//! the walk up from the Plough sends her home first
//! ([`alice_lodges_at_the_plough`]).

use ambition_platformer2d::actors::body::journey::Journeys;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts};
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;

use crate::common::base;
use crate::common::scenario::Scenario;

const WORKSHOP: &str = "intro_wake_room";
const WOODS: &str = "intro_woods";
const VILLAGE: &str = "intro_hobford";
const PLOUGH: &str = "hobford_plough";
/// Up to the workshop, as the wake scene sends her.
const TO_THE_WORKSHOP: &str = "actor.travel_to npc_alice intro_wake_room alice_visit keeps_to_its_tasks alice_at_the_workshop";
/// And home, as her visit's last line sends her.
const HOME: &str = "actor.travel_to npc_alice hobford_plough alice_lodging keeps_to_its_tasks alice_back_at_the_plough";

/// The live bodies of Alice, with their occurrence and feet.
fn alices(sim: &mut ambition_app::Platformer2dSimHarness) -> Vec<(Entity, SimId, ae::Vec2)> {
    let world = sim.world_mut();
    world
        .query::<(Entity, &SimId, &CharacterForm, &ae::BodyKinematics)>()
        .iter(world)
        .filter(|(_, _, form, _)| form.id() == "npc_alice")
        .map(|(entity, id, _, kin)| (entity, id.clone(), ae::Vec2::new(kin.pos.x, kin.pos.y + kin.size().y * 0.5)))
        .collect()
}

/// Alice's one live body, if she is live. Two is a duplicate and fails.
fn alice_live(sim: &mut ambition_app::Platformer2dSimHarness) -> Option<(SimId, ae::Vec2)> {
    let found = alices(sim);
    assert!(found.len() <= 1, "one Alice at most, found {}", found.len());
    found.into_iter().next().map(|(_, id, feet)| (id, feet))
}

fn whereabouts(sim: &ambition_app::Platformer2dSimHarness, id: &SimId) -> Option<OccurrenceWhereabouts> {
    sim.world().resource::<AuthoredOccurrences>().whereabouts(id).cloned()
}

fn flag(sim: &ambition_app::Platformer2dSimHarness, name: &str) -> bool {
    sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(name)
}

/// Alice's occurrence: the journey's record names it from the first tick.
/// Other residents keep journeys of their own, so hers is the one that
/// writes `arrival` when it ends.
fn traveler(sim: &ambition_app::Platformer2dSimHarness, arrival: &str) -> SimId {
    let records = &sim.world().resource::<Journeys>().records;
    records
        .iter()
        .find(|(_, record)| record.arrival_fact.as_deref() == Some(arrival))
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| panic!("Alice's journey is recorded: {records:?}"))
}

/// Send Alice home from the lane, quickly, and wait until she is there.
fn alice_lodges_at_the_plough(scenario: &mut Scenario) {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;
    scenario.sim.world_mut().insert_resource(DormantJourneyPace(8));
    scenario
        .run("actor.travel_to npc_alice hobford_plough alice_lodging keeps_to_its_tasks alice_lodged_before_the_test")
        .expect("she is sent home");
    let id = traveler(&scenario.sim, "alice_lodged_before_the_test");
    for _ in 0..60 * 120 {
        scenario.sim.step(base());
        if !scenario.sim.world().resource::<Journeys>().records.contains_key(&id) {
            break;
        }
    }
    assert!(flag(&scenario.sim, "alice_lodged_before_the_test"), "premise: she is at the Plough: {:?}", whereabouts(&scenario.sim, &id));
    scenario.sim.world_mut().insert_resource(DormantJourneyPace::default());
}

fn cross(scenario: &mut Scenario, room: &str) {
    let body = crate::neighbor_prefetch_prepares_rooms::alice(scenario.sim.app_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(scenario.sim.app_mut(), body, PlayerSlot(0), room);
}

/// Step until Alice is live, for at most `seconds`; print her row's rooms.
fn until_alice_is_live(scenario: &mut Scenario, id: &SimId, seconds: u32) -> Vec<String> {
    let mut rows = Vec::new();
    for _ in 0..60 * seconds {
        scenario.sim.step(base());
        if let Some(OccurrenceWhereabouts::Placed { room, .. }) = whereabouts(&scenario.sim, id) {
            if rows.last() != Some(&room) {
                rows.push(room);
            }
        }
        if alice_live(&mut scenario.sim).is_some() {
            break;
        }
    }
    rows
}

/// Step while Alice is live, recording her feet; stop when she leaves the
/// live rooms or after `seconds`.
fn walk_while_live(scenario: &mut Scenario, seconds: u32, done: impl Fn(&Scenario) -> bool) -> Vec<ae::Vec2> {
    let mut path = Vec::new();
    for _ in 0..60 * seconds {
        scenario.sim.step(base());
        match alice_live(&mut scenario.sim) {
            Some((_, feet)) => path.push(feet),
            None => break,
        }
        if done(scenario) {
            break;
        }
    }
    path
}

/// What Alice's live body is doing, for a failure message: her journey,
/// her visit and her leaving.
fn alice_state(sim: &mut ambition_app::Platformer2dSimHarness) -> String {
    use ambition_platformer2d::actors::body::direction::Leaving;
    use ambition_platformer2d::actors::body::journey::Journey;
    use ambition_platformer2d::actors::body::visit::Visit;
    let world = sim.world_mut();
    world
        .query::<(&CharacterForm, &ae::BodyKinematics, Option<&Journey>, Option<&Visit>, Option<&Leaving>)>()
        .iter(world)
        .filter(|(form, ..)| form.id() == "npc_alice")
        .map(|(_, kin, journey, visit, leaving)| {
            format!("at {:?} vel {:?}; {journey:?}; {:?}; {:?}", kin.pos, kin.vel, visit.map(|v| (v.place, v.outcome)), leaving.map(|l| (&l.zone, l.refused)))
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn largest_step(path: &[ae::Vec2]) -> f32 {
    path.windows(2).map(|pair| (pair[1] - pair[0]).length()).fold(0.0_f32, f32::max)
}

/// ⭐ SCOUT STAYS IN THE WORKSHOP, AND ALICE COMES UP FROM THE PLOUGH. No
/// room of hers is live: her row goes from the Plough to Hobford, the
/// meadow and the woods in route order, in simulation time. She comes in
/// at the foot of the lane as a body and walks up to her place by the bench; the
/// arrival writes its fact only then. Then she walks home: down the lane
/// to the woods, and on in simulation time to the Plough.
#[test]
fn alice_comes_up_to_the_workshop_and_walks_home() {
    let mut scenario = Scenario::in_the_workshop_after_the_first_scene();
    alice_lodges_at_the_plough(&mut scenario);
    scenario.run(TO_THE_WORKSHOP).expect("her journey is admitted while no room of hers is live");
    let id = traveler(&scenario.sim, "alice_at_the_workshop");
    let rows = until_alice_is_live(&mut scenario, &id, 300);
    eprintln!("[journey] Alice's row went by {rows:?}");
    assert_eq!(rows.first().map(String::as_str), Some(PLOUGH), "she set off from her lodging: {rows:?}");
    for room in [VILLAGE, WOODS] {
        assert!(rows.iter().any(|seen| seen == room), "she came by `{room}`: {rows:?}");
    }
    let (walker, entered) = alice_live(&mut scenario.sim).expect("Alice came into the workshop");
    assert_eq!(walker, id, "the Alice who comes in is the one who walked");
    assert!(!flag(&scenario.sim, "alice_at_the_workshop"), "no arrival before she stands there");
    eprintln!("[journey] Alice comes into the workshop at {entered:?}");
    let path = walk_while_live(&mut scenario, 150, |scenario| flag(&scenario.sim, "alice_at_the_workshop"));
    assert!(flag(&scenario.sim, "alice_at_the_workshop"), "she reached her place by the bench: {}", alice_state(&mut scenario.sim));
    assert!(largest_step(&path) < 40.0, "she walked in, no jump: {}", largest_step(&path));
    let at = path.last().copied().unwrap_or(entered);
    assert!((at - entered).length() > 150.0, "she walked from the door to the bench: {entered:?} -> {at:?}");

    scenario.run(HOME).expect("she sets off home");
    let path = walk_while_live(&mut scenario, 150, |_| false);
    assert!(alice_live(&mut scenario.sim).is_none(), "she walked out and down the lane");
    assert!(largest_step(&path) < 40.0, "she walked out, no jump");
    // The valley road home is five rooms of about 3,000 px: walk its unseen
    // legs quickly. The rooms and their order are the same.
    scenario.sim.world_mut().insert_resource(ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace(8));
    let mut home_rows = Vec::new();
    for _ in 0..60 * 300 {
        scenario.sim.step(base());
        if let Some(OccurrenceWhereabouts::Placed { room, .. }) = whereabouts(&scenario.sim, &id) {
            if home_rows.last() != Some(&room) {
                home_rows.push(room);
            }
        }
        if flag(&scenario.sim, "alice_back_at_the_plough") {
            break;
        }
    }
    eprintln!("[journey] home by {home_rows:?}");
    assert!(flag(&scenario.sim, "alice_back_at_the_plough"), "she reached the Plough: {home_rows:?}");
    assert_eq!(home_rows.first().map(String::as_str), Some(WOODS), "out by the woods road: {home_rows:?}");
    assert_eq!(home_rows.last().map(String::as_str), Some(PLOUGH));
    assert!(!scenario.sim.world().resource::<Journeys>().records.contains_key(&id), "the journey is done");

    cross(&mut scenario, PLOUGH);
    scenario.sim.step_n(base(), 30);
    let (walker, _) = alice_live(&mut scenario.sim).expect("Scout finds Alice at the Plough");
    assert_eq!(walker, id, "the Alice at the Plough is the one who walked");
}

/// ⭐ SCOUT GOES AHEAD AND MEETS HER ON THE WAY. Scout waits in the woods;
/// Alice comes in from the meadow as a body, walks across the woods and
/// goes on up the lane.
#[test]
fn scout_waits_in_the_woods_and_sees_alice_walk_through() {
    let mut scenario = Scenario::in_the_workshop_after_the_first_scene();
    alice_lodges_at_the_plough(&mut scenario);
    cross(&mut scenario, WOODS);
    scenario.sim.step_n(base(), 30);
    assert!(alice_live(&mut scenario.sim).is_none(), "premise: Alice is not in the woods");
    scenario.run(TO_THE_WORKSHOP).expect("her journey is admitted");
    let id = traveler(&scenario.sim, "alice_at_the_workshop");
    let rows = until_alice_is_live(&mut scenario, &id, 300);
    let (_, entered) = alice_live(&mut scenario.sim).unwrap_or_else(|| panic!("Alice came into the lane: {rows:?}"));
    eprintln!("[journey] Alice comes into the lane at {entered:?} after {rows:?}");
    let path = walk_while_live(&mut scenario, 120, |_| false);
    assert!(largest_step(&path) < 40.0, "she walked across the lane, no jump: {}", largest_step(&path));
    let walked = path.last().map_or(0.0, |at| (*at - entered).length());
    assert!(walked > 200.0, "she crossed the lane: {walked} px; {}", alice_state(&mut scenario.sim));
    assert!(alice_live(&mut scenario.sim).is_none(), "she went on toward the workshop");
    assert!(matches!(whereabouts(&scenario.sim, &id), Some(OccurrenceWhereabouts::Placed { room, .. }) if room == WORKSHOP),
        "her row is in the workshop");
}

/// ⭐ SCOUT FOLLOWS HER OUT. When she walks out of the workshop, Scout goes
/// the same way soon after: the woods are built with her in it, at
/// her row, still walking home, not stood at her start or her end.
#[test]
fn scout_follows_alice_out_of_the_workshop() {
    let mut scenario = Scenario::in_the_workshop_after_the_first_scene();
    scenario.run(TO_THE_WORKSHOP).expect("her journey is admitted");
    let id = traveler(&scenario.sim, "alice_at_the_workshop");
    until_alice_is_live(&mut scenario, &id, 300);
    walk_while_live(&mut scenario, 150, |scenario| flag(&scenario.sim, "alice_at_the_workshop"));
    scenario.run(HOME).expect("she sets off home");
    walk_while_live(&mut scenario, 150, |_| false);
    assert!(alice_live(&mut scenario.sim).is_none(), "premise: she walked out");
    cross(&mut scenario, WOODS);
    scenario.sim.step_n(base(), 10);
    let (walker, first) = alice_live(&mut scenario.sim).expect("Scout finds her in the lane");
    assert_eq!(walker, id);
    let path = walk_while_live(&mut scenario, 120, |_| false);
    eprintln!("[journey] in the lane from {first:?}, {} ticks live", path.len());
    let walked = path.last().map_or(0.0, |at| (*at - first).length());
    assert!(walked > 200.0, "she walks on through the lane: {walked} px");
    assert!(largest_step(&path) < 40.0, "no jump: {}", largest_step(&path));
    assert!(matches!(whereabouts(&scenario.sim, &id), Some(OccurrenceWhereabouts::Placed { room, .. }) if room == "intro_high_meadow"),
        "Alice must go on to the meadow while Scout watches: {}", alice_state(&mut scenario.sim));

    // Scout goes ahead to the Plough and waits: she comes in and walks to
    // her lodging.
    cross(&mut scenario, PLOUGH);
    let rows = until_alice_is_live(&mut scenario, &id, 300);
    assert!(alice_live(&mut scenario.sim).is_some(), "she comes into the Plough: {rows:?}; {:?}",
        scenario.sim.world().resource::<Journeys>().records);
    walk_while_live(&mut scenario, 60, |scenario| flag(&scenario.sim, "alice_back_at_the_plough"));
    assert!(flag(&scenario.sim, "alice_back_at_the_plough"), "she reached her lodging: {}", alice_state(&mut scenario.sim));
}

/// ⭐ A ROAD THE GRAPH HAS AND HER BODY CANNOT TAKE, UNTIL IT OPENS. The
/// gate clearing joins the gate's freight store past the barrier, which
/// stays down until its lever is pulled. Alice, by the gate office on the
/// near side, is sent to the store: her legs cannot pass the barrier, so her
/// leg fails (a setback) where she stands, with no arrival fact. It stays
/// her intention: when the barrier is lifted, the same journey takes her
/// through it and on to the store.
#[test]
fn a_closed_barrier_holds_her_journey_until_it_opens() {
    use ambition_platformer2d::actors::body::journey::{Journey, JourneyOutcome};
    const CLEARING: &str = "intro_gate_clearing";
    const STORE: &str = "hobford_gate_freight_store";
    const TO_THE_STORE: &str = "actor.travel_to npc_alice hobford_gate_freight_store hobford_gate_freight_store keeps_to_its_tasks alice_in_the_store";
    let mut scenario = Scenario::in_room(CLEARING);
    scenario
        .run("actor.travel_to npc_alice intro_gate_clearing alice_gate_wait keeps_to_its_tasks alice_at_the_gate")
        .expect("she is sent to the gate");
    let id = traveler(&scenario.sim, "alice_at_the_gate");
    let rows = until_alice_is_live(&mut scenario, &id, 400);
    assert!(alice_live(&mut scenario.sim).is_some(), "premise: Alice came into the clearing: {rows:?}");
    walk_while_live(&mut scenario, 90, |scenario| flag(&scenario.sim, "alice_at_the_gate"));
    assert!(flag(&scenario.sim, "alice_at_the_gate"), "premise: she reached the gate office: {}", alice_state(&mut scenario.sim));
    assert!(!flag(&scenario.sim, "hobford_barrier_lifted"), "premise: the barrier is down");

    let journey = |scenario: &mut Scenario| {
        let world = scenario.sim.world_mut();
        world.query::<(&CharacterForm, &Journey)>().iter(world).find(|(form, _)| form.id() == "npc_alice").map(|(_, journey)| journey.clone())
    };
    scenario.run(TO_THE_STORE).expect("the journey is admitted: the graph has a road");
    let mut set_back = false;
    for _ in 0..60 * 120 {
        scenario.sim.step(base());
        if journey(&mut scenario).is_some_and(|journey| journey.setbacks > 0) {
            set_back = true;
            break;
        }
    }
    eprintln!("[journey] to the store with the barrier down: {:?}; {}", journey(&mut scenario), alice_state(&mut scenario.sim));
    assert!(set_back, "her leg past the barrier fails: a setback");
    assert_eq!(journey(&mut scenario).map(|journey| journey.outcome), Some(JourneyOutcome::Pending), "and still her intention");
    assert!(!flag(&scenario.sim, "alice_in_the_store"), "no false arrival");
    assert!(alice_live(&mut scenario.sim).is_some(), "she is still in the clearing");

    scenario.run("world.set_flag hobford_barrier_lifted true").expect("the barrier is lifted");
    walk_while_live(&mut scenario, 150, |_| false);
    eprintln!("[journey] to the store with the barrier up: {:?}; {}", journey(&mut scenario), alice_state(&mut scenario.sim));
    assert!(alice_live(&mut scenario.sim).is_none(), "the same journey took her out of the clearing past the barrier");
    for _ in 0..60 * 120 {
        scenario.sim.step(base());
        if flag(&scenario.sim, "alice_in_the_store") {
            break;
        }
    }
    assert!(flag(&scenario.sim, "alice_in_the_store"), "and reached the store: {:?}", whereabouts(&scenario.sim, &id));
    assert!(matches!(whereabouts(&scenario.sim, &id), Some(OccurrenceWhereabouts::Placed { room, .. }) if room == STORE));
}

/// ⭐ A TRAVELER WHO IS DOWN GOES NO FURTHER. Alice is felled on her way
/// home across the workshop: her journey is refused (`incapacitated`), no
/// record is left, and nothing walks her on unseen: her row stays in the
/// workshop and the arrival fact is never written.
#[test]
fn a_traveler_felled_on_the_way_goes_no_further() {
    use ambition_platformer2d::actors::body::journey::{Journey, JourneyOutcome, JourneyRefusal};
    use ambition_platformer2d::characters::actor::BodyHealth;
    let mut scenario = Scenario::in_the_workshop_after_the_first_scene();
    scenario.run(TO_THE_WORKSHOP).expect("her journey is admitted");
    let id = traveler(&scenario.sim, "alice_at_the_workshop");
    until_alice_is_live(&mut scenario, &id, 300);
    walk_while_live(&mut scenario, 150, |scenario| flag(&scenario.sim, "alice_at_the_workshop"));
    scenario.run(HOME).expect("she sets off home");
    scenario.sim.step_n(base(), 60);
    {
        // The fixture fells her: what felled her is not the subject.
        let world = scenario.sim.world_mut();
        let mut bodies = world.query::<(&CharacterForm, &mut BodyHealth)>();
        let (_, mut health) = bodies.iter_mut(world).find(|(form, _)| form.id() == "npc_alice").expect("Alice is live");
        let current = health.current();
        health.damage(current);
    }
    scenario.sim.step_n(base(), 10);
    let outcome = {
        let world = scenario.sim.world_mut();
        world.query::<(&CharacterForm, &Journey)>().iter(world).find(|(form, _)| form.id() == "npc_alice").map(|(_, journey)| journey.outcome)
    };
    assert_eq!(outcome, Some(JourneyOutcome::Refused(JourneyRefusal::Incapacitated)), "the journey ends where she fell");
    assert!(!scenario.sim.world().resource::<Journeys>().records.contains_key(&id), "no record walks her on unseen");
    scenario.sim.step_n(base(), 60 * 60);
    assert!(!flag(&scenario.sim, "alice_back_at_the_plough"), "she never arrives");
    assert!(matches!(whereabouts(&scenario.sim, &id), Some(OccurrenceWhereabouts::Placed { room, .. }) if room == WORKSHOP),
        "her row stays in the workshop: {:?}", whereabouts(&scenario.sim, &id));
}

/// ⭐ SCOUT RESTS BEFORE HER VISIT ENDS, AND THE NIGHT WAITS FOR HER. Scout
/// declines the trip and asks Garrett to rest. Garrett sends her
/// home, she walks out of the yard, and only then does the night fall (the raid comes
/// in the night, in the barn).
#[test]
fn scout_rests_before_her_visit_ends_and_the_night_waits_for_her() {
    use crate::alices_reading_reaches_bob::{converse, flag as app_flag, the_shipped_session};
    let mut app = the_shipped_session();
    app.world_mut().insert_resource(ambition_platformer2d::authored_logic::AuthoredVerdictLog::default());
    let body = crate::neighbor_prefetch_prepares_rooms::alice(&mut app);
    // The wake scene sends her up from the Plough.
    crate::neighbor_prefetch_prepares_rooms::cross(&mut app, body, PlayerSlot(0), WORKSHOP);
    converse(&mut app, "npc_alice", &["Not today.", "I'll stay here today.", "‹go›"]);
    assert!(app_flag(&app, "alice_met_scout"));
    assert!(app_flag(&app, "intro_recharge_ready"));
    let lines = converse(&mut app, "npc_creator", &["I'd like to rest.", "Rest until morning."]);
    let state = |app: &mut bevy::prelude::App| {
        use ambition_platformer2d::actors::body::journey::Journey;
        let world = app.world_mut();
        let alice: Vec<String> = world
            .query::<(&CharacterForm, &ae::BodyKinematics, Option<&Journey>)>()
            .iter(world)
            .filter(|(form, ..)| form.id() == "npc_alice")
            .map(|(_, kin, journey)| format!("at {:?}: {journey:?}", kin.pos))
            .collect();
        let records = format!("{:?}", world.resource::<Journeys>().records);
        format!("{alice:?}; records {records}")
    };
    eprintln!("[journey] Garrett said {lines:?}; {}", state(&mut app));
    for verdict in app.world().resource::<ambition_platformer2d::authored_logic::AuthoredVerdictLog>().recent() {
        if format!("{verdict:?}").contains("travel_to") {
            eprintln!("[journey] verdict {verdict:?}");
        }
    }
    assert!(lines.iter().any(|line| line.contains("back in")), "Garrett sends her home: {lines:?}");
    let mut gone_at = None;
    for frame in 0..60 * 60 {
        app.update();
        // The yard ends at x 1920; the lane goes on from it in the same room.
        let in_the_yard = {
            let world = app.world_mut();
            world.query::<(&CharacterForm, &ae::BodyKinematics)>().iter(world)
                .any(|(form, kin)| form.id() == "npc_alice" && kin.pos.x < 1920.0)
        };
        if app_flag(&app, "intro_raid_ready") {
            assert!(!in_the_yard, "the night fell on her in the yard: {}", state(&mut app));
        }
        if gone_at.is_none() && !in_the_yard {
            gone_at = Some(frame);
        }
        if app_flag(&app, "intro_raid_ready") {
            break;
        }
    }
    assert!(gone_at.is_some(), "she walked out of the yard: {}", state(&mut app));
    assert!(app_flag(&app, "intro_raid_ready"), "and then the night fell");
}

/// The charge saves first. Only the second answer ends the day.
#[test]
fn charging_then_turning_in_brings_the_morning_and_the_raid() {
    use crate::alices_reading_reaches_bob::{converse, flag as app_flag, the_shipped_session};
    use crate::dev_checks::the_opening_is_played_to_the_inn::charge;
    let mut app = the_shipped_session();
    let body = crate::neighbor_prefetch_prepares_rooms::alice(&mut app);
    crate::neighbor_prefetch_prepares_rooms::cross(&mut app, body, PlayerSlot(0), WORKSHOP);
    use ambition_platformer2d::{characters::actor::BodyHealth, persistence::save::AmbitionGameSave,
        platformer::markers::PrimaryPlayerOnly};
    let player = app.world_mut().query_filtered::<Entity, PrimaryPlayerOnly>().single(app.world()).unwrap();
    app.world_mut().get_mut::<BodyHealth>(player).unwrap().damage(1);
    let greeting = charge(&mut app, &[]);
    assert!(greeting.iter().any(|line| line.contains("Say hello")), "{greeting:?}");
    let health = app.world().get::<BodyHealth>(player).unwrap();
    assert_eq!(health.current(), health.max());
    assert_eq!(app.world().resource::<AmbitionGameSave>().data().checkpoint().unwrap().room_id, WORKSHOP);
    assert!(!app_flag(&app, "intro_rest_requested"));
    converse(&mut app, "npc_alice", &["Not today.", "‹go›"]);
    assert!(app_flag(&app, "alice_met_scout") && !app_flag(&app, "intro_recharge_ready"), "one refusal, no lesson about the charger");
    {
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        save.data_mut().set_flag("alice_errand_accepted", true);
        save.data_mut().set_flag("intro_recharge_ready", true);
    }
    let warning = charge(&mut app, &["Not yet."]);
    assert!(warning.iter().any(|line| line.contains("map for Bob")), "{warning:?}");
    assert!(warning.iter().any(|line| line.contains("ends the day")), "{warning:?}");
    assert!(!app_flag(&app, "intro_rest_requested"));
    charge(&mut app, &["Turn in for the night."]);
    assert!(app_flag(&app, "intro_rest_requested"));
    // Garrett hears them ("Who's there?"), and that line waits for a press.
    let the_raid_scene_plays = |app: &bevy::prelude::App| {
        app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>().iter()
            .any(|scene| scene.script_id() == "intro_raid_at_the_door")
    };
    let mut frames = 0;
    while !the_raid_scene_plays(&app) {
        app.update();
        frames += 1;
        assert!(frames < 60 * 15, "the raid did not come within 15 seconds of the press");
    }
    eprintln!("[charger] the raid scene starts {:.1} s after the press", frames as f32 / 60.0);
}

/// Scout leaves the cottage while Alice walks through the destination.
/// A position sample between preparation and publication must not cost
/// Scout a second press or leave two copies of Alice in the village.
#[test]
fn one_crossing_while_a_traveler_walks_through_the_destination() {
    use ambition_platformer2d::actors::body::journey::DORMANT_POSITION_TICKS;
    use ambition_platformer2d::runtime::journey_dormancy::{advance_dormant_journeys, DormantJourneyPace};
    use ambition_platformer2d::runtime::room_transition::{begin_room_transition_load_system, RoomTransitionLoadState};
    use bevy::prelude::{IntoScheduleConfigs, Update, World};

    let mut scenario = Scenario::in_room("hobford_cottage");
    let sim = &mut scenario.sim;
    sim.world_mut().insert_resource(DormantJourneyPace(8));
    scenario.run(HOME).unwrap();
    let sim = &mut scenario.sim;
    let id = traveler(sim, "alice_back_at_the_plough");
    let in_village = |world: &World| world.resource::<Journeys>().records.get(&id)
        .and_then(|record| record.dormant.as_ref()).is_some_and(|leg| leg.room == VILLAGE);
    for _ in 0..6000 {
        if in_village(sim.world()) { break; }
        bevy::ecs::system::RunSystemOnce::run_system_once(sim.world_mut(), advance_dormant_journeys).unwrap();
    }
    assert!(in_village(sim.world()));
    let mut sampled = false;
    sim.app_mut().add_systems(Update, (move |world: &mut World| {
        if !sampled && world.resource::<RoomTransitionLoadState>().active.as_ref()
            .is_some_and(|load| load.target_room_id() == VILLAGE && load.construction_plan.is_some()) {
            sampled = true;
            for _ in 0..DORMANT_POSITION_TICKS {
                bevy::ecs::system::RunSystemOnce::run_system_once(&mut *world, advance_dormant_journeys).unwrap();
            }
        }
    }).after(begin_room_transition_load_system));
    cross(&mut scenario, VILLAGE);
    let sim = &mut scenario.sim;
    let (walker, entered) = alice_live(sim).expect("Alice is in the village");
    assert_eq!(walker, id);
    sim.step_n(base(), 30);
    assert!(alice_live(sim).is_some_and(|(_, feet)| feet.distance(entered) > 1.0), "Alice continues her walk");
}
