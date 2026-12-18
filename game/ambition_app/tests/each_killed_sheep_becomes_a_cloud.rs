//! Hobford's sheep are cloud sheep (Jon, 2026-11-20): each one killed rises
//! as a cloud (`rhai/cloud_sheep.rhai`). Jon, 2026-12-14: "Causing a 3rd one
//! just makes it disappear": the script asked for every cloud under one
//! request number, and the room's action log refused each one after the
//! first as stale. Every sheep of the high meadow's flock (the fell's until
//! the valley layout of 2026-12-17) killed in turn is a cloud.

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use bevy::prelude::*;

fn wearers(sim: &mut Platformer2dSimHarness, id: &str) -> Vec<Entity> {
    let world = sim.world_mut();
    world.query::<(Entity, &CharacterForm)>().iter(world).filter(|(_, worn)| worn.id() == id).map(|(e, _)| e).collect()
}

#[test]
fn every_sheep_killed_in_turn_is_a_cloud() {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_high_meadow")).expect("the high meadow builds");
    sim.step_n(base(), 30);
    let flock = wearers(&mut sim, "npc_fell_sheep");
    assert!(flock.len() >= 3, "the high meadow has its flock: {}", flock.len());
    for (n, sheep) in flock.into_iter().enumerate() {
        sim.world_mut().get_mut::<BodyHealth>(sheep).expect("a sheep has health").health.current = 0;
        // The death row, the cloud's making and its reply.
        sim.step_n(base(), 90);
        let clouds = wearers(&mut sim, "npc_sheep_cloud").len();
        assert_eq!(clouds, n + 1, "{} sheep killed, {clouds} clouds in the sky", n + 1);
    }
}
