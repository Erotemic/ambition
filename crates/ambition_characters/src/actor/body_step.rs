//! Shared movement step for every controllable body.
//! Callers resolve input and tuning; this seam applies body-generic hitlag and out-of-play rules
//! before dispatching to the movement kernel.

use ambition_platformer2d_core as ae;

use super::BodyCombat;

/// Step one body through the movement kernel with shared hitlag and out-of-play handling.
/// Axis tuning is refreshed here so refresh and integration cannot diverge between body roads.
pub fn step_body(
    model: &mut ae::movement::MotionModel,
    clusters: &mut ae::BodyClustersMut<'_>,
    // MUTABLE because the automatic displacement is BANKED here: hitlag is the
    // only place that knows the freeze is running, and the step after it is the
    // only place that knows it just lifted.
    combat: &mut BodyCombat,
    axis_tuning: &ae::MovementTuning,
    // Out-of-play is enforced here so controller-specific roads cannot define different dead-body motion.
    out_of_play: bool,
    // SOMETHING ELSE OWNS THIS BODY'S POSE — a saddle, a lift, a grab.
    //
    // ⛔⛔ NOT THE SAME THING AS `out_of_play`, AND NOT ROUTED THROUGH IT. The
    // out-of-play arm halts velocity, zeroes `dt` and leans on a control hold
    // having already neutralised a dead body's input. A held body is not dead:
    // a rider steers its mount and swings from the saddle, so its combat and
    // action controls must keep working. What it must NOT do is drive itself.
    //
    // ⭐ SO THIS TAKES THE LOCOMOTION AND LEAVES EVERYTHING ELSE. The stick is
    // zeroed and the movement verbs are cleared, because a jump or a dodge
    // consumed here changes state the external constraint CANNOT undo — a snap
    // fixes a position, not a spent double-jump or an armed dodge. Position is
    // the constraint's to own and it is welcome to it.
    pose_owned_externally: bool,
    mut ctx: ae::MotionStepContext<'_>,
) -> ae::MotionStepResult {
    if pose_owned_externally {
        // ⛔ THE UNDAMPED STICK GOES TOO. Edge detection compares this tick's
        // stick against last tick's, so leaving it live would hand a rider who
        // simply HELD a direction through a ride a fresh press the moment they
        // got off — the same trap `undamped_axes`' own note describes.
        ctx.input.axes = Default::default();
        ctx.input.undamped_axes = None;
        ctx.input.movement = Default::default();
        // ⛔⛔ AND THE KERNEL IS TOLD, because zeroing the STICK is not the same
        // as saying who owns DISPLACEMENT. Without this the kernel drains the
        // pending launch and writes knockback into `vel` that the external
        // constraint overwrites with zero on the same tick: measured on the
        // pirate's shark, a launch strong enough to end the ride put him off the
        // saddle at zero velocity, because the saddle pin runs after the step.
        // The launch now stays staged until a tick nobody else owns the pose.
        ctx.pose_owned_externally = true;
    }
    if let ae::movement::MotionModel::AxisSwept(axis) = model {
        axis.params = axis_tuning.axis_swept_params();
        axis.params.locomotion.scale_speed(combat.move_speed_scale());
        // The input gate strips a press made in a hit's lock. A press buffered
        // before the hit would outlive it (hitlag stops the buffer's clock) and
        // dodge or jump out of the stun, so the lock drops it.
        if combat.hit_lock_timer() > 0.0 {
            axis.state.buffer_burst = 0.0;
            axis.state.buffer_jump = 0.0;
            axis.state.buffer_blink = 0.0;
        }
    }
    // Clear retained velocity while out of play so it cannot be spent after respawn or reset.
    if out_of_play {
        ae::movement::halt_body(clusters.kinematics);
        ctx.dt = 0.0;
        return ae::step_motion(model, clusters, ctx);
    }
    if combat.is_held_in_place() {
        // Paralyzed or buried: held where it is, no step, no SDI. A
        // paralysis's velocity and staged launch wait for the end of it, as
        // they wait for a freeze; a burial dropped its hit's launch.
        ctx.dt = 0.0;
        return ae::step_motion(model, clusters, ctx);
    }
    if combat.crumple_collapse_owed {
        // The sag is over: the body falls prone, or stands back up when it
        // has no floor game. Announced as the knockdown it is, so its
        // readers (sound, pose, brains) need no crumple of their own.
        combat.crumple_collapse_owed = false;
        let collapsed = match model {
            ae::movement::MotionModel::AxisSwept(axis) => {
                ae::movement::knockdown::collapse_into_knockdown(&mut axis.state, axis.params)
            }
            _ => false,
        };
        if collapsed {
            ae::movement::pin_body_in_place(clusters.kinematics);
            let mut result = ae::step_motion(model, clusters, ctx);
            result.events.operations.push(ae::movement::MovementOp::Knockdown);
            return result;
        }
    }
    if combat.is_in_hitlag() {
        // SDI is allowed during hitlag, but `step_motion` does not sweep when
        // `dt == 0`; sweep the displacement here so it cannot enter geometry.
        ae::movement::shift_frozen_body(
            ctx.world,
            clusters.kinematics,
            ae::hit_response::smash_di_shift(
                ctx.input.axes.vec(),
                ctx.frame.down(),
                axis_tuning.sdi_step * combat.hitlag_sdi_scale.unwrap_or(0.0),
            ),
        );
        // Bank the automatic displacement while the freeze runs; it is spent
        // below, on the first step after it lifts.
        combat.asdi_owed = true;
        ctx.dt = 0.0;
    } else if combat.asdi_owed {
        // AUTOMATIC SDI — one displacement per HIT, in whatever direction the
        // stick is held now. Paid HERE, on the far side of the freeze, because
        // the defender has the whole of it to choose; paid at the start it
        // would be indistinguishable from one more SDI tick.
        //
        // Swept like the SDI shift for the same reason: a displacement applied
        // straight to the position could put a body inside geometry.
        combat.asdi_owed = false;
        ae::movement::shift_frozen_body(
            ctx.world,
            clusters.kinematics,
            ae::hit_response::smash_di_shift(
                ctx.input.axes.vec(),
                ctx.frame.down(),
                axis_tuning.asdi_step * combat.hitlag_sdi_scale.take().unwrap_or(0.0),
            ),
        );
    }
    ae::step_motion(model, clusters, ctx)
}

#[cfg(test)]
mod tests;
