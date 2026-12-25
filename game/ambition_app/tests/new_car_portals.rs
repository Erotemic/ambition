//! A NEW CAR!'s portals, played headlessly in the Hall of Bosses' stage
//! (`hall_new_car_stage`): the authored room, the Rhai conductor
//! (`rhai/new_car.rhai`) and the engine's held pairs and portal physics.

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::portal::{extension::{HeldPortalOf, HeldPortalPairs}, PlacedPortal, PortalBodyTransited, PortalTransit};
use ambition_platformer2d::extension::{BodyRecords, sdk::{FieldRef, SchemaKey, Value}};
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;

const DRIVE: SchemaKey = SchemaKey::new("new_car", "new_car.drive", 1);
/// The stage's walls' faces: a wing (`make_specs.py` `STAGE_WING`) is past
/// each 16 px wall.
const WEST_FACE: f32 = 176.0;
const EAST_FACE: f32 = 1584.0;

/// The car's drive record, as `name=value` for the fields a trace reads.
fn drive(sim: &Platformer2dSimHarness, car: Entity) -> String {
    let Some(records) = sim.world().get::<BodyRecords>(car) else { return "no records".into() };
    let Some(record) = records.get(&DRIVE).cloned().or_else(|| {
        records.records().iter().find(|r| format!("{:?}", r.key).contains("drive")).map(|r| r.record.clone())
    }) else {
        return format!("no drive record in {:?}", records.records().iter().map(|r| &r.key).collect::<Vec<_>>());
    };
    [(1, "mode"), (3, "dir"), (8, "portal"), (9, "passed"), (31, "wall"), (33, "shape"), (34, "net"), (35, "caught"), (30, "wraps"), (46, "p_slot"), (47, "p_open"), (48, "p_seen"), (53, "tries")]
        .iter()
        .map(|(tag, name)| format!("{name}={}", match record.get(FieldRef(*tag - 1)).ok() {
            Some(Value::Text(t)) => t.to_string(),
            Some(v) => format!("{v:?}"),
            None => "-".into(),
        }))
        .collect::<Vec<_>>()
        .join(" ")
}

fn place_player(sim: &mut Platformer2dSimHarness, at: ae::Vec2) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel), PrimaryPlayerOnly>();
    let (mut clusters, mut model) = q.iter_mut(world).next().expect("the player");
    let mut clusters = clusters.as_clusters_mut();
    ae::movement::transit_body(&mut model, &mut clusters, at, ae::movement::TransitVelocity::Zero);
}

fn car_health_to(sim: &mut Platformer2dSimHarness, fraction: f32) {
    let world = sim.world_mut();
    let mut bosses = world.query::<(&BossConfig, &mut BodyHealth)>();
    let (_, mut health) = bosses.iter_mut(world).find(|(config, _)| config.behavior.id == "new_car").expect("the car");
    health.health.current = ((health.max() as f32) * fraction).ceil() as i32;
}

const STAGE: &str = "hall_new_car_stage";

fn stage() -> Platformer2dSimHarness {
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        // ⚠ The tolerant road falls back to the start room, which has no car.
        .with_required_start_room(STAGE);
    Platformer2dSimHarness::new_with_options(opts).expect("the car's stage builds headlessly")
}

fn untouchable_player(sim: &mut Platformer2dSimHarness) {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&mut BodyHealth, PrimaryPlayerOnly>();
    for mut health in q.iter_mut(world) {
        health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
    }
}

fn car(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world.query::<(Entity, &BossConfig)>().iter(world)
        .find_map(|(e, boss)| (boss.behavior.id == "new_car").then_some(e))
        .expect("the stage has its car")
}

/// One open end of the car's held pairs: slot, end index, place, normal.
#[derive(Clone, Debug, PartialEq)]
struct End {
    slot: u32,
    index: usize,
    at: ae::Vec2,
    normal: ae::Vec2,
    half_length: f32,
}

fn ends(sim: &Platformer2dSimHarness, car: Entity) -> Vec<End> {
    let Some(held) = sim.world().get::<HeldPortalPairs>(car) else { return Vec::new() };
    held.0.iter().flat_map(|record| {
        record.ends.iter().enumerate().filter_map(move |(index, end)| {
            sim.world().get::<PlacedPortal>(*end).map(|portal| End {
                slot: record.slot, index, at: portal.pos, normal: portal.normal, half_length: portal.half_length,
            })
        })
    }).collect()
}

/// The diagnosis trace: the car's body, its held ends and every crossing,
/// tick by tick. `cargo test ... new_car_portal_trace -- --ignored --nocapture`.
#[test]
#[ignore = "a diagnosis trace, not a check"]
fn new_car_portal_trace() {
    let mut sim = stage();
    untouchable_player(&mut sim);
    let car = car(&mut sim);
    let mut crossings = MessageCursor::<PortalBodyTransited>::default();
    let mut last_ends: Vec<End> = Vec::new();
    let mut last_drive = String::new();
    for tick in 0..5400 {
        // Phases: full health, then under two thirds (the leap), then the
        // enrage (the dive). The contestant moves from side to side.
        if tick == 1800 { car_health_to(&mut sim, 0.6); }
        if tick == 3600 { car_health_to(&mut sim, 0.2); }
        if tick % 500 == 250 {
            let x = if (tick / 500) % 2 == 0 { WEST_FACE + 284.0 } else { EAST_FACE - 284.0 };
            place_player(&mut sim, ae::Vec2::new(x, 700.0));
        }
        sim.step(AgentAction::default());
        let state = drive(&sim, car);
        if state != last_drive {
            println!("{tick:5} DRIVE {state}");
            last_drive = state;
        }
        let kin = *sim.world().get::<ae::BodyKinematics>(car).expect("the car's body");
        for event in crossings.read(sim.world().resource::<Messages<PortalBodyTransited>>()) {
            let who = if event.body == car { "CAR" } else { "other" };
            println!("{tick:5} TRANSIT {who} in {:?}->{:?} enter {:?} exit {:?} vel {:?} -> {:?}",
                event.transfer.entry_channel, event.transfer.exit_channel,
                event.transfer.enter.frame.origin, event.transfer.exit.frame.origin,
                event.transfer.entry_vel, event.transfer.exit_vel);
        }
        let now = ends(&sim, car);
        if now != last_ends {
            println!("{tick:5} car at ({:.0},{:.0}) vel ({:.0},{:.0}) ends {:?}", kin.pos.x, kin.pos.y, kin.vel.x, kin.vel.y,
                now.iter().map(|e| format!("s{}e{} ({:.0},{:.0}) n({:.1},{:.1}) h{:.0}", e.slot, e.index, e.at.x, e.at.y, e.normal.x, e.normal.y, e.half_length)).collect::<Vec<_>>());
            last_ends = now;
        }
        if let Some(held) = sim.world().get::<HeldPortalPairs>(car) {
            for record in &held.0 {
                if format!("{:?}", record.outcome) != "Open" {
                    println!("{tick:5} slot {} outcome {:?}", record.slot, record.outcome);
                }
            }
        }
        if tick % 60 == 0 {
            println!("{tick:5} car at ({:.0},{:.0}) vel ({:.0},{:.0})", kin.pos.x, kin.pos.y, kin.vel.x, kin.vel.y);
        }
    }
}


/// The car's own crossings, as the portal core made them.
#[derive(Default, Debug)]
struct Crossings {
    /// Out of a wall end, going right and going left.
    right: u32,
    left: u32,
    /// Up out of a floor end (the leap), down out of a ceiling end (the dive).
    up: u32,
    down: u32,
    /// Out of a wall end after falling into a floor end (the catch).
    caught: u32,
    /// Another body's crossing out of one of the car's pairs.
    visits: u32,
}

/// A fight through every phase: full health, under two thirds (the leap),
/// the enrage (the dive and its catch). The contestant stands on one side,
/// then the other.
fn fight(sim: &mut Platformer2dSimHarness, ticks: usize, mut each: impl FnMut(&mut Platformer2dSimHarness, usize, Entity)) {
    untouchable_player(sim);
    let car = car(sim);
    for tick in 0..ticks {
        if tick == 1800 { car_health_to(sim, 0.6); }
        if tick == 3600 { car_health_to(sim, 0.2); }
        if tick % 500 == 250 {
            let x = if (tick / 500) % 2 == 0 { WEST_FACE + 284.0 } else { EAST_FACE - 284.0 };
            place_player(sim, ae::Vec2::new(x, 700.0));
        }
        sim.step(AgentAction::default());
        each(sim, tick, car);
    }
}

/// ⭐ The car's pairs, through every phase of its fight:
/// - an end faces into the room (an end in a wall faces away from it, one
///   in the floor faces up, one over the floor faces down), and keeps its
///   normal for as long as it is held: a car that turns while its pair
///   lingers turned the pair's faces into the walls, and the renderer draws
///   no window seen from behind;
/// - the car goes through its pairs: walls both ways, up out of the floor,
///   down out of the ceiling, and out of the catch;
/// - it is never held still in a pair (it stuck in the portal jump's way out
///   for 16 s, falling in an opening as tall as itself).
#[test]
fn the_cars_pairs_face_the_room_and_it_goes_through_them() {
    let mut sim = stage();
    let mut normals: std::collections::BTreeMap<Entity, ae::Vec2> = Default::default();
    let mut faults: Vec<String> = Vec::new();
    let mut crossed = Crossings::default();
    let mut cursor = MessageCursor::<PortalBodyTransited>::default();
    let mut still = 0usize;
    let mut stuck = (0usize, 0usize, ae::Vec2::ZERO);
    fight(&mut sim, 5400, |sim, tick, car| {
        let world = sim.world_mut();
        let ends: Vec<(Entity, PlacedPortal)> = world.query::<(Entity, &HeldPortalOf, &PlacedPortal)>().iter(world)
            .filter(|(_, of, _)| of.0 == car).map(|(e, _, p)| (e, p.clone())).collect();
        for (end, portal) in &ends {
            let (at, n) = (portal.pos, portal.normal);
            let faces_in = if at.x < WEST_FACE + 44.0 { n.x > 0.5 } else if at.x > EAST_FACE - 44.0 { n.x < -0.5 }
                else if at.y > 600.0 { n.y < -0.5 } else { n.y > 0.5 };
            if !faces_in { faults.push(format!("{tick}: end at {at:?} faces {n:?}, not into the room")); }
            if let Some(was) = normals.insert(*end, n) {
                if was != n { faults.push(format!("{tick}: end at {at:?} turned from {was:?} to {n:?} while held")); }
            }
        }
        let held = |channel| ends.iter().find(|(_, p)| p.channel == channel).map(|(_, p)| p.clone());
        for event in cursor.read(sim.world().resource::<Messages<PortalBodyTransited>>()) {
            let Some(exit) = held(event.transfer.exit_channel) else { continue };
            if event.body != car { crossed.visits += 1; continue; }
            let from_floor = held(event.transfer.entry_channel).is_some_and(|entry| entry.normal.y < -0.5);
            match (exit.normal.x, exit.normal.y) {
                (x, _) if x > 0.5 && from_floor => crossed.caught += 1,
                (x, _) if x < -0.5 && from_floor => crossed.caught += 1,
                (x, _) if x > 0.5 => crossed.right += 1,
                (x, _) if x < -0.5 => crossed.left += 1,
                (_, y) if y < -0.5 => crossed.up += 1,
                _ => crossed.down += 1,
            }
        }
        let kin = *sim.world().get::<ae::BodyKinematics>(car).unwrap();
        let straddling = sim.world().get::<PortalTransit>(car).is_some();
        still = if straddling && kin.vel.length() < 1.0 { still + 1 } else { 0 };
        if still > stuck.0 { stuck = (still, tick, kin.pos); }
    });
    assert!(faults.is_empty(), "{} faults, first: {:?}", faults.len(), &faults[..faults.len().min(5)]);
    assert!(stuck.0 < 30, "the car was held still in a pair for {} ticks, until tick {} at {:?}", stuck.0, stuck.1, stuck.2);
    assert!(crossed.right > 0 && crossed.left > 0, "wall passes both ways: {crossed:?}");
    assert!(crossed.up > 0, "the leap came up out of the floor: {crossed:?}");
    assert!(crossed.down > 0, "the dive came down out of the ceiling: {crossed:?}");
    assert!(crossed.caught > 0, "the catch took the dive: {crossed:?}");
}

/// A portal of the room where the car's wall pair would open: the pair
/// fizzles (two portals never share a place), and the car brakes short of
/// the wall instead of driving at a way through that is not there. It
/// tries again a few times a charge, not every tick.
#[test]
fn a_wall_pair_that_fizzles_stops_the_car_short_of_the_wall() {
    use ambition_platformer2d::portal::{PortalChannel, PortalChannelColor};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    let mut sim = stage();
    untouchable_player(&mut sim);
    let car = car(&mut sim);
    let room = *sim.world().get::<InRoomInstance>(car).expect("the car is in its room");
    // Authored, so no gun is needed to keep them (a gun's portals close
    // with their gun); a pair of their own, so neither is the car's.
    for (index, at, normal) in [(250, ae::Vec2::new(WEST_FACE + 3.0, 670.0), ae::Vec2::X),
                                (251, ae::Vec2::new(EAST_FACE - 3.0, 670.0), -ae::Vec2::X)] {
        let portal = PlacedPortal::fixed(PortalChannel::Authored(PortalChannelColor::Indexed(index)), at, normal, 70.0).unwrap();
        sim.world_mut().spawn((portal, room));
    }
    let mut cursor = MessageCursor::<PortalBodyTransited>::default();
    let mut through = 0;
    let mut fizzles = 0;
    let mut was_fizzled = false;
    let mut out_of_room = None;
    for tick in 0..1500 {
        sim.step(AgentAction::default());
        through += cursor.read(sim.world().resource::<Messages<PortalBodyTransited>>()).filter(|e| e.body == car).count();
        let fizzled = sim.world().get::<HeldPortalPairs>(car)
            .is_some_and(|held| held.0.iter().any(|r| format!("{:?}", r.outcome) == "Fizzled"));
        if fizzled && !was_fizzled { fizzles += 1; }
        was_fizzled = fizzled;
        let kin = sim.world().get::<ae::BodyKinematics>(car).unwrap();
        let half = kin.size().x * 0.5;
        if kin.pos.x - half < WEST_FACE - 20.0 || kin.pos.x + half > EAST_FACE + 20.0 {
            let (pos, vel) = (kin.pos, kin.vel);
            out_of_room.get_or_insert_with(|| (tick, pos, vel, drive(&sim, car)));
        }
    }
    assert!(fizzles > 0, "precondition: the car's wall pair met the room's portal");
    assert_eq!(through, 0, "the car went through a pair that fizzled");
    assert!(out_of_room.is_none(), "the car drove into a wall: {out_of_room:?}");
    assert!(fizzles <= 12, "the car asked again and again ({fizzles} fizzles in 25 s)");
}

/// A totaled car holds no pair: whatever it had open closes.
#[test]
fn a_totaled_car_leaves_no_portal_open() {
    let mut sim = stage();
    untouchable_player(&mut sim);
    let car = car(&mut sim);
    let open = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world.query::<&HeldPortalOf>().iter(world).filter(|of| of.0 == car).count()
    };
    for _ in 0..1200 {
        sim.step(AgentAction::default());
        if open(&mut sim) > 0 { break; }
    }
    assert!(open(&mut sim) > 0, "precondition: the car opened a pair");
    car_health_to(&mut sim, 0.0);
    for _ in 0..180 {
        sim.step(AgentAction::default());
    }
    assert_eq!(open(&mut sim), 0, "a pair stayed open after the car was totaled");
}

/// The car's pairs and their crossings survive rewinds: a sync test over
/// its first wall passes.
#[test]
fn the_cars_wall_passes_replay_under_rewinds() {
    let opts = crate::common::sandbox_options()
        .with_timestep(TimestepMode::fixed_60hz())
        .with_required_start_room(STAGE)
        .with_sync_test_rollback_settings(4, 12);
    let mut sim = Platformer2dSimHarness::new_with_options(opts).expect("the car's stage builds headlessly");
    untouchable_player(&mut sim);
    sim.rebase_rollback_history().unwrap();
    let car = car(&mut sim);
    let mut cursor = MessageCursor::<PortalBodyTransited>::default();
    let mut through = 0;
    for _ in 0..700 {
        sim.step(AgentAction::default());
        through += cursor.read(sim.world().resource::<Messages<PortalBodyTransited>>()).filter(|e| e.body == car).count();
    }
    sim.rollback_health().unwrap();
    assert!(through > 0, "precondition: the car went through a wall pair under rewinds");
}
