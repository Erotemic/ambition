//! Authored hit interactions in the shipped Smash match.

use ambition_platformer2d::{
    characters::{actor::BodyHealth, brain::Brain},
    combat::{clank::AttacksClanked, moveset::{ActorMoveset, MovePlayback}},
    engine_core as ae,
};
use bevy::prelude::*;

fn two_georges() -> (App, [Entity; 2]) {
    two_fighters([ambition_demo_smash::SMASH_GEORGE_BOOUL; 2])
}

fn two_fighters(characters: [&str; 2]) -> (App, [Entity; 2]) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), characters);
    let mut app = crate::common::smash::live_round(roster);
    let bodies = [0, 1].map(|seat| crate::common::smash::seat(&mut app, seat));
    for body in bodies {
        app.world_mut().entity_mut(body).insert(Brain::stand_still());
    }
    for _ in 0..60 { app.update(); }
    let center = {
        let world = app.world_mut();
        world.query::<&ae::RoomGeometry>().single(world).unwrap().0.size.x * 0.5
    };
    for (n, body) in bodies.into_iter().enumerate() {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(body).unwrap();
        kin.pos.x = center + if n == 0 { -20.0 } else { 20.0 };
        kin.vel = ae::Vec2::ZERO;
        kin.facing = if n == 0 { 1.0 } else { -1.0 };
    }
    for _ in 0..120 {
        app.update();
        if bodies.iter().all(|body| app.world().get::<ae::BodyGroundState>(*body).is_some_and(|ground| ground.on_ground)) { break; }
    }
    assert!(bodies.iter().all(|body| app.world().get::<ae::BodyGroundState>(*body).unwrap().on_ground));
    for body in bodies { app.world_mut().get_mut::<ambition_platformer2d::characters::actor::BodyCombat>(body).unwrap().damage_invuln_timer = 0.0; }
    (app, bodies)
}

#[test]
fn the_shipped_rules_clash_two_authored_ground_jabs_before_damage() {
    let (mut app, bodies) = two_georges();
    let before = bodies.map(|body| app.world().get::<BodyHealth>(body).unwrap().damage_taken());
    for (n, body) in bodies.into_iter().enumerate() {
        let moves = app.world().get::<ActorMoveset>(body).unwrap();
        let jab = moves.0.moves.iter().find(|spec| spec.id == "jab").unwrap().clone();
        app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(jab), if n == 0 { 1.0 } else { -1.0 }));
    }
    let mut cursor = bevy::ecs::message::MessageCursor::<AttacksClanked>::default();
    let mut clanked = false;
    for _ in 0..90 {
        app.update();
        clanked |= cursor.read(app.world().resource::<Messages<AttacksClanked>>()).any(|event|
            bodies.contains(&event.owners.0) && bodies.contains(&event.owners.1));
        if clanked { break; }
    }
    assert!(clanked, "the match's authored rules must admit a real clash");
    let after = bodies.map(|body| app.world().get::<BodyHealth>(body).unwrap().damage_taken());
    assert_eq!(before, after, "the attacks clash before either damages a body");
    assert!(bodies.iter().all(|body| app.world().get::<MovePlayback>(*body).is_none()), "both moves end through their normal interruption path");
}

#[test]
fn a_transcendent_volume_reaches_a_body_without_clashing() {
    use ambition_platformer2d::entity_catalog::ClashPolicy;
    let (mut app, bodies) = two_georges();
    for (n, body) in bodies.into_iter().enumerate() {
        let moves = app.world().get::<ActorMoveset>(body).unwrap();
        let mut jab = moves.0.moves.iter().find(|spec| spec.id == "jab").unwrap().clone();
        if n == 0 {
            for volume in jab.windows.iter_mut().flat_map(|window| &mut window.volumes) {
                volume.properties.clash = ClashPolicy::Transcendent;
            }
        }
        app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(jab), if n == 0 { 1.0 } else { -1.0 }));
    }
    let mut cursor = bevy::ecs::message::MessageCursor::<AttacksClanked>::default();
    let mut clanked = false;
    for _ in 0..90 {
        app.update();
        clanked |= cursor.read(app.world().resource::<Messages<AttacksClanked>>()).next().is_some();
    }
    assert!(!clanked);
    assert!(bodies.iter().any(|body| app.world().get::<BodyHealth>(*body).unwrap().damage_taken() > 0));
}

/// S0.8: a real hit ends a paralysis, as it wakes a sleeper: being struck is
/// the attacker's counterplay to the hold, and the hit's own stun replaces it.
#[test]
fn a_real_hit_ends_a_paralysis() {
    use ambition_platformer2d::characters::actor::BodyCombat;
    let (mut app, [attacker, victim]) = two_georges();
    app.world_mut().get_mut::<BodyCombat>(victim).unwrap().paralysis_timer = 1.5;
    let jab = app.world().get::<ActorMoveset>(attacker).unwrap().0.moves.iter().find(|spec| spec.id == "jab").unwrap().clone();
    app.world_mut().entity_mut(attacker).insert(MovePlayback::new(std::sync::Arc::new(jab), 1.0));
    let before = app.world().get::<BodyHealth>(victim).unwrap().damage_taken();
    for _ in 0..40 {
        app.update();
        if app.world().get::<BodyHealth>(victim).unwrap().damage_taken() > before {
            break;
        }
    }
    assert!(app.world().get::<BodyHealth>(victim).unwrap().damage_taken() > before, "the jab must land");
    assert!(!app.world().get::<BodyCombat>(victim).unwrap().is_paralyzed(), "the hit ended the paralysis");
}

