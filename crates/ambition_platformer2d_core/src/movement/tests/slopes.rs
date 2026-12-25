//! A walking body on a slope: up, down and over a crest with no tick in the
//! air, landing on one from a fall, passing one from below, and dropping
//! through one (`crate::walkable_lines`).

use super::super::*;
use super::{step_scratch, test_world};
use crate::body_clusters::BodyClusterScratch;
use crate::test_support::update_player_with_tuning_clusters;
use crate::AbilitySet;
use crate::world::SurfaceChain;
use crate::{AabbExt, LocalAxes, Vec2, World};

const DOWN: Vec2 = Vec2::new(0.0, 1.0);

/// The test world's floor (its top at 852), and on it a ramp at 27 degrees
/// from x 400 up 150 to a landing at x 700, and down again on the far side
/// at 45 degrees to the floor.
fn ramp_world() -> World {
    let mut world = test_world();
    world.chains.push(SurfaceChain::open(
        "ramp",
        vec![
            Vec2::new(300.0, 852.0),
            Vec2::new(400.0, 852.0),
            Vec2::new(700.0, 702.0),
            Vec2::new(900.0, 702.0),
            Vec2::new(1050.0, 852.0),
            Vec2::new(1200.0, 852.0),
        ],
    ));
    world
}

fn jump(axis_y: f32, pressed: bool) -> InputState {
    InputState {
        axes: LocalAxes::new(0.0, axis_y),
        movement: ActionEdges::EMPTY.with(MovementAction::Jump, Edge { pressed, held: true, released: false }),
        ..Default::default()
    }
}

fn walk(dir: f32) -> InputState {
    InputState {
        axes: LocalAxes::new(dir, 0.0),
        ..Default::default()
    }
}

fn feet(scratch: &BodyClusterScratch) -> f32 {
    scratch.kinematics.aabb().feet_coord(DOWN)
}

fn standing_body(x: f32) -> BodyClusterScratch {
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(x, 852.0 - 30.0), AbilitySet::sandbox_all());
    let world = ramp_world();
    for _ in 0..30 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground, "the body settles on the floor");
    scratch
}

#[test]
fn a_body_walks_over_the_ramp_and_back_with_no_tick_in_the_air() {
    let world = ramp_world();
    let mut scratch = standing_body(250.0);
    let mut highest = f32::MAX;
    for (dir, ticks) in [(1.0, 240), (-1.0, 240)] {
        for tick in 0..ticks {
            let events = step_scratch(&world, &mut scratch, walk(dir));
            assert!(
                scratch.ground.on_ground,
                "in the air on tick {tick} walking {dir} at {:?} (feet {})",
                scratch.kinematics.pos,
                feet(&scratch)
            );
            assert!(
                !matches!(events.ground_contact, GroundContactTransition::Landed { .. }),
                "a landing on tick {tick} walking {dir} at {:?}",
                scratch.kinematics.pos
            );
            highest = highest.min(feet(&scratch));
        }
    }
    assert!((highest - 702.0).abs() < 0.5, "the body reached the top of the ramp (feet {highest})");
}

#[test]
fn a_falling_body_lands_on_a_ramp_once_and_stays() {
    let world = ramp_world();
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(550.0, 400.0), AbilitySet::sandbox_all());
    let mut landings = 0;
    for _ in 0..120 {
        let events = step_scratch(&world, &mut scratch, InputState::default());
        if matches!(events.ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
    }
    assert_eq!(landings, 1);
    // Centred at 550, the box's uphill edge is at 564: the line there is at
    // 852 - (564 - 400) / 2.
    let at_edge = 852.0 - (550.0 + scratch.kinematics.size().x * 0.5 - 400.0) / 2.0;
    assert!((feet(&scratch) - at_edge).abs() < 0.5, "feet {} on the line {at_edge}", feet(&scratch));
}

#[test]
fn open_grades_only_stop_falls_at_walkable_angles() {
    for angle in [45.0_f32, 55.0, 65.0] {
        for drift in [Vec2::ZERO, Vec2::new(0.5, -0.5)] {
            let mut world = test_world();
            let rise = 300.0 * angle.to_radians().tan();
            let mut ramp = SurfaceChain::open(
                "ramp",
                vec![Vec2::new(400.0, 740.0), Vec2::new(700.0, 740.0 - rise)],
            );
            ramp.boarding = crate::world::Boarding::Up;
            world.chains.push(ramp);
            let mut scratch = BodyClusterScratch::new_with_abilities(
                Vec2::new(550.0, 180.0), AbilitySet::sandbox_all(),
            );
            for tick in 0..120 {
                if drift != Vec2::ZERO {
                    moved_ramp(&mut world, drift);
                }
                step_scratch(&world, &mut scratch, InputState::default());
                if scratch.ground.on_ground {
                    assert_eq!(feet(&scratch) < 800.0, angle == 45.0, "{angle}°, drift {drift:?}, tick {tick}");
                    break;
                }
                assert!(scratch.kinematics.vel.y > 0.0, "{angle}° arrested a fall at tick {tick}");
            }
            assert!(scratch.ground.on_ground, "{angle}°, drift {drift:?}: the body must land");
        }
    }
}

#[test]
fn walking_tangent_to_a_solid_grade_does_not_hit_its_side() {
    let mut world = test_world();
    world.chains.push(SurfaceChain::solid("ramp", vec![
        Vec2::new(490.0, 724.0), Vec2::new(700.0, 514.0), Vec2::new(700.0, 724.0),
    ]));
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::sandbox_all());
    body.kinematics.canonical_size = Vec2::new(28.0, 20.0);
    body.ground.on_ground = true;
    for dir in [1.0, -1.0] {
        body.kinematics.vel = Vec2::X * 200.0 * dir;
        let start = body.kinematics.pos;
        let events = step_scratch(&world, &mut body, walk(dir));
        let step = body.kinematics.pos - start;
        assert!(step.x * dir > 1.0, "{dir}: {step:?}, {:?}", events.contacts);
        assert!((step.x + step.y).abs() < 0.01, "expected tangent motion, got {step:?}");
        assert!(body.ground.on_ground && !body.wall.on_wall);
    }
}

#[test]
fn a_grounded_diagonal_sweep_meets_a_ceiling_lip_between_its_endpoints() {
    let mut world = test_world();
    world.chains.push(SurfaceChain::open("ramp", vec![
        Vec2::new(490.0, 724.0), Vec2::new(700.0, 514.0),
    ]));
    world.blocks.push(crate::Block::solid("lip", Vec2::new(586.0, 576.0), Vec2::new(3.0, 2.0)));
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::sandbox_all());
    body.kinematics.canonical_size = Vec2::new(28.0, 20.0);
    body.kinematics.vel = Vec2::X * 360.0;
    body.ground.on_ground = true;
    let mut tuning = crate::test_support::TEST_TUNING;
    tuning.base.max_run_speed = 360.0;
    let mut sample = crate::SweepSample::default();
    let (model, mut clusters) = body.parts();
    clusters.sweep = Some(&mut sample);
    let events = update_player_with_tuning_clusters(&world, model, &mut clusters, walk(1.0), 1.0 / 60.0, tuning);
    assert!((body.kinematics.pos - Vec2::new(602.0, 588.0)).length() < 0.01, "{:?}", body.kinematics.pos);
    let (attempt, until) = sample.travel.line(sample.prev, sample.curr).unwrap();
    assert!((attempt - Vec2::new(6.0, -6.0)).length() < 0.01 && (until - 1.0 / 3.0).abs() < 0.01);
    assert!(events.contacts.iter().any(|contact|
        contact.kind == crate::collision_semantics::ContactKind::Head && (contact.toi - 1.0 / 3.0).abs() < 0.01
    ));
    assert!(body.ground.on_ground);
}

#[test]
fn a_compound_hill_remains_walkable_both_ways_and_an_exposed_step_blocks() {
    let points = [
        Vec2::new(400.0, 852.0), Vec2::new(520.0, 732.0), Vec2::new(620.0, 832.0),
        Vec2::new(720.0, 732.0), Vec2::new(840.0, 852.0),
    ];
    for solid in [false, true] {
        let mut world = test_world();
        if solid {
            world.chains.push(SurfaceChain::solid("left hill", vec![
                points[0], points[1], points[2], Vec2::new(620.0, 852.0),
            ]));
            world.chains.push(SurfaceChain::solid("right hill", vec![
                Vec2::new(620.0, 852.0), points[2], points[3], points[4],
            ]));
        } else {
            world.chains.push(SurfaceChain::open("compound hill", points.to_vec()));
        }
        world.blocks.push(crate::Block::solid("step", Vec2::new(930.0, 812.0), Vec2::new(70.0, 40.0)));
        let mut body = standing_body(350.0);
        for direction in [1.0, -1.0] {
            let mut saw_valley = false;
            for _ in 0..210 {
                step_scratch(&world, &mut body, walk(direction));
                assert!(body.ground.on_ground, "solid={solid}, direction={direction}: {:?}", body.kinematics.pos);
                if (body.kinematics.pos.x - 620.0).abs() < 4.0 {
                    saw_valley |= feet(&body) > 810.0;
                }
                if direction < 0.0 && body.kinematics.pos.x < 350.0 {
                    break;
                }
            }
            assert!(saw_valley, "solid={solid}, direction={direction}: {:?}", body.kinematics.pos);
            if direction > 0.0 {
                assert!((body.kinematics.aabb().max.x - 930.0).abs() < 0.01);
                assert!((feet(&body) - 852.0).abs() < 0.01);
            } else {
                assert!(body.kinematics.pos.x < 350.0);
            }
        }
    }
}

#[test]
fn a_remote_grade_does_not_change_a_flat_walk() {
    let flat = test_world();
    let mut mixed = flat.clone();
    mixed.chains.push(SurfaceChain::open("other grade", vec![
        Vec2::new(1000.0, 852.0), Vec2::new(1300.0, 552.0),
    ]));
    let mut plain = standing_body(200.0);
    let mut beside_hill = plain.clone();
    for tick in 0..100 {
        let input = walk(if tick < 50 { 1.0 } else { -1.0 });
        let plain_contacts = step_scratch(&flat, &mut plain, input).contacts;
        let mixed_contacts = step_scratch(&mixed, &mut beside_hill, input).contacts;
        assert_eq!(plain.kinematics, beside_hill.kinematics);
        assert_eq!(plain_contacts.as_slice(), mixed_contacts.as_slice());
    }
}

#[test]
fn a_jump_under_the_ramp_passes_up_through_it_and_lands_on_it() {
    let world = ramp_world();
    // Under the middle of the ramp, standing on the floor.
    let mut scratch = standing_body(560.0);
    step_scratch(&world, &mut scratch, jump(0.0, true));
    let held = jump(0.0, false);
    let mut on_ramp = false;
    for _ in 0..90 {
        step_scratch(&world, &mut scratch, held);
        if scratch.ground.on_ground && feet(&scratch) < 840.0 {
            on_ramp = true;
            break;
        }
    }
    assert!(on_ramp, "the body jumped up through the ramp and landed on it (feet {})", feet(&scratch));
}

/// The ramp as the top of a hill: the earth under it is drawn, so no body goes
/// into it. The control is the same flight at the ramp that is a line.
#[test]
fn no_body_flies_or_drops_into_the_earth_of_a_hill() {
    let deepest = |filled: bool, drive: &dyn Fn(usize, &mut BodyClusterScratch) -> InputState| {
        let mut world = ramp_world();
        world.chains.last_mut().unwrap().filled = filled;
        let mut scratch = standing_body(380.0);
        let mut deepest = f32::MIN;
        for tick in 0..90 {
            let input = drive(tick, &mut scratch);
            step_scratch(&world, &mut scratch, input);
            // How far the feet are under the ramp at the uphill corner.
            let corner = scratch.kinematics.aabb().max.x.clamp(400.0, 700.0);
            deepest = deepest.max(feet(&scratch) - (852.0 - (corner - 400.0) * 0.5));
        }
        (deepest, scratch.kinematics.pos.x)
    };
    // A flight that rises more slowly than the hill.
    let fly = |_: usize, body: &mut BodyClusterScratch| {
        body.flight.fly_enabled = true;
        body.kinematics.vel = Vec2::new(300.0, -40.0);
        InputState::default()
    };
    let (depth, x) = deepest(true, &fly);
    assert!(depth < 1.0, "the flight went {depth} into the hill");
    assert!(x > 650.0, "the hill took the speed of the flight: at x {x}");
    let (through, _) = deepest(false, &fly);
    assert!(through > 30.0, "control: a line is passed ({through})");
    // Down and jump on the slope.
    let drop = |tick: usize, _: &mut BodyClusterScratch| if tick < 40 { walk(1.0) } else { jump(1.0, tick == 45) };
    let (depth, _) = deepest(true, &drop);
    assert!(depth < 3.0, "the drop went {depth} into the hill");
}

#[test]
fn a_drop_through_leaves_the_ramp() {
    let world = ramp_world();
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(550.0, 600.0), AbilitySet::sandbox_all());
    for _ in 0..60 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    let on_ramp = feet(&scratch);
    assert!(scratch.ground.on_ground && on_ramp < 840.0);
    step_scratch(&world, &mut scratch, jump(1.0, true));
    for _ in 0..60 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!((feet(&scratch) - 852.0).abs() < 0.5, "the body dropped through to the floor (feet {})", feet(&scratch));
}

/// A stair beside a street: it rises to the LEFT from its foot at x 900, and
/// its boarding is `Up`.
fn street_with_stair() -> World {
    let mut world = test_world();
    let mut stair = SurfaceChain::open("stair", vec![Vec2::new(450.0, 702.0), Vec2::new(600.0, 702.0), Vec2::new(900.0, 852.0)]);
    stair.boarding = crate::world::Boarding::Up;
    world.chains.push(stair);
    world
}

fn walk_up(dir: f32) -> InputState {
    InputState {
        axes: LocalAxes::new(dir, -1.0),
        ..Default::default()
    }
}

#[test]
fn a_body_walks_the_street_past_the_foot_of_a_stair() {
    let world = street_with_stair();
    let mut scratch = standing_body(1100.0);
    for _ in 0..180 {
        step_scratch(&world, &mut scratch, walk(-1.0));
        assert!((feet(&scratch) - 852.0).abs() < 0.5, "the body left the street at {:?}", scratch.kinematics.pos);
    }
    assert!(scratch.kinematics.pos.x < 600.0, "it walked past the stair ({:?})", scratch.kinematics.pos);
}

#[test]
fn a_body_that_holds_up_climbs_the_stair_and_walks_down_it_again() {
    let world = street_with_stair();
    let mut scratch = standing_body(1000.0);
    while scratch.kinematics.pos.x > 520.0 {
        step_scratch(&world, &mut scratch, walk_up(-1.0));
        assert!(scratch.ground.on_ground, "in the air at {:?}", scratch.kinematics.pos);
    }
    assert!((feet(&scratch) - 702.0).abs() < 1.0, "it climbed to the top (feet {})", feet(&scratch));
    let mut landings = 0;
    for _ in 0..180 {
        let events = step_scratch(&world, &mut scratch, walk(1.0));
        assert!(scratch.ground.on_ground, "in the air at {:?}", scratch.kinematics.pos);
        if matches!(events.ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
    }
    assert_eq!(landings, 0);
    assert!((feet(&scratch) - 852.0).abs() < 0.5 && scratch.kinematics.pos.x > 900.0, "{:?}", scratch.kinematics.pos);
}

/// A switchback: flight 1 rises to the left from the foot at x 900 to a
/// landing at 568..632 (one chain), and flight 2 rises to the right from the
/// landing to a top at 760..860 (boarding `Up`).
fn switchback() -> World {
    let mut world = test_world();
    world.chains.push(SurfaceChain::open(
        "landing and flight 1",
        vec![Vec2::new(568.0, 772.0), Vec2::new(632.0, 772.0), Vec2::new(792.0, 852.0)],
    ));
    let mut flight_2 = SurfaceChain::open(
        "flight 2 and the top",
        vec![Vec2::new(600.0, 772.0), Vec2::new(760.0, 692.0), Vec2::new(860.0, 692.0)],
    );
    flight_2.boarding = crate::world::Boarding::Up;
    world.chains.push(flight_2);
    world
}

#[test]
fn a_switchback_is_climbed_holding_up_and_walked_down_without() {
    let world = switchback();
    let mut scratch = standing_body(850.0);
    // Up flight 1 to the landing, then, turning there, up flight 2.
    let mut ticks = 0;
    while scratch.kinematics.pos.x > 590.0 {
        step_scratch(&world, &mut scratch, walk_up(-1.0));
        ticks += 1;
        assert!(ticks < 300 && scratch.ground.on_ground, "lost on flight 1 at {:?}", scratch.kinematics.pos);
    }
    assert!((feet(&scratch) - 772.0).abs() < 1.0, "on the landing (feet {})", feet(&scratch));
    for _ in 0..300 {
        if scratch.kinematics.pos.x >= 800.0 { break; }
        step_scratch(&world, &mut scratch, walk_up(1.0));
        assert!(scratch.ground.on_ground, "in the air on flight 2 at {:?}", scratch.kinematics.pos);
    }
    assert!(scratch.kinematics.pos.x >= 800.0, "stalled on flight 2 at {:?}", scratch.kinematics.pos);
    assert!((feet(&scratch) - 692.0).abs() < 1.0, "it climbed both flights (feet {})", feet(&scratch));
    // Down flight 2 to the landing, turning there, and on down flight 1,
    // with no landing.
    let mut landings = 0;
    for _ in 0..300 {
        // The trailing edge can stay on flight 2 after the center passes the end.
        if feet(&scratch) >= 772.0 - 0.01 { break; }
        if matches!(step_scratch(&world, &mut scratch, walk(-1.0)).ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "in the air on flight 2 at {:?}", scratch.kinematics.pos);
    }
    assert!((feet(&scratch) - 772.0).abs() <= 0.01, "it reached the landing from flight 2");
    for _ in 0..150 {
        if matches!(step_scratch(&world, &mut scratch, walk(1.0)).ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
    }
    assert_eq!(landings, 0);
    assert!((feet(&scratch) - 852.0).abs() < 0.5, "it walked down to the street (feet {})", feet(&scratch));
}




#[test]
fn a_body_walks_off_a_terrace_down_its_stair_with_no_landing() {
    let mut world = test_world();
    world.blocks.push(crate::world::Block::solid("terrace", Vec2::new(36.0, 702.0), Vec2::new(564.0, 150.0)));
    let mut stair = SurfaceChain::open("stair", vec![Vec2::new(600.0, 702.0), Vec2::new(900.0, 852.0)]);
    stair.boarding = crate::world::Boarding::Up;
    world.chains.push(stair);
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(400.0, 702.0 - 30.0), AbilitySet::sandbox_all());
    for _ in 0..30 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground && (feet(&scratch) - 702.0).abs() < 0.5);
    let mut landings = 0;
    for _ in 0..180 {
        if matches!(step_scratch(&world, &mut scratch, walk(1.0)).ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "in the air at {:?}", scratch.kinematics.pos);
    }
    assert_eq!(landings, 0);
    assert!(scratch.kinematics.pos.x > 950.0 && (feet(&scratch) - 852.0).abs() < 0.5, "{:?}", scratch.kinematics.pos);
}

/// A ramp that moves (a ridden mount's slope): each tick its points move by
/// `step` and its velocity says so, as the overlay states it.
fn moved_ramp(world: &mut World, step: Vec2) {
    let ramp = world.chains.iter_mut().find(|c| c.name == "ramp").expect("the ramp");
    for p in &mut ramp.points {
        *p += step;
    }
    ramp.velocity = step;
}

#[test]
fn a_body_rides_a_moving_ramp_and_walks_on_it_with_no_tick_in_the_air() {
    let mut world = test_world();
    world.chains.push(SurfaceChain::open(
        "ramp",
        vec![Vec2::new(400.0, 700.0), Vec2::new(700.0, 550.0), Vec2::new(800.0, 550.0)],
    ));
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(550.0, 560.0), AbilitySet::sandbox_all());
    for _ in 0..60 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground, "it settles on the ramp (feet {})", feet(&scratch));
    let line_at = |world: &World, scratch: &BodyClusterScratch| {
        crate::walkable_lines::standing_on_line(world, scratch.kinematics.aabb(), DOWN, crate::collision_semantics::ContactBands::CANONICAL)
    };
    let start_x = scratch.kinematics.pos.x;
    // The ramp goes up and to the right, then back down and left; the body
    // stands still on it, then walks up it.
    let mut landings = 0;
    let mut stood_at = None;
    for (tick, step, input) in (0..210).map(|t| {
        let step = if t < 60 { Vec2::new(2.0, -1.5) } else if t < 120 { Vec2::new(-1.0, 2.0) } else { Vec2::new(1.0, 0.5) };
        (t, step, if t < 180 { InputState::default() } else { walk(1.0) })
    }) {
        moved_ramp(&mut world, step);
        let events = step_scratch(&world, &mut scratch, input);
        if matches!(events.ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "in the air on tick {tick} at {:?}", scratch.kinematics.pos);
        assert!(line_at(&world, &scratch).is_some(), "off the ramp on tick {tick} at {:?}", scratch.kinematics.pos);
        if tick == 179 {
            stood_at = Some(scratch.kinematics.pos.x);
        }
    }
    assert_eq!(landings, 0);
    // Standing still for 180 ticks it went where the ramp went: 120 to the
    // right, 60 to the left, 60 to the right.
    let stood_at = stood_at.expect("tick 179 ran");
    assert!((stood_at - (start_x + 120.0)).abs() < 0.5, "the body drifted on the ramp: {start_x} -> {stood_at}");
    assert!(scratch.kinematics.pos.x > stood_at + 20.0, "and then it walked up it");
}

/// A plank that swings 25 degrees each way about its middle: a body standing
/// off its middle is carried round with it, stays on it and never lands.
#[test]
fn a_body_rides_a_swinging_plank() {
    let mut world = test_world();
    let pivot = Vec2::new(600.0, 600.0);
    let plank = |angle: f32| {
        let (s, c) = angle.sin_cos();
        let half = Vec2::new(c, s) * 150.0;
        vec![pivot - half, pivot + half]
    };
    world.chains.push(SurfaceChain::open("plank", plank(0.0)));
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(660.0, 560.0), AbilitySet::sandbox_all());
    for _ in 0..30 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground);
    let along = scratch.kinematics.pos.x - pivot.x;
    let mut angle = 0.0_f32;
    let mut landings = 0;
    for tick in 1..=240 {
        let next = 25.0_f32.to_radians() * (std::f32::consts::TAU * tick as f32 / 240.0).sin();
        let line = world.chains.iter_mut().find(|c| c.name == "plank").expect("the plank");
        line.points = plank(next);
        line.turn = next - angle;
        line.pivot = pivot;
        angle = next;
        if matches!(step_scratch(&world, &mut scratch, InputState::default()).ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "off the plank on tick {tick} at {:?}", scratch.kinematics.pos);
    }
    assert_eq!(landings, 0);
    // Back level, the body is where it stood along the plank.
    assert!((scratch.kinematics.pos.x - pivot.x - along).abs() < 2.0, "it slid along the plank: {} -> {}", along, scratch.kinematics.pos.x - pivot.x);
}

/// A plank that lifts fast and tilts as it lifts (a giant's shoulder that
/// rises as it rears): its motion is a move of its middle and a turn about
/// it, and a body standing off its middle is carried with it, never landing.
#[test]
fn a_body_rides_a_plank_that_lifts_and_tilts() {
    let mut world = test_world();
    let plank = |mid: Vec2, angle: f32| {
        let half = Vec2::from_angle(angle) * 60.0;
        vec![mid - half, mid + half]
    };
    let mut mid = Vec2::new(600.0, 700.0);
    let mut angle = 0.0_f32;
    world.chains.push(SurfaceChain::open("plank", plank(mid, angle)));
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(630.0, 660.0), AbilitySet::sandbox_all());
    for _ in 0..30 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground);
    let mut landings = 0;
    for tick in 1..=24 {
        let (next_mid, next_angle) = (mid + Vec2::new(0.0, -5.0), angle - 0.5_f32.to_radians());
        let line = world.chains.iter_mut().find(|c| c.name == "plank").expect("the plank");
        line.points = plank(next_mid, next_angle);
        line.velocity = next_mid - mid;
        line.turn = next_angle - angle;
        line.pivot = next_mid;
        (mid, angle) = (next_mid, next_angle);
        if matches!(step_scratch(&world, &mut scratch, InputState::default()).ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "off the plank on tick {tick} at {:?}", scratch.kinematics.pos);
    }
    assert_eq!(landings, 0);
}

/// A solid outline (`SurfaceKind::Solid`, what a portal pair carries of a
/// block it turns): a body that walks into its side is stopped there, and one
/// that falls on its top stands on it — both where the turned shape is, not
/// where the box around it is.
#[test]
fn a_body_meets_a_turned_solid_as_its_shape() {
    // A square of 80 turned by 30 degrees on the floor: its lowest corner
    // touches nothing, its top is a 30 degree slope.
    let centre = Vec2::new(600.0, 780.0);
    let turn = Vec2::from_angle(30f32.to_radians());
    let corners: Vec<Vec2> =
        [Vec2::new(-40.0, -40.0), Vec2::new(40.0, -40.0), Vec2::new(40.0, 40.0), Vec2::new(-40.0, 40.0)].iter().map(|c| centre + turn.rotate(*c)).collect();
    let mut world = test_world();
    world.chains.push(SurfaceChain::solid("turned", corners.clone()));
    let inside = |p: Vec2| crate::solid_lines::push_out(crate::Aabb::new(p, Vec2::splat(0.25)), &corners).is_some();
    // Walk at it from the left: stopped at its face, never in it.
    let mut scratch = standing_body(400.0);
    for tick in 0..240 {
        step_scratch(&world, &mut scratch, walk(1.0));
        let body = scratch.kinematics.aabb();
        assert!(
            crate::solid_lines::push_out(body, &corners).is_none(),
            "in the solid on tick {tick} at {:?}",
            scratch.kinematics.pos
        );
    }
    // The box around it begins at x = 545.4, and its face at the body's
    // height is further right: the body comes past where the box would have
    // stopped it, to the face.
    let front = scratch.kinematics.aabb().max.x;
    assert!(front > 550.0 && front < 600.0, "not stopped at the turned face: {front}");
    let body = scratch.kinematics.aabb();
    assert!(
        (body.min.y as i32..body.max.y as i32).any(|y| inside(Vec2::new(front + 3.0, y as f32))),
        "the face is not where it stopped: {body:?}"
    );
    // Dropped on its top, it stands there, above the box around it nowhere.
    let mut scratch = BodyClusterScratch::new_with_abilities(centre + Vec2::new(0.0, -120.0), AbilitySet::sandbox_all());
    for _ in 0..120 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.ground.on_ground, "it does not stand on the top: {:?}", scratch.kinematics.pos);
    assert!(crate::solid_lines::push_out(scratch.kinematics.aabb(), &corners).is_none());
    assert!(scratch.kinematics.pos.y < centre.y - 40.0, "{:?}", scratch.kinematics.pos);
}

/// Portals (docs/systems/portals.md): a bar spinning about a still pivot
/// sweeps across a still body inside one tick. The body ends on the far side
/// of the bar's end pose, not inside or behind it.
#[test]
fn a_still_body_is_met_by_a_bar_that_spins_across_it_in_one_tick() {
    let world = test_world();
    let mut scratch = BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    for _ in 0..30 { step_scratch(&world, &mut scratch, InputState::default()); }
    assert!(scratch.ground.on_ground, "settled on the floor");
    let body = scratch.kinematics.aabb();
    let centre = (body.min + body.max) * 0.5;
    // Hung above the body (y down), the bar's tip passes below its middle.
    let pivot = centre - Vec2::new(0.0, 150.0);
    let bar = |angle: f32| {
        let along = Vec2::from_angle(angle);
        let across = along.perp() * 3.0;
        vec![pivot - across, pivot + along * 200.0 - across, pivot + along * 200.0 + across, pivot + across]
    };
    let (start, end) = (std::f32::consts::FRAC_PI_2 + 0.25, std::f32::consts::FRAC_PI_2 - 0.25);
    let mut swept = world.clone();
    let mut chain = SurfaceChain::solid("spinning bar", bar(end));
    chain.turn = end - start;
    chain.pivot = pivot;
    swept.chains.push(chain);
    step_scratch(&swept, &mut scratch, InputState::default());
    let after = scratch.kinematics.aabb();
    let along = Vec2::from_angle(end);
    let corners = [after.min, Vec2::new(after.max.x, after.min.y), after.max, Vec2::new(after.min.x, after.max.y)];
    let side = corners.map(|corner| along.perp_dot(corner - pivot));
    assert!(side.iter().all(|distance| *distance <= -2.5),
        "the body is past the bar's end pose: signed distances {side:?}, body {after:?}");
}
