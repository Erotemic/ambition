//! Ledge grab latch (blink-wall surface, one-way surface) and the
//! "climb finishes inside one simulation tick" invariant.

use super::super::*;
use super::test_world;
use crate::body_clusters::BodyClusterScratch;
#[allow(unused_imports)]
use crate::test_support::*;
use crate::world::{BlinkWallTier, Block};
use crate::{AbilitySet, Vec2};

fn scratch_with(abilities: AbilitySet, spawn: Vec2) -> BodyClusterScratch {
    BodyClusterScratch::new_with_abilities(spawn, abilities)
}

#[test]
fn simulation_latches_ledge_grab_on_blink_wall_surface() {
    let mut world = test_world();
    world.blocks.push(Block::blink_wall(
        "soft blink ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
        BlinkWallTier::Soft,
    ));
    let mut abilities = AbilitySet::sandbox_all();
    abilities.ledge_grab = true;
    let mut scratch = scratch_with(abilities, Vec2::new(86.0, 110.0));
    scratch.kinematics.vel = Vec2::new(120.0, 20.0);
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.on_wall = true;
    scratch.wall.wall_normal_x = -1.0;

    let events = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(1.0, 0.0),
            control_dt: 1.0 / 60.0,
            ..InputState::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );
    assert!(
        scratch.axis().ledge_grab.is_some(),
        "blink wall ledge should latch"
    );
    assert!(events.operations.contains(&MovementOp::LedgeGrab));
}

#[test]
fn simulation_latches_ledge_grab_on_one_way_surface_without_wall_collision() {
    let mut world = test_world();
    world.blocks.push(Block::one_way(
        "one-way ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 16.0),
    ));
    let mut abilities = AbilitySet::sandbox_all();
    abilities.ledge_grab = true;
    let mut scratch = scratch_with(abilities, Vec2::new(86.0, 110.0));
    scratch.ground.on_ground = false;
    scratch.kinematics.vel = Vec2::new(20.0, 40.0);

    let events = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(1.0, 0.0),
            control_dt: 1.0 / 60.0,
            ..InputState::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );
    assert!(
        scratch.axis().ledge_grab.is_some(),
        "pressing toward a one-way edge should allow a pull-up even though one-way platforms do not collide on X"
    );
    assert!(events.operations.contains(&MovementOp::LedgeGrab));
}

/// A body that hangs from the wall of `test_world`.
fn hanging() -> BodyClusterScratch {
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(87.0, 119.0));
    scratch.axis_mut().ledge_grab = Some(crate::LedgeGrabState::hanging(crate::LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(87.0, 119.0),
        climb_target: Vec2::new(118.0, 76.0),
    }));
    scratch
}

/// Put the body on the rope of a rising special.
fn catch_a_rope(scratch: &mut BodyClusterScratch) {
    let at = scratch.kinematics.pos;
    let frame = crate::MotionFrame::from_direction(crate::DEFAULT_GRAVITY_DIR, TEST_TUNING.gravity);
    assert!(crate::movement::catch_the_wire(&mut scratch.model, at, frame, 720.0, 0.55, 100.0, 0.3, 3.4, 90.0));
}

/// A rope kept through a hang pulled the body off the stage after the climb.
#[test]
fn a_ledge_and_a_blink_let_go_of_the_rope() {
    let mut world = test_world();
    world.blocks.push(Block::one_way("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 16.0)));
    let mut climber = scratch_with(AbilitySet::sandbox_all(), Vec2::new(86.0, 110.0));
    climber.ground.on_ground = false;
    catch_a_rope(&mut climber);
    let toward = InputState { axes: crate::LocalAxes::new(1.0, 0.0), control_dt: 1.0 / 60.0, ..InputState::default() };
    let caught = (0..30).any(|_| {
        update_player_simulation_with_tuning_scratch(&world, &mut climber, toward, 1.0 / 60.0, TEST_TUNING);
        climber.axis().ledge_grab.is_some()
    });
    assert!(caught, "the rope is beside the lip");
    assert!(climber.axis().wire.is_none());

    let mut blinker = scratch_with(AbilitySet::sandbox_all(), Vec2::new(87.0, 119.0));
    catch_a_rope(&mut blinker);
    let axis = blinker.axis_mut();
    (axis.blink_hold_active, axis.blink_hold_timer, axis.blink_release_pending) = (true, 1.0, true);
    axis.blink_pending_dir = Vec2::new(0.0, -1.0);
    assert_eq!(control(&mut blinker).blinks.len(), 1);
    assert!(blinker.axis().wire.is_none());
}

fn control(scratch: &mut BodyClusterScratch) -> FrameEvents {
    let input = InputState { control_dt: 1.0 / 60.0, ..InputState::default() };
    update_player_control_with_tuning_scratch(&test_world(), scratch, input, 1.0 / 60.0, TEST_TUNING)
}

#[test]
fn a_burst_pressed_in_a_hang_is_not_spent() {
    let mut scratch = hanging();
    scratch.dash.charges_available = 1;
    scratch.axis_mut().buffer_burst = 0.1;
    let mut free = scratch.clone();
    free.axis_mut().ledge_grab = None;

    control(&mut scratch);
    assert_eq!((scratch.dash.charges_available, scratch.axis().dash_timer), (1, 0.0));
    assert!(scratch.axis().ledge_grab.is_some());
    control(&mut free);
    assert!(free.dash.charges_available == 0 || free.axis().air_dodge_timer > 0.0, "control: a free body spends it");
}

#[test]
fn a_blink_out_of_a_hang_lets_go_of_the_ledge() {
    let mut scratch = hanging();
    let axis = scratch.axis_mut();
    axis.blink_hold_active = true;
    axis.blink_hold_timer = 1.0;
    axis.blink_release_pending = true;
    axis.blink_pending_dir = Vec2::new(0.0, -1.0);
    let events = control(&mut scratch);
    assert_eq!(events.blinks.len(), 1);
    assert!(scratch.axis().ledge_grab.is_none());
    assert!(scratch.ledge.release_cooldown > 0.0, "it does not catch the same lip at once");
    assert_eq!(scratch.kinematics.pos, events.blinks[0].to);
}

#[test]
fn attack_press_from_hang_starts_getup_attack_and_fires_slash() {
    let world = test_world();
    let mut abilities = AbilitySet::sandbox_all();
    abilities.ledge_grab = true;
    let mut scratch = scratch_with(abilities, Vec2::new(87.0, 119.0));
    let contact = crate::LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(87.0, 119.0),
        climb_target: Vec2::new(118.0, 76.0),
    };
    let mut state = crate::LedgeGrabState::hanging(contact);
    // Skip past the hang debounce so the input is accepted this tick.
    state.elapsed = crate::LEDGE_MIN_CLIMB_DELAY;
    scratch.axis_mut().ledge_grab = Some(state);

    let events = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState {
            attack_pressed: true,
            control_dt: 1.0 / 60.0,
            ..InputState::default()
        },
        1.0 / 60.0,
        TEST_TUNING,
    );

    assert!(
        events.operations.contains(&MovementOp::LedgeGetupAttack),
        "attack from hang should emit LedgeGetupAttack"
    );
    assert!(
        !events.operations.contains(&MovementOp::Slash),
        "the ledge attack is combat's move, not a plain melee press"
    );
    let new_state = scratch
        .axis()
        .ledge_grab
        .expect("getup-attack keeps ledge state");
    assert!(new_state.climbing, "state should be in getup transition");
    assert_eq!(new_state.getup_kind, crate::LedgeGetupKind::Attack);
    assert!(
        scratch.axis().ledge_invuln_timer > 0.0,
        "getup attack grants intangibility via the LEDGE's own timer — it borrowed \
         the dodge roll's until the two were split"
    );
}

#[test]
fn active_ledge_grab_climb_finishes_inside_simulation_tick() {
    let world = test_world();
    let mut abilities = AbilitySet::sandbox_all();
    abilities.ledge_grab = true;
    let mut scratch = scratch_with(abilities, Vec2::new(87.0, 119.0));
    let contact = crate::LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(87.0, 119.0),
        climb_target: Vec2::new(118.0, 76.0),
    };
    let mut state = crate::LedgeGrabState::hanging(contact);
    state.elapsed = crate::LEDGE_MIN_CLIMB_DELAY;
    state.climbing = true;
    state.climb_elapsed = crate::LEDGE_CLIMB_TIME;
    scratch.axis_mut().ledge_grab = Some(state);

    let events = update_player_simulation_with_tuning_scratch(
        &world,
        &mut scratch,
        InputState::default(),
        1.0 / 60.0,
        TEST_TUNING,
    );
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "completed climb clears ledge state"
    );
    assert_eq!(scratch.kinematics.pos, contact.climb_target);
    assert!(scratch.ground.on_ground);
    assert!(events.operations.contains(&MovementOp::LedgeClimbFinish));
}

/// The engine owns the hang and the climb: one step latches the grab, holding
/// up starts the climb after the hang delay, and it finishes inside the ticks.
mod hang_then_climb {
    use crate as ae;

    fn step_axis(
        world: &ae::World,
        scratch: &mut ae::BodyClusterScratch,
        model: &mut ae::MotionModel,
        input: ae::InputState,
        dt: f32,
    ) -> ae::FrameEvents {
        let frame = ae::MotionFrame::from_direction(ae::DEFAULT_GRAVITY_DIR, ae::GRAVITY);
        let mut clusters = scratch.as_mut();
        ae::step_motion(
            model,
            &mut clusters,
            ae::MotionStepContext {
                admission: None,
                world,
                input,
                frame,
                facing_intent: input.axes.x,
                dt,
                // A hypothetical probe step, not this body's real motion: nothing here
                // may be resisted by a body standing somewhere else.
                contact: ae::BodyContactField::NONE,
                pose_owned_externally: false,
                recovery_commitment_outstanding: false,
            },
        )
        .events
    }

    #[test]
    fn engine_owned_ledge_state_hangs_then_climbs() {
        let world = ae::World::new(
            "ledge_test",
            ae::Vec2::new(800.0, 600.0),
            ae::Vec2::new(80.0, 160.0),
            vec![ae::Block::solid(
                "ledge",
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(200.0, 200.0),
            )],
        );
        let mut abilities = ae::AbilitySet::sandbox_all();
        abilities.ledge_grab = true;
        let mut scratch = ae::BodyClusterScratch::new_with_abilities(world.spawn, abilities);
        scratch.kinematics.pos = ae::Vec2::new(86.0, 110.0);
        scratch.kinematics.vel = ae::Vec2::new(30.0, 20.0);
        scratch.wall.on_wall = true;
        scratch.wall.wall_normal_x = -1.0;

        let mut input = ae::InputState {
            axes: ae::LocalAxes::new(1.0, 0.0),
            control_dt: 0.016,
            ..Default::default()
        };
        let mut model = ae::MotionModel::axis_swept(ae::DEFAULT_AXIS_SWEPT_PARAMS);
        // Maneuver state (cling, ledge grab) is policy-private (ADR 0024):
        // arrange and assert through the axis variant.
        let axis_state = |model: &ae::MotionModel| match model {
            ae::MotionModel::AxisSwept(axis) => axis.state,
            other => panic!("test body is not axis-swept: {other:?}"),
        };
        if let ae::MotionModel::AxisSwept(axis) = &mut model {
            axis.state.wall_hold = crate::WallHold::Clinging;
        }
        let events = step_axis(&world, &mut scratch, &mut model, input, 0.016);
        assert!(
            axis_state(&model).ledge_grab.is_some(),
            "engine tick should latch ledge state"
        );
        assert!(events.operations.contains(&ae::MovementOp::LedgeGrab));

        input.axes.y = -1.0;
        let mut saw_start = false;
        for _ in 0..16 {
            let events = step_axis(&world, &mut scratch, &mut model, input, 0.016);
            if events.operations.contains(&ae::MovementOp::LedgeClimbStart) {
                saw_start = true;
                break;
            }
        }
        assert!(
            saw_start,
            "engine should start the climb after the hang delay"
        );
        assert!(axis_state(&model)
            .ledge_grab
            .map(|s| s.climbing)
            .unwrap_or(false));

        let mut saw_finish = false;
        for _ in 0..32 {
            let events = step_axis(&world, &mut scratch, &mut model, input, 0.016);
            if events
                .operations
                .contains(&ae::MovementOp::LedgeClimbFinish)
            {
                saw_finish = true;
                break;
            }
        }
        assert!(
            saw_finish,
            "engine should finish the climb inside simulation ticks"
        );
        assert!(axis_state(&model).ledge_grab.is_none());
        assert!(scratch.ground.on_ground);
    }
}

/// The world with one block whose top left lip is at (400, 400), and a body
/// that has just caught that lip.
fn hanging_from_a_lip(prepare: impl FnOnce(&mut BodyClusterScratch)) -> (crate::World, BodyClusterScratch) {
    let mut world = test_world();
    world.blocks.push(Block::solid("stage", Vec2::new(400.0, 400.0), Vec2::new(600.0, 200.0)));
    let mut scratch = scratch_with(AbilitySet::sandbox_all(), Vec2::new(386.0, 410.0));
    scratch.kinematics.vel = Vec2::new(20.0, 40.0);
    prepare(&mut scratch);
    let toward = InputState { axes: crate::LocalAxes::new(1.0, 0.0), ..InputState::default() };
    super::step_scratch(&world, &mut scratch, toward);
    assert!(scratch.axis().ledge_grab.is_some(), "the fixture catches the lip");
    // Past the catch's own delay, with nothing held.
    for _ in 0..20 {
        super::step_scratch(&world, &mut scratch, InputState::default());
    }
    assert!(scratch.axis().ledge_grab.is_some(), "the fixture still hangs");
    (world, scratch)
}

fn press(action: MovementAction) -> InputState {
    let mut input = InputState::default();
    input.set_movement(action, Edge { pressed: true, held: true, released: false });
    input
}

/// How high a jump from the hang goes.
fn top_of_the_ledge_jump(world: &crate::World, scratch: &mut BodyClusterScratch) -> f32 {
    super::step_scratch(world, scratch, press(MovementAction::Jump));
    assert!(scratch.axis().ledge_grab.is_none(), "the jump leaves the ledge");
    let mut held = press(MovementAction::Jump);
    held.set_movement(MovementAction::Jump, Edge { pressed: false, held: true, released: false });
    (0..60).fold(f32::INFINITY, |top, _| {
        super::step_scratch(world, scratch, held);
        top.min(scratch.kinematics.pos.y)
    })
}

/// A dash pressed in a hang is not spent, and does not play after the jump.
#[test]
fn a_hang_spends_no_dash_and_the_ledge_jump_keeps_its_height() {
    let (world, mut plain) = hanging_from_a_lip(|_| {});
    let expected = top_of_the_ledge_jump(&world, &mut plain);

    let (world, mut pressed) = hanging_from_a_lip(|_| {});
    let charges = pressed.dash.charges_available;
    assert!(charges > 0, "the fixture has a dash to spend");
    super::step_scratch(&world, &mut pressed, press(MovementAction::Burst));
    for _ in 0..20 {
        super::step_scratch(&world, &mut pressed, InputState::default());
    }
    assert_eq!(pressed.dash.charges_available, charges, "the hang spent the dash");
    assert_eq!(pressed.axis().dash_timer, 0.0);
    assert_eq!(pressed.axis().air_dodge_timer, 0.0, "the hang began an air dodge");
    let top = top_of_the_ledge_jump(&world, &mut pressed);
    assert!((top - expected).abs() < 0.5, "the jump went to {top}, not {expected}");

    // A dash that is in progress at the catch ends there.
    let (_, dashed) = hanging_from_a_lip(|scratch| scratch.axis_mut().dash_timer = 0.2);
    assert_eq!(dashed.axis().dash_timer, 0.0);
}

/// A blink from a hang leaves the ledge: the body is where the blink put it.
#[test]
fn a_blink_from_a_hang_leaves_the_ledge() {
    let (world, mut scratch) = hanging_from_a_lip(|_| {});
    let hung_at = scratch.kinematics.pos;
    let up = |mut input: InputState| {
        input.blink_quick_dir = crate::reference_frame::WorldVec2::new(0.0, -1.0);
        input
    };
    let mut blinked = super::step_scratch(&world, &mut scratch, up(press(MovementAction::Blink))).blinks;
    let mut release = InputState::default();
    release.set_movement(MovementAction::Blink, Edge { pressed: false, held: false, released: true });
    for n in 0..20 {
        if !blinked.is_empty() { break; }
        let input = if n == 0 { up(release) } else { up(InputState::default()) };
        blinked = super::step_scratch(&world, &mut scratch, input).blinks;
    }
    let blink = blinked.first().expect("the body blinks");
    assert!(blink.to.distance(hung_at) > 40.0, "the fixture blinks somewhere else: {blink:?}");
    assert!(scratch.axis().ledge_grab.is_none(), "still on the ledge");
    assert!(scratch.kinematics.pos.distance(blink.to) < 10.0, "at {}, not {}", scratch.kinematics.pos, blink.to);
}
