#![cfg(feature = "rl_sim")]
//! The road west of Slatepine is walked with the base kit: up the rope to the
//! High Heath, along the Roost, down to the ferry, through Sedgemoot and the
//! weir to the drake, and home by the grate that opens from the far side.

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::engine_core as ae;
use bevy::prelude::{Entity, World};

use super::the_fantasy_country::use_at;
use crate::common::walk::{fight, the_base_kit, walk_through, Pad};
use crate::common::{base, fixed_60hz_room_sim};

fn drakes(world: &World, body: Entity) -> bool {
    world.get::<CharacterForm>(body).is_some_and(|form| !form.id().starts_with("npc_") && form.id() != "robot")
}

#[test]
#[ignore = "dev check: run when you change the road from Slatepine to the Weir Hold"]
fn the_western_road_is_walked_and_the_drake_is_beaten() {
    let mut sim = fixed_60hz_room_sim("fantasy_slatepine");
    sim.step_n(base(), 20);
    let mut pad = Pad::new(&mut sim);
    the_base_kit(&mut pad);
    // The walk is about the ground. The fights on the road are for a player.
    let player = crate::common::walk::the_player(crate::common::walk::Walker::world_mut(&mut pad));
    crate::common::walk::Walker::world_mut(&mut pad).get_mut::<BodyHealth>(player).unwrap()
        .health.invulnerable.set(ambition_platformer2d::characters::actor::Invulnerability::SCRIPTED, true);
    for room in ["fantasy_high_heath", "fantasy_roost", "fantasy_reed_ferry", "fantasy_sedgemoot", "sedgemoot_longhouse", "fantasy_sedgemoot", "fantasy_drowned_weir", "fantasy_weir_hold"] {
        let frames = walk_through(&mut pad, room).unwrap_or_else(|why| panic!("to {room}: {why}"));
        eprintln!("{room} after {frames} frames");
    }
    crate::common::walk::walk_to(&mut pad, ae::Vec2::new(300.0, 390.0)).unwrap();
    fight(&mut pad, drakes, |world| world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data().encounter("fantasy_weir_drake") == ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared,
        ae::Vec2::new(600.0, 390.0), 60 * 120).unwrap_or_else(|why| panic!("the drake: {why}"));
    for _ in 0..240 { crate::common::walk::Walker::step(&mut pad, Default::default()); }
    use_at(&mut pad, 1210.0, 416.0);
    for _ in 0..60 { crate::common::walk::Walker::step(&mut pad, Default::default()); }
    walk_through(&mut pad, "fantasy_reed_undercroft").unwrap_or_else(|why| panic!("the grate: {why}"));
    walk_through(&mut pad, "fantasy_weir_hold").unwrap_or_else(|why| panic!("back by the grate: {why}"));
}
