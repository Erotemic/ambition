//! The Shock Trooper's riot shield, played headlessly against the real player
//! (`ambition_combat::guard`; Jon, 2026-10-19). A strike into the shield from
//! the front is turned aside: it does him no harm, the player is thrown back
//! and locked out, and he answers with a shove of the shield. A strike down
//! on him from over the top of the shield gets through.

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::characters::actor::{BodyCombat, BodyHealth};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::combat::guard::{GuardState, GuardVolumes};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;

const WARDEN: &str = "shield_test_warden";

/// The sandbox, with a hostile Shock Trooper to the player's right, settled
/// and facing the player.
fn a_warden_beside_you() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz())).expect("the sandbox builds");
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let (p, ..) = player(&mut sim);
    sim.spawn_enemy_character_at(
        WARDEN,
        "Shock Trooper",
        (p.pos.x + 160.0, p.pos.y - 10.0),
        (16.0, 32.0),
        CharacterBrain::Passive,
        "npc_shock_warden",
    );
    for _ in 0..40 {
        sim.step(AgentAction::default());
    }
    sim
}

#[derive(Debug)]
struct Warden {
    guards: Vec<ae::Aabb>,
    state: GuardState,
}

fn warden(sim: &mut Platformer2dSimHarness) -> Warden {
    let world = sim.world_mut();
    let mut q = world.query::<(
        Entity,
        &FeatureId,
        Option<&GuardVolumes>,
        Option<&GuardState>,
    )>();
    let (_, _, guards, state) =
        q.iter(world).find(|(_, id, ..)| id.as_str() == WARDEN).expect("the warden was built");
    Warden {
        guards: guards.map_or_else(Vec::new, |guards| guards.pieces.iter().map(|piece| piece.world_volume().unwrap().bounds()).collect()),
        state: state.copied().unwrap_or_default(),
    }
}

fn player(sim: &mut Platformer2dSimHarness) -> (ae::BodyKinematics, i32, f32) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<(&ae::BodyKinematics, &BodyHealth, &BodyCombat), PrimaryPlayerOnly>();
    let (kin, health, combat) = q.iter(world).next().expect("the player");
    (kin.clone(), health.current(), combat.recoil_lock_timer)
}

fn wear(sim: &mut Platformer2dSimHarness, character: &str) {
    let world = sim.world_mut();
    let mut q = world.query::<(&FeatureId, &mut ambition_platformer2d::characters::actor::CharacterForm)>();
    let (_, mut worn) = q.iter_mut(world).find(|(id, _)| id.as_str() == WARDEN).expect("the warden was built");
    *worn = ambition_platformer2d::characters::actor::CharacterForm::new(character);
}

/// A BROKEN GUARD IS THE BODY'S, ACROSS A CHANGE OF FORM (review, integration
/// check, 2026-10-19; Q159: a change of form is the same body). His guard is
/// broken; he becomes a form with no guards and back while the stagger runs:
/// his shield stays down until the stagger is over, and then comes up. The
/// guard state is the same component throughout, and a form with no guards
/// places none. Control: before the break his shield is placed.
#[test]
fn a_broken_guard_stays_broken_across_a_change_of_form() {
    let mut sim = a_warden_beside_you();
    let w = warden(&mut sim);
    assert!(!w.guards.is_empty(), "premise: his shield is placed: {w:?}");
    // Premise, unbroken: the form with no guards places none, and his own
    // form places his shield again.
    wear(&mut sim, "npc_kernel_guide");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    assert!(warden(&mut sim).guards.is_empty(), "premise: the guide's form places no guard");
    wear(&mut sim, "npc_shock_warden");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    assert!(!warden(&mut sim).guards.is_empty(), "premise: back in his form, his shield is placed");
    {
        let world = sim.world_mut();
        let mut q = world.query::<(&FeatureId, &mut GuardState)>();
        let (_, mut state) = q.iter_mut(world).find(|(id, _)| id.as_str() == WARDEN).expect("his guard state");
        state.broken_s = 1.0;
        state.deflects = 7;
    }
    sim.step(AgentAction::default());
    assert!(warden(&mut sim).guards.is_empty(), "premise: a broken guard is not placed");

    wear(&mut sim, "npc_kernel_guide");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let w = warden(&mut sim);
    assert!(w.guards.is_empty(), "a form with no guards placed a guard: {w:?}");
    assert!(w.state.broken() && w.state.deflects == 7, "the change of form reset the guard state: {w:?}");

    wear(&mut sim, "npc_shock_warden");
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let w = warden(&mut sim);
    assert!(w.state.broken() && w.guards.is_empty(), "back in his form, the stagger is not over and his shield came up: {w:?}");

    for _ in 0..60 {
        sim.step(AgentAction::default());
    }
    let w = warden(&mut sim);
    assert!(!w.state.broken() && !w.guards.is_empty(), "the stagger is over and his shield did not come up: {w:?}");
    assert_eq!(w.state.deflects, 7, "the count of deflects is the body's: {w:?}");
}

