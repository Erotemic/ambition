//! The Inugami's chase (`docs/planning/game/wolfenstein-fight-and-aura.md`),
//! run on foot by three runners: a clean one arrives, one who makes two
//! mistakes arrives hurt, and one who stops is caught. On each tick the head
//! is on its route, and the camera shows more of the way ahead than of the way
//! behind, with the front of his face in the picture.
#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_content::bosses::inugami::{conductor_record, Conductor, INUGAMI_ID};
use ambition_content::bosses::wolfenstein::WOLFENSTEIN_ID;
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::*;

const ROOM: &str = "castle_godwin_throne";
/// The way west starts under the shaft's first ledge (1088).
const UNDER: f32 = 1100.0;
const FINAL_HALL_EAST: f32 = 1600.0;

struct Run {
    bites: u32,
    blows: u32,
    seconds: f32,
    arrived: bool,
    /// The boards on its way still whole at the end.
    boards: Vec<String>,
    /// The least of his face in the picture on each way of the route.
    least_face: Vec<(ae::Vec2, f32)>,
}

fn boss(sim: &mut Platformer2dSimHarness, id: &str) -> Entity {
    let world = sim.world_mut();
    world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, config)| config.behavior.id == id).map(|(e, _)| e).expect("the boss")
}

fn wound(sim: &mut Platformer2dSimHarness, id: &str, share: f32) {
    let entity = boss(sim, id);
    let mut health = sim.world_mut().get_mut::<BodyHealth>(entity).expect("health");
    health.health.current = (health.max() as f32 * share).ceil() as i32;
}

fn state(sim: &mut Platformer2dSimHarness) -> (Option<Conductor>, ae::Vec2) {
    let head = boss(sim, INUGAMI_ID);
    (conductor_record(sim.world(), head), sim.world().get::<ae::BodyKinematics>(head).expect("a body").pos)
}

fn until(sim: &mut Platformer2dSimHarness, seconds: usize, what: &str, done: impl Fn(&Conductor) -> bool) {
    for _ in 0..60 * seconds {
        sim.step(AgentAction::default());
        if state(sim).0.is_some_and(|c| done(&c)) {
            return;
        }
    }
    panic!("waited {seconds} s for {what}");
}

fn solid_at(sim: &mut Platformer2dSimHarness, p: ae::Vec2) -> bool {
    let world = sim.world_mut();
    let mut rooms = world.query::<&ae::RoomGeometry>();
    rooms.iter(world).any(|room| room.0.blocks.iter().any(|b| {
        p.x > b.aabb.min.x && p.x < b.aabb.max.x && p.y > b.aabb.min.y && p.y < b.aabb.max.y
    }))
}

/// What a body can stand on under `p`, no more than `deep` down: stone, a
/// platform, or a board that still holds.
fn footing_at(sim: &mut Platformer2dSimHarness, p: ae::Vec2, deep: f32) -> bool {
    let under = |b: ae::Aabb| p.x > b.min.x && p.x < b.max.x && b.min.y >= p.y - 6.0 && b.min.y <= p.y + deep;
    let world = sim.world_mut();
    if world.query::<&ae::RoomGeometry>().iter(world).any(|room| room.0.blocks.iter().any(|b| under(b.aabb))) {
        return true;
    }
    world.query::<(&ambition_platformer2d::breakables::BreakableFeature, &ae::CenteredAabb)>()
        .iter(world).any(|(board, at)| !board.broken() && under(at.aabb()))
}

/// Run the chase on foot. `stops`: at these x's on the way (the way east, or
/// the way west when `.1`), stand still for this many seconds.
fn run(stops: &[(f32, bool, f32)], budget_s: f32) -> Run {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).expect("the throne room builds");
    let body = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).expect("the player")
    };
    let full = sim.world().get::<BodyHealth>(body).expect("health").health.current;
    let heal = |sim: &mut Platformer2dSimHarness| {
        let mut health = sim.world_mut().get_mut::<BodyHealth>(body).expect("health");
        let lost = full - health.health.current;
        health.health.current = full;
        lost
    };
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    wound(&mut sim, WOLFENSTEIN_ID, 0.0);
    until(&mut sim, 16, "the head to rise", |c| c.woke());
    sim.teleport_player((7180.0, 808.0));
    wound(&mut sim, INUGAMI_ID, 0.45);
    until(&mut sim, 10, "the hunt", |c| c.running());
    heal(&mut sim);

    let route: Vec<ae::Vec2> = {
        let world = sim.world_mut();
        let specs = world.query::<&ambition_platformer2d::world::rooms::LiveRoomDefinition>().iter(world)
            .find_map(|room| room.spec().kinematic_paths.iter().find(|p| p.matches_id(INUGAMI_ID)).map(|p| p.path.points.clone()));
        specs.expect("the room authors the hunt's route")
    };
    let mut out = Run { bites: 0, blows: 0, seconds: 0.0, arrived: false, boards: Vec::new(), least_face: Vec::new() };
    let mut waited = vec![0.0_f32; stops.len()];
    let mut last_bite: Option<f32> = None;
    let mut hold_jump = 0;
    let mut closest: f32 = f32::MAX;
    // The way both run on (the route's), for how long, and the least of his
    // face in the picture on each way.
    let mut stretch = (ae::Vec2::ZERO, 0.0_f32);
    let mut least_face: Vec<(ae::Vec2, f32)> = Vec::new();
    for tick in 0..(budget_s * 60.0) as usize {
        let kin = *sim.world().get::<ae::BodyKinematics>(body).expect("a body");
        let west = kin.pos.y > UNDER;
        let dir = if west { -1.0 } else { 1.0 };
        let stand = stops.iter().zip(waited.iter_mut()).any(|((x, on_west, long), waited)| {
            let there = *on_west == west && (kin.pos.x - x) * dir >= 0.0 && *waited < *long;
            if there {
                *waited += 1.0 / 60.0;
            }
            there
        });
        // A strike just ahead: ease off and let it land.
        let stand = stand || state(&mut sim).0.is_some_and(|c| {
            c.set_off && c.run_bolt.is_some() && (0.0..95.0).contains(&((c.run_bolt_x - kin.pos.x) * dir))
        });
        let foot = kin.pos + ae::Vec2::new(dir * 70.0, kin.size().y * 0.5 - 12.0);
        // Over stone in the way, off the last of the footing (a drop of one
        // step of the passage is run off), and up to a platform or a stone's
        // step ahead.
        let feet = kin.pos + ae::Vec2::new(0.0, kin.size().y * 0.5);
        let standing = kin.vel.y.abs() < 1.0;
        let wall = solid_at(&mut sim, foot);
        let edge = !footing_at(&mut sim, feet + ae::Vec2::new(dir * 12.0, 0.0), 60.0)
            && !(west && kin.pos.x < 2620.0) && kin.pos.x < 9800.0;
        let step_up = (3..6).any(|up| footing_at(&mut sim, feet + ae::Vec2::new(dir * 60.0, -(up as f32) * 16.0), 4.0));
        let jump = hold_jump == 0 && !stand && (wall || (standing && (edge || step_up)));
        hold_jump = if jump { 22 } else { (hold_jump as i32 - 1).max(0) };
        sim.step(AgentAction { move_x: if stand { 0.0 } else { dir }, jump, jump_held: hold_jump > 0, ..AgentAction::default() });
        out.blows += u32::from(heal(&mut sim) > 0);
        let (c, head) = state(&mut sim);
        let c = c.expect("a conductor");
        out.bites += u32::from(c.bitten.is_some_and(|now| last_bite.is_none_or(|before| now < before)));
        last_bite = c.bitten;
        out.seconds = tick as f32 / 60.0;
        if tick % 120 == 0 {
            println!("{:>5.1}s runner ({:>6.0},{:>5.0}) head ({:>6.0},{:>5.0}) route {:>6.0}/{:>6.0} bites {} blows {}",
                out.seconds, kin.pos.x, kin.pos.y, head.x, head.y, c.run_head, c.run_you, out.bites, out.blows);
        }
        if c.arrived {
            out.arrived = true;
            break;
        }
        if c.set_off && c.run_head > 700.0 {
            let off = route.windows(2).map(|leg| {
                let along = ((head - leg[0]).dot(leg[1] - leg[0]) / (leg[1] - leg[0]).length_squared()).clamp(0.0, 1.0);
                head.distance(leg[0] + (leg[1] - leg[0]) * along)
            }).fold(f32::MAX, f32::min);
            assert!(off < 24.0, "the head left its route by {off:.0} px at {head}");
            closest = closest.min(c.run_you - c.run_head);
        }
        let way = |s: f32| {
            let mut start = 0.0;
            route.windows(2).map(|leg| (leg[1] - leg[0]).normalize()).zip(route.windows(2).map(|leg| {
                start += leg[0].distance(leg[1]);
                start
            })).find(|(_, end)| s <= *end).map_or(ae::Vec2::X * dir, |(way, _)| way.round())
        };
        let on = way(c.run_you);
        stretch = if c.set_off && on == way(c.run_head) && on == stretch.0 { (on, stretch.1 + 1.0 / 60.0) } else { (on, 0.0) };
        // A fall is over sooner than a run.
        if stretch.1 > if on.y.abs() > 0.5 { 0.5 } else { 2.0 } {
            let head_id = boss(&mut sim, INUGAMI_ID);
            let reach = sim.world().get::<ae::BodyKinematics>(head_id).expect("a body").size().x * 0.5;
            let world = sim.world_mut();
            let view = ambition_platformer2d::sim_view::the_only_view(world);
            let snap = &world.get::<ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraSnapshot>(view)
                .and_then(|s| s.frame()).expect("a camera frame").snapshot;
            let half = snap.visible_view.dot(on.abs()) * 0.5;
            let face = half + (head + on * reach - snap.center_world).dot(on);
            match least_face.iter_mut().find(|(at, _)| *at == on) {
                Some((_, least)) => *least = least.min(face),
                None => least_face.push((on, face)),
            }
        }
        // The view has turned once the runner is well into a stretch.
        if (!west && (8700.0..9300.0).contains(&kin.pos.x)) || (west && (2400.0..9200.0).contains(&kin.pos.x)) {
            let world = sim.world_mut();
            let view = ambition_platformer2d::sim_view::the_only_view(world);
            let snap = &world.get::<ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraSnapshot>(view)
                .and_then(|s| s.frame()).expect("a camera frame").snapshot;
            let lead = (snap.center_world.x - kin.pos.x) * dir;
            let half = snap.visible_view.x * 0.5;
            assert!(half + lead > (half - lead) * 1.4, "at {:?} the view shows {:.0} px ahead and {:.0} behind", kin.pos, half + lead, half - lead);
        }
    }
    let world = sim.world_mut();
    out.least_face = least_face;
    out.boards = world.query::<(&ambition_platformer2d::combat::components::FeatureId, &ambition_platformer2d::breakables::BreakableFeature)>()
        .iter(world).filter(|(id, board)| id.as_str().contains("boards") && !board.broken()).map(|(id, _)| id.as_str().to_string()).collect();
    println!("boards whole {:?}; least of his face in the picture {:?}", out.boards, out.least_face);
    println!("arrived {} in {:.1} s, bites {}, blows {}, nearest {closest:.0}", out.arrived, out.seconds, out.bites, out.blows);
    out
}

#[test]
#[ignore = "dev check: run when you change the Inugami's chase or its route"]
fn a_clean_runner_arrives_unbitten() {
    let run = run(&[], 75.0);
    assert!(run.arrived && run.bites == 0, "bites {}", run.bites);
    assert!(run.boards.is_empty(), "the head goes through the boards, and left {:?} whole", run.boards);
    assert!(run.least_face.len() == 3 && run.least_face.iter().all(|(_, px)| *px >= 100.0), "his face in the picture: {:?}", run.least_face);
}

#[test]
#[ignore = "dev check: run when you change the Inugami's chase or its route"]
fn a_runner_who_makes_two_mistakes_arrives_hurt() {
    let run = run(&[(8560.0, false, 3.0), (6150.0, true, 3.0)], 90.0);
    assert!(run.arrived && run.blows > 0, "arrived {}, blows {}", run.arrived, run.blows);
}

#[test]
#[ignore = "dev check: run when you change the Inugami's chase or its route"]
fn a_runner_who_stops_is_caught() {
    let run = run(&[(8560.0, false, 60.0)], 20.0);
    assert!(!run.arrived && run.bites >= 3 && run.blows >= 2, "bites {}, blows {}", run.bites, run.blows);
}

/// A death in the hunt opens the next try at the break-out: the man is down,
/// the head is up and through its first phase, and it hunts again in seconds.
#[test]
#[ignore = "dev check: run when you change the Inugami's chase or its route"]
fn a_death_in_the_hunt_starts_the_next_try_at_the_break_out() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).expect("the throne room builds");
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    wound(&mut sim, WOLFENSTEIN_ID, 0.0);
    until(&mut sim, 16, "the head to rise", |c| c.woke());
    sim.teleport_player((7000.0, 808.0));
    wound(&mut sim, INUGAMI_ID, 0.45);
    until(&mut sim, 10, "the hunt", |c| c.running());
    crate::death_restores_the_checkpoint::die(&mut sim);
    let alive = |sim: &mut Platformer2dSimHarness, id: &str| {
        let entity = boss(sim, id);
        sim.world().get::<BodyHealth>(entity).expect("health").health.current
    };
    assert_eq!(alive(&mut sim, WOLFENSTEIN_ID), 0, "the man stays down");
    let head = alive(&mut sim, INUGAMI_ID);
    assert!(head > 0 && head <= 24, "the head is past its first phase, at {head}");
    until(&mut sim, 6, "the hunt again", |c| c.running());
}
