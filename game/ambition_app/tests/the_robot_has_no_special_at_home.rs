//! In Ambition the robot has no special move. The bubble shield is the special
//! of its Smash facet, and Special is a word of Smash alone, so a Special
//! press that still arrives (a recording, an agent) raises no guard and starts
//! no move here.

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::engine_core::body_clusters::BodyShieldState;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

fn primary_player(world: &mut World) -> Entity {
    let mut q = world.query_filtered::<Entity, PrimaryPlayerOnly>();
    q.single(world)
        .expect("the sandbox spawns a primary player")
}

fn shield_active(sim: &mut Platformer2dSimHarness, player: Entity) -> bool {
    sim.world_mut()
        .get::<BodyShieldState>(player)
        .copied()
        .expect("the player body carries a shield cluster")
        .active
}

#[test]
fn a_special_press_starts_nothing_at_home() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    sim.step(AgentAction::default());
    let player = primary_player(sim.world_mut());
    for tick in 0..4 {
        sim.step(AgentAction { special: tick == 0, ..AgentAction::default() });
        assert!(!shield_active(&mut sim, player), "a Special press raised a guard");
        assert!(sim.world_mut().get::<MovePlayback>(player).is_none(), "a Special press started a move");
    }

    // The same road does carry an Attack, so the silence above is the kit's.
    sim.step(AgentAction { attack: true, ..AgentAction::default() });
    assert!(sim.world_mut().get::<MovePlayback>(player).is_some(), "an Attack press started no move");
}
