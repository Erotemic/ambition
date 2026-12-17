#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::actors::body::life::{Life, Value, place_named};
use ambition_platformer2d::actors::body::seating::ChairUse;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use ambition_platformer2d::interaction_runtime::{InteractOperation, InteractSelection};
use bevy::prelude::Entity;

#[test]
fn the_adventurers_gather_when_scout_takes_a_preferred_seat() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    sim.step(base());
    let party = [
        ("npc_fantasy_knight", "one"),
        ("npc_hobford_gordon", "two"),
        ("npc_hobford_duckworth", "three"),
        ("npc_hobford_cricket", "four"),
        ("npc_hobford_jean_claude", "five"),
    ];
    let crew = party.map(|(character, slot)| {
        let world = sim.world_mut();
        let body = world.query::<(Entity, &CharacterForm)>().iter(world)
            .find(|(_, worn)| worn.id() == character).unwrap().0;
        let room = ambition_platformer2d::world::rooms::live_room_spec_of(world, body).unwrap();
        let name = if slot == "one" { "inn_party_seat_guest".to_owned() } else { format!("inn_party_seat_{slot}") };
        let seat = place_named(room, &name, Vec2::ZERO).unwrap();
        let focus = place_named(room, "inn_party_table_focus", Vec2::ZERO).unwrap();
        let standing = place_named(room, &format!("inn_party_standing_{slot}"), Vec2::ZERO).unwrap();
        (body, name, seat, focus, standing)
    });
    let scout = crate::common::walk::the_player(sim.world_mut());
    let room = ambition_platformer2d::world::rooms::live_room_spec_of(sim.world(), scout).unwrap();
    let preferred = place_named(room, "inn_party_seat_one", Vec2::ZERO).unwrap();
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    sim.teleport_player((preferred.x, preferred.y - half));
    sim.step_n(base(), 8);
    assert!(matches!(
        sim.world().resource::<InteractSelection>().of(scout).map(|selected| selected.operation),
        Some(InteractOperation::Sit(_))
    ));
    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(sim.world().get::<ChairUse>(scout).is_some());
    let mut entered = [false; 5];
    let mut stood = [false; 5];
    let mut gathered = false;
    for _ in 0..4200 {
        sim.step(base());
        let world = sim.world();
        let mut seated = 0;
        let mut returned = 0;
        for (index, (body, name, seat, focus, standing)) in crew.iter().enumerate() {
            let life = world.get::<Life>(*body).unwrap();
            let motion = world.get::<BodyKinematics>(*body).unwrap();
            let row = world.get::<PinnedRow>(*body).and_then(|row| row.rows.first()).map(String::as_str);
            match row {
                Some("chair_sit_down") => entered[index] = true,
                Some("chair_sit_idle") => {
                    assert_eq!(life.claim.as_deref(), Some(name.as_str()));
                    assert!((motion.pos.x - seat.x).abs() < 12.0);
                    assert_eq!(motion.facing, (focus.x - seat.x).signum());
                    seated += 1;
                }
                Some("chair_stand_up") => stood[index] = true,
                _ => {}
            }
            if life.facts.get("daytime_met") == Some(&Value::Bool(true))
                && life.claim.is_none() && (motion.pos.x - standing.x).abs() < 12.0
            {
                returned += 1;
            }
        }
        gathered |= seated == crew.len();
        if returned == crew.len() {
            assert!(gathered && entered.iter().all(|seen| *seen) && stood.iter().all(|seen| *seen));
            assert!(world.get::<ChairUse>(scout).is_some(), "the party left Scout in the occupied seat");
            return;
        }
    }
    for ((character, _), (body, ..)) in party.into_iter().zip(crew) {
        eprintln!("{character}: {:?} {:?}", sim.world().get::<BodyKinematics>(body), sim.world().get::<Life>(body));
    }
    panic!("the party did not finish the meeting: entered={entered:?} stood={stood:?} gathered={gathered}");
}

#[test]
fn scout_can_sit_and_stand_at_the_guest_stool() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    sim.step(base());
    let scout = crate::common::walk::the_player(sim.world_mut());
    let room = ambition_platformer2d::world::rooms::live_room_spec_of(sim.world(), scout).unwrap();
    let guest = place_named(room, "inn_party_seat_guest", Vec2::ZERO).unwrap();
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    let operation = |world: &bevy::prelude::World| {
        world.resource::<InteractSelection>().of(scout).map(|selected| selected.operation)
    };
    let pinned = |world: &bevy::prelude::World, name: &str| {
        world.get::<PinnedRow>(scout).is_some_and(|row| row.rows == [name])
    };

    sim.teleport_player((guest.x, guest.y - half));
    sim.step_n(base(), 8);
    assert!(matches!(operation(sim.world()), Some(InteractOperation::Sit(_))));
    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(sim.world().get::<ChairUse>(scout).is_some());
    assert!(pinned(sim.world(), "chair_sit_down"));
    sim.step_n(base(), 45);
    assert_eq!(operation(sim.world()), Some(InteractOperation::Stand));
    assert!(pinned(sim.world(), "chair_sit_idle"));

    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(pinned(sim.world(), "chair_stand_up"));
    sim.step_n(base(), 45);
    assert!(sim.world().get::<ChairUse>(scout).is_none());
    assert!(matches!(operation(sim.world()), Some(InteractOperation::Sit(_))));
}
