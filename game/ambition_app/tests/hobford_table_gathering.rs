#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::actors::body::place::place_named;
use ambition_platformer2d::lives::life::{Life, Value};
use ambition_platformer2d::lives::seating::FurnitureUse;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::actor::Landmark;
use ambition_platformer2d::combat::body_landmarks::{BodyLandmarks, LandmarkPose};
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use ambition_platformer2d::interaction_runtime::{InteractOperation, InteractSelection};
use bevy::{ecs::system::SystemState, prelude::{Entity, World}};

pub(crate) fn stool_points(world: &World, body: Entity, name: &str) -> (Vec2, Vec2) {
    contact_points(world, body, name, "contact:seat")
}

fn contact_points(world: &World, body: Entity, name: &str, contact: &str) -> (Vec2, Vec2) {
    use ambition_platformer2d::sprite_sheet::{SpriteContent, prop_sheets::PropSheets};
    let room = ambition_platformer2d::world::rooms::live_room_spec_of(world, body).unwrap();
    let stool = room.props.iter().find(|prop| prop.name == name).expect("the stool is a placed prop");
    let frame = world.resource::<PropSheets>()
        .contact_frame(world.resource::<SpriteContent>(), &stool.kind, stool.draw, stool.size).unwrap();
    let point = |name| stool.pos + Vec2::from_angle(stool.rotation_radians).rotate(frame.point(name, [stool.flip_x, stool.flip_y]).unwrap());
    (point("contact:approach"), point(contact))
}

pub(crate) fn assert_contact(world: &mut World, body: Entity, expected: Vec2) {
    let mut state = SystemState::<BodyLandmarks>::new(world);
    let kin = world.get::<BodyKinematics>(body).unwrap().clone();
    let offset = world.get::<PinnedRow>(body).unwrap().world_offset;
    let hip = state.get(world).unwrap().in_world(body, Landmark::Seat,
        LandmarkPose::Row { chain: &["chair_sit_idle"], elapsed_s: 0.0, looping: true }, &kin)
        .unwrap().unwrap();
    assert!((hip + offset).distance(expected) < 0.05, "contact {} must meet {expected}", hip + offset);
}

#[test]
fn the_adventurers_gather_when_scout_takes_a_preferred_seat() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    sim.step(base());
    let party = [
        ("npc_fantasy_knight", "one"),
        ("npc_hobford_caper", "two"),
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
        let focus = place_named(room, "inn_party_table", Vec2::ZERO).unwrap();
        let standing = place_named(room, &format!("inn_party_standing_{slot}"), Vec2::ZERO).unwrap();
        (body, name, seat, focus, standing)
    });
    let scout = crate::common::walk::the_player(sim.world_mut());
    let (preferred, _) = stool_points(sim.world(), scout, "inn_party_seat_one");
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    sim.teleport_player((preferred.x, preferred.y - half));
    sim.step_n(base(), 8);
    assert!(matches!(
        sim.world().resource::<InteractSelection>().of(scout).map(|selected| selected.operation),
        Some(InteractOperation::Sit(_))
    ));
    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(sim.world().get::<FurnitureUse>(scout).is_some());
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
        if seated == crew.len() && !gathered {
            gathered = true;
            for (body, name, ..) in &crew {
                let (_, contact) = stool_points(sim.world(), *body, name);
                assert_contact(sim.world_mut(), *body, contact);
            }
        }
        if returned == crew.len() {
            assert!(gathered && entered.iter().all(|seen| *seen) && stood.iter().all(|seen| *seen));
            assert!(sim.world().get::<FurnitureUse>(scout).is_some(), "the party left Scout in the occupied seat");
            return;
        }
    }
    for ((character, _), (body, ..)) in party.into_iter().zip(crew) {
        eprintln!("{character}: {:?} {:?}", sim.world().get::<BodyKinematics>(body), sim.world().get::<Life>(body));
    }
    panic!("the party did not finish the meeting: entered={entered:?} stood={stood:?} gathered={gathered}");
}

#[test]
fn supper_waits_for_company_and_uses_the_seated_pose() {
    use ambition_platformer2d::{
        actors::body::direction::Posed,
        time::{DayClock, DayCycle},
        vfx::vfx::{VfxInRoom, VfxMessage},
    };
    use bevy::prelude::Messages;

    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 17.0);
    sim.step(base());
    let late = {
        let world = sim.world_mut();
        let mut cast = world.query::<(Entity, &CharacterForm)>();
        cast.iter(world).find(|(_, form)| form.id() == "npc_hobford_jean_claude").unwrap().0
    };
    // Hold a member away from the table until the others start.
    sim.world_mut().entity_mut(late).insert(Posed { row: "idle".into(), since: 0, looping: true, during_hold: false });
    let opening = "Let's start. There'll be more in the pot.";
    let mut opened = false;
    let mut ate = false;
    let mut arrived = false;
    let mut messages = sim.world().resource::<Messages<VfxInRoom>>().get_cursor_current();
    for _ in 0..3600 {
        sim.step(base());
        let world = sim.world_mut();
        if messages.read(world.resource::<Messages<VfxInRoom>>())
            .any(|message| matches!(&message.vfx, VfxMessage::SpeechBubble { text, .. } if text == opening))
        {
            assert!(!opened);
            assert!(world.get::<FurnitureUse>(late).is_none());
            let mut seats = world.query::<&FurnitureUse>();
            assert!(seats.iter(world).count() >= 3);
            opened = true;
            world.entity_mut(late).remove::<Posed>();
        }
        let eating = {
            let mut bodies = world.query::<(Entity, &Life, &FurnitureUse, &PinnedRow)>();
            bodies.iter(world).find(|(_, _, _, row)| row.rows == ["chair_bite"])
                .map(|(body, life, ..)| (body, life.claim.clone().unwrap()))
        };
        if !ate {
            if let Some((body, slot)) = eating {
                let (_, contact) = stool_points(world, body, &slot);
                assert_contact(world, body, contact);
                ate = true;
            }
        }
        arrived |= world.get::<FurnitureUse>(late).is_some();
        if opened && ate && arrived {
            return;
        }
    }
    panic!("supper did not reach the expected state: opened={opened}, ate={ate}, late arrival={arrived}");
}

#[test]
fn scout_sits_and_stands_at_stools_of_different_heights() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    sim.step(base());
    let scout = crate::common::walk::the_player(sim.world_mut());
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    let operation = |world: &bevy::prelude::World| {
        world.resource::<InteractSelection>().of(scout).map(|selected| selected.operation)
    };
    let pinned = |world: &bevy::prelude::World, name: &str| {
        world.get::<PinnedRow>(scout).is_some_and(|row| row.rows == [name])
    };

    let stools = ["inn_party_seat_guest", "inn_common_stool_left"];
    let points = stools.map(|slot| stool_points(sim.world(), scout, slot));
    assert_ne!(points[0].0.y - points[0].1.y, points[1].0.y - points[1].1.y);
    for (approach, seat) in points {
        sim.teleport_player((approach.x + 4.0, approach.y - half));
        sim.step_n(base(), 8);
        assert!(matches!(operation(sim.world()), Some(InteractOperation::Sit(_))));
        sim.step(ambition_app::AgentAction { interact: true, ..base() });
        sim.step(base());
        assert!(sim.world().get::<FurnitureUse>(scout).is_some());
        assert!(pinned(sim.world(), "chair_sit_down"));
        sim.step_n(base(), 45);
        assert_eq!(operation(sim.world()), Some(InteractOperation::Stand));
        assert!(pinned(sim.world(), "chair_sit_idle"));
        assert_contact(sim.world_mut(), scout, seat);

        sim.step(ambition_app::AgentAction { interact: true, ..base() });
        sim.step(base());
        assert!(pinned(sim.world(), "chair_stand_up"));
        sim.step_n(base(), 45);
        assert!(sim.world().get::<FurnitureUse>(scout).is_none());
        assert!(matches!(operation(sim.world()), Some(InteractOperation::Sit(_))));
    }
}

#[test]
fn scout_lies_down_and_gets_up_at_a_placed_bed() {
    scout_uses_the_bed("hobford_rented_home", "kit_bed");
}

/// No routine names this bed. Its sheet has a pillow, so it is a bed.
#[test]
fn scout_can_use_a_bed_that_no_routine_names() {
    scout_uses_the_bed("hobford_forge_home", "prudence_bed");
}

fn scout_uses_the_bed(room: &str, bed: &str) {
    let mut sim = fixed_60hz_room_sim(room);
    sim.step(base());
    let scout = crate::common::walk::the_player(sim.world_mut());
    let (approach, pillow) = contact_points(sim.world(), scout, bed, "contact:pillow");
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    let operation = |world: &World| world.resource::<InteractSelection>().of(scout).map(|selected| selected.operation);
    let pinned = |world: &World, name: &str| world.get::<PinnedRow>(scout).is_some_and(|row| row.rows == [name]);
    sim.teleport_player((approach.x, approach.y - half));
    sim.step_n(base(), 10);
    assert!(matches!(operation(sim.world()), Some(InteractOperation::LieDown(_))));
    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(pinned(sim.world(), "sleep_start"));
    sim.step_n(base(), 44);
    assert!(pinned(sim.world(), "sleep"));
    assert_eq!(operation(sim.world()), Some(InteractOperation::GetUp));

    let kin = sim.world().get::<BodyKinematics>(scout).unwrap().clone();
    let pin = sim.world().get::<PinnedRow>(scout).unwrap();
    let elapsed = pin.elapsed;
    let offset = pin.world_offset;
    let mut landmarks = SystemState::<BodyLandmarks>::new(sim.world_mut());
    let landmarks = landmarks.get(sim.world()).unwrap();
    let point = |landmark| {
        landmarks.in_world(scout, landmark,
            LandmarkPose::Row { chain: &["sleep"], elapsed_s: elapsed, looping: true }, &kin).unwrap().unwrap()
    };
    let head = point(Landmark::Head);
    assert!((head + offset).distance(pillow) < 0.1, "the head rests at the authored pillow");
    let along_bed = point(Landmark::FootNear) - head;
    assert!(along_bed.x > along_bed.y.abs(), "Scout lies along the cot: {along_bed:?}");

    sim.step(ambition_app::AgentAction { interact: true, ..base() });
    sim.step(base());
    assert!(pinned(sim.world(), "wake"));
    sim.step_n(base(), 42);
    assert!(!sim.world().entity(scout).contains::<FurnitureUse>());
}

#[test]
fn a_table_request_lets_the_seated_guests_talk_before_their_hour() {
    use ambition_content::hotel::{number::RoomNumber, source::guest_address};
    use ambition_platformer2d::{
        authored_logic::{AskedLine, AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome},
        platformer::host_intents::write_host_intent,
        vfx::vfx::{VfxInRoom, VfxMessage},
    };
    use bevy::prelude::Messages;
    let mut sim = crate::the_gate_network::room(&guest_address(&RoomNumber::from_u64(58008).unwrap()));
    for _ in 0..1800 {
        sim.step(base());
        let ready = sim.world().resource::<ConditionCatalog>().evaluate(
            sim.world(), &ConditionId::new("gathering", "can_start"),
            &[AuthoredArg::Name("calculator_1".into())], &AuthoredAsk::new("test", "guests"),
        );
        if matches!(ready, ConditionOutcome::Satisfied) {
            write_host_intent(sim.world_mut(), AskedLine("gathering.start calculator_1".into()));
            let mut heard = Vec::new();
            for _ in 0..12 {
                sim.step(base());
                heard.extend(sim.world_mut().resource_mut::<Messages<VfxInRoom>>().drain().filter_map(|message| match message.vfx {
                    VfxMessage::SpeechBubble {text,..} => Some(text),
                    _ => None,
                }));
            }
            assert!(!heard.is_empty(), "the table stayed silent");
            return;
        }
    }
    panic!("the guests did not sit at the table");
}
