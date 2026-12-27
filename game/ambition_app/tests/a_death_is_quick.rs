//! How long a killed body takes to fall, to finish its death row and to lie still.

#![cfg(feature = "rl_sim")]

use ambition_app::AgentAction;
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::combat::components::{DeathBeat, FeatureId};
use ambition_platformer2d::combat::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_platformer2d::engine_core::hit_response::{HitKnockback, HitKnockbackMagnitude, HitReaction};
use ambition_platformer2d::engine_core::{Aabb, BodyGroundState, BodyKinematics, Vec2};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;

struct Death { landed: f32, still: f32, row: f32, rise: f32, fall_top: f32, frozen: u32 }

fn kill(character: &str, height: f32) -> Death {
    let mut sim = crate::common::fixed_60hz_room_sim("central_hub_complex");
    sim.step(AgentAction::default());
    let world = sim.world_mut();
    let (player, at) = { let mut q = world.query_filtered::<(Entity, &BodyKinematics), PrimaryPlayerOnly>(); let (e, k) = q.single(world).unwrap(); (e, k.pos) };
    sim.spawn_enemy_character_at("victim", "Victim", (at.x + 120.0, at.y - height), (16.0, 24.0), CharacterBrain::Passive, character);
    for _ in 0..if height > 0.0 { 2 } else { 60 } { sim.step(AgentAction::default()); }
    let world = sim.world_mut();
    let victim = { let mut q = world.query::<(Entity, &FeatureId)>(); q.iter(world).find(|(_, id)| id.as_str() == "victim").expect("it spawned").0 };
    let from = world.get::<BodyKinematics>(victim).unwrap().pos;
    let left = world.get::<BodyHealth>(victim).unwrap().current();
    world.write_message(HitEvent {
        origin: None, properties: Default::default(), contact: None, volume: Aabb::new(from, Vec2::splat(16.0)).into(), pieces: Vec::new(),
        damage: left, source: HitSource::Melee, attacker: Some(player), room: None, target: HitTarget::Body(victim), mode: HitMode::Knockback,
        knockback: Some(HitKnockback { reaction: HitReaction::Strike, dir: 1.0, magnitude: HitKnockbackMagnitude::FeelScale(1.0),
            source_pos: from - Vec2::new(40.0, 0.0), impact_pos: from, launch_dir: None, follow: None, guard: Default::default() }),
        status: None, ignored_targets: Vec::new(), strike_sfx: None, attacker_move_instance: None,
    });
    let (mut landed, mut still, mut frozen, mut top, mut fall_top) = (None, None, 0, 0.0f32, 0.0f32);
    let (mut last, mut dead_at) = (from, None);
    for tick in 0..600u32 {
        sim.step(AgentAction::default());
        let world = sim.world();
        if world.get::<BodyHealth>(victim).unwrap().alive() { continue; }
        let since = tick - *dead_at.get_or_insert(tick);
        let (kin, ground) = (world.get::<BodyKinematics>(victim).unwrap(), world.get::<BodyGroundState>(victim).unwrap());
        if kin.pos == last && landed.is_none() && since < 20 { frozen += 1; }
        top = top.max(from.y - kin.pos.y);
        fall_top = fall_top.max(kin.vel.y);
        if ground.on_ground && since > 8 { landed.get_or_insert(since); }
        if ground.on_ground && since > 8 && kin.pos.distance(last) < 0.05 { still.get_or_insert(since); }
        last = kin.pos;
    }
    let row = sim.world().get::<DeathBeat>(victim).unwrap().row_s;
    let s = |t: Option<u32>| t.map_or(f32::NAN, |t| t as f32 / 60.0);
    Death { landed: s(landed), still: s(still), row, rise: top, fall_top, frozen }
}

/// A flyer killed in the air, a small body and one whose drawn death is long
/// (the loan shark's row takes 1.71 s on its sheet) are down in under a second
/// (Jon, 2026-12-26: "the way things die and fall down is very slow").
#[test]
fn a_killed_body_is_down_in_under_a_second() {
    for (who, height) in [("crow", 160.0), ("goblin", 0.0), ("loan_shark", 0.0)] {
        let d = kill(who, height);
        eprintln!("DEATH {who:15} frozen {:2} ticks, rises {:5.1} px, lands {:.2} s, still {:.2} s, row {:.2} s, fastest fall {:.0}", d.frozen, d.rise, d.landed, d.still, d.row, d.fall_top);
        assert!(d.landed < 0.9, "{who} landed after {} s", d.landed);
        assert!(d.row <= 0.8 + 1e-4, "{who}: its death row takes {} s", d.row);
    }
}
