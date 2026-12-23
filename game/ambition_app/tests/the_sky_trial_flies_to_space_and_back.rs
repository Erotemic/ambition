//! The sky trial, flown with a player's own controls
//! (`docs/planning/engine/continuous-space-travel-spike.md`, the first
//! slice): take off from the road, climb until the ground is a round planet,
//! go part of the way round it and come down on another part of the road,
//! with no room crossed. The same trip under a rewinding session ends in the
//! same place.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AmbitionSim as _, Platformer2dSimHarness, TimestepMode};
use ambition_content::sky_trial::{height, Bend, GROUND_Y, RADIUS, RING, WESTERN};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_sim_harness::AgentAction;
use bevy::prelude::Entity;

use crate::common::base;

/// Where the body was on each tick: its place along the room and its height
/// above the ground.
fn fly(rewinding: bool) -> Vec<(f32, f32)> {
    let mut options = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(WESTERN);
    if rewinding {
        options = options.with_sync_test_rollback_settings(4, 10);
    }
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the sky trial");
    let world = sim.world_mut();
    let body = world
        .query_filtered::<Entity, PrimaryPlayerOnly>()
        .iter(world)
        .next()
        .expect("the session has a primary body");
    let mut path = Vec::new();
    let mut step = |sim: &mut Platformer2dSimHarness, action: AgentAction| {
        let seen = sim.try_step(action).unwrap_or_else(|refusal| panic!("rewinding {rewinding}: {refusal}"));
        assert_eq!(seen.active_room, WESTERN, "the trip left its room");
        let pos = sim.world().get::<ae::BodyKinematics>(body).expect("the body lives").pos;
        path.push((pos.x, GROUND_Y - pos.y));
        (pos.x, GROUND_Y - pos.y)
    };
    for _ in 0..30 {
        step(&mut sim, base());
    }
    step(&mut sim, AgentAction { fly_toggle: true, ..base() });
    let held = |move_x: f32, move_y: f32| AgentAction { move_x, move_y, ..base() };
    let start = step(&mut sim, base());
    // The agent's stick has down positive, as the world has.
    let mut ticks = 0;
    while step(&mut sim, held(0.0, -1.0)).1 < height::BEND[1] + 200.0 {
        ticks += 1;
        assert!(ticks < 900, "the climb does not reach space");
    }
    while step(&mut sim, held(1.0, 0.0)).0 < start.0 + RING * 0.4 {
        ticks += 1;
        assert!(ticks < 1800, "the body does not go round");
    }
    for _ in 0..420 {
        step(&mut sim, held(0.0, 1.0));
    }
    path
}

#[test]
fn a_flight_leaves_the_road_goes_round_the_planet_and_lands_elsewhere() {
    let path = fly(false);
    let top = path.iter().map(|(_, up)| *up).fold(0.0, f32::max);
    let bend = Bend::at(path[0].0, top);
    assert!((bend.curvature * RADIUS - 1.0).abs() < 1.0e-4, "the ground is not a full circle from {top}");
    let (start, end) = (path[0], path[path.len() - 1]);
    assert!(end.0 - start.0 > RING * 0.35, "it lands where it began: {start:?} {end:?}");
    // On the ground or on a coach's roof: the road is anywhere under the sky.
    assert!(end.1 < 900.0, "it did not come down: {end:?}");
    let resting = path[path.len() - 10..].iter().all(|at| (at.1 - end.1).abs() < 1.0);
    assert!(resting, "it is not at rest: {:?}", &path[path.len() - 10..]);
    // No step of the trip is more than the flight's own speed: no crossing.
    for pair in path.windows(2) {
        let step = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        assert!(step < 40.0, "the body jumps {step} px: {pair:?}");
    }
}

#[test]
fn the_same_flight_under_rewinds_is_the_same_flight() {
    assert_eq!(fly(true), fly(false));
}
