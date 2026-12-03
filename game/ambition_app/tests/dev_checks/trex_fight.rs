//! Dev checks of `crate::trex_fight`: run when you change the kinds of the T-rex's flock.

#![allow(unused_imports)]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode,
};
use ambition_content::bosses::trex::conductor_module as module;
use ambition_content::bosses::trex::{Move, TREX_ID, TrexView, conductor_of};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;
use crate::trex_fight::*;

/// Each call brings the next kind of his flock: the flyers from the high
/// corners, the runners along the floor, and a cock and a hen where a kind has
/// both. After the last kind he starts again.
#[test]
#[ignore = "dev check: change the kinds of the T-rex's flock"]
fn each_call_brings_the_next_kind_of_his_flock() {
    let mut sim = arena();
    untouchable_player(&mut sim, true);
    wound(&mut sim, 0.5);
    for (pair, flies) in HIS_FLOCK.iter().chain(HIS_FLOCK.iter().take(1)) {
        step_to_his_next_call(&mut sim);
        let hall = rex(&mut sim).view.hall.expect("hall");
        let mid = (hall.left + hall.right) * 0.5;
        for (id, at_left) in [(pair[0], true), (pair[1], false)] {
            let here: Vec<ae::Vec2> = kin(&mut sim, id).into_iter().filter(|p| (p.x < mid) == at_left).collect();
            assert_eq!(here.len(), 1, "this call brings one {id} at the {} end; it brought {here:?}", if at_left { "left" } else { "right" });
            if *flies {
                assert!(here[0].y < hall.floor - 300.0, "a {id} flies, and it came in at {:?}, not high", here[0]);
            } else {
                assert!(here[0].y > hall.floor - 120.0, "a {id} is a ground bird, and it came in at {:?}", here[0]);
            }
        }
        alone_with_him(&mut sim);
    }
}


/// His kin hunt you: each kind of his flock closes on a player in the open,
/// far across the hall (as his parrots do, `his_parrots_come_for_you`).
#[test]
#[ignore = "dev check: change the kinds of the T-rex's flock"]
fn every_kind_of_his_flock_comes_for_you() {
    let mut sim = arena();
    untouchable_player(&mut sim, true);
    wound(&mut sim, 0.5);
    for (pair, _) in HIS_FLOCK {
        alone_with_him(&mut sim);
        step_to_his_next_call(&mut sim);
        let hall = rex(&mut sim).view.hall.expect("hall");
        let mut closest = f32::MAX;
        for _ in 0..60 * 8 {
            let (pk, _) = player(&mut sim);
            // Out in the open, mid-hall, away from him.
            let r = rex(&mut sim);
            let x = if r.kin.pos.x > (hall.left + hall.right) * 0.5 { hall.left + 400.0 } else { hall.right - 400.0 };
            place_player(&mut sim, ae::Vec2::new(x, hall.floor - pk.size().y * 0.5 - 1.0));
            sim.step(AgentAction::default());
            let p = player(&mut sim).0.pos;
            for id in pair {
                for at in kin(&mut sim, id) {
                    closest = closest.min(at.distance(p));
                }
            }
        }
        assert!(closest < 100.0, "his {pair:?} came no nearer than {closest} to a player in the open");
    }
}

