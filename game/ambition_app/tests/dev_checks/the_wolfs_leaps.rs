//! Wolfenstein's weight (`docs/planning/game/wolfenstein-fight-and-aura.md`,
//! Part 1): in each phase of a fight that lasts, he crosses the floor no faster
//! than a leap goes, he does leap, and no tell is broken off (a hit that
//! landed in one started it again, for every scripted boss).
#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_content::bosses::wolfenstein::WOLFENSTEIN_ID;
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::{actor::BodyHealth, brain::BossAttackState};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;

/// Health he fights the phase at, and the phase.
fn fight(share: f32, phase: BossEncounterPhase) {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("castle_godwin_throne")).expect("the throne room builds");
    let world = sim.world_mut();
    let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).expect("the player");
    let wolf = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, c)| c.behavior.id == WOLFENSTEIN_ID).map(|(e, _)| e).expect("the wolf");
    let full = world.get::<BodyHealth>(body).expect("health").health.current;
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    sim.teleport_player((6950.0, 808.0));
    let (mut before, mut fought, mut leaps, mut fastest, mut told) = (None::<ae::Vec2>, 0, 0, 0.0_f32, 0);
    let mut flying = 0;
    let mut said = None::<String>;
    let mut broken_off = 0;
    for tick in 0..60 * 60 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        world.get_mut::<BodyHealth>(body).expect("health").health.current = full;
        let mut health = world.get_mut::<BodyHealth>(wolf).expect("health");
        health.health.current = (health.max() as f32 * share).ceil() as i32;
        let at = world.get::<ae::BodyKinematics>(wolf).expect("a body").pos;
        let now = world.get::<BossEncounter>(wolf).and_then(|b| b.encounter.as_ref()).map(|e| (e.phase, e.transition_lock));
        let attack = world.get::<BossAttackState>(wolf).cloned().unwrap_or_default();
        if now != Some((phase, 0.0)) {
            before = Some(at);
            continue;
        }
        fought += 1;
        let line = attack.telegraph_profile.as_ref().map(|p| format!("tell {p:?}")).or(attack.active_profile.as_ref().map(|p| format!("strike {p:?}")));
        if line != said {
            broken_off += i32::from(line.is_none() && said.as_ref().is_some_and(|s| s.starts_with("tell")));
            if let Some(line) = &line {
                println!("{:>6.2} {line} at {:.0}", tick as f32 / 60.0, at.x);
                told += i32::from(line.starts_with("tell"));
            }
            if line.is_none() {
                // Off him between moves: two times far, so he leaps, then near.
                let far = if told % 3 == 0 { 90.0 } else { 340.0 };
                let toward_the_middle = if at.x > 6900.0 { -1.0 } else { 1.0 };
                sim.teleport_player((at.x + toward_the_middle * far, 808.0));
            }
            said = line;
        }
        let speed = before.map_or(0.0, |b| (at.x - b.x).abs() * 60.0);
        fastest = fastest.max(speed);
        flying = if speed > 350.0 { flying + 1 } else { 0 };
        leaps += i32::from(flying == 15);
        before = Some(at);
        if fought == 60 * 30 {
            break;
        }
    }
    println!("{phase:?}: {:.0} s, {told} tells, {leaps} leaps, fastest {fastest:.0} px/s", fought as f32 / 60.0);
    assert!(fought == 60 * 30, "the phase lasts");
    assert_eq!(broken_off, 0, "a tell ends in its strike");
    assert!(leaps >= 2, "he leapt {leaps} times");
    assert!(fastest <= 950.0, "he crossed the floor at {fastest:.0} px/s");
}

#[test]
#[ignore = "dev check: run when you tune Wolfenstein's moves"]
fn he_has_weight_in_his_first_phase() {
    fight(1.0, BossEncounterPhase::Phase1);
}

#[test]
#[ignore = "dev check: run when you tune Wolfenstein's moves"]
fn he_has_weight_in_his_second_phase() {
    fight(0.6, BossEncounterPhase::Phase2);
}

#[test]
#[ignore = "dev check: run when you tune Wolfenstein's moves"]
fn he_has_weight_enraged() {
    fight(0.3, BossEncounterPhase::Enrage);
}
