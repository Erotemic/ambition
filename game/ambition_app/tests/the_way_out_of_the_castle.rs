//! The way out of Castle Godwin (`docs/planning/game/bosses.md`): the door of
//! the old drain has bars until the Inugami is dead. The scene
//! `castle_godwin_way_out` opens them and the drain's mouth in the gatehouse.
//!
//! Here the head dies in the arena, before its hunt, so Morinu is not called:
//! the way opens without her. `examples/inugami_e2e.rs` plays the whole fight
//! and her last visit.
#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_content::bosses::inugami::{conductor_record, INUGAMI_ID};
use ambition_content::bosses::wolfenstein::WOLFENSTEIN_ID;
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::world::rooms::{DoorLockPhases, DoorLockRegistry};
use bevy::prelude::*;

const ROOM: &str = "castle_godwin_throne";
const DOOR: &str = "castle_godwin_throne_passage";
const OPEN: &str = "castle_godwin_way_out_open";

fn castle() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).expect("the throne room builds");
    steps(&mut sim, 30);
    sim
}

fn steps(sim: &mut Platformer2dSimHarness, ticks: usize) {
    for _ in 0..ticks {
        sim.step(AgentAction::default());
    }
}

fn kill(sim: &mut Platformer2dSimHarness, id: &str) -> Entity {
    let world = sim.world_mut();
    let boss = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, c)| c.behavior.id == id).map(|(e, _)| e).expect("the boss");
    world.get_mut::<BodyHealth>(boss).expect("health").health.current = 0;
    boss
}

fn lets_through(sim: &Platformer2dSimHarness) -> bool {
    let world = sim.world();
    world.resource::<DoorLockRegistry>().lets_through(world.resource::<DoorLockPhases>(), false, DOOR)
}

fn flag(sim: &Platformer2dSimHarness) -> bool {
    sim.world().resource::<AmbitionGameSave>().data().flag(OPEN)
}

/// Both of them dead: he, and then his head.
fn beat_him(sim: &mut Platformer2dSimHarness) {
    kill(sim, WOLFENSTEIN_ID);
    let woke = (0..16 * 60).any(|_| {
        steps(sim, 1);
        let world = sim.world_mut();
        let head = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, c)| c.behavior.id == INUGAMI_ID).map(|(e, _)| e);
        head.is_some_and(|head| conductor_record(sim.world(), head).is_some_and(|c| c.woke()))
    });
    assert!(woke, "the head rises");
    assert!(!lets_through(sim) && !flag(sim), "the bars stand while it lives");
    kill(sim, INUGAMI_ID);
}

#[test]
fn the_bars_open_when_the_inugami_is_dead_even_without_morinu() {
    let mut sim = castle();
    assert!(!lets_through(&sim), "the bars stand");
    beat_him(&mut sim);
    let opened = (0..10 * 60).position(|_| {
        steps(&mut sim, 1);
        lets_through(&sim)
    });
    assert!(opened.is_some() && flag(&sim), "open after {opened:?} ticks");

    let save = sim.world().resource::<AmbitionGameSave>().data().clone();
    let options = crate::common::fixed_60hz_room_options(ROOM).with_save(save);
    let mut again = Platformer2dSimHarness::new_with_options(options).unwrap();
    let mut bosses = again.world_mut().query::<(&BossConfig, &BodyHealth, &BossEncounter)>();
    for _ in 0..360 {
        steps(&mut again, 1);
        let (_, health, encounter) = bosses.iter(again.world())
            .find(|(config, ..)| config.behavior.id == WOLFENSTEIN_ID).expect("the body in the restored room");
        assert!(!health.alive());
        assert_eq!(encounter.stage, Default::default(), "the death scene started on a return visit");
    }
}

/// The game is left in the two seconds after the death, and the save loaded.
#[test]
fn a_save_from_just_after_the_death_still_opens_the_door() {
    let mut sim = castle();
    beat_him(&mut sim);
    steps(&mut sim, 60);
    assert!(!flag(&sim), "the scene is not at its end yet");
    let save = sim.world().resource::<AmbitionGameSave>().clone();
    let mut again = castle();
    again.world_mut().insert_resource(save);
    let opened = (0..12 * 60).any(|_| {
        steps(&mut again, 1);
        lets_through(&again)
    });
    assert!(opened, "the scene plays on the next visit");
}
