//! One-way platforms, wall-jump catapult guards, wall-cling y-sweep
//! teleport guards and top-corner landing.

use super::super::*;
use super::{step_scratch, test_world};
use crate::body_clusters::BodyClusterScratch;
use crate::geometry::AabbExt;
#[allow(unused_imports)]
use crate::test_support::*;
use crate::world::Block;
use crate::{AbilitySet, Vec2, World};

fn scratch_with(abilities: AbilitySet, spawn: Vec2) -> BodyClusterScratch {
    BodyClusterScratch::new_with_abilities(spawn, abilities)
}

#[test]
fn one_way_platform_requires_down_plus_jump_to_drop_through() {
    let mut world = test_world();
    // One-way platform suspended above the floor. Player will land on it
    // from above and we expect plain "down" alone to keep them resting.
    let plat_top_y = 600.0;
    world.blocks.push(Block::one_way(
        "drop test platform",
        Vec2::new(360.0, plat_top_y),
        Vec2::new(180.0, 12.0),
    ));

    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.pos = Vec2::new(450.0, plat_top_y - scratch.kinematics.size().y * 0.5);
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    // Settle onto the platform.
    for _ in 0..6 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(
        scratch.ground.on_ground,
        "player should land on the one-way"
    );
    let resting_y = scratch.kinematics.pos.y;

    // Holding down alone must NOT drop through anymore.
    for _ in 0..6 {
        step_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                ..Default::default()
            },
        );
    }
    assert!(
        (scratch.kinematics.pos.y - resting_y).abs() < 1.0,
        "down-alone must not drop through one-way (moved {} px)",
        scratch.kinematics.pos.y - resting_y
    );

    // Down + jump (with the explicit drop_through_pressed gesture) drops.
    // Critically the gesture only fires for one frame: the presentation
    // layer recomputes drop_through_pressed each frame from
    // `axis_y > 0.35 && jump_pressed`, and `jump_pressed` is just-pressed,
    // so subsequent frames see drop_through_pressed=false. The engine must
    // latch the drop-through internally for long enough to clear the
    // landing-tolerance band.
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            axes: crate::LocalAxes::new(0.0, 1.0),
            ..Default::default()
        },
    );
    for _ in 0..10 {
        step_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                // jump_pressed is NOT held: this
                // is exactly the input shape the sandbox produces after
                // the initial press.
                ..Default::default()
            },
        );
    }
    assert!(
        scratch.kinematics.pos.y > resting_y + 12.0,
        "down+jump should drop the player below the one-way (delta {})",
        scratch.kinematics.pos.y - resting_y
    );
}

/// Wall-jumping off the left wall while the player's body slightly
/// overlaps a wide horizontal block (floor/ceiling) must not catapult
/// the player out the opposite side of the room.
#[test]
fn wall_jump_does_not_catapult_through_left_wall() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);

    // Park the player against the left wall with a tiny overlap into the
    // floor (1 pixel deep) — the kind of residual penetration the engine
    // tolerates between sweeps.
    let body = scratch.kinematics.aabb();
    let left_wall_right = 36.0;
    let floor_top = world.size.y - 48.0;
    scratch.kinematics.pos.x = left_wall_right + body.half_size().x; // touching wall on its right edge
    scratch.kinematics.pos.y = floor_top - body.half_size().y + 1.0; // bottom 1 px below floor top
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;
    scratch.wall.on_wall = true;
    scratch.wall.wall_normal_x = 1.0;
    scratch.axis_mut().coyote_timer = 0.0;

    let initial_x = scratch.kinematics.pos.x;
    let _ = update_player_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: true,
                    released: false,
                },
            ),
            axes: crate::LocalAxes::new(-1.0, 0.0),
            control_dt: 1.0 / 60.0,
            ..Default::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    assert!(
        scratch.kinematics.pos.x >= initial_x - 1.0,
        "wall jump pushed player to x={} from x={} — expected to stay near or right of starting position",
        scratch.kinematics.pos.x,
        initial_x,
    );
    assert!(
        scratch.kinematics.pos.x - body.half_size().x >= 0.0,
        "wall jump punched the player through the left wall (body left = {})",
        scratch.kinematics.pos.x - body.half_size().x,
    );
}

#[test]
fn wall_jump_uses_local_side_axis_under_sideways_gravity() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    let mut tuning = TEST_TUNING;
    tuning.gravity_dir = Vec2::new(1.0, 0.0);

    scratch.ground.on_ground = false;
    scratch.axis_mut().coyote_timer = 0.0;
    scratch.wall.on_wall = true;
    scratch.wall.wall_normal_x = 1.0;
    scratch.axis_mut().buffer_jump = tuning.jump_buffer;
    scratch.kinematics.vel = Vec2::ZERO;

    let mut events = FrameEvents::default();
    {
        let (model, clusters) = scratch.parts();
        let crate::movement::MotionModel::AxisSwept(axis) = model else {
            unreachable!("scratch bodies default to the axis policy");
        };
        super::super::simulation::handle_jump_buffer_clusters(
            &world,
            // This fixture presses no shield and stands on no platform.
            false,
            &mut axis.state,
            clusters.env_contact,
            clusters.abilities,
            clusters.body_mode.body_mode,
            clusters.flight.fly_enabled,
            clusters.kinematics,
            clusters.ground,
            clusters.wall,
            clusters.jump,
            InputState::default(),
            1.0 / 60.0,
            tuning.frame(),
            tuning.params(),
            &mut events,
        );
    }

    let frame = crate::AccelerationFrame::new(tuning.gravity_dir);
    assert!(
        scratch.kinematics.vel.dot(frame.side) > tuning.wall_jump_x * 0.9,
        "wall jump should kick along local side; vel={:?} side={:?}",
        scratch.kinematics.vel,
        frame.side,
    );
    assert!(
        scratch.kinematics.vel.dot(frame.down) < -tuning.jump_speed * 0.8,
        "wall jump should launch away from feet; vel={:?} down={:?}",
        scratch.kinematics.vel,
        frame.down,
    );
}

/// Closer match to the actual reported bug: the player has a tiny
/// residual penetration into the left wall (sub-pixel rounding from
/// the previous frame's snap) and is moving away from it on
/// wall-jump.
#[test]
fn wall_jump_does_not_catapult_player_off_wall_overlap() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    let body = scratch.kinematics.aabb();
    let left_wall_right = 36.0;
    scratch.kinematics.pos.x = left_wall_right + body.half_size().x - 1.0;
    scratch.kinematics.pos.y = world.size.y * 0.5;
    scratch.kinematics.vel = Vec2::new(500.0, -650.0); // wall-jump initial velocities
    scratch.ground.on_ground = false;
    scratch.wall.on_wall = false;
    scratch.wall.wall_normal_x = 0.0;

    let initial_x = scratch.kinematics.pos.x;
    let _ = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(-1.0, 0.0),
            control_dt: 1.0 / 60.0,
            ..Default::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    let dx = (scratch.kinematics.pos.x - initial_x).abs();
    assert!(
        dx < 30.0,
        "wall overlap caused horizontal teleport: dx={dx}, pos.x went from {initial_x} to {}",
        scratch.kinematics.pos.x,
    );
    assert!(
        scratch.kinematics.pos.x - body.half_size().x >= 0.0 - 0.5,
        "player was punched through the left wall: body left = {}",
        scratch.kinematics.pos.x - body.half_size().x,
    );
}

#[test]
fn wall_cling_does_not_teleport_to_wall_top_on_y_sweep() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    let half = scratch.kinematics.size() * 0.5;
    let wall_right = 36.0;
    scratch.kinematics.pos.x = wall_right + half.x - 0.05;
    scratch.kinematics.pos.y = world.size.y * 0.5; // ~450, well inside the room
    scratch.kinematics.vel = Vec2::new(0.0, TEST_TUNING.wall_slide_speed);
    scratch.ground.on_ground = false;
    scratch.wall.on_wall = true;
    scratch.wall.wall_normal_x = 1.0;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;

    let initial_y = scratch.kinematics.pos.y;
    let _ = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(-1.0, 0.0),
            control_dt: 1.0 / 60.0,
            ..Default::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    assert!(
        scratch.kinematics.pos.y >= 0.0 && scratch.kinematics.pos.y <= world.size.y,
        "wall-cling y-sweep teleported player out of the world envelope: pos.y = {} (world.size.y = {})",
        scratch.kinematics.pos.y,
        world.size.y,
    );
    let dy = (scratch.kinematics.pos.y - initial_y).abs();
    assert!(
        dy < 50.0,
        "wall-cling y-sweep moved player by {dy} px in one frame; expected at most a few pixels of slide",
    );
    assert!(
        !scratch.ground.on_ground,
        "wall-cling y-sweep falsely set on_ground; player was supposedly grounded at y={}",
        scratch.kinematics.pos.y,
    );
}

#[test]
fn a_body_that_clings_to_a_wall_faces_away_from_it() {
    let world = test_world();
    for scale in [0.5, 1.0, 2.0] {
        for reflected in [false, true] {
            let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
            let side = if reflected { -Vec2::X } else { Vec2::X };
            let material = crate::frame::BodyMaterial::new(scale,
                bevy_math::Mat2::from_cols(side, Vec2::Y)).unwrap();
            scratch.kinematics.material = material;
            let half = scratch.kinematics.size() * 0.5;
            scratch.kinematics.pos.x = 36.0 + half.x - 0.05;
            scratch.kinematics.pos.y = world.size.y * 0.5;
            scratch.kinematics.vel = Vec2::new(-40.0, 60.0);
            scratch.kinematics.facing = material.project_facing(-1.0, Vec2::X);
            scratch.ground.on_ground = false;
            let _ = update_player_simulation_with_tuning_scratch(
                &world, &mut scratch,
                InputState {
                    axes: crate::LocalAxes::new(-1.0, 0.0),
                    control_dt: 1.0 / 60.0,
                    ..InputState::default()
                },
                1.0 / 60.0, TEST_TUNING,
            );
            assert!(scratch.axis().wall_hold.is_held(), "the body clings at scale {scale}, reflection {reflected}");
            let front = material.orthogonal().x_axis * scratch.kinematics.facing;
            assert!(front.x > 0.0, "the physical front points out from the wall");
            assert_eq!(scratch.kinematics.material, material);
        }
    }
}

/// Regression: player wall-clinging on a tall column whose top
/// is far above the player must NOT teleport upward when their
/// body partially overlaps the column on its bottom edge.
#[test]
fn partial_wall_cling_overlap_does_not_teleport_upward() {
    let world = World {
        name: "column".into(),
        size: Vec2::new(1600.0, 768.0),
        spawn: Vec2::new(50.0, 50.0),
        // Column matching the trace: x=[704, 720], y=[16, 400].
        // Center=(712, 208), size=(16, 384).
        blocks: (vec![Block::solid(
            "column",
            Vec2::new(712.0, 208.0),
            Vec2::new(16.0, 384.0),
        )]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    // Reproduce the exact pre-OOB state from the trace.
    scratch.kinematics.pos = Vec2::new(718.0, 419.0);
    scratch.kinematics.vel = Vec2::new(0.0, 15.0); // gravity-decelerated tiny downward
    scratch.ground.on_ground = false;
    scratch.wall.on_wall = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;

    let start_y = scratch.kinematics.pos.y;
    let _ = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            control_dt: 1.0 / 60.0,
            axes: crate::LocalAxes::new(-1.0, 0.0), // pressing toward wall
            ..Default::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    let dy = (scratch.kinematics.pos.y - start_y).abs();
    assert!(
        dy < 50.0,
        "y-sweep teleported player by {} px; expected ~tiny gravity-driven motion (start_y={}, end_y={})",
        dy,
        start_y,
        scratch.kinematics.pos.y,
    );
    assert!(
        scratch.kinematics.pos.y > 0.0 && scratch.kinematics.pos.y < world.size.y,
        "player ended OOB at y={}",
        scratch.kinematics.pos.y,
    );
}

/// Descending onto the top corner of a tall solid (a pillar) with
/// slight x overlap should still resolve as a normal landing.
#[test]
fn descending_onto_top_corner_of_tall_block_lands_normally() {
    let world = World {
        name: "pillar".into(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(50.0, 50.0),
        blocks: (vec![Block::solid(
            "pillar",
            Vec2::new(380.0, 200.0),
            Vec2::new(40.0, 400.0),
        )]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.pos = Vec2::new(391.0, 200.0 - 23.0 - 0.5);
    scratch.kinematics.vel = Vec2::new(0.0, 200.0);
    scratch.ground.on_ground = false;
    scratch.wall.on_wall = false;

    let _ = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            control_dt: 1.0 / 60.0,
            ..Default::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    let body = scratch.kinematics.aabb();
    assert!(
        scratch.ground.on_ground,
        "descending onto pillar top should land (on_ground = true); got pos={:?}",
        scratch.kinematics.pos
    );
    assert!(
        (body.bottom() - 200.0).abs() < 1.0,
        "body.bottom should snap to pillar.top = 200; got {} (pos.y = {})",
        body.bottom(),
        scratch.kinematics.pos.y,
    );
}

/// The old overlap-depth de-penetration heuristic ejected a deeply-penetrating body hundreds of px
/// in X -- out the ceiling's far edge, into the border wall / past the world -- which the OOB
/// detector flagged as "inside solid" / "outside world (y)" in the fly-into-ceiling traces.
#[test]
fn deep_ceiling_penetration_resolves_down_not_out_the_far_x_edge() {
    let world = test_world(); // ceiling (0,0)-(1600,24); right wall x:1564-1600
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.pos = Vec2::new(800.0, 20.0);
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    step_scratch(&world, &mut scratch, InputState::default());

    let pos = scratch.kinematics.pos;
    let half = scratch.kinematics.size() * 0.5;
    assert!(
        (pos.x - 800.0).abs() < 2.0,
        "deep ceiling de-pen shoved the body sideways out the far edge: x={}",
        pos.x,
    );
    assert!(
        pos.y - half.y >= 24.0 - 1.0e-3,
        "body still embedded in the ceiling: top={}, ceiling bottom=24",
        pos.y - half.y,
    );
    let body = scratch.kinematics.aabb();
    assert!(
        body.left() >= 0.0
            && body.right() <= world.size.x
            && body.top() >= 0.0
            && body.bottom() <= world.size.y,
        "body left the world envelope: {body:?}",
    );

    // Gravity carries it down over time; it never re-enters a solid or leaves.
    for _ in 0..120 {
        step_scratch(&world, &mut scratch, InputState::default());
        let b = scratch.kinematics.aabb();
        assert!(
            b.left() >= 0.0 && b.right() <= world.size.x && b.top() >= 0.0,
            "body left the world while falling: {b:?}",
        );
    }
}

/// Realistic repro: hold up+right into the top-right corner (where the wide thin
/// ceiling meets the right wall) under flight for a long time. The body settles
/// in the corner and is never ejected out the ceiling's far X edge / past the
/// world.
#[test]
fn flying_into_the_ceiling_corner_never_ejects_the_body_from_the_world() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::FlyToggle,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            ..Default::default()
        },
    );
    assert!(scratch.flight.fly_enabled);
    scratch.kinematics.pos = Vec2::new(1400.0, 200.0);
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    for _ in 0..240 {
        step_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(1.0, -1.0),
                ..Default::default()
            },
        );
        let b = scratch.kinematics.aabb();
        assert!(
            b.left() >= 0.0
                && b.right() <= world.size.x
                && b.top() >= 0.0
                && b.bottom() <= world.size.y,
            "flying into the corner ejected the body from the world: {b:?}",
        );
    }
    // Pressed into the corner: under the ceiling (bottom y=24), left of the right
    // wall (left edge x=1564).
    let b = scratch.kinematics.aabb();
    assert!(
        b.top() >= 24.0 - 1.0,
        "should rest under the ceiling, got top={}",
        b.top()
    );
    assert!(
        b.right() <= 1564.0 + 1.0,
        "should rest left of the right wall, got right={}",
        b.right(),
    );
}

#[test]
fn sliding_along_the_ceiling_edge_does_not_teleport_across_the_room() {
    // Repro of the fly-along-the-ceiling OOB (trace 1780544963): the 30x48 body
    // slides LEFT just under a wide thin ceiling, its top grazing the ceiling's
    // bottom edge, at high speed. The swept cast reports a *non-immediate*
    // grazing contact with the ceiling; the de-pen must NOT shove the body out
    // the ceiling's far X edge (it was teleporting ~900px right, to the world's
    // right wall / out of the world).
    let world = World {
        name: "hub ceiling".to_string(),
        size: Vec2::new(1900.0, 2004.0),
        spawn: Vec2::new(950.0, 883.0),
        blocks: (vec![
            Block::solid("ceiling", Vec2::new(0.0, 0.0), Vec2::new(1904.0, 32.0)),
            Block::solid(
                "right wall",
                Vec2::new(1856.0, 32.0),
                Vec2::new(48.0, 224.0),
            ),
            Block::solid("floor", Vec2::new(0.0, 1980.0), Vec2::new(1904.0, 24.0)),
        ]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.canonical_size = Vec2::new(30.0, 48.0);
    scratch.base_size.base_size = Vec2::new(30.0, 48.0);
    scratch.kinematics.pos = Vec2::new(1000.0, 56.01); // top ~= ceiling bottom (32)
    scratch.kinematics.vel = Vec2::new(-760.0, 0.0); // flying left, fast
    scratch.ground.on_ground = false;
    scratch.flight.fly_enabled = true;

    for i in 0..40 {
        step_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(-1.0, 0.0),
                ..Default::default()
            },
        );
        let b = scratch.kinematics.aabb();
        assert!(
            b.right() <= world.size.x && b.left() >= 0.0,
            "frame {i}: body teleported out of the world: pos={:?} aabb={b:?}",
            scratch.kinematics.pos,
        );
    }
}

/// Exact reproduction of trace 1780544963 tick 644 (fly left along the hub
/// ceiling): the body's top grazes the ceiling's bottom edge while sweeping
/// LEFT, the swept cast returns a spurious *non-immediate* grazing hit, and the
/// de-pen pushed the body out the ceiling's far X edge -- a ~918px teleport
/// RIGHT, past the world. Calls the X-sweep directly with the captured state.
#[test]
fn ceiling_graze_x_sweep_does_not_teleport_body_to_the_far_edge() {
    // Exact trace 1780544963 tick 644 inputs, calling the X-sweep directly.
    let world = World {
        name: "hub ceiling".to_string(),
        size: Vec2::new(1900.0, 2004.0),
        spawn: Vec2::new(950.0, 883.0),
        blocks: (vec![
            Block::solid("ceiling", Vec2::new(0.0, 0.0), Vec2::new(1904.0, 32.0)),
            Block::solid(
                "right wall",
                Vec2::new(1856.0, 32.0),
                Vec2::new(48.0, 224.0),
            ),
        ]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.canonical_size = Vec2::new(30.0, 48.0);
    scratch.base_size.base_size = Vec2::new(30.0, 48.0);
    scratch.kinematics.pos = Vec2::new(1000.9404, 56.01338);
    scratch.kinematics.vel = Vec2::new(-760.0, 1.6108618);
    let dt = 0.006874742_f32;
    let delta_x = scratch.kinematics.vel.x * dt;
    let gravity_dir = crate::Vec2::new(0.0, 1.0);
    let prev_feet_coord = scratch
        .kinematics
        .aabb()
        .feet_coord(gravity_dir);
    super::super::collision::sweep_player_axis_clusters(
        &world,
        &mut scratch.kinematics,
        &mut scratch.ground,
        &mut scratch.wall,
        &scratch.body_mode,
        &scratch.env_contact,
        crate::collision_semantics::Axis::X,
        delta_x,
        prev_feet_coord,
        false,
        gravity_dir,
        &mut Vec::new(),
    &mut None, &mut None, None);
    let after = scratch.kinematics.pos;
    assert!(
        after.x < 1100.0,
        "X-sweep teleported the body out the ceiling's far edge: pos={after:?} (delta_x={delta_x})",
    );
}

#[test]
fn one_way_drop_through_works_under_inverted_gravity() {
    // Deterministic mirror of the down-gravity test: the player rests on the platform's BOTTOM
    // face and local "down + jump" drops them through, toward gravity (-Y).
    use crate::test_support::TEST_TUNING;
    let g = Vec2::new(0.0, -1.0);
    let tuning = TestTuning {
        gravity_dir: g,
        gravity_sign: -1.0,
        ..TEST_TUNING
    };
    let step = |world: &World, scratch: &mut BodyClusterScratch, input: InputState| {
        update_player_with_tuning_scratch(world, scratch, input, 1.0 / 60.0, tuning);
    };

    let mut world = test_world();
    // one-way platform; its BOTTOM face is the gravity-up (rest) side under inversion.
    let plat_min_y = 400.0;
    world.blocks.push(Block::one_way(
        "inv drop platform",
        Vec2::new(360.0, plat_min_y),
        Vec2::new(180.0, 12.0),
    ));
    let plat_bottom = plat_min_y + 12.0;

    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.pos = Vec2::new(450.0, plat_bottom + scratch.kinematics.size().y * 0.5);
    scratch.kinematics.material = crate::frame::BodyMaterial::IDENTITY.turned(std::f64::consts::PI).unwrap();
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    for _ in 0..6 {
        step(&world, &mut scratch, InputState::default());
    }
    let resting_y = scratch.kinematics.pos.y;
    assert!(
        scratch.ground.on_ground,
        "player should rest on the one-way's bottom face under inverted gravity"
    );

    // In engine `InputState`, axis_y is already controlled-body-local.
    // Local down alone (toward gravity) must NOT drop through.
    for _ in 0..6 {
        step(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                ..Default::default()
            },
        );
    }
    assert!(
        (scratch.kinematics.pos.y - resting_y).abs() < 1.0,
        "descend-alone must not drop through (moved {} px)",
        scratch.kinematics.pos.y - resting_y
    );

    // Local down + jump drops through, toward gravity (-Y, so pos.y decreases).
    step(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            axes: crate::LocalAxes::new(0.0, 1.0),
            ..Default::default()
        },
    );
    for _ in 0..10 {
        step(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                ..Default::default()
            },
        );
    }
    assert!(
        scratch.kinematics.pos.y < resting_y - 12.0,
        "descend+jump should drop the player through toward gravity under inverted gravity (delta {})",
        scratch.kinematics.pos.y - resting_y
    );
}

#[test]
fn sideways_gravity_blink_wall_is_ground_support() {
    // Blink walls are still authored surfaces for contact: blink pathing may pass
    // through them with upgrades, but a controlled body standing on their
    // gravity-facing face should be grounded just like on Solid.
    use crate::test_support::TEST_TUNING;
    use crate::world::{BlinkWallTier, Block, World};

    let world = World {
        name: "side blink support".to_string(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(500.0, 300.0),
        blocks: (vec![Block::blink_wall(
            "blink support",
            Vec2::new(300.0, 120.0),
            Vec2::new(16.0, 360.0),
            BlinkWallTier::Soft,
        )]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    let g = Vec2::new(-1.0, 0.0); // feet point screen-left
    let tuning = TestTuning {
        gravity_dir: g,
        gravity_sign: 1.0,
        ..TEST_TUNING
    };
    for _ in 0..90 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }

    let body = scratch.kinematics.aabb();
    assert!(
        scratch.ground.on_ground,
        "blink-wall side support must ground"
    );
    assert!(
        (body.left() - 316.0).abs() < 6.0,
        "feet edge should rest on the blink wall's right face; left={}",
        body.left()
    );
}

#[test]
fn one_way_platform_works_under_sideways_gravity() {
    // One-way passability is authored against the acceleration frame: under
    // gravity-left the platform's right face is its anti-gravity/top face.
    use crate::test_support::TEST_TUNING;
    use crate::world::{Block, World};

    let world = World {
        name: "side one-way".to_string(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(500.0, 300.0),
        blocks: (vec![Block::one_way(
            "side oneway",
            Vec2::new(300.0, 120.0),
            Vec2::new(16.0, 360.0),
        )]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.kinematics.vel = Vec2::ZERO;
    scratch.ground.on_ground = false;

    let g = Vec2::new(-1.0, 0.0);
    let tuning = TestTuning {
        gravity_dir: g,
        gravity_sign: 1.0,
        ..TEST_TUNING
    };
    for _ in 0..90 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }
    let resting_x = scratch.kinematics.pos.x;
    let body = scratch.kinematics.aabb();
    assert!(
        scratch.ground.on_ground,
        "sideways one-way must be standable"
    );
    assert!(
        (body.left() - 316.0).abs() < 6.0,
        "feet edge should rest on the one-way's right face; left={}",
        body.left()
    );

    // Local down alone does not drop through.
    for _ in 0..6 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        (scratch.kinematics.pos.x - resting_x).abs() < 1.0,
        "descend-alone must not drop through sideways one-way"
    );

    update_player_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            axes: crate::LocalAxes::new(0.0, 1.0),
            ..Default::default()
        },
        1.0 / 60.0,
        tuning,
    );
    for _ in 0..12 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(0.0, 1.0),
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        scratch.kinematics.pos.x < resting_x - 12.0,
        "descend+jump should drop through toward local down/gravity; delta {}",
        scratch.kinematics.pos.x - resting_x
    );
}

/// The shared kinematic primitive already forbids this (`is_contact_range_snap`); the authored
/// player collision path did not, so every penetration-resolution snap/push here must stay bounded
/// by the body's own half-extent. This pins the player path to the same no-pushout invariant.
#[test]
fn deeply_embedded_player_is_not_pushout_teleported_under_sideways_gravity() {
    use crate::AbilitySet;
    use crate::world::Block;

    // A big solid the player is jammed inside, far from every face — like the
    // hub's wide floor/ceiling slabs. With gravity along +X, X is the gravity
    // axis and Y the side axis, exercising both resolution branches.
    let world = World {
        name: "embed-hub".into(),
        size: Vec2::new(1900.0, 2004.0),
        spawn: Vec2::new(950.0, 1000.0),
        blocks: (vec![
            Block::solid("slab", Vec2::new(300.0, 300.0), Vec2::new(700.0, 700.0)),
            // Containing walls (like the hub's perimeter) so a body falling
            // sideways out of the slab is CAUGHT, never flung out of the world.
            Block::solid("left wall", Vec2::new(0.0, 0.0), Vec2::new(48.0, 2004.0)),
            Block::solid(
                "right wall",
                Vec2::new(1852.0, 0.0),
                Vec2::new(48.0, 2004.0),
            ),
        ]).into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    let start = Vec2::new(650.0, 650.0); // deep inside the 700x700 slab

    // (1) A SINGLE resolution step must stay bounded in every cardinal gravity.
    // Gravity magnitude is zeroed so the only motion is penetration resolution
    // (no free-fall to confound the per-tick budget) — the body's own velocity,
    // not a pushout teleport, is what carries it out the near face over later
    // frames. This mirrors the kinematic primitive's `deeply_embedded` guard.
    for dir in [
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
    ] {
        let tuning = TestTuning {
            base: MovementTuning {
                gravity: 0.0,
                ..DEFAULT_TUNING
            },
            gravity_dir: dir,
            ..TEST_TUNING
        };
        let mut scratch =
            BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
        scratch.kinematics.pos = start;
        scratch.kinematics.vel = Vec2::ZERO;
        let cap = scratch.kinematics.aabb().half_size().length() + 1.0;
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
        let moved = (scratch.kinematics.pos - start).length();
        assert!(
            moved <= cap,
            "gravity {dir:?}: penetration resolution pushout-teleported the player \
             {moved:.1}px (cap {cap:.1}px) to {:?}",
            scratch.kinematics.pos
        );
    }

    // (2) Under real sideways gravity the body falls THROUGH the slab and out
    // its near face, but must never be flung outside the world envelope — the
    // actual OOB the actor trace recorded (player at x=-81, outside x).
    let tuning = TestTuning {
        gravity_dir: Vec2::new(-1.0, 0.0),
        ..TEST_TUNING
    };
    let mut scratch =
        BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    scratch.kinematics.pos = start;
    scratch.kinematics.vel = Vec2::ZERO;
    for tick in 0..240 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
        let p = scratch.kinematics.pos;
        assert!(
            p.x > 0.0 && p.x < world.size.x && p.y > 0.0 && p.y < world.size.y,
            "tick {tick}: player was flung out of the world to {p:?}",
        );
    }
}

/// .1 — THE IMPOSSIBLE GAP. Where a body is claimed by TWO solids on the same axis in one
/// frame, the outcome must not depend on the order those solids happen to sit in
/// `world.blocks`.
///
/// and the honest outcome here is NOT a position. In this fixture the body physically does
/// not fit: the ceiling demands `centre >= 264` and the platform demands `centre <= 248`, so
/// the feasible interval is EMPTY and there is no legal place to put the body. The block Vec is
/// pure construction order (LDtk emission for the authored base, then moving platforms, then
/// ECS overlay solids, then gate solids), which made the outcome silently different when
/// authoring order changed.
///
/// sorting the contacts and resolving deepest-first was proposed and REJECTED, and the reason
/// is the whole point of this test: it makes the answer deterministic without making it
/// correct. After obeying one side the body is still invalid with respect to the other, so a
/// green "both orders agree" would have concealed the real physical condition. What a crush
/// MEANS (damage, death, a stock, displacement, immunity) is game policy and deliberately
/// unwired in the kernel.
///
/// this is NOT the no-artificial-pushout refusal. Both corrections are
/// 8px against a body whose half-extent is ~28px, so `is_contact_range_snap`
/// accepts both: nothing declines, and the old divergence was iteration order
/// alone. The existing
/// `deeply_embedded_player_is_not_pushout_teleported_under_sideways_gravity`
/// is about a body deep inside ONE slab and does not defend this behaviour.
#[test]
fn a_body_between_two_closing_solids_resolves_the_same_in_either_block_order() {
    // Ceiling spans y 200..240; platform spans y 272..312. The 32px gap is
    // narrower than the 48px body, so the body overlaps BOTH by 8px — the
    // classic crush the plan doc names (a ceiling and a rising platform).
    let ceiling = || Block::solid("ceiling", Vec2::new(0.0, 200.0), Vec2::new(1600.0, 40.0));
    let platform = || {
        Block::solid(
            "rising platform",
            Vec2::new(300.0, 272.0),
            Vec2::new(200.0, 40.0),
        )
    };
    let start = Vec2::new(400.0, 256.0);
    let world_with = |blocks: Vec<Block>| World {
        name: "closing solids".into(),
        size: Vec2::new(1600.0, 900.0),
        spawn: start,
        blocks: blocks.into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };

    // Gravity magnitude zeroed so the ONLY motion in the frame is penetration
    // repair — the isolation `deeply_embedded_player_is_not_pushout_teleported_
    // under_sideways_gravity` above uses for the same reason. `gravity_dir`
    // stays +Y, so Y keeps the gravity role and X the side role.
    let tuning = TestTuning {
        base: MovementTuning {
            gravity: 0.0,
            ..DEFAULT_TUNING
        },
        ..TEST_TUNING
    };

    let settle = |blocks: Vec<Block>| {
        let world = world_with(blocks);
        let mut scratch = scratch_with(AbilitySet::sandbox_all(), start);
        scratch.kinematics.pos = start;
        scratch.kinematics.vel = Vec2::ZERO;
        scratch.ground.on_ground = false;
        for _ in 0..4 {
            update_player_with_tuning_scratch(
                &world,
                &mut scratch,
                InputState::default(),
                1.0 / 60.0,
                tuning,
            );
        }
        scratch.kinematics.pos
    };

    let ceiling_first = settle(vec![ceiling(), platform()]);
    let platform_first = settle(vec![platform(), ceiling()]);

    assert!(
        (ceiling_first - platform_first).length() < 1.0e-3,
        "resolution depends on block order: ceiling-first settled at {ceiling_first:?}, \
         platform-first at {platform_first:?} — same world, same frame, \
         {:.1}px apart",
        (ceiling_first - platform_first).length(),
    );
    // the poison for "make it deterministic and call it fixed": agreeing on
    // 248 (or on 264, or on the midpoint) would satisfy the assertion above
    // while placing the body somewhere no surface accepts.
    assert!(
        (ceiling_first - start).length() < 1.0e-3,
        "no position satisfies both solids, so repair must not invent one — \
         the body was moved from {start:?} to {ceiling_first:?}",
    );

    // And the frame says WHY, identically either way round.
    let conflict =
        |blocks: Vec<Block>| -> Option<crate::collision_semantics::AxisConstraintConflict> {
            let world = world_with(blocks);
            let mut scratch = scratch_with(AbilitySet::sandbox_all(), start);
            scratch.kinematics.pos = start;
            scratch.kinematics.vel = Vec2::ZERO;
            let gravity_dir = Vec2::new(0.0, 1.0);
            let prev_feet_coord = scratch
                .kinematics
                .aabb()
                .feet_coord(gravity_dir);
            super::super::collision::sweep_player_axis_clusters(
                &world,
                &mut scratch.kinematics,
                &mut scratch.ground,
                &mut scratch.wall,
                &scratch.body_mode,
                &scratch.env_contact,
                crate::collision_semantics::Axis::Y,
                0.0,
                prev_feet_coord,
                false,
                gravity_dir,
                &mut Vec::new(),
            &mut None, &mut None, None)
        };
    let from_ceiling_first = conflict(vec![ceiling(), platform()])
        .expect("a 32px gap cannot hold a 48px body — the axis must report no feasible position");
    let from_platform_first = conflict(vec![platform(), ceiling()])
        .expect("a 32px gap cannot hold a 48px body — the axis must report no feasible position");
    assert_eq!(
        from_ceiling_first, from_platform_first,
        "the reported conflict depends on block order",
    );
    assert!(
        (from_ceiling_first.overconstraint() - 16.0).abs() < 1.0e-3,
        "expected 16px of unremovable penetration, got {:?}",
        from_ceiling_first,
    );
}

/// It must settle in exactly one place whichever order the blocks are authored in, and it must
/// NOT be reported as crushed.
///
/// that second assertion is the poison. A resolver that answered "two solids
/// claim this axis" with a conflict would make the impossible-gap test above
/// green while breaking every step, ledge and tile seam in the game.
#[test]
fn two_solids_with_a_legal_interval_resolve_the_same_in_either_block_order() {
    // The body (48 tall, centre y 256  feet at 280) is penetrating BOTH: the
    // wide floor's top face at 276 by 4px, and the step's top face at 268 by
    // 12px. Both are supports, so both demand a MAXIMUM on the body's centre
    // (252 and 244) and the interval `(-inf, 244]` is non-empty: the step is
    // the binding claim and the floor is satisfied for free.
    let floor = || Block::solid("wide floor", Vec2::new(0.0, 276.0), Vec2::new(1600.0, 40.0));
    let step = || Block::solid("step", Vec2::new(300.0, 268.0), Vec2::new(200.0, 40.0));
    let start = Vec2::new(400.0, 256.0);
    let world_with = |blocks: Vec<Block>| World {
        name: "step seam".into(),
        size: Vec2::new(1600.0, 900.0),
        spawn: start,
        blocks: blocks.into(),
        water_regions: Vec::new(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
    };
    // Gravity magnitude zeroed for the same reason as the fixture above: the
    // only motion in the frame is penetration repair.
    let tuning = TestTuning {
        base: MovementTuning {
            gravity: 0.0,
            ..DEFAULT_TUNING
        },
        ..TEST_TUNING
    };

    let settle = |blocks: Vec<Block>| {
        let world = world_with(blocks);
        let mut scratch = scratch_with(AbilitySet::sandbox_all(), start);
        scratch.kinematics.canonical_size = Vec2::new(30.0, 48.0);
        scratch.base_size.base_size = Vec2::new(30.0, 48.0);
        scratch.kinematics.pos = start;
        scratch.kinematics.vel = Vec2::ZERO;
        scratch.ground.on_ground = false;
        for _ in 0..4 {
            update_player_with_tuning_scratch(
                &world,
                &mut scratch,
                InputState::default(),
                1.0 / 60.0,
                tuning,
            );
        }
        scratch.kinematics.pos
    };

    let floor_first = settle(vec![floor(), step()]);
    let step_first = settle(vec![step(), floor()]);
    assert!(
        (floor_first - step_first).length() < 1.0e-3,
        "feasible simultaneous contacts resolved by block order: floor-first \
         settled at {floor_first:?}, step-first at {step_first:?}",
    );
    // The deepest claim binds: feet on the step's 268 face, centre at 244.
    assert!(
        (floor_first.y - 244.0).abs() < 1.0e-3,
        "expected the body to settle on the step's top face (centre y 244), got {floor_first:?}",
    );

    let conflict =
        |blocks: Vec<Block>| -> Option<crate::collision_semantics::AxisConstraintConflict> {
            let world = world_with(blocks);
            let mut scratch = scratch_with(AbilitySet::sandbox_all(), start);
            scratch.kinematics.canonical_size = Vec2::new(30.0, 48.0);
            scratch.base_size.base_size = Vec2::new(30.0, 48.0);
            scratch.kinematics.pos = start;
            scratch.kinematics.vel = Vec2::ZERO;
            let gravity_dir = Vec2::new(0.0, 1.0);
            let prev_feet_coord = scratch
                .kinematics
                .aabb()
                .feet_coord(gravity_dir);
            super::super::collision::sweep_player_axis_clusters(
                &world,
                &mut scratch.kinematics,
                &mut scratch.ground,
                &mut scratch.wall,
                &scratch.body_mode,
                &scratch.env_contact,
                crate::collision_semantics::Axis::Y,
                0.0,
                prev_feet_coord,
                false,
                gravity_dir,
                &mut Vec::new(),
            &mut None, &mut None, None)
        };
    assert_eq!(
        conflict(vec![floor(), step()]),
        None,
        "two supports with a legal interval are not a crush",
    );
    assert_eq!(conflict(vec![step(), floor()]), None);
}

/// ⛔⛔ A BLINK WALL STOPS AN ORDINARY BODY, AND NOTHING SAID SO.
///
/// A blink wall is the engine's *"wall only a blink may pass"*. MEASURED
/// 2026-09-11 while collapsing the projectile road's three `Solid | BlinkWall`
/// filters onto one predicate: **no test anywhere asserted that an ordinary
/// body is stopped by one.** The sibling arm above asks about SUPPORT, which
/// goes through `is_support_surface` — a different predicate, with `OneWay` in
/// it. Two questions, two predicates, one of them guarded.
///
/// ⭐ THE PREDICATE THIS ARM ACTUALLY REACHES IS `is_solid_for_axis`, measured
/// rather than assumed: deleting `BlinkWall` from it reddens this test. Deleting
/// `BlinkWall` from `is_full_collision_surface` does NOT — that one feeds
/// rideability and contact merging (`movement/collision.rs`,
/// `surface_momentum`), and **its `BlinkWall` arm is still unguarded**, which is
/// a separate open finding rather than something this test covers. ⚠ Writing
/// "this guards `is_full_collision_surface`" was my first version, and it named
/// a mechanism the fixture never touches.
///
/// ⛔⛔ **IT IS SELF-CONTROLLING, AND THE FIRST VERSION WAS NOT.** That version
/// walked a body at a blink wall and asserted it did not pass. It PASSED with
/// the wall replaced by a `Hazard`, which must not block anything — because the
/// body never reached x=300 in the frames it was given (it stopped at 295.7).
/// "It did not pass the wall" was a statement about a body that never arrived.
/// ⇒ The same walk now runs against BOTH kinds and the Hazard arm must get
/// PAST the line the blink arm must not cross. A fixture that stops short fails
/// the control instead of certifying the claim.
///
/// ⭐ WALKING, not blinking: `AbilitySet::default()` has no blink, so the
/// traversal road cannot answer for the wall. The claim is about a body with no
/// such road at all.
#[test]
fn a_blink_wall_stops_a_body_that_cannot_blink() {
    use crate::test_support::TEST_TUNING;
    use crate::world::{BlinkWallTier, Block, World};

    let wall_left = 300.0;
    // ⚠ THE CONTROL IS AN EMPTY LANE, NOT A DIFFERENT BLOCK KIND. The first
    // attempt used a `Hazard` as the "non-blocking" arm; a hazard is not inert —
    // it acts on the body — so the control measured a second mechanism rather
    // than an unobstructed walk.
    let walk_into = |blocking: bool| -> f32 {
        let mut blocks = vec![Block::solid(
            "floor",
            Vec2::new(0.0, 560.0),
            Vec2::new(800.0, 40.0),
        )];
        if blocking {
            blocks.push(Block::blink_wall(
                "the wall",
                Vec2::new(wall_left, 200.0),
                Vec2::new(16.0, 360.0),
                BlinkWallTier::Soft,
            ));
        }
        let world = World {
            name: "blink wall in the way".to_string(),
            size: Vec2::new(800.0, 600.0),
            spawn: Vec2::new(200.0, 540.0),
            blocks: blocks.into(),
            water_regions: Vec::new(),
            climbable_regions: Vec::new(),
            chains: (Vec::new()).into(),
            edges: Default::default(),
            one_way_yields: true,
        };
        let mut scratch = scratch_with(AbilitySet::default(), world.spawn);
        scratch.kinematics.vel = Vec2::ZERO;
        for _ in 0..900 {
            update_player_with_tuning_scratch(
                &world,
                &mut scratch,
                InputState {
                    axes: crate::LocalAxes::new(1.0, 0.0),
                    control_dt: 1.0 / 60.0,
                    ..Default::default()
                },
                1.0 / 60.0,
                TEST_TUNING,
            );
        }
        scratch.kinematics.aabb().max.x
    };

    // ⚠ THE CONTROL FIRST, because it is the arm that decides whether the claim
    // below is about the WALL or about a body that ran out of frames.
    let unobstructed = walk_into(false);
    assert!(
        unobstructed > wall_left + 8.0,
        "the same walk down an EMPTY lane only reached {unobstructed}, \
         short of the {wall_left} line — so this fixture cannot tell a wall that \
         stops a body from a body that never arrived"
    );

    let blocked = walk_into(true);
    assert!(
        blocked <= wall_left + 1.0,
        "a body with no blink walked THROUGH a blink wall: its right edge is \
         {blocked}, the wall starts at {wall_left} (the same walk reaches \
         {unobstructed} with nothing in the way)"
    );
}

/// ⛔⛤ A ONE-WAY DOES NOT BLOCK A BODY SIDEWAYS, AND NO MOVEMENT TEST SAID SO.
///
/// ⭐⭐ WHAT IT GUARDS, MEASURED RATHER THAN ASSERTED — and the first three
/// answers were wrong. It guards a CONJUNCTION of two gates in series, and no
/// single-predicate poison reddens it:
///
/// ```text
/// is_solid_for_axis(OneWay, side axis)  -> false   collision.rs:324, the sweep filter
/// one_way_landing_from_feet(..)         -> false   collision.rs:330, the landing rule
/// ```
///
/// Break ONE and a one-way still does not block: broke the first alone (green),
/// the second alone (green), the repair's own axis gate at `:535` alone (green).
/// Break BOTH and this test fails — a body's right edge stops at 300 against an
/// empty-lane reach of 520.7. **That is defence in depth, and it is the reason
/// this test is worth more than either predicate's unit assertion.**
///
/// ⛔⛔ IT DOES NOT GUARD `is_full_collision_surface`, AND SAYING SO WAS THIS
/// TEST'S FIRST DOC COMMENT. That predicate has exactly one movement caller —
/// `collision.rs:551`, a gravity-axis NESTING ESCAPE — which a sideways walk
/// never reaches. MEASURED 2026-09-11 by making the two published predicates
/// identical (`is_full_collision_surface` given `OneWay`, and the symbol-level
/// assertion in `collision_semantics/tests.rs` flipped with it, as anyone
/// collapsing them would): **`ambition_platformer2d_core` stayed green at 547
/// tests**, and the only four reds in the workspace were projectile passthrough
/// tests in `shared_tangle` and the monolith.
/// ⇒ So that predicate's movement half remains UNGUARDED and this test does not
/// close it — the gap is narrower than "blocks both axes" and is about escaping
/// from INSIDE a surface. Its `BlinkWall` arm is separately open; see
/// `a_blink_wall_stops_a_body_that_cannot_blink` above.
/// ⚠ The reverse poison is not symmetric: dropping `OneWay` from
/// `is_support_surface` reddens SIX core movement tests. One predicate of the
/// pair is well guarded and the other is guarded only by another domain.
///
/// ⭐ THREE ARMS, because two cannot tell the claim from an accident. The empty
/// lane proves the walk ARRIVES (the failure mode next door: a body that stopped
/// at 295.7 was read as "the wall held"), and the solid arm proves this lane
/// CAN be blocked — without it, "passed through" is also what a fixture where
/// nothing blocks anything reports.
#[test]
fn a_one_way_does_not_block_a_body_walking_sideways_into_it() {
    use crate::test_support::TEST_TUNING;
    use crate::world::{Block, World};

    let obstacle_left = 300.0;
    let walk_into = |kind: Option<bool>| -> f32 {
        let mut blocks = vec![Block::solid(
            "floor",
            Vec2::new(0.0, 560.0),
            Vec2::new(800.0, 40.0),
        )];
        // `None` is the EMPTY LANE control — the absence of the subject, not a
        // different block in its place.
        match kind {
            Some(true) => blocks.push(Block::solid(
                "a wall that really does block",
                Vec2::new(obstacle_left, 200.0),
                Vec2::new(16.0, 360.0),
            )),
            Some(false) => blocks.push(Block::one_way(
                "a one-way stood on its end",
                Vec2::new(obstacle_left, 200.0),
                Vec2::new(16.0, 360.0),
            )),
            None => {}
        }
        let world = World {
            name: "sideways into a one-way".to_string(),
            size: Vec2::new(800.0, 600.0),
            spawn: Vec2::new(200.0, 540.0),
            blocks: blocks.into(),
            water_regions: Vec::new(),
            climbable_regions: Vec::new(),
            chains: (Vec::new()).into(),
            edges: Default::default(),
            one_way_yields: true,
        };
        let mut scratch = scratch_with(AbilitySet::default(), world.spawn);
        scratch.kinematics.vel = Vec2::ZERO;
        for _ in 0..900 {
            update_player_with_tuning_scratch(
                &world,
                &mut scratch,
                InputState {
                    axes: crate::LocalAxes::new(1.0, 0.0),
                    control_dt: 1.0 / 60.0,
                    ..Default::default()
                },
                1.0 / 60.0,
                TEST_TUNING,
            );
        }
        scratch.kinematics.aabb().max.x
    };

    // The control first: it decides whether the claim below is about the block
    // or about a body that ran out of frames.
    let unobstructed = walk_into(None);
    assert!(
        unobstructed > obstacle_left + 8.0,
        "the same walk down an EMPTY lane only reached {unobstructed}, short of \
         the {obstacle_left} line — this fixture cannot tell a body that passed \
         through from one that never arrived"
    );

    // And the lane CAN be blocked, or "it passed through" says nothing.
    let solid = walk_into(Some(true));
    assert!(
        solid <= obstacle_left + 1.0,
        "a plain solid wall did not stop the walk (right edge {solid}, wall at \
         {obstacle_left}) — so this fixture cannot tell blocking from passing"
    );

    let one_way = walk_into(Some(false));
    assert!(
        one_way > obstacle_left + 8.0,
        "a body walking SIDEWAYS was stopped by a one-way: its right edge is \
         {one_way}, the one-way starts at {obstacle_left}, and the same walk \
         reaches {unobstructed} down an empty lane. A one-way blocks on the \
         GRAVITY axis only, and two gates say so: the sweep's axis filter and \
         the landing rule. Both are broken if you are reading this."
    );
}

#[test]
fn a_jump_beside_stacked_wall_blocks_is_not_a_ceiling_hit() {
    for width in [17.3, 30.0, 31.731] {
        for offset in [0.0, 20000.0] {
            for facing in [-1.0, 1.0] {
                for ceiling in [false, true] {
                    let wall_x = offset + if facing > 0.0 { 300.0 } else { 700.0 };
                    let tile_x = if facing > 0.0 { wall_x } else { wall_x - 32.0 };
                    let start = Vec2::new(wall_x - facing * (width * 0.5), 485.0);
                    let mut world = World::new("stacked wall", Vec2::new(40000.0, 900.0), start, vec![
                        Block::solid("floor", Vec2::new(0.0, 500.0), Vec2::new(40000.0, 32.0)),
                        Block::solid("wall foot", Vec2::new(tile_x, 468.0), Vec2::splat(32.0)),
                        Block::solid("wall above", Vec2::new(tile_x, 436.0), Vec2::splat(32.0)),
                    ]);
                    if ceiling {
                        world.blocks.push(Block::solid("ceiling over body", Vec2::new(start.x - 16.0, 436.0), Vec2::new(32.0, 32.0)));
                    }
                    let mut body = scratch_with(AbilitySet::basic(), start);
                    body.kinematics.canonical_size = Vec2::new(width, 30.0);
                    for _ in 0..6 {
                        step_scratch(&world, &mut body, InputState { axes: crate::LocalAxes::new(facing, 0.0), ..Default::default() });
                    }
                    assert!(body.ground.on_ground);
                    let resting = body.kinematics.pos.y;
                    let mut hit_head = false;
                    for frame in 0..6 {
                        let events = step_scratch(&world, &mut body, InputState {
                            axes: crate::LocalAxes::new(facing, 0.0),
                            movement: crate::ActionEdges::EMPTY.with(crate::MovementAction::Jump,
                                crate::Edge { pressed: frame == 0, held: true, released: false }),
                            ..Default::default()
                        });
                        hit_head |= events.contacts.iter().any(|contact| contact.kind == crate::collision_semantics::ContactKind::Head);
                    }
                    assert_eq!(hit_head, ceiling, "width={width}, offset={offset}, facing={facing}, ceiling={ceiling}, pos={:?}", body.kinematics.pos);
                    assert_eq!(resting - body.kinematics.pos.y > 10.0, !ceiling,
                        "width={width}, offset={offset}, facing={facing}, ceiling={ceiling}, resting={resting}, pos={:?}", body.kinematics.pos);
                }
            }
        }
    }
}

#[test]
fn stationary_material_uses_far_side_support_and_repair() {
    use crate::frame::{PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(100.0, 300.0), -Vec2::Y), half_length: 40.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(600.0, 100.0), Vec2::Y), half_length: 40.0 };
    let links = [PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection), PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection)];
    let world = World::new("stationary material", Vec2::splat(2000.0), Vec2::ZERO, vec![
        Block::solid("source floor", Vec2::new(0.0, 300.0), Vec2::new(400.0, 40.0)),
        Block::solid("far shelf", Vec2::new(550.0, 106.0), Vec2::new(100.0, 20.0)),
    ]);
    for penetration in [0.0, 2.0] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(100.0, 290.0 + penetration));
        body.kinematics.canonical_size = Vec2::splat(32.0);
        body.kinematics.vel = Vec2::ZERO;
        let mut contacts = Vec::new();
        let mut refusal = None;
        let conflict = super::super::collision::sweep_player_axis_clusters(&world,
            &mut body.kinematics, &mut body.ground, &mut body.wall, &body.body_mode,
            &body.env_contact, crate::collision_semantics::Axis::Y, 0.0, 306.0, false,
            Vec2::Y, &mut contacts, &mut Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0),
                budget: PieceBudget::COMPOSED}), &mut refusal, None);
        assert!(refusal.is_none(), "{refusal:?}");
        assert!(conflict.is_none(), "{conflict:?}");
        assert_eq!(body.kinematics.pos, Vec2::new(100.0, 290.0), "penetration {penetration}");
        assert!(body.ground.on_ground);
        assert!(contacts.iter().any(|contact| contact.kind == crate::collision_semantics::ContactKind::Support
            && contact.point.y == 306.0));
        body.ground.invalidate();
        let (_, mut clusters) = body.parts();
        let baseline = super::super::kernel::establish_axis_ground_contact_baseline(&world, &mut clusters,
            crate::MotionFrame::from_direction(Vec2::Y, 900.0), Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0),
                budget: PieceBudget::COMPOSED})).unwrap();
        assert!(matches!(baseline.transition_to(true), crate::GroundContactTransition::InitializedGrounded),
            "a fresh body on far-side support must not report another landing");
    }
}

#[test]
fn an_axis_crossing_keeps_its_source_chart_until_rebase() {
    use crate::frame::{PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(100.0, 100.0), -Vec2::X), half_length: 40.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(600.0, 100.0), Vec2::X), half_length: 40.0 };
    let links = [PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection), PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection)];
    let world = World::new("root crossing", Vec2::splat(2000.0), Vec2::ZERO, vec![
        Block::solid("entry back", Vec2::new(100.0, 0.0), Vec2::new(16.0, 200.0)),
        Block::solid("exit back", Vec2::new(584.0, 0.0), Vec2::new(16.0, 200.0)),
    ]);
    let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(80.0, 100.0));
    body.kinematics.canonical_size = Vec2::splat(16.0);
    body.kinematics.vel = Vec2::X * 50.0;
    let mut refusal = None;
    let mut admission = Some(MotionAdmission { span: Default::default(), links: &links, first: None,
        budget: PieceBudget::COMPOSED});
    super::super::collision::sweep_player_axis_clusters(&world, &mut body.kinematics,
        &mut body.ground, &mut body.wall, &body.body_mode, &body.env_contact,
        crate::collision_semantics::Axis::X, 50.0, 108.0, false, Vec2::Y,
        &mut Vec::new(), &mut admission, &mut refusal, None);
    assert!(refusal.is_none(), "{refusal:?}");
    assert_eq!(body.kinematics.pos, Vec2::new(130.0, 100.0));
}

#[test]
fn transverse_motion_keeps_its_speed_after_canonical_floor_repair() {
    let world = World::new("rounded floor", Vec2::splat(2000.0), Vec2::ZERO, vec![
        Block::solid("floor", Vec2::new(0.0, 896.0), Vec2::new(2000.0, 40.0)),
    ]);
    for sign in [-1.0, 1.0] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(1000.0, 872.0));
        body.kinematics.canonical_size = Vec2::new(30.065935, 48.000004);
        body.kinematics.vel = Vec2::X * (600.0 * sign);
        let mut refusal = None;
        super::super::collision::sweep_player_axis_clusters(&world, &mut body.kinematics,
            &mut body.ground, &mut body.wall, &body.body_mode, &body.env_contact,
            crate::collision_semantics::Axis::X, 10.0 * sign, 896.0, false, Vec2::Y,
            &mut Vec::new(), &mut None, &mut refusal, None);
        assert!(refusal.is_none(), "{refusal:?}");
        assert_eq!(body.kinematics.pos.x, 1000.0 + 10.0 * sign);
        assert_eq!(body.kinematics.vel.x, 600.0 * sign);
        assert!(f64::from(body.kinematics.pos.y) + f64::from(body.kinematics.canonical_size.y) * 0.5 <= 896.0);
    }
}

#[test]
fn portal_host_boundaries_do_not_gain_solid_area_after_chart_projection() {
    use crate::frame::{BodyMaterial, MapConvention, PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    let a = PortalAperture { frame: PortalFrame::fixed(Vec2::new(300.0, 896.0), -Vec2::Y), half_length: 46.0 };
    let b = PortalAperture { frame: PortalFrame::fixed(Vec2::new(600.0, 896.0), -Vec2::Y), half_length: 46.0 };
    let mut remote = PortalLink::new(
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(1500.0, 300.0), -Vec2::X), half_length: 40.0 },
        PortalAperture { frame: PortalFrame::fixed(Vec2::new(1800.0, 200.0), Vec2::X), half_length: 40.0 }, 2, crate::frame::MapConvention::Reflection);
    remote.enter_step = crate::frame::ApertureStep::ending_at(remote.enter.frame, Vec2::ZERO, 0.25);
    let links = [PortalLink::new(a, b, 0, crate::frame::MapConvention::Reflection), PortalLink::new(b, a, 1, crate::frame::MapConvention::Reflection), remote];
    let world = World::new("floor boundary", Vec2::splat(2000.0), Vec2::ZERO, vec![
        Block::solid("floor", Vec2::new(0.0, 896.0), Vec2::new(2816.0, 64.0)),
    ]);
    let values: [f64; 5] = [1.0, 0.41614693139425274, -0.9092973834181797, 0.9092973834181797, 0.41614693139425274];
    let bytes: Vec<u8> = values.into_iter().flat_map(f64::to_le_bytes).chain(0_u64.to_le_bytes()).collect();
    let mut material: BodyMaterial = crate::snapshot::decode_state(&bytes).unwrap();
    for turn in 0..24 {
      for y in [871.25006, 878.75006, 879.37506, 883.12506, 886.87506, 890.62506] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(607.25, y));
        body.kinematics.canonical_size = Vec2::new(30.065935, 48.000004);
        body.kinematics.material = material;
        let before = body.kinematics;
        let mut contacts = Vec::new();
        let mut refusal = None;
        super::super::collision::sweep_player_axis_clusters(&world, &mut body.kinematics,
            &mut body.ground, &mut body.wall, &body.body_mode, &body.env_contact,
            crate::collision_semantics::Axis::Y, 0.0, 920.0, false, Vec2::Y,
            &mut contacts, &mut Some(MotionAdmission { span: Default::default(), links: &crate::frame::thread::with_convention(&links, MapConvention::Rotation), first: Some(1),
                budget: PieceBudget::COMPOSED}), &mut refusal, None);
        assert!(refusal.is_none(), "{refusal:?}");
        assert!(!body.ground.on_ground, "turn {turn}, y {y}: {contacts:?}");
        assert_eq!(body.kinematics, before);
        let domain = body.kinematics.canonical_material().unwrap();
        let cast = crate::frame::material_cast::MaterialCast::new(crate::frame::thread::MaterialPrimitive {
            domain: &domain, to_world: body.kinematics.material_map().unwrap(),
        }, body.kinematics.pos, Vec2::Y * 0.625, 0.0..1.0);
        for link_count in [2, 3] {
            let cells = cast.clone().cells(Some(MotionAdmission { span: Default::default(), links: &crate::frame::thread::with_convention(&links[..link_count], MapConvention::Rotation), first: Some(1),
                budget: PieceBudget::COMPOSED})).unwrap();
            let hit = world.first_material_contact(&cells, |_, _, _| Ok(true)).unwrap();
            assert!(hit.is_none(), "links {link_count}, turn {turn}, y {y}: {hit:?}; cells {:?}", cells.parts());
        }
      }
      material = material.turned(8.0 * f64::from(1.0_f32 / 60.0)).unwrap();
    }
}

#[test]
fn an_axis_body_can_cross_a_portal_in_a_ground_line() {
    use crate::frame::{PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    let a = PortalAperture { frame: PortalFrame::fixed(Vec2::new(100.0, 300.0), -Vec2::Y), half_length: 40.0 };
    let b = PortalAperture { frame: PortalFrame::fixed(Vec2::new(600.0, 100.0), Vec2::Y), half_length: 40.0 };
    let links = [PortalLink::new(a, b, 0, crate::frame::MapConvention::Reflection), PortalLink::new(b, a, 1, crate::frame::MapConvention::Reflection)];
    let mut world = World::new("line host", Vec2::splat(2000.0), Vec2::ZERO, vec![]);
    world.chains.push(crate::SurfaceChain::open("floor", vec![Vec2::new(0.0, 300.0), Vec2::new(400.0, 300.0)]));
    let mut body = scratch_with(AbilitySet::default(), Vec2::new(100.0, 260.0));
    body.kinematics.canonical_size = Vec2::splat(32.0);
    let mut touching = body.clone();
    touching.kinematics.pos.y = 284.0;
    let mut refusal = None;
    super::super::collision::sweep_player_axis_clusters(&world, &mut touching.kinematics,
        &mut touching.ground, &mut touching.wall, &touching.body_mode, &touching.env_contact,
        crate::collision_semantics::Axis::Y, 0.0, 300.0, false, Vec2::Y,
        &mut Vec::new(), &mut Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}), &mut refusal, None);
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(!touching.ground.on_ground, "the opening is not static support");
    for _ in 0..30 {
        let (model, mut clusters) = body.parts();
        let result = step_motion(model, &mut clusters, MotionStepContext {
            kernels: None,
            admission: Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}), world: &world,
            input: InputState::default(), frame: crate::MotionFrame::from_direction(Vec2::Y, 900.0),
            facing_intent: 0.0, dt: 1.0 / 60.0, contact: BodyContactField::NONE,
            pose_owned_externally: false, recovery_commitment_outstanding: false,
        });
        assert!(result.events.motion_refusal.is_none(), "{:?}", result.events.motion_refusal);
        if body.kinematics.pos.y >= 300.0 { return; }
    }
    panic!("the line host stopped admitted material: {:?}", body.kinematics);
}

/// Jon, 2026-11-11: "If you have the ability to climb walls, you should be
/// able to climb a wall if you stand next to it and press up, currently you
/// must jump onto the wall first." A body standing on the floor against the
/// left wall, facing it, holds up: it climbs, and keeps climbing with up
/// alone once off the floor. Facing away, or without `wall_climb`, it stays
/// on the floor.
#[test]
fn a_climber_standing_at_a_wall_climbs_it_with_up_held() {
    let world = test_world();
    let rise = |abilities: AbilitySet, facing: f32| {
        let mut scratch = scratch_with(abilities, world.spawn);
        let half = scratch.kinematics.size() * 0.5;
        scratch.kinematics.pos = Vec2::new(36.0 + half.x, world.size.y - 48.0 - half.y);
        scratch.kinematics.vel = Vec2::ZERO;
        scratch.kinematics.facing = facing;
        scratch.ground.on_ground = true;
        for _ in 0..4 {
            step_scratch(&world, &mut scratch, InputState::default());
        }
        assert!(scratch.ground.on_ground, "premise: the body stands on the floor");
        scratch.kinematics.facing = facing;
        let start = scratch.kinematics.pos.y;
        let up = InputState { axes: crate::LocalAxes::new(0.0, -1.0), ..InputState::default() };
        let mut climbed_off_the_floor = false;
        for _ in 0..30 {
            step_scratch(&world, &mut scratch, up);
            climbed_off_the_floor |= !scratch.ground.on_ground && scratch.axis().wall_hold == crate::WallHold::Climbing;
        }
        (start - scratch.kinematics.pos.y, climbed_off_the_floor)
    };
    let (risen, climbing) = rise(AbilitySet::sandbox_all(), -1.0);
    assert!(risen > 40.0 && climbing, "standing at the wall with up held, the body rose {risen:.1} px (climbing: {climbing})");
    let (risen, _) = rise(AbilitySet::sandbox_all(), 1.0);
    assert!(risen.abs() < 1.0, "facing away from the wall, up climbed it ({risen:.1} px)");
    let mut no_climb = AbilitySet::sandbox_all();
    no_climb.wall_climb = false;
    let (risen, _) = rise(no_climb, -1.0);
    assert!(risen.abs() < 1.0, "a body without `wall_climb` climbed ({risen:.1} px)");
}

/// Portals (docs/systems/portals.md): a body that does not move along an
/// axis still meets a solid that sweeps across it in that tick. The wall
/// starts left of the body and ends right of it, so at the endpoint nothing
/// overlaps and repair alone saw nothing; the body was left behind.
#[test]
fn a_still_body_is_met_by_a_wall_that_sweeps_across_it_in_one_tick() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    for _ in 0..30 { step_scratch(&world, &mut scratch, InputState::default()); }
    assert!(scratch.ground.on_ground, "settled on the floor");
    let body = scratch.kinematics.aabb();
    let travel = (body.max.x - body.min.x) + 24.0;
    let mut swept = world.clone();
    let end_min_x = body.max.x + 4.0;
    let mut wall = Block::solid("sweeping wall", Vec2::new(end_min_x, body.min.y - 20.0), Vec2::new(8.0, (body.max.y - body.min.y) + 10.0));
    wall.velocity = Vec2::new(travel, 0.0);
    assert!(wall.aabb.min.x - travel + (wall.aabb.max.x - wall.aabb.min.x) < body.min.x, "the wall starts left of the body");
    swept.blocks.push(wall.clone());
    step_scratch(&swept, &mut scratch, InputState::default());
    let after = scratch.kinematics.aabb();
    assert!(after.min.x >= wall.aabb.max.x - 0.5,
        "the wall carries the body to its far side: body {:?}, wall {:?}", after, wall.aabb);
}

/// Portals (docs/systems/portals.md), through the whole kernel step: a body
/// hangs half through a floor mouth with no gravity, and the exit drifts
/// sideways toward a still wall beside the half that is through. The drift
/// carries that half into the wall, so the wall pushes it back: the half
/// through the exit stops at the wall face instead of sinking in.
#[test]
fn a_drifting_exit_holds_the_material_through_it_at_a_still_wall() {
    use crate::frame::{ApertureStep, PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    const DRIFT: f32 = 3.0;
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(100.0, 300.0), -Vec2::Y), half_length: 40.0 };
    let exit_at = |tick: u32| PortalAperture {
        frame: PortalFrame::fixed(Vec2::new(600.0 + DRIFT * tick as f32, 100.0), Vec2::Y), half_length: 40.0 };
    let links_at = |tick: u32| {
        let exit = exit_at(tick);
        let step = ApertureStep::ending_at(exit.frame, Vec2::new(DRIFT, 0.0), 0.0);
        let mut there = PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection);
        there.exit_step = step;
        let mut back = PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection);
        back.enter_step = step;
        [there, back]
    };
    let wall = Block::solid("wall beside the exit", Vec2::new(625.0, 104.0), Vec2::new(75.0, 196.0));
    // The far edge of the half through the mouth, on the exit side, after each tick.
    let run = |with_wall: bool| -> Vec<f32> {
        let mut world = World::new("drifting exit", Vec2::splat(2000.0), Vec2::ZERO, vec![]);
        world.chains.push(crate::SurfaceChain::open("floor", vec![Vec2::new(0.0, 300.0), Vec2::new(400.0, 300.0)]));
        if with_wall { world.blocks.push(wall.clone()); }
        let mut body = scratch_with(AbilitySet::default(), Vec2::new(100.0, 300.0));
        body.kinematics.canonical_size = Vec2::splat(32.0);
        body.kinematics.vel = Vec2::ZERO;
        (1..=12).map(|tick| {
            let links = links_at(tick);
            let (model, mut clusters) = body.parts();
            let result = step_motion(model, &mut clusters, MotionStepContext {
                kernels: None,
                admission: Some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}), world: &world,
                input: InputState::default(), frame: crate::MotionFrame::from_direction(Vec2::Y, 0.0),
                facing_intent: 0.0, dt: 1.0 / 60.0, contact: BodyContactField::NONE,
                pose_owned_externally: false, recovery_commitment_outstanding: false,
            });
            assert!(result.events.motion_refusal.is_none(), "{:?}", result.events.motion_refusal);
            let map = links[0].snapshot_at(1.0).unwrap().map().unwrap();
            let aabb = body.kinematics.aabb();
            assert!(aabb.min.y < 300.0 && aabb.max.y > 300.0, "the body still straddles the mouth: {aabb:?}");
            [Vec2::new(aabb.min.x, 300.0), Vec2::new(aabb.max.x, 300.0), Vec2::new(aabb.min.x, aabb.max.y), Vec2::new(aabb.max.x, aabb.max.y)]
                .into_iter().map(|p| map.point(p).unwrap().x).fold(f32::MIN, f32::max)
        }).collect()
    };
    let free = run(false);
    assert!(*free.last().unwrap() > wall.aabb.min.x + 20.0, "control: the drift carries the far half along: {free:?}");
    let held = run(true);
    assert!(held.iter().all(|right| *right <= wall.aabb.min.x + 0.01), "the far half sank into the wall: {held:?}");
    assert!((held.last().unwrap() - wall.aabb.min.x).abs() < 0.01, "the far half rests at the wall face: {held:?}");
}

/// Crushing (docs/systems/collision-geometry-and-secondary-physics.md): a conflict names its
/// driver by relative motion. The same 32 px gap round a 48 px body: still,
/// it is a pinch with no driver (the body was put where it does not fit);
/// with the platform rising into the body, the platform drives and the
/// ceiling is what it pushes against, by the platform's own step. Velocity
/// alone does not choose: a ceiling descending faster than the platform
/// rises drives instead.
#[test]
fn a_pinch_names_the_claimant_that_closes_on_the_body() {
    use crate::collision_semantics::{ConflictSide, ContactSource};
    let ceiling = |step: f32| {
        let mut block = Block::solid("ceiling", Vec2::new(0.0, 200.0), Vec2::new(1600.0, 40.0));
        block.velocity = Vec2::new(0.0, step);
        block
    };
    let platform = |step: f32| {
        let mut block = Block::solid("rising platform", Vec2::new(300.0, 272.0), Vec2::new(200.0, 40.0));
        block.velocity = Vec2::new(0.0, step);
        block
    };
    let start = Vec2::new(400.0, 256.0);
    let conflict = |blocks: Vec<Block>| {
        let world = World::new("pinch", Vec2::new(1600.0, 900.0), start, blocks);
        let mut scratch = scratch_with(AbilitySet::sandbox_all(), start);
        scratch.kinematics.pos = start;
        scratch.kinematics.vel = Vec2::ZERO;
        let gravity_dir = Vec2::new(0.0, 1.0);
        let prev_feet_coord = scratch.kinematics.aabb().feet_coord(gravity_dir);
        super::super::collision::sweep_player_axis_clusters(
            &world, &mut scratch.kinematics, &mut scratch.ground, &mut scratch.wall,
            &scratch.body_mode, &scratch.env_contact, crate::collision_semantics::Axis::Y,
            0.0, prev_feet_coord, false, gravity_dir, &mut Vec::new(), &mut None, &mut None, None,
        )
        .expect("a 32px gap cannot hold a 48px body")
    };
    let named = |source: &ContactSource, name: &str, world: &[Block]| match source {
        ContactSource::Block { id, .. } => world.iter().any(|block| block.id == *id && block.name == name),
        ContactSource::Chain { .. } | ContactSource::Rim { .. } => false,
    };

    let still = conflict(vec![ceiling(0.0), platform(0.0)]);
    assert_eq!(still.driver(), None, "nothing closes: {still:?}");
    assert!(still.obstruction().driver.is_none());

    let blocks = vec![ceiling(0.0), platform(-4.0)];
    let rising = conflict(blocks.clone());
    // The platform pushes the body up (toward -y): it is the max side.
    assert_eq!(rising.driver(), Some(ConflictSide::Max), "{rising:?}");
    let obstruction = rising.obstruction();
    let (driver, closed) = obstruction.driver.clone().expect("a driver");
    assert!(named(&driver, "rising platform", &blocks), "{obstruction:?}");
    assert!(named(&obstruction.other, "ceiling", &blocks), "{obstruction:?}");
    assert!((closed - 4.0).abs() < 1.0e-3, "it closed by its own step: {closed}");
    assert!((obstruction.overconstraint - rising.overconstraint()).abs() < 1.0e-6);

    let blocks = vec![ceiling(6.0), platform(-4.0)];
    let both = conflict(blocks.clone());
    assert_eq!(both.driver(), Some(ConflictSide::Min), "the faster closer drives: {both:?}");
    assert!(named(&both.obstruction().driver.expect("a driver").0, "ceiling", &blocks));
}

/// Portals (docs/systems/portals.md): a contact met through a portal
/// keeps the chart it was met in. A body sinks into a floor mouth whose exit
/// is a quarter turn away on a wall. Under the exit is a block sliding along
/// its own face. The body stands on it through the pair. The response is
/// solved in the body's root chart, so the root normal faces up. The surface
/// itself faces back toward the exit, and its motion is the block's own.
/// Control: the same body on the room floor, met in its own chart, carries
/// no `met`.
#[test]
fn a_support_met_through_a_turned_pair_keeps_the_exit_charts_facts() {
    use crate::collision_semantics::ContactKind;
    use crate::frame::{PortalAperture, PortalFrame,
        thread::{MotionAdmission, PieceBudget, PortalLink}};
    let entry = PortalAperture { frame: PortalFrame::fixed(Vec2::new(100.0, 300.0), -Vec2::Y), half_length: 40.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(Vec2::new(600.0, 100.0), Vec2::X), half_length: 40.0 };
    let links = [PortalLink::new(entry, exit, 0, crate::frame::MapConvention::Reflection), PortalLink::new(exit, entry, 1, crate::frame::MapConvention::Reflection)];
    const SLIDE: Vec2 = Vec2::new(0.0, 2.0);
    let mut block = Block::solid("sliding block beyond the exit", Vec2::new(608.0, 40.0), Vec2::new(80.0, 120.0));
    block.velocity = SLIDE;
    let mut world = World::new("turned pair", Vec2::splat(2000.0), Vec2::ZERO, vec![]);
    world.chains.push(crate::SurfaceChain::open("floor", vec![Vec2::new(0.0, 300.0), Vec2::new(400.0, 300.0)]));
    world.blocks.push(block);
    let supports = |admitted: bool| {
        // 4 px into the mouth, still 0.5 px a tick downward.
        let mut body = scratch_with(AbilitySet::default(), Vec2::new(100.0, 300.0 - 12.0));
        body.kinematics.canonical_size = Vec2::splat(32.0);
        body.kinematics.vel = Vec2::new(0.0, 30.0);
        let mut found = Vec::new();
        for _ in 0..12 {
            let (model, mut clusters) = body.parts();
            let result = step_motion(model, &mut clusters, MotionStepContext {
                kernels: None,
                admission: admitted.then_some(MotionAdmission { span: Default::default(), links: &links, first: Some(0), budget: PieceBudget::COMPOSED}), world: &world,
                input: InputState::default(), frame: crate::MotionFrame::from_direction(Vec2::Y, 0.0),
                facing_intent: 0.0, dt: 1.0 / 60.0, contact: BodyContactField::NONE,
                pose_owned_externally: false, recovery_commitment_outstanding: false,
            });
            assert!(result.events.motion_refusal.is_none(), "{:?}", result.events.motion_refusal);
            found.extend(result.events.contacts.iter().filter(|c| c.kind == ContactKind::Support).cloned());
        }
        found
    };
    let through = supports(true);
    let met = through.iter().find_map(|c| c.met.map(|met| (c.clone(), met)));
    let Some((contact, met)) = met else { panic!("no support met through the pair: {through:?}") };
    assert!(contact.normal.dot(-Vec2::Y) > 0.99, "the root normal faces up, toward the body: {contact:?}");
    assert!(met.normal.dot(-Vec2::X) > 0.99, "the surface faces back toward the exit: {met:?}");
    assert!((met.point.x - 608.0).abs() < 0.5 && (met.point.y - 100.0).abs() < 20.0, "the point is on the block face: {met:?}");
    assert!((met.surface_velocity - SLIDE).length() < 1e-3, "the surface moves as the block does: {met:?}");
    assert_eq!((met.link, met.hops), (0, 1), "met through the entry link alone: {met:?}");
    assert_eq!(contact.physical(), (met.point, met.normal));
    let own = supports(false);
    assert!(!own.is_empty() && own.iter().all(|c| c.met.is_none()), "control: the floor is met in the body's own chart: {own:?}");
}

#[test]
fn a_landing_roundoff_does_not_block_the_walk_under_a_ceiling() {
    // The High Pass drop starts under a roof. At the second height,
    // the body center and head have different float spacing.
    for roof in [432.0, 496.0] {
        for height in [32.0, 48.0, 48.0_f32.next_up(), 48.02, 64.0] {
            let spawn = Vec2::new(1560.0, roof - 32.0);
            let world = World::new("gallery", Vec2::new(2048.0, 640.0), spawn, vec![
                Block::solid("roof", Vec2::new(1408.0, roof - 48.0), Vec2::new(80.0, 48.0)),
                Block::one_way("shelf", Vec2::new(1360.0, roof + 48.0), Vec2::new(240.0, 16.0)),
            ]);
            let mut body = scratch_with(AbilitySet::sandbox_all(), spawn);
            let size = Vec2::new(30.0, height);
            body.kinematics.canonical_size = size;
            body.base_size.base_size = size;
            for _ in 0..30 {
                step_scratch(&world, &mut body, InputState::default());
            }
            for _ in 0..30 {
                step_scratch(&world, &mut body, InputState {
                    axes: crate::LocalAxes::new(-1.0, 0.0),
                    ..Default::default()
                });
            }
            assert!(body.ground.on_ground);
            if height <= 48.0_f32.next_up() {
                assert!(body.kinematics.pos.x < 1488.0, "height {height} at roof {roof}");
            } else {
                assert!(body.kinematics.aabb().min.x >= 1488.0, "height {height} at roof {roof}");
            }
        }
    }
}

#[test]
fn held_down_and_jump_drop_on_either_side_of_one_way_contact() {
    let mut world = test_world();
    let top = 600.0;
    world.blocks.push(Block::one_way("shelf", Vec2::new(360.0, top), Vec2::new(180.0, 12.0)));
    let down = InputState { axes: crate::LocalAxes::new(0.0, 1.0), ..Default::default() };
    let mut press = down;
    press.movement.set_pressed(crate::MovementAction::Jump, true);
    for delay in [5, 1, 0] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), world.spawn);
        let rest = top - body.kinematics.size().y * 0.5;
        body.kinematics.pos = Vec2::new(450.0, rest - 12.0);
        body.kinematics.vel = Vec2::new(0.0, 240.0);
        body.ground.on_ground = false;
        body.jump.air_jumps_available = 1;
        for _ in 0..2 + delay {
            step_scratch(&world, &mut body, down);
        }
        assert_eq!(body.ground.on_ground, delay > 0);
        step_scratch(&world, &mut body, press);
        for _ in 0..10 {
            step_scratch(&world, &mut body, down);
        }
        assert!(body.kinematics.pos.y > rest + 1.0, "delay {delay}, y {}", body.kinematics.pos.y);
    }
}

#[test]
fn down_jump_keeps_the_air_jump_away_from_a_one_way_landing() {
    let mut world = test_world();
    world.blocks.push(Block::solid("floor", Vec2::new(360.0, 600.0), Vec2::new(180.0, 12.0)));
    world.blocks.push(Block::one_way("lower shelf", Vec2::new(360.0, 620.0), Vec2::new(180.0, 12.0)));
    let mut press = InputState { axes: crate::LocalAxes::new(0.0, 1.0), ..Default::default() };
    press.movement.set_pressed(crate::MovementAction::Jump, true);
    for x in [300.0, 450.0] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), world.spawn);
        body.kinematics.pos = Vec2::new(x, 598.0 - body.kinematics.size().y * 0.5);
        body.kinematics.vel = Vec2::new(0.0, 240.0);
        body.ground.on_ground = false;
        body.jump.air_jumps_available = 1;
        step_scratch(&world, &mut body, press);
        assert!(body.kinematics.vel.y < 0.0);
        assert_eq!(body.jump.air_jumps_available, 0);
    }
}
