//! Press / release / charge / QCF gesture tests, plus cooldown and
//! resource-exhaustion gating. All of these exercise the projectile
//! input pipeline via the shared `min_app()` fixture.

use ambition_platformer2d_core::ControlButton;
use ambition_projectiles::MotionDirection;
use ambition_projectiles::ProjectileKind;

use super::{
    advance_time, dummy_world, min_app, projectile_test_app, shape_primary, tap_projectile,
};

#[test]
fn tap_release_fires_one_fireball() {
    let mut app = min_app();
    tap_projectile(&mut app);
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    // Tap-release is below the medium threshold → tier 0 Fireball.
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app)[0],
        Some(ProjectileKind::Fireball)
    );
}

/// Pressing without releasing is "still charging" — no body
/// spawns yet, but `state.charging` is `Some`.
#[test]
fn press_without_release_only_starts_charge() {
    let mut app = min_app();
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    let charging = crate::projectile_tests::projectile_state_ref(&app)
        .charging
        .is_some();
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert!(
        bodies.is_empty(),
        "press without release must not spawn a fireball"
    );
    assert!(charging, "press without motion must start a charge");
}

/// Holding past the medium-charge threshold and releasing fires a
/// fireball with tier 1 (visibly bigger half-extent + bumped damage).
#[test]
fn held_release_after_medium_threshold_fires_charged_fireball() {
    let mut app = min_app();
    // Press frame.
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    // Hold for several ticks — accumulate ~0.5s, well past the
    // 0.35s medium threshold but under the 0.85s heavy threshold.
    for _ in 0..30 {
        shape_primary(&mut app, |frame| {
            frame.set_pressed(ControlButton::PROJECTILE, false);
            frame.set_held(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
    }
    // Release.
    shape_primary(&mut app, |frame| {
        frame.set_held(ControlButton::PROJECTILE, false);
        frame.set_released(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    let body = &bodies[0];
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app)[0],
        Some(ProjectileKind::Fireball)
    );
    // Tier-1 size scaling is 1.4x on baseline half-extent (12, 9)
    // → at least 16x12 — meaningfully bigger than tier 0.
    let baseline = ambition_projectiles::ProjectileKind::Fireball.half_extent();
    assert!(
        body.half_extent().x > baseline.x * 1.2,
        "charged fireball must be visibly larger; got {:?} vs baseline {:?}",
        body.half_extent(),
        baseline
    );
    // Tier-1 damage scaling is 2x baseline (1) = 2.
    assert!(body.game.damage >= 2);
}

/// The shot is born at the hand of the rows the firing body is DRAWN from.
/// This holds the row chain to the sprite picker's fallback rule.
#[test]
fn the_firing_rows_are_the_shoot_row_and_what_it_falls_back_to() {
    use ambition_combat::shot_birth::SHOOT_CLIPS;
    use ambition_sprite_sheet::character::anim::CharacterAnim;
    let mut anim = CharacterAnim::Shoot;
    for (index, row) in SHOOT_CLIPS.iter().enumerate() {
        assert_eq!(CharacterAnim::from_name(row), Some(anim), "row {index} `{row}`");
        match anim.base_pose() {
            Some(next) => anim = next,
            None => assert_eq!(index + 1, SHOOT_CLIPS.len(), "`{row}` is the last fallback"),
        }
    }
}

/// Fork D — the charge-projectile INPUT is BODY/ability-subject, not player-marker.
/// A charge-capable body that is NOT the home avatar (no `PlayerEntity`, no
/// `BodyAnimFacts` — the shape a possessed body driving the player's kit takes)
/// fires from ITS OWN muzzle when its `ActorControl` commands a shot, while the home
/// avatar (neutral input) fires nothing. Pins "projectile origin = the emitting
/// body, not the home avatar".
#[test]
fn a_non_home_charge_body_fires_from_its_own_muzzle_not_the_home_avatar() {
    use ambition_characters::actor::control::ActorControlFrame;
    use ambition_characters::brain::ChargesProjectiles;
    use ambition_characters::control::ActorControl;
    use ambition_platformer2d_core as ae;

    // Home player spawns far to the LEFT; the "possessed" charge body sits far RIGHT.
    let home_pos = ae::Vec2::new(-500.0, 300.0);
    let body_pos = ae::Vec2::new(500.0, 300.0);
    let mut app = projectile_test_app(dummy_world(), home_pos, 1.0);

    // A non-home charge body: the capability + charge state + a body + control, but
    // NO PlayerEntity / BodyAnimFacts / Brain — so `tick_controlled_brains` skips it
    // and we drive its `ActorControl` directly (as a possessed body would be driven).
    let body = app
        .world_mut()
        .spawn((
            ChargesProjectiles,
            ambition_projectiles::PlayerProjectileState::default(),
            ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                pos: body_pos,
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(24.0, 40.0),
                facing: 1.0,
            },
            ActorControl::default(),
            // The input driver reads the body's resolved frame (ADR 0024).
            ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default(),
        ))
        .id();

    let set_ctrl = |app: &mut bevy::prelude::App, pressed: bool, held: bool, released: bool| {
        let mut f = ActorControlFrame::neutral();
        f.set_projectile_pressed(pressed);
        f.set_projectile_held(held);
        f.set_projectile_released(released);
        f.aim = ae::LocalAxes::new(1.0, 0.0);
        app.world_mut().get_mut::<ActorControl>(body).unwrap().0 = f;
    };

    // Press (start charge), then release (fire).
    set_ctrl(&mut app, true, true, false);
    advance_time(&mut app, 0.016);
    app.update();
    set_ctrl(&mut app, false, false, true);
    advance_time(&mut app, 0.016);
    app.update();

    // Exactly one shot, owned by the non-home body, spawned at its muzzle (RIGHT
    // side of the map), NOT at the home avatar (far LEFT).
    let world = app.world_mut();
    let mut q = world
        .try_query::<(
            &ambition_platformer2d_core::BodyKinematics,
            &ambition_projectiles::ProjectileOwner,
        )>()
        .unwrap();
    let shots: Vec<(ae::Vec2, bevy::prelude::Entity)> =
        q.iter(world).map(|(k, o)| (k.pos, o.0)).collect();
    assert_eq!(
        shots.len(),
        1,
        "exactly one shot fired — the non-home charge body; the home avatar's neutral \
         input fires nothing"
    );
    let (origin, owner) = shots[0];
    assert_eq!(
        owner, body,
        "the shot is owned by the emitting (non-home) body"
    );
    assert!(
        origin.x > 0.0 && (origin - body_pos).length() < 120.0,
        "origin is the non-home body's OWN muzzle (~{body_pos:?}), not the home \
         avatar (~{home_pos:?}); got {origin:?}"
    );
}

/// Grace QCF (Down → Right) + press fires a regular Hadouken
/// IMMEDIATELY (no charging needed). The motion press takes
/// precedence over the charge-start path.
#[test]
fn grace_qcf_then_press_fires_hadouken_immediately() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        let mut t = 0.0;
        for dir in [MotionDirection::Down, MotionDirection::Right] {
            state.motion_buffer.push(dir, t);
            t += 0.04;
        }
        state.clock = t;
    }
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app)[0],
        Some(ProjectileKind::Hadouken)
    );
}

/// A gesture the meter cannot pay for does not eat the press: the press is a
/// fireball, as a press with no gesture is. The control is the meter that
/// pays for a fireball and not for a Hadouken.
#[test]
fn a_hadouken_the_meter_cannot_pay_for_is_a_fireball() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        let mut t = 0.0;
        for dir in [MotionDirection::Down, MotionDirection::Right] {
            state.motion_buffer.push(dir, t);
            t += 0.04;
        }
        state.clock = t;
        state.spawner.meter.current = ProjectileKind::Fireball.cost();
        assert!(state.spawner.meter.current < ProjectileKind::Hadouken.cost(), "control: no Hadouken");
    }
    tap_projectile(&mut app);
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app),
        vec![Some(ProjectileKind::Fireball)],
        "the press is a fireball"
    );
    assert!(refusals(&mut app).is_empty(), "a press that fired is not refused");
}

#[test]
fn full_qcf_then_press_fires_hadouken_super() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        let mut t = 0.0;
        for dir in [
            MotionDirection::Down,
            MotionDirection::DownRight,
            MotionDirection::Right,
        ] {
            state.motion_buffer.push(dir, t);
            t += 0.04;
        }
        state.clock = t;
    }
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app)[0],
        Some(ProjectileKind::HadoukenSuper)
    );
}

#[test]
fn half_circle_still_fires_hadouken_super() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        let mut t = 0.0;
        for dir in [
            MotionDirection::Left,
            MotionDirection::DownLeft,
            MotionDirection::Down,
            MotionDirection::DownRight,
            MotionDirection::Right,
        ] {
            state.motion_buffer.push(dir, t);
            t += 0.04;
        }
        state.clock = t;
    }
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app)[0],
        Some(ProjectileKind::HadoukenSuper)
    );
}

/// Every refusal the fireball road has published so far.
fn refusals(app: &mut bevy::prelude::App) -> Vec<ambition_combat::RangedFireRefused> {
    app.world_mut()
        .resource_mut::<bevy::ecs::message::Messages<ambition_combat::RangedFireRefused>>()
        .drain()
        .collect()
}

/// A tap in the cooldown is not lost: it waits, and it fires on the tick the
/// cooldown is over. The control is the first tap, which fires at once.
#[test]
fn a_tap_in_the_cooldown_fires_when_the_cooldown_is_over() {
    let mut app = min_app();
    tap_projectile(&mut app);
    assert_eq!(crate::projectile_tests::projectile_bodies(&mut app).len(), 1, "control: the first tap fires");
    tap_projectile(&mut app);
    assert_eq!(
        crate::projectile_tests::projectile_bodies(&mut app).len(),
        1,
        "the second tap waits for the cooldown"
    );
    assert!(refusals(&mut app).is_empty(), "a tap that waits is not refused");
    let mut waited = 0.0;
    while crate::projectile_tests::projectile_bodies(&mut app).len() < 2 {
        assert!(waited < ProjectileKind::Fireball.cooldown(), "the waiting tap did not fire in the cooldown");
        advance_time(&mut app, 0.016);
        app.update();
        waited += 0.016;
    }
    assert!(refusals(&mut app).is_empty(), "the waiting tap fired, and nothing was refused");
}

/// ⭐ Q33: A TAP THAT WAITS LONGER THAN THE BUFFER MAKES NO SHOT AND SAYS WHY.
/// A Hadouken Super's cooldown is longer than the buffer.
#[test]
fn a_tap_that_outwaits_the_buffer_is_refused_and_says_why() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        state.spawner.cooldown_remaining = ambition_projectiles::state::FIRE_BUFFER_S + 0.3;
        state.spawner.cooldown_armed = state.spawner.cooldown_remaining;
    }
    tap_projectile(&mut app);
    for _ in 0..((ambition_projectiles::state::FIRE_BUFFER_S / 0.016) as usize + 2) {
        advance_time(&mut app, 0.016);
        app.update();
    }
    assert!(crate::projectile_tests::projectile_bodies(&mut app).is_empty());
    let refused = refusals(&mut app);
    assert_eq!(refused.len(), 1, "the refused tap is published once: {refused:?}");
    let ambition_combat::WeaponReadiness::Recharging { progress: Some(progress) } =
        refused[0].readiness
    else {
        panic!("refused on the cooldown, with a progress: {:?}", refused[0]);
    };
    assert!(progress > 0.0 && progress < 1.0, "part of the cooldown is spent: {progress}");
}

/// A tap shorter than one tick arrives as a press and a release in the same
/// tick. It is a shot, and it leaves no charge behind.
#[test]
fn a_press_and_release_in_one_tick_fires_one_fireball() {
    let mut app = min_app();
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, false);
        frame.set_released(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();
    shape_primary(&mut app, |frame| {
        frame.set_pressed(ControlButton::PROJECTILE, false);
        frame.set_released(ControlButton::PROJECTILE, false);
    });
    advance_time(&mut app, 0.016);
    app.update();
    assert_eq!(crate::projectile_tests::projectile_bodies(&mut app).len(), 1);
    assert!(crate::projectile_tests::projectile_state_ref(&app).charging.is_none(), "no charge is left behind");
}

/// ⭐ Q33: A PRESS WITH AN EMPTY METER MAKES NO SHOT AND SAYS "NO AMMUNITION".
#[test]
fn out_of_resource_blocks_fire() {
    let mut app = min_app();
    {
        let mut state = crate::projectile_tests::projectile_state_mut(&mut app);
        state.spawner.meter.current = 0.0;
    }
    tap_projectile(&mut app);
    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert!(bodies.is_empty());
    let refused = refusals(&mut app);
    assert_eq!(
        refused.iter().map(|r| r.readiness).collect::<Vec<_>>(),
        vec![ambition_combat::WeaponReadiness::NoAmmunition],
        "the empty meter is the reason"
    );
}

#[test]
fn released_fireball_uses_controlled_body_local_aim_under_sideways_gravity() {
    let player_pos = ambition_platformer2d_core::Vec2::new(300.0, 300.0);
    let mut app = projectile_test_app(dummy_world(), player_pos, 1.0);
    app.insert_resource(ambition_platformer2d_shared_tangle::gravity::GravityField {
        dir: ambition_platformer2d_core::Vec2::new(1.0, 0.0),
    });
    // The input driver reads the body's per-tick resolved frame (ADR 0024); this
    // headless app runs no resolution phase, so publish the sideways frame on the
    // BODY, as the resolution phase would.
    {
        let world = app.world_mut();
        let player = {
            let mut q = world
                .try_query::<(
                    bevy::prelude::Entity,
                    &ambition_projectiles::PlayerProjectileState,
                )>()
                .unwrap();
            q.iter(world).next().unwrap().0
        };
        let mut frame =
            ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
        frame.publish_resolved_frame(ambition_platformer2d_core::MotionFrame::from_direction(
            ambition_platformer2d_core::Vec2::new(1.0, 0.0),
            900.0,
        ));
        world.entity_mut(player).insert(frame);
        // This fixture has no pose step. Set the physical body down to the right.
        world.get_mut::<ambition_platformer2d_core::BodyKinematics>(player).unwrap().material =
            ambition_platformer2d_core::frame::BodyMaterial::new(1.0,
                bevy::math::Mat2::from_cols(-bevy::math::Vec2::Y, bevy::math::Vec2::X)).unwrap();
    }
    // Precision aiming (charged fire) now defaults to screen-directed, so opt
    // into a body-relative aim mode to exercise the controlled-body-local seam
    // this test is about.
    //
    // ⛔⛤ **ON THE FRAME, NOT ON THE SEAT TABLE — CHANGED 2026-09-16.** This set
    // `SeatControlFrameModes` because that was what deterministic simulation read
    // once `tick_controlled_brains` stopped holding `Res<UserSettings>`. The
    // policy rides `ControlFrame` now, so the table write configured a preference
    // the resolver could not see and the shot launched world-DOWN
    // (`Vec2(0.0, -360.0)`) instead of world-left. ⇒ Every frame this test shapes
    // states the policy, which is what `populate_seat_control_frames` does per
    // seat per frame in production. The road from the settings screen still has
    // its own arm — `a_seats_frame_policy_is_published_from_the_settings` in
    // `schedule::input_systems`.
    let body_local_aim = |frame: &mut ambition_platformer2d_core::ControlFrame| {
        frame.control_frame_modes = ambition_platformer2d_core::ControlFrameModes {
            movement: ambition_platformer2d_core::InputFrameMode::DEFAULT_MOVEMENT,
            aim: ambition_platformer2d_core::InputFrameMode::BodyRelativeStrict,
        };
    };

    shape_primary(&mut app, |frame| {
        body_local_aim(frame);
        frame.set_pressed(ControlButton::PROJECTILE, true);
        frame.set_held(ControlButton::PROJECTILE, true);
    });
    advance_time(&mut app, 0.016);
    app.update();

    shape_primary(&mut app, |frame| {
        body_local_aim(frame);
        frame.set_pressed(ControlButton::PROJECTILE, false);
        frame.set_held(ControlButton::PROJECTILE, false);
        frame.set_released(ControlButton::PROJECTILE, true);
        // In the controlled-body frame, this is local head/away-from-feet.
        frame.aim_x = 0.0;
        frame.aim_y = -1.0;
    });
    advance_time(&mut app, 0.016);
    app.update();

    let bodies = crate::projectile_tests::projectile_bodies(&mut app);
    assert_eq!(bodies.len(), 1);
    let shot = &bodies[0].kin;
    assert!(
        shot.vel.x < 0.0 && shot.vel.y.abs() < 0.01,
        "right-gravity local-head aim should launch world-left; got {:?}",
        shot.vel
    );

    let frame = ambition_platformer2d_core::AccelerationFrame::new(
        ambition_platformer2d_core::Vec2::new(1.0, 0.0),
    );
    let local_offset = frame.to_local(shot.pos - player_pos);
    assert!(
        local_offset.y < -20.0,
        "local-head shots should spawn beyond the controlled body's head; got {:?}",
        local_offset
    );
}

/// An autonomous driver says "shoot" with `ActorControlFrame::fire` alone — no
/// button edges. On a charge body the charge path owns the ranged press, so it
/// serves that intent as a tap: one uncharged Fireball. Without this a CPU
/// wearing a charging character has no ranged attack at all, because its kit
/// binds no `ranged` verb for the moveset to answer.
#[test]
fn an_autonomous_fire_intent_on_a_charge_body_fires_one_fireball() {
    let mut app = min_app();
    let body = super::primary_player_entity(&mut app);
    // Nobody drives it, so the player brain does not rewrite its control frame.
    app.world_mut()
        .entity_mut(body)
        .remove::<ambition_characters::control::DrivingParticipant>();
    app.world_mut()
        .get_mut::<ambition_characters::control::ActorControl>(body)
        .expect("the body carries a control frame")
        .0
        .fire = Some(ambition_characters::actor::control::ActorFireRequest::world_space(
        bevy::prelude::Vec2::X,
    ));
    advance_time(&mut app, 0.016);
    app.update();
    assert_eq!(
        crate::projectile_tests::projectile_kinds(&mut app),
        vec![Some(ProjectileKind::Fireball)],
        "one fire intent is one uncharged shot"
    );
}

/// IN5: a pending charge belongs to the supply that began it. A possession
/// leaves the home body undriven mid-charge; when the seat comes back, its
/// release no longer belongs to that charge, so it is withdrawn without a
/// shot. The control holds the same charge through the same ticks with the
/// driver never leaving, and its release fires.
#[test]
fn a_charge_whose_driver_left_is_withdrawn_without_a_shot() {
    use ambition_characters::control::{DrivingParticipant, PlayerSlot};
    for driver_leaves in [false, true] {
        let mut app = min_app();
        let body = super::primary_player_entity(&mut app);
        shape_primary(&mut app, |frame| {
            frame.set_pressed(ControlButton::PROJECTILE, true);
            frame.set_held(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
        assert!(crate::projectile_tests::projectile_state_ref(&app).charging.is_some());

        if driver_leaves {
            app.world_mut().entity_mut(body).remove::<DrivingParticipant>();
        }
        shape_primary(&mut app, |frame| {
            frame.set_pressed(ControlButton::PROJECTILE, false);
            frame.set_held(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
        if driver_leaves {
            app.world_mut().entity_mut(body).insert(DrivingParticipant(PlayerSlot::PRIMARY));
        }

        shape_primary(&mut app, |frame| {
            frame.set_held(ControlButton::PROJECTILE, false);
            frame.set_released(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
        let shots = crate::projectile_tests::projectile_kinds(&mut app);
        if driver_leaves {
            assert!(shots.is_empty(), "a withdrawn charge fires nothing; got {shots:?}");
            assert!(crate::projectile_tests::projectile_state_ref(&app).charging.is_none());
        } else {
            assert_eq!(shots, vec![Some(ProjectileKind::Fireball)], "the control's release fires");
        }
    }
}

/// IN5: a pending charge needs its supply. A tick on which the seat's input
/// was captured (a pause, a menu, lost focus) withdraws it without a shot,
/// though the button reads held again after it: the release may have happened
/// where the charge could not see it. The control holds through the same
/// ticks with no capture, and its release fires.
#[test]
fn a_charge_whose_input_was_captured_is_withdrawn_without_a_shot() {
    for captured in [false, true] {
        let mut app = min_app();
        shape_primary(&mut app, |frame| {
            frame.set_pressed(ControlButton::PROJECTILE, true);
            frame.set_held(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
        assert!(crate::projectile_tests::projectile_state_ref(&app).charging.is_some());

        shape_primary(&mut app, |frame| {
            frame.set_pressed(ControlButton::PROJECTILE, false);
            frame.set_held(ControlButton::PROJECTILE, true);
            frame.input_interrupted = captured;
        });
        advance_time(&mut app, 0.016);
        app.update();

        shape_primary(&mut app, |frame| {
            frame.input_interrupted = false;
            frame.set_held(ControlButton::PROJECTILE, false);
            frame.set_released(ControlButton::PROJECTILE, true);
        });
        advance_time(&mut app, 0.016);
        app.update();
        let shots = crate::projectile_tests::projectile_kinds(&mut app);
        if captured {
            assert!(shots.is_empty(), "a charge across a capture fires nothing; got {shots:?}");
            assert!(crate::projectile_tests::projectile_state_ref(&app).charging.is_none());
        } else {
            assert_eq!(shots, vec![Some(ProjectileKind::Fireball)], "the control's release fires");
        }
    }
}
