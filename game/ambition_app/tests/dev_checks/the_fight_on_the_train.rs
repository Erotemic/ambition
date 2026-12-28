//! The fight on the moving train (`train_fight_practice`): the place moves,
//! the edge is a danger, and a loss is an answer for the story.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::world::collision::MovingPlatformSet;
use bevy::prelude::Entity;

const TRAIN: &str = "train_fight_practice";
const OUTLAWS: [&str; 2] = ["one_armed_bandit", "multi_armed_bandit"];

fn begin() -> Platformer2dSimHarness {
    let mut sim = fixed_60hz_room_sim(TRAIN);
    // The kit of this part of the story: the sword and one jump.
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = false;
    sim.step_n(base(), 5);
    sim
}

fn has(sim: &Platformer2dSimHarness, flag: &str) -> bool {
    sim.world().resource::<AmbitionGameSave>().data().flag(flag)
}

/// How far the train has come.
fn train(sim: &mut Platformer2dSimHarness) -> f32 {
    let world = sim.world_mut();
    let mut rooms = world.query::<&MovingPlatformSet>();
    let id = format!("{TRAIN}_box_1");
    rooms.iter(world).find_map(|set| set.0.iter().find(|car| car.id == id).map(|car| car.pos.x)).unwrap_or(f32::NAN)
}

/// Each outlaw who is up: the body, its place along the train, and its feet.
fn outlaws(sim: &mut Platformer2dSimHarness) -> Vec<(Entity, f32, f32)> {
    let from = train(sim);
    let world = sim.world_mut();
    let mut bodies = world.query::<(Entity, &CharacterForm, &BodyHealth, &BodyKinematics)>();
    let mut up: Vec<_> = bodies
        .iter(world)
        .filter(|(_, form, health, _)| OUTLAWS.contains(&form.id()) && health.alive())
        .map(|(body, _, _, kin)| (body, kin.pos.x - from, kin.pos.y + kin.size().y * 0.5))
        .collect();
    up.sort_by(|a, b| a.1.total_cmp(&b.1));
    up
}

#[test]
#[ignore = "dev check: run when you change the fight on the moving train"]
fn the_train_carries_the_fight() {
    let mut sim = begin();
    let (start, on) = (train(&mut sim), outlaws(&mut sim));
    assert_eq!(on.len(), 3, "three outlaws hold the train");
    let me = sim.observation().player_pos.0 - start;
    sim.step_n(base(), 60 * 8);
    let (now, still) = (train(&mut sim), outlaws(&mut sim));
    let moved = now - start;
    assert!(moved > 1000.0, "the train runs: {moved} px in 8 s");
    assert_eq!(still.len(), 3, "nobody falls off a train with nobody to fight");
    for ((_, before, feet), (_, after, now)) in on.iter().zip(&still) {
        assert!((before - after).abs() < 400.0 && now - feet < 140.0, "an outlaw rides: {before} to {after}, feet {feet} to {now}");
    }
    let seen = sim.observation();
    assert!((seen.player_pos.0 - now - me).abs() < 40.0, "Scout rides: {me} to {}", seen.player_pos.0 - now);
}

#[test]
#[ignore = "dev check: run when you change the fight on the moving train"]
fn a_fall_costs_the_train_and_the_story_goes_on() {
    let mut sim = begin();
    let whole = sim.observation().hp;
    for _ in 0..60 * 12 {
        if sim.observation().active_room == "train_fight_roadside" {
            break;
        }
        // Off the back of the last car.
        sim.step(AgentAction { move_x: -1.0, ..base() });
    }
    assert_eq!(sim.observation().active_room, "train_fight_roadside", "the fall ends by the road");
    sim.step_n(base(), 60 * 4);
    assert!(has(&sim, "train_fight_fell") && !has(&sim, "train_fight_won"), "the scene knows how it ended");
    assert_eq!(sim.observation().hp, whole, "a fall is not a death");
}

#[test]
#[ignore = "dev check: run when you change the fight on the moving train"]
fn scout_can_win_the_train() {
    let mut sim = begin();
    let me = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap()
    };
    let whole = sim.world().get::<BodyHealth>(me).unwrap().current();
    // The gaps between the cars, along the train from its first car's middle.
    const GAPS: [(f32, f32); 3] = [(200.0, 340.0), (850.0, 1010.0), (1480.0, 1610.0)];;
    for tick in 0..60 * 50u32 {
        if ["won", "held_out", "fell"].iter().any(|end| has(&sim, &format!("train_fight_{end}"))) {
            break;
        }
        let from = train(&mut sim);
        let (mine, high) = (sim.observation().player_pos.0 - from, sim.observation().player_pos.1);
        let foe = outlaws(&mut sim).into_iter().map(|(_, at, _)| at).min_by(|a, b| (a - mine).abs().total_cmp(&(b - mine).abs()));
        let gap = foe.map_or(0.0, |at| at - mine);
        let leap = GAPS.iter().any(|(from, to)| (*from..*to).contains(&mine)) && gap > 60.0;
        // Up the crates at the front of the flat car, to the roof of the next.
        let climb = (1260.0..1480.0).contains(&mine) && high > 470.0 && gap > 60.0;
        let grounded = sim.observation().on_ground;
        let press = gap.abs() < 74.0 && tick % 22 == 0;
        sim.step(AgentAction {
            move_x: if gap.abs() > 56.0 { gap.signum() } else { 0.0 },
            jump: (leap || climb) && grounded,
            jump_held: leap || climb,
            attack: press,
            attack_held: press,
            ..base()
        });
    }
    let left = sim.world().get::<BodyHealth>(me).map(|health| health.current()).unwrap_or_default();
    eprintln!("the train: health {whole} to {left}");
    assert!(has(&sim, "train_fight_won") && !has(&sim, "train_fight_fell"), "the sword and one jump win the train");
}

#[test]
#[ignore = "dev check: run when you change the fight on the moving train"]
fn a_player_who_holds_out_reaches_the_yard() {
    let mut sim = begin();
    sim.step_n(base(), 60 * 47);
    assert!(has(&sim, "train_fight_held_out"), "the ride ends at the yard");
    assert!(!has(&sim, "train_fight_won") && !has(&sim, "train_fight_fell"), "one ending, not two");
    assert_eq!(sim.observation().active_room, TRAIN);
}
