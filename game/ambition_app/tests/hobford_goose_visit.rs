#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::actors::body::journey::{canonical_occurrence, Journeys};
use ambition_platformer2d::lives::{
    life::{Life, Value},
    seating::FurnitureUse,
};
use ambition_platformer2d::characters::{actor::CharacterForm, control::PlayerSlot};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::interaction_runtime::{
    InteractOperation, InteractSelected, InteractSelection,
};
use ambition_platformer2d::platformer::{
    lifecycle::{AuthoredOccurrences, OccurrenceWhereabouts},
    sim_id::SimId,
};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use ambition_platformer2d::time::{DayClock, DayCycle};
use ambition_platformer2d::world::rooms::{RoomSet, live_room_spec_of};
use bevy::prelude::Entity;

use crate::common::{base, fixed_60hz_room_options, fixed_60hz_room_sim, reseat_quietly, walk::the_player};
use crate::hobford_table_gathering::{assert_contact, stool_points};
use crate::the_gate_network::{room_with, save};

const GOOSE: &str = "npc_hobford_goose";
const MILLSTREAM: &str = "intro_millstream";
const HOBFORD: &str = "intro_hobford";
const INN: &str = "hobford_plough";
const LEFT: &str = "inn_common_stool_left";
const RIGHT: &str = "inn_common_stool_right";

#[test]
fn goose_and_anvil_fish_at_the_same_time() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    let mut sim = fixed_60hz_room_sim("hobford_east_farm");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 7.15);
    sim.world_mut().insert_resource(DormantJourneyPace(64));
    until(&mut sim, 75, |sim| {
        let world = sim.world_mut();
        let mut actors = world.query::<(&CharacterForm, &Life, &PinnedRow)>();
        let mut fishing = actors.iter(world).filter_map(|(form, life, pin)| {
            (pin.rows == ["tend_fishing_line"]).then_some((form.id(), life.claim.as_deref()))
        }).collect::<Vec<_>>();
        fishing.sort_unstable();
        fishing == [
            ("npc_hobford_anvil", Some("anvil_pond_rod")),
            (GOOSE, Some("goose_pond_rod")),
        ]
    });
}

fn goose(sim: &mut Platformer2dSimHarness) -> Option<Entity> {
    let world = sim.world_mut();
    let mut bodies = world.query::<(Entity, &CharacterForm)>();
    let mut found = bodies.iter(world).filter(|(_, form)| form.id() == GOOSE);
    let body = found.next().map(|(body, _)| body);
    assert!(found.next().is_none(), "Goose has one occurrence");
    body
}

/// A session whose day begins before the pond's hours: Goose is at his bank
/// when the clock is set to ten, not on his way to the pond.
fn before_the_pond(room: &str) -> Platformer2dSimHarness {
    use ambition_app::rl_sim::AmbitionSim as _;
    Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(room).with_start_hour(6.0))
        .expect("Platformer2dSimHarness::new")
}

#[test]
fn goose_can_depart_before_scout_loads_his_room() {
    let mut sim = before_the_pond("intro_high_meadow");
    sim.step(base());
    assert!(goose(&mut sim).is_none());
    let id = canonical_occurrence(sim.world_mut(), GOOSE).unwrap();
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 10.0);
    until(&mut sim, 1, |sim| sim.world().resource::<Journeys>().records.contains_key(&id));
    let trip = &sim.world().resource::<Journeys>().records[&id];
    assert_eq!(trip.place, "@inn_common_arrival");
    assert_eq!(trip.room, INN);
    assert_eq!(trip.dormant.as_ref().unwrap().room, MILLSTREAM);

    let world = sim.world_mut();
    let mut sets = world.query::<&mut RoomSet>();
    for mut set in sets.iter_mut(world) {
        if set.room_index_by_id(INN).is_none() {
            continue;
        }
        let mut marker = None;
        set.edit_room(INN, |room| {
            let index = room.debug_labels.iter().position(|label| label.name == "inn_common_arrival").unwrap();
            marker = Some(room.debug_labels.remove(index));
        }).unwrap();
        set.edit_room(HOBFORD, |room| room.debug_labels.push(marker.take().unwrap())).unwrap();
    }
    reseat_quietly(world);
    until(&mut sim, 1, |sim| sim.world().resource::<Journeys>().records[&id].room == HOBFORD);
    assert_eq!(sim.world().resource::<Journeys>().records[&id].place, "@inn_common_arrival");
    assert!(goose(&mut sim).is_none());
}

fn until(
    sim: &mut Platformer2dSimHarness,
    seconds: u32,
    mut done: impl FnMut(&mut Platformer2dSimHarness) -> bool,
) {
    for _ in 0..60 * seconds {
        sim.step(base());
        if done(sim) {
            return;
        }
    }
    let actor = goose(sim);
    panic!(
        "wait expired at {:?}: Goose {:?}, journeys {:?}",
        sim.world().resource::<DayClock>(),
        actor.map(|body| (
            live_room_spec_of(sim.world(), body).map(|room| room.id.as_str()),
            sim.world().get::<BodyKinematics>(body),
            sim.world().get::<Life>(body),
            sim.world().get::<PinnedRow>(body),
        )),
        sim.world().resource::<Journeys>().records
    );
}

fn cross(sim: &mut Platformer2dSimHarness, room: &str) {
    let scout = the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(sim.app_mut(), scout, PlayerSlot(0), room);
}

fn remodel_the_inn(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let mut sets = world.query::<&mut RoomSet>();
    let mut changed = false;
    for mut set in sets.iter_mut(world) {
        if set.room_index_by_id(HOBFORD).is_none() {
            continue;
        }
        set.edit_room(HOBFORD, |room| {
            let door = room
                .loading_zones
                .iter_mut()
                .find(|zone| zone.id == "hobford_plough_entry")
                .unwrap();
            door.aabb.min.x += 64.0;
            door.aabb.max.x += 64.0;
        })
        .unwrap();
        set.edit_room(INN, |room| {
            for (name, offset) in [(LEFT, -34.0), (RIGHT, 23.0)] {
                room.props
                    .iter_mut()
                    .find(|prop| prop.name == name)
                    .unwrap()
                    .pos
                    .x += offset;
            }
        })
        .unwrap();
        changed = true;
    }
    assert!(changed);
    reseat_quietly(world);
}

#[test]
fn goose_resumes_his_visit_after_a_save_and_uses_a_moved_stool() {
    let mut sim = before_the_pond(MILLSTREAM);
    sim.step(base());
    let body = goose(&mut sim).expect("Goose starts at the Millstream");
    let id = sim.world().get::<SimId>(body).unwrap().clone();
    let bank_x = sim.world().get::<BodyKinematics>(body).unwrap().pos.x;
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 10.0);
    until(&mut sim, 5, |sim| {
        sim.world().get::<BodyKinematics>(body).unwrap().pos.x > bank_x + 60.0
    });
    cross(&mut sim, HOBFORD);
    until(&mut sim, 42, |sim| {
        goose(sim).is_some_and(|body| {
            live_room_spec_of(sim.world(), body).is_some_and(|room| room.id == HOBFORD)
                && sim.world().get::<BodyKinematics>(body).unwrap().pos.x > 300.0
        })
    });
    let body = goose(&mut sim).unwrap();
    assert_eq!(sim.world().get::<SimId>(body), Some(&id));
    let on_the_road = sim.world().get::<BodyKinematics>(body).unwrap().pos;
    let record = &sim.world().resource::<Journeys>().records[&id];
    assert_eq!(record.room, INN);

    let saved = save(&mut sim);
    drop(sim);
    let mut sim = room_with(HOBFORD, saved);
    let body = goose(&mut sim).expect("Goose is on the road after loading");
    assert_eq!(sim.world().get::<SimId>(body), Some(&id));
    assert!((sim.world().get::<BodyKinematics>(body).unwrap().pos.x - on_the_road.x).abs() < 40.0);
    assert_eq!(sim.world().resource::<Journeys>().records[&id].room, INN);
    remodel_the_inn(&mut sim);
    // How long he sits is settled when he sits down.
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 13.5);
    cross(&mut sim, INN);
    let scout = the_player(sim.world_mut());
    let (approach, _) = stool_points(sim.world(), scout, LEFT);
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    sim.teleport_player((approach.x, approach.y - half));
    sim.step_n(base(), 8);
    sim.step(AgentAction {
        interact: true,
        interact_held: true,
        ..base()
    });
    sim.step(base());
    assert!(sim.world().get::<FurnitureUse>(scout).is_some());

    until(&mut sim, 55, |sim| {
        goose(sim).is_some_and(|body| {
            sim.world()
                .get::<PinnedRow>(body)
                .is_some_and(|row| row.rows == ["chair_sit_idle"])
        })
    });
    let body = goose(&mut sim).unwrap();
    let (_, contact) = stool_points(sim.world(), scout, RIGHT);
    assert_eq!(
        sim.world().get::<Life>(body).unwrap().claim.as_deref(),
        Some(RIGHT)
    );
    assert_contact(sim.world_mut(), body, contact);
    assert!(sim.world().get::<FurnitureUse>(scout).is_some());

    let at = sim.world().get::<BodyKinematics>(body).unwrap().pos;
    sim.teleport_player((at.x - 18.0, at.y));
    sim.step_n(base(), 8);
    assert_eq!(
        sim.world().resource::<InteractSelection>().of(scout),
        Some(InteractSelected {
            operation: InteractOperation::Talk,
            target: Some(body),
        })
    );
    sim.step(AgentAction {
        interact: true,
        interact_held: true,
        ..base()
    });
    // He talks from the stool, and keeps it.
    until(&mut sim, 1, |sim| {
        sim.world().resource::<ambition_platformer2d::conversation::ActiveConversation>().holds(body)
    });
    sim.step_n(base(), 30);
    assert_eq!(sim.world().get::<Life>(body).unwrap().claim.as_deref(), Some(RIGHT));
    assert!(sim.world().get::<FurnitureUse>(body).is_some());
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::dialog::DialogState>()
        .close();
    // He keeps his stool until two.
    sim.teleport_player((at.x + 180.0, at.y));
    until(&mut sim, 55, |sim| {
        sim.world()
            .resource::<Journeys>()
            .records
            .get(&id)
            .is_some_and(|record| record.room == MILLSTREAM)
    });
    assert_eq!(
        sim.world().get::<Life>(body).unwrap().facts.get("visited"),
        Some(&Value::Bool(true))
    );

    cross(&mut sim, MILLSTREAM);
    until(&mut sim, 86, |sim| {
        matches!(sim.world().resource::<AuthoredOccurrences>().whereabouts(&id), Some(OccurrenceWhereabouts::Placed { room, .. }) if room == MILLSTREAM)
            && goose(sim).is_some_and(|body| {
                (sim.world().get::<BodyKinematics>(body).unwrap().pos.x - bank_x).abs() < 12.0
            })
            && !sim.world().resource::<Journeys>().records.contains_key(&id)
    });
    let body = goose(&mut sim).unwrap();
    assert_eq!(sim.world().get::<SimId>(body), Some(&id));
}
