//! Shared movement step for every controllable body.
//! Callers resolve input and tuning; this seam applies body-generic hitlag and out-of-play rules
//! before dispatching to the movement kernel.

use ambition_platformer2d_core as ae;

use super::BodyCombat;

/// What the published facts of a body say about its step this tick. The driver
/// of each road reads them from the entity, because the step takes clusters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BodyCondition {
    /// `BodyMotionFacts::tumbling`, of the last step. The post-hit gate reads
    /// it, so that it does not delete a falling body's tech press.
    pub tumbling: bool,
    /// The participant rules removed this body from play: its death window is
    /// open (ADR 0033).
    pub out_of_play: bool,
    /// Something else has this body's pose (`ae::PoseOwnedExternally`): a
    /// saddle, a grab, a scripted transit. The step still runs, and the body
    /// does not drive itself or land.
    pub pose_owned_externally: bool,
}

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
    mut ctx: ae::MotionStepContext<'_>,
) -> ae::MotionStepResult {
    // SOMETHING ELSE OWNS THIS BODY'S POSE — a saddle, a lift, a grab.
    //
    // ⛔⛔ NOT THE SAME THING AS `out_of_play`. The out-of-play arm halts
    // velocity and zeroes `dt`. A held body is not dead: a rider steers its
    // mount and swings from the saddle, so its combat and action controls keep
    // working. What it must NOT do is drive itself, because a jump or a dodge
    // consumed here changes state that the external constraint cannot undo: a
    // snap fixes a position, not a spent double-jump. The kernel reads the same
    // field of the context, and keeps the pending launch staged.
    if ctx.pose_owned_externally {
        // ⛔ THE UNDAMPED STICK GOES TOO. Edge detection compares this tick's
        // stick against last tick's, so leaving it live would hand a rider who
        // simply HELD a direction through a ride a fresh press the moment they
        // got off — the same trap `undamped_axes`' own note describes.
        ctx.input.axes = Default::default();
        ctx.input.undamped_axes = None;
        ctx.input.movement = Default::default();
    }
    if let ae::movement::MotionModel::AxisSwept(axis) = model {
        axis.params = axis_tuning.axis_swept_params();
        axis.params.locomotion.scale_speed(combat.move_speed_scale());
        axis.params.locomotion.apply_effects(clusters.effects);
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
