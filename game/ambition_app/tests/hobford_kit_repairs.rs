#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim, reseat_quietly};
use ambition_platformer2d::actors::body::place::place_named;
use ambition_platformer2d::lives::life::{Life, Value};
use ambition_platformer2d::characters::actor::{CharacterForm, Landmark};
use ambition_platformer2d::combat::body_landmarks::{BodyLandmarks, LandmarkPose};
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::sprite_sheet::{
    SpriteContent, character::PinnedRow, prop_sheets::PropSheets,
};
use ambition_platformer2d::time::{DayClock, DayCycle};
use ambition_platformer2d::world::rooms::{RoomSet, live_room_spec_of};
use bevy::ecs::system::SystemState;
use bevy::prelude::{Entity, World};

const HOBFORD: &str = "intro_hobford";
const BENCH: &str = "kit_repair_bench";
const ROW: &str = "repair_receiver";
const KIT: &str = "npc_hobford_kit";

fn set_hour(world: &mut World, hour: f32) {
    let cycle = *world.resource::<DayCycle>();
    *world.resource_mut::<DayClock>() = DayClock::at_hour(&cycle, hour);
}

fn edit_hobford(
    world: &mut World,
    edit: impl FnOnce(&mut ambition_platformer2d::world::rooms::RoomSpec),
) {
    world
        .query::<&mut RoomSet>()
        .iter_mut(world)
        .find(|set| set.room_index_by_id(HOBFORD).is_some())
        .unwrap()
        .edit_room(HOBFORD, edit)
        .unwrap();
    reseat_quietly(world);
}

fn contacts(world: &World, kit: Entity) -> (Vec2, Vec2) {
    let room = live_room_spec_of(world, kit).unwrap();
    let bench = room.props.iter().find(|prop| prop.name == BENCH).unwrap();
    let frame = world
        .resource::<PropSheets>()
        .contact_frame(
            world.resource::<SpriteContent>(),
            &bench.kind,
            bench.draw,
            bench.size,
        )
        .unwrap();
    let point = |name| {
        bench.pos
            + Vec2::from_angle(bench.rotation_radians)
                .rotate(frame.point(name, [bench.flip_x, bench.flip_y]).unwrap())
    };
    (point("contact:approach"), point("contact:work"))
}

#[test]
fn kit_works_at_the_moved_bench_until_noon() {
    let mut sim = fixed_60hz_room_sim(HOBFORD);
    set_hour(sim.world_mut(), 7.0);
    sim.step_n(base(), 10);
    let kit = {
        let world = sim.world_mut();
        world
            .query::<(Entity, &CharacterForm)>()
            .iter(world)
            .find(|(_, form)| form.id() == KIT)
            .unwrap()
            .0
    };
    edit_hobford(sim.world_mut(), |room| {
        room.props
            .iter_mut()
            .find(|prop| prop.name == BENCH)
            .unwrap()
            .pos
            .x += 52.0;
    });
    let (approach, dial) = contacts(sim.world(), kit);
    let mut landmarks = SystemState::<BodyLandmarks>::new(sim.world_mut());
    set_hour(sim.world_mut(), 8.0);

    let mut closest_hand = f32::INFINITY;
    let mut returned = false;
    for tick in 0..2400 {
        // He is at his bench until noon.
        if tick == 1500 {
            assert!(closest_hand <= 5.0, "the hand missed the receiver dial by {closest_hand:.2} px");
            set_hour(sim.world_mut(), 11.95);
        }
        sim.step(base());
        let world = sim.world();
        let life = world.get::<Life>(kit).unwrap();
        let kin = world.get::<BodyKinematics>(kit).unwrap();
        if let Some(pin) = world.get::<PinnedRow>(kit).filter(|pin| pin.rows == [ROW]) {
            assert_eq!(life.claim.as_deref(), Some(BENCH));
            assert_eq!(kin.facing, (dial.x - approach.x).signum());
            assert!(Vec2::new(kin.pos.x, kin.aabb().max.y).distance(approach) < 12.0);
            let hand = landmarks
                .get(world)
                .unwrap()
                .in_world(
                    kit,
                    Landmark::HandNear,
                    LandmarkPose::Row {
                        chain: &[ROW],
                        elapsed_s: pin.elapsed,
                        looping: pin.looping,
                    },
                    kin,
                )
                .unwrap()
                .unwrap()
                + pin.world_offset;
            closest_hand = closest_hand.min(hand.distance(dial));
        }
        // At noon he leaves the bench, for Temper's or for his customers.
        if life.facts.get("morning_done") == Some(&Value::Bool(true)) && life.claim.is_none() && (kin.pos.x - approach.x).abs() > 12.0 {
            returned = true;
            break;
        }
    }
    assert!(
        returned,
        "Kit did not finish the repair and return: {:?}",
        sim.world().get::<Life>(kit)
    );

    edit_hobford(sim.world_mut(), |room| {
        room.props.retain(|prop| prop.name != BENCH)
    });
    // He comes back from Temper's, and the bench is gone.
    set_hour(sim.world_mut(), 14.0);
    for _ in 0..3600 {
        sim.step(base());
        let world = sim.world_mut();
        let mut lives = world.query::<(&CharacterForm, &Life)>();
        let Some((_, life)) = lives.iter(world).find(|(form, _)| form.id() == KIT) else { continue };
        if life.facts.get("absent:kit_repair_bench") == Some(&Value::Bool(true)) {
            assert_eq!(life.facts.get("afternoon_done"), Some(&Value::Bool(false)));
            assert!(life.claim.is_none());
            return;
        }
    }
    panic!("Kit does not find that the bench is gone");
}

#[test]
fn kit_comes_home_and_sleeps_in_the_rented_room() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    let mut sim = fixed_60hz_room_sim("hobford_rented_home");
    sim.world_mut().insert_resource(DormantJourneyPace(160));
    // The end of the night: he sleeps until five.
    set_hour(sim.world_mut(), 4.5);

    let mut rows = Vec::new();
    for _ in 0..2100 {
        sim.step(base());
        let world = sim.world_mut();
        let mut poses = world.query::<(&CharacterForm, &PinnedRow)>();
        let row = poses.iter(world).find(|(form, _)| form.id() == KIT).and_then(|(_, pin)| pin.rows.first());
        if let Some(row) = row.filter(|row| matches!(row.as_str(), "sleep_start" | "sleep" | "wake")) {
            if rows.last() != Some(row) {
                rows.push(row.clone());
            }
            if row == "wake" {
                break;
            }
        }
    }
    assert_eq!(rows, ["sleep_start", "sleep", "wake"]);
}

#[test]
fn widdershins_opens_the_office_after_the_survey_meeting() {
    use ambition_app::rl_sim::AmbitionSim as _;
    use ambition_platformer2d::actors::body::journey::{Journeys, canonical_occurrence};
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;

    let mut saved = ambition_platformer2d::session::AmbitionGameSaveData::default();
    saved.set_flag("intro_survey_meeting_ended", true);
    let opts = crate::common::fixed_60hz_room_options("hobford_town_office").with_save(saved);
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(opts).unwrap();
    sim.world_mut().insert_resource(DormantJourneyPace(160));
    let mut mayor = None;
    for _ in 0..90 {
        sim.step(base());
        if let Ok(id) = canonical_occurrence(sim.world_mut(), "npc_hobford_widdershins") {
            if sim.world().resource::<Journeys>().records.get(&id)
                .is_some_and(|journey| journey.room == "hobford_mayor_home")
            {
                mayor = Some(id);
                break;
            }
        }
    }
    let mayor = mayor.expect("the mayor is still traveling home before office hours");
    set_hour(sim.world_mut(), 9.0);
    let at_the_desk = |world: &mut World| {
        let mut residents = world.query::<(&CharacterForm, &BodyKinematics, &Life)>();
        residents.iter(world).any(|(form, body, life)| {
            form.id() == "npc_hobford_widdershins"
                && life.facts.get("office_hours") == Some(&Value::Bool(true))
                && (body.pos.x - 570.0).abs() < 12.0
        })
    };
    let arrived = (0..1200).any(|_| { sim.step(base()); at_the_desk(sim.world_mut()) });
    let journey = |sim: &ambition_app::Platformer2dSimHarness| sim.world().resource::<Journeys>().records.get(&mayor).cloned();
    assert!(arrived, "Widdershins did not arrive at the town office desk: {:?}", journey(&sim));

    // The room opens again on the mayor, who has the brain of the placement then. At
    // noon the mayor walks out.
    set_hour(sim.world_mut(), 11.0);
    crate::common::world::arrive_in(sim.app_mut(), HOBFORD);
    sim.step_n(base(), 30);
    crate::common::world::arrive_in(sim.app_mut(), "hobford_town_office");
    sim.step_n(base(), 60);
    assert!(at_the_desk(sim.world_mut()), "premise: at work at eleven");
    set_hour(sim.world_mut(), 12.1);
    let gone = (0..1800).any(|_| {
        sim.step(base());
        let world = sim.world_mut();
        !world.query::<&CharacterForm>().iter(world).any(|form| form.id() == "npc_hobford_widdershins")
    });
    assert!(gone, "the mayor stays in the office: {:?}", journey(&sim));
}

#[test]
fn kit_checks_in_with_temper_and_returns_to_the_shop() {
    use ambition_platformer2d::actors::body::journey::Journeys;
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::platformer::sim_id::SimId;
    use crate::common::walk::the_player;

    const SUPPLIER: &str = "hobford_gate_goods";
    let mut sim = fixed_60hz_room_sim(HOBFORD);
    set_hour(sim.world_mut(), 12.0);
    sim.step_n(base(), 10);
    let id = {
        let world = sim.world_mut();
        let mut cast = world.query::<(&SimId, &CharacterForm)>();
        cast.iter(world).find(|(_, form)| form.id() == KIT).unwrap().0.clone()
    };
    assert_eq!(sim.world().resource::<Journeys>().records[&id].place, "@temper_trade_counter");
    let scout = the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(sim.app_mut(), scout, PlayerSlot(0), SUPPLIER);
    let mut left_the_shop = false;
    for _ in 0..4800 {
        sim.step(base());
        let world = sim.world();
        if world.resource::<Journeys>().records.get(&id)
            .is_some_and(|journey| journey.room == HOBFORD && journey.place == "@kit_repair_pickup")
        {
            left_the_shop = true;
            break;
        }
    }
    assert!(left_the_shop, "Kit did not start the return trip: {:?}", sim.world().resource::<Journeys>().records.get(&id));
    let scout = the_player(sim.world_mut());
    crate::neighbor_prefetch_prepares_rooms::cross(sim.app_mut(), scout, PlayerSlot(0), HOBFORD);
    for _ in 0..4500 {
        sim.step(base());
        let world = sim.world_mut();
        let mut cast = world.query::<(Entity, &SimId, &BodyKinematics, &Life)>();
        if cast.iter(world).any(|(body, who, motion, life)| {
            who == &id
                && life.facts.get("parts_checked") == Some(&Value::Bool(true))
                && live_room_spec_of(world, body).filter(|room| room.id == HOBFORD)
                    .and_then(|room| place_named(room, "@kit_repair_pickup", motion.pos))
                    .is_some_and(|pickup| pickup.distance(Vec2::new(motion.pos.x, motion.aabb().max.y)) < 16.0)
        }) {
            return;
        }
    }
    panic!("Kit did not reach the repair shop: {:?}", sim.world().resource::<Journeys>().records.get(&id));
}
