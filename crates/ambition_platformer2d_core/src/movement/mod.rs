//! One trusted, frame-aware movement kernel with swappable physics policies.
//!
//! [`step_motion`] is the ONLY movement entry. Every movable body carries one
//! explicit [`MotionModel`], and every policy receives the same immutable
//! [`MotionFrame`] resolved once by the environment from a reference basis and
//! separately retained gravity and external acceleration contributions for that
//! body tick. The active frame
//! is environmental state: it is neither authored into model parameters nor
//! cached in model-private runtime state, and every directional quantity
//! crossing this boundary carries its frame in its type (see
//! [`InputState`]).
//!
//! Axis-swept action-platformer movement, [`surface momentum`](SurfaceMotion),
//! and the [`adhesive crawler`](CrawlerState) are sibling implementations. They
//! own different private state and contact logic, but they share one body-state
//! authority, one typed local-input contract, one world context, one frame, and
//! one deterministic dispatch seam. The phase-level axis functions below are
//! kernel-private implementation vocabulary — production integration calls
//! [`step_motion`], never an individual solver arm.

use crate::world::World;
use crate::MotionFrame;

mod righting;
#[cfg(test)]
mod righting_tests;
pub use righting::admit_body_righting;

mod abilities;
mod adhesive_crawler;
mod authority;
mod blink;
mod line_teleport;
pub use line_teleport::blink_target;
pub mod body_contact;
pub(crate) mod collision;
pub mod containment;
mod control;
mod events;
mod facts;
mod input;
mod integration;
mod grounded_path;
pub(crate) mod paired_support;
pub(crate) use integration::DROP_THROUGH_DESCEND;
mod custom;
mod kernel;
mod settled;
pub mod knockdown;
mod model;
mod ops;
mod player;
pub mod recovery;
mod simulation;
mod support_frame;
pub(crate) mod surface_momentum;
mod tuning;

pub use adhesive_crawler::{AdhesiveCrawlerMotion, CrawlAttachment, CrawlerParams, CrawlerState};
pub use surface_momentum::{
    ground_ends_ahead, sweep_ball, sweep_ball_in_lane, BallHit, DepthOcclusions, MomentumParams, OcclusionSpan, RouteDeparture, SurfaceMotion, SurfaceRef,
};

pub use abilities::{
    resolve_burst_maneuver, DashStyle, resolve_shield, spend_out_of_shield, BurstManeuver, OutOfShieldAction,
    OutOfShieldGate,
};
pub use blink::{BlinkIntent, blink_destination_clusters, blink_destination_to_point_clusters, swept_blink_arrival};
pub use body_contact::{BodyContact, touches_body_side, constrain_motion, BodyContactBlocker, BodyContactField};
// The ONE hazard-touch rule, exported so external observers apply the SAME
// predicate the kernel applies — never a duplicated near-copy.
pub use authority::{
    arrive_body_in_room, carry_body, constrain_body_pose, prepare_body_materialization, prepare_body_pose, prepare_body_translation, PreparedBodyPose, PreparedBodyMaterialization, halt_body, pin_body_in_place, propel_object, reconcile_transit,
    shift_frozen_body, transit_body, restore_body_pose, ArrivalMomentum, TransitVelocity,
};
pub use collision::{hazard_contact_on_path, touching_hazard_aabb, touching_rebound_aabb};
pub use events::{AirborneArc, BlinkEvent, BodyFrameOutput, BodyReset, BodyStepStamp, ChartChange, FrameEvents, GroundContactTransition, ResetCause, StepContacts};
pub use facts::{claim_pose_hold, claim_pose_hold_on, release_pose_hold, release_pose_hold_on, BodyMotionFacts, LedgeFacts, PoseHold, PoseOwnedExternally};
pub use input::{ActionEdges, ActionKey, Edge, InputState, MovementAction};
/// Screen-vertical input → gravity-relative "descend" intent (the vertical
/// sibling of the run-axis transform). Every crouch/pogo/drop-through/fast-fall
/// gate and gravity-relative vertical movement reads input through this so a
/// gravity flip moves them all together. See its doc for the convention.
pub use integration::gravity_descend;
/// The canonical "launch at `speed` opposite `gravity_dir`" velocity primitive
/// shared by jump, wall-kick, and pogo so a gravity flip moves them all. Any
/// pogo/jump impulse outside the engine (e.g. the sandbox attack path) MUST go
/// through this instead of a hardcoded `vel.y = -speed`.
pub use integration::set_jump_velocity;
/// The actor-generic normal-mode physics SPINE: gravity-relative gravity, run,
/// fast-fall/glide gates, and the fall cap. The player feeds it its rich ability
/// clusters; enemies/NPCs feed it [`NormalSpineCtx::bare`] + per-actor tuning, so
/// every actor falls + runs through the SAME core (the non-player-centric seam).
pub use integration::{integrate_normal_spine, NormalSpineCtx};
/// How much of a flyline's lift the winch reels at full rate before easing off.
/// Published so the technique that AUTHORS a lift can solve for the rate that
/// still travels the authored distance — one profile, one place.
pub use integration::{winch_rate_for, WIRE_CRUISE_FRAC};
pub use kernel::{step_motion, MotionStepContext, MotionStepResult, SupportFact};
pub use settled::{SettledMotion, SettledMotionStatus};
pub use kernel::{KernelBody, KernelEntry, KernelTurn, MotionKernel, MotionKernels};
pub use custom::{CustomMotion, KernelBytes, KernelTraits, MotionKernelId, KERNEL_BYTES};
pub use model::{
    catch_the_grapple, catch_the_wire, coast_displacement, cut_the_wire, footstool_victim, knock_off_ledge, let_go_of_the_wire, switch_motion_model,
    AirDodgeAim, AxisManeuverState, AxisSweptMotion, BlinkHold, BodySpawnShape, Evade, MotionModel, MotionModelKind, MotionModelSpec, WallHold,
    GrappleRope, PhasedJumpState, SurfaceMomentumMotion, WireState,
};
pub use ops::MovementOp;
pub use player::{default_player_body_size, DEFAULT_PLAYER_BODY_HEIGHT, DEFAULT_PLAYER_BODY_WIDTH};
pub use tuning::{
    ActiveMovementTuning, AxisHorizontalLaw, AxisJumpLaw, AxisLocomotion, AxisSweptParams, Balance,
    MechanicalDomain, MechanicalEditAdmission, MechanicalEditSet, PendingMechanicalEdits,
    FlightTuning, FootstoolTuning, GaitTuning, LedgeMomentumTuning, MomentumHorizontalTuning, MovementTuning,
    OutOfShield, ParryTiming, PhasedGravityJumpTuning, ShieldTuning, SquatDecidedJumpTuning,
    TraversalAbilityTuning,
    AIR_ACCEL, AIR_DODGE_ENDLAG, AIR_DODGE_SPEED, AIR_DODGE_TIME, AIR_FRICTION, AIR_JUMPS,
    BLINK_COOLDOWN, BLINK_DISTANCE, BLINK_GRACE_TIME, BLINK_HOLD_THRESHOLD, BLINK_MIN_PREPARATION,
    BLINK_MAX_DOWNWARD_SPEED, COYOTE_TIME, DASH_BUFFER, DASH_COOLDOWN, DASH_SPEED, DASH_TIME,
    DEFAULT_AXIS_SWEPT_PARAMS, DEFAULT_GRAVITY_DIR, DEFAULT_TUNING, DODGE_ROLL_COOLDOWN,
    DODGE_ROLL_ENDLAG, DODGE_ROLL_SPEED, DODGE_ROLL_TIME, DOUBLE_JUMP_SPEED, FAST_FALL_ACCEL,
    FAST_FALL_SPEED, FLIGHT_ACCEL, FLIGHT_DRAG, FLIGHT_HOVER_HZ, FLIGHT_HOVER_SPEED,
    FLIGHT_TERMINAL_SPEED, GLIDE_AIR_ACCEL, GLIDE_FALL_SPEED, GRAVITY, GROUND_FRICTION,
    JUMP_BUFFER, JUMP_SPEED, MAX_FALL_SPEED, MAX_RUN_SPEED, ONE_WAY_DROP_THROUGH_GRACE,
    PARRY_WINDOW_TIME, POGO_SPEED, PRECISION_BLINK_AIM_SPEED, PRECISION_BLINK_DISTANCE,
    PRECISION_BLINK_MAX_DOWNWARD_SPEED, RUN_ACCEL, RUN_COMMIT_FRAC, SLASH_RECOIL, SPOT_DODGE_STICK,
    SPOT_DODGE_TIME, WALL_CLIMB_SPEED, WALL_JUMP_X, WALL_SLIDE_SPEED,
};


/// Frame-explicit axis-swept control phase — kernel-private. The current
/// acceleration frame is supplied by the environment, never read from or
/// written into model parameters. `state` is the axis policy's model-private
/// maneuver state ([`AxisManeuverState`]), threaded from the active
/// [`AxisSweptMotion`] variant.
pub(crate) fn update_body_control_in_frame(
    world: &World,
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    state: &mut AxisManeuverState,
    input: InputState,
    facing_intent: f32,
    control_dt: f32,
    // The body's action interval, which the floor game progresses on.
    action_dt: f32,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    // Somebody else owns this body's pose — see `PoseOwnedExternally`.
    pose_owned_externally: bool,
) -> FrameEvents {
    let mut events = FrameEvents::default();

    // Reset on edge press: the body only FLAGS the request; the body's owner
    // applies its reset policy (respawn for the home body, damage/ignore for
    // an actor).
    if input.reset_pressed && clusters.abilities.abilities.reset {
        events.reset = Some(ResetCause::Requested);
        return events;
    }

    // A floor recovery ends when another owner takes the body's pose (ACT3):
    // the captor's hold moves it now, and the recovery's travel and lock must
    // not resume at the release.
    if pose_owned_externally {
        knockdown::interrupt_recovery(state);
    }

    // Resolve tumble/knockdown/tech/getup in the control phase before any
    // maneuver reads input. These states suppress control, not integration.
    let input = knockdown::tick_knockdown(
        clusters.kinematics,
        state,
        clusters.ground,
        clusters.wall,
        input,
        control_dt,
        action_dt,
        frame,
        &tuning.abilities.floor_recovery,
        &mut events,
    );

    // Guard + down on a one-way surface is the PLATFORM DROP, so the evade has
    // to stand down and let it through — see `platform_drop_requested`, which
    // the simulation phase asks again to perform the drop itself.
    let platform_drop = integration::platform_drop_requested(
        world,
        clusters.kinematics,
        clusters.ground,
        input,
        frame,
        tuning,
    );

    abilities::apply_intent(
        clusters.kinematics,
        clusters.ground,
        clusters.flight,
        state,
        clusters.abilities,
        input,
        facing_intent,
        tuning,
        clusters.shield,
        clusters.dodge,
        platform_drop,
        clusters.env_contact.water.is_some(),
        frame,
    );

    abilities::apply_fly_toggle(
        clusters.flight,
        state,
        clusters.abilities,
        input,
        &mut events,
    );

    // Blink hold / aim / release + melee + pogo dispatch.
    let was_hanging = state.ledge_grab.is_some();
    control::handle_blink_clusters(
        world,
        clusters.kinematics,
        clusters.abilities,
        clusters.blink,
        state,
        input,
        control_dt,
        frame,
        tuning,
        &mut events,
    );
    if was_hanging && state.ledge_grab.is_none() {
        // The blink let go of the ledge.
        clusters.wall.on_wall = false;
        clusters.ledge.release_cooldown =
            clusters.ledge.release_cooldown.max(tuning.abilities.ledge.release_cooldown);
    }
    let attack_from_run = input.attack_pressed
        && state.running
        && clusters.ground.on_ground
        && integration::steers_in_run(
            input.local_axis().x,
            clusters.kinematics.vel.dot(frame.side()),
            tuning.locomotion.dash_deflection,
        );
    control::handle_attacks_clusters(
        clusters.kinematics,
        clusters.abilities,
        input,
        tuning,
        attack_from_run,
        &mut events,
    );

    // ⛔⛔ A CONSTRAINED BODY DOES NOT SPEND A BUFFERED MANEUVER, and the buffer
    // is why clearing this tick's verbs was not enough. `step_body` zeroes the
    // stick and the movement verbs before the kernel sees them — but an evade
    // and a dash are spent out of `AxisManeuverState::buffer_burst`, which is a
    // press made EARLIER that stays spendable, so a press made on the floor a
    // moment before the saddle took the body was still spent inside it.
    // Measured on the pirate's shark: guard and a direction held through the
    // ride, and the air dodge went on MOUNTED TICK 2, airborne, at the exact
    // cost `step_body`'s own comment says this rule exists to prevent — a snap
    // fixes a position, not a spent evade.
    //
    // ⛔ FORBIDDEN, NOT ERASED. The buffer is input memory; dropping it would
    // swallow a press the player made and is entitled to have honoured the tick
    // the constraint lets go. This refuses the SPEND and leaves the window to
    // expire on its own clock, which is what an unspendable press does
    // everywhere else.
    //
    // ⭐ THE GUARD AND THE JUMP RELEASE STILL RUN. Raising a shield spends
    // nothing, and a rider swinging from the saddle is the whole point of the
    // marker not being `out_of_play`.
    //
    // A hang is such a constraint too: the ledge holds the body, so a dash or an
    // air dodge there moved nothing and was still paid for.
    if !pose_owned_externally && state.ledge_grab.is_none() {
        abilities::apply_dodge(
            clusters.kinematics,
            clusters.dodge,
            state,
            clusters.effects,
            clusters.ground,
            clusters.abilities,
            input,
            frame,
            tuning,
            &mut events,
        );

        abilities::apply_dash(
            clusters.kinematics,
            clusters.dash,
            state,
            clusters.abilities,
            input,
            frame,
            tuning,
            &mut events,
        );
    }

    abilities::apply_shield(
        clusters.shield,
        state,
        clusters.ground,
        clusters.abilities,
        input,
        tuning,
        &mut events,
    );

    abilities::apply_jump_release(
        clusters.kinematics,
        state,
        clusters.abilities,
        input,
        frame,
        tuning,
    );

    events
}

/// Frame-explicit axis-swept simulation phase — kernel-private. The same
/// immutable frame reaches every gravity-relative limb.
pub(crate) fn update_body_simulation_in_frame(
    world: &World,
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    state: &mut AxisManeuverState,
    input: InputState,
    raw_dt: f32,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    contact: body_contact::BodyContactField<'_>,
    // See `MotionStepContext::recovery_commitment_outstanding`.
    recovery_commitment_outstanding: bool,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> FrameEvents {
    // §3.1 SweepSample: both endpoints are captured INSIDE the kernel —
    // `prev` at sim-phase entry, `curr` at exit — so any position change
    // outside this window (blink in the control phase, respawn policy after
    // this returns, portal/room/scripted teleports in other systems) is
    // excluded from the motion record BY CONSTRUCTION. Early returns still
    // pass through the write below (a zero-dt tick records a zero-length
    // segment, never a stale one).
    let entry_pos = clusters.kinematics.pos;
    let entry_vel = clusters.kinematics.vel;
    let entry_material = clusters.kinematics.material;
    let mut travel = None;
    let (mut events, reach) = update_body_simulation_inner(
        world,
        clusters,
        state,
        input,
        raw_dt,
        frame,
        tuning,
        contact,
        recovery_commitment_outstanding,
        admission,
        &mut travel,
    );
    // The box this arm sweeps is the body's box turned to the frame's DOWN
    // (`aabb_oriented(frame.down())` in every collision of the step).
    let step_half = kernel::write_sweep_sample(clusters, (entry_pos, entry_vel, entry_material), frame.down(),
        crate::frame::thread::step_window(admission));
    if let (Some((start, travel, turn)), Some(sample)) = (travel, clusters.sweep.as_deref_mut()) {
        if start == sample.prev && travel.line(sample.prev, sample.curr).is_ok() {
            sample.travel = travel;
            sample.turn = turn;
        }
    }

    // Hazard / out-of-bounds gate — body flags the cause; the owner applies its policy.
    //
    // ⛔ AFTER THE SAMPLE WRITE, AND THAT ORDER IS THE CONTRACT. The gate reads
    // the tick's travelled path, so running it inside the inner step — where it
    // used to live — read the PREVIOUS tick's segment, and on the first tick a
    // zero-length default. The other two policy arms already write their sample
    // immediately before calling the gate; this arm captures its endpoints out
    // here, so the gate has to be out here too.
    //
    // ⛔⛔ AND ONLY ON THE PATHS `SimPhaseReach` NAMES. A zero-dt tick and a
    // drowning are not judged here; a body held on a ledge is (Q43).
    if matches!(reach, SimPhaseReach::Completed | SimPhaseReach::LedgeHeld) {
        kernel::apply_world_hazard_gate(world, clusters, frame, step_half, &mut events);
    }

    events
}

#[allow(clippy::too_many_arguments)]
/// A ROLL ENDS BY STOPPING — it takes back its own push and nothing else.
///
/// Jon, 2026-08-25: *"shield rolls have too much motion to them. They send the
/// character flying across the stage... they probably should stop at the end of
/// the roll."* Measured before the fix: a held guard+direction covered 1339px
/// in three seconds on a stage about 480px wide. The roll itself is only 124px
/// of that — the body then COASTED at the full roll speed for the rest of the
/// cooldown, because the roll set a velocity that nothing ever took back.
///
/// ⛔⛔ IT MAY NOT SIMPLY ZERO `vel`. That was tried, and it erased the
/// knockback of a body struck mid-roll. So the shed is bounded twice: never
/// against the body's current direction of travel, and never more than the
/// speed actually present. A body launched out of its own roll keeps every bit
/// of the launch; a body that merely finished one is left standing.
fn shed_dodge_roll_push(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    state: &mut AxisManeuverState,
    frame: MotionFrame,
) {
    let Evade::Roll { push, .. } = &mut state.evade else { return };
    shed_side_push(kinematics, std::mem::take(push), frame);
}

/// The roll's travel, eased: it leaves fast and glides to a stop, the same
/// distance as the authored speed held for the window. Read as a roll rather
/// than a slide, because the body's speed tells where the roll is in its arc.
///
/// The speed at `u` through the window is `speed * 4/3 * (1 - 0.75 u²)`: 4/3 of
/// the authored speed at the start, 1/3 at the end, and its mean the authored
/// speed. Only the roll's own push is changed, and only while the body's side
/// speed is still exactly that push: a hit or a platform that moved the body
/// keeps its velocity, as `shed_dodge_roll_push` keeps it.
fn ease_dodge_roll_push(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    state: &mut AxisManeuverState,
    frame: MotionFrame,
    window: f32,
    speed: f32,
) {
    let Evade::Roll { left, push, .. } = &mut state.evade else { return };
    if *push == 0.0 || window <= 0.0 {
        return;
    }
    let side = frame.side();
    let along = kinematics.vel.dot(side);
    if along != *push {
        return;
    }
    let u = (1.0 - *left / window).clamp(0.0, 1.0);
    let eased = push.signum() * speed * (4.0 / 3.0) * (1.0 - 0.75 * u * u);
    kinematics.vel += side * (eased - along);
    // Exactly the push, so the shed at the end finds it untouched.
    *push = kinematics.vel.dot(side);
}

/// Run the clock of the evade, and hand it to its recovery when it is spent.
fn run_evade(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    state: &mut AxisManeuverState,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    dt: f32,
) {
    let abilities = &tuning.abilities;
    let spent = |left: f32| (left - dt).max(0.0);
    state.evade = match state.evade {
        Evade::None => return,
        Evade::Roll { left, push, back } => match spent(left) {
            left if left > 0.0 => Evade::Roll { left, push, back },
            _ => {
                shed_dodge_roll_push(kinematics, state, frame);
                Evade::RollRecovery { left: abilities.dodge_roll_endlag, back }
            }
        },
        // ⛔ Not the roll's recovery: a spot dodge covers no distance, and owes
        // its own.
        Evade::Spot { left } => match spent(left) {
            left if left > 0.0 => Evade::Spot { left },
            _ => Evade::SpotRecovery { left: abilities.spot_dodge_endlag },
        },
        Evade::Air { left, push, aim } => {
            // The push runs down evenly to nothing at the window's end. Only
            // what it still holds along its own aim is taken back, never more,
            // so a velocity something else added survives it.
            let mut push = push;
            let speed = push.length();
            let window = abilities.air_dodge_window(aim.is_directional());
            if speed > 0.0 && window > 0.0 {
                let along_push = push / speed;
                let along = kinematics.vel.dot(along_push).max(0.0);
                let shed = (abilities.air_dodge_speed * dt / window).min(along).min(speed);
                kinematics.vel -= along_push * shed;
                push = along_push * (speed - shed);
            }
            match spent(left) {
                left if left > 0.0 => Evade::Air { left, push, aim },
                _ => Evade::AirRecovery { left: abilities.air_dodge_recovery(aim.is_directional()), aim },
            }
        }
        Evade::RollRecovery { left, back } => Evade::RollRecovery { left: spent(left), back },
        Evade::SpotRecovery { left } => Evade::SpotRecovery { left: spent(left) },
        Evade::AirRecovery { left, aim } => Evade::AirRecovery { left: spent(left), aim },
        Evade::LandingLag { left } => Evade::LandingLag { left: spent(left) },
    }
    .lasting();
}

/// Take back `push`, the side speed a maneuver authored, when the body still
/// moves at exactly that speed: see [`shed_dodge_roll_push`]. A floor
/// recovery's roll ends by the same rule.
pub(super) fn shed_side_push(
    kinematics: &mut crate::body_clusters::BodyKinematics,
    push: f32,
    frame: MotionFrame,
) {
    if push == 0.0 {
        return;
    }
    let side = frame.side();
    let along = kinematics.vel.dot(side);
    // ⛔⛤ THE TEST IS EQUALITY, NOT A BOUND, and the difference is a real bug
    // that a bound version shipped: a body rolling right and then launched
    // right at LESS than roll speed passes "same sign, no faster", and shedding
    // would delete that launch. The roll's own push changes only by its easing
    // (`ease_dodge_roll_push`), which keeps the push equal to the side speed it
    // sets; gravity acts along `down`, not `side`, and nothing applies friction
    // to it. So if the side speed is still exactly the push, nothing else has
    // touched it. Any other value means something did.
    //
    // ⭐ THE ASYMMETRY IS DELIBERATE. Failing to shed leaves a body coasting for
    // a few frames; shedding wrongly deletes someone's knockback and reads as a
    // combo that does nothing. So every doubtful case does nothing.
    if (along - push).abs() > 1.0 {
        return;
    }
    kinematics.vel -= side * along;
}

/// The grounded per-tick refresh's answer to
/// [`crate::body_clusters::RecoveryRefresh`]: a body standing on the floor is
/// re-seated UNLESS it is in the middle of a recovery it has already paid for.
pub(super) fn recovery_refresh(
    commitment_outstanding: bool,
) -> crate::body_clusters::RecoveryRefresh {
    if commitment_outstanding {
        crate::body_clusters::RecoveryRefresh::Withheld
    } else {
        crate::body_clusters::RecoveryRefresh::Answered
    }
}

/// Did the simulation phase run to its END this tick, hold the body on a
/// ledge, or short-circuit?
///
/// ⛔ THE HAZARD/OOB GATE RUNS ON `Completed` AND `LedgeHeld` ONLY, AND THAT IS
/// A POPULATION DECISION, not a detail. `update_body_simulation_inner` has
/// short-circuits for a zero-dt tick or drowning.
/// An active ledge grab has its own return. A frozen frame must not judge a body nothing
/// stepped, and a drowning has its own end. A body held on a ledge is in the
/// world, and a hazard beats a ledge hang (Q43, 2026-10-04): spikes under a
/// lip kill the body hanging on it.
///
/// ⚠ The SAMPLE WRITE is deliberately NOT gated on this. It runs on every path,
/// because a zero-dt tick must record a zero-length segment rather than keep a
/// stale one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SimPhaseReach {
    /// The phase ran to its tail: the body was stepped and may be judged.
    Completed,
    /// The active ledge grab held the body this tick. It was not integrated,
    /// and it is judged where it hangs.
    LedgeHeld,
    /// The phase returned early; this tick did not step the body.
    ShortCircuited,
}

/// A FROZEN body (a tick with no time: hitlag) does not move itself, but
/// what it stands on still moves it: a line or a block that moved this tick
/// carries a body that stood on it as it carries it in a stepped tick (the
/// parent-frame carry, [`authority::carry_body`]). A body left behind by its
/// moving support for the length of a hitlag is under it when the hitlag
/// ends, and falls through it (a giant's shoulder that lifts while the
/// player's blow freezes the player).
fn carry_frozen_rider(world: &World, clusters: &mut crate::body_clusters::BodyClustersMut<'_>, frame: MotionFrame,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<(), crate::frame::thread::Refusal> {
    use crate::Vec2;
    let g = frame.down();
    let [start, end] = crate::frame::thread::step_window(admission);
    if !clusters.ground.on_ground {
        let step = support_frame::step_under_a_held_body(world, clusters, frame) * (end - start) as f32;
        if step != 0.0 {
            authority::carry_body(clusters.kinematics, clusters.sweep.as_deref_mut(), frame.side() * step);
        }
        return Ok(());
    }
    let delta = if let Some(line) = crate::walkable_lines::stood_on_material_line(world, clusters.kinematics, g, admission)? {
        line.carry
    } else if let Some((_, contact)) = crate::walkable_lines::material_block_support(world,
        clusters.kinematics, g, crate::collision_semantics::ContactBands::of(clusters.kinematics.material).contact, false, start, admission)? {
        contact.surface_velocity * (end - start) as f32
    } else {
        Vec2::ZERO
    };
    if delta != Vec2::ZERO {
        authority::carry_body(clusters.kinematics, clusters.sweep.as_deref_mut(), delta);
    }
    Ok(())
}

fn update_body_simulation_inner(
    world: &World,
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    state: &mut AxisManeuverState,
    input: InputState,
    raw_dt: f32,
    frame: MotionFrame,
    tuning: AxisSweptParams,
    contact: body_contact::BodyContactField<'_>,
    // See `MotionStepContext::recovery_commitment_outstanding`.
    recovery_commitment_outstanding: bool,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    travel: &mut Option<(crate::Vec2, crate::LinearTravel, Option<crate::SourceTurn>)>,
) -> (FrameEvents, SimPhaseReach) {
    let mut events = FrameEvents::default();
    if raw_dt <= 0.0 {
        if let Err(reason) = carry_frozen_rider(world, clusters, frame, admission) {
            events.motion_refusal = Some(reason);
        }
        return (events, SimPhaseReach::ShortCircuited);
    }
    let dt = raw_dt.min(1.0 / 30.0);

    // Ledge carry on moving geometry, BEFORE anything reads the body's pose.
    //
    // the same rule as the grounded ride, one step earlier in the frame. A body resting on
    // a moving solid is carried by `Block::velocity` down in `integrate_velocity_clusters`; a
    // body HANGING on one cannot be, because the active-hang tick below short-circuits the
    // whole simulation phase and `integrate_velocity_clusters` never runs.
    //
    // Nothing about the rule was player-specific; only its ingredients were, and reading the
    // solid's own velocity off the collision world removes them.
    if let Some(grab) = state.ledge_grab {
        let body = clusters.kinematics.aabb();
        let carry = if crate::ledge_grab::hang_straddles_an_aperture(body, admission) {
            crate::ledge_grab::LedgeCarry::KnockOff
        } else {
            crate::ledge_grab::ledge_carry_for_frame(
                world,
                grab.contact,
                body,
                clusters.kinematics.size(),
                frame.down(),
                tuning.abilities.ledge.max_tilt_deg,
            )
        };
        match carry {
            crate::ledge_grab::LedgeCarry::Stay => {}
            crate::ledge_grab::LedgeCarry::KnockOff => {
                state.ledge_grab = None;
                state.wall_hold = crate::WallHold::None;
                clusters.wall.on_wall = false;
                state.ledge_invuln_timer = 0.0;
                clusters.ledge.release_cooldown = clusters
                    .ledge
                    .release_cooldown
                    .max(tuning.abilities.ledge.knock_off_cooldown);
            }
            crate::ledge_grab::LedgeCarry::Carry(delta) => {
                // Parent-frame carry (ADR 0024 external-constraint authority):
                // the solid moves the grabbed body, and the stored contact moves
                // with it or the next tick re-pins the body to where the ledge
                // used to be.
                authority::carry_body(clusters.kinematics, clusters.sweep.as_deref_mut(), delta);
                if let Some(grab) = state.ledge_grab.as_mut() {
                    grab.contact.anchor += delta;
                    grab.contact.climb_target += delta;
                }
            }
        }
    }

    // Cache water + climbable contact once per tick so movement,
    // jump-buffer, and integration all see the same answer. Also
    // clear a stale ledge grab if the ability is no longer enabled.
    //
    // The box that touches a region is the box the step moves: the body's
    // box turned to the frame's DOWN. The level box found water beside a body
    // in sideways gravity, and missed water under its own end.
    //
    // Water and ladders are met by the body's admitted material: a body
    // through an opening is in the pool, or on the ladder, its far part is in,
    // and not in one behind the entry that only the cut-away part of its root
    // box reaches. A refusal is no answer: the last contacts stand and the
    // refusal is reported.
    let step_box = clusters.kinematics.aabb();
    let regions = !world.water_regions.is_empty() || !world.climbable_regions.is_empty();
    let cut = admission.filter(|a| !a.links.is_empty() && regions)
        .map(|admission| clusters.kinematics.occupied(admission));
    match cut {
        None | Some(Ok(None)) => {
            clusters.env_contact.water = world.water_at(step_box);
            clusters.env_contact.climbable = world.climbable_at(step_box);
        }
        Some(Ok(Some(parts))) => {
            clusters.env_contact.water = world.water_touched(&parts, crate::AabbExt::height(step_box));
            clusters.env_contact.climbable = world.climbable_touched(&parts);
        }
        Some(Err(reason)) => events.motion_refusal = Some(reason),
    }
    if !clusters.abilities.abilities.ledge_grab {
        state.ledge_grab = None;
    }

    // Drowning gate — body flags the cause; the owner applies its policy.
    if clusters.env_contact.water.is_some() && !clusters.abilities.abilities.swim {
        events.reset = Some(ResetCause::Drowned);
        return (events, SimPhaseReach::ShortCircuited);
    }

    // Age maneuver-state timers inline.
    {
        let dec = |v: f32| (v - dt).max(0.0);
        state.buffer_jump = dec(state.buffer_jump);
        state.buffer_burst = dec(state.buffer_burst);
        state.coyote_timer = dec(state.coyote_timer);
        state.drop_through_timer = dec(state.drop_through_timer);
        clusters.jump.ladder_jump_boost = dec(clusters.jump.ladder_jump_boost);
        clusters.jump.ladder_drop_through_timer = dec(clusters.jump.ladder_drop_through_timer);
        clusters.dash.cooldown = dec(clusters.dash.cooldown);
        clusters.blink.cooldown = dec(clusters.blink.cooldown);
        state.blink_grace_timer = dec(state.blink_grace_timer);
        // The body's effects (a move's gravity) run on this clock too: they
        // expire on the tick every other maneuver timer does, and no move has
        // to remember to end one.
        clusters.effects.spend(dt);
        state.held_velocity_timer = dec(state.held_velocity_timer);
        state.rebound_cooldown = dec(state.rebound_cooldown);
        // ⭐⭐ EACH EVADE HANDS OFF TO ITS OWN RECOVERY: "invulnerable" and "committed" become separable states
        // rather than one fused timer, and the gap between them is what a
        // defender reads. Jon, 2026-08-24, asking for a roll that leaves the
        // character *"punishable for a frame or two."*
        //
        // ⛔⛔ AND IT DOES NOT CANCEL THE BODY'S VELOCITY, which this did for
        // about an hour. Two measurements killed that:
        //
        //   1. THE ROLL ALREADY STOPS. Ground friction (7600 px/s²) takes the
        //      530 px/s roll to zero in about four frames — a fifth of the
        //      0.22s window — so the roll travels ~14px and is motionless long
        //      before it ends. There was no persisting velocity to cancel, and
        //      the test written to prove otherwise stayed green with the cancel
        //      removed entirely.
        //   2. IT ATE LAUNCHES. `vel` here is the body's WHOLE velocity, not the
        //      roll's contribution to it, so a fighter struck during a roll had
        //      its knockback erased on the tick the window closed:
        //      `an_up_tilt_launches_much_further_at_a_high_percent` measured a
        //      victim rising 4.5px at 0% and 0.0px at 1427%.
        //
        // ⇒ a maneuver that ends must not reach into a shared velocity it does
        // not own. If a roll ever DOES need to shed its own push, the push has
        // to be tracked separately from whatever else moved the body.
        ease_dodge_roll_push(clusters.kinematics, state, frame, tuning.abilities.dodge_roll_time, tuning.abilities.dodge_roll_speed);
        run_evade(clusters.kinematics, state, frame, tuning, dt);
        // ⭐ THE SAFE HALF OF AN EVADE RUNS DOWN ON ITS OWN. It is armed shorter
        // than the maneuver for a body that has been spamming evades, so a stale
        // roll finishes its travel with the last of it already hittable — which
        // is the entire point of staling.
        state.evade_invuln_timer = dec(state.evade_invuln_timer);
        // THE TURNAROUND runs down here with every other maneuver clock. When
        // it reaches zero the next `apply_intent` flips the facing, because the
        // stick is still asking for it.
        state.turnaround_timer = dec(state.turnaround_timer);
        // ⛔ THE LEDGE'S EXPOSURE RUNS FIRST AND THE INVULN WAITS FOR IT. Ticking
        // both would quietly shorten every earned window by the vulnerability,
        // so a fighter who bought its edge with a long recovery would silently
        // get less than it earned.
        state.ledge_vulnerable_timer = dec(state.ledge_vulnerable_timer);
        if state.ledge_vulnerable_timer <= 0.0 {
            state.ledge_invuln_timer = dec(state.ledge_invuln_timer);
        }
        clusters.dodge.cooldown = dec(clusters.dodge.cooldown);
        // ⭐ DODGE STALING BLEEDS OFF, one evade at a time. A fighter who stops
        // rolling gets the option back; one who keeps rolling never reaches the
        // delay's end, which is the whole mechanic.
        //
        // ⛔ ONE AT A TIME, not "forgive everything after a pause": a window
        // that cleared the whole count would let a fighter roll four times, wait
        // once, and be fully fresh — so recovering would cost the same whether
        // the option had been abused once or ten times.
        // ⛔⛔ AND IT DOES NOT BLEED WHILE THE EVADE IS STILL HAPPENING. The
        // contract in `spend_evade` says the count "only starts coming down once
        // the body actually stops", and this ticked every frame from the moment
        // the evade was ACCEPTED — so a 0.22s roll spent about 18% of Smash's
        // 1.2s forgiveness performing the very maneuver the delay exists to
        // charge for. The existing decay test seeds stale state on an IDLE body,
        // so it never ran an accepted evade through its own maneuver.
        //
        // ⭐ THE MANEUVER CLOCKS, which are the AUTHORED durations since the
        // staling split — not the i-frame clock, which is exactly what a spammed
        // evade shortens. Forgiveness must not speed up because the fighter has
        // been abusing the option.
        //
        // ⛔ ENDLAG IS NOT COUNTED: recovery is what the roll OWES, not part of
        // the evade, and a body in endlag has stopped evading.
        if !state.evade.is_evading()
            && clusters.dodge.evades_recent > 0
            && tuning.abilities.dodge_stale_recovery > 0.0
        {
            clusters.dodge.stale_decay = dec(clusters.dodge.stale_decay);
            if clusters.dodge.stale_decay <= 0.0 {
                clusters.dodge.evades_recent -= 1;
                clusters.dodge.stale_decay = if clusters.dodge.evades_recent > 0 {
                    tuning.abilities.dodge_stale_recovery
                } else {
                    0.0
                };
            }
        }
        clusters.shield.parry_window_timer = dec(clusters.shield.parry_window_timer);
        clusters.shield.absorb_window_timer = dec(clusters.shield.absorb_window_timer);
        clusters.shield.parry_caught_timer = dec(clusters.shield.parry_caught_timer);
        clusters.shield.blow_timer = dec(clusters.shield.blow_timer);
        clusters.shield.drop_lag_timer = dec(clusters.shield.drop_lag_timer);
        if crate::body_clusters::tick_shield_resource(clusters.shield, tuning.abilities.shield, dt)
        {
            events.operations.push(ops::MovementOp::ShieldBreak);
        }
        clusters.ledge.release_cooldown = dec(clusters.ledge.release_cooldown);
        if state.wall_hold.is_held() || clusters.ground.on_ground {
            // Ledge entry only reads whether this sample is still fresh.
            state.pre_wall_vel_age = (state.pre_wall_vel_age + dt)
                .min(crate::ledge_grab::LEDGE_REGRAB_COOLDOWN.next_up());
        }
        // Time NOT spent hanging, which is what the next grab's intangibility is bought
        // with.
        if state.ledge_grab.is_none() {
            let full = tuning.abilities.ledge.catch_protection.map_or(
                crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME,
                |protection| protection.full_after.max(crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME),
            );
            state.time_off_ledge = (state.time_off_ledge + dt).min(full);
        }
        if clusters.ground.on_ground {
            state.coyote_timer = tuning.locomotion.coyote_time;
            // Landing gives the ledge grabs back.
            state.ledge_grabs = 0;
            if state.evade.is_in_the_air() {
                state.evade = Evade::None;
            }
            crate::body_clusters::refresh_movement_resources_clusters(
                clusters.abilities,
                clusters.dash,
                clusters.jump,
                clusters.dodge,
                tuning.locomotion.air_jumps,
                recovery_refresh(recovery_commitment_outstanding),
            );
        }
    }

    // The floor game already ran in the control phase; the simulation half only
    // has to agree about who is holding the controller.
    let input = if knockdown::owns_control(state) {
        InputState::default()
    } else {
        input
    };

    // Active ledge-grab tick. Returns true if it consumed the frame
    // (the rest of the simulation phase short-circuits).
    if crate::ledge_grab::tick_active_ledge_grab_clusters_in_frame(
        clusters,
        state,
        input,
        dt,
        frame,
        tuning,
        &mut events,
    ) {
        events.airborne_arc = AirborneArc::Other;
        return (events, SimPhaseReach::LedgeHeld);
    }

    // Consume the buffered jump (or convert to swim stroke /
    // drop-through / wall-jump / double-jump).
    let ops_before_jump = events.operations.len();
    let on_a_held_wire = state.wire.is_some_and(|wire| wire.held);
    let stood = clusters.ground.on_ground;
    simulation::handle_jump_buffer_clusters(
        world,
        integration::platform_drop_requested(
            world,
            clusters.kinematics,
            clusters.ground,
            input,
            frame,
            tuning,
        ),
        state,
        clusters.env_contact,
        clusters.abilities,
        clusters.body_mode.body_mode,
        clusters.flight.fly_enabled,
        clusters.kinematics,
        clusters.ground,
        clusters.wall,
        clusters.jump,
        input,
        dt,
        frame,
        tuning,
        &mut events,
    );
    if tuning.locomotion.keeps_support_motion && stood && !clusters.ground.on_ground {
        support_frame::leave(clusters.kinematics, clusters.flight, frame);
    }
    // A jump off a grapple's rope leaves with the swing's run, and the swing
    // is the world's momentum, as a fling is: the hands-off stop assist bleeds
    // toward it rather than to zero, or the swing would be gone in five ticks.
    if on_a_held_wire && state.wire.is_none() {
        clusters.flight.carried_run = clusters.kinematics.vel.dot(frame.side());
    }
    // A jump out of a surge ends the burst and keeps its speed: the gravity
    // the burst held off comes back, and the jump carries the dash's speed
    // along the run (the air law keeps speed past the run while the stick
    // holds it).
    if state.dash_timer > 0.0
        && abilities::DashStyle::of(&clusters.abilities.abilities) == abilities::DashStyle::Surge
        && events.operations[ops_before_jump..].iter().any(|op| {
            matches!(op, MovementOp::Jump | MovementOp::DoubleJump | MovementOp::WallJump | MovementOp::Footstool)
        })
    {
        state.dash_timer = 0.0;
    }
    // ⭐ ACT1 step 4, the jump half: a tumble whose control has come back
    // ends on the jump the body SPENT, not on the press. A press the body
    // cannot spend (no air jump left, flying, no jump ability) leaves the
    // tumble, and the knockdown it lands in, alone, as a refused attack does.
    if state.tumble_until_landing
        && state.tumble_timer <= 0.0
        && events.operations[ops_before_jump..].iter().any(|op| {
            matches!(
                op,
                MovementOp::Jump
                    | MovementOp::DoubleJump
                    | MovementOp::WallJump
                    | MovementOp::Footstool
                    | MovementOp::SwimStroke
            )
        })
    {
        state.tumble_until_landing = false;
        state.tech_press_timer = 0.0;
    }

    let travel_from = clusters.kinematics.pos;
    integration::integrate_velocity_clusters(
        world,
        clusters,
        state,
        input,
        dt,
        frame,
        tuning,
        contact,
        recovery_commitment_outstanding,
        &mut events,
        admission,
        travel,
    );

    // Probe for a fresh ledge grab now that the integration step
    // settled the new position. Required for the auto-snap-on-fall
    // recovery path (slow drifts ignore this; fast falls latch).
    crate::ledge_grab::try_start_ledge_grab_clusters_in_frame(
        world,
        clusters,
        state,
        input,
        frame,
        &tuning,
        &mut events,
        admission,
        Some(travel_from),
    );
    if state.ledge_grab.is_some() {
        events.airborne_arc = AirborneArc::Other;
        clusters.flight.frame_run = 0.0;
    }

    (events, SimPhaseReach::Completed)
}

fn dec(value: f32, dt: f32) -> f32 {
    (value - dt).max(0.0)
}

/// Axis-swept implementation arm behind [`step_motion`] — kernel-private. All
/// frame-sensitive control and integration receives the exact same per-tick
/// frame value, and both phases share the SAME model-private maneuver state
/// borrowed from the active [`AxisSweptMotion`] variant.
/// `InputState::control_dt` overrides `raw_dt` for the control phase when
/// positive (so bullet-time slowing gravity does not slow input).
pub(crate) fn update_body_with_frame_clusters(
    world: &World,
    axis: &mut AxisSweptMotion,
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    input: InputState,
    facing_intent: f32,
    frame: MotionFrame,
    raw_dt: f32,
    contact: body_contact::BodyContactField<'_>,
    // See `MotionStepContext::recovery_commitment_outstanding`: the grounded
    // refresh below may not answer for a recovery whose move is still running.
    recovery_commitment_outstanding: bool,
    // See `PoseOwnedExternally`: a constrained body spends no buffered maneuver.
    pose_owned_externally: bool,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> FrameEvents {
    let tuning = axis.params;
    let state = &mut axis.state;
    // A body may be freshly constructed, or the control phase may perform a discrete transit
    // (blink) that invalidates the departure contact.
    let entry_baseline = match kernel::establish_axis_ground_contact_baseline(world, clusters, frame, admission) {
        Ok(baseline) => baseline,
        Err(reason) => return FrameEvents { motion_refusal: Some(reason), ..Default::default() },
    };
    let control_dt = if input.control_dt > 0.0 {
        input.control_dt
    } else {
        raw_dt
    };
    let keeps_support_motion = tuning.locomotion.keeps_support_motion;
    let mut lent = 0.0;
    if keeps_support_motion {
        support_frame::reconcile(clusters, frame);
        support_frame::follow(world, clusters, frame, support_frame::whole_tick(raw_dt, admission));
        lent = support_frame::lent(clusters);
    }
    support_frame::take_off(clusters, frame, lent);
    let mut events = update_body_control_in_frame(
        world,
        clusters,
        state,
        input,
        facing_intent,
        control_dt,
        raw_dt,
        frame,
        tuning,
        pose_owned_externally,
    );
    support_frame::give_back(clusters, frame, lent);
    let baseline = if clusters.ground.contact_initialized {
        entry_baseline
    } else {
        match kernel::establish_axis_ground_contact_baseline(world, clusters, frame, admission) {
            Ok(baseline) => baseline,
            Err(reason) => return FrameEvents { motion_refusal: Some(reason), ..Default::default() },
        }
    }
    .with_impact_velocity(clusters.kinematics.vel, frame)
    // BEFORE the simulation half, which is where `tick_knockdown` clears the
    // tumble it resolves. Read after, this is always false.
    .falling_out_of_a_launch(state.tumble_until_landing);
    if keeps_support_motion {
        support_frame::reconcile(clusters, frame);
    }
    // ONE READ, TWO SURFACES. The same fact the ground baseline just took is
    // what every contact this step produces is stamped with — a body thrown
    // into a wall and one that dashed into it are otherwise identical at the
    // contact, and only this separates a crash from a commute.
    //
    // ⛔ read HERE and not after the step: the floor game clears the tumble on
    // the touchdown it resolves, so a value taken afterwards is false exactly
    // when it matters.
    let arriving_out_of_a_launch = state.tumble_until_landing;
    let mut sim_events = update_body_simulation_in_frame(
        world,
        clusters,
        state,
        input,
        raw_dt,
        frame,
        tuning,
        contact,
        recovery_commitment_outstanding,
        admission,
    );
    if arriving_out_of_a_launch {
        for contact in sim_events.contacts.iter_mut() {
            contact.involuntary = true;
        }
    }
    sim_events.ground_contact = baseline.transition_to(clusters.ground.on_ground);
    events.extend(sim_events);
    events
}

#[cfg(test)]
mod tests;
