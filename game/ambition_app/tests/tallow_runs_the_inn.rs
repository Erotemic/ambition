#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::actors::body::place::place_named;
use ambition_platformer2d::lives::life::{Life, Value};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use ambition_platformer2d::time::{DayClock, DayCycle};
use bevy::prelude::Entity;

#[test]
fn tallow_tidies_the_common_room_then_returns_to_the_counter() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    sim.step(base());
    let tallow = {
        let world = sim.world_mut();
        world.query::<(Entity, &CharacterForm)>()
            .iter(world)
            .find(|(_, worn)| worn.id() == "npc_valley_innkeeper")
            .expect("Mrs. Tallow is in the inn")
            .0
    };
    let (table, counter) = {
        let room = ambition_platformer2d::world::rooms::live_room_spec_of(sim.world(), tallow).unwrap();
        let table = place_named(room, "inn_common_table_work", Vec2::ZERO).unwrap();
        let counter = place_named(room, "inn_counter_service", Vec2::ZERO).unwrap();
        (table.x, counter.x)
    };
    let mut last_x = sim.world().get::<BodyKinematics>(tallow).unwrap().pos.x;
    let mut walked = false;
    let mut visible_work = false;
    let mut back_at_counter = false;
    for _ in 0..3000 {
        sim.step(base());
        let world = sim.world();
        let x = world.get::<BodyKinematics>(tallow).unwrap().pos.x;
        // The room is under way when Scout comes in: she is at the table by now.
        walked |= (x - last_x).abs() > 0.1;
        last_x = x;
        let tidying = world.get::<PinnedRow>(tallow)
            .is_some_and(|row| row.rows == ["tidy_surface"] && row.looping && row.elapsed > 0.2);
        if tidying {
            assert!((x - table).abs() < 24.0, "table work plays at the table");
            visible_work = true;
        }
        if world.get::<Life>(tallow).unwrap().facts.get("first_round") == Some(&Value::Bool(true))
            && (x - counter).abs() < 24.0
        {
            assert!(!tidying, "the table pose ends before the counter visit");
            back_at_counter = true;
            break;
        }
    }
    assert!(
        walked && visible_work && back_at_counter,
        "walked={walked}, tidied={visible_work}, returned={back_at_counter}, x={last_x}, life={:?}",
        sim.world().get::<Life>(tallow),
    );

    {
        let world = sim.world_mut();
        let cycle = *world.resource::<DayCycle>();
        *world.resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 16.0);
    }
    for _ in 0..1200 {
        sim.step(base());
        let world = sim.world();
        if world.get::<PinnedRow>(tallow).is_some_and(|row| row.rows == ["tidy_surface"]) {
            assert_eq!(world.get::<Life>(tallow).unwrap().task().unwrap().task, "supper_tidy");
            return;
        }
    }
    panic!("Tallow did not tidy for supper: {:?}", sim.world().get::<Life>(tallow));
}
