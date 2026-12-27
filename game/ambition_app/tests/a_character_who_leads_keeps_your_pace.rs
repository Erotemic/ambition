//! A resident sent down the street of Hobford leads the player who goes the
//! same way (`body/lead.rs`): it keeps ahead of a run, and waits for a player
//! who stops. The numbers of the rule are its unit tests; this is the walk of a
//! real body through its brain, its advisor and its step.

use ambition_app::AgentAction;
use ambition_platformer2d::actors::body::lead::{LeadPhase, Leading};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;

use crate::common::scenario::Scenario;

const GUIDE: &str = "npc_hobford_gherkin";

/// The guide's x and phase, and the player's x.
fn places(scenario: &mut Scenario) -> (f32, Option<LeadPhase>, f32) {
    let world = scenario.sim.world_mut();
    let (guide, phase) = world
        .query::<(&CharacterForm, &ae::BodyKinematics, Option<&Leading>)>()
        .iter(world)
        .find(|(form, ..)| form.id() == GUIDE)
        .map(|(_, at, leading)| (at.pos.x, leading.map(|leading| leading.phase)))
        .expect("Gherkin is in the street");
    let player = world.query_filtered::<&ae::BodyKinematics, PrimaryPlayerOnly>().single(world).unwrap().pos.x;
    (guide, phase, player)
}

fn put_the_player_behind(scenario: &mut Scenario, by: f32) {
    let (guide, ..) = places(scenario);
    let world = scenario.sim.world_mut();
    let mut player = world.query_filtered::<&mut ae::BodyKinematics, PrimaryPlayerOnly>().single_mut(world).unwrap();
    player.pos.x = guide - by;
}

fn step(scenario: &mut Scenario, move_x: f32) -> (f32, Option<LeadPhase>, f32) {
    scenario.sim.step(AgentAction { move_x, ..AgentAction::default() });
    places(scenario)
}

#[test]
fn a_resident_you_run_after_stays_ahead_of_you() {
    let mut scenario = Scenario::in_room("intro_hobford");
    put_the_player_behind(&mut scenario, 220.0);
    scenario.run(&format!("actor.travel_to {GUIDE} intro_hobford hobford_mayor_commons goes_on_its_way -")).unwrap();
    let from = places(&mut scenario).0;
    let mut set_off = false;
    let mut leads = 0;
    let mut nearest = f32::MAX;
    let mut told = Vec::new();
    for tick in 0..420 {
        let (guide, phase, player) = places(&mut scenario);
        let runs = phase == Some(LeadPhase::Leads);
        // The guide sets off, and then the player runs after it without a stop.
        set_off |= (guide - from).abs() > 8.0;
        step(&mut scenario, if set_off { 1.0 } else { 0.0 });
        if tick % 20 == 0 {
            told.push((tick, (guide - player).round(), phase));
        }
        if runs && guide < 1300.0 {
            leads += 1;
            nearest = nearest.min(guide - player);
        }
    }
    assert!(leads > 90, "it does not lead: {told:?}");
    assert!(nearest > 0.0, "the player ran past it: {told:?}");
}

#[test]
fn a_guide_waits_for_the_player_who_stops_and_goes_on_with_them() {
    let mut scenario = Scenario::in_room("intro_hobford");
    put_the_player_behind(&mut scenario, 60.0);
    scenario.run(&format!("actor.lead {GUIDE} intro_hobford hobford_mayor_commons goes_on_its_way -")).unwrap();
    let mut last = (0.0, None, 0.0);
    for _ in 0..60 * 12 {
        last = step(&mut scenario, 0.0);
    }
    let (guide, phase, player) = last;
    assert_eq!(phase, Some(LeadPhase::Waits), "at {guide}, the player at {player}");
    assert!((280.0..360.0).contains(&(guide - player)), "{guide} and {player}");
    for _ in 0..60 * 8 {
        last = step(&mut scenario, 1.0);
        if last.0 > 1300.0 {
            return;
        }
    }
    panic!("it does not go on: {last:?}");
}
