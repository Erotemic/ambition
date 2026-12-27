//! A conversation holds its members and nothing else. An enemy that can reach
//! a talker attacks, the hit ends the talk, and the player has control again
//! (Jon, 2026-12-26). The two-player case is
//! `two_players_two_live_rooms::a_conversation_in_one_room_does_not_stop_the_other_players_room`.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::conversation::ActiveConversation;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

use crate::two_players_two_live_rooms::alice_talks_to_the_dog;

fn player(world: &mut World) -> (Entity, Vec2, i32) {
    let mut bodies = world.query_filtered::<(Entity, &BodyKinematics, &BodyHealth), PrimaryPlayerOnly>();
    let (body, kin, health) = bodies.single(world).expect("one player");
    (body, kin.pos, health.current())
}

fn talking(sim: &Platformer2dSimHarness) -> bool {
    sim.world().resource::<ActiveConversation>().is_live()
}

#[test]
fn an_enemy_hits_a_player_who_talks_and_the_talk_ends() {
    let mut sim = crate::common::fixed_60hz_room_sim("central_hub_complex");
    sim.step(AgentAction::default());
    assert!(alice_talks_to_the_dog(&mut sim), "premise: she talks to the dog");
    let (_, at, before) = player(sim.world_mut());
    sim.spawn_enemy_character_at("lender", "Lender", (at.x - 60.0, at.y - 20.0), (22.0, 42.0), CharacterBrain::Custom("melee_brute".into()), "loan_shark");
    for tick in 0..600 {
        sim.step(AgentAction::default());
        let (_, _, now) = player(sim.world_mut());
        if now < before {
            // The hit moves her, so the talk ends within a tick or two.
            for _ in 0..3 {
                sim.step(AgentAction::default());
            }
            assert!(!talking(&sim), "hit at {tick}, and the talk goes on");
            for _ in 0..60 {
                sim.step(AgentAction::default());
            }
            let from = player(sim.world_mut()).1.x;
            for _ in 0..20 {
                sim.step(AgentAction { move_x: -1.0, ..Default::default() });
            }
            assert!(player(sim.world_mut()).1.x < from - 10.0, "she cannot walk away");
            return;
        }
        assert!(talking(&sim), "the talk ended with no hit at {tick}");
    }
    panic!("the enemy did not touch her in ten seconds");
}
