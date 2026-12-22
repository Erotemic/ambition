//! The story mechanics plan's engine parts, driven through the shipped
//! simulation (docs/planning/game/story-mechanics.md): a story knockout moves
//! the players and passes time (SM2), a bag without an item withholds the verb
//! that item unlocks (SM3), and a wait advances the day clock (SM6).

use ambition_sim_harness::{AgentAction, Platformer2dSimHarness};

fn hub() -> Platformer2dSimHarness {
    Platformer2dSimHarness::build(crate::common::sandbox_options(), |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)
    })
    .expect("the sandbox hub builds")
}

fn run_line(sim: &mut Platformer2dSimHarness, line: &str) {
    use ambition_platformer2d::platformer::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
    let prepared = sim
        .world()
        .resource::<CommandCatalog>()
        .prepare_line(line)
        .unwrap_or_else(|problem| panic!("`{line}` does not prepare: {problem}"));
    sim.world_mut().write_message(RunAuthoredCommand::prepared(&prepared, AuthoredAsk::new("test", line)));
    sim.step(AgentAction::default());
}

fn clock(sim: &Platformer2dSimHarness) -> (u32, f32) {
    let clock = sim.world().resource::<ambition_platformer2d::time::DayClock>();
    (clock.day, clock.seconds)
}

/// SM6: a wait moves the day clock forward by the hours it names, and a
/// day-phase condition reads the clock.
#[test]
fn a_wait_moves_the_day_clock_forward() {
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    let cycle = *sim.world().resource::<ambition_platformer2d::time::DayCycle>();
    let (day, seconds) = clock(&sim);
    run_line(&mut sim, "world.wait 25");
    let (later_day, later_seconds) = clock(&sim);
    let passed = (later_day - day) as f32 * cycle.day_length_s + (later_seconds - seconds);
    let hours = passed / cycle.day_length_s * 24.0;
    assert!((hours - 25.0).abs() < 0.2, "a 25 hour wait passed {hours} hours");
    assert!(later_day > day, "25 hours is the next day");
}

/// SM2: the knockout demo leaves the players in the workshop, later than
/// they were.
#[test]
fn a_story_knockout_wakes_the_players_in_another_room() {
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    assert_ne!(sim.observation().active_room, "intro_wake_room");
    let (day, seconds) = clock(&sim);
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::cutscene::CutsceneTriggerQueue>()
        .request("story_knockout_demo");
    let mut arrived = false;
    for _ in 0..1200 {
        let seen = sim.step(AgentAction::default());
        if seen.active_room == "intro_wake_room" {
            arrived = true;
            break;
        }
    }
    assert!(arrived, "the knockout never moved the player to the workshop");
    let (later_day, later_seconds) = clock(&sim);
    assert!((later_day, later_seconds) > (day, seconds + 1.0), "time passed while the player was out");
}

/// SM3: a controlled body has a verb that an item unlocks only while the bag
/// holds that item, unless god mode's All Abilities lifts the limit.
#[test]
fn a_bag_without_the_dash_item_withholds_the_dash() {
    use ambition_platformer2d::engine_core::{AbilityContribution, AbilityContributions, BodyAbilities};
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    // Play as a player plays: no All Abilities grant.
    if let Some(mut mask) = sim
        .world_mut()
        .get_resource_mut::<ambition_platformer2d::dev_tools::dev_tools::ActiveEditableAbilityMask>()
    {
        mask.unlock_all_abilities = false;
    }
    {
        let world = sim.world_mut();
        let catalog = world.resource::<ambition_platformer2d::items::ItemCatalog>().clone();
        let mut bag = world.resource_mut::<ambition_platformer2d::items::OwnedItems>();
        for id in ["dash", "dashtwo", "dashthree"] {
            let item = catalog.item(id).expect("the shipped catalog has the dash items");
            let count = bag.count(item);
            bag.take(item, count);
        }
    }
    sim.step_n(AgentAction::default(), 3);
    let world = sim.world_mut();
    let mut bodies = world.query_filtered::<(&AbilityContributions, &BodyAbilities), bevy::prelude::With<ambition_platformer2d::characters::control::DrivingParticipant>>();
    let (contributions, abilities) = bodies.single(world).expect("one controlled body");
    let term = contributions.get(ambition_platformer2d::item_runtime::unlocks::ITEM_UNLOCKS);
    assert!(
        matches!(term, Some(AbilityContribution::AccessCeiling(set)) if !set.dash),
        "the bag withholds the dash: {term:?}"
    );
    assert!(!abilities.abilities.dash, "no dash without a dash item");
    // God mode's Every Item lifts the limit and leaves the bag as it was.
    world.insert_resource(ambition_platformer2d::engine_core::DeveloperPowers { every_item: true, ..Default::default() });
    sim.step_n(AgentAction::default(), 3);
    let world = sim.world_mut();
    let mut bodies = world.query_filtered::<(&AbilityContributions, &BodyAbilities), bevy::prelude::With<ambition_platformer2d::characters::control::DrivingParticipant>>();
    let (contributions, abilities) = bodies.single(world).expect("one controlled body");
    assert!(contributions.get(ambition_platformer2d::item_runtime::unlocks::ITEM_UNLOCKS).is_none(), "Every Item lifts the limit");
    assert!(abilities.abilities.dash, "Every Item gives the dash back");
    let catalog = world.resource::<ambition_platformer2d::items::ItemCatalog>().clone();
    let dash = catalog.item("dash").unwrap();
    assert_eq!(world.resource::<ambition_platformer2d::items::OwnedItems>().count(dash), 0, "the bag did not change");
}

/// SM4: Alice follows the player from the lane into Hobford, through the
/// room's edge, and walks to near the player there.
#[test]
fn a_companion_follows_the_player_into_the_next_room() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core as ae;
    use crate::common::scenario::Scenario;
    const LANE: &str = "intro_hobford_lane";
    const VILLAGE: &str = "intro_hobford";
    let mut scenario = Scenario::in_room(LANE);
    scenario.sim.step_n(crate::common::base(), 30);
    scenario
        .sim
        .world_mut()
        .insert_resource(ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace(8));
    scenario
        .run("actor.follow npc_alice player keeps_to_its_tasks")
        .expect("Alice follows the player");
    let body = crate::neighbor_prefetch_prepares_rooms::alice(scenario.sim.app_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(scenario.sim.app_mut(), body, PlayerSlot(0), VILLAGE);
    let mut near = None;
    for tick in 0..60 * 90 {
        if tick % 600 == 0 {
            let records = &scenario.sim.world().resource::<ambition_platformer2d::actors::body::journey::Journeys>().records;
            let follows: Vec<String> = records
                .iter()
                .filter(|(_, record)| record.place.starts_with("follow:"))
                .map(|(id, record)| format!("{id}: {} {:?}", record.room, record.dormant.as_ref().map(|leg| (&leg.room, leg.walked, leg.ticks))))
                .collect();
            eprintln!("[follow] tick {tick}: {follows:?}");
        }
        let seen = scenario.sim.step(crate::common::base());
        let player = ae::Vec2::new(seen.player_pos.0, seen.player_pos.1);
        let world = scenario.sim.world_mut();
        let alice = world
            .query::<(&CharacterForm, &ae::BodyKinematics)>()
            .iter(world)
            .find(|(form, _)| form.id() == "npc_alice")
            .map(|(_, kin)| kin.pos);
        if seen.active_room == VILLAGE {
            if let Some(alice) = alice.filter(|alice| alice.distance(player) <= 160.0) {
                near = Some(alice);
                break;
            }
        }
    }
    assert!(near.is_some(), "Alice never came to the player in `{VILLAGE}`");
}

/// SM7: an erased resident leaves the world, stays gone when its room is
/// built again, and comes back after a restore.
#[test]
fn an_erased_resident_stays_gone_until_restored() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::common::scenario::Scenario;
    const LANE: &str = "intro_hobford_lane";
    const VILLAGE: &str = "intro_hobford";
    fn alices(scenario: &mut Scenario) -> usize {
        let world = scenario.sim.world_mut();
        world.query::<&CharacterForm>().iter(world).filter(|form| form.id() == "npc_alice").count()
    }
    fn go(scenario: &mut Scenario, room: &str) {
        let body = crate::neighbor_prefetch_prepares_rooms::alice(scenario.sim.app_mut());
        crate::neighbor_prefetch_prepares_rooms::cross(scenario.sim.app_mut(), body, PlayerSlot(0), room);
        for _ in 0..240 {
            if scenario.sim.step(crate::common::base()).active_room == room {
                break;
            }
        }
        scenario.sim.step_n(crate::common::base(), 30);
    }
    let mut scenario = Scenario::in_room(LANE);
    scenario.sim.step_n(crate::common::base(), 30);
    assert_eq!(alices(&mut scenario), 1, "premise: Alice is on the lane");
    scenario.run("actor.erase npc_alice").expect("Alice is erased");
    scenario.sim.step_n(crate::common::base(), 2);
    assert_eq!(alices(&mut scenario), 0, "an erased body leaves at once");
    let erased: Vec<String> = scenario
        .sim
        .world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data()
        .flags()
        .iter()
        .filter(|flag| flag.on && flag.id.starts_with("erased_"))
        .map(|flag| flag.id.clone())
        .collect();
    assert_eq!(erased.len(), 1, "one erasure is recorded: {erased:?}");
    go(&mut scenario, VILLAGE);
    go(&mut scenario, LANE);
    assert_eq!(alices(&mut scenario), 0, "the lane is built without her");
    scenario.run("world.restore_erased").expect("the erasures are restored");
    go(&mut scenario, VILLAGE);
    go(&mut scenario, LANE);
    assert_eq!(alices(&mut scenario), 1, "the lane is built with her again");
}

/// SM13: while a scripted-loss scene plays, the player's body carries the
/// scene's damage floor, which the player's damage road honors.
#[test]
fn a_scripted_loss_scene_puts_a_floor_under_the_player() {
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::cutscene::CutsceneTriggerQueue>()
        .request("story_scripted_loss_demo");
    let mut floor = None;
    for _ in 0..120 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        floor = world
            .query_filtered::<&ambition_platformer2d::combat::components::SceneDamageFloor, bevy::prelude::With<ambition_platformer2d::characters::control::DrivingParticipant>>()
            .iter(world)
            .next()
            .map(|floor| floor.0);
        if floor.is_some() {
            break;
        }
    }
    assert_eq!(floor, Some(1), "the scene holds the player at one health");
}

/// SM11: a region is in one state at a time; a new state ends the old one,
/// and a condition reads it.
#[test]
fn a_region_is_in_one_state_at_a_time() {
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 5);
    run_line(&mut sim, "world.set_region western invasion");
    run_line(&mut sim, "world.set_region western occupied");
    let save = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
    assert!(save.data().flag("region.western.occupied"));
    assert!(!save.data().flag("region.western.invasion"), "the old state ended");
}

/// SM1 cut T1: the Number 9 freight under the Halfway trestle moves along
/// its track, and a body that lands on a car rides with it.
#[test]
fn a_body_on_the_freight_rides_with_its_car() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    const TRESTLE: &str = "frontier_siding_trestle";
    fn car(sim: &mut Platformer2dSimHarness, name: &str) -> (f32, f32) {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        rooms
            .iter(world)
            .find_map(|set| set.0.iter().find(|platform| platform.name == name).map(|platform| (platform.pos.x, platform.pos.y)))
            .unwrap_or_else(|| panic!("the trestle has `{name}`"))
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room(TRESTLE),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the trestle builds");
    sim.step_n(AgentAction::default(), 5);
    // The freight keeps a timetable, so it may be anywhere on its loop: wait
    // (at most one loop) for a car to come round onto the visible track.
    let visible = |at: (f32, f32)| at.1 < 1200.0 && at.0 > 200.0 && at.0 < 900.0;
    let names = ["freight car 0", "freight car 1", "freight car 2", "freight car 3"];
    let mut found = None;
    for _ in 0..60 * 60 {
        found = names.iter().find(|name| visible(car(&mut sim, name))).copied();
        if found.is_some() {
            break;
        }
        sim.step(AgentAction::default());
    }
    let name = found.expect("a car came along the gulch within one loop");
    let at = car(&mut sim, name);
    sim.teleport_player((at.0 + 40.0, at.1 - 60.0));
    sim.step_n(AgentAction::default(), 20);
    let before = (sim.observation().player_pos.0, car(&mut sim, name).0);
    sim.step_n(AgentAction::default(), 60);
    let seen = sim.observation();
    let after = (seen.player_pos.0, car(&mut sim, name).0);
    let (rode, carried) = (after.0 - before.0, after.1 - before.1);
    assert!(carried > 100.0, "the car moved on: {carried}");
    assert!((rode - carried).abs() < 24.0, "the body rode with its car: body {rode}, car {carried}");
    assert!(seen.on_ground, "the body stands on the car");
}

/// SM1 cut T3: authored logic stops the freight and starts it again; every
/// car holds still while it is stopped.
#[test]
fn authored_logic_stops_and_starts_the_freight() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    const TRAIN: &str = "frontier_siding_trestle_freight_car";
    fn cars(sim: &mut Platformer2dSimHarness) -> Vec<(f32, f32)> {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        rooms
            .iter(world)
            .flat_map(|set| set.0.iter().filter(|platform| platform.id.starts_with(TRAIN)).map(|platform| (platform.pos.x, platform.pos.y)))
            .collect()
    }
    fn stopped(sim: &Platformer2dSimHarness) -> bool {
        use ambition_platformer2d::platformer::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
        let catalog = sim.world().resource::<ConditionCatalog>();
        let id = ConditionId::new("world", "train_stopped");
        let args = [AuthoredArg::Name(TRAIN.into())];
        match catalog.evaluate(sim.world(), &id, &args, &AuthoredAsk::new("test", "train_stopped")) {
            ConditionOutcome::Satisfied => true,
            ConditionOutcome::NotSatisfied(_) => false,
            ConditionOutcome::Unanswerable(why) => panic!("unanswerable: {why}"),
        }
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("frontier_siding_trestle"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the trestle builds");
    sim.step_n(AgentAction::default(), 5);
    assert_eq!(cars(&mut sim).len(), 4, "the freight has four cars");
    assert!(!stopped(&sim), "the freight runs at first");
    run_line(&mut sim, &format!("world.set_train_speed {TRAIN} 0"));
    let held = cars(&mut sim);
    sim.step_n(AgentAction::default(), 60);
    assert_eq!(cars(&mut sim), held, "every car holds still");
    assert!(stopped(&sim), "the condition reads the stop");
    run_line(&mut sim, &format!("world.set_train_speed {TRAIN} 0.5"));
    let start = cars(&mut sim);
    sim.step_n(AgentAction::default(), 60);
    let moved: f32 = cars(&mut sim).iter().zip(&start).map(|(a, b)| (a.0 - b.0).abs() + (a.1 - b.1).abs()).sum();
    assert!(moved > 4.0 * 100.0, "the cars move again at half speed: {moved}");
    assert!(!stopped(&sim));
    // SM17: a closed rail section stops the train that runs on it; it runs
    // again when the section reopens.
    run_line(&mut sim, "world.set_region rail_frontier_siding closed");
    sim.step(AgentAction::default());
    let held = cars(&mut sim);
    sim.step_n(AgentAction::default(), 60);
    assert_eq!(cars(&mut sim), held, "a closed section holds its train");
    assert!(stopped(&sim), "the condition reads the closed section");
    run_line(&mut sim, "world.set_region rail_frontier_siding running");
    sim.step_n(AgentAction::default(), 30);
    assert!(!stopped(&sim), "the train runs when its section reopens");
}

/// SM9: a body that faces the player near it is alarmed, and once it is
/// hostile the player is not unobserved.
#[test]
fn a_watcher_that_sees_the_player_is_alarmed() {
    use ambition_platformer2d::characters::actor::{ActorFaction, CharacterForm};
    use ambition_platformer2d::platformer::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
    use bevy::prelude::Entity;
    fn ask(sim: &Platformer2dSimHarness, domain: &str, verb: &str, args: &[&str]) -> bool {
        let args: Vec<AuthoredArg> = args.iter().map(|arg| AuthoredArg::Name((*arg).into())).collect();
        let catalog = sim.world().resource::<ConditionCatalog>();
        match catalog.evaluate(sim.world(), &ConditionId::new(domain, verb), &args, &AuthoredAsk::new("test", verb)) {
            ConditionOutcome::Satisfied => true,
            ConditionOutcome::NotSatisfied(_) => false,
            ConditionOutcome::Unanswerable(why) => panic!("`{domain}.{verb}` is unanswerable: {why}"),
        }
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("hall_of_characters"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the hall builds");
    sim.step_n(AgentAction::default(), 10);
    let (body, id) = {
        let world = sim.world_mut();
        let mut forms = world.query_filtered::<(Entity, &CharacterForm), bevy::prelude::Without<ambition_platformer2d::characters::control::DrivingParticipant>>();
        let mut found: Vec<(Entity, String)> = forms.iter(world).map(|(entity, form)| (entity, form.id().to_owned())).collect();
        found.sort();
        found.into_iter().next().expect("the hall stages characters")
    };
    // Stand in front of it, close.
    for _ in 0..3 {
        let kinematics = *sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("the watcher has a body");
        sim.teleport_player((kinematics.pos.x + kinematics.facing.signum() * 120.0, kinematics.pos.y));
        sim.step(AgentAction::default());
    }
    assert!(ask(&sim, "watch", "alert", &[&id, "alarmed"]), "`{id}` sees the player in front of it");
    assert!(ask(&sim, "watch", "alert", &[&id, "suspicious"]), "alarmed is at least suspicious");
    sim.world_mut().entity_mut(body).insert(ActorFaction::Enemy);
    assert!(!ask(&sim, "watch", "unobserved", &[]), "a hostile body sees the player");
}

/// SM21: an empty Mana pool withholds the glide and flight, and a full one
/// gives them back.
#[test]
fn an_empty_pool_grounds_the_player() {
    use ambition_platformer2d::engine_core::{AbilityContribution, AbilityContributions, BodyAbilities};
    use ambition_platformer2d::engine_core::resources::ActorResources;
    use ambition_platformer2d::abilities::mana::{flight::FLIGHT_FUEL, MANA};
    use bevy::prelude::With;
    use ambition_platformer2d::characters::control::DrivingParticipant;
    fn set_mana(sim: &mut Platformer2dSimHarness, to: f32) {
        let world = sim.world_mut();
        let mut banks = world.query_filtered::<&mut ActorResources, With<DrivingParticipant>>();
        let mut bank = banks.single_mut(world).expect("one controlled body");
        bank.level_of_mut(&MANA).expect("the player holds Mana").current = to;
    }
    fn fuel_term(sim: &mut Platformer2dSimHarness) -> (Option<AbilityContribution>, bool) {
        let world = sim.world_mut();
        let mut bodies = world.query_filtered::<(&AbilityContributions, &BodyAbilities), With<DrivingParticipant>>();
        let (contributions, abilities) = bodies.single(world).expect("one controlled body");
        (contributions.get(FLIGHT_FUEL), abilities.abilities.glide)
    }
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    if let Some(mut mask) = sim
        .world_mut()
        .get_resource_mut::<ambition_platformer2d::dev_tools::dev_tools::ActiveEditableAbilityMask>()
    {
        mask.unlock_all_abilities = false;
    }
    assert!(sim.world().contains_resource::<ambition_platformer2d::abilities::mana::FlightFuel>(), "Ambition states a flight fuel rate");
    set_mana(&mut sim, 0.0);
    sim.step(AgentAction::default());
    let (term, glide) = fuel_term(&mut sim);
    assert!(matches!(term, Some(AbilityContribution::AccessCeiling(set)) if !set.glide && !set.fly), "an empty pool withholds flight: {term:?}");
    assert!(!glide, "no glide on an empty pool");
    set_mana(&mut sim, 100.0);
    sim.step_n(AgentAction::default(), 2);
    assert!(fuel_term(&mut sim).0.is_none(), "a full pool gives flight back");
}

/// SM7: `world.erase` removes a placement that is no body (a prop, a
/// pickup) and records it as erased; `actor.restore` clears the record.
#[test]
fn a_prop_can_be_erased_by_its_placement_id() {
    use ambition_platformer2d::platformer::sim_id::SimId;
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    let mut placements: Vec<String> = {
        let world = sim.world_mut();
        let mut props = world.query_filtered::<&SimId, bevy::prelude::Without<ambition_platformer2d::engine_core::BodyKinematics>>();
        props.iter(world).filter_map(|id| id.placement_key()).collect()
    };
    placements.sort();
    let Some(placement) = placements.first().cloned() else {
        panic!("the hub has a placement that is no body");
    };
    run_line(&mut sim, &format!("world.erase {placement}"));
    let still: usize = {
        let world = sim.world_mut();
        let mut props = world.query::<&SimId>();
        props.iter(world).filter(|id| id.placement_key().as_deref() == Some(placement.as_str())).count()
    };
    assert_eq!(still, 0, "`{placement}` is gone");
    let flag = format!("erased_{placement}");
    let save = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
    assert!(save.data().flag(&flag), "the erasure is recorded as `{flag}`");
    run_line(&mut sim, &format!("actor.restore {placement}"));
    let save = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
    assert!(!save.data().flag(&flag), "a restore clears it");
}

/// A robot that holds the portal sword, put at `at` in `room`, and its body.
fn robot_with_portal_sword(room: &str, at: (f32, f32)) -> (Platformer2dSimHarness, bevy::prelude::Entity) {
    use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room(room),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the room builds");
    sim.step_n(AgentAction::default(), 10);
    let world = sim.world_mut();
    let catalog = world.resource::<ambition_platformer2d::items::ItemCatalog>().clone();
    let sword = catalog.item("portalsword").expect("the shipped catalog has the portal sword");
    world.resource_mut::<ambition_platformer2d::items::OwnedItems>().grant(&catalog, sword, 1);
    world.write_message(ambition_platformer2d::items::ItemEquipRequested { participant: PlayerSlot::PRIMARY, item: sword });
    sim.teleport_player(at);
    sim.step_n(AgentAction::default(), 40);
    let world = sim.world_mut();
    let mut drivers = world.query_filtered::<bevy::prelude::Entity, bevy::prelude::With<DrivingParticipant>>();
    let body = drivers.single(world).expect("one controlled body");
    (sim, body)
}

/// The portals of the robot's own pair, end A then end B.
fn cut_ends(sim: &mut Platformer2dSimHarness) -> [Option<bevy::prelude::Vec2>; 2] {
    use ambition_platformer2d::portal::{PlacedPortal, PortalGunColor};
    let world = sim.world_mut();
    let mut portals = world.query::<&PlacedPortal>();
    let placed: Vec<_> = portals.iter(world).map(|portal| (portal.channel, portal.pos)).collect();
    [PortalGunColor::BLUE, PortalGunColor::ORANGE]
        .map(|end| placed.iter().find(|(channel, _)| *channel == end.channel()).map(|(_, pos)| *pos))
}

/// Cut toward `stick` (ahead, down) and let the move end. Returns the lowest
/// the robot's Mana went: it refills each tick.
fn cut(sim: &mut Platformer2dSimHarness, body: bevy::prelude::Entity, stick: (f32, f32)) -> f32 {
    let mut lowest = f32::MAX;
    for frame in 0..50 {
        let held = frame < 4;
        let (move_x, move_y) = if held { stick } else { (0.0, 0.0) };
        sim.step(AgentAction { move_x, move_y, attack: frame == 0, attack_held: held, ..AgentAction::default() });
        lowest = lowest.min(mana_of(sim, body));
    }
    lowest
}

/// Press Interact with nothing in reach: select the other end.
fn switch_end(sim: &mut Platformer2dSimHarness) {
    sim.step(AgentAction { interact: true, interact_held: true, ..AgentAction::default() });
    sim.step_n(AgentAction::default(), 5);
}

fn mana_of(sim: &Platformer2dSimHarness, body: bevy::prelude::Entity) -> f32 {
    sim.world()
        .get::<ambition_platformer2d::engine_core::resources::ActorResources>(body)
        .and_then(|bank| bank.level_of(&ambition_platformer2d::abilities::mana::MANA))
        .map(|level| level.current)
        .expect("the robot holds Mana")
}

/// SM14: a cut opens one end where it cuts and leaves it there; after the
/// switch a cut elsewhere opens the other end, and the robot that walks into
/// the second comes out of the first.
#[test]
fn two_portal_slashes_open_a_way_between_two_places() {
    let (mut sim, body) = robot_with_portal_sword("metal_detector_lab", (200.0, 380.0));
    let full = mana_of(&sim, body);
    let lowest = cut(&mut sim, body, (1.0, 0.0));
    let [a, b] = cut_ends(&mut sim);
    let a = a.expect("the first cut opens end A");
    assert!(b.is_none(), "one cut opens one end");
    assert!((a.x - 230.0).abs() < 40.0, "it opens at the robot: {a:?}");
    assert!(lowest >= full - 0.01, "a lone end is free");

    switch_end(&mut sim);
    sim.teleport_player((700.0, 380.0));
    sim.step_n(AgentAction::default(), 30);
    let before = mana_of(&sim, body);
    let lowest = cut(&mut sim, body, (1.0, 0.0));
    let [kept, b] = cut_ends(&mut sim);
    assert_eq!(kept, Some(a), "the first end stays where it was cut");
    let b = b.expect("the second cut opens end B");
    assert!((b.x - 730.0).abs() < 40.0, "it opens where the robot is now: {b:?}");
    assert!(lowest < before - 20.0, "to complete the pair costs Mana: {before} to {lowest}");

    let mut left = f32::MAX;
    for _ in 0..90 {
        sim.step(AgentAction { move_x: 1.0, ..AgentAction::default() });
        left = left.min(sim.observation().player_pos.0);
    }
    assert!(left < a.x + 20.0, "the robot walked into B and came out of A: {left}");
}

/// SM14: the same end cut again moves; the switch comes first for the other.
#[test]
fn a_second_portal_slash_without_a_switch_moves_the_end() {
    let (mut sim, body) = robot_with_portal_sword("metal_detector_lab", (200.0, 380.0));
    cut(&mut sim, body, (1.0, 0.0));
    sim.teleport_player((700.0, 380.0));
    sim.step_n(AgentAction::default(), 30);
    cut(&mut sim, body, (1.0, 0.0));
    let [a, b] = cut_ends(&mut sim);
    assert!(a.is_some_and(|a| a.x > 650.0) && b.is_none(), "end A moved and B never opened: {a:?} {b:?}");
}

/// SM14: a down cut lies on the ground underfoot and takes the robot in.
#[test]
fn a_down_portal_slash_opens_the_floor() {
    let (mut sim, body) = robot_with_portal_sword("metal_detector_lab", (200.0, 380.0));
    cut(&mut sim, body, (1.0, 0.0));
    let a = cut_ends(&mut sim)[0].expect("end A");
    switch_end(&mut sim);
    // Clear of the room's buried finds, which hold a body off the floor.
    sim.teleport_player((500.0, 380.0));
    sim.step_n(AgentAction::default(), 30);
    let mut left = f32::MAX;
    for frame in 0..120 {
        let held = frame < 4;
        let move_y = if held { 1.0 } else { 0.0 };
        sim.step(AgentAction { move_y, attack: frame == 0, attack_held: held, ..AgentAction::default() });
        left = left.min(sim.observation().player_pos.0);
    }
    assert!(cut_ends(&mut sim)[1].is_some_and(|b| (b.x - 500.0).abs() < 60.0), "end B is underfoot");
    assert!(left < a.x + 40.0, "the robot fell into B and came out of A: {left}");
}

/// SM14: the portal sword is a thing in the hand, as the portal gun is.
/// Attack fires no portal shot, Special does nothing, and with the hand empty
/// the pair closes and Attack is the robot's own blade again.
#[test]
fn the_portal_sword_is_held_and_takes_its_pair_with_it() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::combat::held_items::HeldItem;
    use ambition_platformer2d::combat::moveset::ActorMoveset;
    use ambition_platformer2d::portal::{PortalGenerator, PortalOpens, PortalShot};
    let bound = |sim: &Platformer2dSimHarness, body, verb: &str| {
        sim.world().get::<ActorMoveset>(body).expect("a moveset").0.verbs.get(verb).cloned()
    };
    let (mut sim, body) = robot_with_portal_sword("metal_detector_lab", (200.0, 380.0));
    assert_eq!(sim.world().get::<HeldItem>(body).map(|held| held.id().to_owned()).as_deref(), Some("portal_sword"));
    assert_eq!(sim.world().get::<PortalGenerator>(body).map(|generator| generator.opens), Some(PortalOpens::ByCut));
    assert_eq!(bound(&sim, body, "attack").as_deref(), Some("portal_slash"));

    for frame in 0..50 {
        sim.step(AgentAction { move_x: 1.0, special: frame == 0, special_held: frame < 4, ..AgentAction::default() });
    }
    assert_eq!(cut_ends(&mut sim), [None, None], "Special cut a portal");
    sim.teleport_player((200.0, 380.0));
    sim.step_n(AgentAction::default(), 30);
    for frame in 0..50 {
        sim.step(AgentAction { move_x: if frame < 4 { 1.0 } else { 0.0 }, attack: frame == 0, attack_held: frame < 4, ..AgentAction::default() });
        let world = sim.world_mut();
        assert_eq!(world.query::<&PortalShot>().iter(world).count(), 0, "Attack fired a portal shot");
    }
    assert!(cut_ends(&mut sim)[0].is_some(), "the end is open while the sword is held");

    sim.world_mut().write_message(ambition_platformer2d::items::ItemStowRequested {
        participant: PlayerSlot::PRIMARY,
        what: ambition_platformer2d::items::Stowed::Hand,
    });
    sim.step_n(AgentAction::default(), 10);
    assert!(sim.world().get::<HeldItem>(body).is_none(), "the sword is stowed");
    assert_eq!(cut_ends(&mut sim), [None, None], "the sword is put away and its pair closed");
    assert_eq!(bound(&sim, body, "attack").as_deref(), Some("blade_rise"), "the robot has its own blade again");
}

/// SM15: the Wireless Receiver's Use plays its call scene and keeps the
/// receiver in the bag.
#[test]
fn the_receiver_calls_and_is_kept() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    let receiver = {
        let world = sim.world_mut();
        let catalog = world.resource::<ambition_platformer2d::items::ItemCatalog>().clone();
        let receiver = catalog.item("wirelessreceiver").expect("the shipped catalog has the receiver");
        world.resource_mut::<ambition_platformer2d::items::OwnedItems>().grant(&catalog, receiver, 1);
        // Coverage here, so the call holds on its line.
        world.resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data_mut().set_flag("coverage.here", true);
        world.write_message(ambition_platformer2d::items::ItemUseRequested { participant: PlayerSlot::PRIMARY, item: receiver });
        receiver
    };
    let mut played = false;
    for _ in 0..30 {
        sim.step(AgentAction::default());
        let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        if active.iter().any(|playing| playing.script_id() == "story_receiver_call") {
            played = true;
            break;
        }
    }
    assert!(played, "the receiver's call scene plays");
    assert!(sim.world().resource::<ambition_platformer2d::items::OwnedItems>().has(receiver), "the receiver is kept");
}

/// SM1 cut T2: a rider that its car carries into the room's edge exit at
/// deck height arrives in the next room on the same car, which keeps the
/// same timetable there (the sandbox's train lab).
#[test]
fn a_rider_crosses_into_the_next_room_on_its_car() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    fn car(sim: &mut Platformer2dSimHarness, id: &str) -> Option<(f32, f32)> {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        rooms
            .iter(world)
            .find_map(|set| set.0.iter().find(|platform| platform.id == id).map(|platform| (platform.pos.x, platform.pos.y)))
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("train_lab_west"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the train lab builds");
    sim.step_n(AgentAction::default(), 5);
    // Wait (at most one loop) for the car to run along the west room's deck.
    let mut at = None;
    for _ in 0..60 * 50 {
        if let Some(pos) = car(&mut sim, "train_lab_west_car").filter(|(x, y)| *y < 600.0 && (300.0..700.0).contains(x)) {
            at = Some(pos);
            break;
        }
        sim.step(AgentAction::default());
    }
    let at = at.expect("the car came along the west room's deck");
    sim.teleport_player((at.0, at.1 - 60.0));
    let mut crossed = false;
    for _ in 0..60 * 12 {
        let seen = sim.step(AgentAction::default());
        if seen.active_room == "train_lab_east" {
            crossed = true;
            break;
        }
    }
    assert!(crossed, "the car carried the rider into the east room");
    sim.step_n(AgentAction::default(), 20);
    let before = sim.observation();
    let car_before = car(&mut sim, "train_lab_east_car").expect("the east room has its car");
    sim.step_n(AgentAction::default(), 30);
    let after = sim.observation();
    let car_after = car(&mut sim, "train_lab_east_car").unwrap();
    assert!(after.on_ground, "the rider stands on the car in the east room: {:?} car {car_after:?}", after.player_pos);
    assert!((after.player_pos.0 - car_after.0).abs() < 170.0, "the rider is on the car: {:?} car {car_after:?}", after.player_pos);
    let (rode, carried) = (after.player_pos.0 - before.player_pos.0, car_after.0 - car_before.0);
    assert!(carried > 50.0 && (rode - carried).abs() < 24.0, "the rider rides on with the car: body {rode}, car {carried}");
}

/// SM19: a buried find (a breakable with the look `buried`) is not drawn,
/// and a low hit where it lies digs it up (the sandbox's metal detector lab).
#[test]
fn a_buried_find_is_dug_up_where_the_detector_sings() {
    use ambition_platformer2d::breakables::BreakableFeature;
    use ambition_platformer2d::combat::components::FeatureId;
    const FIND: &str = "metal_detector_lab_ring";
    fn broken(sim: &mut Platformer2dSimHarness) -> Option<bool> {
        let world = sim.world_mut();
        let mut finds = world.query::<(&FeatureId, &BreakableFeature)>();
        finds.iter(world).find(|(id, _)| id.as_str() == FIND).map(|(_, find)| find.broken())
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("metal_detector_lab"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the metal detector lab builds");
    sim.step_n(AgentAction::default(), 10);
    assert_eq!(broken(&mut sim), Some(false), "the find lies in the floor");
    {
        let world = sim.world_mut();
        let mut finds = world.query::<(&FeatureId, &BreakableFeature)>();
        let (_, find) = finds.iter(world).find(|(id, _)| id.as_str() == FIND).unwrap();
        assert_eq!(find.look(), Some(ambition_platformer2d::breakables::BURIED_LOOK));
    }
    // Stand just west of it, facing it, and strike low.
    sim.teleport_player((660.0, 380.0));
    sim.step_n(AgentAction::default(), 20);
    sim.step(AgentAction { move_x: 1.0, ..AgentAction::default() });
    for _ in 0..8 {
        sim.step(AgentAction { move_y: 1.0, attack: true, ..AgentAction::default() });
        sim.step_n(AgentAction { move_y: 1.0, ..AgentAction::default() }, 24);
        if broken(&mut sim) == Some(true) {
            break;
        }
    }
    assert_eq!(broken(&mut sim), Some(true), "a low hit dug up the find");
}

/// SM9 in a scene: the overheard talk plays its line while no hostile body
/// sees the player.
#[test]
fn an_unobserved_player_overhears_the_talk() {
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::cutscene::CutsceneTriggerQueue>()
        .request("story_overheard_demo");
    let mut heard = false;
    for _ in 0..60 {
        sim.step(AgentAction::default());
        let active = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>();
        if active.iter().any(|playing| playing.script_id() == "story_overheard_demo" && playing.line().is_some()) {
            heard = true;
            break;
        }
    }
    assert!(heard, "with no hostile body watching, the talk plays its line");
}

/// SM7 for terrain: a lock wall gated on its own erased flag stands until
/// `world.erase` and returns on `actor.restore` (the metal detector lab's
/// boulder).
#[test]
fn erasable_terrain_opens_and_returns() {
    const BOULDER: &str = "metal_detector_lab_boulder";
    fn walk_east(sim: &mut Platformer2dSimHarness) -> f32 {
        sim.teleport_player((1300.0, 380.0));
        sim.step_n(AgentAction::default(), 10);
        sim.step_n(AgentAction { move_x: 1.0, ..AgentAction::default() }, 60);
        sim.observation().player_pos.0
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("metal_detector_lab"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the metal detector lab builds");
    sim.step_n(AgentAction::default(), 10);
    let blocked = walk_east(&mut sim);
    assert!(blocked < 1400.0, "the boulder stands: walked to {blocked}");
    run_line(&mut sim, &format!("world.erase {BOULDER}"));
    sim.step_n(AgentAction::default(), 5);
    let through = walk_east(&mut sim);
    assert!(through > 1450.0, "the erased boulder is gone: walked to {through}");
    run_line(&mut sim, &format!("actor.restore {BOULDER}"));
    sim.step_n(AgentAction::default(), 5);
    let again = walk_east(&mut sim);
    assert!(again < 1400.0, "the restored boulder stands again: walked to {again}");
}

/// SM7: a removal volume (a stationary Void) removes a body that enters
/// it, and leaves the player alone (the metal detector lab's Void).
#[test]
fn a_removal_volume_consumes_what_enters_it() {
    use ambition_platformer2d::combat::components::FeatureId;
    fn present(sim: &mut Platformer2dSimHarness, id: &str) -> bool {
        let world = sim.world_mut();
        let mut features = world.query::<&FeatureId>();
        features.iter(world).any(|feature| feature.as_str() == id)
    }
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options().with_required_start_room("metal_detector_lab"),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the metal detector lab builds");
    sim.step_n(AgentAction::default(), 10);
    sim.spawn_enemy_character_at(
        "sample",
        "Strandbeest",
        (1008.0, 330.0),
        (100.0, 112.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("stand_still".to_string()),
        "strandbeest",
    );
    sim.step(AgentAction::default());
    let mut consumed = false;
    for _ in 0..30 {
        sim.step(AgentAction::default());
        if !present(&mut sim, "sample") {
            consumed = true;
            break;
        }
    }
    assert!(consumed, "the Void removed the body thrown into it");
    sim.teleport_player((1008.0, 380.0));
    sim.step_n(AgentAction::default(), 20);
    assert!(sim.observation().player_pos.0 > 900.0, "the player is not removed");
}

/// SM19: the Ocarina plays notes, and the rhythm encounter judges the
/// response by the note the player plays on each beat.
#[test]
fn the_ocarina_answers_the_rhythm_encounter() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    fn flag(sim: &Platformer2dSimHarness, id: &str) -> bool {
        sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(id)
    }
    fn playing(sim: &Platformer2dSimHarness, id: &str) -> bool {
        use ambition_platformer2d::platformer::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
        let catalog = sim.world().resource::<ConditionCatalog>();
        matches!(
            catalog.evaluate(sim.world(), &ConditionId::new("actor", "playing_move"), &[AuthoredArg::Name(id.into())], &AuthoredAsk::new("test", "playing_move")),
            ConditionOutcome::Satisfied
        )
    }
    fn start(sim: &mut Platformer2dSimHarness) -> u32 {
        sim.world_mut().resource_mut::<ambition_platformer2d::cutscene::CutsceneTriggerQueue>().request("story_rhythm_demo");
        for waited in 0..30 {
            sim.step(AgentAction::default());
            if sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>().iter().any(|playing| playing.script_id() == "story_rhythm_demo") {
                return waited;
            }
        }
        panic!("the rhythm encounter did not start");
    }
    let mut sim = hub();
    sim.step_n(AgentAction::default(), 10);
    {
        let world = sim.world_mut();
        let catalog = world.resource::<ambition_platformer2d::items::ItemCatalog>().clone();
        let ocarina = catalog.item("ocarina").expect("the shipped catalog has the Ocarina");
        world.resource_mut::<ambition_platformer2d::items::OwnedItems>().grant(&catalog, ocarina, 1);
        world.write_message(ambition_platformer2d::items::ItemEquipRequested { participant: PlayerSlot::PRIMARY, item: ocarina });
    }
    sim.step_n(AgentAction::default(), 5);
    // A plain attack plays the first note.
    sim.step(AgentAction { attack: true, ..AgentAction::default() });
    let mut heard = false;
    for _ in 0..6 {
        sim.step(AgentAction::default());
        heard |= playing(&sim, "ocarina_note_1");
    }
    assert!(heard, "Attack plays the Ocarina's first note");
    sim.step_n(AgentAction::default(), 30);
    // A direction picks the note: Forward the third, Up the second.
    for (note, action) in [
        (3u8, AgentAction { attack: true, move_x: 1.0, ..AgentAction::default() }),
        (2, AgentAction { attack: true, move_y: -1.0, ..AgentAction::default() }),
    ] {
        sim.step(action);
        let mut heard = false;
        for _ in 0..6 {
            heard |= playing(&sim, &format!("ocarina_note_{note}"));
            sim.step(AgentAction::default());
        }
        assert!(heard, "the direction plays note {note}");
        sim.step_n(AgentAction::default(), 30);
    }
    // No response: the encounter records a miss.
    start(&mut sim);
    sim.step_n(AgentAction::default(), 60 * 5);
    assert!(flag(&sim, "rhythm_demo.missed") && !flag(&sim, "rhythm_demo.passed"), "silence misses the phrase");
    // The response 1, 3, 2, each note pressed just before its beat.
    start(&mut sim);
    let press = |n: u8| match n {
        1 => AgentAction { attack: true, ..AgentAction::default() },
        3 => AgentAction { attack: true, move_x: 1.0, ..AgentAction::default() },
        _ => AgentAction { attack: true, move_y: -1.0, ..AgentAction::default() },
    };
    // Each beat is judged by the Branch after a half-second wait: press the
    // note that Branch asks for late in the wait. A taken Branch splices its
    // beats into the playing script, so the next judge is found by reading
    // the script, not by counting.
    let mut pressed_at = None;
    for _ in 0..60 * 8 {
        let next = sim
            .world()
            .resource::<ambition_platformer2d::cutscene::ActiveCutscene>()
            .iter()
            .find(|playing| playing.script_id() == "story_rhythm_demo")
            .map(|playing| {
                let runtime = &playing.runtime;
                let judged = match runtime.script.beats.get(runtime.beat_index + 1) {
                    Some(ambition_platformer2d::cutscene::CutsceneBeat::Branch { condition, .. }) => condition
                        .strip_prefix("actor.playing_move ocarina_note_")
                        .and_then(|n| n.parse::<u8>().ok()),
                    _ => None,
                };
                (runtime.beat_index, runtime.elapsed, judged)
            });
        let Some((at, elapsed, judged)) = next else { break };
        match judged {
            Some(note) if elapsed >= 0.36 && pressed_at != Some(at) => {
                pressed_at = Some(at);
                sim.step(press(note));
            }
            _ => {
                sim.step(AgentAction::default());
            }
        }
    }
    sim.step_n(AgentAction::default(), 90);
    assert!(flag(&sim, "rhythm_demo.passed"), "the right notes on the beats pass: missed {}", flag(&sim, "rhythm_demo.missed"));
}
