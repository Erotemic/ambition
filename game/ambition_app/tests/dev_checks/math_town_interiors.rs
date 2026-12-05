//! Routes from Euclid Street to the gate hall, the cafe, the Surveyor's Office,
//! and the Observatory.

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::engine_core::AabbExt as _;

use crate::common::{base, door_to, fixed_60hz_room_options, fixed_60hz_room_sim, walk_through_the_door_to};

const STREET: &str = "math_town_street";
const HALL: &str = "math_gate_hall";
const ROOMS: [&str; 3] = ["math_cafe", "math_surveyors_office", "math_observatory"];

/// Jon (2026-12-04): the town is a walk from the gate, not a climb. From the
/// gate's terminal (east of its cradle, `make_specs.py` `gate_hall`) the
/// player walks east along the floor into Euclid Street and back west,
/// never leaving the ground.
#[test]
#[ignore = "dev check: change the interiors of Math town"]
fn the_gate_hall_opens_on_the_street_floors_level() {
    let mut sim = fixed_60hz_room_sim(HALL);
    for _ in 0..30 {
        sim.step(base());
    }
    // The terminal stands at the cradle's middle (x 800) + 260, on the floor.
    let floor_y = sim.observation().player_pos.1;
    sim.teleport_player((1060.0, floor_y));
    for _ in 0..30 {
        sim.step(base());
    }
    let floor = sim.observation().player_pos.1;
    let mut lowest = floor;
    let walked = (0..900).any(|_| {
        let observation = sim.step(AgentAction { move_x: 1.0, ..base() });
        lowest = lowest.min(observation.player_pos.1);
        observation.active_room == STREET
    });
    assert!(walked, "walk east into Euclid Street: {:?}", sim.observation().player_pos);
    for _ in 0..30 {
        sim.step(base());
    }
    assert!(sim.observation().on_ground, "on the street floor: {:?}", sim.observation().player_pos);
    let back = (0..300).any(|_| sim.step(AgentAction { move_x: -1.0, ..base() }).active_room == HALL);
    assert!(back, "walk west back into the gate hall: {:?}", sim.observation().player_pos);
    assert!(floor - lowest < 40.0, "the walk climbed {} px", floor - lowest);
}

#[test]
#[ignore = "dev check: change the interiors of Math town"]
fn each_house_one_can_enter_is_entered_and_left_by_its_door() {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(STREET)).expect("the street boots");
    for _ in 0..10 {
        sim.step(base());
    }
    for room in ROOMS {
        let door = door_to(&mut sim, room).aabb;
        assert_eq!(walk_through_the_door_to(&mut sim, room), room, "the street's door into {room}");
        for _ in 0..10 {
            sim.step(base());
        }
        assert_eq!(walk_through_the_door_to(&mut sim, STREET), STREET, "the door out of {room}");
        for _ in 0..10 {
            sim.step(base());
        }
        // Back out at the house's own door, not elsewhere in the street.
        let at = sim.observation().player_pos;
        let centre = door.center();
        assert!((at.0 - centre.x).abs() < 64.0 && (at.1 - centre.y).abs() < 96.0, "out of {room} at {at:?}, its door at {centre:?}");
    }
}
