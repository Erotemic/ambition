//! A body keeps the motion of what it leaves (`movement::support_frame`).

use super::super::*;
use crate::body_clusters::BodyClusterScratch;
use crate::test_support::*;
use crate::world::{Block, World};
use crate::{AbilitySet, Vec2};

const DT: f32 = 1.0 / 60.0;
/// A train at 600 px/s.
const TRAIN: f32 = 10.0;

fn keeps() -> TestTuning {
    let mut tuning = TEST_TUNING;
    tuning.base.keeps_support_motion = true;
    tuning
}

/// A long car over a floor, and a body that has ridden it for half a second.
fn on_the_roof(car: f32) -> (World, BodyClusterScratch) {
    let world = World {
        name: "a train".to_string(),
        size: Vec2::new(60_000.0, 2000.0),
        spawn: Vec2::new(2000.0, 360.0),
        blocks: vec![
            Block::one_way("roof", Vec2::new(1000.0, 400.0), Vec2::new(2000.0, 16.0)),
            Block::solid("ground", Vec2::new(0.0, 600.0), Vec2::new(60_000.0, 40.0)),
        ]
        .into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut run = (world, BodyClusterScratch::new_with_abilities(Vec2::new(2000.0, 370.0), AbilitySet::sandbox_all()));
    for _ in 0..30 {
        tick(&mut run, car, InputState::default());
    }
    assert!(run.1.ground.on_ground, "the body rides the roof");
    run
}

fn tick(run: &mut (World, BodyClusterScratch), car: f32, input: InputState) {
    tick_for(run, car, input, DT);
}

fn tick_for((world, body): &mut (World, BodyClusterScratch), car: f32, input: InputState, dt: f32) {
    let roof = &mut world.blocks[0];
    let size = roof.aabb.max - roof.aabb.min;
    roof.aabb = crate::geometry::aabb_from_min_size(roof.aabb.min + Vec2::X * car, size);
    roof.velocity = Vec2::X * car;
    update_player_with_tuning_scratch(world, body, input, dt, keeps());
}

/// Where the body is on the roof.
fn on_roof((world, body): &(World, BodyClusterScratch)) -> f32 {
    body.kinematics.pos.x - world.blocks[0].aabb.min.x
}

fn stick(x: f32, jump: bool) -> InputState {
    let mut input = InputState::with_axes(x, 0.0);
    if jump {
        input.movement = crate::ActionEdges::EMPTY.with(crate::MovementAction::Jump, crate::Edge { pressed: true, held: true, released: false });
    }
    input
}

/// A jump with the stick at `x`: how far it goes along the roof, and its ticks.
fn jump_along(car: f32, x: f32) -> (f32, usize) {
    let mut run = on_the_roof(car);
    let from = on_roof(&run);
    tick(&mut run, car, stick(x, true));
    assert!(!run.1.ground.on_ground, "she jumps");
    for n in 1..120 {
        if run.1.ground.on_ground {
            return (on_roof(&run) - from, n);
        }
        tick(&mut run, car, stick(x, false));
    }
    panic!("she never landed: {:?}", run.1.kinematics.pos);
}

#[test]
fn a_jump_on_a_moving_roof_is_the_jump_on_still_ground() {
    for car in [TRAIN, -TRAIN, 1.6] {
        for x in [0.0, 1.0, -1.0] {
            let (still, moving) = (jump_along(0.0, x), jump_along(car, x));
            assert!((still.0 - moving.0).abs() < 8.0 && still.1.abs_diff(moving.1) <= 1,
                    "stick {x}, car {car} px a tick: {moving:?} on the roof and {still:?} on still ground");
        }
    }
}

#[test]
fn a_rider_who_lands_stands_on_the_roof() {
    let mut run = on_the_roof(TRAIN);
    tick(&mut run, TRAIN, stick(0.0, true));
    while !run.1.ground.on_ground {
        tick(&mut run, TRAIN, InputState::default());
    }
    let at = on_roof(&run);
    for _ in 0..60 {
        tick(&mut run, TRAIN, InputState::default());
    }
    assert!((on_roof(&run) - at).abs() < 1.0, "she slides on the roof: {at} and then {}", on_roof(&run));
    assert_eq!(run.1.flight.frame_run, 0.0);
    assert!((run.1.flight.support_run - TRAIN / DT).abs() < 0.1);
}

/// Over the end of the car: the train's speed as far as the ground, and then
/// friction stops the body.
#[test]
fn a_body_that_leaves_the_train_lands_at_its_speed_and_stops() {
    let mut run = on_the_roof(TRAIN);
    let mut seen = 0;
    while run.1.kinematics.pos.y < 540.0 {
        // Off the back of the car, against its motion.
        let (flies, at) = (run.1.flight.frame_run != 0.0, run.1.kinematics.pos.x);
        tick(&mut run, TRAIN, stick(-1.0, false));
        assert!(!flies || run.1.kinematics.pos.x > at, "she goes on, on the tick that she lands also");
        if run.1.flight.frame_run != 0.0 {
            seen += 1;
            assert!(run.1.kinematics.vel.x > TRAIN / DT - 300.0, "she keeps the train's speed: {}", run.1.kinematics.vel.x);
        }
        assert!(seen < 600, "she lands");
    }
    assert!(seen > 5, "she was in the air");
    for _ in 0..60 {
        tick(&mut run, TRAIN, InputState::default());
    }
    assert!(run.1.ground.on_ground && run.1.kinematics.vel.x.abs() < 1.0, "she stops: {:?}", run.1.kinematics.vel);
}

/// A floor beside the car, at its height: a walk off the end arrives there at
/// the train's speed and stops. A train that stops itself throws nobody.
#[test]
fn a_walk_from_the_train_to_a_floor_beside_it_keeps_its_speed() {
    let mut run = on_the_roof(TRAIN);
    run.0.blocks.push(Block::one_way("platform", Vec2::new(0.0, 400.0), Vec2::new(60_000.0, 16.0)));
    let end = run.1.kinematics.pos.x - 40.0;
    run.0.blocks[0].aabb.min.x = end;
    let mut arrived = 0.0;
    for _ in 0..60 {
        tick(&mut run, TRAIN, stick(-1.0, false));
        if run.1.flight.support_run == 0.0 {
            arrived = run.1.kinematics.vel.x;
            break;
        }
    }
    assert!(run.1.ground.on_ground && arrived > 200.0, "she arrives at speed: {arrived}");
    for _ in 0..90 {
        tick(&mut run, TRAIN, InputState::default());
    }
    assert!(run.1.kinematics.vel.x.abs() < 1.0, "she stops: {:?}", run.1.kinematics.vel);

    let mut rider = on_the_roof(TRAIN);
    tick(&mut rider, 0.0, InputState::default());
    assert!(rider.1.kinematics.vel.x.abs() < 1.0, "a stopped train throws her: {:?}", rider.1.kinematics.vel);
}

/// The train brakes while the rider is in the air over it.
#[test]
fn a_rider_in_the_air_brakes_with_the_train() {
    let mut run = on_the_roof(TRAIN);
    let from = on_roof(&run);
    let mut car = TRAIN;
    tick(&mut run, car, stick(0.0, true));
    // A hit holds the rider, and the train goes on.
    for _ in 0..12 {
        tick_for(&mut run, car, InputState::default(), 0.0);
    }
    while !run.1.ground.on_ground {
        // 160 px/s².
        car -= 160.0 * DT * DT;
        tick(&mut run, car, InputState::default());
    }
    assert!((on_roof(&run) - from).abs() < 8.0, "she lands {} from where she jumped", on_roof(&run) - from);
}

/// A blink keeps the velocity, and so the train's motion.
#[test]
fn a_blink_over_the_roof_does_not_leave_the_train() {
    let mut run = on_the_roof(TRAIN);
    let up = run.1.kinematics.pos - Vec2::Y * 90.0;
    let from = on_roof(&run);
    {
        let mut model = crate::MotionModel::axis_swept(keeps().base.axis_swept_params());
        crate::movement::transit_body(&mut model, &mut run.1.as_mut(), up, crate::movement::TransitVelocity::Keep);
    }
    for _ in 0..60 {
        tick(&mut run, TRAIN, InputState::default());
    }
    assert!(run.1.ground.on_ground, "she comes down on the roof");
    assert!((on_roof(&run) - from).abs() < 24.0, "she is {} from where she blinked", on_roof(&run) - from);
}

/// A wall that does not move takes the kept motion.
#[test]
fn a_still_wall_ends_the_motion_that_a_body_kept() {
    let mut run = on_the_roof(TRAIN);
    let x = run.1.kinematics.pos.x + 120.0;
    run.0.blocks.push(Block::solid("signal box", Vec2::new(x, 0.0), Vec2::new(200.0, 600.0)));
    tick(&mut run, TRAIN, stick(0.0, true));
    for _ in 0..20 {
        tick(&mut run, TRAIN, InputState::default());
    }
    assert_eq!(run.1.flight.frame_run, 0.0);
    assert!(run.1.kinematics.vel.x.abs() < 1.0, "she does not push on the wall: {}", run.1.kinematics.vel.x);
}

/// The rule is each game's choice, and off by default.
#[test]
fn without_the_rule_a_jump_leaves_the_train_as_before() {
    let (mut world, mut body) = on_the_roof(TRAIN);
    for n in 0..20 {
        let roof = &mut world.blocks[0];
        let size = roof.aabb.max - roof.aabb.min;
        roof.aabb = crate::geometry::aabb_from_min_size(roof.aabb.min + Vec2::X * TRAIN, size);
        roof.velocity = Vec2::X * TRAIN;
        update_player_with_tuning_scratch(&world, &mut body, stick(0.0, n == 0), DT, TEST_TUNING);
    }
    assert!(body.kinematics.vel.x.abs() < 1.0);
}

// ---- Conveyor belts: a still block that takes what stands on it along. ----

const BELT: f32 = 100.0;

/// A belt to the right, 1000 px long, with a floor under it, and a body that has just come to stand on it.
fn on_a_belt(change: impl FnOnce(&mut World)) -> (World, BodyClusterScratch) {
    let mut belt = Block::one_way("belt", Vec2::new(500.0, 400.0), Vec2::new(1000.0, 16.0));
    belt.id = crate::GeoId::placement(crate::PlacementId::new("belt"), 0);
    belt.drag = Vec2::X * BELT;
    let floor = Block::solid("ground", Vec2::new(0.0, 600.0), Vec2::new(4000.0, 40.0));
    let mut world = World::new("belts", Vec2::new(4000.0, 1000.0), Vec2::new(700.0, 370.0), vec![belt, floor]);
    change(&mut world);
    let mut run = (world, BodyClusterScratch::new_with_abilities(Vec2::new(700.0, 370.0), AbilitySet::sandbox_all()));
    for _ in 0..60 {
        still_tick(&mut run, InputState::default());
        if run.1.ground.on_ground {
            return run;
        }
    }
    panic!("the body does not land on the belt");
}

fn still_tick((world, body): &mut (World, BodyClusterScratch), input: InputState) -> crate::FrameEvents {
    update_player_with_tuning_scratch(world, body, input, DT, keeps())
}

/// How far the body goes in a second with this stick.
fn a_second(run: &mut (World, BodyClusterScratch), x: f32) -> f32 {
    let from = run.1.kinematics.pos.x;
    for _ in 0..60 {
        still_tick(run, stick(x, false));
        assert!(run.1.ground.on_ground, "it stays on the belt");
    }
    run.1.kinematics.pos.x - from
}

#[test]
fn a_belt_carries_what_stands_on_it_at_its_speed() {
    let mut run = on_a_belt(|_| {});
    assert!((a_second(&mut run, 0.0) - BELT).abs() < 1.0);
    let walked = |drag: f32, x: f32| {
        let mut run = on_a_belt(|world| world.blocks[0].drag.x = drag);
        a_second(&mut run, x * 0.4)
    };
    for x in [1.0, -1.0] {
        assert!((walked(BELT, x) - walked(0.0, x) - BELT).abs() < 1.0, "a walk is on top of the belt");
    }
}

/// A slope in the room takes the walk through `grounded_path`.
#[test]
fn a_belt_beside_a_slope_carries_too() {
    let mut run = on_a_belt(|world| {
        world.chains.push(crate::SurfaceChain::open("ramp", vec![Vec2::new(300.0, 460.0), Vec2::new(500.0, 400.0)]));
    });
    assert!((a_second(&mut run, 0.0) - BELT).abs() < 1.0);
}

#[test]
fn a_wall_at_the_end_of_a_belt_stops_the_body_and_does_not_hurt_it() {
    let mut run = on_a_belt(|world| world.blocks.push(Block::solid("wall", Vec2::new(800.0, 200.0), Vec2::new(40.0, 200.0))));
    for _ in 0..180 {
        let events = still_tick(&mut run, InputState::default());
        assert!(events.constraint_conflicts.is_empty(), "it is crushed: {:?}", events.constraint_conflicts);
    }
    let right = run.1.kinematics.pos.x + run.1.kinematics.size().x * 0.5;
    assert!((right - 800.0).abs() < 1.0 && run.1.ground.on_ground, "{right}");
}

#[test]
fn a_jump_from_a_belt_keeps_its_speed() {
    let mut run = on_a_belt(|_| {});
    a_second(&mut run, 0.0);
    still_tick(&mut run, stick(0.0, true));
    let mut air = 0;
    while !run.1.ground.on_ground {
        let from = run.1.kinematics.pos.x;
        still_tick(&mut run, InputState::default());
        assert!((run.1.kinematics.pos.x - from - BELT * DT).abs() < 0.1, "tick {air} in the air");
        air += 1;
    }
    assert!(air > 10);
    assert!((a_second(&mut run, 0.0) - BELT).abs() < 1.0, "and it is carried once, not twice, when it lands");
}

/// The belt pushes along the world, so a body on its lower face goes the same way.
#[test]
fn a_belt_goes_the_same_way_for_a_body_on_its_lower_face() {
    let mut belt = Block::solid("belt", Vec2::new(500.0, 400.0), Vec2::new(1000.0, 16.0));
    belt.drag = Vec2::X * BELT;
    let world = World::new("belts", Vec2::new(4000.0, 1000.0), Vec2::new(700.0, 450.0), vec![belt]);
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(700.0, 445.0), AbilitySet::sandbox_all());
    let mut tuning = keeps();
    tuning.gravity_dir = Vec2::NEG_Y;
    let mut at = Vec::new();
    for _ in 0..90 {
        update_player_with_tuning_scratch(&world, &mut body, InputState::default(), DT, tuning);
        at.push(body.kinematics.pos.x);
    }
    assert!(body.ground.on_ground);
    assert!((at[89] - at[29] - BELT).abs() < 1.0, "{} to {}", at[29], at[89]);
}
