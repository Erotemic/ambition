//! Controlled-body mode driver for crouch, morph ball, and climbing.
//!
//! `try_change_body_mode_clusters` owns collision-safe resizing. Mid-action
//! mechanics that own body shape suppress mode transitions. Any driven body uses
//! this path, gated by its effective `BodyAbilities` (`crouch`, `climb`,
//! `morph`); controller kind does not select a separate simulation path.

use ambition_platformer2d_core as ae;
use bevy::prelude::*;

/// Threshold on `axis_y` for treating Down as "held" for crouch.
/// Mirrors the threshold used by ledge-grab drop and the engine's
/// drop-through gesture so the player feel stays consistent.
const CROUCH_AXIS_Y_THRESHOLD: f32 = 0.4;

pub fn update_body_mode(
    world: ambition_platformer2d_world::collision::CollisionWorld,
    // Slot-scoped gesture edges for the participant driving each body.
    mut slot_gestures: ResMut<ambition_characters::control::SlotInteractionState>,
    // Driven bodies, gated by their effective abilities; no `PlayerEntity`
    // identity filter.
    mut bodies: Query<(
        Entity,
        &ambition_characters::control::DrivingParticipant,
        &mut ambition_platformer2d_core::BodyKinematics,
        &ambition_platformer2d_core::BodyBaseSize,
        &mut ambition_platformer2d_core::BodyModeState,
        &mut ambition_platformer2d_core::BodyJumpState,
        &ambition_platformer2d_core::BodyGroundState,
        &ambition_platformer2d_core::movement::MotionModel,
        &ae::BodyMotionFacts,
        &ambition_platformer2d_core::BodyEnvironmentContact,
        &ambition_characters::control::ActorControl,
        (
            &ambition_platformer2d_core::BodyAbilities,
            &ambition_platformer2d_core::BodyFlightState,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            // The live room the body is in: its clearance is that room's.
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            // Its character's form sizes; none: the engine's.
            Option<&ae::BodyForms>,
        ),
    )>,
) {
    // Body-mode changes test overhead/standing clearance against the composited
    // collision world so a moving platform / ECS solid blocks unmorphing the same
    // way authored geometry does. No live room for a body (minimal test app) →
    // nothing to clear.
    let mut composed = ambition_platformer2d_world::collision::ComposedRooms::default();
    for (
        entity,
        driver,
        mut kinematics,
        base_size,
        mut body_mode_state,
        mut jump_state,
        ground,
        motion,
        facts,
        env_contact,
        control,
        (abilities, flight, resolved_frame, room, forms),
    ) in &mut bodies
    {
        let forms = forms.copied().unwrap_or_default();
        // The walls as this body meets them: a portal hole it is in is open.
        let Some(collision) = composed.solids_for(&world, room, entity) else {
            continue;
        };
        // `DrivingParticipant` is the control-authority filter.
        let slot = driver.0;
        // ActorControl supplies body-local intent; gesture edges remain slot-scoped.
        let control = &control.0;

        // Mid-action mechanics own the body shape — don't fight them.
        if facts.dashing || facts.blink_aiming {
            continue;
        }
        // Wall / ledge state owns its own posture; reverting it via crouch
        // would break the ledge-grab anchor invariant.
        if facts.wall_clinging || facts.wall_climbing || facts.ledge.is_some() {
            continue;
        }
        // In water the swim mechanics own the posture, past the ladder: a
        // ladder that stands in water (a dock's, out of a harbour) is still
        // taken and climbed. See the check after the climbing entry.
        let in_water = env_contact.water.is_some();

        // Crouch/climb directions use the body's resolved motion frame.
        let gravity_dir = resolved_frame.down();
        let frame = resolved_frame.basis();
        let local_axis = control.locomotion;
        let descend = local_axis.y;
        let down_held = descend > CROUCH_AXIS_Y_THRESHOLD;
        let up_held = descend < -CROUCH_AXIS_Y_THRESHOLD;
        let climb_axis = frame.to_world(local_axis.vec()).y;
        let climb_axis_held = climb_axis.abs() > CROUCH_AXIS_Y_THRESHOLD;
        let climb_axis_down = climb_axis > CROUCH_AXIS_Y_THRESHOLD;
        let jump_pressed = control.jump_pressed();
        let burst_pressed = control.burst_pressed();
        let stand_up_gesture = jump_pressed || up_held;
        // Momentum bodies publish support through their ride state. The generic
        // AABB ground cluster can remain false while a body is attached to a
        // chain or block boundary, so body-mode policy must consume the unified
        // support fact rather than privileging one movement model.
        let on_ground = ground.on_ground
            || matches!(
                motion,
                ambition_platformer2d_core::movement::MotionModel::SurfaceMomentum(momentum)
                    if matches!(
                        momentum.state,
                        ae::SurfaceMotion::Riding { .. }
                    )
            );
        let mode = body_mode_state.body_mode;
        // ⛔⛔ A MODE THIS DRIVER DOES NOT OWN MUST SURVIVE IT. The tail of this
        // function resolves Standing-or-Crouching from the stick and writes it
        // UNCONDITIONALLY, so any mode that reaches the tail is deleted one tick
        // after whatever set it. `Climbing` and `MorphBall` escape only because
        // they have arms of their own below; `Submerged` had none, so the
        // Actor's trapdoor put her under the stage and this driver stood her
        // back up on the very next tick — drawn, hittable, gravity restored, and
        // blinking i-frames for a second while she stood on the boards she had
        // just dropped through.
        //
        // The match is EXHAUSTIVE so the next mode added answers the question
        // here rather than in a screenshot.
        match mode {
            // Postures this driver resolves from input, in its tail.
            ae::BodyMode::Standing
            | ae::BodyMode::Crouching
            | ae::BodyMode::Crawling
            | ae::BodyMode::Sliding => {}
            // Modes with their own entry and exit arms further down.
            ae::BodyMode::MorphBall | ae::BodyMode::Climbing => {}
            // A MOVE owns this one end to end: the trapdoor's sink beat sets it
            // and the same move's surfacing beat clears it. Nothing the stick
            // says may end it — the same rule the mid-action guards above state
            // for a dash.
            ae::BodyMode::Submerged => continue,
        }
        let solid = |b: &ae::Block| matches!(b.kind, ae::BlockKind::Solid);
        let climbable_contact_present = env_contact.climbable.is_some();

        // Consume the slot edge once; a missing slot fails closed to `false`.
        let double_tap_down = slot_gestures
            .get_mut(slot)
            .map(|gestures| std::mem::take(&mut gestures.double_tap_down_pending))
            .unwrap_or(false);

        if !down_held {
            jump_state.ladder_drop_through_hold_lock = false;
        }

        // Climbing exits: plain jump / the burst press pushes off, losing contact drops the
        // mode. Jump+Up is handled by movement as a climb-speed boost while keeping the ladder
        // state.
        if mode == ae::BodyMode::Climbing {
            if jump_pressed && down_held {
                jump_state.ladder_drop_through_timer = ae::movement::ONE_WAY_DROP_THROUGH_GRACE;
                let _ = ae::try_change_body_mode_clusters(
                    &mut kinematics,
                    base_size,
                    &forms,
                    &mut body_mode_state,
                    ae::BodyMode::Standing,
                    &*collision,
                    gravity_dir,
                    solid,
                );
                continue;
            }
            let exit_via_jump = jump_pressed && !up_held;
            let exit_via_burst = burst_pressed;
            let exit_via_lost_contact = !climbable_contact_present;
            if exit_via_jump || exit_via_burst || exit_via_lost_contact {
                let _ = ae::try_change_body_mode_clusters(
                    &mut kinematics,
                    base_size,
                    &forms,
                    &mut body_mode_state,
                    ae::BodyMode::Standing,
                    &*collision,
                    gravity_dir,
                    solid,
                );
                continue;
            }
            // Otherwise stay Climbing — engine drives motion through
            // integrate_climb. No body-mode change this frame.
            continue;
        }

        // Climbing entry: resolve input to the controlled body's local frame,
        // then project that local intent onto the climbable's authored axis. The
        // engine's current climbables are vertical world-space spans, so the
        // authored climb axis is world Y for now. A downward climb input is gated
        // to NOT trigger climbing while grounded (so a floor-down press stays a
        // crouch); an upward climb input can engage from grounded as a "step onto
        // the ladder from below" gesture.
        // While flying, holding a climb direction is "fly", not "grab the ladder"
        // — flight suppresses ladder auto-climb so you can fly past / over a
        // ladder without snapping onto it. (Land or disable flight to climb.)
        // Down + Jump releases a ladder. Do not attach on the release tick.
        let climb_initiator = climb_axis_held && !(climb_axis_down && on_ground)
            && !(down_held && jump_pressed);
        if abilities.abilities.climb
            && climbable_contact_present
            && climb_initiator
            && !flight.fly_enabled
            && jump_state.ladder_drop_through_timer <= 0.0
            && !jump_state.ladder_drop_through_hold_lock
            && mode != ae::BodyMode::MorphBall
        {
            let _ = ae::try_change_body_mode_clusters(
                &mut kinematics,
                base_size,
                &forms,
                &mut body_mode_state,
                ae::BodyMode::Climbing,
                &*collision,
                gravity_dir,
                solid,
            );
            continue;
        }
        if in_water {
            continue;
        }

        // MorphBall has the smallest AABB. Exiting it means re-checking
        // overhead clearance; sourcing the exit input from `jump_pressed`
        // mirrors how a player would naturally try to "stand up" out of
        // the ball. Up-pressed (a tap, not held) is also accepted as the
        // unmorph gesture so keyboards that bind Up to a different
        // physical key can still escape the ball without committing to a
        // jump arc.
        if mode == ae::BodyMode::MorphBall {
            if stand_up_gesture {
                let _ = ae::try_change_body_mode_clusters(
                    &mut kinematics,
                    base_size,
                    &forms,
                    &mut body_mode_state,
                    ae::BodyMode::Standing,
                    &*collision,
                    gravity_dir,
                    solid,
                );
            }
            continue;
        }

        // Double-tap-down on the ground from Standing or Crouching curls
        // into MorphBall — only if this body can morph.
        if abilities.abilities.morph && on_ground && double_tap_down {
            let _ = ae::try_change_body_mode_clusters(
                &mut kinematics,
                base_size,
                &forms,
                &mut body_mode_state,
                ae::BodyMode::MorphBall,
                &*collision,
                gravity_dir,
                solid,
            );
            continue;
        }

        // Crouch only if this body can crouch; otherwise it stays Standing.
        //
        // ⛔⛤ **LEAVING THE GROUND DOES NOT STAND YOU UP — 2026-09-21.** The
        // ground test used to gate the whole crouch, so a crouched body that
        // walked off a ledge with DOWN still held grew back to full height in
        // mid-air. Measured in Mary-O world 1-2: grown and crouched she is 32
        // tall, and on the first airborne tick she was `Standing` at 64 — the
        // taller body then caught the platform edge she was stepping off and
        // shoved her back onto it, which reads as "she refuses to walk off".
        //
        // ⭐ THE ART ALREADY EXPECTED THIS STATE. Sheets author a `crouch_jump`
        // row — *"Crouching and airborne"* — so presentation had a pose the
        // mechanics could never enter.
        //
        // ⚠ ENTERING a crouch still requires the ground: a STANDING body that
        // presses down in mid-air does not shrink, because holding down in the
        // air is fast-fall in the platform fighter and a mid-air hurtbox change
        // is a different feature that nobody asked for. Only the CARRY across
        // the transition changes, which is the SMB rule — walk off a ledge
        // ducking and you are still ducking. Releasing down stands you up, and
        // that expansion is still clearance-tested by
        // `try_change_body_mode_clusters`, so this cannot push a body through a
        // ceiling.
        let carries_its_crouch = mode == ae::BodyMode::Crouching;
        let target = if abilities.abilities.crouch && down_held && (on_ground || carries_its_crouch) {
            ae::BodyMode::Crouching
        } else {
            ae::BodyMode::Standing
        };

        if mode == target {
            continue;
        }

        let _ = ae::try_change_body_mode_clusters(
            &mut kinematics,
            base_size,
            &forms,
            &mut body_mode_state,
            target,
            &*collision,
            gravity_dir,
            solid,
        );
    }
}

#[cfg(test)]
mod tests;
