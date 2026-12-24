//! A Western outing with a companion. Bob follows Scout along the Number 9
//! freight, over its cars, into the outlaw's fight on the sorting car's roof.
//! He helps, he does not hurt Scout, and he follows again after the fight.

#![cfg(feature = "rl_sim")]

use crate::common::{base, scenario::Scenario};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::components::ActorTarget;
use ambition_platformer2d::damage::wounds::WoundedBy;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;

const TAIL: &str = "frontier_freight_tail";
const CARS: &str = "frontier_freight_cars";
const OUTLAW: &str = "one_armed_bandit";

fn body_of(sim: &mut Platformer2dSimHarness, character: &str) -> Option<Entity> {
    let world = sim.world_mut();
    let mut forms = world.query::<(Entity, &CharacterForm)>();
    forms.iter(world).find(|(_, form)| form.id() == character).map(|(body, _)| body)
}

fn at(sim: &Platformer2dSimHarness, body: Entity) -> Vec2 {
    sim.world().get::<BodyKinematics>(body).map_or(Vec2::ZERO, |body| body.pos)
}

/// Go toward `x`, and jump at a step.
fn go(sim: &mut Platformer2dSimHarness, me: Entity, x: f32, last: &mut (f32, u32)) -> AgentAction {
    let here = at(sim, me).x;
    if (x - here).abs() < 12.0 {
        return base();
    }
    last.1 = if (here - last.0).abs() < 0.5 { last.1 + 1 } else { last.1.saturating_sub(1) };
    last.0 = here;
    let climb = last.1 > 4;
    AgentAction { move_x: (x - here).signum(), jump: climb && sim.observation().on_ground, jump_held: climb, ..base() }
}

#[test]
fn bob_follows_scout_over_the_cars_and_helps_with_the_outlaw() {
    let mut scene = Scenario::in_room(TAIL);
    scene.run(&format!("actor.stage_offscreen npc_bob {CARS} freight_cars_from_tail")).unwrap();
    // The end of the tail car: this is the way to the cars, not a climb.
    scene.sim.teleport_player((2300.0, 584.0));
    let mut last = (0.0, 0);
    for _ in 0..60 * 5 {
        if scene.sim.observation().active_room == CARS {
            break;
        }
        let me = {
            let world = scene.sim.world_mut();
            world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap()
        };
        let action = go(&mut scene.sim, me, 100_000.0, &mut last);
        scene.sim.step(action);
    }
    assert_eq!(scene.sim.observation().active_room, CARS, "Scout goes along the train: at {:?}", scene.sim.observation().player_pos);
    // Off the edge between the two rooms.
    scene.sim.teleport_player((160.0, 584.0));
    let bob = body_of(&mut scene.sim, "npc_bob").expect("Bob is on the train");
    scene.sim.world_mut().get_mut::<BodyKinematics>(bob).unwrap().pos = Vec2::new(80.0, 570.0);
    scene.sim.step_n(base(), 30);
    scene.run("actor.follow npc_bob player goes_on_its_way").unwrap();
    let mut sim = scene.sim;
    let me = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap()
    };
    let outlaw = body_of(&mut sim, OUTLAW).expect("an outlaw keeps the sorting car");
    let its_id = |sim: &Platformer2dSimHarness, body| sim.world().get::<SimId>(body).cloned().unwrap();
    let (scout_id, bob_id) = (its_id(&sim, me), its_id(&sim, bob));
    let whole = sim.world().get::<BodyHealth>(bob).unwrap().current();
    let (mut helped, mut down, mut climbing) = (false, false, false);
    let mut last = (0.0, 0);
    for tick in 0..60 * 60u32 {
        // Scout waits for Bob at the end of the ore car, jumps to the roof,
        // stands in the outlaw's range, and lets Bob work.
        let here = at(&sim, me).x;
        climbing |= here - at(&sim, bob).x < 120.0 && here > 1420.0;
        let mut action = go(&mut sim, me, if climbing { 1530.0 } else { 1440.0 }, &mut last);
        if climbing && here < 1500.0 {
            action.jump = sim.observation().on_ground;
            action.jump_held = true;
        }
        sim.step(action);
        let world = sim.world();
        let after = world.get::<ActorTarget>(bob).and_then(|target| target.entity) == Some(outlaw);
        helped |= world.get::<WoundedBy>(outlaw).is_some_and(|record| record.by(&bob_id));
        down = world.get::<BodyHealth>(outlaw).is_none_or(|health| !health.alive());
        if tick % 60 == 0 {
            eprintln!("FREIGHT {tick}: scout {:?} bob {:?} outlaw {:?} after {after} helped {helped} hp {:?}", at(&sim, me), at(&sim, bob), at(&sim, outlaw),
                [me, bob, outlaw].map(|body| world.get::<BodyHealth>(body).map(|health| health.current())));
        }
        if down {
            break;
        }
    }
    assert!(helped, "Bob hits the outlaw who fights Scout");
    assert!(down, "the two of them win");
    let hurt = |body, by: &SimId| sim.world().get::<WoundedBy>(body).is_some_and(|record| record.by(by));
    assert!(!hurt(me, &bob_id) && !hurt(bob, &scout_id), "neither hurts the other");
    // The way on: he comes along again, and he mends.
    let left = sim.world().get::<BodyHealth>(bob).unwrap().current();
    sim.step_n(base(), 60 * 10);
    let apart = (at(&sim, bob).x - at(&sim, me).x).abs();
    assert!(apart < 200.0, "Bob follows again: {apart} px apart");
    assert!(sim.world().get::<BodyHealth>(bob).unwrap().current() >= whole.min(left + 3), "Bob mends on the way");
}

/// The side of a company, a companion's fight and its mending replay exactly.
#[test]
fn a_companions_fight_survives_every_rewind() {
    let mut scene = Scenario::rewinding_in_room("primeval_trailhead");
    scene.sim.step_n(base(), 20);
    let mut sim = scene.sim;
    let ranger = body_of(&mut sim, "npc_primeval_brandvold").unwrap();
    let here = at(&sim, ranger);
    sim.teleport_player((here.x - 60.0, here.y));
    // What `actor.follow` writes. A command from outside is not replayed.
    let scout = {
        let world = sim.world_mut();
        world.query_filtered::<&SimId, PrimaryPlayerOnly>().single(world).unwrap().clone()
    };
    use ambition_platformer2d::actors::body::{follow::follow_place, journey::Journey};
    sim.world_mut().entity_mut(ranger).insert(Journey::to("primeval_trailhead", follow_place(&scout), "goes_on_its_way"));
    sim.spawn_enemy_character_at(
        "far_raptor",
        "Raptor Stalker",
        (here.x - 170.0, here.y),
        (24.0, 40.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("raptor".to_string()),
        "npc_raptor_stalker",
    );
    // Hurt, and strong enough to live through the fight.
    let mut health = BodyHealth::new(ambition_platformer2d::characters::actor::Health::new(60));
    health.spend(20, 1);
    sim.world_mut().entity_mut(ranger).insert(health);
    sim.rebase_rollback_history().unwrap();
    let mut fought = false;
    for _ in 0..60 * 8 {
        sim.step(base());
        fought |= sim.world().get::<ActorTarget>(ranger).is_some_and(|target| target.entity.is_some());
    }
    assert!(fought, "the ranger fights, so the rewinds cover a companion's fight");
    use ambition_platformer2d::combat::targeting::MatchTeam;
    assert!(sim.world().get::<MatchTeam>(ranger).is_some(), "the company is one side");
}
