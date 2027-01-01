//! The Risen Conscript is taken by the ground after a death and digs himself
//! out where he fell, each time (`ambition_platformer2d_actor::body::digs_out`).

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::combat::components::{DeathBeat, FeatureId};
use ambition_platformer2d::combat::loot::DefeatSpoils;
use ambition_platformer2d::combat::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_platformer2d::engine_core::{Aabb, BodyKinematics, Vec2};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::ecs::message::{MessageCursor, Messages};
use bevy::prelude::Entity;

/// A conscript named `id`, on the floor well away from the player.
fn with_a_conscript(id: &str) -> (Platformer2dSimHarness, Entity) {
    let mut sim = crate::common::fixed_60hz_room_sim("central_hub_complex");
    sim.step(AgentAction::default());
    let at = { let world = sim.world_mut(); let mut q = world.query_filtered::<&BodyKinematics, PrimaryPlayerOnly>(); q.single(world).unwrap().pos };
    sim.spawn_enemy_character_at(id, "Risen Conscript", (at.x + 120.0, at.y - 10.0), (14.0, 40.0), CharacterBrain::Passive, "npc_evil_zombie");
    sim.step_n(AgentAction::default(), 60);
    let world = sim.world_mut();
    let body = { let mut q = world.query::<(Entity, &FeatureId)>(); q.iter(world).find(|(_, who)| who.as_str() == id).expect("he spawned").0 };
    (sim, body)
}

/// Kill him. Returns whether the kill left spoils.
fn kill(sim: &mut Platformer2dSimHarness, body: Entity) -> bool {
    let world = sim.world_mut();
    let player = { let mut q = world.query_filtered::<Entity, PrimaryPlayerOnly>(); q.single(world).unwrap() };
    let at = world.get::<BodyKinematics>(body).unwrap().pos;
    let damage = world.get::<BodyHealth>(body).unwrap().current();
    let mut spoils: MessageCursor<DefeatSpoils> = world.resource::<Messages<DefeatSpoils>>().get_cursor_current();
    world.write_message(HitEvent {
        origin: None, properties: Default::default(), contact: None, volume: Aabb::new(at, Vec2::splat(16.0)).into(), pieces: Vec::new(),
        damage, source: HitSource::Melee, attacker: Some(player), room: None, target: HitTarget::Body(body), mode: HitMode::Knockback,
        knockback: None, status: None, ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
    });
    sim.step(AgentAction::default());
    let world = sim.world();
    assert!(!world.get::<BodyHealth>(body).unwrap().alive(), "the blow did not kill him");
    let paid = spoils.read(world.resource::<Messages<DefeatSpoils>>()).any(|left| left.body == body && left.economy.is_some());
    paid
}

/// Step until he is alive again. The seconds it took, or `None` in 20 s.
fn rises(sim: &mut Platformer2dSimHarness, body: Entity) -> Option<f32> {
    (1..=1200).find(|_| {
        sim.step(AgentAction::default());
        sim.world().get::<BodyHealth>(body).unwrap().alive()
    }).map(|ticks| ticks as f32 / 60.0)
}

#[test]
fn he_digs_himself_out_where_he_fell_each_time_and_pays_once() {
    let (mut sim, body) = with_a_conscript("conscript");
    let full = sim.world().get::<BodyHealth>(body).unwrap().current();
    for life in 0..3 {
        // Away from where he was built, so a return to the spawn is seen.
        sim.world_mut().get_mut::<BodyKinematics>(body).unwrap().pos.x += 24.0;
        sim.step_n(AgentAction::default(), 10);
        assert_eq!(kill(&mut sim, body), life == 0, "life {life}: only the first kill pays");
        sim.step_n(AgentAction::default(), 120);
        let fell = sim.world().get::<BodyKinematics>(body).unwrap().pos;
        let after = rises(&mut sim, body).unwrap_or_else(|| panic!("life {life}: he stayed down: {:?}", sim.world().get::<DeathBeat>(body)));
        assert!((7.0..12.0).contains(&(after + 2.0)), "life {life}: he rose {after} s after two seconds");
        let world = sim.world();
        assert!(world.get::<BodyKinematics>(body).unwrap().pos.distance(fell) < 1.0, "life {life}: he rose away from where he fell");
        assert_eq!(world.get::<BodyHealth>(body).unwrap().current(), full);
        sim.step_n(AgentAction::default(), 30);
    }
}

#[test]
fn a_conscript_of_an_encounter_stays_dead() {
    let (mut sim, body) = with_a_conscript("encounter:cellar:0");
    kill(&mut sim, body);
    assert_eq!(rises(&mut sim, body), None);
}
