#![cfg(feature = "rl_sim")]

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
use ambition_platformer2d::{
    actors::body::journey::Journeys,
    characters::actor::{BodyHealth, CharacterForm},
    platformer::{
        lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts},
    },
    runtime::journey_dormancy::DormantJourneyPace,
    sprite_sheet::character::PinnedRow,
    time::{DayClock, DayCycle},
};
use bevy::prelude::World;

use crate::common::{base, fixed_60hz_room_sim};
use crate::the_gate_network::{room_with, save};

const MOOR: &str = "intro_moor";
const INN: &str = "hobford_plough";
const LANE: &str = "intro_wake_room";
/// The raised forest: the mine lets out on its crag.
const FOREST: &str = "hobford_ga_viaduct";
const MINE: &str = "intro_salt_run";
const CAVERN: &str = "intro_salt_cavern";
const ROOTS: &str = "intro_salt_roots";

pub(crate) fn set_hour(world: &mut World, hour: f32) {
    let mut clock = DayClock::at_hour(world.resource::<DayCycle>(), hour);
    clock.day = 3;
    *world.resource_mut::<DayClock>() = clock;
}

fn until(sim: &mut Platformer2dSimHarness, ticks: usize, mut done: impl FnMut(&World) -> bool) {
    for _ in 0..ticks {
        sim.step(base());
        if done(sim.world()) {
            return;
        }
    }
    panic!(
        "the party did not reach its next phase: {:?}",
        sim.world().resource::<Journeys>().records
    );
}

pub(crate) fn trip_condition(world: &World, condition: &str) -> bool {
    matches!(
        world.resource::<ConditionCatalog>().evaluate(
            world,
            &ConditionId::new("expedition", condition),
            &[AuthoredArg::Name("salt_mine_check".into())],
            &AuthoredAsk::new("test", "did the party return"),
        ),
        ConditionOutcome::Satisfied
    )
}

fn reported_return(world: &World) -> bool {
    trip_condition(world, "returned")
}

fn examining_the_seam(sim: &mut Platformer2dSimHarness) -> bool {
    let world = sim.world_mut();
    world
        .query::<(&CharacterForm, &PinnedRow)>()
        .iter(world)
        .any(|(form, pin)| form.id() == "npc_hobford_cricket" && pin.rows == ["inspect_mineral"])
}

/// Where the party is and what each member does, for a failure to say.
fn party_state(sim: &mut Platformer2dSimHarness) -> String {
    use ambition_platformer2d::combat::held_items::HeldItem;
    use ambition_platformer2d::engine_core::BodyKinematics;
    let phases: Vec<&str> = ["preparing", "outbound", "gathering", "at_site", "returning", "turned_back", "injury", "returned"]
        .into_iter().filter(|phase| trip_condition(sim.world(), phase)).collect();
    let world = sim.world_mut();
    let bodies: Vec<String> = world
        .query::<(&CharacterForm, &BodyKinematics, &BodyHealth, Option<&PinnedRow>, Option<&HeldItem>)>()
        .iter(world)
        .map(|(form, kin, health, pin, held)| format!(
            "{} at {:.0},{:.0} moves {:.1},{:.1} health {} row {:?} holds {:?}", form.id(), kin.pos.x, kin.pos.y,
            kin.vel.x, kin.vel.y, health.current(), pin.map(|pin| &pin.rows), held.map(|held| held.id())))
        .collect();
    format!("{phases:?}; {bodies:#?}; {:?}", world.resource::<Journeys>().records)
}

fn hurt_cricket(sim: &mut Platformer2dSimHarness, damage: i32) {
    let world = sim.world_mut();
    let (_, mut health) = world
        .query::<(&CharacterForm, &mut BodyHealth)>()
        .iter_mut(world)
        .find(|(form, _)| form.id() == "npc_hobford_cricket")
        .unwrap();
    let before = health.current();
    health.damage(damage);
    assert_eq!(health.current(), before - damage);
    assert!(health.alive());
}

#[test]
fn the_mine_party_keeps_its_activity_across_a_reload() {
    let mut sim = fixed_60hz_room_sim(MOOR);
    sim.step(base());
    set_hour(sim.world_mut(), 10.2);
    let outward = |world: &World| {
        world
            .resource::<Journeys>()
            .records
            .values()
            .filter(|trip| trip.place.starts_with("@salt_mine_"))
            .count()
    };
    until(&mut sim, 90, |world| trip_condition(world, "preparing"));
    assert_eq!(outward(sim.world()), 0);
    set_hour(sim.world_mut(), 10.45);
    until(&mut sim, 90, |world| outward(world) == 5);
    let party = sim
        .world()
        .resource::<Journeys>()
        .records
        .iter()
        .filter(|(_, trip)| trip.place.starts_with("@salt_mine_"))
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    assert!(!reported_return(sim.world()));

    sim.step_n(base(), 61);
    let (traveler, leg) = party
        .iter()
        .find_map(|id| {
            let leg = sim.world().resource::<Journeys>().records[id].dormant.as_ref()?;
            (leg.walked > 45 && leg.ticks > leg.walked + 45).then(|| (id.clone(), leg.clone()))
        })
        .expect("one party member is underway in an unloaded room");
    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with(MOOR, saved);
    assert_eq!(outward(sim.world()), 5);
    let restored = sim.world().resource::<Journeys>().records[&traveler]
        .dormant.as_ref().unwrap();
    assert_eq!(restored.room, leg.room);
    assert_eq!(restored.hop, leg.hop);
    assert!(restored.walked >= leg.walked - 14);
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    let scout = crate::common::walk::the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(
        sim.app_mut(),
        scout,
        ambition_platformer2d::characters::control::PlayerSlot(0),
        LANE,
    );
    until(&mut sim, 2200, |world| trip_condition(world, "gathering"));
    sim.step_n(base(), 30);
    assert!(trip_condition(sim.world(), "gathering"));
    // The mine's boss was beaten since the last rest: this is about the survey,
    // and a party that the slug has hurt goes home before it.
    // (`the_mine_party_fights_the_vermin_and_the_boss` is the fight.)
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut()
        .set_boss("intro_salt_run_great_slug", ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared);
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
    let scout = crate::common::walk::the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(
        sim.app_mut(),
        scout,
        ambition_platformer2d::characters::control::PlayerSlot(0),
        ROOTS,
    );
    // The party can go on without the last arrival. Cricket starts the survey.
    until(&mut sim, 7500, |world| trip_condition(world, "at_site"));
    assert!(!reported_return(sim.world()));
    for _ in 0..180 {
        if examining_the_seam(&mut sim) {
            break;
        }
        sim.step(base());
    }
    assert!(examining_the_seam(&mut sim), "Cricket examines the seam before saving: {}", party_state(&mut sim));
    let clock = *sim.world().resource::<DayClock>();
    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with(ROOTS, saved.clone());
    let after = *sim.world().resource::<DayClock>();
    let minute = sim.world().resource::<DayCycle>().day_length_s / 1440.0;
    assert_eq!(after.day, clock.day);
    assert!(after.seconds >= clock.seconds - minute, "the survey keeps its elapsed time: {clock:?} -> {after:?}");
    for _ in 0..180 {
        if examining_the_seam(&mut sim) {
            break;
        }
        sim.step(base());
    }
    assert!(examining_the_seam(&mut sim), "Cricket resumes her work after loading: {:?}", sim.world().resource::<Journeys>().records);
    sim.world_mut().insert_resource(DormantJourneyPace(240));

    hurt_cricket(&mut sim, 1);
    until(&mut sim, 1500, |world| {
        party.iter().any(|id| {
            matches!(world.resource::<AuthoredOccurrences>().whereabouts(id),
                Some(OccurrenceWhereabouts::Placed { room, .. }) if room == FOREST)
        })
    });
    until(&mut sim, 1800, |world| {
        party.iter().all(|id| {
            !matches!(world.resource::<AuthoredOccurrences>().whereabouts(id),
                Some(OccurrenceWhereabouts::Placed { room, .. }) if room == ROOTS)
        })
    });
    until(&mut sim, 600, reported_return);
    for id in &party {
        assert!(
            matches!(sim.world().resource::<AuthoredOccurrences>().whereabouts(id),
            Some(OccurrenceWhereabouts::Placed { room, .. }) if room == INN)
        );
    }
    assert!(reported_return(room_with(MOOR, save(&mut sim)).world()));

    // A recorded death during the survey sends the others home. A missing
    // worker must never be counted at the seam or assigned another journey.
    let lost = party[0].clone();
    let mut bereaved = saved.clone();
    bereaved.set_flag(ambition_platformer2d::persistence::save_data::enemy_dead_flag(
        &lost.placement_key().expect("a resident has a placement"),
    ), true);
    let mut survivors = room_with(MOOR, bereaved);
    survivors.world_mut().insert_resource(DormantJourneyPace(240));
    until(&mut survivors, 2400, |world| trip_condition(world, "loss"));
    assert!(trip_condition(survivors.world(), "turned_back"));
    assert!(!survivors.world().resource::<Journeys>().records.contains_key(&lost));
    for id in &party[1..] {
        assert!(matches!(survivors.world().resource::<AuthoredOccurrences>().whereabouts(id),
            Some(OccurrenceWhereabouts::Placed { room, .. }) if room == INN));
    }
    drop(survivors);

    let mut sim = room_with(ROOTS, saved);
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    hurt_cricket(&mut sim, 8);
    until(&mut sim, 2400, |world| trip_condition(world, "injury"));
    assert!(trip_condition(sim.world(), "turned_back"));
    assert!(!reported_return(sim.world()));
    assert!(trip_condition(room_with(MOOR, save(&mut sim)).world(), "injury"));
}

/// The party does not walk past the vermin of the mine: it fights the rats on
/// its road and wakes the mine's boss, with Scout too far off to be in either
/// fight. No member dies of it: a party goes home hurt.
#[test]
fn the_mine_party_fights_the_vermin_and_the_boss() {
    use ambition_platformer2d::boss_encounter::BossConfig;
    use ambition_platformer2d::platformer::sim_id::SimId;
    let mut sim = fixed_60hz_room_sim(LANE);
    sim.step(base());
    set_hour(sim.world_mut(), 10.2);
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    until(&mut sim, 90, |world| trip_condition(world, "preparing"));
    set_hour(sim.world_mut(), 10.45);
    until(&mut sim, 2600, |world| trip_condition(world, "outbound"));
    let scout = crate::common::walk::the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(
        sim.app_mut(),
        scout,
        ambition_platformer2d::characters::control::PlayerSlot(0),
        MINE,
    );
    // The health of each foe, by its placement, and of each member.
    let health = |sim: &mut Platformer2dSimHarness, who: &str| -> Option<(i32, i32)> {
        let world = sim.world_mut();
        world
            .query::<(&CharacterForm, &BodyHealth, Option<&BossConfig>)>()
            .iter(world)
            .find(|(form, ..)| form.id() == who)
            .map(|(_, health, _)| (health.current(), health.max()))
    };
    let mut hurt = std::collections::BTreeSet::new();
    let members = ["npc_hobford_duckworth", "npc_hobford_cricket", "npc_fantasy_knight", "npc_hobford_caper", "npc_hobford_jean_claude"];
    use ambition_platformer2d::engine_core::{BodyKinematics, MotionModel};
    use ambition_platformer2d::combat::actor_tuning::ActorPolicy;
    let mut first_contact = None;
    let mut first_hit = None;
    let mut under = [0; 5];
    let mut saw_ceiling = false;
    let mut longest = 0;
    let mut in_cavern = false;
    let mut elementals = std::collections::BTreeSet::new();
    let mut still_fighting = true;
    for tick in 0..9000 {
        // Follow the party past the last rat. Watch the slug from the gallery.
        if !in_cavern && !still_fighting && hurt.contains("plague_rat") {
            crate::neighbor_prefetch_prepares_rooms::cross(
                sim.app_mut(), scout, ambition_platformer2d::characters::control::PlayerSlot(0), CAVERN,
            );
            in_cavern = true;
        }
        sim.teleport_player(if in_cavern { (108.0, 280.0) } else { (224.0, 168.0) });
        sim.step(base());
        let world = sim.world_mut();
        if !in_cavern {
            still_fighting = false;
            for (id, form, health) in world.query::<(&SimId, &CharacterForm, &BodyHealth)>().iter(world) {
                if form.id() == "salt_elemental" {
                    elementals.insert(id.clone());
                    still_fighting |= health.alive();
                }
            }
        }
        let mut bodies = world.query::<(&CharacterForm, &BodyKinematics, &MotionModel, Option<&ActorPolicy>)>();
        let rat = bodies.iter(world).find(|(form, ..)| form.id() == "giant_rat").map(|(_, kin, ..)| (kin.pos, kin.size()));
        let spider = bodies.iter(world).find(|(form, _, model, _)| {
            form.id() == "giant_spider" && matches!(model, MotionModel::AdhesiveCrawler(c) if c.state.is_attached())
        }).map(|(_, kin, ..)| (kin.pos, kin.size().x * 0.5));
        for (form, kin, _, policy) in bodies.iter(world) {
            let Some(index) = members.iter().position(|id| *id == form.id()) else { continue };
            // Start at melee range. The party can see the rat across the room.
            if rat.zip(policy).is_some_and(|((at, size), policy)| {
                let gap = (kin.pos - at).abs() - (kin.size() + size) * 0.5;
                gap.x.max(0.0).hypot(gap.y.max(0.0)) <= policy.0.attack_range
            }) {
                first_contact.get_or_insert(tick);
            }
            let below = spider.is_some_and(|(at, half)| {
                kin.pos.y - at.y > 92.0 && (kin.pos.x - at.x).abs() <= half + kin.size().x * 0.5
            });
            saw_ceiling |= below;
            under[index] = if below && kin.vel.x.abs() < 20.0 { under[index] + 1 } else { 0 };
            longest = longest.max(under[index]);
        }
        for foe in ["giant_rat", "plague_rat", "great_puppy_slug"] {
            if health(&mut sim, foe).is_some_and(|(now, all)| now < all) {
                if foe == "giant_rat" { first_hit.get_or_insert(tick); }
                hurt.insert(foe);
            }
        }
        for member in members {
            assert!(health(&mut sim, member).is_none_or(|(now, _)| now > 0), "{member} fell in the mine");
        }
        if hurt.contains("great_puppy_slug") && hurt.contains("giant_rat") {
            break;
        }
    }
    let world = sim.world_mut();
    let places: Vec<_> = world
        .query::<(&CharacterForm, &ambition_platformer2d::engine_core::BodyKinematics, &SimId)>()
        .iter(world)
        .filter(|(form, ..)| members.contains(&form.id()))
        .map(|(form, kin, _)| (form.id().to_owned(), kin.pos))
        .collect();
    eprintln!("Mine combat: entered range at {first_contact:?}, first blow at {first_hit:?}, beneath the spider {saw_ceiling}, longest stop {longest} ticks");
    assert!(first_contact.zip(first_hit).is_some_and(|(start, hit)| hit <= start + 120),
        "expected a hit within two seconds of melee range, contact {first_contact:?}, hit {first_hit:?}");
    assert_eq!(elementals.len(), 3);
    assert!(!still_fighting, "a salt elemental still blocks the road: {places:?}");
    assert!(saw_ceiling && longest <= 60);
    assert!(hurt.contains("giant_rat"), "the party hurts a rat: {hurt:?}, {places:?}");
    assert!(hurt.contains("great_puppy_slug"), "the party hurts the slug: {hurt:?}, {places:?}");
}

#[test]
fn a_request_sends_the_party_to_the_arch() {
    use crate::alices_reading_reaches_bob::{converse, the_shipped_session};
    use crate::neighbor_prefetch_prepares_rooms::{alice, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    let mut app = the_shipped_session();
    let body = alice(&mut app);
    cross(&mut app, body, PlayerSlot(0), INN);
    // The dialogue fixture waits for each speaker to stand still. Keep the
    // preparation window open until the last question.
    app.world_mut().resource_mut::<DayCycle>().day_length_s *= 10.0;
    app.world_mut().resource_mut::<DayClock>().seconds *= 10.0;
    let lines = converse(&mut app, "npc_hobford_duckworth", &["Could I come along to the salt mine?"]);
    assert!(trip_condition(app.world(), "active"), "{lines:?}");
    converse(&mut app, "npc_hobford_cricket", &["Still with you. Lead on."]);
    converse(&mut app, "npc_hobford_cricket", &["What's up ahead?", "You go on ahead. I'm stopping here."]);
    converse(&mut app, "npc_hobford_cricket", &["Can I come with you?"]);
    app.world_mut().resource_mut::<DayClock>().seconds += 60.0;
    for _ in 0..120 {
        app.update();
        if trip_condition(app.world(), "approaching") {
            break;
        }
    }
    let travelers = app.world().resource::<Journeys>().records.values()
        .filter(|leg| leg.room == LANE && leg.place.starts_with("@salt_mine_rally_"))
        .count();
    assert_eq!(travelers, 5, "{lines:?}");

    let caper = crate::alices_reading_reaches_bob::npc(&mut app, "npc_hobford_caper");
    for _ in 0..60 {
        app.update();
        if let Some(company) = app.world().get::<ambition_platformer2d::actors::body::lead::Company>(caper) {
            assert!(!company.catching);
            return;
        }
    }
    panic!("Caper did not take her place in the party");
}

#[test]
fn the_mine_opens_at_the_cliff_and_lets_out_in_the_forest() {
    use crate::common::walk::{pass_through, Pad};
    let mut sim = fixed_60hz_room_sim(LANE);
    sim.step_n(base(), 5);
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_boss("intro_salt_run_great_slug", ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared);
    let mut pad = Pad::new(&mut sim);
    for room in ["intro_salt_adit", MINE, "intro_salt_adit", MINE, CAVERN, ROOTS, FOREST, LANE] {
        pass_through(&mut pad, room).unwrap();
    }
}

#[test]
fn a_guard_weighs_the_request_and_returns_to_the_inn() {
    use crate::alices_reading_reaches_bob::npc;
    use crate::common::scenario::Scenario;
    use ambition_platformer2d::lives::life::Life;

    let mut scene = Scenario::in_room(INN);
    let ask = "expedition.ask_guard mine_escort npc_hobford_cricket";
    set_hour(scene.sim.world_mut(), 9.8);
    assert!(scene.run(ask).is_err(), "the party needs both guards for its scheduled trip");
    assert!(!scene.holds("expedition.active mine_escort"));

    let duck = npc(scene.sim.app_mut(), "npc_hobford_duckworth");
    let knight = npc(scene.sim.app_mut(), "npc_fantasy_knight");
    scene.sim.world_mut().get_mut::<BodyHealth>(duck).unwrap().damage(5);
    // The only fit guard is on his way to his usual place in the inn.
    let at = scene.sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(duck).unwrap().pos;
    crate::alices_reading_reaches_bob::put_body_at(scene.sim.app_mut(), knight, at);
    set_hour(scene.sim.world_mut(), 6.0);
    scene.sim.world_mut().resource_mut::<DayClock>().day = 1;
    scene.sim.step_n(base(), 5);
    let revision = scene.sim.world().get::<Life>(knight).unwrap().revision;
    scene.run(ask).unwrap();
    assert!(scene.holds("expedition.finishing mine_escort"), "{:?}", scene.sim.world().get::<Life>(knight).unwrap().doing);
    assert!(scene.holds("expedition.assigned mine_escort npc_fantasy_knight"));
    assert!(!scene.holds("expedition.assigned mine_escort npc_hobford_duckworth"));
    assert!(scene.holds("expedition.accompanying mine_escort npc_hobford_cricket"));
    assert!(scene.run("expedition.start salt_mine_check").is_err());
    scene.until("expedition.outbound mine_escort", 15.0).unwrap();
    scene.run("expedition.leave mine_escort npc_hobford_cricket").unwrap();
    scene.sim.world_mut().insert_resource(DormantJourneyPace(240));
    scene.until("expedition.at_site mine_escort", 80.0).unwrap();
    scene.until("expedition.returned mine_escort", 90.0).unwrap();
    scene.sim.step_n(base(), 30);
    let back = npc(scene.sim.app_mut(), "npc_fantasy_knight");
    let life = scene.sim.world().get::<Life>(back).unwrap();
    assert!(life.revision > revision || knight != back && life.revision > 0, "the inn routine resumes");
}

#[test]
fn a_guest_can_ask_for_one_guard_in_conversation() {
    use crate::alices_reading_reaches_bob::{converse, the_shipped_session};
    use crate::neighbor_prefetch_prepares_rooms::{alice, cross};
    use ambition_platformer2d::characters::control::PlayerSlot;
    let mut app = the_shipped_session();
    let body = alice(&mut app);
    cross(&mut app, body, PlayerSlot(0), INN);
    let lines = converse(&mut app, "npc_hobford_duckworth", &["Could one of you walk me to the cave mouth?"]);
    let world = app.world();
    assert!(matches!(world.resource::<ConditionCatalog>().evaluate(
        world,
        &ConditionId::new("expedition", "active"),
        &[AuthoredArg::Name("mine_escort".into())],
        &AuthoredAsk::new("test", "one guard agreed"),
    ), ConditionOutcome::Satisfied), "{lines:?}");
    assert!(!trip_condition(world, "active"));
}

#[test]
fn scout_keeps_the_air_jump_in_the_sandbox() {
    let mut sim = crate::common::fixed_60hz_sim();
    sim.step(base());
    let scout = crate::common::walk::the_player(sim.world_mut());
    let abilities = sim.world().get::<ambition_platformer2d::engine_core::BodyAbilities>(scout).unwrap();
    assert!(abilities.abilities.double_jump);
}

#[test]
#[ignore = "dev check: walk the road to the seam twice"]
fn company_costs_no_time_on_the_road_to_the_seam() {
    use crate::common::scenario::Scenario;
    use crate::common::walk::{Pad, Press, Walker, the_player, the_players_room_id, walk_through, walk_to};
    use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};

    struct Road<'a> {
        pad: Pad<'a>,
        input: Vec<Press>,
        arrival: Option<usize>,
        player: bevy::prelude::Entity,
        seam: Vec2,
    }
    impl Walker for Road<'_> {
        fn world(&self) -> &World { self.pad.world() }
        fn world_mut(&mut self) -> &mut World { self.pad.world_mut() }
        fn step(&mut self, press: Press) {
            self.input.push(press);
            self.pad.step(press);
            if self.arrival.is_none() && self.world().get::<BodyKinematics>(self.player)
                .is_some_and(|kin| kin.pos.distance(self.seam) < 50.0)
                && the_players_room_id(self.world(), self.player) == ROOTS
            {
                self.arrival = Some(self.input.len());
            }
        }
    }

    fn start(with_party: bool) -> Platformer2dSimHarness {
        let mut scene = Scenario::in_room(INN);
        // Walk the road with the starting kit. Sandbox flight can bypass whole rooms.
        crate::common::walk::the_base_kit(&mut Pad::new(&mut scene.sim));
        set_hour(scene.sim.world_mut(), 6.0);
        let mut save = scene.sim.world_mut().resource_mut::<AmbitionGameSave>();
        save.data_mut().set_flag("intro_wake_seen", true);
        save.data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
        if with_party {
            if std::env::var_os("AMBITION_TRIP_RECORDING").is_some() {
                scene.sim.world_mut().resource_mut::<ambition_platformer2d::runtime::InputStreamRecorder>().arm_single_player(60);
            }
            scene.run("expedition.start salt_mine_check").unwrap();
            let player = the_player(scene.sim.world_mut());
            let who = scene.sim.world().get::<CharacterForm>(player).unwrap().id().to_owned();
            scene.run(&format!("expedition.join salt_mine_check {who}")).unwrap();
            scene.until("expedition.approaching salt_mine_check", 10.0).unwrap();
        }
        if !with_party {
            // Apply the change to day three before the solo walk.
            scene.sim.step_n(base(), 3);
        }
        // Departure renews the route. Clear the fight after admission
        // so both runs measure the same walk.
        scene.sim.world_mut().resource_mut::<AmbitionGameSave>()
            .data_mut().set_boss("intro_salt_run_great_slug", PersistedEncounterState::Cleared);
        scene.sim
    }

    fn clear_vermin(world: &mut World) {
        let mut bodies = world.query::<(&CharacterForm, &mut BodyHealth)>();
        for (form, mut health) in bodies.iter_mut(world) {
            if matches!(form.id(), "giant_rat" | "plague_rat" | "giant_spider" | "salt_elemental") {
                let hp = health.current();
                health.damage(hp);
            }
        }
    }

    let seam = Vec2::new(600.0, 192.0);
    let mut alone = start(false);
    let player = the_player(alone.world_mut());
    let mut road = Road { pad: Pad::new(&mut alone), input: vec![], player, seam, arrival: None };
    for room in ["intro_hobford", "hobford_lower_meadow", "intro_high_meadow", "intro_woods", LANE, "intro_salt_adit", MINE, CAVERN, ROOTS] {
        walk_through(&mut road, room).unwrap_or_else(|why| panic!("to {room}: {why}"));
        clear_vermin(road.world_mut());
    }
    walk_to(&mut road, seam).unwrap();
    let solo_ticks = road.arrival.expect("Scout reached the seam alone");
    let input = road.input;
    drop(alone);
    let mut together = start(true);
    let player = the_player(together.world_mut());
    let mut pad = Pad::new(&mut together);
    let mut room = INN.to_owned();
    let mut visible = 0;
    let mut seen_in_adit = false;
    for (tick, press) in input.into_iter().chain([Press::default(); 180]).take(solo_ticks + 180).enumerate() {
        pad.step(press);
        let here = the_players_room_id(pad.world(), player);
        if room != here {
            clear_vermin(pad.world_mut());
            room = here;
            eprintln!("Entered {room} at {tick}, three nearby for {visible}");
        }
        let kin = pad.world().get::<BodyKinematics>(player).unwrap();
        let pos = kin.pos;
        let world = pad.world_mut();
        use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
        let here = world.get::<InRoomInstance>(player).map(|stamp| stamp.0);
        let count = world.query::<(&CharacterForm, &BodyKinematics, Option<&InRoomInstance>)>().iter(world)
            .filter(|(form, body, stamp)| PARTY.contains(&form.id())
                && stamp.map(|room| room.0) == here
                && (body.pos.x - pos.x).abs() < 480.0 && (body.pos.y - pos.y).abs() < 270.0)
            .count();
        visible += usize::from(count >= 3);
        seen_in_adit |= room == "intro_salt_adit" && count > 0;
        if room == ROOTS && pos.distance(seam) < 50.0 {
            eprintln!("Solo {solo_ticks} ticks, party {} ticks, three nearby for {visible}, adit {seen_in_adit}", tick + 1);
            if let Some(path) = std::env::var_os("AMBITION_TRIP_RECORDING") {
                let recording = world.resource_mut::<ambition_platformer2d::runtime::InputStreamRecorder>().finish().unwrap();
                std::fs::write(path, serde_json::to_vec(&recording).unwrap()).unwrap();
            }
            assert!(seen_in_adit, "no party member followed into the adit");
            assert!(trip_condition(pad.world(), "active"));
            return;
        }
    }
    panic!("the same input with company ended in {room} at {:?}", pad.world().get::<BodyKinematics>(player));
}

#[test]
fn the_party_and_a_follower_come_through_the_inn_door_with_scout() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::common::scenario::Scenario;
    use crate::common::walk::{the_player, the_players_room_id};
    let mut scene = Scenario::in_room(INN);
    set_hour(scene.sim.world_mut(), 6.0);
    scene.run("expedition.start salt_mine_check").unwrap();
    let scout = the_player(scene.sim.world_mut());
    let who = scene.sim.world().get::<CharacterForm>(scout).unwrap().id().to_owned();
    scene.run(&format!("expedition.join salt_mine_check {who}")).unwrap();
    scene.until("expedition.approaching salt_mine_check", 10.0).unwrap();
    scene.run("actor.follow dwarf_wayfarer player keeps_to_its_tasks").unwrap();
    scene.sim.step_n(base(), 3);
    let travelers = ["npc_hobford_caper", "npc_hobford_cricket", "npc_fantasy_knight",
        "npc_hobford_jean_claude", "npc_hobford_duckworth", "dwarf_wayfarer"];
    let mut arrivals = std::collections::BTreeMap::new();
    let mut cast = scene.sim.world_mut().query::<(bevy::prelude::Entity, &CharacterForm)>();
    assert_eq!(cast.iter(scene.sim.world()).filter(|(_, form)| travelers.contains(&form.id())).count(), travelers.len());
    crate::neighbor_prefetch_prepares_rooms::cross(scene.sim.app_mut(), scout, PlayerSlot(0), "intro_hobford");
    for tick in 0..=90 {
        let world = scene.sim.world();
        for (entity, form) in cast.iter(world) {
            if travelers.contains(&form.id()) && the_players_room_id(world, entity) == "intro_hobford" {
                arrivals.entry(form.id().to_owned()).or_insert(tick);
            }
        }
        if arrivals.len() == travelers.len() { break; }
        scene.sim.step(base());
    }
    eprintln!("Inn arrivals {arrivals:?}");
    assert_eq!(arrivals.len(), travelers.len(), "arrivals within 1.5 s {arrivals:?}");
}

#[test]
fn the_party_goes_on_and_the_late_member_follows() {
    let mut sim = fixed_60hz_room_sim(MOOR);
    sim.step(base());
    set_hour(sim.world_mut(), 10.2);
    until(&mut sim, 90, |world| trip_condition(world, "preparing"));
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    set_hour(sim.world_mut(), 10.45);
    until(&mut sim, 90, |world| trip_condition(world, "approaching"));
    let caper = sim.world().resource::<Journeys>().records.iter()
        .find(|(_, j)| j.place == "@salt_mine_rally_3").unwrap().0.clone();
    // Keep Caper at the start of her first leg until the others leave the sign.
    for _ in 0..600 {
        if let Some(leg) = &mut sim.world_mut().resource_mut::<Journeys>().records.get_mut(&caper).unwrap().dormant {
            assert_eq!(leg.room, INN);
            leg.walked = 0;
            leg.ticks = 3600;
        }
        sim.step(base());
        if trip_condition(sim.world(), "gathering") { break; }
    }
    assert!(trip_condition(sim.world(), "gathering"), "{}", party_state(&mut sim));
    set_hour(sim.world_mut(), 11.2);
    until(&mut sim, 45, |world| trip_condition(world, "outbound"));
    // She goes by the mine's approach, as the others did.
    until(&mut sim, 600, |world| world.resource::<Journeys>().records.get(&caper)
        .is_some_and(|j| j.place == "@salt_mine_supply_stop"));
    until(&mut sim, 150, |world| world.resource::<Journeys>().records.get(&caper)
        .and_then(|j| j.dormant.as_ref()).is_some_and(|leg| leg.room == MINE));
}

/// The party goes with Scout, who runs, stops and runs. Its members change their speed to
/// keep with her, and their legs go with the ground: nobody's whirl, and those who hurry run.
#[test]
fn the_partys_legs_go_with_the_ground_when_it_keeps_up() {
    use ambition_platformer2d::combat::hurtbox_resolution::{BodyPoseClock, Gait};
    use ambition_platformer2d::engine_core::BodyKinematics;
    use std::collections::BTreeMap;

    let mut sim = fixed_60hz_room_sim(LANE);
    sim.step(base());
    set_hour(sim.world_mut(), 10.2);
    sim.world_mut().insert_resource(DormantJourneyPace(240));
    until(&mut sim, 90, |world| trip_condition(world, "preparing"));
    set_hour(sim.world_mut(), 10.45);
    let members = ["npc_hobford_cricket", "npc_fantasy_knight", "npc_hobford_caper"];
    // For each member: its phase before, and by gait the ticks, the cycles and the distance.
    let mut before: BTreeMap<String, f32> = BTreeMap::new();
    let mut told: BTreeMap<(String, String), (u32, f32, f32)> = BTreeMap::new();
    let mut quickest = 0.0_f32;
    for tick in 0..2400 {
        let runs = tick % 400 < 300;
        sim.step(ambition_app::AgentAction { move_x: if runs { -1.0 } else { 0.0 }, ..base() });
        let world = sim.world_mut();
        let mut bodies = world.query::<(&CharacterForm, &BodyKinematics, &BodyPoseClock)>();
        for (form, kin, clock) in bodies.iter(world).filter(|(form, ..)| members.contains(&form.id())) {
            let Some(phase) = clock.stride_phase() else {
                before.remove(form.id());
                continue;
            };
            if let Some(last) = before.insert(form.id().to_owned(), phase) {
                let turned = (phase - last + 0.5).rem_euclid(1.0) - 0.5;
                let row = told.entry((form.id().to_owned(), format!("{:?}", clock.gait))).or_default();
                *row = (row.0 + 1, row.1 + turned.abs(), row.2 + kin.vel.x.abs() / 60.0);
                if clock.gait == Gait::Walking {
                    quickest = quickest.max(turned.abs() * 60.0);
                }
            }
        }
    }
    for ((who, gait), (ticks, cycles, px)) in &told {
        let seconds = *ticks as f32 / 60.0;
        println!("{who} {gait}: {seconds:.1} s, {:.2} cycles/s at {:.0} px/s", cycles / seconds, px / seconds);
    }
    assert!(told.len() >= 3, "premise: they walk: {told:?}");
    assert!(quickest <= 1.63, "legs whirl: {quickest} cycles/s in a walk");
}

#[test]
fn room_renew_waits_for_departure_and_only_resets_its_own_rest_records() {
    use crate::breakable_respawn_across_rooms::cross_to;
    use crate::common::scenario::Scenario;
    use ambition_platformer2d::persistence::{
        save::AmbitionGameSave, save_data::{PersistedEncounterState, renew_room_flag},
    };
    let mut scene = Scenario::in_room(CAVERN);
    let boss = "intro_salt_run_great_slug";
    let lock = "door_lock_open.salt_run_boss_door";
    let mut state = scene.sim.world_mut().resource_mut::<AmbitionGameSave>();
    state.data_mut().set_boss(boss, PersistedEncounterState::Cleared);
    state.data_mut().set_flag(lock, true);
    scene.run("room.renew intro_salt_run").unwrap();
    scene.run("room.renew intro_salt_cavern").unwrap();
    scene.sim.step_n(base(), 5);
    let before = save(&mut scene.sim);
    assert!(before.boss_is_cleared(boss));
    assert!(!before.flag(&renew_room_flag(MINE)));
    assert!(before.flag(&renew_room_flag(CAVERN)));
    assert_eq!(cross_to(&mut scene.sim, MINE), MINE);
    scene.sim.step_n(base(), 5);
    let after = save(&mut scene.sim);
    assert!(!after.flag(&renew_room_flag(CAVERN)));
    assert!(!after.boss_is_cleared(boss));
    assert!(after.flag(lock));
}

#[test]
fn the_base_kit_can_beat_the_first_salt_elemental() {
    use crate::common::walk::{the_base_kit, the_player, Pad};
    use ambition_platformer2d::engine_core::BodyKinematics;
    let mut sim = fixed_60hz_room_sim(MINE);
    the_base_kit(&mut Pad::new(&mut sim));
    sim.step(base());
    sim.teleport_player((2136.0, 327.0));
    let world = sim.world_mut();
    let scout = the_player(world);
    let foe = world.query::<(bevy::prelude::Entity, &CharacterForm, &BodyKinematics)>()
        .iter(world).find(|(_, form, kin)| form.id() == "salt_elemental" && kin.pos.x < 2500.0)
        .expect("the first elemental stands before the chimney").0;
    for tick in 0..600 {
        let world = sim.world();
        assert!(world.get::<BodyHealth>(scout).is_some_and(|h| h.alive()));
        if world.get::<BodyHealth>(foe).is_none_or(|h| !h.alive()) { return; }
        let dx = world.get::<BodyKinematics>(foe).unwrap().pos.x - world.get::<BodyKinematics>(scout).unwrap().pos.x;
        let mut press = base();
        if dx.abs() > 36.0 { press.move_x = dx.signum(); }
        press.attack = dx.abs() <= 65.0 && tick % 14 == 0;
        sim.step(press);
    }
    panic!("the first elemental survived ten seconds of close attacks");
}

pub(crate) const PARTY: [&str; 5] = ["npc_hobford_duckworth", "npc_hobford_cricket", "npc_fantasy_knight", "npc_hobford_caper", "npc_hobford_jean_claude"];
const MINE_LOCK: &str = "door_lock_open.salt_run_boss_door";

/// Each member's room and body, live or not.
fn whereabouts(sim: &mut Platformer2dSimHarness) -> Vec<(String, String, bevy::math::Vec2)> {
    use ambition_platformer2d::engine_core::BodyKinematics;
    let world = sim.world_mut();
    let found: Vec<_> = world.query::<(bevy::prelude::Entity, &CharacterForm, &BodyKinematics)>().iter(world)
        .filter(|(_, form, _)| PARTY.contains(&form.id()))
        .map(|(body, form, kin)| (body, form.id().to_owned(), kin.pos)).collect();
    found.into_iter().map(|(body, who, at)| {
        (who, crate::common::walk::the_players_room_id(world, body), bevy::math::Vec2::new(at.x, at.y))
    }).collect()
}

pub(crate) fn flag_in(world: &World, name: &str) -> bool {
    world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(name)
}

fn flag(sim: &Platformer2dSimHarness, name: &str) -> bool {
    flag_in(sim.world(), name)
}

/// A party on its way to the seam with every earlier fight won, and Scout in
/// the mine's long room, as their guest or not.
fn the_party_in_the_mine(guest: bool) -> Platformer2dSimHarness {
    use crate::common::scenario::Scenario;
    use ambition_platformer2d::characters::control::PlayerSlot;
    let mut scene = Scenario::in_room(INN);
    set_hour(scene.sim.world_mut(), 6.0);
    scene.run("expedition.start salt_mine_check").unwrap();
    let scout = crate::common::walk::the_player(scene.sim.world_mut());
    if guest {
        let who = scene.sim.world().get::<CharacterForm>(scout).unwrap().id().to_owned();
        scene.run(&format!("expedition.join salt_mine_check {who}")).unwrap();
    }
    scene.until("expedition.approaching salt_mine_check", 10.0).unwrap();
    scene.sim.world_mut().insert_resource(DormantJourneyPace(240));
    let mut sim = scene.sim;
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("intro_wake_seen", true);
    sim.step_n(base(), 30);
    if !guest {
        until(&mut sim, 6000, |world| trip_condition(world, "outbound"));
    }
    crate::neighbor_prefetch_prepares_rooms::cross(sim.app_mut(), scout, PlayerSlot(0), MINE);
    let world = sim.world_mut();
    for (form, mut health) in world.query::<(&CharacterForm, &mut BodyHealth)>().iter_mut(world) {
        if matches!(form.id(), "giant_rat" | "plague_rat" | "giant_spider" | "salt_elemental") {
            let hp = health.current();
            health.damage(hp);
        }
    }
    sim
}

fn press_at(sim: &mut Platformer2dSimHarness, at: (f32, f32)) {
    sim.teleport_player(at);
    sim.step(base());
    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step_n(base(), 90);
}

/// The guest takes the key. Until then nobody goes through the chained door,
/// and then the party fights the slug in its pit, and goes on when it is calm.
#[test]
fn the_party_waits_for_its_guest_to_take_the_key_and_then_fights_the_slug() {
    use ambition_platformer2d::boss_encounter::BossConfig;
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core::BodyKinematics;
    use ambition_platformer2d::held_items::LooseProp;
    let mut sim = the_party_in_the_mine(true);
    let mut at_the_door = 0;
    for tick in 0..1500 {
        sim.teleport_player((3700.0, 374.0));
        sim.step(base());
        let party = whereabouts(&mut sim);
        assert!(party.iter().all(|(_, room, _)| room == MINE), "one went past the locked door: {party:?}");
        at_the_door = party.iter().filter(|(_, _, at)| at.x > 3500.0).count();
        if tick % 300 == 0 {
            let world = sim.world_mut();
            let mode = world.get_resource::<bevy::prelude::State<ambition_platformer2d::platformer::schedule::GameMode>>().map(|mode| mode.get().clone());
            eprintln!("{tick}: {mode:?} {party:?}");
        }
    }
    assert!(at_the_door >= 4, "the party stands at the door: {}", party_state(&mut sim));
    assert!(!flag(&sim, MINE_LOCK) && !flag(&sim, "salt_mine_party_has_the_key"), "the key is the guest's to take");

    press_at(&mut sim, (3936.0, 374.0));
    press_at(&mut sim, (4050.0, 374.0));
    assert!(flag(&sim, MINE_LOCK), "the guest opens the door");
    // From here the party walks at its own pace, seen or not.
    sim.world_mut().insert_resource(DormantJourneyPace(1));
    let scout = crate::common::walk::the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(sim.app_mut(), scout, PlayerSlot(0), CAVERN);

    // Scout watches from the gallery.
    let (mut seen, mut near, mut at_the_bars) = (0, 0, 0);
    let mut lowest = i32::MAX;
    let mut tale = Vec::new();
    for tick in 0..3000 {
        sim.teleport_player((108.0, 280.0));
        sim.step(base());
        let party = whereabouts(&mut sim);
        let world = sim.world_mut();
        let Some((slug, health)) = world.query::<(&BossConfig, &BodyKinematics, &BodyHealth)>().iter(world)
            .find(|(config, ..)| config.id == "intro_salt_run_great_slug").map(|(_, kin, health)| (kin.pos, health.current()))
        else { continue };
        lowest = lowest.min(health);
        if tick % 200 == 0 {
            tale.push(format!("{tick}: slug {:.0},{:.0} hp {health}; {:?}", slug.x, slug.y,
                party.iter().map(|(who, room, at)| format!("{} {} {:.0},{:.0}", who.trim_start_matches("npc_"), &room[6..], at.x, at.y)).collect::<Vec<_>>()));
        }
        assert!(party.iter().all(|(_, room, _)| room != ROOTS), "one went on before the slug was calm: {party:?}");
        if tick >= 600 {
            for (_, _, at) in party.iter().filter(|(_, room, _)| room == CAVERN) {
                seen += 1;
                near += usize::from((at.x - slug.x).abs() < 330.0);
                at_the_bars += usize::from(at.x > 1400.0 && (slug.x - at.x).abs() > 330.0);
            }
        }
    }
    for line in &tale { eprintln!("{line}"); }
    eprintln!("party in the pit: {seen} body ticks, {near} at the slug, {at_the_bars} at the bars; its health fell to {lowest}");
    assert!(trip_condition(sim.world(), "outbound"), "{}", party_state(&mut sim));
    assert!(seen > 4 * 2400, "the party is in the pit: {}", party_state(&mut sim));
    assert!(near * 3 > seen * 2, "the party stays at the slug: {near} of {seen}");
    assert!(at_the_bars * 20 < seen, "the party stands at the bars: {at_the_bars} of {seen}");
    assert!(lowest <= 13, "the party brings the slug to the floor of its phase: {lowest}");

    let world = sim.world_mut();
    for mut tip in world.query::<&mut LooseProp>().iter_mut(world) { tip.hung = false; }
    until(&mut sim, 3000, |world| world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data().boss_is_cleared("intro_salt_run_great_slug"));
    // The party keeps a few steps ahead of its guest, so the guest goes on too.
    for _ in 0..2400 {
        sim.teleport_player((1560.0, 500.0));
        sim.step(base());
        if whereabouts(&mut sim).is_empty() {
            let gone_on = sim.world().resource::<Journeys>().records.values()
                .filter(|j| j.room == ROOTS && j.dormant.as_ref().is_some_and(|leg| leg.room == ROOTS)).count();
            assert_eq!(gone_on, 5, "they are at the roots: {}", party_state(&mut sim));
            return;
        }
    }
    panic!("the party did not go on to the seam: {}", party_state(&mut sim));
}

/// Without a guest one of them goes to the chest, takes the key and opens the
/// door. Nobody goes through before that.
#[test]
fn a_party_with_no_guest_takes_the_key_itself() {
    let mut sim = the_party_in_the_mine(false);
    let mut had_the_key = None;
    for tick in 0..5400 {
        sim.teleport_player((3600.0, 374.0));
        sim.step(base());
        let party = whereabouts(&mut sim);
        if !flag(&sim, MINE_LOCK) {
            assert!(party.iter().all(|(_, room, _)| room == MINE), "one went past the locked door: {party:?}");
        }
        if had_the_key.is_none() && flag(&sim, "salt_mine_party_has_the_key") { had_the_key = Some(tick); }
        if flag(&sim, MINE_LOCK) {
            let took = had_the_key.expect("the key comes before the door");
            assert!(tick > took + 20, "it walks from the chest to the door: {took} then {tick}");
            let gone = Journeys::clone(sim.world().resource::<Journeys>());
            for _ in 0..900 {
                sim.teleport_player((3600.0, 374.0));
                sim.step(base());
                if whereabouts(&mut sim).len() <= 1 { return; }
            }
            panic!("the party stays in the mine after the door is open: {gone:?} {}", party_state(&mut sim));
        }
    }
    panic!("nobody opened the door: {}", party_state(&mut sim));
}

/// A guest who runs ahead of the party, into the pit, is not left alone there.
#[test]
fn the_party_comes_to_a_guest_who_is_in_the_pit_first() {
    use crate::common::scenario::Scenario;
    let mut scene = Scenario::in_room(CAVERN);
    set_hour(scene.sim.world_mut(), 6.0);
    scene.sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag(MINE_LOCK, true);
    scene.sim.step_n(base(), 20);
    scene.run("expedition.start salt_mine_check").unwrap();
    let scout = crate::common::walk::the_player(scene.sim.world_mut());
    let who = scene.sim.world().get::<CharacterForm>(scout).unwrap().id().to_owned();
    scene.run(&format!("expedition.join salt_mine_check {who}")).unwrap();
    for tick in 0..4800 {
        scene.sim.step(base());
        if whereabouts(&mut scene.sim).iter().filter(|(_, room, _)| room == CAVERN).count() >= 4 { return; }
        if tick % 600 == 0 {
            let records: Vec<_> = scene.sim.world().resource::<Journeys>().records.values()
                .filter(|j| j.commitment.is_some())
                .map(|j| (j.room.clone(), j.place.clone(), j.dormant.as_ref().map(|leg| (leg.room.clone(), leg.walked, leg.ticks)))).collect();
            eprintln!("{tick}: {records:?}");
        }
    }
    panic!("the party did not come: {}", party_state(&mut scene.sim));
}

#[test]
fn a_blocked_resident_asks_for_help_and_can_leave_the_escort() {
    use crate::alices_reading_reaches_bob::npc;
    use crate::common::scenario::Scenario;
    use ambition_platformer2d::actors::body::journey::{Journey, SETBACKS_BEFORE_BLOCKED};

    let mut scene = Scenario::in_room(INN);
    set_hour(scene.sim.world_mut(), 6.0);
    scene.sim.world_mut().resource_mut::<DayClock>().day = 1;
    scene.sim.step_n(base(), 5);
    let cricket = npc(scene.sim.app_mut(), "npc_hobford_cricket");
    scene.run("actor.travel_to npc_hobford_cricket intro_salt_roots @salt_mine_sample goes_on_its_way -").unwrap();
    {
        let mut road = scene.sim.world_mut().get_mut::<Journey>(cricket).unwrap();
        road.setbacks = SETBACKS_BEFORE_BLOCKED;
        road.wait = 30;
    }
    scene.sim.rebase_rollback_history().unwrap();
    scene.until("expedition.active mine_escort", 1.0).unwrap();
    assert!(scene.holds("expedition.accompanying mine_escort npc_hobford_cricket"));
    scene.run("expedition.leave mine_escort npc_hobford_cricket").unwrap();
    scene.sim.step_n(base(), 30);
    assert!(!scene.holds("expedition.outbound mine_escort"));
    assert!(!scene.holds("expedition.accompanying mine_escort npc_hobford_cricket"));
}
