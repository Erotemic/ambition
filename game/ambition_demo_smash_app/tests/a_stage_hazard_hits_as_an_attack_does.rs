//! The saw of the sawmill stage, in a live match: it hits a fighter that
//! stands over its slot, and it launches a hurt one harder.

use ambition_demo_smash::{SmashStageChoice, SmashStageOffer};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::{combat::HitSource, damage::BodyHitResolved, engine_core as ae};
use bevy::prelude::*;

/// What the first rise of the saw does to a fighter who stands over it with
/// `hurt` damage: how many times it hits, the damage, and the top speed.
fn one_rise(hurt: i32) -> (u32, i32, f32) {
    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    let mut app = ambition_demo_smash_app::build_demo_app();
    for _ in 0..30 {
        app.update();
    }
    let stage = SmashStageChoice::of(&pack, "smash_saw_stage");
    app.world_mut().insert_resource(SmashStageOffer::Stage(stage));
    app.world_mut().insert_resource(stage);
    let roster = ambition_demo_smash::smash_roster(&pack, [ambition_demo_smash::SMASH_GEORGE_BOOUL, ambition_demo_smash::SMASH_GEORGE_BOOUL]);
    let countdown = roster.rules.opening_countdown_ticks;
    app.world_mut().insert_resource(roster);
    app.world_mut().write_message(ambition_platformer2d::game_shell::ShellCommand::GoTo(
        ambition_platformer2d::game_shell::ShellRouteId::new(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE),
    ));
    for _ in 0..(countdown as usize + 30) {
        app.update();
    }
    let mut seats = app.world_mut().query::<(Entity, &ambition_platformer2d::actor::MatchSeat)>();
    let mut bodies: Vec<(usize, Entity)> = seats.iter(app.world()).map(|(body, seat)| (seat.0, body)).collect();
    bodies.sort();
    let body = bodies[0].1;
    app.world_mut().get_mut::<BodyHealth>(body).unwrap().damage(hurt);
    let mut resolved = app.world().resource::<Messages<BodyHitResolved>>().get_cursor_current();
    let (mut hits, mut damage, mut speed) = (0, 0, 0.0f32);
    for _ in 0..600 {
        // Until the saw hits, one stands over the slot and the other clear of
        // it: their own fight must not move them.
        if hits == 0 {
            for (seat, fighter) in &bodies {
                let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(*fighter).unwrap();
                kin.pos.x = if *seat == 0 { 320.0 } else { 130.0 };
            }
        }
        app.update();
        for hit in resolved.read(app.world().resource::<Messages<BodyHitResolved>>()) {
            if hit.body == body && hit.source == HitSource::Hazard {
                hits += 1;
                damage += hit.resolution.damage_applied();
            }
        }
        if hits > 0 {
            let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
            speed = speed.max(kin.vel.length());
            if kin.pos.y < 200.0 {
                break;
            }
        }
    }
    (hits, damage, speed)
}

#[test]
fn the_saw_hits_once_and_launches_a_hurt_fighter_harder() {
    let (hits, damage, fresh) = one_rise(0);
    assert_eq!((hits, damage), (1, 9), "the saw hits a fighter over its slot once in a rise");
    let (hits, _, hurt) = one_rise(120);
    assert_eq!(hits, 1);
    println!("launch at 0%: {fresh:.0} px/s; at 120%: {hurt:.0} px/s");
    assert!(hurt > fresh * 1.3, "the launch does not grow with damage: {fresh:.0} px/s, then {hurt:.0} px/s");
}
