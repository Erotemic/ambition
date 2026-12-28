//! A wall only a bomb breaks (`BreakableSpec::blast_only`; story: bombs open
//! cracked walls that swords cannot): the clam divers' store in the gorge's
//! west bank (`DIVERS_STORE` in the intro generator). A blade's blows leave
//! the wall standing; a thrown bomb's blast breaks it.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::combat::components::FeatureId;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::Entity;

const WALL: &str = "gorge_divers_wall";
const SHELF: f32 = 1056.0;

fn wall_standing(sim: &mut Platformer2dSimHarness) -> bool {
    let world = sim.world_mut();
    let mut walls = world.query::<(&FeatureId, &BreakableFeature)>();
    let (_, wall) = walls.iter(world).find(|(id, _)| id.as_str() == WALL).expect("the gorge authors the wall");
    !wall.broken()
}

fn equip_a_bomb(sim: &mut Platformer2dSimHarness) {
    sim.world_mut()
        .run_system_once(
            |mut commands: bevy::prelude::Commands,
             items: ambition_platformer2d::items::ItemCatalogRead,
             mut bodies: bevy::prelude::Query<
                (Entity, ambition_platformer2d::combat::hand::RepertoireQuery),
                ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
            >| {
                let (player, mut repertoire) = bodies.single_mut().expect("one primary body");
                let spec = ambition_platformer2d::held_items::held_spec_for_item(items.get(), ambition_platformer2d::characters::held_items::test_held_items(), ambition_platformer2d::items::test_item("bomb"))
                    .expect("the bomb is a held item");
                ambition_platformer2d::held_items::empty_hand(&mut commands, player, &mut repertoire);
                ambition_platformer2d::held_items::equip_held_spec(&mut commands, player, &mut repertoire, ambition_platformer2d::combat::held_items::HeldItem::stored(spec));
            },
        )
        .expect("the equip verb runs");
    sim.step(base());
}

#[test]
fn a_sword_leaves_the_divers_wall_standing_and_a_bomb_breaks_it() {
    let mut sim = fixed_60hz_room_sim("intro_fell");
    sim.step_n(base(), 30);
    let half = sim.observation().player_size.1 / 2.0;
    sim.teleport_player((330.0, SHELF - half));
    sim.step_n(AgentAction { move_x: -1.0, ..base() }, 4);
    for _ in 0..6 {
        sim.step(AgentAction { attack: true, ..base() });
        sim.step_n(base(), 20);
    }
    assert!(wall_standing(&mut sim), "a blade's blows broke the wall only a bomb breaks");

    equip_a_bomb(&mut sim);
    sim.teleport_player((360.0, SHELF - half));
    sim.step_n(AgentAction { move_x: -1.0, ..base() }, 2);
    sim.step(AgentAction { attack: true, move_x: -1.0, ..base() });
    let mut broke = false;
    for _ in 0..300 {
        sim.step(base());
        if !wall_standing(&mut sim) {
            broke = true;
            break;
        }
    }
    assert!(broke, "a thrown bomb's blast did not break the wall");
}

/// The control: the same blows on the same wall, not blast-only, break it,
/// so the blows above do reach it.
#[test]
fn the_same_blows_break_the_wall_when_it_is_not_blast_only() {
    let mut sim = fixed_60hz_room_sim("intro_fell");
    sim.step_n(base(), 30);
    {
        let world = sim.world_mut();
        let mut walls = world.query::<(&FeatureId, &mut BreakableFeature)>();
        let (_, mut wall) = walls.iter_mut(world).find(|(id, _)| id.as_str() == WALL).expect("the wall");
        *wall = wall.clone().with_blast_only(false);
    }
    let half = sim.observation().player_size.1 / 2.0;
    sim.teleport_player((330.0, SHELF - half));
    sim.step_n(AgentAction { move_x: -1.0, ..base() }, 4);
    for _ in 0..6 {
        sim.step(AgentAction { attack: true, ..base() });
        sim.step_n(base(), 20);
    }
    assert!(!wall_standing(&mut sim), "control: the blows did not reach the wall");
}
