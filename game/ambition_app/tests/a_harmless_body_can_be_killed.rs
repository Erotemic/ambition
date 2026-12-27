//! A body with nothing to fight with takes its strikes as a bystander, and then
//! can be hurt and killed. It never turns hostile (Jon, 2026-12-26: "I can't
//! seem to kill" a Dune Strandbeest).

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyCombat, BodyHealth};
use ambition_platformer2d::combat::components::{ActorAggression, ActorDisposition, FeatureId};
use ambition_platformer2d::combat::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_platformer2d::engine_core::{Aabb, BodyKinematics, Vec2};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::mount::{Mountable, RidingOn};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

fn player(world: &mut World) -> (Entity, Vec2) {
    let mut bodies = world.query_filtered::<(Entity, &BodyKinematics), PrimaryPlayerOnly>();
    let (body, kin) = bodies.single(world).expect("one player");
    (body, kin.pos)
}

/// A strandbeest that stands beside the player, as a placed resident does:
/// peaceful, with the patience of a resident.
fn beside_a_strandbeest() -> (Platformer2dSimHarness, Entity) {
    let mut sim = crate::common::fixed_60hz_room_sim("central_hub_complex");
    sim.step(AgentAction::default());
    let (_, at) = player(sim.world_mut());
    sim.spawn_enemy_character_at("beest", "Dune Strandbeest", (at.x + 60.0, at.y - 40.0), (80.0, 88.0),
        CharacterBrain::Custom("stand_still".into()), "strandbeest_dune");
    let world = sim.world_mut();
    let beest = { let mut q = world.query::<(Entity, &FeatureId)>(); q.iter(world).find(|(_, id)| id.as_str() == "beest").expect("it spawned").0 };
    world.entity_mut(beest).insert((ActorDisposition::Peaceful, ActorAggression::retaliates_when_hit(3)));
    sim.step_n(AgentAction::default(), 40);
    (sim, beest)
}

/// One blow from the player, after the last one's window has passed.
fn strike(sim: &mut Platformer2dSimHarness, beest: Entity, damage: i32) {
    for _ in 0..120 {
        if sim.world().get::<BodyCombat>(beest).unwrap().vulnerable() {
            break;
        }
        sim.step(AgentAction::default());
    }
    let (player, _) = player(sim.world_mut());
    let at = sim.world().get::<BodyKinematics>(beest).unwrap().pos;
    sim.world_mut().write_message(HitEvent {
        origin: None, properties: Default::default(), contact: None, volume: Aabb::new(at, Vec2::splat(16.0)).into(), pieces: Vec::new(),
        damage, source: HitSource::Melee, attacker: Some(player), room: None, target: HitTarget::Body(beest), mode: HitMode::Knockback,
        knockback: None, status: None, ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
    });
    sim.step_n(AgentAction::default(), 2);
}

fn health(sim: &Platformer2dSimHarness, beest: Entity) -> BodyHealth {
    sim.world().get::<BodyHealth>(beest).unwrap().clone()
}

fn kill(sim: &mut Platformer2dSimHarness, beest: Entity) {
    let full = health(sim, beest).current();
    for blow in 1..=3 {
        strike(sim, beest, 1);
        assert_eq!(health(sim, beest).current(), full, "blow {blow} hurt a bystander");
    }
    for _ in 0..full {
        assert!(health(sim, beest).alive());
        strike(sim, beest, 1);
        assert!(sim.world().get::<ActorDisposition>(beest).unwrap().is_peaceful(), "it turned hostile");
    }
    assert!(!health(sim, beest).alive(), "{full} blows past its patience did not kill it");
}

#[test]
fn a_strandbeest_is_killed_and_stays_peaceful_and_dead() {
    let (mut sim, beest) = beside_a_strandbeest();
    kill(&mut sim, beest);
    sim.step_n(AgentAction::default(), 300);
    assert!(!health(&sim, beest).alive(), "it came back to life");
}

#[test]
fn a_rider_of_a_killed_strandbeest_gets_off_unhurt() {
    let (mut sim, beest) = beside_a_strandbeest();
    let there = sim.world().get::<BodyKinematics>(beest).unwrap().pos;
    assert!(sim.world().get::<Mountable>(beest).is_some());
    sim.teleport_player((there.x - 40.0, there.y));
    sim.step_n(AgentAction::default(), 20);
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    sim.step_n(AgentAction::default(), 3);
    let (rider, _) = player(sim.world_mut());
    assert_eq!(sim.world().get::<RidingOn>(rider).map(|riding| riding.mount), Some(beest));
    let before = health(&sim, rider).current();
    kill(&mut sim, beest);
    sim.step_n(AgentAction::default(), 30);
    assert!(sim.world().get::<RidingOn>(rider).is_none(), "the rider sits on a dead mount");
    assert_eq!(health(&sim, rider).current(), before);
}
