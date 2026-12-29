//! Glide cap, fast-fall double-tap signal, fly mode toggle, pogo orb
//! AABB feedback — anything air-borne that isn't a blink.

use super::super::*;
use super::{step_scratch, test_world};
use crate::body_clusters::BodyClusterScratch;
#[allow(unused_imports)]
use crate::test_support::*;
use crate::{AbilitySet, Vec2};

fn scratch_with(abilities: AbilitySet, spawn: Vec2) -> BodyClusterScratch {
    BodyClusterScratch::new_with_abilities(spawn, abilities)
}

#[test]
fn flipped_gravity_makes_the_player_fall_up_and_stand_on_the_ceiling() {
    use crate::world::{Block, World};
    let w = 800.0;
    let h = 600.0;
    let world = World {
        name: "gravity flip world".to_string(),
        size: Vec2::new(w, h),
        spawn: Vec2::new(400.0, 300.0),
        blocks: (vec![
            Block::solid("ceiling", Vec2::new(0.0, 0.0), Vec2::new(w, 40.0)),
            Block::solid("floor", Vec2::new(0.0, h - 40.0), Vec2::new(w, 40.0)),
        ]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(400.0, 300.0));
    scratch.ground.on_ground = false;
    let mut tuning = TEST_TUNING;
    tuning.gravity_dir = Vec2::new(0.0, -1.0); // up — drives the integrator
    tuning.gravity_sign = -1.0; // legacy mirror, still read by the sweeps (pre-P4)

    // Let it fall UP for a while.
    for _ in 0..240 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        scratch.kinematics.pos.y < 300.0,
        "flipped gravity should pull the player UP, got y={}",
        scratch.kinematics.pos.y
    );
    assert!(
        scratch.ground.on_ground,
        "the player should land on (stand under) the ceiling with flipped gravity"
    );
}

#[test]
fn sideways_gravity_pulls_the_player_along_x() {
    // Vector-gravity foundation (wall-walking P2/P3): with gravity pointing RIGHT
    // the player accelerates +x and barely moves in y -- the same integrator that
    // handles down/up now handles sideways. (Standing ON the wall needs the P4
    // ground-sweep generalization; this pins the acceleration model.)
    use crate::world::{Block, World};
    let world = World {
        name: "sideways gravity".to_string(),
        size: Vec2::new(2000.0, 600.0),
        spawn: Vec2::new(200.0, 300.0),
        blocks: (vec![Block::solid(
            "right wall",
            Vec2::new(1900.0, 0.0),
            Vec2::new(100.0, 600.0),
        )]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 300.0));
    scratch.ground.on_ground = false;
    let mut tuning = TEST_TUNING;
    tuning.gravity_dir = Vec2::new(1.0, 0.0); // gravity points RIGHT
    tuning.gravity_sign = 1.0;
    let y0 = scratch.kinematics.pos.y;
    for _ in 0..30 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        scratch.kinematics.vel.x > 100.0,
        "rightward gravity should build +x velocity, got {}",
        scratch.kinematics.vel.x
    );
    assert!(
        scratch.kinematics.pos.x > 220.0,
        "should have fallen right, got x={}",
        scratch.kinematics.pos.x
    );
    assert!(
        (scratch.kinematics.pos.y - y0).abs() < 5.0,
        "should barely move in y, got dy={}",
        scratch.kinematics.pos.y - y0
    );
}

#[test]
fn wall_walking_grounds_walks_and_jumps_off_a_side_wall() {
    // P4 — the flagship wall-walking slice: under RIGHTWARD gravity the player
    // falls onto the right wall, is grounded ON it, walks ALONG it (axis_x -> the
    // vertical move axis), and jumps OFF it (-x, opposite gravity).
    use crate::world::{Block, World};
    let world = World {
        name: "wall walk".to_string(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(400.0, 300.0),
        blocks: (vec![
            Block::solid("right wall", Vec2::new(760.0, 0.0), Vec2::new(40.0, 600.0)),
            Block::solid("floor", Vec2::new(0.0, 560.0), Vec2::new(800.0, 40.0)),
        ]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(400.0, 300.0));
    scratch.ground.on_ground = false;
    let mut tuning = TEST_TUNING;
    tuning.gravity_dir = Vec2::new(1.0, 0.0); // gravity RIGHT
    tuning.gravity_sign = 1.0;

    for _ in 0..120 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        scratch.kinematics.pos.x > 700.0,
        "should fall onto the right wall, got x={}",
        scratch.kinematics.pos.x
    );
    assert!(scratch.ground.on_ground, "should be grounded ON the wall");

    // Walk along the wall: axis_x drives the vertical move axis.
    let y0 = scratch.kinematics.pos.y;
    for _ in 0..30 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState {
                axes: crate::LocalAxes::new(1.0, 0.0),
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        (scratch.kinematics.pos.y - y0).abs() > 20.0,
        "axis_x should walk the player ALONG the wall (in Y), dy={}",
        scratch.kinematics.pos.y - y0
    );
    assert!(
        scratch.kinematics.pos.x > 700.0,
        "still pinned to the wall, x={}",
        scratch.kinematics.pos.x
    );

    // Jump OFF the wall: launches in -x (opposite gravity).
    let x0 = scratch.kinematics.pos.x;
    update_player_with_tuning_scratch(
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
            ..Default::default()
        },
        1.0 / 60.0,
        tuning,
    );
    for _ in 0..8 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState {
                movement: crate::ActionEdges::EMPTY.with(
                    crate::MovementAction::Jump,
                    crate::Edge {
                        pressed: false,
                        held: true,
                        released: false,
                    },
                ),
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
    }
    assert!(
        scratch.kinematics.pos.x < x0 - 5.0,
        "jump should push OFF the wall (-x), x {} -> {}",
        x0,
        scratch.kinematics.pos.x
    );
}

#[test]
fn one_way_platform_works_under_flipped_gravity() {
    // #55: under UP gravity the player falls up and lands on the one-way's BOTTOM
    // face (solid from the side you fall from, passable from the other).
    use crate::world::{Block, World};
    let world = World {
        name: "flip one-way".to_string(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(400.0, 400.0),
        blocks: (vec![
            Block::solid("ceiling", Vec2::new(0.0, 0.0), Vec2::new(800.0, 40.0)),
            Block::one_way("oneway", Vec2::new(300.0, 200.0), Vec2::new(200.0, 12.0)),
        ]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(400.0, 400.0));
    scratch.ground.on_ground = false;
    let mut tuning = TEST_TUNING;
    tuning.gravity_dir = Vec2::new(0.0, -1.0); // UP
    tuning.gravity_sign = -1.0;
    for _ in 0..120 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
    }
    // Rests under the one-way's bottom face (y=212): player top ~= 212.
    let top = scratch.kinematics.pos.y - scratch.kinematics.size().y * 0.5;
    assert!(
        (top - 212.0).abs() < 6.0,
        "player should rest under the one-way's bottom (y=212), got top={top}"
    );
    assert!(
        scratch.ground.on_ground,
        "should be grounded on the one-way's bottom under up gravity"
    );
}

#[test]
fn glide_caps_fall_speed_while_jump_held() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.ground.on_ground = false;
    // Drop the player into free fall well above any contact, with
    // velocity already above the glide cap so the cap clamp is the
    // only thing that can pull it back down.
    scratch.kinematics.pos = Vec2::new(world.spawn.x, world.spawn.y - 600.0);
    scratch.kinematics.vel = Vec2::new(0.0, 800.0);

    let events = step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: false,
                    held: true,
                    released: false,
                },
            ),
            ..Default::default()
        },
    );
    let _ = events; // unused

    assert!(
        scratch.axis().gliding,
        "hold-jump while falling should engage glide"
    );
    assert!(
        scratch.kinematics.vel.y <= TEST_TUNING.glide_fall_speed + 1.0,
        "glide cap should clamp fall speed; got {}",
        scratch.kinematics.vel.y
    );
    assert!(
        scratch.kinematics.vel.y < TEST_TUNING.max_fall_speed * 0.5,
        "glide cap must be markedly below max_fall_speed; got {}",
        scratch.kinematics.vel.y
    );
}

#[test]
fn glide_disengages_when_jump_released() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.ground.on_ground = false;
    scratch.kinematics.pos = Vec2::new(world.spawn.x, world.spawn.y - 600.0);
    scratch.kinematics.vel = Vec2::new(0.0, 800.0);

    // Frame 1: held → glide engages
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: false,
                    held: true,
                    released: false,
                },
            ),
            ..Default::default()
        },
    );
    assert!(scratch.axis().gliding);

    // Frame 2: released → glide disengages, fall speed climbs back
    // toward max_fall_speed (gravity reapplied without the glide cap)
    step_scratch(&world, &mut scratch, InputState::default());
    assert!(!scratch.axis().gliding);
}

#[test]
fn glide_requires_ability_flag() {
    let world = test_world();
    let mut abilities = AbilitySet::sandbox_all();
    abilities.glide = false;
    let mut scratch = scratch_with(abilities, world.spawn);
    scratch.ground.on_ground = false;
    scratch.kinematics.pos = Vec2::new(world.spawn.x, world.spawn.y - 600.0);
    scratch.kinematics.vel = Vec2::new(0.0, 800.0);

    step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: false,
                    held: true,
                    released: false,
                },
            ),
            ..Default::default()
        },
    );
    assert!(
        !scratch.axis().gliding,
        "glide should not engage when the ability flag is off"
    );
}

/// Multi-frame glide: hold-jump for 60 frames (1 second at 60fps) — the player must keep gliding
/// the whole time, with vel.y staying near `glide_fall_speed` and the body not falling out of the
/// world.
#[test]
fn glide_sustains_across_many_frames() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.ground.on_ground = false;
    scratch.kinematics.pos = Vec2::new(world.spawn.x, world.spawn.y - 800.0);
    scratch.kinematics.vel = Vec2::new(0.0, 0.0);

    let dt = 1.0 / 60.0;
    for frame in 0..60 {
        step_scratch(
            &world,
            &mut scratch,
            InputState {
                movement: crate::ActionEdges::EMPTY.with(
                    crate::MovementAction::Jump,
                    crate::Edge {
                        pressed: false,
                        held: true,
                        released: false,
                    },
                ),
                control_dt: dt,
                ..Default::default()
            },
        );
        if scratch.ground.on_ground {
            break;
        }
        // After the first ~5 frames gravity has bumped vel.y past
        // the glide cap so the cap is actively clamping. Don't
        // assert on the very first frames where vel.y < cap.
        if frame >= 6 {
            assert!(
                scratch.axis().gliding,
                "frame {frame}: gliding flipped off (vel=({},{}) on_ground={})",
                scratch.kinematics.vel.x,
                scratch.kinematics.vel.y,
                scratch.ground.on_ground,
            );
            assert!(
                scratch.kinematics.vel.y <= TEST_TUNING.glide_fall_speed + 5.0,
                "frame {frame}: vel.y exceeded glide cap ({} > {})",
                scratch.kinematics.vel.y,
                TEST_TUNING.glide_fall_speed,
            );
        }
    }
}

#[test]
fn fast_fall_requires_double_tap_signal() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    scratch.ground.on_ground = false;
    scratch.kinematics.vel.y = 0.0;

    // Holding down is still useful for pogo / downward attack intent, but
    // should not automatically trigger fast-fall.
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(0.0, 1.0),
            ..Default::default()
        },
    );
    assert!(!scratch.axis().fast_falling);

    // The presentation layer recognizes double-tap-down and sends this
    // explicit event to the engine.
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::FastFall,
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
    assert!(scratch.axis().fast_falling);
}

#[test]
fn fly_toggle_switches_mode_and_counters_gravity() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), world.spawn);
    assert!(!scratch.flight.fly_enabled);
    let events = step_scratch(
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
    assert!(events.operations.contains(&MovementOp::FlyToggle));
    scratch.ground.on_ground = false;
    scratch.kinematics.vel = Vec2::ZERO;
    step_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(0.0, -1.0),
            ..Default::default()
        },
    );
    assert!(
        scratch.kinematics.vel.y < 0.0,
        "flying upward input should accelerate upward"
    );
}

#[test]
fn direct_velocity_flight_takes_the_commanded_velocity_verbatim() {
    // A free-mover (a boss pattern) commands an EXACT velocity each tick. With
    // `flight_direct_velocity`, the shared flight limb takes `stick × terminal`
    // verbatim in ONE step — byte-identical to a SNAP float (`step_floating_body`,
    // `accel: None`) — so a boss folds onto the ONE movement pipeline with no
    // motion change. The smoothed default only *approaches* the target, so a
    // single step falls short: this is exactly the difference the boss fold must
    // erase.
    use crate::world::World;
    let world = World {
        name: "open air".to_string(),
        size: Vec2::new(4000.0, 4000.0),
        spawn: Vec2::new(2000.0, 2000.0),
        blocks: (Vec::new()).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let terminal = 400.0;
    let mut tuning = TEST_TUNING;
    tuning.flight_terminal_speed = terminal;
    tuning.flight_hover_speed = 0.0;
    tuning.flight_hover_hz = 0.0;
    let make_flyer = || {
        let mut s = scratch_with(AbilitySet::sandbox_all(), Vec2::new(2000.0, 2000.0));
        s.ground.on_ground = false;
        s.flight.fly_enabled = true;
        s.kinematics.vel = Vec2::ZERO;
        s
    };
    let input = InputState {
        axes: crate::LocalAxes::new(0.5, -0.25),
        ..Default::default()
    };

    // Direct-velocity: exact after a single step (no ramp).
    let mut direct = make_flyer();
    let mut direct_tuning = tuning;
    direct_tuning.flight_direct_velocity = true;
    update_player_with_tuning_scratch(&world, &mut direct, input, 1.0 / 60.0, direct_tuning);
    assert!(
        (direct.kinematics.vel.x - 0.5 * terminal).abs() < 1e-3,
        "direct-velocity x should be exactly stick×terminal, got {}",
        direct.kinematics.vel.x
    );
    assert!(
        (direct.kinematics.vel.y - (-0.25) * terminal).abs() < 1e-3,
        "direct-velocity y should be exactly stick×terminal, got {}",
        direct.kinematics.vel.y
    );

    // Smoothed default: only approaches the target, so a single step falls short.
    let mut smoothed = make_flyer();
    update_player_with_tuning_scratch(&world, &mut smoothed, input, 1.0 / 60.0, tuning);
    assert!(
        smoothed.kinematics.vel.x.abs() < (0.5 * terminal) - 1.0,
        "smoothed flight should ramp toward the target, not snap: {}",
        smoothed.kinematics.vel.x
    );
}

#[test]
fn a_move_holds_flight_velocity_until_steering_resumes() {
    let world = test_world();
    let mut tuning = TEST_TUNING;
    tuning.flight_direct_velocity = true;
    let start = Vec2::new(500.0, 350.0);
    let mut body = scratch_with(AbilitySet::sandbox_all(), start);
    body.ground.on_ground = false;
    body.flight.fly_enabled = true;
    body.kinematics.vel = Vec2::new(30.0, 120.0);
    assert!(body.model.hold_velocity(0.10));

    let dt = 1.0 / 60.0;
    let input = InputState {
        axes: crate::LocalAxes::new(-0.5, -0.25),
        ..Default::default()
    };
    for _ in 0..4 {
        update_player_with_tuning_scratch(&world, &mut body, input, dt, tuning);
    }
    assert!((body.kinematics.pos - start - Vec2::new(2.0, 8.0)).length() < 1.0e-3);

    for _ in 0..4 {
        update_player_with_tuning_scratch(&world, &mut body, input, dt, tuning);
    }
    assert!(body.kinematics.vel.x < 0.0);
    assert!(body.kinematics.vel.y < 0.0);
}

#[test]
fn diagonal_free_flight_respects_the_radial_terminal_speed() {
    use crate::world::World;
    let world = World {
        name: "open air".to_string(),
        size: Vec2::new(4000.0, 4000.0),
        spawn: Vec2::new(2000.0, 2000.0),
        blocks: (Vec::new()).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let terminal = 540.0;
    let mut tuning = TEST_TUNING;
    tuning.flight_terminal_speed = terminal;
    tuning.flight_direct_velocity = true;
    tuning.flight_invariant_speed = Some(600.0);
    tuning.flight_hover_speed = 0.0;
    tuning.flight_hover_hz = 0.0;
    let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(2000.0, 2000.0));
    body.ground.on_ground = false;
    body.flight.fly_enabled = true;
    update_player_with_tuning_scratch(
        &world,
        &mut body,
        InputState {
            axes: crate::LocalAxes::new(1.0, 1.0),
            ..Default::default()
        },
        1.0 / 60.0,
        tuning,
    );
    assert!((body.kinematics.vel.length() - terminal).abs() < 1.0e-3);
}

#[test]
fn an_invariant_speed_bounds_every_flight_policy_not_just_the_relativistic_one() {
    // `flight_invariant_speed` documents a POSTCONDITION on the flight limb's
    // output, so it must survive whichever control policy produced the request.
    // The reachable break is an authored default, not exotic tuning:
    // `AxisTuningSpec` defaults `flight_terminal_speed` to `FLIGHT_TERMINAL_SPEED`
    // (760) and exposes `flight_direct_velocity` + `flight_invariant_speed` as two
    // adjacent knobs, so a catalog row that writes only those two fields commands
    // 760 px/s against a c of 600.
    use crate::world::World;
    let world = World {
        name: "superluminal temptation".to_string(),
        size: Vec2::new(8000.0, 8000.0),
        spawn: Vec2::new(4000.0, 4000.0),
        blocks: (Vec::new()).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let invariant_speed = 600.0;
    let mut tuning = TEST_TUNING;
    tuning.flight_terminal_speed = crate::movement::FLIGHT_TERMINAL_SPEED;
    tuning.flight_direct_velocity = true;
    tuning.flight_invariant_speed = Some(invariant_speed);
    tuning.flight_hover_speed = 0.0;
    tuning.flight_hover_hz = 0.0;
    assert!(
        tuning.flight_terminal_speed > invariant_speed,
        "the probe is only meaningful with an authored terminal above c"
    );

    // Both clamps: a single axis exercises the per-axis clamp, a full diagonal the
    // radial one.
    for axes in [
        crate::LocalAxes::new(1.0, 0.0),
        crate::LocalAxes::new(1.0, 1.0),
    ] {
        let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(4000.0, 4000.0));
        body.ground.on_ground = false;
        body.flight.fly_enabled = true;
        update_player_with_tuning_scratch(
            &world,
            &mut body,
            InputState {
                axes,
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
        let speed = body.kinematics.vel.length();
        assert!(
            speed < invariant_speed,
            "direct-velocity flight reached {speed} against an invariant speed of \
             {invariant_speed} (stick {axes:?})"
        );
    }
}

#[test]
fn proper_velocity_free_flight_approaches_the_terminal_without_reaching_c() {
    use crate::world::World;
    let world = World {
        name: "relativistic open air".to_string(),
        size: Vec2::new(8000.0, 8000.0),
        spawn: Vec2::new(4000.0, 4000.0),
        blocks: (Vec::new()).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let invariant_speed = 600.0;
    let terminal = 590.0;
    let mut tuning = TEST_TUNING;
    tuning.flight_accel = 1_200.0;
    tuning.flight_drag = 0.0;
    tuning.flight_terminal_speed = terminal;
    tuning.flight_direct_velocity = false;
    tuning.flight_invariant_speed = Some(invariant_speed);
    tuning.flight_hover_speed = 0.0;
    tuning.flight_hover_hz = 0.0;
    let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(4000.0, 4000.0));
    body.ground.on_ground = false;
    body.flight.fly_enabled = true;

    for _ in 0..360 {
        update_player_with_tuning_scratch(
            &world,
            &mut body,
            InputState {
                axes: crate::LocalAxes::new(1.0, 1.0),
                ..Default::default()
            },
            1.0 / 60.0,
            tuning,
        );
    }

    let speed = body.kinematics.vel.length();
    assert!(speed <= terminal + 1.0e-3, "speed={speed}");
    assert!(speed < invariant_speed, "speed reached c: {speed}");
    assert!(body.kinematics.vel.x > 0.0 && body.kinematics.vel.y > 0.0);
}

#[test]
fn the_player_rides_a_horizontally_moving_platform() {
    // A floor carrying a rightward per-frame velocity. The player standing on it is
    // carried right by the platform — EMERGENT in the movement sweep, which is the
    // sweep EVERY body runs, not a player-specific ride path. This is also why an
    // enemy and the brain-driven clone ride: they run this exact movement core.
    //
    // SR2 (SCALE-FEEL): the platform's motion is the world's, so a rider at
    // half or twice the size rides the same +3 px a frame. Only the rider
    // scales; the platform does not become `s` times faster under it.
    use crate::world::{Block, World};
    let mut platform = Block::solid("platform", Vec2::new(0.0, 400.0), Vec2::new(400.0, 40.0));
    platform.velocity = Vec2::new(3.0, 0.0); // 3 px/frame right
    let world = World {
        name: "moving platform".to_string(),
        size: Vec2::new(800.0, 600.0),
        spawn: Vec2::new(200.0, 360.0),
        blocks: (vec![platform]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    for scale in [0.5_f32, 1.0, 2.0] {
        let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 400.0 - 30.0 * scale));
        scratch.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
        let tuning = TEST_TUNING;
        for _ in 0..30 {
            update_player_with_tuning_scratch(
                &world,
                &mut scratch,
                InputState::default(),
                1.0 / 60.0,
                tuning,
            );
        }
        assert!(
            scratch.ground.on_ground,
            "precondition: the player is resting on the platform (scale {scale})"
        );
        let x_before = scratch.kinematics.pos.x;
        let events = update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            1.0 / 60.0,
            tuning,
        );
        assert_eq!(events.ground_travel, 0.0);
        assert!(
            (scratch.kinematics.pos.x - (x_before + 3.0)).abs() < 0.05,
            "the player should ride +3px right with the platform at scale {scale}, got dx={}",
            scratch.kinematics.pos.x - x_before
        );
        // The ride is in the step's record, and not in the body's own speed: a
        // reader that asks how fast a passenger goes needs the record.
        let mut sample = crate::SweepSample::default();
        let (model, mut clusters) = scratch.parts();
        clusters.sweep = Some(&mut sample);
        crate::test_support::update_player_simulation_with_clusters(&world, model, &mut clusters, InputState::default(), 1.0 / 60.0, tuning);
        assert!((sample.curr.x - sample.prev.x - 3.0).abs() < 0.05, "the record moved {}", sample.curr.x - sample.prev.x);
        assert!(scratch.kinematics.vel.x.abs() < 1.0, "own speed {}", scratch.kinematics.vel.x);
    }
}

#[test]
fn an_airborne_fling_above_run_speed_is_preserved_while_holding_into_it() {
    // A portal exit can carry a horizontal speed far above max_run_speed (a
    // fall converted by a floor→wall pair). Airborne, holding INTO the motion
    // must not brake it back to run speed — the run cap is an equilibrium
    // input accelerates UP TO, exactly like the fall cap's `relax`. (Holding
    // AGAINST the fling still brakes at full air control, and landing restores
    // the ordinary grounded approach.)
    let world = test_world();
    // High in the open air, flung hard to the right.
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 200.0));
    scratch.ground.on_ground = false;
    let fling = TEST_TUNING.max_run_speed * 4.0;
    scratch.kinematics.vel = Vec2::new(fling, 0.0);
    let hold_right = InputState {
        axes: crate::LocalAxes::new(1.0, 0.0),
        ..InputState::default()
    };
    for _ in 0..10 {
        step_scratch(&world, &mut scratch, hold_right);
        if scratch.ground.on_ground {
            break;
        }
    }
    assert!(
        scratch.kinematics.vel.x > fling - 1.0,
        "holding into an over-cap fling must not brake it: vx={} (fling was {fling})",
        scratch.kinematics.vel.x
    );

    // Holding AGAINST the fling still brakes (air control is preserved).
    let hold_left = InputState {
        axes: crate::LocalAxes::new(-1.0, 0.0),
        ..InputState::default()
    };
    let vx_before = scratch.kinematics.vel.x;
    step_scratch(&world, &mut scratch, hold_left);
    assert!(
        scratch.kinematics.vel.x < vx_before - 1.0,
        "opposing input must still brake the fling: vx {} -> {}",
        vx_before,
        scratch.kinematics.vel.x
    );
}

/// A launched body travels the distance its launch describes. (queue F0e)
///
/// The assertion is deliberately loose — this is not a tuning lock. It says the
/// body goes somewhere *on the order of* what its launch describes, so the next
/// person may retune freely and will still hear about it if the launch starts
/// being eaten again.
#[test]
fn a_launched_body_keeps_its_launch_for_the_window_it_cannot_act() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(600.0, 300.0));
    scratch.ground.on_ground = false;

    // The smash: 420px/s sideways, rising. Written the way the damage path
    // writes it — velocity, floor, and the window the floor is owed for.
    const LAUNCH: f32 = 420.0;
    const HITSTUN_S: f32 = 0.24; // `FeelTuning::enemy_hitstun_time`
    scratch.kinematics.vel = Vec2::new(LAUNCH, -260.0);
    scratch.flight.carried_run = LAUNCH;
    scratch.flight.carried_hold = HITSTUN_S;

    let start = scratch.kinematics.pos.x;
    let frames = (HITSTUN_S * 60.0).round() as usize;
    for _ in 0..frames {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    let travelled = scratch.kinematics.pos.x - start;
    let described = LAUNCH * HITSTUN_S;

    assert!(
        travelled > described * 0.5,
        "a body launched at {LAUNCH}px/s travelled {travelled:.1}px in {frames} \
         frames, against the {described:.1}px its launch describes — the stop \
         assist is eating the launch again and a smash reads as a shove"
    );
}

/// And it gives the launch back the moment it can act.
///
/// The other half, and the reason the first attempt at this was reverted: with
/// no bound, one hit made a body coast at its launch speed for the rest of its
/// airtime. `carried_decay` is `0.0` on this profile — the floor never bleeds —
/// so "expire into the ordinary decay" would have been no expiry at all.
///
/// After the window, hands-off flight must decay like any other drift. That is
/// the tight stop-on-release feel the carried-momentum channel was carefully
/// built NOT to break for ordinary locomotion, and being hit must not opt a body
/// out of it permanently.
#[test]
fn the_carried_launch_is_surrendered_when_the_window_ends() {
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(400.0, 200.0));
    scratch.ground.on_ground = false;

    const LAUNCH: f32 = 420.0;
    const HITSTUN_S: f32 = 0.24;
    scratch.kinematics.vel = Vec2::new(LAUNCH, -400.0);
    scratch.flight.carried_run = LAUNCH;
    scratch.flight.carried_hold = HITSTUN_S;

    // Past the window.
    for _ in 0..((HITSTUN_S * 60.0).round() as usize + 1) {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert_eq!(
        scratch.flight.carried_run, 0.0,
        "the floor outlived the window it was owed for, so this body coasts at \
         its launch speed until something else eats it"
    );

    let before = scratch.kinematics.vel.x;
    for _ in 0..10 {
        step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(
        scratch.kinematics.vel.x < before - 1.0,
        "hands-off flight is not decaying after the launch window ended \
         ({before} -> {}), so being hit once opted this body out of the tight \
         stop-on-release feel for good",
        scratch.kinematics.vel.x
    );
}

#[test]
fn carried_momentum_conserves_flings_while_ordinary_drift_stays_tight() {
    // The middle ground: the CONTROLLER is tight (hands-off drift stops fast)
    // but momentum the WORLD imparted (a portal fling -> `carried_run`) is a
    // floor the stop assist never bleeds below — conserved until input, a
    // wall, or landing consumes it.
    let world = test_world();
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 200.0));
    scratch.ground.on_ground = false;
    let fling = TEST_TUNING.max_run_speed * 4.0;
    scratch.kinematics.vel = Vec2::new(fling, 0.0);
    scratch.flight.carried_run = fling; // what the portal adapter sets on transfer
    for _ in 0..10 {
        step_scratch(&world, &mut scratch, InputState::default());
        if scratch.ground.on_ground {
            break;
        }
    }
    assert!(
        scratch.kinematics.vel.x > fling - 1.0,
        "carried momentum is conserved hands-off: vx={} (fling was {fling})",
        scratch.kinematics.vel.x
    );

    // Opposing input brakes at full air control AND eats the carried floor:
    // after braking, releasing the stick does not restore the old speed.
    let hold_left = InputState {
        axes: crate::LocalAxes::new(-1.0, 0.0),
        ..InputState::default()
    };
    for _ in 0..30 {
        step_scratch(&world, &mut scratch, hold_left);
    }
    let braked = scratch.kinematics.vel.x;
    assert!(
        braked < fling * 0.5,
        "opposing input brakes a carried fling: vx={braked}"
    );
    assert!(
        scratch.flight.carried_run <= braked.max(0.0) + 1e-3,
        "the carried floor shrinks with the braked velocity: carried={}, vx={braked}",
        scratch.flight.carried_run
    );

    // WITHOUT carried momentum, hands-off drift stops tight — at any speed.
    // (An un-carried over-cap speed is a controller artifact, not a fling.)
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 200.0));
    scratch.ground.on_ground = false;
    scratch.kinematics.vel = Vec2::new(TEST_TUNING.max_run_speed * 0.8, 0.0);
    scratch.flight.carried_run = 0.0;
    let drift = scratch.kinematics.vel.x;
    step_scratch(&world, &mut scratch, InputState::default());
    assert!(
        scratch.kinematics.vel.x < drift - 1.0,
        "hands-off drift decays via the tight stop assist: vx {} -> {}",
        drift,
        scratch.kinematics.vel.x
    );
}

/// A world of one block that moves `step` each tick, and a body that rests on it.
fn rider_on_a_moving_block(kind_one_way: bool) -> (crate::world::World, crate::body_clusters::BodyClusterScratch) {
    use crate::world::{Block, World};
    let (min, size) = (Vec2::new(0.0, 400.0), Vec2::new(400.0, 16.0));
    let platform = if kind_one_way {
        Block::one_way("platform", min, size)
    } else {
        Block::solid("platform", min, size)
    };
    let world = World {
        name: "moving platform".to_string(),
        size: Vec2::new(800.0, 2000.0),
        spawn: Vec2::new(200.0, 360.0),
        blocks: (vec![platform]).into(),
        climbable_regions: Vec::new(),
        chains: (Vec::new()).into(),
        edges: Default::default(),
        one_way_yields: true,
        water_regions: Vec::new(),
    };
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(200.0, 360.0));
    for _ in 0..30 {
        update_player_with_tuning_scratch(&world, &mut scratch, InputState::default(), 1.0 / 60.0, TEST_TUNING);
    }
    assert!(scratch.ground.on_ground, "precondition: the body rests on the platform");
    (world, scratch)
}

/// Move `block` by `step` and state the move as its velocity, as a platform
/// does (`Block::velocity` is the move of one tick).
fn move_block(block: &mut crate::world::Block, step: Vec2) {
    let size = block.aabb.max - block.aabb.min;
    block.aabb = crate::geometry::aabb_from_min_size(block.aabb.min + step, size);
    block.velocity = step;
}

/// Move the block by `step`, as a platform does before the bodies step, and
/// step the body. Returns whether the body landed this tick.
fn ride_one_tick(world: &mut crate::world::World, scratch: &mut crate::body_clusters::BodyClusterScratch, step: Vec2) -> bool {
    move_block(&mut world.blocks[0], step);
    let events = update_player_with_tuning_scratch(world, scratch, InputState::default(), 1.0 / 60.0, TEST_TUNING);
    matches!(events.ground_contact, crate::movement::GroundContactTransition::Landed { .. })
}

/// Jon, 2026-10-11: "There is a also a bug with falling platforms where you
/// are constantly falling onto them and doing a landing visualization." A
/// lift of Mary-O goes down at 60 px a second: 1 px a tick, and a body at
/// rest moves 0.6 px a tick toward its support. Each kind of platform, and a
/// faster one.
#[test]
fn a_body_on_a_platform_that_goes_down_stays_on_it_and_does_not_land_again() {
    for (one_way, speed) in [(true, 1.0), (false, 1.0), (true, 3.0)] {
        let (mut world, mut scratch) = rider_on_a_moving_block(one_way);
        let (mut landings, mut grounded) = (0usize, 0usize);
        for _ in 0..120 {
            if ride_one_tick(&mut world, &mut scratch, Vec2::new(0.0, speed)) {
                landings += 1;
            }
            if scratch.ground.on_ground {
                grounded += 1;
            }
            let feet = scratch.kinematics.pos.y + scratch.kinematics.size().y * 0.5;
            assert!(
                (feet - world.blocks[0].aabb.min.y).abs() < 0.05,
                "the feet of the rider are {} px from the platform (one_way {one_way}, {speed} px a tick)",
                feet - world.blocks[0].aabb.min.y
            );
        }
        assert_eq!(grounded, 120, "the rider was in the air for a tick (one_way {one_way}, {speed} px a tick)");
        assert_eq!(landings, 0, "the rider landed {landings} times in 120 ticks (one_way {one_way}, {speed} px a tick)");
    }
}

/// The other half: a body that jumps from a platform that goes down leaves
/// it, and a body on a platform that goes up is as it was.
#[test]
fn a_jump_leaves_a_platform_that_goes_down_and_a_platform_that_goes_up_is_as_it_was() {
    let (mut world, mut scratch) = rider_on_a_moving_block(true);
    let step = Vec2::new(0.0, 1.0);
    ride_one_tick(&mut world, &mut scratch, step);
    move_block(&mut world.blocks[0], step);
    let jump = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: true,
                released: false,
            },
        ),
        ..InputState::default()
    };
    update_player_with_tuning_scratch(&world, &mut scratch, jump, 1.0 / 60.0, TEST_TUNING);
    assert!(!scratch.ground.on_ground, "a jump did not leave the platform that goes down");
    assert!(scratch.kinematics.vel.y < 0.0, "the jump has no speed up: {}", scratch.kinematics.vel.y);

    let (mut world, mut scratch) = rider_on_a_moving_block(true);
    let mut landings = 0usize;
    for _ in 0..60 {
        if ride_one_tick(&mut world, &mut scratch, Vec2::new(0.0, -1.0)) {
            landings += 1;
        }
        assert!(scratch.ground.on_ground, "the rider left a platform that goes up");
    }
    assert_eq!(landings, 0);
}

#[test]
fn a_diagonal_course_keeps_its_angle_and_braking_distance_at_altitude() {
    use crate::effects::{EffectSource, NumericAttribute, NumericOp};
    let world = test_world();
    let fly = |width: f32| {
        let mut body = scratch_with(AbilitySet::sandbox_all(), Vec2::new(800.0, 500.0));
        body.flight.fly_enabled = true;
        body.ground.on_ground = false;
        body.effects.apply(EffectSource::named("altitude"), NumericAttribute::FlightSideDistance, NumericOp::Mul(width), 2.0);
        let mut path = Vec::new();
        for tick in 0..36 {
            let mut input = InputState::default();
            if tick < 18 {
                input.axes = crate::LocalAxes::new(0.6, -0.8);
            }
            update_player_with_tuning_scratch(&world, &mut body, input, 1.0 / 60.0, TEST_TUNING);
            path.push(body.kinematics.vel * Vec2::new(width, 1.0));
        }
        path
    };
    let flat = fly(1.0);
    assert!(flat[17].x > 0.0 && flat[17].y < 0.0);
    for (low, high) in flat.into_iter().zip(fly(12.0)) {
        assert!(low.distance(high) < 0.01, "{low:?} vs {high:?}");
    }
}
