#![cfg(feature = "rl_sim")]
//! The Ministry of Seasons (`evil_springtime_ministry`): guards that see
//! (`BrainProfile::watches`). Scout can cross it unseen, and a guard that
//! looks at him raises the room's alert, which the song follows.

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::rl_sim::AmbitionSim as _;
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::actors::body::watch::{alert_in_room, Alert};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
use bevy::prelude::*;

const FLOOR: f32 = 640.0;

fn ministry() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("evil_springtime_ministry"))
        .expect("the room boots");
    sim.step_n(base(), 10);
    sim
}

/// The guard whose walk is nearest to the door: where it is, and its facing.
fn first_guard(sim: &mut Platformer2dSimHarness) -> (Entity, Vec2, f32) {
    let world = sim.world_mut();
    let mut guards = world.query::<(Entity, &CharacterForm, &BodyKinematics)>();
    let (guard, _, body) = guards
        .iter(world)
        .filter(|(_, form, _)| form.id() == "npc_fascist_enforcer")
        .min_by(|a, b| a.2.pos.x.total_cmp(&b.2.pos.x))
        .expect("the Ministry has guards");
    (guard, Vec2::new(body.pos.x, body.pos.y), body.facing)
}

fn alert(sim: &mut Platformer2dSimHarness) -> Alert {
    let (guard, _, _) = first_guard(sim);
    let room = sim.world().get::<InRoomInstance>(guard).expect("a guard is in a room").0;
    alert_in_room(sim.world(), room)
}

#[test]
fn a_guard_walks_its_beat_and_does_not_see_scout_over_it() {
    let mut sim = ministry();
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    for _ in 0..900 {
        sim.teleport_player((700.0, FLOOR - 224.0 - 24.0));
        sim.step(base());
        let (_, at, _) = first_guard(&mut sim);
        (least, most) = (least.min(at.x), most.max(at.x));
        assert_eq!(alert(&mut sim), Alert::Calm, "seen on the walkway by the guard at {at}");
    }
    assert!(most - least > 250.0, "the guard walked only from {least} to {most}");
}

#[test]
fn scout_can_follow_a_guard_and_not_stand_before_it() {
    let mut sim = ministry();
    // Stop at the end of the walk: the guard turns there, and then it sees him.
    let mut turned = false;
    let (_, _, first) = first_guard(&mut sim);
    for _ in 0..120 {
        let (_, at, facing) = first_guard(&mut sim);
        turned |= facing.signum() != first.signum();
        if turned {
            break;
        }
        sim.teleport_player((at.x - facing.signum() * 110.0, FLOOR - 24.0));
        sim.step(base());
        assert_eq!(alert(&mut sim), Alert::Calm, "seen at its back by the guard at {at}, facing {facing}");
    }
    let mut highest = Alert::Calm;
    for _ in 0..120 {
        let (_, at, facing) = first_guard(&mut sim);
        sim.teleport_player((at.x + facing.signum() * 140.0, FLOOR - 24.0));
        sim.step(base());
        highest = highest.max(alert(&mut sim));
    }
    assert_eq!(highest, Alert::Alarmed, "Scout stood before a guard for two seconds");
}
