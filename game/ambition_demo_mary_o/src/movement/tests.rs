//! Walk/run, the latch, and the shared movement kernel's response to the throttle.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use super::*;
use ambition_platformer2d::item::WornEquipment;
use ambition_platformer2d::sim::ControlFrame;

use crate::powerups::{cinder_beacon, star_wand};

fn body(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((
            // A player body, not the first player: the policy is for each player.
            ambition_platformer2d::actor::PlayerEntity,
            ActorControl::default(),
            ResolvedTechniqueEdges::default(),
            ae::actor::BodyKinematics { material: Default::default(),
                pos: ae::movement::Vec2::ZERO,
                vel: ae::movement::Vec2::ZERO,
                canonical_size: ae::movement::Vec2::new(30.0, 48.0),
                facing: 1.0,
            },
        ))
        .id()
}

fn app_with_policy() -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_platformer2d::sim::WorldTime::new(0.0, 1.0 / 60.0));
    let body = body(&mut app);
    app.add_systems(Update, walk_by_default_run_while_held(RulesScope::EveryRoom));
    (app, body)
}

/// The `run` edge the control gate routes from the Attack slot.
fn route_run(app: &mut App, body: Entity, pressed: bool, held: bool) {
    let mut edges = app.world_mut().get_mut::<ResolvedTechniqueEdges>(body).unwrap();
    edges.set(RUN, ae::movement::Edge { pressed, held, released: false });
}

/// Set this tick's intent, as the brain tick and the control gate would.
fn intend(app: &mut App, body: Entity, x: f32, run_held: bool) {
    app.world_mut().get_mut::<ActorControl>(body).unwrap().0.locomotion.x = x;
    route_run(app, body, false, run_held);
}

fn throttle(app: &App, body: Entity) -> f32 {
    app.world()
        .get::<ActorControl>(body)
        .unwrap()
        .0
        .locomotion
        .x
}

/// Direction ALONE is a walk: the throttle reaching the movement kernel is
/// reduced, so the target speed it accelerates toward is the walk speed.
#[test]
fn direction_alone_selects_walk_speed() {
    let (mut app, body) = app_with_policy();
    intend(&mut app, body, 1.0, false);
    app.update();

    assert_eq!(
        throttle(&app, body),
        crate::rules::shipped_rules().walk_throttle,
        "no run held -> the walk throttle reaches the body"
    );
}

/// Sustaining the semantic run action selects the full run speed. Nothing about
/// the DEVICE is involved — the policy reads the slot off the body's own frame.
#[test]
fn holding_the_run_action_selects_run_speed() {
    let (mut app, body) = app_with_policy();
    intend(&mut app, body, 1.0, true);
    app.update();

    assert_eq!(
        throttle(&app, body),
        1.0,
        "run held -> full throttle reaches the body"
    );
}

/// The throttle is a pure scale, so it is sign-preserving and works leftward.
#[test]
fn the_walk_throttle_is_symmetric() {
    let (mut app, body) = app_with_policy();
    intend(&mut app, body, -1.0, false);
    app.update();
    assert_eq!(throttle(&app, body), -crate::rules::shipped_rules().walk_throttle);
}

/// The held state survives the frame->tick latch. A sustained technique that
/// evaporated on a catch-up tick would drop the player out of a run mid-stride, so
/// the run button (the Attack slot) must be carried as a LEVEL (retained) and not
/// as an EDGE (consumed).
#[test]
fn the_held_run_survives_the_frame_to_tick_latch() {
    use ambition_platformer2d::sim::ControlFrameLatch;

    let mut latch = ControlFrameLatch::default();
    latch.accumulate(ControlFrame {
        axis_x: 1.0,
        buttons: ControlButtons::NONE.hold(ControlButton::ATTACK).press(ControlButton::ATTACK),
        ..ControlFrame::default()
    });

    let first = latch.take();
    assert!(first.held(ControlButton::ATTACK), "the first tick sees the hold");
    assert!(first.pressed(ControlButton::ATTACK), "and the press edge");

    // A second tick in the same frame (the sim catching up) with no new sample.
    let second = latch.take();
    assert!(
        second.held(ControlButton::ATTACK),
        "the HOLD is retained — she stays running through a catch-up tick"
    );
    assert!(
        !second.pressed(ControlButton::ATTACK),
        "but the press fires exactly once, so one tap is one spark"
    );
}

/// Releasing run does not erase accumulated speed, and reaching top speed
/// takes real time rather than snapping.
///
/// Both properties are consequences of Mary-O's AUTHORED acceleration meeting the
/// shared kernel, which accelerates toward `throttle * max_run_speed` at
/// `run_accel`. So the thing to check is the authored relationship: her run_accel
/// must be low enough that the wind-up and the decay are perceptible, which is
/// exactly what separates her from a body that teleports to top speed.
#[test]
fn her_authored_gait_makes_speed_something_she_builds_and_keeps() {
    let mut app = App::new();
    app.add_plugins(crate::provider::MaryOExperiencePlugin);
    let catalog = app
        .world()
        .resource::<ambition_platformer2d::character::CharacterCatalog>(
    );
    let tuning = catalog
        .axis_tuning(crate::provider::MARY_O_CHARACTER_ID)
        .expect("Mary-O authors her gait");

    // Wind-up: time to go from a standstill to her run speed.
    let wind_up = tuning.max_run_speed / tuning.run_accel;
    assert!(
        wind_up > 0.2,
        "top speed must be BUILT, not snapped to (wind-up {wind_up}s)"
    );

    let momentum = match tuning.horizontal_law {
        ae::movement::AxisHorizontalLaw::Momentum(params) => params,
        other => panic!("Mary-O must author the momentum law, got {other:?}"),
    };

    // Releasing run lowers the target to a walk and uses the authored coast
    // rate. It decelerates rather than snapping.
    let dt = 1.0 / 60.0;
    let walk_target = crate::rules::shipped_rules().walk_throttle * tuning.max_run_speed;
    let after_one_tick = tuning.max_run_speed - momentum.ground_coast_decel * dt;
    assert!(
        after_one_tick > walk_target,
        "releasing run decays toward the walk speed ({after_one_tick} > {walk_target}), \
         it does not snap to it"
    );

    let coast_time = tuning.max_run_speed / momentum.ground_coast_decel;
    assert!(
        (coast_time - wind_up).abs() < 1.0e-4,
        "classic friction equals classic acceleration \
         ({coast_time}s coast versus {wind_up}s wind-up)"
    );

    // Reversal is stronger than neutral coasting but still spans multiple
    // simulation ticks, leaving presentation a real skid window.
    let skid = tuning.max_run_speed / momentum.ground_reverse_accel;
    assert!(
        skid < coast_time,
        "opposing input should brake more strongly than neutral coasting"
    );
    assert!(
        skid > 8.0 * dt,
        "the stronger reversal must still be a visible multi-tick skid ({skid}s)"
    );
    assert_eq!(
        momentum.air_coast_decel, 0.0,
        "neutral air preserves classic horizontal momentum"
    );

    let jump = match tuning.jump_law {
        ae::movement::AxisJumpLaw::PhasedGravity(params) => params,
        other => panic!("Mary-O must author phased gravity, got {other:?}"),
    };
    assert_eq!(jump.launch_offsets, [-30.0, -15.0, 0.0, 30.0]);
    assert_eq!(jump.held_rise_gravity_scale, 0.2);
    assert_eq!(jump.released_rise_gravity_scale, 1.0);

    // And she is meaningfully faster than the walk she defaults to.
    assert!(
        tuning.max_run_speed > walk_target * 1.5,
        "the two gaits are distinguishable"
    );
}

/// The run policy is a throttle, never an impulse: it may only REDUCE intent, and
/// it never touches velocity. This is what separates it from the dash.
#[test]
fn the_run_policy_never_adds_velocity_or_amplifies_intent() {
    let (mut app, body) = app_with_policy();
    intend(&mut app, body, 1.0, true);
    let before = app.world().get::<ae::actor::BodyKinematics>(body).unwrap().vel;
    app.update();
    let after = app.world().get::<ae::actor::BodyKinematics>(body).unwrap().vel;

    assert_eq!(before, after, "the policy writes no velocity — not a dash");
    assert!(
        throttle(&app, body) <= 1.0,
        "and never amplifies intent past the body's own capability"
    );
}

// ---------------------------------------------------------------------------
// Firing on the press edge
// ---------------------------------------------------------------------------

fn app_with_fire(worn: WornEquipment) -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(ambition_platformer2d::sim::WorldTime::new(0.0, 1.0 / 60.0));
    let body = body(&mut app);
    app.world_mut().entity_mut(body).insert(worn);
    app.add_systems(Update, fire_spark_on_run_press);
    (app, body)
}

fn press_run(app: &mut App, body: Entity) {
    route_run(app, body, true, true);
}

fn fired(app: &App, body: Entity) -> bool {
    app.world()
        .get::<ActorControl>(body)
        .unwrap()
        .0
        .fire
        .is_some()
}

/// Firing uses the press edge — no charge, no release to wait for. The shot
/// is requested on the very tick the button goes down.
#[test]
fn firing_uses_the_press_edge_and_needs_no_charge() {
    let (mut app, body) = app_with_fire(WornEquipment::new(vec![cinder_beacon(&crate::forms::shipped_forms())]));
    press_run(&mut app, body);
    app.update();

    assert!(
        fired(&app, body),
        "the press alone raises the fire intent — no hold-and-release"
    );
}

/// Without the beacon the same button is run-only: pressing it fires nothing.
#[test]
fn without_the_beacon_the_run_button_does_not_fire() {
    let (mut app, body) = app_with_fire(WornEquipment::new(vec![star_wand(&crate::forms::shipped_forms())]));
    press_run(&mut app, body);
    app.update();
    assert!(
        !fired(&app, body),
        "grown but sparkless: the button only runs"
    );
}

/// Holding run without a fresh press does not machine-gun sparks: the LEVEL means
/// run, only the EDGE means fire.
#[test]
fn holding_run_does_not_repeat_fire() {
    let (mut app, body) = app_with_fire(WornEquipment::new(vec![cinder_beacon(&crate::forms::shipped_forms())]));
    route_run(&mut app, body, false, true);
    app.update();

    assert!(
        !fired(&app, body),
        "sustaining the slot runs; it does not fire"
    );
}

