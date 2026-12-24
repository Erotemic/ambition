//! A hard launch floors the fighters whose catalog rows state `tumbles`:
//! they lie down and get up again. The people here are a gate guard (whose
//! sheet has floor rows) and an outlaw (who lies down with the end of its
//! death row).

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::events::{HitEvent, HitKnockback, HitKnockbackMagnitude, HitMode, HitSource, HitTarget};
use ambition_platformer2d::engine_core::{Aabb, BodyKinematics, BodyMotionFacts, Vec2};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;

#[test]
fn a_hard_launch_floors_a_guard_and_an_outlaw() {
    for character in ["npc_authority_patrol", "one_armed_bandit"] {
        let mut sim = fixed_60hz_room_sim("gate_guard_practice");
        sim.step_n(base(), 20);
        if character == "one_armed_bandit" {
            sim.spawn_enemy_character_at(
                "outlaw", "Outlaw", (700.0, 500.0), (48.0, 70.0),
                ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("combatant".to_string()),
                character,
            );
            sim.step_n(base(), 60);
        }
        let world = sim.world_mut();
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
        let mut forms = world.query::<(Entity, &CharacterForm)>();
        let body = forms.iter(world).find(|(_, form)| form.id() == character).map(|(body, _)| body).unwrap();
        let at = world.get::<BodyKinematics>(body).unwrap().pos;
        world.write_message(HitEvent {
            origin: None,
            properties: Default::default(),
            contact: None,
            volume: Aabb::new(at, Vec2::splat(16.0)).into(),
            pieces: Vec::new(),
            damage: 1,
            source: HitSource::Melee,
            attacker: Some(player),
            room: None,
            target: HitTarget::Body(body),
            mode: HitMode::Knockback,
            knockback: Some(HitKnockback {
                reaction: ambition_platformer2d::engine_core::hit_response::HitReaction::Strike,
                dir: 1.0,
                magnitude: HitKnockbackMagnitude::FeelScale(3.0),
                source_pos: at - Vec2::new(40.0, 0.0),
                impact_pos: at,
                launch_dir: None,
                follow: None,
                guard: Default::default(),
            }),
            status: None,
            ignored_targets: Vec::new(),
            strike_sfx: None,
            attacker_move_instance: None,
        });
        let (mut lay, mut up) = (0, false);
        for _ in 0..60 * 6 {
            sim.step(base());
            let facts = sim.world().get::<BodyMotionFacts>(body).unwrap();
            lay += u32::from(facts.knocked_down);
            up |= lay > 0 && !facts.knocked_down && facts.getup.is_none();
        }
        assert!(sim.world().get::<BodyHealth>(body).unwrap().alive(), "one hit does not beat it");
        assert!(lay > 0, "`{character}` lies on the floor");
        assert!(up, "`{character}` gets up");
    }
}
