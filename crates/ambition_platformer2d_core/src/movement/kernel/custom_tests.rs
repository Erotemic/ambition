//! A body with a custom kernel, before any kernel has a tick: it is the walker.

use super::super::custom::{KernelAnswer, KernelTraits};
use super::super::{CustomMotion, KernelBytes, MotionKernelId, MotionModel, MotionModelSpec, KERNEL_BYTES};
use crate::snapshot::{decode_state, encode_state};

fn spec(params: u8) -> MotionModelSpec {
    MotionModelSpec::Custom {
        kernel: MotionKernelId::of("test.kernel"),
        params: KernelBytes::new(&[params; 3]).expect("three bytes"),
        walker: Default::default(),
    }
}

fn custom(model: &mut MotionModel) -> &mut CustomMotion {
    let MotionModel::Custom(custom) = model else { panic!("a custom body") };
    custom
}

#[test]
fn a_full_custom_body_goes_through_the_codec() {
    let mut model = MotionModel::of_spec(spec(1));
    let body = custom(&mut model);
    body.params = KernelBytes::new(&[7; KERNEL_BYTES]).expect("full");
    body.state = KernelBytes::new(&[9; KERNEL_BYTES]).expect("full");
    body.walker.state.coyote_timer = 0.07;
    for answer in [
        KernelAnswer::Walker,
        KernelAnswer::Kernel(KernelTraits { top_speed: 320.0, ground_speed: Some(12.0), attached: true, pose: Some(2), ..Default::default() }),
    ] {
        custom(&mut model).answer = answer;
        let bytes = encode_state(&model);
        let read: MotionModel = decode_state(&bytes).expect("the codec reads what it writes");
        assert_eq!(read, model);
        assert_eq!(encode_state(&read), bytes);
    }
    assert!(KernelBytes::new(&[0; KERNEL_BYTES + 1]).is_none(), "one byte too many");
}

#[test]
fn one_kernel_keeps_its_state_and_another_starts_new() {
    let mut model = MotionModel::of_spec(spec(1));
    custom(&mut model).state = KernelBytes::new(&[5]).expect("one byte");
    custom(&mut model).walker.state.coyote_timer = 0.07;
    model.apply_spec(spec(2));
    assert_eq!(custom(&mut model).state.as_slice(), [5]);
    assert_eq!(custom(&mut model).params.as_slice(), [2; 3]);
    assert_eq!(model.axis().expect("the walker").state.coyote_timer, 0.07);

    let MotionModelSpec::Custom { params, walker, .. } = spec(2) else { unreachable!() };
    model.apply_spec(MotionModelSpec::Custom { kernel: MotionKernelId::of("test.other"), params, walker });
    assert!(custom(&mut model).state.as_slice().is_empty());
    assert_eq!(model.axis().expect("the walker").state.coyote_timer, 0.0);
}

/// What the rest of the engine asks is the answer of who took the last step.
#[test]
fn a_custom_body_answers_with_its_kernel_or_its_walker() {
    let (mut model, walker) = (MotionModel::of_spec(spec(1)), MotionModel::default());
    assert_eq!(model.unboosted_top_speed(), walker.unboosted_top_speed());
    assert_eq!(model.ground_stop_distance(100.0), walker.ground_stop_distance(100.0));
    assert_eq!(model.ground_coast_deceleration(), walker.ground_coast_deceleration());
    assert_eq!(model.air_jumps(), walker.air_jumps());
    custom(&mut model).answer = KernelAnswer::Kernel(KernelTraits { top_speed: 7.0, ground_speed: Some(3.0), ..Default::default() });
    assert_eq!((model.unboosted_top_speed(), model.ground_speed(crate::Vec2::ZERO), model.air_jumps()), (7.0, Some(3.0), 0));
}

/// Until a kernel has a tick, a custom body moves as an axis body does, to the
/// bit: over a floor with a wall and a ledge, with jumps and a hit.
#[test]
fn a_custom_body_walks_as_its_walker() {
    use super::super::{MotionStepContext, MovementAction};
    use crate::{AbilitySet, Block, BodyClusterScratch, InputState, MotionFrame, Vec2, World};
    let block = |name: &str, at: Vec2, size: Vec2| Block::solid(name, at, size);
    let world = World::new("walk", Vec2::splat(2000.0), Vec2::new(300.0, 900.0), vec![
        block("floor", Vec2::new(0.0, 1000.0), Vec2::new(1200.0, 40.0)),
        block("wall", Vec2::new(700.0, 860.0), Vec2::new(60.0, 140.0)),
    ]);
    let mut plain = BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    let mut custom_body = plain.clone();
    custom_body.model = MotionModel::of_spec(spec(1));
    let (mut left_floor, mut met_wall) = (false, false);
    for tick in 0..600 {
        let mut input = InputState::with_axes(if tick / 200 % 2 == 0 { 1.0 } else { -1.0 }, 0.0);
        if tick % 45 == 20 { input.movement.set(MovementAction::Jump, super::super::Edge { pressed: true, held: true, released: false }); }
        for body in [&mut plain, &mut custom_body] {
            let (model, mut clusters) = body.parts();
            if tick == 330 { clusters.flight.stage_launch(Vec2::new(-400.0, -500.0), false, Default::default()); }
            super::step_motion(model, &mut clusters, MotionStepContext {
                world: &world, admission: None, input: input.clone(), frame: MotionFrame::from_direction(Vec2::Y, 900.0),
                facing_intent: 0.0, dt: 1.0 / 60.0, contact: super::super::BodyContactField::NONE,
                pose_owned_externally: false, recovery_commitment_outstanding: false,
            });
        }
        left_floor |= !plain.ground.on_ground;
        met_wall |= plain.wall.on_wall;
        assert_eq!(plain.kinematics, custom_body.kinematics, "tick {tick}");
        assert_eq!(plain.model.axis(), custom_body.model.axis(), "tick {tick}");
        assert_eq!((&plain.ground, &plain.jump, &plain.flight), (&custom_body.ground, &custom_body.jump, &custom_body.flight), "tick {tick}");
    }
    assert!(left_floor && met_wall, "premise: the walk has a jump and a wall");
}

/// Every body pays for the enum, so the custom part is behind a pointer.
#[test]
fn a_custom_kernel_does_not_make_the_other_bodies_larger() {
    assert!(size_of::<MotionModel>() <= size_of::<crate::AxisSweptMotion>() + 8,
        "{} and {}", size_of::<MotionModel>(), size_of::<crate::AxisSweptMotion>());
}
