use super::*;

/// A fixture tuning, not the shipped one: these arms check the charge
/// machine's arithmetic, which an edit to the rules file must not change.
fn tuning() -> BallDashTuning {
    BallDashTuning {
        rev_per_tap: 0.4,
        decay_per_s: 0.0, // isolate the rev arithmetic; decay has its own test
        launch_speed: 1600.0,
        min_launch_charge: 0.3,
        ball_side: 24.0,
        exit_speed: 90.0,
        crouch_threshold: 0.5,
        contact_grace_s: 0.12,
        rev_tiers: [0.5, 0.85],
        roll_friction_scale: 0.5,
        roll_brake_scale: 0.25,
    }
}

/// One deliberate X tap produces a small launch; three taps reach full and clamp.
#[test]
fn one_rev_launches_and_three_revs_reach_a_full_charge() {
    let t = tuning();
    let mut s = BallDash::default();
    for expected in [0.4, 0.8, 1.0] {
        let step = ball_dash_step(&mut s, true, true, false, true, 1.0 / 60.0, &t);
        assert_eq!(step, BallDashStep::Charging(expected));
    }
    assert_eq!(
        ball_dash_step(&mut s, true, true, false, true, 1.0 / 60.0, &t),
        BallDashStep::Charging(1.0)
    );
}

/// Holding the crouch is not the same as revving it. Charge bleeds, so the
/// verb is a rhythm.
#[test]
fn charge_decays_while_crouched_without_revving() {
    let t = BallDashTuning {
        decay_per_s: 0.5,
        ..tuning()
    };
    let mut s = BallDash::default();
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t); // one tap, no time
    assert_eq!(s.charge, 0.4);
    let step = ball_dash_step(&mut s, true, true, false, false, 0.2, &t);
    let BallDashStep::Charging(charge) = step else {
        panic!("holding crouch should remain in the charging state");
    };
    assert!((charge - 0.3).abs() < 1e-6);
    // ...and it floors at zero rather than going negative.
    ball_dash_step(&mut s, true, true, false, false, 10.0, &t);
    assert_eq!(s.charge, 0.0);
}

/// The launch edge is the crouch releasing, not the button being up.
#[test]
fn releasing_the_crouch_launches_once_and_only_once() {
    let t = tuning();
    let mut s = BallDash::default();
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t);
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t); // charge 0.8

    assert_eq!(
        ball_dash_step(&mut s, false, false, true, false, 0.0, &t),
        BallDashStep::Launch(0.8)
    );
    // Still standing, still not crouched: nothing more happens.
    assert_eq!(
        ball_dash_step(&mut s, true, false, false, false, 0.0, &t),
        BallDashStep::Idle
    );
    assert_eq!(s.charge, 0.0);
}

/// A bare crouch-and-stand is standing, not a limp dash.
#[test]
fn a_crouch_below_the_launch_floor_just_stands_up() {
    let t = BallDashTuning {
        rev_per_tap: 0.2,
        min_launch_charge: 0.3,
        ..tuning()
    };
    let mut s = BallDash::default();
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t); // 0.2 — below the floor
    assert_eq!(
        ball_dash_step(&mut s, true, false, false, false, 0.0, &t),
        BallDashStep::Idle
    );
}

/// The release is a latched semantic edge, not a reconstruction from the
/// later crouch/body-mode level. Even if another system already cleared that
/// level, an armed edge spends its charge exactly once.
#[test]
fn the_latched_release_edge_spends_charge_even_if_the_prior_level_was_lost() {
    let t = tuning();
    let mut s = BallDash {
        charge: 0.4,
        crouched: false,
        contact_grace: t.contact_grace_s,
    };

    assert_eq!(
        ball_dash_step(&mut s, false, false, true, false, 0.0, &t),
        BallDashStep::Launch(0.4),
        "the semantic falling edge, not a later body-mode level, owns release"
    );
    assert_eq!(s.charge, 0.0);
}

/// A one-tick block/chain hand-off must not eat a deliberate release. The
/// charge is built on a real contact, survives less than the authored grace,
/// and launches through the already-supported airborne branch.
#[test]
fn brief_contact_loss_still_releases_the_armed_dash() {
    let t = tuning();
    let mut s = BallDash::default();
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t);
    assert_eq!(s.charge, 0.4);

    assert_eq!(
        ball_dash_step(
            &mut s,
            false,
            false,
            true,
            false,
            t.contact_grace_s * 0.5,
            &t,
        ),
        BallDashStep::Launch(0.4),
        "a brief surface seam must not erase the release edge"
    );
}

/// You cannot bank a dash across a jump. Staying airborne past the short
/// contact grace wipes the charge, so the cost of building one is still paid at
/// the surface where it was armed.
#[test]
fn leaving_the_ground_past_the_grace_loses_the_charge() {
    let t = tuning();
    let mut s = BallDash::default();
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t);
    ball_dash_step(&mut s, true, true, false, true, 0.0, &t);
    assert_eq!(s.charge, 0.8);

    assert_eq!(
        ball_dash_step(
            &mut s,
            false,
            true,
            false,
            true,
            t.contact_grace_s + 0.01,
            &t,
        ),
        BallDashStep::Idle,
        "sustained airborne time: no rev, no launch"
    );
    assert_eq!(s, BallDash::default(), "and the charge is gone");

    // Landing does not restore it.
    assert_eq!(
        ball_dash_step(&mut s, true, false, false, false, 0.0, &t),
        BallDashStep::Idle
    );
}

// ── The ECS half: a real body, the real components, the real systems ──

use ae::movement::SurfaceMotion;
// Named from `_core`, not through the actor crate.
use ambition_platformer2d::actor::ActorControl;
use ambition_platformer2d::{actor::MotionModel, movement::SurfaceMomentumMotion};

fn body_app() -> (App, Entity) {
    let mut app = App::new();
    // A default world time steps no time, so the charge does not decay.
    app.insert_resource(ambition_platformer2d::sim::WorldTime::default());
    app.add_message::<ambition_platformer2d::effects::OwnedSfxMessage>();
    app.add_systems(
        bevy::app::Update,
        (tick_ball_dash, ball_up_on_jump, tick_rolling, hold_roll_law).chain(),
    );

    let mut kin = ae::actor::BodyKinematics::default();
    kin.canonical_size = ae::observation::Vec2::new(24.0, 40.0);
    kin.facing = 1.0;
    let mut motion = MotionModel::SurfaceMomentum(SurfaceMomentumMotion::new(Default::default()));
    if let MotionModel::SurfaceMomentum(m) = &mut motion {
        m.state = SurfaceMotion::Riding {
            on: ae::movement::SurfaceRef::Chain(0),
            s: 100.0,
            v_t: 0.0,
        };
    }
    let e = app
        .world_mut()
        .spawn((
            ActorControl::default(),
            motion,
            kin,
            BallDash::default(),
            BallDashInput::default(),
            ambition_platformer2d::actor::BodyAnimFacts::default(),
            ambition_platformer2d::world::ResolvedMotionFrame::default(),
            ae::actor::BodyBaseSize {
                base_size: ae::observation::Vec2::new(24.0, 40.0),
            },
        ))
        .id();
    (app, e)
}

fn set_ball_dash_input(app: &mut App, e: Entity, crouch: bool, rev: bool) {
    set_ball_dash_input_with_contact(app, e, crouch, rev, true);
}

fn set_ball_dash_input_with_contact(
    app: &mut App,
    e: Entity,
    crouch: bool,
    rev: bool,
    grounded_at_capture: bool,
) {
    let previous_crouch = app
        .world()
        .get::<BallDashInput>(e)
        .map_or(false, |input| input.crouch_held);
    *app.world_mut().get_mut::<BallDashInput>(e).unwrap() = BallDashInput {
        crouch_held: crouch,
        crouch_released: previous_crouch && !crouch,
        rev_pressed: rev,
        grounded_at_capture,
    };
}

/// The spin-dash rev comes from the technique edge the persona gate resolves
/// onto the Attack slot, not from a raw `melee_pressed`. Both directions: the
/// technique edge arms the rev, and a plain melee press with no technique edge
/// does nothing. Also covers crouch-release latching.
#[test]
fn spin_dash_rev_comes_from_the_sanctioned_technique_edge_not_raw_melee() {
    use ambition_platformer2d::actor::ResolvedTechniqueEdges;

    let mut app = App::new();
    // Reproduce the flat-floor seam: the generic ground cluster still reports
    // support while the momentum state has transiently fallen back to Airborne.
    let motion = MotionModel::SurfaceMomentum(SurfaceMomentumMotion::new(Default::default()));
    let entity = app
        .world_mut()
        .spawn((
            ActorControl::default(),
            motion,
            ambition_platformer2d::actor::BodyGroundState {
                head_contact: false,
                on_ground: true,
                ..Default::default()
            },
            BallDash::default(),
            BallDashInput::default(),
            ResolvedTechniqueEdges::default(),
        ))
        .id();
    app.insert_resource(
        ambition_platformer2d::actor::ControlledSubject(Some(entity)),
    );
    app.add_systems(bevy::app::Update, capture_ball_dash_input);

    let press_spin_dash = |app: &mut App| {
        app.world_mut()
            .get_mut::<ResolvedTechniqueEdges>(entity)
            .unwrap()
            .set(
                "spin_dash",
                ae::movement::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            );
    };

    // Phase 1 — crouch held + the spin_dash technique edge pressed (as the gate
    // routes the Attack press). Raw `melee_pressed` is also set, to prove it is
    // ignored: the rev arms from the technique edge alone.
    {
        let mut control = app.world_mut().get_mut::<ActorControl>(entity).unwrap();
        control.0.locomotion.y = 1.0;
        control.0.set_melee_pressed(true);
    }
    press_spin_dash(&mut app);
    app.update();
    assert_eq!(
        *app.world().get::<BallDashInput>(entity).unwrap(),
        BallDashInput {
            crouch_held: true,
            crouch_released: false,
            rev_pressed: true,
            grounded_at_capture: true,
        },
        "the sanctioned spin_dash technique edge becomes the rev (raw melee is ignored)"
    );

    // Phase 2 — the negative: raw `melee_pressed` still true, but the
    // technique edge is cleared (as when Attack is not pressed). No rev.
    {
        let mut control = app.world_mut().get_mut::<ActorControl>(entity).unwrap();
        control.0.locomotion.y = 1.0;
        control.0.set_melee_pressed(true);
    }
    app.world_mut()
        .get_mut::<ResolvedTechniqueEdges>(entity)
        .unwrap()
        .clear();
    app.update();
    assert!(
        !app.world()
            .get::<BallDashInput>(entity)
            .unwrap()
            .rev_pressed,
        "a plain melee edge is no longer the spin-dash content API"
    );

    // Phase 3 — release the crouch: the falling edge latches for the later
    // gameplay phase (unchanged behavior, still driven by locomotion.y).
    {
        let mut control = app.world_mut().get_mut::<ActorControl>(entity).unwrap();
        control.0.locomotion.y = 0.0;
    }
    app.update();
    assert!(
        app.world()
            .get::<BallDashInput>(entity)
            .unwrap()
            .crouch_released,
        "the input seam must latch Down's falling edge for the later gameplay phase"
    );
    app.update();
    assert!(
        !app.world()
            .get::<BallDashInput>(entity)
            .unwrap()
            .crouch_released,
        "the falling edge is one fixed tick, not a sticky level"
    );
}

/// Crouch compaction can make the momentum solver report Airborne later in the
/// same tick on a flat block. The technique must use the earlier PlayerInput
/// contact, both to arm the rev and to preserve its release across that seam.
#[test]
fn pre_compaction_floor_contact_arms_and_releases_after_detach() {
    let (mut app, e) = body_app();
    set_ball_dash_input_with_contact(&mut app, e, true, true, true);
    if let MotionModel::SurfaceMomentum(momentum) =
        &mut *app.world_mut().get_mut::<MotionModel>(e).unwrap()
    {
        momentum.state = SurfaceMotion::Airborne;
    }
    app.update();
    assert_eq!(app.world().get::<BallDash>(e).unwrap().charge, crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).rev_per_tap);

    set_ball_dash_input_with_contact(&mut app, e, false, false, false);
    app.update();

    assert!(
        app.world().get::<Rolling>(e).is_some(),
        "the captured floor contact plus grace must survive the compaction seam"
    );
    assert!(
        app.world().get::<ae::actor::BodyKinematics>(e).unwrap().vel.x
            >= crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).rev_per_tap * crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).launch_speed,
        "the airborne release writes the charged speed into world velocity"
    );
}

fn v_t(app: &App, e: Entity) -> f32 {
    match app.world().get::<MotionModel>(e).unwrap() {
        MotionModel::SurfaceMomentum(m) => match m.state {
            SurfaceMotion::Riding { v_t, .. } => v_t,
            SurfaceMotion::Airborne => panic!("expected a riding body"),
        },
        _ => panic!("expected a momentum body"),
    }
}

/// The whole verb, end to end: rev once, release, and the surface kernel's
/// tangential velocity is `facing × launch_speed × charge` — no conversion,
/// because `v_t` and `facing` share the kernel's own sign convention.
#[test]
fn releasing_one_rev_writes_its_launch_speed_into_v_t() {
    let (mut app, e) = body_app();
    set_ball_dash_input(&mut app, e, true, true);
    app.update(); // one X edge is enough for a small launch
    assert_eq!(app.world().get::<BallDash>(e).unwrap().charge, crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).rev_per_tap);
    assert!(app.world().get::<Rolling>(e).is_none(), "not yet");

    set_ball_dash_input(&mut app, e, false, false);
    app.update();

    let t = crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared());
    assert_eq!(v_t(&app, e), t.rev_per_tap * t.launch_speed);
    assert!(app.world().get::<Rolling>(e).is_some(), "he is a ball now");
}

/// Facing left launches left. The kernel's `v_t += run * accel * dt` is what
/// makes this a one-liner instead of a tangent lookup.
#[test]
fn charging_reuses_the_shared_dash_startup_animation_fact() {
    let (mut app, e) = body_app();
    set_ball_dash_input(&mut app, e, true, true);
    app.update();

    let anim = app
        .world()
        .get::<ambition_platformer2d::actor::BodyAnimFacts>(e)
        .expect("the body carries the shared presentation facts");
    assert!(
        anim.dash_startup_timer > 0.0,
        "revving must request an existing shared sprite row rather than a demo-local renderer"
    );
}

#[test]
fn facing_decides_the_launch_direction() {
    let (mut app, e) = body_app();
    app.world_mut()
        .get_mut::<ae::actor::BodyKinematics>(e)
        .unwrap()
        .facing = -1.0;
    set_ball_dash_input(&mut app, e, true, true);
    app.update();
    app.update();
    app.update(); // full charge
    set_ball_dash_input(&mut app, e, false, false);
    app.update();
    assert_eq!(v_t(&app, e), -crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).launch_speed);
}

/// The hurtbox-resize seam. Rolling shrinks the live body box (the kernel's
/// circle proxy is `size.min_element() * 0.5`, so the ball is physically
/// smaller); standing up gives back his `BodyBaseSize`. The record changes
/// during the roll (a form change re-templates it), and he stands at the new
/// size: a copy saved at the launch would put back the old one.
#[test]
fn rolling_narrows_the_body_and_standing_up_restores_it() {
    let (mut app, e) = body_app();
    let standing = app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size();
    assert_eq!(standing, ae::observation::Vec2::new(24.0, 40.0));

    set_ball_dash_input(&mut app, e, true, true);
    for _ in 0..3 {
        app.update();
    }
    set_ball_dash_input(&mut app, e, false, false);
    app.update();

    let ball = app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size();
    assert_eq!(ball, crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).ball_size());
    let re_templated = ae::observation::Vec2::new(30.0, 44.0);
    app.world_mut()
        .get_mut::<ae::actor::BodyBaseSize>(e)
        .unwrap()
        .base_size = re_templated;

    // Kill the speed: he stands up on the next tick, at his old size.
    if let MotionModel::SurfaceMomentum(m) =
        &mut *app.world_mut().get_mut::<MotionModel>(e).unwrap()
    {
        m.state = SurfaceMotion::Riding {
            on: ae::movement::SurfaceRef::Chain(0),
            s: 100.0,
            v_t: 5.0,
        };
    }
    app.update();
    assert!(app.world().get::<Rolling>(e).is_none());
    assert_eq!(
        app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size(),
        re_templated,
        "he stood up at a size saved before the record changed"
    );
}

/// A ball that leaves a ramp keeps rolling: airborne, "speed" is the world
/// velocity, not a tangential one that no longer exists. Without this the ball
/// would pop back to standing size at the apex of every jump.
#[test]
fn a_ball_launched_off_a_ramp_stays_balled_while_airborne_and_fast() {
    let (mut app, e) = body_app();
    set_ball_dash_input(&mut app, e, true, true);
    for _ in 0..3 {
        app.update();
    }
    set_ball_dash_input(&mut app, e, false, false);
    app.update();
    assert!(app.world().get::<Rolling>(e).is_some());

    // Off the end of the ramp, carrying the launch speed as world velocity.
    if let MotionModel::SurfaceMomentum(m) =
        &mut *app.world_mut().get_mut::<MotionModel>(e).unwrap()
    {
        m.state = SurfaceMotion::Airborne;
    }
    app.world_mut()
        .get_mut::<ae::actor::BodyKinematics>(e)
        .unwrap()
        .vel = ae::observation::Vec2::new(700.0, -200.0);
    app.update();
    assert!(
        app.world().get::<Rolling>(e).is_some(),
        "still a ball — he is moving at 700px/s"
    );

    // Slow him to a crawl mid-air: now he unrolls.
    app.world_mut()
        .get_mut::<ae::actor::BodyKinematics>(e)
        .unwrap()
        .vel = ae::observation::Vec2::new(3.0, 1.0);
    app.update();
    assert!(app.world().get::<Rolling>(e).is_none());
}

/// A restarted body does not keep last round's charge.
///
/// A generic reset clears only engine state, and Sanic's verbs live outside
/// it: a stored charge would fire on the next release, and a `Rolling` body
/// would start as a ball. The provider answers `BodyRestarted` itself, so no
/// ruleset needs to know `BallDash` exists.
#[test]
fn a_body_restart_clears_the_charge_the_crouch_edge_and_the_ball_form() {
    let (mut app, e) = body_app();
    app.add_observer(clear_ball_dash_on_restart);

    // Rev to a real charge, then roll — the two states a round boundary can
    // catch him in.
    set_ball_dash_input(&mut app, e, true, true);
    app.update();
    assert!(app.world().get::<BallDash>(e).unwrap().charge > 0.0);
    set_ball_dash_input(&mut app, e, false, false);
    app.update();
    assert!(
        app.world().get::<Rolling>(e).is_some(),
        "the launch never balled him up, so the restart below proves nothing"
    );
    let standing = app.world().get::<ae::actor::BodyBaseSize>(e).unwrap().base_size;
    // ...and re-arm a charge on the rolling body, so both halves are live.
    set_ball_dash_input(&mut app, e, true, true);
    app.update();
    assert!(app.world().get::<BallDash>(e).unwrap().charge > 0.0);

    app.world_mut().trigger(ae::actor::BodyRestarted { entity: e });
    app.update();

    assert_eq!(app.world().get::<BallDash>(e).unwrap().charge, 0.0);
    assert_eq!(
        *app.world().get::<BallDashInput>(e).unwrap(),
        BallDashInput::default(),
        "the crouch edge survived the restart, so the next round opens on a \
         release the player never made"
    );
    assert!(
        app.world().get::<Rolling>(e).is_none(),
        "he started the next round still balled up"
    );
    assert_eq!(
        app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size(),
        standing,
        "standing up did not give back the height the roll borrowed"
    );
}

fn report_jump(app: &mut App, e: Entity) {
    let mut output = ambition_platformer2d::actor::BodyFrameOutput::default();
    output.events.operations.push(ae::movement::MovementOp::Jump);
    app.world_mut().entity_mut(e).insert(output);
}

fn set_surface_state(app: &mut App, e: Entity, state: SurfaceMotion) {
    if let MotionModel::SurfaceMomentum(m) =
        &mut *app.world_mut().get_mut::<MotionModel>(e).unwrap()
    {
        m.state = state;
    }
}

/// A jump balls him up, as it always has in this genre, and he stays a ball
/// until he lands: not when he slows at the apex.
#[test]
fn a_jump_balls_him_up_until_he_lands() {
    let (mut app, e) = body_app();
    report_jump(&mut app, e);
    set_surface_state(&mut app, e, SurfaceMotion::Airborne);
    app.update();
    assert_eq!(
        app.world().get::<Rolling>(e).map(|r| r.ends),
        Some(RollEnd::Landing),
        "the jump did not ball him up"
    );
    assert_eq!(
        app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size(),
        crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared()).ball_size()
    );

    // The apex: slow, still airborne, the jump op spent.
    app.world_mut()
        .entity_mut(e)
        .insert(ambition_platformer2d::actor::BodyFrameOutput::default());
    app.world_mut().get_mut::<ae::actor::BodyKinematics>(e).unwrap().vel = ae::observation::Vec2::ZERO;
    app.update();
    assert!(app.world().get::<Rolling>(e).is_some(), "he unrolled at the apex");

    set_surface_state(
        &mut app,
        e,
        SurfaceMotion::Riding { on: ae::movement::SurfaceRef::Chain(0), s: 100.0, v_t: 300.0 },
    );
    app.update();
    assert!(app.world().get::<Rolling>(e).is_none(), "the landing ends a jump's ball");
    assert_eq!(
        app.world().get::<ae::actor::BodyKinematics>(e).unwrap().size(),
        ae::observation::Vec2::new(24.0, 40.0)
    );
}

/// A spin-dash roll that jumps lands as a ball too: the jump hands its end to
/// the landing, so the slow apex cannot stand it up mid-air.
#[test]
fn a_rolling_jump_keeps_the_ball_until_the_landing() {
    let (mut app, e) = body_app();
    set_ball_dash_input(&mut app, e, true, true);
    for _ in 0..3 {
        app.update();
    }
    set_ball_dash_input(&mut app, e, false, false);
    app.update();
    assert_eq!(app.world().get::<Rolling>(e).map(|r| r.ends), Some(RollEnd::Slow));

    report_jump(&mut app, e);
    set_surface_state(&mut app, e, SurfaceMotion::Airborne);
    app.update();
    assert_eq!(app.world().get::<Rolling>(e).map(|r| r.ends), Some(RollEnd::Landing));

    app.world_mut()
        .entity_mut(e)
        .insert(ambition_platformer2d::actor::BodyFrameOutput::default());
    app.world_mut().get_mut::<ae::actor::BodyKinematics>(e).unwrap().vel = ae::observation::Vec2::new(2.0, 0.0);
    app.update();
    assert!(app.world().get::<Rolling>(e).is_some(), "a slow apex stood the roll up");
}

/// The roll's law (Q181) follows the roll: a spin dash's ball takes it, the
/// stand-up ends it, and a jump's ball never takes it (it stands up on
/// landing, so a ground law would not apply). Its terms are the shipped
/// tuning's shares.
#[test]
fn the_roll_law_is_held_while_a_spin_dash_ball_rolls() {
    let (mut app, e) = body_app();
    let holds = |app: &App| app.world().get::<ae::actor::BodyEffects>(e).unwrap().holds(ROLL_LAW);
    assert!(!holds(&app), "standing, he runs");
    set_ball_dash_input(&mut app, e, true, true);
    app.update();
    set_ball_dash_input(&mut app, e, false, false);
    app.update();
    assert!(app.world().get::<Rolling>(e).is_some());
    assert!(holds(&app), "the spin dash's ball rolls by the roll's law");
    let effects = app.world().get::<ae::actor::BodyEffects>(e).unwrap().clone();
    let t = crate::ball_dash::spin_dash_tuning_of(crate::pack::PACK.prepared());
    assert_eq!(effects.resolve(ae::actor::NumericAttribute::GroundAccel, 700.0), 0.0);
    assert_eq!(effects.resolve(ae::actor::NumericAttribute::GroundFriction, 400.0), 400.0 * t.roll_friction_scale);
    assert_eq!(effects.resolve(ae::actor::NumericAttribute::GroundBrake, 1800.0), 1800.0 * t.roll_brake_scale);

    // He slows and stands up: the law ends with the roll.
    set_surface_state(&mut app, e, SurfaceMotion::Riding { on: ae::movement::SurfaceRef::Chain(0), s: 100.0, v_t: 5.0 });
    app.update();
    assert!(app.world().get::<Rolling>(e).is_none());
    assert!(!holds(&app), "standing up ends the roll's law");

    // A jump balls him up, by the run's law.
    report_jump(&mut app, e);
    set_surface_state(&mut app, e, SurfaceMotion::Airborne);
    app.update();
    assert!(app.world().get::<Rolling>(e).is_some_and(|rolling| rolling.ends == RollEnd::Landing));
    assert!(!holds(&app), "a jump's ball keeps the run's law");
}
