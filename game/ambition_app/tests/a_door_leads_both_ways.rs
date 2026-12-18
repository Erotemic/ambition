//! A door the world holds leads both ways in play: through the Hobford cottage
//! door, and back out of the cottage, arriving beside the door left by.
//!
//! It reads the door from the world file, so the level-authoring study runs it
//! after moving the door (`dress`) to check both sides of a moved door in play.

use crate::common::{base, door_to, doors_cross_at_once, fixed_60hz_room_sim};
use crate::common::walk::the_player;
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::engine_core::{AabbExt as _, BodyKinematics};

const VILLAGE: &str = "intro_hobford";
const COTTAGE: &str = "hobford_cottage";

fn take_the_door(sim: &mut Platformer2dSimHarness, target: &str) -> String {
    doors_cross_at_once(sim);
    let before = sim.observation().active_room.clone();
    let door = door_to(sim, target).aabb.center();
    let body = the_player(sim.world_mut());
    {
        let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).expect("the player has kinematics");
        kin.pos = door;
        kin.vel = ambition_platformer2d::engine_core::Vec2::ZERO;
    }
    for _ in 0..120 {
        let room = sim.step(AgentAction { interact: true, interact_held: true, ..base() }).active_room;
        if room != before {
            return room;
        }
    }
    panic!("held interact in the door of '{before}' to '{target}' for 120 frames and the room never changed");
}

#[test]
fn the_hobford_cottage_door_leads_both_ways() {
    let mut sim = fixed_60hz_room_sim(VILLAGE);
    let village_door = door_to(&mut sim, COTTAGE).aabb.center();
    eprintln!("the village door to the cottage is at {village_door:?}");
    assert_eq!(take_the_door(&mut sim, COTTAGE), COTTAGE, "the village door leads into the cottage");
    assert_eq!(take_the_door(&mut sim, VILLAGE), VILLAGE, "the cottage door leads back to the village");
    for _ in 0..10 {
        sim.step(base());
    }
    let body = the_player(sim.world_mut());
    let at = sim.world_mut().get::<BodyKinematics>(body).expect("the player has kinematics").pos;
    assert!(
        (at.x - village_door.x).abs() < 96.0,
        "back in the village at {at:?}, not beside the door to the cottage at {village_door:?}"
    );
}
