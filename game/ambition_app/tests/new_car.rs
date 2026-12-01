//! A NEW CAR! (`docs/planning/game/bosses.md`): the game show's prize car
//! drives at a contestant who won it. Its script drives its body
//! (`ambition.boss.drive`), so it charges along the floor, goes through its
//! portals and flies out of them in an arc.

#![cfg(all(feature = "rl_sim", feature = "portal"))]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::extension::ExtensionFaults;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;

/// The game show's stage: the car is fought where it was won.
const SHOWROOM: &str = "math_hotel_ballroom";
const HOST: &str = "npc_math_monty";

/// A show won behind door 1: its panel up, the car behind it, the prize
/// case open (`monty_won`, set before the car goes) and the reveal over
/// (`monty_car_go`), so the car wakes.
fn enter() -> (Platformer2dSimHarness, Entity, Entity) {
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("monty_open_1", true);
    save.set_flag("monty_prize_1", true);
    save.set_flag("monty_won", true);
    save.set_flag("monty_car_go", true);
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options(SHOWROOM).with_save(save),
    )
    .expect("load the showroom");
    sim.step_n(AgentAction::default(), 3);
    let world = sim.world_mut();
    let boss = world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find(|(_, config)| config.behavior.id == "new_car")
        .expect("the won car waits in its showroom")
        .0;
    let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    (sim, boss, player)
}

fn faults(sim: &Platformer2dSimHarness) {
    let faults = sim.world().resource::<ExtensionFaults>();
    assert_eq!(faults.total, 0, "{:?}", faults.recent);
}

fn awake(sim: &Platformer2dSimHarness, boss: Entity) -> bool {
    sim.world().get::<BossEncounter>(boss).is_some_and(|status| status.encounter.as_ref().is_some_and(|state| !matches!(state.phase, BossEncounterPhase::Dormant)))
}

/// Keep the contestant alive, so the car's moves run on.
fn mend(sim: &mut Platformer2dSimHarness, player: Entity) {
    if let Some(mut health) = sim.world_mut().get_mut::<BodyHealth>(player) {
        let max = health.health.max;
        health.health.current = max;
    }
}

fn set_health(sim: &mut Platformer2dSimHarness, boss: Entity, hp: i32) {
    sim.world_mut().get_mut::<BodyHealth>(boss).unwrap().health.current = hp;
}

/// What the car did over `ticks`: the span of x it drove, how high it rose
/// over its floor, how many times it went through a portal (a jump of x in
/// one tick), and how many times it stopped dead against something and
/// started again from rest (a wall). A brake slows it by under a pixel a
/// tick, and the hitstop of a blow freezes it and lets it go on at speed.
#[derive(Debug, Default)]
struct Drive {
    min_x: f32,
    max_x: f32,
    rise: f32,
    transits: u32,
    stops: u32,
    stopped_at: Vec<(f32, f32)>,
}

fn watch(sim: &mut Platformer2dSimHarness, boss: Entity, player: Entity, ticks: u32, floor_y: f32) -> Drive {
    let mut drive = Drive { min_x: f32::MAX, max_x: f32::MIN, ..Drive::default() };
    let mut last = sim.world().get::<BodyKinematics>(boss).unwrap().pos;
    let mut step = 0.0_f32;
    // Where it stopped dead, until it moves again.
    let mut halted: Option<(f32, f32)> = None;
    for _ in 0..ticks {
        sim.step(AgentAction::default());
        mend(sim, player);
        faults(sim);
        let at = sim.world().get::<BodyKinematics>(boss).unwrap().pos;
        drive.min_x = drive.min_x.min(at.x);
        drive.max_x = drive.max_x.max(at.x);
        drive.rise = drive.rise.max(floor_y - at.y);
        let moved = at.x - last.x;
        if moved.abs() > 600.0 {
            drive.transits += 1;
        } else {
            if step.abs() > 6.0 && moved.abs() < 1.0 {
                halted = Some((at.x, at.y));
            } else if moved.abs() >= 1.0 {
                if let Some(stop) = halted.take() {
                    if moved.abs() < 6.0 {
                        drive.stops += 1;
                        drive.stopped_at.push(stop);
                    }
                }
            }
            step = moved;
        }
        last = at;
    }
    drive
}

/// ⭐ Phase 1 charges across the stage on the floor; phase 2 drives into a
/// portal and flies out of the other end; the enrage springs, and dives out
/// of a portal high over the stage into one in the floor. It never drives
/// into a wall: a pair opens there instead. No script fault on the way.
#[test]
fn the_car_charges_jumps_through_its_portals_and_springs() {
    let (mut sim, boss, player) = enter();
    // The prize waits until the contestant walks in to look at it.
    let walk = AgentAction { move_x: 1.0, ..AgentAction::default() };
    let mut woke = false;
    for _ in 0..240 {
        sim.step(walk.clone());
        if awake(&sim, boss) {
            woke = true;
            break;
        }
    }
    assert!(woke, "the car wakes when the contestant walks in");
    // The reveal: the name card, its honks, its drive out at the contestant,
    // which runs the host down (`monty_show.rhai`).
    for _ in 0..200 {
        sim.step(AgentAction::default());
        mend(&mut sim, player);
        faults(&sim);
    }
    let host_here = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<&ambition_platformer2d::characters::actor::CharacterForm>().iter(world).any(|worn| worn.0.to_string() == HOST)
    };
    let ground_y = sim.world().get::<BodyKinematics>(boss).unwrap().pos.y;

    let test_drive = watch(&mut sim, boss, player, 60 * 10, ground_y);
    eprintln!("phase 1: {test_drive:?}");
    assert!(test_drive.max_x - test_drive.min_x > 900.0, "it charges across the showroom: {test_drive:?}");
    assert!(test_drive.rise < 12.0, "it charges on the floor: {test_drive:?}");
    assert_eq!(test_drive.stops, 0, "it never stops dead against a wall: {test_drive:?}");
    assert!(!host_here(&mut sim), "the car ran the host down");

    set_health(&mut sim, boss, 14);
    let stunt = watch(&mut sim, boss, player, 60 * 16, ground_y);
    eprintln!("phase 2: {stunt:?}");
    assert!(stunt.transits >= 1, "it drives through a portal: {stunt:?}");
    assert!(stunt.rise > 30.0, "it comes out of the portal in the air: {stunt:?}");
    assert_eq!(stunt.stops, 0, "it never stops dead against a wall: {stunt:?}");

    set_health(&mut sim, boss, 6);
    let springs = watch(&mut sim, boss, player, 60 * 12, ground_y);
    eprintln!("enrage: {springs:?}");
    assert!(springs.rise > 100.0, "it springs over the floor: {springs:?}");
    // The dive comes out of a portal high over the stage, falls into one in
    // the floor and comes out of the far wall.
    assert!(springs.rise > 400.0, "it dives out of a portal high over the floor: {springs:?}");
    assert_eq!(springs.stops, 0, "it never stops dead against a wall: {springs:?}");

    // The last blow totals it: the wreck plays out with no script fault.
    set_health(&mut sim, boss, 0);
    for _ in 0..60 * 4 {
        sim.step(AgentAction::default());
        mend(&mut sim, player);
        faults(&sim);
    }
}
