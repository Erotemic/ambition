#![cfg(feature = "rl_sim")]
//! The mayor of Mara Town brings the hat to the next one, and it goes from head
//! to hand to hand to head (`offices` in `npc_lives.ron`).

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
use ambition_platformer2d::characters::{actor::CharacterForm, equipment::WornEquipment};
use ambition_platformer2d::combat::held_items::HeldItem;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::time::{DayClock, DayCycle};
use bevy::prelude::World;

use crate::common::base;
use crate::the_gate_network::{room, room_with, save};

const HAT: &str = "mayor_top_hat";

fn set_time(sim: &mut Platformer2dSimHarness, day: u32, hour: f32) {
    let world = sim.world_mut();
    let mut clock = DayClock::at_hour(world.resource::<DayCycle>(), hour);
    clock.day = day;
    *world.resource_mut::<DayClock>() = clock;
}

/// Each hat in the live room: who has it, whether it is on the head, and where.
fn hats(sim: &mut Platformer2dSimHarness) -> Vec<(String, bool, f32)> {
    let world = sim.world_mut();
    let mut seen = Vec::new();
    for (form, kin, worn, held) in world
        .query::<(&CharacterForm, &BodyKinematics, Option<&WornEquipment>, Option<&HeldItem>)>()
        .iter(world)
    {
        if worn.is_some_and(|worn| worn.wears(HAT)) {
            seen.push((form.id().to_owned(), true, kin.pos.x));
        }
        if held.is_some_and(|held| held.id() == HAT) {
            seen.push((form.id().to_owned(), false, kin.pos.x));
        }
    }
    seen
}

fn is_mayor(world: &World, character: &str) -> bool {
    matches!(
        world.resource::<ConditionCatalog>().evaluate(
            world,
            &ConditionId::new("office", "held_by"),
            &[AuthoredArg::Name("mayor_of_mara_town".into()), AuthoredArg::Name(character.into())],
            &AuthoredAsk::new("test", "who is the mayor"),
        ),
        ConditionOutcome::Satisfied
    )
}

/// Whether `a` and the body of `b` nearest to it look at each other.
fn they_face(sim: &mut Platformer2dSimHarness, a: &str, b: &str) -> bool {
    let world = sim.world_mut();
    let mut cast = world.query::<(&CharacterForm, &BodyKinematics)>();
    let of = |world: &World, cast: &mut bevy::prelude::QueryState<(&CharacterForm, &BodyKinematics)>, who: &str| {
        cast.iter(world).filter(|(form, _)| form.id() == who).map(|(_, kin)| *kin).collect::<Vec<_>>()
    };
    let (from, to) = (of(world, &mut cast, a), of(world, &mut cast, b));
    from.iter().flat_map(|a| to.iter().map(move |b| (a, b)))
        .min_by(|x, y| x.0.pos.distance(x.1.pos).total_cmp(&y.0.pos.distance(y.1.pos)))
        .is_some_and(|(a, b)| (b.pos.x - a.pos.x) * a.facing > 0.0 && (a.pos.x - b.pos.x) * b.facing > 0.0)
}

/// Step until `character` is the mayor. There is one hat on each tick.
fn until_mayor(sim: &mut Platformer2dSimHarness, character: &str, ticks: usize) -> Vec<(String, bool)> {
    let mut trail: Vec<(String, bool)> = Vec::new();
    let mut in_hand = 0;
    for _ in 0..ticks {
        sim.step(base());
        let now = hats(sim);
        assert_eq!(now.len(), 1, "one hat, in one place: {now:?} after {trail:?}");
        if !now[0].1 && now[0].0 != character {
            in_hand += 1;
            // The giver has the hat in hand: the two look at each other on each tick.
            if in_hand > 5 {
                assert!(they_face(sim, &now[0].0.clone(), character), "{} and {character} look away", now[0].0);
            }
        }
        let (who, on, _) = now[0].clone();
        if trail.last() != Some(&(who.clone(), on)) {
            trail.push((who, on));
        }
        if is_mayor(sim.world(), character) {
            return trail;
        }
    }
    panic!("{character} did not become the mayor: {trail:?}, {:?}", hats(sim));
}

#[test]
fn the_mayor_walks_to_the_next_one_and_hands_over_the_hat() {
    let mut sim = room("mara_town");
    set_time(&mut sim, 3, 6.9);
    sim.step_n(base(), 40);
    let first = hats(&mut sim);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].0 == "npc_mara_warden" && first[0].1, "the Warden is the first mayor: {first:?}");
    let gate = first[0].2;

    let trail = until_mayor(&mut sim, "npc_mara_voss", 3600);
    let step = |who: &str, on: bool| (who.to_owned(), on);
    assert_eq!(
        trail,
        [step("npc_mara_warden", true), step("npc_mara_warden", false), step("npc_mara_voss", false), step("npc_mara_voss", true)],
    );
    let voss = hats(&mut sim)[0].2;
    assert!((voss - gate).abs() > 60.0, "the Warden went to Voss, and Voss stayed in place");

    // The Warden goes home without it.
    sim.step_n(base(), 2400);
    let world = sim.world_mut();
    let warden = world.query::<(&CharacterForm, &BodyKinematics)>().iter(world)
        .find(|(form, _)| form.id() == "npc_mara_warden").map(|(_, kin)| kin.pos.x).unwrap();
    assert!((warden - gate).abs() < 24.0, "the Warden is back at the gate: {warden} and {gate}");
}

#[test]
fn the_mayor_goes_on_with_the_walk_after_a_reload() {
    let mut sim = room("mara_town");
    set_time(&mut sim, 3, 6.9);
    sim.step_n(base(), 40);
    until_mayor(&mut sim, "npc_mara_voss", 3600);
    set_time(&mut sim, 3, 10.05);
    sim.step_n(base(), 90);
    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with("mara_town", saved);
    assert!(is_mayor(sim.world(), "npc_mara_voss"), "the save keeps the mayor");
    assert_eq!(hats(&mut sim).len(), 1);
    until_mayor(&mut sim, "npc_mara_vance", 4800);

    // The next one keeps the tavern. The hat goes in by its door.
    set_time(&mut sim, 3, 13.05);
    for _ in 0..9000 {
        sim.step(base());
        assert!(hats(&mut sim).len() <= 1);
        if is_mayor(sim.world(), "npc_mara_elara") {
            assert!(hats(&mut sim).is_empty(), "the hat is in the tavern");
            return;
        }
    }
    panic!("Elara did not become the mayor: {:?}", hats(&mut sim));
}

#[test]
#[ignore = "dev check: watch the house patrol for one minute"]
fn the_house_walks_its_plot_and_stops_to_talk() {
    use ambition_platformer2d::conversation::ActiveConversation;
    use bevy::prelude::Entity;

    let mut sim = room("mara_town");
    let world = sim.world_mut();
    let house = world.query::<(Entity, &CharacterForm)>().iter(world)
        .find(|(_, form)| form.id() == "npc_smart_house").expect("the sixth house").0;
    let position = |sim: &Platformer2dSimHarness| sim.world().get::<BodyKinematics>(house).unwrap().pos.x;
    let (mut left, mut right) = (position(&sim), position(&sim));
    for _ in 0..3600 {
        sim.step(base());
        left = left.min(position(&sim));
        right = right.max(position(&sim));
    }
    assert!(left >= 2915.0 && right <= 3071.0 && right - left > 48.0, "house patrol {left} to {right}");
    sim.teleport_player((position(&sim) - 56.0, 1000.0));
    sim.step_n(base(), 3);
    sim.step(ambition_app::AgentAction { interact: true, interact_held: true, ..base() });
    sim.step_n(base(), 8);
    assert!(sim.world().resource::<ActiveConversation>().conversations().any(|live| live.talker == Some(house)));
    let stopped = position(&sim);
    sim.step_n(base(), 30);
    assert!((position(&sim) - stopped).abs() < 1.0);
}

#[test]
fn an_early_request_starts_the_same_handover() {
    let mut sim = room("mara_town");
    set_time(&mut sim, 3, 5.0);
    sim.step_n(base(), 40);
    assert!(is_mayor(sim.world(), "npc_mara_warden"));
    crate::story_mechanics_land::run_line(&mut sim, "office.pass mayor_of_mara_town");
    until_mayor(&mut sim, "npc_mara_voss", 3600);
    assert!(is_mayor(sim.world(), "npc_mara_voss"));
}
