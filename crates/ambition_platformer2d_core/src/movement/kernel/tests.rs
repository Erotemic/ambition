//! Frame-law and policy-transition evidence for the unified movement kernel.
//!
//! These tests enter ONLY through [`step_motion`] / [`switch_motion_model`] —
//! the same trusted boundary production uses. They pin the ADR 0024
//! invariants: arbitrary-angle covariance, zero-force orientation, lateral
//! acceleration never rotating the basis, frame changes never resetting
//! policy-private state, and cross-policy swaps initializing only
//! destination-private state.

use super::*;
use crate::movement::adhesive_crawler::CrawlerState;
use crate::movement::surface_momentum::{SurfaceMotion, SurfaceRef};
use crate::movement::{switch_motion_model, MotionModelKind};
use crate::reference_frame::LocalAxes;
use crate::{
    AbilitySet, AccelerationFrame, AxisSweptParams, Block, BodyClusterScratch, CrawlerParams,
    MomentumParams, MotionModelSpec, SurfaceChain, SurfaceMomentumMotion,
};

const DT: f32 = 1.0 / 60.0;

fn empty_world() -> World {
    World::new(
        "frame_covariance",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        Vec::new(),
    )
}

#[test]
fn a_stationary_flyer_reuses_motion_until_terrain_or_input_changes() {
    let mut world = empty_world();
    let mut cached = BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    cached.ground.on_ground = false;
    cached.flight.fly_enabled = true;
    let (MotionModel::AxisSwept(axis), _) = cached.parts() else { unreachable!() };
    axis.params.flight.hover_speed = 0.0;
    axis.params.flight.hover_hz = 0.0;
    let floor = world.spawn + Vec2::new(-50.0, cached.kinematics.size().y * 0.5);
    world.blocks.add(Block::solid("floor", floor, Vec2::new(100.0, 20.0)));
    let mut reference = cached.clone();
    let mut cache = crate::movement::SettledMotion::default();
    let mut sample = SweepSample::at_rest(cached.kinematics, Vec2::Y);
    let mut reference_sample = sample;

    for tick in 0..49 {
        if tick == 8 {
            assert!(cache.reused());
            world.blocks.hide(0);
        }
        if tick == 32 {
            assert!(cache.reused());
            let pos = cached.kinematics.pos + Vec2::new(10.0, 0.0);
            world.blocks.add(Block::solid("new wall", pos, Vec2::splat(32.0)));
        }
        let input = if tick == 48 {
            assert!(cache.reused());
            InputState::with_axes(-1.0, 0.0)
        } else {
            InputState::default()
        };
        let ctx = MotionStepContext {
            kernels: None,
            world: &world,
            admission: None,
            input,
            frame: MotionFrame::from_direction(Vec2::Y, 900.0),
            facing_intent: 0.0,
            dt: DT,
            contact: crate::movement::BodyContactField::NONE,
            pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        };
        let (model, mut clusters) = cached.parts();
        clusters.grounding = Grounding::Airborne;
        clusters.settled = Some(&mut cache);
        clusters.sweep = Some(&mut sample);
        let result = step_motion(model, &mut clusters, ctx);
        let (model, mut clusters) = reference.parts();
        clusters.sweep = Some(&mut reference_sample);
        let mut expected = step_motion(model, &mut clusters, ctx);
        // Compare with the projection after a full step.
        reference.ground.on_ground = false;
        expected.events.ground_contact = GroundContactTransition::Unchanged;

        assert_eq!(cached, reference, "tick {tick}");
        assert_eq!(sample, reference_sample, "tick {tick}");
        assert_eq!(result.events.contacts, expected.events.contacts, "tick {tick}");
        assert_eq!(result.events.ground_contact, expected.events.ground_contact, "tick {tick}");
        assert_eq!(result.support, expected.support, "tick {tick}");
        if (2..8).contains(&tick) {
            assert!(result.support.is_held(), "tick {tick}");
        }
        if matches!(tick, 8 | 32 | 48) {
            assert!(!cache.reused(), "tick {tick}");
        }
    }
}

fn floor_world() -> World {
    World::new(
        "ground_baseline",
        Vec2::new(1000.0, 600.0),
        Vec2::new(200.0, 100.0),
        vec![Block::solid(
            "floor",
            Vec2::new(0.0, 400.0),
            Vec2::new(1000.0, 40.0),
        )],
    )
}

/// A pool or a ladder elsewhere in the room does not make a resting body pay
/// for a full step. One that reaches the body does.
#[test]
fn a_resting_body_reuses_its_step_beside_far_water_and_ladders() {
    let mut world = floor_world();
    let far = crate::Aabb::new(Vec2::new(900.0, 200.0), Vec2::splat(20.0));
    world.water_regions = vec![crate::WaterRegion::new(far, crate::WaterKind::Clear, Default::default())];
    world.climbable_regions = vec![crate::ClimbableRegion::new(far, crate::ClimbableKind::Ladder, Default::default())];
    let mut body = BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    let mut cache = crate::movement::SettledMotion::default();
    let mut sample = SweepSample::at_rest(body.kinematics, Vec2::Y);
    let mut step = |world: &World, body: &mut BodyClusterScratch| {
        let ctx = MotionStepContext {
            kernels: None,
            world,
            admission: None,
            input: InputState::default(),
            frame: MotionFrame::from_direction(Vec2::Y, 900.0),
            facing_intent: 0.0,
            dt: DT,
            contact: crate::movement::BodyContactField::NONE,
            pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        };
        let (model, mut clusters) = body.parts();
        clusters.settled = Some(&mut cache);
        clusters.sweep = Some(&mut sample);
        step_motion(model, &mut clusters, ctx);
        cache.reused()
    };
    assert!((0..240).any(|_| step(&world, &mut body)), "a body at rest reuses its step");
    world.water_regions[0].aabb = body.kinematics.aabb();
    assert!(!step(&world, &mut body));
    assert!(body.env_contact.water.is_some());
}

/// A platform that stands still is added to the walls again each tick. A body
/// at rest on it reuses its step, and wakes on the tick the platform moves.
#[test]
fn a_body_at_rest_on_a_still_platform_reuses_its_step_until_it_moves() {
    let base = World::new("deck", Vec2::new(1000.0, 600.0), Vec2::new(200.0, 100.0), Vec::new());
    let mut body = BodyClusterScratch::new_with_abilities(base.spawn, AbilitySet::sandbox_all());
    let mut cache = crate::movement::SettledMotion::default();
    let mut sample = SweepSample::at_rest(body.kinematics, Vec2::Y);
    let mut step = |shift: f32, body: &mut BodyClusterScratch| {
        // The same base, and a new layer, as a room composes its walls.
        let mut world = base.clone();
        let mut deck = Block::solid("deck", Vec2::new(shift, 400.0), Vec2::new(1000.0, 40.0));
        deck.id = crate::GeoId::tile_layer("deck", 0);
        deck.velocity.x = shift;
        world.blocks.add(deck);
        let ctx = MotionStepContext {
            kernels: None,
            world: &world,
            admission: None,
            input: InputState::default(),
            frame: MotionFrame::from_direction(Vec2::Y, 900.0),
            facing_intent: 0.0,
            dt: DT,
            contact: crate::movement::BodyContactField::NONE,
            pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        };
        let (model, mut clusters) = body.parts();
        clusters.settled = Some(&mut cache);
        clusters.sweep = Some(&mut sample);
        step_motion(model, &mut clusters, ctx);
        cache.reused()
    };
    assert!((0..240).any(|_| step(0.0, &mut body)), "a body at rest reuses its step");
    let x = body.kinematics.pos.x;
    assert!(!step(3.0, &mut body));
    assert!((body.kinematics.pos.x - x - 3.0).abs() < 0.05, "it is carried from the first tick");
}

#[test]
fn settled_steps_keep_contact_and_wake_when_support_changes() {
    use ambition_resource_spec::{ResourceDeclaration, ResourceId, ResourceStart};

    use crate::effects::{EffectSource, NumericAttribute, NumericOp};
    use crate::movement::SettledMotion;
    use crate::resources::ActorResources;

    let mut world = floor_world();
    world.blocks[0].id = crate::GeoId::tile_layer("Collision", 0);
    world.blocks.add(Block::solid("remote", Vec2::splat(900.0), Vec2::splat(20.0)));
    let mut cached = BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::default());
    let (MotionModel::AxisSwept(axis), _) = cached.parts() else {
        panic!("expected the axis-swept model");
    };
    axis.params.flight.hover_speed = 0.0;
    let mut reference = cached.clone();
    let mut cache = SettledMotion::default();
    let frame = MotionFrame::from_direction(Vec2::Y, 900.0);
    let mut sample = SweepSample::at_rest(cached.kinematics, Vec2::Y);
    let mut reference_sample = sample;
    let initial = cached.clone();
    let initial_sample = sample;
    let mut observed_reuse = false;
    let energy = ResourceId::new("proof-energy");
    let bank = ActorResources::declared(&[ResourceDeclaration::new(
        energy.clone(), 10.0, ResourceStart::Full,
    )]).unwrap();

    for tick in 0..222 {
        world.blocks.hide(1);
        let overlay = if tick == 180 {
            Block::hazard("hazard", cached.kinematics.aabb().min, cached.kinematics.size())
        } else {
            Block::solid("remote", Vec2::new(900.0, 500.0 + tick as f32), Vec2::splat(20.0))
        };
        world.blocks.add(overlay);
        if tick == 110 {
            assert!(observed_reuse);
            cached = initial.clone();
            reference = initial.clone();
            sample = initial_sample;
            reference_sample = initial_sample;
            observed_reuse = false;
        }
        if matches!(tick, 205 | 210) {
            assert!(cache.reused());
            for body in [&mut cached, &mut reference] {
                let (MotionModel::AxisSwept(axis), _) = body.parts() else {
                    panic!("expected the axis-swept model");
                };
                if tick == 205 {
                    axis.params.flight.hover_speed = -0.0;
                } else {
                    assert_eq!(axis.state.pre_wall_vel.x.to_bits(), 0);
                    axis.state.pre_wall_vel.x = -0.0;
                }
            }
        }
        if matches!(tick, 198 | 200 | 213 | 215) {
            assert!(cache.reused());
            for body in [&mut cached, &mut reference] {
                match tick {
                    198 => body.resources = bank.clone(),
                    200 => body.resources.as_mut().unwrap().level_of_mut(&energy).unwrap().drain(1.0),
                    213 => body.shield.blow_from.x = -0.0,
                    215 => body.effects.apply(
                        EffectSource::named("proof-gravity"), NumericAttribute::Gravity,
                        NumericOp::Mul(0.5), DT,
                    ),
                    _ => unreachable!(),
                }
            }
        }
        if tick == 220 {
            assert!(observed_reuse);
            assert!(cached.ground.on_ground);
            world.blocks.hide(0);
        }
        let refill = (80..100).contains(&tick);
        let ctx = MotionStepContext {
            kernels: None,
            world: &world,
            admission: None,
            input: InputState::default(),
            frame,
            facing_intent: 0.0,
            dt: DT,
            contact: crate::movement::body_contact::BodyContactField::NONE,
            pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        };
        let (model, mut clusters) = cached.parts();
        if refill {
            clusters.grounding = Grounding::RefillAirJumps(1);
        }
        clusters.settled = Some(&mut cache);
        clusters.sweep = Some(&mut sample);
        let mut result = step_motion(model, &mut clusters, ctx);
        let (model, mut clusters) = reference.parts();
        clusters.sweep = Some(&mut reference_sample);
        let expected = step_motion(model, &mut clusters, ctx);
        if refill && reference.ground.on_ground {
            reference.jump.air_jumps_available = 1;
        }
        assert_eq!(cached, reference, "tick {tick}");
        assert_eq!(sample, reference_sample, "tick {tick}");
        assert_eq!(result.support, expected.support, "tick {tick}");
        assert_eq!(result.supporting_contact(), expected.supporting_contact(), "tick {tick}");
        assert_eq!(result.surface_normal, expected.surface_normal, "tick {tick}");
        assert_eq!(result.events.contacts, expected.events.contacts, "tick {tick}");
        assert_eq!(result.events.ground_contact, expected.events.ground_contact);
        assert_eq!(result.events.reset, expected.events.reset);
        if cache.reused() && !observed_reuse {
            assert!(!result.events.contacts.is_empty());
            result.events.contacts.clear();
        }
        observed_reuse |= cache.reused();
        if matches!(tick, 79 | 99 | 219) {
            assert!(cache.reused(), "tick {tick}: {:?}", cache.status());
        }
        if matches!(tick, 80 | 100 | 110) {
            assert!(!cache.reused());
        }
        if tick == 180 {
            assert!(!cache.reused());
            assert_eq!(result.events.reset, Some(ResetCause::Hazard));
        }
        if matches!(tick, 198 | 200 | 205 | 210 | 213 | 215) {
            assert!(!cache.reused());
        }
        if tick == 220 {
            assert!(!cache.reused());
            assert_eq!(result.events.ground_contact, GroundContactTransition::LeftGround);
            assert!(cached.kinematics.vel.y > 0.0);
        }
    }
}

fn step(
    model: &mut MotionModel,
    world: &World,
    scratch: &mut BodyClusterScratch,
    frame: MotionFrame,
    input: InputState,
) -> MotionStepResult {
    let mut clusters = scratch.as_mut();
    step_motion(
        model,
        &mut clusters,
        MotionStepContext {
            kernels: None,
            admission: None,
            world,
            input,
            frame,
            facing_intent: 0.0,
            dt: DT,
            contact: crate::movement::body_contact::BodyContactField::NONE,
            pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        },
    )
}

/// A driver that commands the crawler forward on its side axis. A crawler
/// advances only on a command; a test that wants it to crawl says so.
fn crawl_forward() -> InputState {
    InputState {
        axes: LocalAxes::new(1.0, 0.0),
        ..InputState::default()
    }
}

fn one_free_tick(model: &mut MotionModel, frame: MotionFrame, input: InputState) -> (Vec2, Vec2) {
    let world = empty_world();
    let start = Vec2::splat(500.0);
    let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
    step(model, &world, &mut scratch, frame, input);
    let clusters = scratch.as_mut();
    (clusters.kinematics.pos - start, clusters.kinematics.vel)
}

#[test]
fn grounded_spawn_initializes_without_a_landing_edge() {
    let world = floor_world();
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
    scratch.kinematics.pos = Vec2::new(100.0, 400.0 - scratch.kinematics.size().y * 0.5);
    scratch.ground = crate::BodyGroundState::uninitialized();

    let result = step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );

    assert!(scratch.ground.on_ground);
    assert!(scratch.ground.contact_initialized);
    assert_eq!(
        result.events.ground_contact,
        GroundContactTransition::InitializedGrounded
    );
}

#[test]
fn airborne_spawn_can_land_during_its_first_tick() {
    let world = floor_world();
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
    // Start beyond the resting-contact slop but close enough that a fast
    // downward spawn crosses the floor during this first 1/60 s step.
    scratch.kinematics.pos = Vec2::new(100.0, 394.0 - scratch.kinematics.size().y * 0.5);
    scratch.kinematics.vel = Vec2::new(0.0, 600.0);
    scratch.ground = crate::BodyGroundState::uninitialized();

    let result = step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );

    assert!(scratch.ground.on_ground);
    assert_eq!(
        result.events.ground_contact,
        GroundContactTransition::Landed {
            impact_speed: 600.0,
            // A body that jumped and came down chose to be here.
            involuntary: false,
        }
    );
}

#[test]
fn airborne_spawn_initializes_without_fabricating_a_transition() {
    let world = floor_world();
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(100.0, 100.0), AbilitySet::default());
    scratch.ground = crate::BodyGroundState::uninitialized();

    let result = step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );

    assert!(!scratch.ground.on_ground);
    assert_eq!(
        result.events.ground_contact,
        GroundContactTransition::InitializedAirborne
    );
}

fn rotate(v: Vec2, radians: f32) -> Vec2 {
    let (sin, cos) = radians.sin_cos();
    Vec2::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y)
}

#[test]
fn all_three_policies_are_covariant_under_an_arbitrary_frame_rotation() {
    let angle = 0.731_f32;
    let acceleration = Vec2::new(130.0, 900.0);
    let base = MotionFrame::from_acceleration(acceleration).expect("non-zero acceleration");
    let rotated =
        MotionFrame::from_acceleration(rotate(acceleration, angle)).expect("non-zero acceleration");
    let input = InputState {
        axes: LocalAxes::new(0.6, -0.2),
        ..InputState::default()
    };

    for mut model in [
        MotionModel::axis_swept(AxisSweptParams::default()),
        MotionModel::surface_momentum(MomentumParams::default()),
        MotionModel::adhesive_crawler(CrawlerParams::default()),
    ] {
        let mut rotated_model = model.clone();
        let (base_delta, base_vel) = one_free_tick(&mut model, base, input);
        let (rotated_delta, rotated_vel) = one_free_tick(&mut rotated_model, rotated, input);

        assert!(
            (rotate(base_delta, angle) - rotated_delta).length() < 1e-3,
            "{:?}: rotated displacement {rotated_delta:?} != rotation of {base_delta:?}",
            model.kind()
        );
        assert!(
            (rotate(base_vel, angle) - rotated_vel).length() < 1e-3,
            "{:?}: rotated velocity {rotated_vel:?} != rotation of {base_vel:?}",
            model.kind()
        );
    }
}

#[test]
fn zero_acceleration_retains_the_explicitly_supplied_orientation() {
    // The environment defines "down" toward +X while applying NO force. The
    // body must not fall, and local input must still be interpreted in the
    // supplied basis — zero force never means "return to normal gravity".
    let basis = AccelerationFrame::new(Vec2::new(1.0, 0.0));
    let frame = MotionFrame::new(basis, Vec2::ZERO);
    assert_eq!(frame.down(), Vec2::new(1.0, 0.0));
    assert_eq!(frame.acceleration(), Vec2::ZERO);

    let run_input = InputState {
        axes: LocalAxes::new(1.0, 0.0),
        ..InputState::default()
    };
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let (_, vel) = one_free_tick(&mut model, frame, run_input);
    // No component along the supplied down axis (no gravity), all motion on
    // the supplied side axis (which is world -Y for down = +X).
    assert!(
        vel.dot(frame.down()).abs() < 1e-4,
        "zero acceleration must not accelerate the body along down: {vel:?}"
    );
    assert!(
        vel.dot(frame.side()) > 1.0,
        "local +x input must run along the SUPPLIED side axis: {vel:?}"
    );
}

#[test]
fn lateral_acceleration_does_not_rotate_the_supplied_basis() {
    // Ordinary down basis plus a lateral inertial component: the body feels
    // the full world acceleration vector, but its side/down axes — and the
    // interpretation of controller intent — do not tilt toward the net force.
    let basis = AccelerationFrame::new(Vec2::new(0.0, 1.0));
    let lateral = MotionFrame::new(basis, Vec2::new(300.0, 900.0));
    assert_eq!(lateral.down(), Vec2::new(0.0, 1.0));
    assert_eq!(lateral.side(), Vec2::new(1.0, 0.0));

    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let (_, vel) = one_free_tick(&mut model, lateral, InputState::default());
    // Descent accrues from the acceleration's projection on the SUPPLIED down
    // axis (900·dt), not from the magnitude of the tilted net vector.
    assert!(
        (vel.dot(lateral.down()) - 900.0 * DT).abs() < 1.0,
        "descent must follow the supplied down axis: {vel:?}"
    );
}

#[test]
fn a_frame_change_is_not_a_model_change_and_preserves_private_state() {
    // AXIS: an in-flight coyote window — model-private maneuver state inside
    // the AxisSwept variant — survives a frame rotation.
    let world = empty_world();
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::default());
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let MotionModel::AxisSwept(axis) = &mut model else {
        unreachable!();
    };
    axis.state.coyote_timer = 0.08;
    let rotated = MotionFrame::from_acceleration(rotate(Vec2::new(0.0, 900.0), 0.4)).unwrap();
    step(
        &mut model,
        &world,
        &mut scratch,
        rotated,
        InputState::default(),
    );
    let MotionModel::AxisSwept(axis) = &model else {
        unreachable!();
    };
    assert!(
        (axis.state.coyote_timer - (0.08 - DT)).abs() < 1e-4,
        "a frame rotation must decay, not reset, the coyote window: {}",
        axis.state.coyote_timer
    );

    // SURFACE MOMENTUM: riding state (surface identity, arc position, speed)
    // survives a slow per-tick rotation of the frame.
    let chain = SurfaceChain::open(
        "long_floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(4_000.0, 600.0)],
    );
    let world = World::new(
        "rotating_frame_ride",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        Vec::new(),
    )
    .with_chains(vec![chain]);
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::default());
    let mut model = MotionModel::surface_momentum(MomentumParams::default());
    let MotionModel::SurfaceMomentum(motion) = &mut model else {
        unreachable!();
    };
    motion.state = SurfaceMotion::Riding {
        on: SurfaceRef::Chain(0),
        s: 600.0,
        v_t: 400.0,
    };
    let mut last_s = 600.0;
    for tick in 0..20 {
        let angle = tick as f32 * 0.01;
        let frame = MotionFrame::from_acceleration(rotate(Vec2::new(0.0, 900.0), angle)).unwrap();
        step(
            &mut model,
            &world,
            &mut scratch,
            frame,
            InputState::default(),
        );
        let MotionModel::SurfaceMomentum(motion) = &model else {
            unreachable!();
        };
        let SurfaceMotion::Riding { on, s, .. } = motion.state else {
            panic!("tick {tick}: frame rotation shed the rider (state reset)");
        };
        assert_eq!(on, SurfaceRef::Chain(0));
        assert!(s > last_s, "tick {tick}: ride must keep advancing");
        last_s = s;
    }

    // ADHESIVE CRAWLER: an attachment survives the frame flipping upside
    // down — adhesion is policy-private state, not a gravity fact.
    let floor = Block::solid("floor", Vec2::new(400.0, 600.0), Vec2::new(400.0, 40.0));
    let world = World::new(
        "crawler_frame_flip",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        vec![floor],
    );
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 500.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
    let down = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    for _ in 0..240 {
        step(
            &mut model,
            &world,
            &mut scratch,
            down,
            InputState::default(),
        );
    }
    let MotionModel::AdhesiveCrawler(crawler) = &model else {
        unreachable!();
    };
    assert!(
        crawler.state.is_attached(),
        "crawler must land and attach under ordinary gravity"
    );
    let attachment = crawler.state.attachment();
    let up = MotionFrame::from_direction(Vec2::new(0.0, -1.0), 900.0);
    step(&mut model, &world, &mut scratch, up, InputState::default());
    let MotionModel::AdhesiveCrawler(crawler) = &model else {
        unreachable!();
    };
    assert_eq!(
        crawler.state.attachment(),
        attachment,
        "flipping the frame must not shed or reorient the clung surface"
    );
}

#[test]
fn cross_policy_switches_preserve_shared_state_and_initialize_only_destination_state() {
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
    scratch.kinematics.pos = Vec2::new(12.0, 34.0);
    scratch.kinematics.vel = Vec2::new(56.0, -78.0);
    scratch.kinematics.facing = -1.0;
    scratch.dash.charges_available = 2;
    scratch.jump.air_jumps_available = 1;
    let before = scratch.kinematics;

    // Accumulated axis-private maneuver state, inside the variant.
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let MotionModel::AxisSwept(axis) = &mut model else {
        unreachable!();
    };
    axis.state.coyote_timer = 0.1;
    axis.state.wall_hold = crate::WallHold::Clinging;
    axis.state.dash_timer = 0.05;

    // Same-variant refresh first: parameters change, maneuver state survives
    // by construction.
    let mut refreshed = AxisSweptParams::default();
    refreshed.locomotion.max_run_speed += 50.0;
    switch_motion_model(&mut model, MotionModelSpec::AxisSwept(refreshed));
    let MotionModel::AxisSwept(axis) = &model else {
        panic!("same-variant refresh changed movement policy");
    };
    assert_eq!(axis.state.coyote_timer, 0.1, "refresh keeps coyote grace");
    assert!(axis.state.wall_hold.is_held(), "refresh keeps wall engagement");
    assert_eq!(axis.state.dash_timer, 0.05, "refresh keeps dash maneuver");

    // Axis → surface momentum: shared world state untouched, destination
    // begins Airborne on lane 0 (no route search, no teleport).
    switch_motion_model(
        &mut model,
        MotionModelSpec::SurfaceMomentum(MomentumParams::default()),
    );
    assert_eq!(scratch.kinematics, before);
    let MotionModel::SurfaceMomentum(motion) = &model else {
        panic!("surface destination was not installed");
    };
    assert_eq!(motion.state, SurfaceMotion::Airborne);
    assert_eq!(motion.depth_lane, 0);

    // Simulate accumulated surface-private state, then switch back to axis:
    // shared state still untouched; the axis policy's maneuver state is the
    // fresh default (the old variant value is gone WITH its private state)
    // while body RESOURCES (dash charges, air jumps) survive on the clusters.
    let MotionModel::SurfaceMomentum(motion) = &mut model else {
        unreachable!();
    };
    motion.state = SurfaceMotion::Riding {
        on: SurfaceRef::Chain(1),
        s: 250.0,
        v_t: 800.0,
    };
    motion.depth_lane = -1;
    switch_motion_model(
        &mut model,
        MotionModelSpec::AxisSwept(AxisSweptParams::default()),
    );
    assert_eq!(
        scratch.kinematics, before,
        "shared world state must survive"
    );
    assert_eq!(model.kind(), MotionModelKind::AxisSwept);
    let MotionModel::AxisSwept(axis) = &model else {
        unreachable!();
    };
    assert_eq!(
        axis.state,
        crate::movement::AxisManeuverState::default(),
        "destination maneuver state is initialized, never imported"
    );
    assert_eq!(axis.state.coyote_timer, 0.0, "no imported coyote grace");
    assert!(!axis.state.wall_hold.is_held(), "no imported wall engagement");
    assert_eq!(axis.state.dash_timer, 0.0, "no imported dash maneuver");
    assert_eq!(scratch.dash.charges_available, 2, "resources preserved");
    assert_eq!(scratch.jump.air_jumps_available, 1, "resources preserved");

    // Surface → axis → surface round trip initialized only destination-private
    // state: the re-entered surface policy is Airborne again (its old ride was
    // its own private state, legitimately gone), still on the unchanged pose.
    switch_motion_model(
        &mut model,
        MotionModelSpec::SurfaceMomentum(MomentumParams::default()),
    );
    assert_eq!(scratch.kinematics, before);
    let MotionModel::SurfaceMomentum(motion) = &model else {
        panic!("surface destination was not installed");
    };
    assert_eq!(motion.state, SurfaceMotion::Airborne);

    // → crawler: begins detached; acquires support only via its own contact
    // rule on a later tick.
    switch_motion_model(
        &mut model,
        MotionModelSpec::AdhesiveCrawler(CrawlerParams::default()),
    );
    assert_eq!(scratch.kinematics, before);
    let MotionModel::AdhesiveCrawler(crawler) = &model else {
        panic!("crawler destination was not installed");
    };
    assert_eq!(crawler.state, CrawlerState::DETACHED);
}

/// The adhesive crawler now SAYS when it attaches and detaches.
///
/// the edge is derived in `step_adhesive_crawler` from the attachment either
/// side of the step, NOT pushed at the eight sites inside `step_crawler` that
/// detach or re-attach. `step_crawler` has several early returns, so an
/// emit-at-the-end rule inside it would silently skip the paths that exit early
/// — and a missing edge in a causal log reads as "it did not happen".
#[test]
fn the_crawler_announces_its_attach_and_detach_edges() {
    let floor = Block::solid("floor", Vec2::new(400.0, 600.0), Vec2::new(400.0, 40.0));
    let world = World::new(
        "crawler_edges",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        vec![floor],
    );
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 500.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
    let down = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);

    // Fall until it seats. Exactly ONE tick may claim the attach.
    let mut attach_ticks = Vec::new();
    for tick in 0..240 {
        let result = step(
            &mut model,
            &world,
            &mut scratch,
            down,
            InputState::default(),
        );
        if result
            .events
            .operations
            .contains(&crate::movement::MovementOp::CrawlAttach)
        {
            attach_ticks.push(tick);
        }
        assert!(
            !result
                .events
                .operations
                .contains(&crate::movement::MovementOp::CrawlDetach),
            "tick {tick}: nothing detached — the body only ever fell and landed"
        );
    }
    assert_eq!(
        attach_ticks.len(),
        1,
        "the attach is an EDGE: exactly one tick may claim it, not every tick the \
         crawler is attached. Ticks that claimed it: {attach_ticks:?}"
    );
    let MotionModel::AdhesiveCrawler(crawler) = &model else {
        unreachable!();
    };
    assert!(crawler.state.is_attached(), "and it is attached afterwards");

    // Now take the surface away. The detach must announce itself on the tick it
    // happens, from the same derivation.
    let empty = World::new(
        "crawler_edges_empty",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        Vec::new(),
    );
    let result = step(
        &mut model,
        &empty,
        &mut scratch,
        down,
        InputState::default(),
    );
    assert!(
        result
            .events
            .operations
            .contains(&crate::movement::MovementOp::CrawlDetach),
        "the surface vanished, so the crawler detached — and a detach nobody \
         publishes is the state this test exists to end. ops={:?}",
        result.events.operations
    );
}

/// ⭐ A CRAWLER MOVES ON ITS DRIVER'S COMMAND ONLY (Q85).
///
/// A `stand_still` brain commands no motion. The crawl pace is a policy
/// fact, so a crawler that read only its pace and facing would crawl under
/// that brain. Here a crawler seats on a floor and is given no command for
/// two seconds: it stays where it clings. The control is the same crawler
/// given a command, which crawls.
#[test]
fn a_crawler_given_no_command_stays_where_it_clings() {
    let floor = Block::solid("floor", Vec2::new(0.0, 600.0), Vec2::new(2000.0, 200.0));
    let world = World::new("crawler_still", Vec2::splat(10_000.0), Vec2::splat(500.0), vec![floor]);
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let seated = |input: InputState| {
        let mut scratch =
            BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 560.0), AbilitySet::default());
        scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
        scratch.kinematics.facing = 1.0;
        let mut model = MotionModel::adhesive_crawler(CrawlerParams {
            crawl_speed: 120.0,
            ..CrawlerParams::default()
        });
        for _ in 0..120 {
            step(&mut model, &world, &mut scratch, frame, InputState::default());
        }
        let attached = matches!(&model, MotionModel::AdhesiveCrawler(c) if c.state.is_attached());
        assert!(attached, "premise: the crawler never seated on the floor");
        let start = scratch.kinematics.pos;
        for _ in 0..120 {
            step(&mut model, &world, &mut scratch, frame, input);
        }
        (scratch.kinematics.pos - start).length()
    };
    let still = seated(InputState::default());
    assert!(still < 0.5, "a crawler given no command crawled {still:.1}px");
    let moved = seated(crawl_forward());
    assert!(moved > 100.0, "control: a crawler given a command crawled only {moved:.1}px");
}

#[test]
fn the_crawler_crawls_wraps_a_convex_corner_and_keeps_gluing() {
    // A lone solid block: the crawler lands on top, crawls right, wraps the
    // convex corner onto the right face (outward normal +X), and keeps
    // crawling down that face — under unchanged downward gravity.
    let block = Block::solid("island", Vec2::new(400.0, 600.0), Vec2::new(200.0, 200.0));
    let world = World::new(
        "crawler_corner",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        vec![block],
    );
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 560.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    scratch.kinematics.facing = 1.0;
    let mut model = MotionModel::adhesive_crawler(CrawlerParams {
        crawl_speed: 120.0,
        ..CrawlerParams::default()
    });
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);

    let mut seen_wall_cling = false;
    for _ in 0..600 {
        let result = step(
            &mut model,
            &world,
            &mut scratch,
            frame,
            crawl_forward(),
        );
        let MotionModel::AdhesiveCrawler(crawler) = &model else {
            unreachable!();
        };
        if let Some(normal) = crawler.state.attached_normal(&world) {
            assert_eq!(
                result.surface_normal, normal,
                "published support fact must be the clung normal"
            );
            if normal.x > 0.5 {
                seen_wall_cling = true;
                assert!(
                    scratch.kinematics.pos.x > 600.0,
                    "clinging to the right face means standing beside it: {:?}",
                    scratch.kinematics.pos
                );
                break;
            }
        }
    }
    assert!(
        seen_wall_cling,
        "the crawler never wrapped the convex corner onto the wall face"
    );
}

/// O5 evidence: the published support is a SEMANTIC fact selected by contact
/// kind. A grounded body shoved against a wall keeps its FLOOR support normal;
/// the lateral contact can never masquerade as support (the old last-nonzero-
/// contact rule published the wall normal here).
#[test]
fn a_wall_graze_never_masquerades_as_support() {
    use crate::collision_semantics::ContactKind;
    let world = World::new(
        "support_facts",
        Vec2::new(1000.0, 600.0),
        Vec2::new(200.0, 100.0),
        vec![
            Block::solid("floor", Vec2::new(0.0, 400.0), Vec2::new(1000.0, 40.0)),
            Block::solid("wall", Vec2::new(300.0, 0.0), Vec2::new(40.0, 400.0)),
        ],
    );
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    // Standing on the floor, hard against the wall's left face.
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(285.0, 377.0), AbilitySet::default());
    scratch.ground.on_ground = true;
    let mut result = MotionStepResult::from_events(crate::movement::FrameEvents::default(), frame);
    for _ in 0..3 {
        let input = InputState {
            axes: LocalAxes::new(1.0, 0.0), // run INTO the wall
            ..InputState::default()
        };
        result = step(&mut model, &world, &mut scratch, frame, input);
    }
    assert!(
        result
            .events
            .contacts
            .iter()
            .any(|c| c.kind == ContactKind::Side),
        "the wall contact is present, classified as Side: {:?}",
        result.events.contacts
    );
    assert_eq!(
        result.surface_normal,
        Vec2::new(0.0, -1.0),
        "support is the FLOOR, not the last lateral contact"
    );
    assert_eq!(result.support, SupportFact::Supported);
    let contact = result.supporting_contact().unwrap();
    assert_eq!(contact.kind, ContactKind::Support);
    assert_eq!(contact.normal, Vec2::new(0.0, -1.0));
}

/// O5 evidence: an attached crawler publishes an ATTACHMENT support fact whose
/// normal is the clung surface (independent of the frame), and an airborne body
/// publishes Airborne with the frame-up fallback normal.
#[test]
fn attachment_and_airborne_support_facts_are_semantic() {
    let world = World::new(
        "support_facts_crawler",
        Vec2::new(1000.0, 600.0),
        Vec2::new(200.0, 100.0),
        vec![Block::solid(
            "wall",
            Vec2::new(300.0, 0.0),
            Vec2::new(40.0, 600.0),
        )],
    );
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);

    // A crawler clung to the wall's LEFT face (normal (-1,0)) under ordinary
    // down gravity: support is the attachment, not the gravity floor.
    let mut model = MotionModel::AdhesiveCrawler(crate::movement::AdhesiveCrawlerMotion {
        params: CrawlerParams::default(),
        state: CrawlerState::attached(Vec2::new(-1.0, 0.0)),
        ..Default::default()
    });
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(276.0, 300.0), AbilitySet::default());
    let result = step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );
    assert_eq!(result.support, SupportFact::Attached);
    assert_eq!(result.supporting_contact().unwrap().normal, Vec2::new(-1.0, 0.0));
    assert_eq!(result.surface_normal, Vec2::new(-1.0, 0.0));

    // A free-falling axis body far from any surface: Airborne + frame-up.
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(700.0, 100.0), AbilitySet::default());
    let result = step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );
    assert_eq!(result.support, SupportFact::Airborne);
    assert_eq!(result.surface_normal, Vec2::new(0.0, -1.0));
}

#[test]
fn a_crawler_released_under_a_chain_falls_to_the_floor() {
    let ceiling = SurfaceChain::closed_loop("overhang", vec![
        Vec2::new(200.0, 120.0),
        Vec2::new(400.0, 120.0),
        Vec2::new(400.0, 200.0),
        Vec2::new(200.0, 200.0),
    ]);
    let world = World::new(
        "crawler_drop",
        Vec2::splat(1000.0),
        Vec2::splat(500.0),
        vec![Block::solid("floor", Vec2::new(0.0, 450.0), Vec2::new(1000.0, 40.0))],
    ).with_chains(vec![ceiling]);
    let frame = MotionFrame::from_direction(Vec2::Y, 900.0);
    let start = Vec2::new(300.0, 208.0);
    let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    let (s, _) = world.chains[0].project(start);
    assert!(world.chains[0].frame_at(s).normal.dot(Vec2::Y) > 0.99);
    let mut model = MotionModel::AdhesiveCrawler(crate::movement::AdhesiveCrawlerMotion {
        params: CrawlerParams::default(),
        state: CrawlerState::attached_to_chain(0, s),
        ..Default::default()
    });
    let wait = step(&mut model, &world, &mut scratch, frame, InputState::default());
    assert_eq!(wait.support, SupportFact::Attached);
    let MotionModel::AdhesiveCrawler(crawler) = &mut model else { unreachable!() };
    crawler.detach();
    let release = step(&mut model, &world, &mut scratch, frame, InputState::default());
    assert_eq!(release.support, SupportFact::Airborne);
    for _ in 0..120 {
        step(&mut model, &world, &mut scratch, frame, InputState::default());
    }
    let MotionModel::AdhesiveCrawler(crawler) = &model else { unreachable!() };
    assert_eq!(crawler.state.attached_normal(&world), Some(Vec2::NEG_Y));
}

#[test]
fn a_crawler_can_right_itself_before_a_short_ceiling_drop_lands() {
    let world = World::new(
        "crawler_short_drop",
        Vec2::splat(500.0),
        Vec2::splat(250.0),
        vec![
            Block::solid("ceiling", Vec2::new(0.0, 100.0), Vec2::new(500.0, 40.0)),
            Block::solid("floor", Vec2::new(0.0, 260.0), Vec2::new(500.0, 40.0)),
        ],
    );
    let frame = MotionFrame::from_direction(Vec2::Y, 1440.0);
    let start = Vec2::new(250.0, 162.5);
    let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(78.0, 45.0);
    let mut model = MotionModel::AdhesiveCrawler(crate::movement::AdhesiveCrawlerMotion {
        state: CrawlerState::attached(Vec2::Y),
        ..Default::default()
    });
    let waiting = step(&mut model, &world, &mut scratch, frame, InputState::default());
    assert_eq!(waiting.support, SupportFact::Attached);
    let MotionModel::AdhesiveCrawler(crawler) = &mut model else { unreachable!() };
    crawler.detach();
    let mut last_air_down = Vec2::NEG_Y;
    for _ in 0..60 {
        let result = step(&mut model, &world, &mut scratch, frame, InputState::default());
        if result.support != SupportFact::Airborne {
            assert!(last_air_down.dot(Vec2::Y) > 0.85, "{last_air_down:?}");
            return;
        }
        last_air_down = scratch.kinematics.material.orthogonal().y_axis;
    }
    panic!("the drop did not land");
}

#[test]
fn a_rooted_crawler_lunges_and_stops_at_the_floor_edge() {
    use crate::snapshot::{Reader, SnapshotState};
    let world = World::new(
        "crawler_lunge",
        Vec2::splat(1000.0),
        Vec2::splat(500.0),
        vec![Block::solid("ledge", Vec2::new(0.0, 450.0), Vec2::new(300.0, 40.0))],
    );
    let frame = MotionFrame::from_direction(Vec2::Y, 900.0);
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(260.0, 430.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
    let input = InputState { holds_floor_edge: true, ..Default::default() };
    for _ in 0..60 {
        step(&mut model, &world, &mut scratch, frame, input);
    }
    assert_eq!(model.ground_speed(scratch.kinematics.vel), Some(0.0));
    let start = scratch.kinematics.pos;

    scratch.kinematics.vel = Vec2::new(240.0, 0.0);
    assert!(model.hold_velocity(0.4));
    let mut bytes = Vec::new();
    model.encode(&mut bytes);
    let mut model = MotionModel::decode(&mut Reader::new(&bytes)).unwrap();
    for _ in 0..6 {
        step(&mut model, &world, &mut scratch, frame, input);
    }
    assert!(scratch.kinematics.pos.x > start.x + 20.0);
    for _ in 0..60 {
        step(&mut model, &world, &mut scratch, frame, input);
    }
    assert!(scratch.kinematics.pos.x > 298.0 && scratch.kinematics.pos.x <= 300.5);
    assert!((scratch.kinematics.pos.y - start.y).abs() < 0.5);
    assert_eq!(model.ground_speed(scratch.kinematics.vel), Some(0.0));

    let edge = scratch.kinematics.pos;
    let retreat = InputState { axes: LocalAxes::new(-1.0, 0.0), ..input };
    for _ in 0..12 {
        step(&mut model, &world, &mut scratch, frame, retreat);
    }
    assert!(scratch.kinematics.pos.x < edge.x - 5.0);
    assert_eq!(scratch.kinematics.facing, 1.0);
}

/// O6 evidence: attached crawling is one surface-basis algorithm — the crawler
/// circumnavigates a solid island, wrapping all four convex corners, staying
/// seated one half-thickness off WHICHEVER face it clings to. Every attachment
/// (floor-top, both walls, the underside) exercises the same crawl/corner/seat
/// math; nothing branches on world axes.
#[test]
fn the_crawler_circumnavigates_an_island_gluing_to_all_four_faces() {
    let block = Block::solid("island", Vec2::new(400.0, 600.0), Vec2::new(200.0, 200.0));
    let world = World::new(
        "crawler_lap",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        vec![block],
    );
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 560.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    scratch.kinematics.facing = 1.0;
    let mut model = MotionModel::adhesive_crawler(CrawlerParams {
        crawl_speed: 240.0,
        ..CrawlerParams::default()
    });
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let half = scratch.kinematics.size() * 0.5;

    let mut seen: std::collections::BTreeSet<(i32, i32)> = std::collections::BTreeSet::new();
    for tick in 0..2000 {
        let result = step(
            &mut model,
            &world,
            &mut scratch,
            frame,
            crawl_forward(),
        );
        if let Some(refusal) = result.events.motion_refusal {
            panic!("tick {tick} pose {:?} material {:?} refusal {:?}", scratch.kinematics.pos, scratch.kinematics.material, refusal);
        }
        let MotionModel::AdhesiveCrawler(crawler) = &model else {
            unreachable!();
        };
        let Some(normal) = crawler.state.attached_normal(&world) else {
            continue;
        };
        seen.insert((normal.x.round() as i32, normal.y.round() as i32));
        // Seated: the body lies along every face it clings to, half its
        // THICKNESS off it — on a wall too, where the sprite draws it rotated.
        let pos = scratch.kinematics.pos;
        let (face_coord, want) = match (normal.x.round() as i32, normal.y.round() as i32) {
            (0, -1) => (600.0 - pos.y, half.y), // top face: distance above y=600
            (1, 0) => (pos.x - 600.0, half.y),  // right face at x=600
            (0, 1) => (pos.y - 800.0, half.y),  // underside at y=800
            (-1, 0) => (400.0 - pos.x, half.y), // left face at x=400
            other => panic!("unexpected attachment normal {other:?}"),
        };
        assert!(
            (face_coord - want).abs() <= 2.0,
            "seated {face_coord:.2}px off the {normal:?} face (want ~{want}); \
             a body seated closer than its own extent is INSIDE the geometry"
        );
        if seen.len() == 4 {
            break;
        }
    }
    assert_eq!(
        seen.len(),
        4,
        "the crawler must glue to all four faces in one lap; saw {seen:?}"
    );
}

/// O6 evidence: a crawler falling under an OBLIQUE frame lands on cardinal
/// world geometry and attaches to the SURFACE's true normal (the semantic
/// Support contact), not the frame's anti-down — adhesion is about the
/// surface, and the detached leg is fully frame-covariant.
#[test]
fn an_oblique_frame_crawler_attaches_to_the_landed_surfaces_true_normal() {
    let world = World::new(
        "crawler_oblique_landing",
        Vec2::splat(4_000.0),
        Vec2::splat(500.0),
        vec![Block::solid(
            "floor",
            Vec2::new(0.0, 1000.0),
            Vec2::new(4000.0, 60.0),
        )],
    );
    // Down tilted ~22° off vertical: the fall drifts sideways while dropping.
    let oblique = rotate(Vec2::new(0.0, 1.0), 0.4);
    let frame = MotionFrame::from_direction(oblique, 900.0);
    let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(1200.0, 700.0), AbilitySet::default());
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);

    let mut attached = None;
    for _ in 0..600 {
        step(
            &mut model,
            &world,
            &mut scratch,
            frame,
            crawl_forward(),
        );
        let MotionModel::AdhesiveCrawler(crawler) = &model else {
            unreachable!();
        };
        if let Some(normal) = crawler.state.attached_normal(&world) {
            attached = Some(normal);
            break;
        }
    }
    assert!(
        attached.is_some_and(|normal| normal.distance(Vec2::NEG_Y) < 1.0e-6),
        "the attachment is the FLOOR's outward normal, not -frame.down ({:?})",
        -frame.down()
    );
}

/// O6 headline evidence: TRUE arbitrary-angle attached crawling. A closed
/// surface chain — a square island rotated by an arbitrary 0.731 rad — captures
/// a falling crawler mid-air, and the crawler circumnavigates it: seated one
/// half-thickness off the OBLIQUE surface at every step, transiting all four
/// oblique corners (the polyline walk IS the corner transit), publishing the
/// oblique attachment normal as the support fact. No world-axis case anywhere.
#[test]
fn the_crawler_circumnavigates_an_arbitrarily_rotated_chain_island() {
    let center = Vec2::new(1000.0, 1000.0);
    let square = [
        Vec2::new(-150.0, -150.0),
        Vec2::new(150.0, -150.0),
        Vec2::new(150.0, 150.0),
        Vec2::new(-150.0, 150.0),
    ];
    let points: Vec<Vec2> = square.iter().map(|p| center + rotate(*p, 0.731)).collect();
    let chain = SurfaceChain::closed_loop("oblique_island", points);
    let world = World::new(
        "crawler_oblique_lap",
        Vec2::splat(4_000.0),
        Vec2::splat(500.0),
        vec![],
    )
    .with_chains(vec![chain]);
    let surface = &world.chains[0];

    // Drop the crawler above the island; a slow terminal speed keeps the fall
    // inside the adhesion capture window (adhesion is a touch, not a sweep).
    let mut model = MotionModel::adhesive_crawler(CrawlerParams {
        crawl_speed: 260.0,
        max_fall_speed: 120.0,
    });
    let mut scratch = BodyClusterScratch::new_with_abilities(
        center + Vec2::new(0.0, -320.0),
        AbilitySet::default(),
    );
    scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
    scratch.kinematics.facing = 1.0;
    let body_thick = scratch.kinematics.size().y * 0.5;
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 300.0);

    let mut segments_seen = std::collections::BTreeSet::new();
    let mut attached_ticks = 0u32;
    for _ in 0..2000 {
        let result = step(
            &mut model,
            &world,
            &mut scratch,
            frame,
            crawl_forward(),
        );
        let MotionModel::AdhesiveCrawler(crawler) = &model else {
            unreachable!();
        };
        let Some(crate::movement::CrawlAttachment::Chain { s, .. }) = crawler.state.attachment()
        else {
            continue;
        };
        attached_ticks += 1;
        // Seated: one half-thickness off the OBLIQUE surface, every tick.
        let (_, signed) = surface.project(scratch.kinematics.pos);
        assert!(
            (signed - body_thick).abs() <= 1.0,
            "seated {signed:.2}px off the oblique surface (want ~{body_thick})"
        );
        // The published support fact is the ATTACHED oblique normal.
        let normal = surface.frame_at(s).normal;
        assert_eq!(result.surface_normal, normal);
        assert!(
            normal.x.abs() > 0.05 && normal.y.abs() > 0.05,
            "the attachment normal is genuinely oblique: {normal:?}"
        );
        segments_seen.insert(surface.frame_at(s).segment);
        if segments_seen.len() == 4 && attached_ticks > 60 {
            break;
        }
    }
    assert_eq!(
        segments_seen.len(),
        4,
        "one lap crosses all four oblique faces; saw {segments_seen:?}"
    );
}

// ── The launch channel, through the real gateway ──────────────────────

/// A riding surface-momentum body with a floor under it, running along it.
fn rider_on_a_long_floor() -> (World, BodyClusterScratch, MotionModel) {
    let chain = SurfaceChain::open(
        "long_floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(4_000.0, 600.0)],
    );
    let world = World::new(
        "launch_channel",
        Vec2::splat(10_000.0),
        Vec2::splat(500.0),
        Vec::new(),
    )
    .with_chains(vec![chain]);
    let scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::default());
    let mut model = MotionModel::surface_momentum(MomentumParams::default());
    let MotionModel::SurfaceMomentum(motion) = &mut model else {
        unreachable!();
    };
    motion.state = SurfaceMotion::Riding {
        on: SurfaceRef::Chain(0),
        s: 600.0,
        v_t: 400.0,
    };
    (world, scratch, model)
}

/// The reader's half of the knockback seam, entered where production enters
/// it.
///
/// `BodyFlightState::pending_launch` is written by a damage reaction that holds
/// no world and no `MotionModel`; `step_motion` is the one place that can hand it
/// over. This asserts the handover happens and that the model acts on it — a
/// running body, hit upward and back, ends the tick AIRBORNE rather than still
/// riding at its old speed.
#[test]
fn a_pending_launch_takes_a_rider_off_the_floor_through_step_motion() {
    let (world, mut scratch, mut model) = rider_on_a_long_floor();
    let frame = MotionFrame::from_acceleration(Vec2::new(0.0, 900.0)).unwrap();

    {
        let clusters = scratch.as_mut();
        clusters.flight.pending_launch = Vec2::new(-360.0, -260.0);
    }
    step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );

    let MotionModel::SurfaceMomentum(motion) = &model else {
        unreachable!();
    };
    assert!(
        matches!(motion.state, SurfaceMotion::Airborne),
        "a launch with an off-surface component must END the ride: {:?}",
        motion.state
    );
    let clusters = scratch.as_mut();
    assert!(
        clusters.kinematics.vel.y < 0.0,
        "and the body must actually be moving away from the floor: {:?}",
        clusters.kinematics.vel
    );
}

/// The channel is DRAINED, not merely read. A launch that stayed set would
/// re-fire every tick and a body would never come down — the failure mode of a
/// one-shot written into persistent state.
#[test]
fn the_launch_channel_is_emptied_by_the_step_that_consumes_it() {
    let (world, mut scratch, mut model) = rider_on_a_long_floor();
    let frame = MotionFrame::from_acceleration(Vec2::new(0.0, 900.0)).unwrap();

    {
        let clusters = scratch.as_mut();
        clusters.flight.pending_launch = Vec2::new(-360.0, -260.0);
    }
    step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );
    {
        let clusters = scratch.as_mut();
        assert_eq!(
            clusters.flight.pending_launch,
            Vec2::ZERO,
            "the step that consumed the launch must clear it"
        );
    }

    // And the tick after it, gravity is the only thing acting: the body is
    // slowing its climb rather than being re-launched.
    let climbing = scratch.as_mut().kinematics.vel.y;
    step(
        &mut model,
        &world,
        &mut scratch,
        frame,
        InputState::default(),
    );
    let after = scratch.as_mut().kinematics.vel.y;
    assert!(
        after > climbing,
        "a drained launch does not re-fire; gravity should be pulling the upward \
         velocity back toward zero ({climbing} -> {after})"
    );
}

/// THE CAPABILITY REACHES THE REAL SWEEP — through `step_motion`, with the
/// real controller running.
///
/// So this enters through `step_motion`, holds RIGHT for a full second of ticks
/// against the controller that would overwrite a force, and measures the body.
///
/// the A/B is the assertion. The same run happens twice — once with the
/// body's contact field populated and once with `NONE`, the documented identity
/// — and the free body must travel measurably further. No distance in this test
/// is chosen; both are measured, and if the constraint were inert they would be
/// equal.
#[test]
fn a_grounded_body_walking_into_another_one_is_stopped_by_the_real_sweep() {
    fn walk_right(blockers: &[crate::movement::BodyContactBlocker]) -> f32 {
        let world = floor_world();
        let start = Vec2::new(200.0, 380.0);
        let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
        let mut input = InputState::default();
        input.axes = LocalAxes::new(1.0, 0.0);
        for _ in 0..60 {
            // The mover's own velocity as the snapshot would have recorded it,
            // read before the step that is about to change it.
            let own_velocity = scratch.kinematics.vel;
            let mut clusters = scratch.as_mut();
            step_motion(
                &mut model,
                &mut clusters,
                MotionStepContext {
                    kernels: None,
                    admission: None,
                    world: &world,
                    input,
                    frame,
                    facing_intent: 1.0,
                    dt: DT,
                    contact: crate::movement::body_contact::BodyContactField::moving(
                        blockers,
                        1.0,
                        own_velocity,
                    ),
                    pose_owned_externally: false,
                    recovery_commitment_outstanding: false,
                },
            );
        }
        scratch.as_mut().kinematics.pos.x - start.x
    }

    let free = walk_right(&[]);
    assert!(
        free > 100.0,
        "the fixture never walked anywhere ({free:.1}px), so nothing below \
         measures a constraint",
    );

    // A wall of another body 60px to the right of the start pose.
    let blocker = [crate::movement::BodyContactBlocker::new(
        crate::Aabb::new(Vec2::new(300.0, 380.0), Vec2::new(20.0, 24.0)),
        // Standing there. A stationary blocker leaves the whole gap to the
        // mover, which is what makes this an A/B on the constraint rather than
        // on the gap split.
        Vec2::ZERO,
    )];
    let blocked = walk_right(&blocker);
    assert!(
        blocked < free - 20.0,
        "a body walking into another one travelled {blocked:.1}px against \
         {free:.1}px unobstructed: the constraint is not reaching the sweep, \
         which is exactly how an acceleration term passes its own unit tests \
         and moves nothing in a game",
    );
    assert!(
        blocked > 0.0,
        "the constrained body went backwards ({blocked:.1}px) — this pass may \
         only ever REDUCE motion, never separate bodies",
    );
}

/// TWO BODIES, STEPPED THE WAY THE SCHEDULE STEPS THEM. One snapshot of both
/// poses and both velocities taken before either resolves its controller — what
/// `snapshot_body_contact` does immediately before the integration phase — and
/// then each body driven through the real kernel against it.
///
/// the fixture may not manufacture the velocities, and that is the whole point of it. Every
/// number the constraint divides by here is one the controller produced from input this tick.
///
/// it lands the pair before it drives them. Body contact is a grounded
/// capability by construction, so a fixture that starts walking on tick zero
/// measures two bodies drifting through each other in mid-air and blames the
/// constraint for it.
///
/// Returns `(worst overlap, final overlap, final gap)` in pixels.
fn walk_a_pair(
    gap: f32,
    ticks: usize,
    swap_order: bool,
    input_x: impl Fn(usize) -> (f32, f32),
) -> (f32, f32, f32) {
    const SETTLE: usize = 30;
    let world = floor_world();
    let down = Vec2::new(0.0, 1.0);
    let frame = MotionFrame::from_direction(down, 900.0);
    let size = crate::movement::default_player_body_size();
    let left_x = 400.0;
    let mut bodies = [
        BodyClusterScratch::new_with_abilities(Vec2::new(left_x, 380.0), AbilitySet::default()),
        BodyClusterScratch::new_with_abilities(
            Vec2::new(left_x + size.x + gap, 380.0),
            AbilitySet::default(),
        ),
    ];
    let mut models = [
        MotionModel::axis_swept(AxisSweptParams::default()),
        MotionModel::axis_swept(AxisSweptParams::default()),
    ];
    let mut worst: f32 = 0.0;
    for tick in 0..SETTLE + ticks {
        let axes: [f32; 2] = if tick < SETTLE {
            [0.0, 0.0]
        } else {
            let (a, b) = input_x(tick - SETTLE);
            [a, b]
        };
        // THE SNAPSHOT — one sample, before anybody moves.
        let snapshot: Vec<crate::movement::BodyContactBlocker> = bodies
            .iter()
            .map(|body| {
                crate::movement::BodyContactBlocker::new(
                    body.kinematics.aabb(),
                    body.kinematics.vel,
                )
            })
            .collect();
        // the order these two resolve in must not change the answer, so the
        // caller can reverse it.
        let order: [usize; 2] = if swap_order { [1, 0] } else { [0, 1] };
        for which in order {
            let other = 1 - which;
            let mut input = InputState::default();
            input.axes = LocalAxes::new(axes[which], 0.0);
            let blockers = [snapshot[other]];
            let mut clusters = bodies[which].as_mut();
            step_motion(
                &mut models[which],
                &mut clusters,
                MotionStepContext {
                    kernels: None,
                    admission: None,
                    world: &world,
                    input,
                    frame,
                    facing_intent: axes[which],
                    dt: DT,
                    // `resistance == 1.0` is the value that promises a SOLID,
                    // so it is the value that has to hold exactly.
                    contact: crate::movement::BodyContactField::moving(
                        &blockers,
                        1.0,
                        snapshot[which].entry_velocity,
                    ),
                    pose_owned_externally: false,
                    recovery_commitment_outstanding: false,
                },
            );
        }
        if tick >= SETTLE {
            worst = worst.max(overlap_of(&bodies));
        }
    }
    let settled = overlap_of(&bodies);
    let gap_left = (-separation_of(&bodies)).max(0.0);
    (worst, settled, gap_left)
}

fn separation_of(bodies: &[BodyClusterScratch; 2]) -> f32 {
    bodies[0].kinematics.aabb().max.x - bodies[1].kinematics.aabb().min.x
}

fn overlap_of(bodies: &[BodyClusterScratch; 2]) -> f32 {
    separation_of(bodies).max(0.0)
}

/// TWO BODIES STARTING FROM REST MAY NOT BOTH SPEND ONE GAP.
///
/// The proportional split divides by snapshot velocities, and a snapshot taken before either
/// controller has run reads zero for both bodies, so each was told the gap was entirely its own.
/// `resistance == 1.0` promises a solid; a solid pair sitting a pixel inside each other permanently
/// is that promise broken.
#[test]
fn two_bodies_that_begin_walking_at_each_other_on_one_tick_never_overlap() {
    let both_start = |_tick: usize| -> (f32, f32) { (1.0, -1.0) };
    for gap in [0.25_f32, 0.5, 1.0, 2.0, 4.0, 8.0] {
        for swap in [false, true] {
            let (worst, settled, gap_left) = walk_a_pair(gap, 200, swap, both_start);
            assert_eq!(
                worst, 0.0,
                "two bodies at rest {gap}px apart both spent the gap and \
                 overlapped by {worst:.3}px (settling at {settled:.3}px) — at \
                 resistance 1.0 they are solids and may not be inside each \
                 other at all",
            );
            // and they must actually MEET. Halving the gap unconditionally
            // would also score zero overlap while quietly stopping the pair
            // short of each other, which is the failure this catches.
            assert!(
                gap_left < 0.5,
                "the pair stopped {gap_left:.3}px apart from a {gap}px start: \
                 the shares no longer sum to the gap, so contact now happens \
                 somewhere short of contact",
            );
        }
    }
}

/// AND THE SNAPSHOT IS WRONG ABOUT THIS TICK EVERY TIME EITHER BODY CHANGES
/// ITS MIND, not only when both start from rest — so one body is held against
/// the other while the second starts, stops and reverses at every phase relative
/// to the moment they touch.
///
/// a swept pattern rather than three hand-timed scenarios. Timing a stop
/// to land exactly on the tick of contact by hand is a fixture that passes
/// because the collision missed it; varying the period walks the change across
/// every offset, contact included.
#[test]
fn a_pair_whose_motion_changes_this_tick_still_never_overlaps() {
    for period in 2..12usize {
        // The second body alternates between coming and standing still.
        let stutter = move |tick: usize| -> (f32, f32) {
            let coming = (tick / period) % 2 == 0;
            (1.0, if coming { -1.0 } else { 0.0 })
        };
        // The second body alternates between coming and fleeing — a reversal
        // every `period` ticks, so its entry velocity points the wrong way for
        // the step it is about to take.
        let reversing = move |tick: usize| -> (f32, f32) {
            let coming = (tick / period) % 2 == 0;
            (1.0, if coming { -1.0 } else { 1.0 })
        };
        for (label, drive) in [
            (
                "stops and restarts",
                &stutter as &dyn Fn(usize) -> (f32, f32),
            ),
            ("reverses", &reversing),
        ] {
            for swap in [false, true] {
                let (worst, settled, _) = walk_a_pair(6.0, 240, swap, drive);
                assert_eq!(
                    worst,
                    0.0,
                    "the second body {label} every {period} ticks (resolved {}): \
                     the pair overlapped by {worst:.3}px and settled at \
                     {settled:.3}px",
                    if swap { "second first" } else { "first first" },
                );
            }
        }
    }
}

/// AND A BODY WALKING AT SOMEBODY MERELY STANDING THERE STILL GETS THE WHOLE
/// GAP. The falsifier for the no-evidence share: dividing the gap evenly
/// whenever the snapshot is silent would score zero overlap everywhere and still
/// be wrong, because a lone mover would lose half of every approach to a
/// neighbour that is not contesting it. It costs exactly one tick — the one on
/// which the mover is itself still at rest — and nothing after that.
#[test]
fn a_lone_mover_is_not_charged_for_a_neighbour_that_never_moves() {
    let one_walks = |_tick: usize| -> (f32, f32) { (1.0, 0.0) };
    let (worst, _, gap_left) = walk_a_pair(60.0, 200, false, one_walks);
    assert_eq!(worst, 0.0, "the mover walked into the stationary body");
    assert!(
        gap_left < 0.05,
        "a body walking at a neighbour that never moved stopped {gap_left:.3}px \
         short of it: the no-evidence share is being charged to a mover whose \
         neighbour is not contesting the gap at all",
    );
}

/// A BODY SET DOWN EXACTLY ON THE GROUND CAN STILL WALK.
///
/// A respawn, a room placement or a scripted warp arrives at rest
/// ([`TransitVelocity::Zero`]), and a caller that reuses the body's own resting
/// height moves it sideways onto flat ground. If contact resolves from that pose
/// in a way the controller then refuses, the body is inert for good: grounded, at
/// rest, and deaf to input.
#[test]
fn a_body_transited_flush_with_the_ground_can_still_walk() {
    let world = floor_world();
    let down = Vec2::new(0.0, 1.0);
    let frame = MotionFrame::from_direction(down, 900.0);
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(200.0, 380.0), AbilitySet::default());
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());

    // Let her land and come to rest, so the next pose is her OWN resting height.
    for _ in 0..90 {
        let mut clusters = scratch.as_mut();
        step_motion(
            &mut model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &world,
                input: InputState::default(),
                frame,
                facing_intent: 0.0,
                dt: DT,
                contact: crate::movement::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        );
    }
    let resting = scratch.kinematics.pos;

    // Move her sideways to the same height, exactly as a placement helper does.
    {
        let mut clusters = scratch.as_mut();
        crate::movement::transit_body(
            &mut model,
            &mut clusters,
            Vec2::new(resting.x + 100.0, resting.y),
            crate::movement::TransitVelocity::Zero,
        );
    }
    for _ in 0..30 {
        let mut clusters = scratch.as_mut();
        step_motion(
            &mut model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &world,
                input: InputState::default(),
                frame,
                facing_intent: 0.0,
                dt: DT,
                contact: crate::movement::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        );
    }
    let settled = scratch.kinematics.pos;

    let mut input = InputState::default();
    input.axes = LocalAxes::new(1.0, 0.0);
    for _ in 0..60 {
        let mut clusters = scratch.as_mut();
        step_motion(
            &mut model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &world,
                input,
                frame,
                facing_intent: 1.0,
                dt: DT,
                contact: crate::movement::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        );
    }

    let walked = scratch.kinematics.pos.x - settled.x;
    assert!(
        walked > 20.0,
        "a body set down flush with the ground walked {walked:.2}px in a second \
         of held input — a transit that arrives at rest on flat ground must not \
         leave the body inert",
    );
}

/// ⭐⭐ A HELD BODY BANKS THE LAUNCH THAT WILL FREE IT AND ABSORBS THE ONE THAT
/// WILL NOT.
///
/// ⛔⛔ THE FIRST DEFECT, measured on the pirate's shark 2026-08-27: the kernel
/// drained the pending launch on every step, including steps where a saddle owned
/// the rider's pose and overwrote `vel` with zero straight after. A hit strong
/// enough to end the ride was CONSUMED — the rider tumbled, the dismount fired a
/// stage later, and the body dropped out of the saddle at zero velocity.
///
/// ⛔⛔ AND THE OBVIOUS REPAIR IS TOO BROAD: deferring EVERY launch means a weak hit that flinches a rider
/// and leaves it aboard also staged its travel, and nothing ever spent it. The jab
/// waited in the gateway until the ride ended for a reason of its own — the lease
/// ran out, the player jumped off — and THEN threw the body across the stage,
/// seconds after the hit that caused it.
///
/// ⭐⭐ SO THE ARMS STRADDLE `tumble_speed`, not the ownership flag, because the
/// magnitude is what the rule actually compares. Same body, same tuning, same
/// constraint, same tick budget: only the size of the hit differs. A launch that
/// tumbles is the one that will END the constraint and must outlive the release; a
/// launch that does not is one the constraint ABSORBED, and absorbing it is the
/// whole of what "the saddle held him through that hit" means.
#[test]
fn a_held_body_banks_a_tumbling_launch_and_absorbs_one_that_does_not_tumble() {
    let world = empty_world();
    // Below and above the same threshold. `(400, -300)` is exactly 500 long.
    const TUMBLES_ABOVE: f32 = 400.0;
    let weak = Vec2::new(80.0, -60.0); // 100 — a jab
    let strong = Vec2::new(400.0, -300.0); // 500 — a launch

    let held_tick = |launch: Vec2| -> (BodyClusterScratch, MotionModel) {
        let mut scratch =
            BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::default());
        let mut params = AxisSweptParams::default();
        params.abilities.tumble_speed = TUMBLES_ABOVE;
        let mut model = MotionModel::axis_swept(params);
        {
            let mut clusters = scratch.as_mut();
            clusters.flight.stage_launch(launch, false, Default::default());
            step_motion(
                &mut model,
                &mut clusters,
                MotionStepContext {
                    kernels: None,
                    admission: None,
                    world: &world,
                    input: InputState::default(),
                    frame: MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0),
                    facing_intent: 0.0,
                    dt: DT,
                    contact: crate::movement::body_contact::BodyContactField::NONE,
                    pose_owned_externally: true,
                    recovery_commitment_outstanding: false,
                },
            );
        }
        (scratch, model)
    };

    // ── THE LAUNCH THAT WILL FREE THE BODY IS BANKED. ──
    let (mut banked, mut banked_model) = held_tick(strong);
    assert_eq!(
        banked.as_mut().flight.pending_launch,
        strong,
        "a body whose pose another authority owns spent a TUMBLING launch anyway \
         — the knockback goes into a velocity the constraint overwrites this same \
         tick, so the hit lands and the body never moves"
    );

    // ── THE LAUNCH THE CONSTRAINT ABSORBED IS RETIRED. ──
    let (mut absorbed, mut absorbed_model) = held_tick(weak);
    assert_eq!(
        absorbed.as_mut().flight.pending_launch,
        Vec2::ZERO,
        "a hit too weak to tumble stayed staged under the constraint — it is now \
         waiting for whatever releases the pose NEXT, which is how a jab landed \
         seconds later as a launch"
    );

    // ── AND THE RELEASE TELLS THEM APART. Without this pair the two assertions
    //    above are equally satisfied by a kernel that drops every launch and by
    //    one that spends none. ──
    let release = |scratch: &mut BodyClusterScratch, model: &mut MotionModel| {
        let mut clusters = scratch.as_mut();
        step_motion(
            model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &world,
                input: InputState::default(),
                frame: MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0),
                facing_intent: 0.0,
                dt: DT,
                contact: crate::movement::body_contact::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        );
    };
    release(&mut banked, &mut banked_model);
    let freed = banked.as_mut();
    assert_eq!(
        freed.flight.pending_launch,
        Vec2::ZERO,
        "the banked launch was still staged after a free tick, so it is not being \
         spent at all rather than being deferred"
    );
    assert!(
        freed.kinematics.vel.x > 1.0,
        "the released body carries no lateral knockback ({:?}), so the tumbling \
         launch was dropped rather than deferred",
        freed.kinematics.vel
    );

    release(&mut absorbed, &mut absorbed_model);
    let after = absorbed.as_mut();
    assert!(
        after.kinematics.vel.x.abs() < 1.0,
        "a flinch the constraint absorbed reappeared as travel ({:?}) on the tick \
         the pose was released — which is the stale-knockback bug, arriving \
         exactly one release late",
        after.kinematics.vel
    );
}

/// A HELD BODY PINNED INSIDE SOLID DOES NOT LAND.
///
/// `pirate_sky_lookout` (MEASURED by `room_census`): Iron Mary rode her shark
/// into the ceiling, the saddle pinned her inside the ceiling tiles, and she
/// "landed" on every tick of the fight — 1,739 `Land` sounds in 30 s. The
/// kernel pushed her out onto a surface, the saddle put her back, and the
/// ground baseline (invalidated by the saddle, as it should be) read each
/// push-out as an arrival.
///
/// The ceiling and carried-floor cases above never bury the body, so neither
/// could see this. A held body's position is its holder's, so nothing it
/// touches while held is a landing of its own.
#[test]
fn a_held_body_pinned_inside_solid_does_not_land() {
    let world = World::new(
        "saddle_in_the_ceiling",
        Vec2::new(1000.0, 600.0),
        Vec2::new(200.0, 300.0),
        vec![Block::solid("ceiling", Vec2::ZERO, Vec2::new(1000.0, 32.0))],
    );
    let frame = MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
    // As the census found her: 70x56 at y = -8, so her feet are 20 px into a
    // 32 px ceiling and the rest of her is above the room. The shallow way out
    // is UP, onto the ceiling's top face.
    scratch.kinematics.canonical_size = Vec2::new(70.0, 56.0);
    let pinned = Vec2::new(300.0, -8.0);
    let mut landings = 0;
    for _ in 0..60 {
        // THE SADDLE: place, stop, and invalidate the contact baseline.
        scratch.kinematics.pos = pinned;
        scratch.kinematics.vel = Vec2::ZERO;
        scratch.ground.invalidate();
        let mut clusters = scratch.as_mut();
        let result = step_motion(
            &mut model,
            &mut clusters,
            MotionStepContext {
                kernels: None,
                admission: None,
                world: &world,
                input: InputState::default(),
                frame,
                facing_intent: 0.0,
                dt: DT,
                contact: crate::movement::body_contact::BodyContactField::NONE,
                pose_owned_externally: true,
                recovery_commitment_outstanding: false,
            },
        );
        if matches!(result.events.ground_contact, GroundContactTransition::Landed { .. }) {
            landings += 1;
        }
    }
    assert_eq!(landings, 0, "a held body pinned in the ceiling landed {landings} times in 60 ticks");
}

/// A momentum boost is folded where the kernel reads its params and spent on
/// the step's clock. The authored params are never written, so its expiry
/// needs no restore.
#[test]
fn a_momentum_boost_lifts_the_run_cap_without_writing_the_params() {
    let chain = SurfaceChain::open(
        "long_floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(40_000.0, 600.0)],
    );
    let world = World::new(
        "boosted_ride",
        Vec2::splat(100_000.0),
        Vec2::splat(500.0),
        Vec::new(),
    )
    .with_chains(vec![chain]);
    let frame = MotionFrame::from_acceleration(Vec2::new(0.0, 900.0)).unwrap();
    let authored = MomentumParams::default();
    let shoes = crate::effects::EffectSource::named("test.shoes");
    let ride = |boost: Option<f32>| {
        let mut scratch =
            BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::default());
        let mut model = MotionModel::surface_momentum(authored);
        let MotionModel::SurfaceMomentum(motion) = &mut model else {
            unreachable!();
        };
        motion.state = SurfaceMotion::Riding {
            on: SurfaceRef::Chain(0),
            s: 600.0,
            v_t: 0.0,
        };
        if let Some(seconds) = boost {
            for attribute in [crate::effects::NumericAttribute::TopSpeed, crate::effects::NumericAttribute::GroundAccel] {
                scratch.effects.apply(shoes, attribute, crate::effects::NumericOp::Mul(1.5), seconds);
            }
        }
        for _ in 0..120 {
            let run = InputState {
                axes: LocalAxes::new(1.0, 0.0),
                ..InputState::default()
            };
            step(&mut model, &world, &mut scratch, frame, run);
        }
        let MotionModel::SurfaceMomentum(motion) = model else {
            unreachable!();
        };
        (motion, scratch.effects)
    };
    let speed = |motion: &SurfaceMomentumMotion| motion.tangential_speed().expect("still riding");

    let (plain, _) = ride(None);
    assert!(
        (speed(&plain) - authored.top_speed).abs() < 1.0,
        "control: the authored cap binds a plain run, got {}",
        speed(&plain)
    );
    let (boosted, effects) = ride(Some(10.0));
    assert!(
        speed(&boosted) > authored.top_speed * 1.4,
        "the boost did not reach the cap the kernel reads, got {}",
        speed(&boosted)
    );
    assert_eq!(boosted.params, authored, "the boost wrote the authored params");
    assert!(effects.holds(shoes), "a ten-second boost ended in two");
    assert!(
        !ride(Some(0.5)).1.holds(shoes),
        "a half-second boost outlived two seconds of steps"
    );
}

/// A HIT AND A LANDING GIVE THE LEDGE GRABS BACK; A PUSH DOES NOT. The count
/// is what refuses the seventh grab (`ledge_grab::LEDGE_GRABS_PER_AIRTIME`).
/// A launch that is not flinchless is the hit that charges hitstun.
#[test]
fn a_hit_and_a_landing_give_the_ledge_grabs_back_and_a_push_does_not() {
    let world = empty_world();
    let grabs_after = |launch: Option<(Vec2, bool)>, on_ground: bool| -> u8 {
        let mut scratch =
            BodyClusterScratch::new_with_abilities(Vec2::splat(300.0), AbilitySet::default());
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        if let MotionModel::AxisSwept(axis) = &mut model {
            axis.state.ledge_grabs = 4;
        }
        {
            let mut clusters = scratch.as_mut();
            clusters.ground.on_ground = on_ground;
            if let Some((velocity, flinchless)) = launch {
                clusters.flight.stage_launch(velocity, flinchless, Default::default());
            }
            step_motion(
                &mut model,
                &mut clusters,
                MotionStepContext {
                    kernels: None,
                    admission: None,
                    world: &world,
                    input: InputState::default(),
                    frame: MotionFrame::from_direction(Vec2::new(0.0, 1.0), 900.0),
                    facing_intent: 0.0,
                    dt: DT,
                    contact: crate::movement::body_contact::BodyContactField::NONE,
                    pose_owned_externally: false,
                    recovery_commitment_outstanding: false,
                },
            );
        }
        match model {
            MotionModel::AxisSwept(axis) => axis.state.ledge_grabs,
            _ => unreachable!("an axis model stays one"),
        }
    };
    let up = Vec2::new(0.0, -300.0);
    assert_eq!(
        (
            grabs_after(None, false),
            grabs_after(Some((up, true)), false),
            grabs_after(Some((up, false)), false),
            grabs_after(None, true),
        ),
        (4, 4, 0, 0),
        "(airborne, pushed, hit, landed): the grabs left counted"
    );
}

/// A body taller than it is wide rides a circle whose bottom is the bottom of
/// its box, so its feet are on the surface it rides. On the smaller
/// half-extent a 30x48 body (Sanic, 2026-09-24) stood 9 units into the track.
#[test]
fn a_tall_body_rides_a_circle_whose_bottom_is_its_feet() {
    let size = Vec2::new(30.0, 48.0);
    assert_eq!(surface_momentum::body_radius(size), size.y * 0.5);
}

#[test]
fn a_motion_refusal_steps_with_portals_closed_and_does_not_replay_an_old_sweep() {
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink, RefusalReason};
    use crate::frame::{PortalAperture, PortalFrame};
    let world = empty_world();
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 500.0), Vec2::NEG_Y), half_length: 80.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(900.0, 200.0), Vec2::Y), half_length: 80.0 };
    let links = PortalLink::both_ways(0, (entry, exit), crate::frame::MapConvention::Reflection);
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 465.0), AbilitySet::default());
    scratch.kinematics.vel = Vec2::new(0.0, 6000.0);
    let initial = scratch.kinematics;
    let mut sweep = crate::SweepSample { tick: 0, restriction: Default::default(), turn: None, material: Default::default(), travel: Default::default(), time: [0.0, 1.0], prev: initial.pos - Vec2::Y * 20.0, curr: initial.pos,
        vel: initial.vel, half: initial.size() * 0.5, down: Vec2::Y };
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let frame = MotionFrame::from_direction(Vec2::Y, 0.0);
    let mut body = scratch.as_mut();
    body.sweep = Some(&mut sweep);
    let result = step_motion(&mut model, &mut body, MotionStepContext {
        kernels: None,
        world: &world, admission: Some(MotionAdmission { span: Default::default(), links: &links, first: None,
            budget: PieceBudget { max_scale_exponent: 12, max_hops: 0, max_pieces: 1 }}),
        input: InputState::default(), frame, facing_intent: 0.0, dt: 1.0 / 30.0,
        contact: crate::movement::BodyContactField::NONE, pose_owned_externally: false,
        recovery_commitment_outstanding: false,
    });
    assert_eq!(result.events.motion_refusal.as_ref().map(|r| r.reason), Some(RefusalReason::HopLimit));
    // No material is through yet, so the closed world is the admitted one:
    // this unbacked mouth closes onto empty space and the body falls on.
    let sample = body.sweep.as_deref().unwrap();
    assert_eq!(sample.prev, initial.pos, "a new sweep, not the old one");
    assert_eq!(body.kinematics.pos.x, initial.pos.x);
    assert!(body.kinematics.pos.y > initial.pos.y + 100.0, "{:?}", body.kinematics);
    assert_eq!(body.kinematics.material, initial.material, "nothing crossed");
    assert!(result.events.reset.is_none());
}

#[test]
fn a_body_can_withdraw_when_a_second_portal_exceeds_its_budget() {
    use crate::frame::{MapConvention, PortalAperture, PortalFrame};
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink, RefusalReason};

    let aperture = |x, y, normal| PortalAperture {
        frame: PortalFrame::fixed(Vec2::new(x, y), normal), half_length: 50.0,
    };
    let links = [
        PortalLink::both_ways(0, (aperture(200.0, 500.0, Vec2::NEG_Y), aperture(600.0, 200.0, Vec2::Y)), MapConvention::Reflection),
        PortalLink::both_ways(2, (aperture(600.0, 208.0, Vec2::NEG_Y), aperture(900.0, 200.0, Vec2::Y)), MapConvention::Reflection),
    ].concat();
    let world = empty_world();
    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(200.0, 499.0), AbilitySet::default());
    scratch.kinematics.vel = Vec2::new(0.0, -180.0);
    let mut model = MotionModel::axis_swept(AxisSweptParams::default());
    let result = step_motion(&mut model, &mut scratch.as_mut(), MotionStepContext {
        kernels: None,
        world: &world,
        admission: Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::SINGLE_HOP }),
        input: InputState::default(), frame: MotionFrame::from_direction(Vec2::Y, 0.0),
        facing_intent: 0.0, dt: 1.0 / 60.0, contact: crate::movement::BodyContactField::NONE,
        pose_owned_externally: false, recovery_commitment_outstanding: false,
    });
    assert_eq!(result.events.motion_refusal.map(|refusal| refusal.reason), Some(RefusalReason::HopLimit));
    assert!(scratch.kinematics.pos.y < 498.0, "the body stopped while it was moving out of the aperture");
}


#[test]
fn material_scale_changes_authored_control_units_and_takes_the_frame_as_given() {
    for policy in [MotionModelSpec::AxisSwept(AxisSweptParams::default()),
        MotionModelSpec::SurfaceMomentum(MomentumParams::default()),
        MotionModelSpec::AdhesiveCrawler(CrawlerParams::default())] {
        let sample = |scale: f32, gravity: f32, input: InputState| {
            let world = empty_world();
            let mut model = MotionModel::default();
            model.apply_spec(policy);
            let mut body = BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::sandbox_all());
            body.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
            let result = step(&mut model, &world, &mut body, MotionFrame::from_direction(Vec2::Y, gravity), input);
            assert!(result.events.motion_refusal.is_none());
            assert_eq!(model.spec(), policy);
            body.kinematics.vel
        };
        let normal = sample(1.0, 0.0, crawl_forward());
        let scaled = sample(3.0, 0.0, crawl_forward());
        assert!((scaled - normal * 3.0).length() < 0.001, "{policy:?}: {normal:?} -> {scaled:?}");
        let falling = sample(1.0, 900.0, InputState::default());
        let scaled_falling = sample(3.0, 900.0, InputState::default());
        assert!((falling - scaled_falling).length() < 0.001, "the kernel takes the frame as given: the resolver converted its gravity");
    }
}

#[test]
fn repeated_scaled_steps_keep_canonical_parameters_and_body_time() {
    let world = empty_world();
    let authored = AxisSweptParams::default();
    let mut timers = Vec::new();
    for scale in [1.0, 1.7, 4.0] {
        let mut model = MotionModel::axis_swept(authored);
        let MotionModel::AxisSwept(axis) = &mut model else { unreachable!() };
        axis.state.dash_timer = 0.1;
        let mut body = BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::sandbox_all());
        body.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
        for _ in 0..4 {
            step(&mut model, &world, &mut body, MotionFrame::from_direction(Vec2::Y, 0.0), InputState::default());
            assert_eq!(model.spec(), MotionModelSpec::AxisSwept(authored));
        }
        let MotionModel::AxisSwept(axis) = model else { unreachable!() };
        timers.push(axis.state.dash_timer);
    }
    assert_eq!(timers, vec![timers[0]; 3]);
    assert!(timers[0] > 0.0 && timers[0] < 0.1);
}

#[test]
fn an_unrepresentable_controller_quantity_refuses_before_mutation() {
    let world = empty_world();
    let mut authored = AxisSweptParams::default();
    authored.locomotion.run_accel = f32::MAX;
    let mut model = MotionModel::axis_swept(authored);
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::sandbox_all());
    body.kinematics.material = crate::frame::BodyMaterial::new(2.0, bevy_math::Mat2::IDENTITY).unwrap();
    let before = body.kinematics;
    let result = step(&mut model, &world, &mut body, MotionFrame::from_direction(Vec2::Y, 900.0), crawl_forward());
    assert_eq!(body.kinematics, before);
    assert_eq!(model.spec(), MotionModelSpec::AxisSwept(authored));
    assert_eq!(result.events.motion_refusal.unwrap().reason,
        crate::frame::thread::RefusalReason::Numeric(crate::frame::NumericFault::Overflow));
}


#[test]
fn an_unrepresentable_part_velocity_refuses_before_body_commit() {
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink, RefusalReason};
    use crate::frame::{NumericFault, PortalAperture, PortalFrame};
    let world = empty_world();
    let links = PortalLink::both_ways(0, (
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 500.0), -Vec2::Y), half_length: 40.0 },
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(900.0, 500.0), Vec2::Y), half_length: 80.0 },
    ), crate::frame::MapConvention::Reflection);
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 499.0), AbilitySet::default());
    body.kinematics.vel = Vec2::new(0.0, f32::MAX);
    let before = body.kinematics;
    let mut model = MotionModel::default();
    let mut clusters = body.as_mut();
    let result = step_motion(&mut model, &mut clusters, MotionStepContext {
        kernels: None,
        world: &world, admission: Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}),
        input: InputState::default(), frame: MotionFrame::from_direction(Vec2::Y, 0.0), facing_intent: 0.0, dt: 0.0,
        contact: crate::movement::BodyContactField::NONE, pose_owned_externally: false, recovery_commitment_outstanding: false,
    });
    // The body straddles the mouth: it stops where it is.
    assert_eq!(*clusters.kinematics, crate::BodyKinematics { vel: Vec2::ZERO, ..before });
    assert_eq!(result.events.motion_refusal.unwrap().reason, RefusalReason::Numeric(NumericFault::Overflow));
}

#[test]
fn carried_acceleration_is_admitted_before_the_source_body_moves() {
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink, RefusalReason};
    use crate::frame::{NumericFault, PortalAperture, PortalFrame};
    let world = empty_world();
    let links = PortalLink::both_ways(0, (
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 500.0), -Vec2::Y), half_length: 40.0 },
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(900.0, 500.0), Vec2::Y), half_length: 80.0 },
    ), crate::frame::MapConvention::Reflection);
    for carried in [false, true] {
        let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 499.0), AbilitySet::default());
        body.kinematics.vel = Vec2::Y;
        let before = body.kinematics;
        let mut params = AxisSweptParams::default();
        params.locomotion.max_fall_speed = f32::INFINITY;
        let mut model = MotionModel::axis_swept(params);
        let acceleration = Vec2::Y * (f32::MAX * 0.75);
        let frame = if carried {
            MotionFrame::from_direction(Vec2::Y, 0.0).with_carried_acceleration(acceleration)
        } else {
            MotionFrame::with_accelerations(crate::AccelerationFrame::new(Vec2::Y), Vec2::ZERO, acceleration)
        };
        let result = step_motion(&mut model, &mut body.as_mut(), MotionStepContext {
            kernels: None,
            world: &world, admission: Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}),
            input: InputState::default(), frame, facing_intent: 0.0, dt: 1.0e-18,
            contact: crate::movement::BodyContactField::NONE, pose_owned_externally: false, recovery_commitment_outstanding: false,
        });
        if carried {
            assert_eq!(body.kinematics, crate::BodyKinematics { vel: Vec2::ZERO, ..before });
            assert_eq!(result.events.motion_refusal.unwrap().reason, RefusalReason::Numeric(NumericFault::Overflow));
        } else {
            assert!(result.events.motion_refusal.is_none(), "world forces do not travel with material");
            assert!(body.kinematics.pos.y > before.pos.y + 100.0, "the control must move through the aperture");
        }
    }
}

/// A surface rider's jump is reported like the axis model's: one `Jump` op
/// on the tick it leaves, none while it rides or flies. Listeners (the jump
/// sound, the dust, a game that balls its runner up) read the op, not a model.
#[test]
fn a_surface_rider_that_jumps_reports_the_jump_once() {
    let chain = SurfaceChain::open(
        "floor",
        vec![Vec2::new(0.0, 600.0), Vec2::new(4_000.0, 600.0)],
    );
    let world = World::new("ride_and_jump", Vec2::splat(10_000.0), Vec2::splat(500.0), Vec::new())
        .with_chains(vec![chain]);
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 590.0), AbilitySet::default());
    let mut model = MotionModel::surface_momentum(MomentumParams::default());
    let MotionModel::SurfaceMomentum(motion) = &mut model else {
        unreachable!();
    };
    motion.state = SurfaceMotion::Riding {
        on: SurfaceRef::Chain(0),
        s: 600.0,
        v_t: 200.0,
    };
    let frame = MotionFrame::from_acceleration(Vec2::new(0.0, 900.0)).unwrap();
    let jumps = |r: &MotionStepResult| {
        r.events
            .operations
            .iter()
            .filter(|op| matches!(op, crate::MovementOp::Jump))
            .count()
    };

    let ride = step(&mut model, &world, &mut scratch, frame, InputState::default());
    assert_eq!(jumps(&ride), 0, "riding is not jumping");

    let mut press = InputState::default();
    press.set_movement(
        crate::MovementAction::Jump,
        crate::Edge { pressed: true, held: true, released: false },
    );
    let leave = step(&mut model, &world, &mut scratch, frame, press);
    let MotionModel::SurfaceMomentum(motion) = &model else {
        unreachable!();
    };
    assert!(
        matches!(motion.state, SurfaceMotion::Airborne),
        "the press must take him off the floor"
    );
    assert_eq!(jumps(&leave), 1, "the tick he leaves is the jump");

    let fly = step(&mut model, &world, &mut scratch, frame, press);
    assert_eq!(jumps(&fly), 0, "a held press in the air is not a second jump");
}

#[test]
fn a_still_body_refuses_a_portal_that_only_intersects_during_its_turn() {
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink, RefusalReason};
    use crate::frame::{ApertureStep, PortalAperture, PortalFrame};
    let world = empty_world();
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(500.0, 500.0), -Vec2::Y), half_length: 80.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(900.0, 200.0), Vec2::Y), half_length: 80.0 };
    let mut link = PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection);
    link.enter_step = ApertureStep::ending_at(entry.frame, Vec2::ZERO, std::f32::consts::TAU);
    let links = [link];
    let mut body = BodyClusterScratch::new_with_abilities(Vec2::new(500.0, 470.0), AbilitySet::default());
    body.kinematics.canonical_size = Vec2::splat(40.0);
    let before = body.kinematics;
    let mut model = MotionModel::default();
    let mut clusters = body.as_mut();
    let result = step_motion(&mut model, &mut clusters, MotionStepContext {
        kernels: None,
        world: &world, admission: Some(MotionAdmission { span: Default::default(), links: &links, first: None,
            budget: PieceBudget { max_hops: 0, ..PieceBudget::COMPOSED }}),
        input: InputState::default(), frame: MotionFrame::from_direction(Vec2::Y, 0.0), facing_intent: 0.0, dt: 0.0,
        contact: crate::movement::BodyContactField::NONE, pose_owned_externally: false,
        recovery_commitment_outstanding: false,
    });
    assert_eq!(*clusters.kinematics, before);
    assert_eq!(result.events.motion_refusal.unwrap().reason, RefusalReason::HopLimit);
}

#[test]
fn control_facing_uses_physical_material_and_keeps_a_neutral_request() {
    let world = empty_world();
    let frame = MotionFrame::from_direction(Vec2::Y, 0.0);
    for reflected in [false, true] {
        for scale in [0.5, 2.0] {
            let axes = bevy_math::Mat2::from_angle(0.6) * if reflected {
                bevy_math::Mat2::from_cols(-Vec2::X, Vec2::Y)
            } else { bevy_math::Mat2::IDENTITY };
            let material = crate::frame::BodyMaterial::new(scale, axes).unwrap();
            for model in [MotionModel::axis_swept(AxisSweptParams::default()),
                MotionModel::surface_momentum(MomentumParams::default())] {
                for request in [-1.0, 0.0, 1.0] {
                    let mut model = model.clone();
                    let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::splat(500.0), AbilitySet::default());
                    scratch.kinematics.material = material;
                    scratch.kinematics.facing = -1.0;
                    let result = step_motion(&mut model, &mut scratch.as_mut(), MotionStepContext {
                        kernels: None,
                        world: &world, admission: None, input: InputState::default(), frame,
                        facing_intent: request, dt: 0.0, contact: crate::BodyContactField::NONE,
                        pose_owned_externally: false, recovery_commitment_outstanding: false,
                    });
                    assert!(result.events.motion_refusal.is_none());
                    assert_eq!(scratch.kinematics.material, material);
                    if request == 0.0 { assert_eq!(scratch.kinematics.facing, -1.0); }
                    else {
                        let physical_front = scratch.kinematics.material.orthogonal().x_axis * scratch.kinematics.facing;
                        assert!(physical_front.dot(frame.side()) * request > 0.0);
                    }
                    let control_facing = model.project_facing(material, scratch.kinematics.facing, frame.side());
                    assert_eq!(model.project_facing(material, control_facing, frame.side()), scratch.kinematics.facing);
                }
            }
        }
    }
}

#[test]
fn an_explicit_facing_request_obeys_the_axis_air_turn_lock() {
    let world = floor_world();
    for grounded in [false, true] {
        let mut params = AxisSweptParams::default();
        params.locomotion.holds_facing_in_air = true;
        let mut model = MotionModel::axis_swept(params);
        let mut scratch = BodyClusterScratch::new_with_abilities(Vec2::new(200.0, 100.0), AbilitySet::default());
        scratch.kinematics.material = crate::frame::BodyMaterial::new(0.5,
            bevy_math::Mat2::from_cols(-Vec2::X, Vec2::Y)).unwrap();
        scratch.kinematics.facing = 1.0;
        scratch.ground.on_ground = grounded;
        scratch.ground.contact_initialized = true;
        if grounded { scratch.kinematics.pos.y = 400.0 - scratch.kinematics.half_extent().y; }
        let result = step_motion(&mut model, &mut scratch.as_mut(), MotionStepContext {
            kernels: None,
            world: &world, admission: None, input: InputState::default(),
            frame: MotionFrame::from_direction(Vec2::Y, 0.0), facing_intent: 1.0, dt: 0.0,
            contact: crate::BodyContactField::NONE, pose_owned_externally: false,
            recovery_commitment_outstanding: false,
        });
        assert!(result.events.motion_refusal.is_none());
        assert_eq!(scratch.kinematics.facing, if grounded { -1.0 } else { 1.0 });
    }
}

#[test]
fn a_reflected_crawler_faces_its_route_on_blocks_and_turned_chains() {
    for on_chain in [false, true] {
        let rotation = bevy_math::Mat2::from_angle(if on_chain { 0.6 } else { 0.0 });
        let tangent = rotation * Vec2::X;
        let normal = rotation * -Vec2::Y;
        let world = if on_chain {
            World::new("crawler_material", Vec2::splat(2000.0), Vec2::ZERO, Vec::new())
                .with_chains(vec![SurfaceChain::open("slope", vec![Vec2::new(0.0, 400.0),
                    Vec2::new(0.0, 400.0) + tangent * 1000.0])])
        } else { floor_world() };
        for scale in [0.5, 2.0] {
            for reflected in [false, true] {
                for route in [-1.0, 1.0] {
                    let axes = rotation * if reflected { bevy_math::Mat2::from_cols(-Vec2::X, Vec2::Y) }
                        else { bevy_math::Mat2::IDENTITY };
                    let material = crate::frame::BodyMaterial::new(scale, axes).unwrap();
                    let start = Vec2::new(0.0, 400.0) + tangent * 200.0 + normal * (6.0 * scale);
                    let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
                    scratch.kinematics.material = material;
                    scratch.kinematics.canonical_size = Vec2::new(36.0, 12.0);
                    scratch.base_size.base_size = scratch.kinematics.canonical_size;
                    let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
                    let MotionModel::AdhesiveCrawler(crawler) = &mut model else { unreachable!() };
                    crawler.state = if on_chain { CrawlerState::attached_to_chain(0, 200.0) }
                        else { CrawlerState::attached(normal) };
                    let result = step_motion(&mut model, &mut scratch.as_mut(), MotionStepContext {
                        kernels: None,
                        world: &world, admission: None, input: InputState { axes: LocalAxes::new(route, 0.0), ..Default::default() },
                        frame: MotionFrame::from_direction(Vec2::Y, 0.0), facing_intent: route, dt: DT,
                        contact: crate::BodyContactField::NONE, pose_owned_externally: false,
                        recovery_commitment_outstanding: false,
                    });
                    assert!(result.events.motion_refusal.is_none(), "chain={on_chain} scale={scale} reflected={reflected} route={route}: {:?}", result.events.motion_refusal);
                    let body = scratch.kinematics;
                    assert!(body.vel.dot(tangent) * route > 0.0);
                    assert!((body.pos - start).dot(tangent) * route > 0.0);
                    let front = body.material.orthogonal().x_axis * body.facing;
                    assert!(front.dot(body.vel) > 0.0, "the physical front follows the admitted route");
                    assert_eq!(body.material.reflected(), reflected);
                    assert_eq!(body.material.scale(), scale);
                    assert_eq!(model.project_facing(body.material, body.facing, Vec2::X), route);
                }
            }
        }
    }
}

/// SR2 (SCALE-FEEL): the one-way crossing band is the body's own. In
/// equivalent scenes at 0.5, 1 and 2 (the platform, the body, its speed and
/// its gravity all scaled together), a body whose feet start 6 body-pixels
/// under a one-way's top lands on it, and one whose feet start 10 under it
/// falls through: the canonical band is 8. A fixed 8 px band turned the
/// first into a fall at twice the size and the second into a landing at half.
#[test]
fn a_one_way_crossing_band_is_the_bodys_own_at_every_scale() {
    for (below, lands) in [(6.0_f32, true), (10.0, false)] {
        for scale in [0.5_f32, 1.0, 2.0] {
            let top = 400.0 * scale;
            let world = World::new("sr2 one way", Vec2::splat(4000.0), Vec2::splat(100.0),
                vec![Block::one_way("ledge", Vec2::new(0.0, top), Vec2::new(1000.0 * scale, 16.0 * scale))]);
            let mut model = MotionModel::default();
            let mut body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
            body.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
            let half = body.kinematics.size() * 0.5;
            body.kinematics.pos = Vec2::new(500.0 * scale, top + below * scale - half.y);
            body.kinematics.vel = Vec2::new(0.0, 60.0 * scale);
            step(&mut model, &world, &mut body, MotionFrame::from_direction(Vec2::Y, 900.0 * scale), InputState::default());
            let stood = body.ground.on_ground && (crate::geometry::AabbExt::feet_coord(body.kinematics.aabb(), Vec2::Y) - top).abs() < 0.01 * scale;
            assert_eq!(stood, lands, "scale {scale}, feet {below} under the top: {:?}", body.kinematics);
        }
    }
}

/// SR2 (SCALE-FEEL): a crawler's adhesion reach is its own. In equivalent
/// scenes at 0.5, 1 and 2, a crawler with no gravity whose underside hangs
/// 1.5 body-pixels over a chain is captured by it, and one 3 over is not:
/// the canonical capture slack is 2. A fixed 2 px missed the first at twice
/// the size and caught the second at half.
#[test]
fn a_crawlers_adhesion_reach_is_its_own_at_every_scale() {
    for (gap, captured) in [(1.5_f32, true), (3.0, false)] {
        for scale in [0.5_f32, 1.0, 2.0] {
            let floor = 600.0 * scale;
            let chain = SurfaceChain::open("floor", vec![Vec2::new(0.0, floor), Vec2::new(4_000.0 * scale, floor)]);
            let world = World::new("sr2 crawler", Vec2::splat(10_000.0), Vec2::splat(500.0), Vec::new())
                .with_chains(vec![chain]);
            let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
            let mut body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::default());
            body.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
            let half = body.kinematics.size().y * 0.5;
            body.kinematics.pos = Vec2::new(600.0 * scale, floor - half - gap * scale);
            step(&mut model, &world, &mut body, MotionFrame::from_direction(Vec2::Y, 0.0), InputState::default());
            let MotionModel::AdhesiveCrawler(motion) = &model else { unreachable!() };
            assert_eq!(matches!(motion.state.attachment(), Some(crate::movement::adhesive_crawler::CrawlAttachment::Chain { .. })), captured,
                "scale {scale}, {gap} body-px over the chain: {:?}", motion.state);
        }
    }
}

/// A monitor that breaks takes its block out of the list, and each later block
/// then has an index one lower. The rider stays on the block it is on.
#[test]
fn a_rider_stays_on_its_block_when_an_earlier_block_goes() {
    let named = |name: &str, min: Vec2| {
        let mut block = Block::one_way(name, min, Vec2::new(256.0, 16.0));
        block.id = crate::GeoId::placement(crate::PlacementId::new(name), 0);
        block
    };
    let [monitor, perch, far] = [
        named("monitor", Vec2::new(4_900.0, 500.0)),
        named("perch", Vec2::new(4_560.0, 600.0)),
        named("far", Vec2::new(64.0, 600.0)),
    ];
    let world = |blocks: Vec<Block>| World::new("perches", Vec2::splat(10_000.0), Vec2::ZERO, blocks);
    let whole = world(vec![monitor.clone(), perch.clone(), far.clone()]);
    let frame = MotionFrame::from_acceleration(Vec2::new(0.0, 900.0)).unwrap();
    let ride = || {
        let mut scratch =
            BodyClusterScratch::new_with_abilities(Vec2::new(4_640.0, 560.0), AbilitySet::default());
        let mut model = MotionModel::surface_momentum(MomentumParams::default());
        for _ in 0..60 {
            step(&mut model, &whole, &mut scratch, frame, InputState::default());
        }
        (scratch, model)
    };
    let on = |model: &MotionModel| match model {
        MotionModel::SurfaceMomentum(SurfaceMomentumMotion { state: SurfaceMotion::Riding { on, .. }, .. }) => Some(*on),
        _ => None,
    };

    let (mut scratch, mut model) = ride();
    assert_eq!(on(&model), Some(SurfaceRef::Block(1)), "the fixture lands on the perch");
    let before = scratch.kinematics.pos;
    step(&mut model, &world(vec![perch.clone(), far.clone()]), &mut scratch, frame, InputState::default());
    assert_eq!(on(&model), Some(SurfaceRef::Block(0)), "the perch, at its new index");
    assert!(scratch.kinematics.pos.distance(before) < 1.0, "moved from {before} to {}", scratch.kinematics.pos);

    // With its own block gone the body falls from where it is.
    let (mut scratch, mut model) = ride();
    step(&mut model, &world(vec![monitor, far]), &mut scratch, frame, InputState::default());
    assert_eq!(on(&model), None);
    assert!(scratch.kinematics.pos.distance(before) < 2.0, "moved from {before} to {}", scratch.kinematics.pos);

    // The same for a line: a portal hides the line it cuts.
    let line = |name: &str, y: f32| SurfaceChain::open(name, vec![Vec2::new(0.0, y), Vec2::new(4_000.0, y)]);
    let lines = |chains: Vec<SurfaceChain>| world(Vec::new()).with_chains(chains);
    let mut scratch =
        BodyClusterScratch::new_with_abilities(Vec2::new(600.0, 560.0), AbilitySet::default());
    let mut model = MotionModel::surface_momentum(MomentumParams::default());
    let whole = lines(vec![line("roof", 200.0), line("road", 600.0), line("cellar", 2_000.0)]);
    for _ in 0..60 {
        step(&mut model, &whole, &mut scratch, frame, InputState::default());
    }
    assert_eq!(on(&model), Some(SurfaceRef::Chain(1)), "the fixture lands on the road");
    let before = scratch.kinematics.pos;
    step(&mut model, &lines(vec![line("road", 600.0), line("cellar", 2_000.0)]), &mut scratch, frame, InputState::default());
    assert_eq!(on(&model), Some(SurfaceRef::Chain(0)));
    assert!(scratch.kinematics.pos.distance(before) < 1.0, "moved from {before} to {}", scratch.kinematics.pos);
}

/// A crawler's chain is named by its place in the room's list. When a chain
/// before it goes, or is cut in two, the crawler stays on its own.
#[test]
fn a_crawler_stays_on_its_chain_when_the_list_of_chains_changes() {
    let line = |name: &str, x0: f32, x1: f32, y: f32| SurfaceChain::open(name, vec![Vec2::new(x0, y), Vec2::new(x1, y)]);
    let world = |chains: Vec<SurfaceChain>| World::new("crawl", Vec2::splat(2000.0), Vec2::splat(500.0), vec![]).with_chains(chains);
    let own = || line("own", 100.0, 900.0, 500.0);
    let far = || line("far", 100.0, 900.0, 1500.0);
    let cases = [
        ("a chain before it goes", world(vec![own()])),
        ("a chain before it is cut in two", world(vec![line("far", 100.0, 300.0, 1500.0), line("far", 400.0, 900.0, 1500.0), own()])),
        ("its own chain is cut behind it", world(vec![far(), line("own", 100.0, 200.0, 500.0), line("own", 300.0, 900.0, 500.0)])),
    ];
    for (case, after) in cases {
        let before = world(vec![far(), own()]);
        let start = Vec2::new(600.0, 492.0);
        let mut scratch = BodyClusterScratch::new_with_abilities(start, AbilitySet::default());
        scratch.kinematics.canonical_size = Vec2::new(24.0, 16.0);
        let mut model = MotionModel::AdhesiveCrawler(crate::movement::AdhesiveCrawlerMotion {
            params: CrawlerParams::default(),
            state: CrawlerState::attached_to_chain(1, 500.0),
            ..Default::default()
        });
        let frame = MotionFrame::from_direction(Vec2::Y, 900.0);
        assert_eq!(step(&mut model, &before, &mut scratch, frame, InputState::default()).support, SupportFact::Attached);
        assert_eq!(step(&mut model, &after, &mut scratch, frame, InputState::default()).support, SupportFact::Attached, "{case}");
        assert!(scratch.kinematics.pos.distance(start) < 1.0, "{case}: the crawler went to {:?}", scratch.kinematics.pos);
    }
}
