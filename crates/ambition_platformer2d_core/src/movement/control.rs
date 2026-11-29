use crate::world::World;

use super::events::FrameEvents;
use super::input::InputState;
use super::ops::MovementOp;
use super::tuning::AxisSweptParams;
use crate::MotionFrame;

/// Drive the blink hold / aim / release lifecycle: arm on press
/// when the cooldown has cleared, enter precision-aim after the hold
/// threshold (precision_blink ability required), update the aim
/// offset from stick input, and complete the blink on release.
/// The hold/aim lifecycle is axis-policy maneuver state (`state.blink_*`);
/// only the recharge cooldown lives on the shared blink cluster.
#[allow(clippy::too_many_arguments)]
pub fn handle_blink_clusters(
    world: &World,
    kinematics: &mut crate::body_clusters::BodyKinematics,
    abilities: &crate::body_clusters::BodyAbilities,
    blink: &mut crate::body_clusters::BodyBlinkState,
    state: &mut crate::movement::AxisManeuverState,
    input: InputState,
    dt: f32,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    events: &mut FrameEvents,
) {
    // "Forward along facing" is a LOCAL-side direction; every world-space
    // default derived from it must go through the body frame (fable review
    // §B9 — the world-X fallback broke sideways gravity).
    let facing_aim_offset = kinematics.material.orthogonal().x_axis * (tuning.abilities.blink_distance * kinematics.facing);

    if !abilities.abilities.blink {
        state.blink_hold_active = false;
        state.blink_aiming = false;
        state.blink_release_pending = false;
        state.blink_hold_timer = 0.0;
        state.blink_aim_offset = facing_aim_offset;
        return;
    }

    // A release still owed its blink is not restarted by a new press.
    if (input.blink_pressed() || (input.blink_held() && !state.blink_hold_active))
        && blink.cooldown <= 0.0
        && !state.blink_release_pending
    {
        state.blink_hold_active = true;
        state.blink_hold_timer = 0.0;
        state.blink_aiming = false;
        state.blink_aim_offset = facing_aim_offset;
    }

    let control_dt = dt.min(1.0 / 20.0);
    // A released short blink keeps preparing until it has had its minimum.
    if state.blink_hold_active && state.blink_release_pending {
        state.blink_hold_timer += control_dt;
    }
    if state.blink_hold_active && input.blink_held() {
        state.blink_hold_timer += control_dt;
        if abilities.abilities.precision_blink
            && state.blink_hold_timer >= tuning.abilities.blink_hold_threshold
        {
            state.blink_aiming = true;
        }
        if state.blink_aiming {
            // Precision steer in WORLD space, already resolved through the AIM
            // frame mode at the seam (screen-directed by default), so the cursor
            // moves the way the stick points ON SCREEN at any gravity.
            let aim_input = input.blink_aim_step.vec();
            if aim_input.length_squared() > 0.01 {
                state.blink_aim_offset +=
                    aim_input * (tuning.abilities.precision_blink_aim_speed * control_dt);
            }
        }
    }

    if !abilities.abilities.unrestricted_blink {
        state.blink_aim_offset = state.blink_aim_offset
            .clamp_length_max(tuning.abilities.precision_blink_distance);
    }

    // One press-hold-release (Q179): the release asks for the blink, with
    // the stick as it is then, and it comes once the hold has had its least
    // preparation (`blink_min_preparation`). An aimed blink has had more.
    if state.blink_hold_active && input.blink_released() && !state.blink_release_pending {
        state.blink_release_pending = true;
        state.blink_pending_dir = input.blink_quick_dir.0;
    }
    if state.blink_hold_active
        && state.blink_release_pending
        && (state.blink_aiming || state.blink_hold_timer >= tuning.abilities.blink_min_preparation)
    {
        // Quick blink direction in WORLD space, resolved through the MOVEMENT
        // frame mode at the seam (locomotion-framed). Zero stick → forward
        // along facing, which lives on the body's local side axis.
        let fallback = kinematics.material.orthogonal().x_axis * kinematics.facing;
        let aim = state.blink_pending_dir.normalize_or(fallback);
        let precision = state.blink_aiming && abilities.abilities.precision_blink;
        let from = kinematics.pos;
        let to = if precision {
            super::blink::blink_destination_to_point_clusters(
                world,
                kinematics,
                abilities,
                kinematics.pos + state.blink_aim_offset,
            )
        } else {
            super::blink::blink_destination_clusters(
                world,
                kinematics,
                abilities,
                aim,
                tuning.abilities.blink_distance,
            )
        };
        if (to - from).length_squared() <= 1.0e-10 {
            state.blink_hold_active = false;
            state.blink_aiming = false;
            state.blink_release_pending = false;
            state.blink_hold_timer = 0.0;
            state.blink_aim_offset = facing_aim_offset;
            return;
        }
        super::blink::complete_blink_clusters(
            kinematics,
            blink,
            state,
            from,
            to,
            precision,
            frame,
            tuning,
            events,
        );
    }

    if state.blink_hold_active && !input.blink_held() && !input.blink_released() && !state.blink_release_pending {
        state.blink_hold_active = false;
        state.blink_aiming = false;
        state.blink_hold_timer = 0.0;
        state.blink_aim_offset = facing_aim_offset;
    }
}

/// Cluster-ref attack handler used by `update_player_control_with_clusters`.
///
/// Pogo (the dedicated button AND the air down-attack) is owned by the moveset down-air: the
/// resolved-hit pogo technique for body victims and `pogo_moveset_off_world_orbs` for genuine
/// world `PogoOrb` blocks, both bouncing gravity-relatively off the move's real hitbox. The
/// engine here only applies the slash recoil + records the combo op for a plain melee press.
pub fn handle_attacks_clusters(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    abilities: &crate::body_clusters::BodyAbilities,
    input: InputState,
    tuning: AxisSweptParams,
    attack_from_run: bool,
    events: &mut FrameEvents,
) {
    if !abilities.abilities.attack {
        return;
    }
    if input.attack_pressed {
        events.attack_from_run = attack_from_run;
        kinematics.vel -= kinematics.material.orthogonal().x_axis * (kinematics.facing * tuning.abilities.slash_recoil);
        events.operations.push(MovementOp::Slash);
    }
}
