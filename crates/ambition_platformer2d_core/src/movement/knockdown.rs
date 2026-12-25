//! Tumble, knockdown, tech, and getup body mechanics.
//!
//! Bodies opt in through authored traversal tuning. A body with zero
//! `tumble_speed` never enters this state machine, so fighter-specific recovery
//! behavior does not leak into unrelated actors.

use super::input::InputState;
use super::model::AxisManeuverState;
use super::ops::MovementOp;
use super::tuning::AxisSweptParams;
use crate::body_clusters::{BodyGroundState, BodyKinematics};
use crate::MotionFrame;
use serde::{Deserialize, Serialize};

/// Which way a launch threw a body, in the body's own frame. The launched pose
/// is drawn from it: Melee picks its flying pose once, at the hit, and holds
/// it, so a launch that arcs over does not turn into a dive half-way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchDirection {
    /// Steeply up: the body is thrown back-first at the sky.
    Up,
    /// Out to the side, rising or level: the body folds around the hit.
    Side,
    /// Down: a spike, head first.
    Down,
}

impl LaunchDirection {
    /// A launch steeper than this above the side axis is `Up`, degrees.
    pub const UP_ABOVE_DEG: f32 = 60.0;
    /// A launch steeper than this below the side axis is `Down`, degrees.
    pub const DOWN_BELOW_DEG: f32 = 25.0;

    /// The direction of a launch at `velocity` in `frame`.
    pub fn of(velocity: crate::Vec2, frame: MotionFrame) -> Self {
        let up = -velocity.dot(frame.down());
        let side = velocity.dot(frame.side()).abs();
        let angle = up.atan2(side).to_degrees();
        if angle > Self::UP_ABOVE_DEG {
            Self::Up
        } else if angle < -Self::DOWN_BELOW_DEG {
            Self::Down
        } else {
            Self::Side
        }
    }

    /// The wire code; `0` is reserved for no launch.
    pub fn code(self) -> u8 {
        match self {
            Self::Up => 1,
            Self::Side => 2,
            Self::Down => 3,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Up),
            2 => Some(Self::Side),
            3 => Some(Self::Down),
            _ => None,
        }
    }
}

/// Which way out of the floor game a body took. Each has its own timing in
/// the body's [`FloorRecoveryTuning`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GetupKind {
    /// Stood up in place (a jump press, or the timer ran out).
    #[default]
    Getup,
    /// Rolled out of the knockdown.
    GetupRoll,
    /// Stood up swinging; combat plays the move.
    GetupAttack,
    /// Caught the floor in place.
    Tech,
    /// Caught the floor and rolled.
    TechRoll,
    /// Caught a wall.
    WallTech,
    /// Caught a ceiling.
    CeilingTech,
}

impl GetupKind {
    /// The wire code.
    pub fn code(self) -> u8 {
        match self {
            Self::Getup => 0,
            Self::GetupRoll => 1,
            Self::GetupAttack => 2,
            Self::Tech => 3,
            Self::TechRoll => 4,
            Self::WallTech => 5,
            Self::CeilingTech => 6,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Getup,
            1 => Self::GetupRoll,
            2 => Self::GetupAttack,
            3 => Self::Tech,
            4 => Self::TechRoll,
            5 => Self::WallTech,
            6 => Self::CeilingTech,
            _ => return None,
        })
    }
}

/// One way out of the floor game, as its policy states it (ACT3).
///
/// Three facts that used to be one timer. `seconds` is the ACTION: for that
/// long the body is committed to the recovery, its input is the recovery's,
/// and its side speed is the recovery's own. `invulnerable` is the DEFENSE, a
/// separate window that can be shorter or longer than the action. `speed` is
/// the travel, px/s, along the way the recovery goes (`0.0` in place).
/// `jump_exit_after` is the one permitted exit: from that much action time on,
/// a jump press ends the recovery and is the body's jump (`None`: no exit).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecoveryTiming {
    pub seconds: f32,
    pub invulnerable: f32,
    pub speed: f32,
    pub jump_exit_after: Option<f32>,
}

/// Every way out of the floor game, for one body. Only a body with a floor
/// game (`tumble_speed > 0`) reads it.
///
/// A recovery with `seconds == 0.0` has no episode: control comes back on the
/// tick it is taken, as every recovery did before this policy existed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FloorRecoveryTuning {
    /// Stood up in place (a jump press, or the knockdown ran out).
    pub getup: RecoveryTiming,
    /// Rolled out of the knockdown.
    pub getup_roll: RecoveryTiming,
    /// Stood up swinging. The kernel does not swing: combat starts the body's
    /// getup move (`attack_getup`) for the press. The platform fighter gives
    /// this recovery no action time, so that move is not refused.
    pub getup_attack: RecoveryTiming,
    /// Caught the floor in place.
    pub tech: RecoveryTiming,
    /// Caught the floor and rolled.
    pub tech_roll: RecoveryTiming,
    /// Caught a wall: the push off it is along its normal.
    pub wall_tech: RecoveryTiming,
    /// Caught a ceiling: the push off it is down, where gravity already
    /// pulls, so the recovery holds no side speed.
    pub ceiling_tech: RecoveryTiming,
}

impl RecoveryTiming {
    /// A recovery with no exit before its end.
    pub const fn committed(seconds: f32, invulnerable: f32, speed: f32) -> Self {
        Self { seconds, invulnerable, speed, jump_exit_after: None }
    }
}

impl FloorRecoveryTuning {
    /// A platform fighter's floor game. The invulnerability is the 0.30 s
    /// every recovery had before; the action times are a starting point for
    /// play, shorter than the published getup and roll art (about 0.50 s and
    /// 0.40 s), which runs on after control returns.
    pub const PLATFORM_FIGHTER: Self = Self {
        getup: RecoveryTiming::committed(0.30, 0.30, 0.0),
        getup_roll: RecoveryTiming::committed(0.40, 0.30, 320.0),
        getup_attack: RecoveryTiming::committed(0.0, 0.30, 0.0),
        tech: RecoveryTiming::committed(0.20, 0.30, 0.0),
        tech_roll: RecoveryTiming::committed(0.40, 0.30, 360.0),
        // A tech against a wall or a ceiling may jump at once: the jump is the
        // wall jump (or an air jump) the press asked for.
        wall_tech: RecoveryTiming { jump_exit_after: Some(0.0), ..RecoveryTiming::committed(0.15, 0.30, 300.0) },
        ceiling_tech: RecoveryTiming { jump_exit_after: Some(0.0), ..RecoveryTiming::committed(0.10, 0.30, 120.0) },
    };

    /// The timing of `kind`.
    pub fn of(&self, kind: GetupKind) -> RecoveryTiming {
        match kind {
            GetupKind::Getup => self.getup,
            GetupKind::GetupRoll => self.getup_roll,
            GetupKind::GetupAttack => self.getup_attack,
            GetupKind::Tech => self.tech,
            GetupKind::TechRoll => self.tech_roll,
            GetupKind::WallTech => self.wall_tech,
            GetupKind::CeilingTech => self.ceiling_tech,
        }
    }

    /// The same policy for a body `scale` times the standard size: travel
    /// scales, time does not.
    pub fn scaled(mut self, scale: f32) -> Result<Self, crate::frame::NumericFault> {
        for timing in [
            &mut self.getup,
            &mut self.getup_roll,
            &mut self.getup_attack,
            &mut self.tech,
            &mut self.tech_roll,
            &mut self.wall_tech,
            &mut self.ceiling_tech,
        ] {
            timing.speed = crate::frame::scale_quantity(timing.speed, scale)?;
        }
        Ok(self)
    }
}

impl Default for FloorRecoveryTuning {
    fn default() -> Self {
        Self::PLATFORM_FIGHTER
    }
}

/// A recovery in progress: the body's committed way out of the floor game.
///
/// Rollback state, with the rest of the maneuver state. The picture reads its
/// kind, occurrence and elapsed time (`BodyMotionFacts::getup`); the defense
/// reads `getup_invuln_timer`, which is a separate window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloorRecovery {
    pub kind: GetupKind,
    /// Which recovery of this body this is (wrapping): a new one restarts its
    /// picture even when it is the same kind.
    pub occurrence: u8,
    /// Action time since the recovery was accepted.
    pub elapsed: f32,
    /// How long it lasts, resolved from the policy when it was accepted.
    pub seconds: f32,
    /// The side speed it authored (signed, along the frame's side axis),
    /// taken back when it ends. `0.0` for a recovery in place.
    pub push: f32,
    /// From this much action time on, a jump press ends it (see
    /// [`RecoveryTiming::jump_exit_after`]).
    pub jump_exit_after: Option<f32>,
}

impl FloorRecovery {
    /// Does `input` end this recovery with a jump, now?
    pub fn jump_ends_it(&self, input: InputState) -> bool {
        input.jump_pressed() && self.jump_exit_after.is_some_and(|after| self.elapsed >= after)
    }

    /// The share of the recovery that has passed, `0..=1`.
    pub fn phase(&self) -> f32 {
        if self.seconds <= 0.0 { 1.0 } else { (self.elapsed / self.seconds).clamp(0.0, 1.0) }
    }
}

/// How long a body stays in tumble after a launch, per unit of launch speed
/// over its threshold — clamped to [`MAX_TUMBLE_TIME`]. A harder hit keeps you
/// helpless longer, which is what makes a big hit *feel* big beyond the
/// distance travelled.
pub const TUMBLE_TIME_PER_SPEED: f32 = 0.0016;
/// The ceiling on a tumble, so an enormous launch is still a finite loss of
/// control rather than a body watching itself fly.
pub const MAX_TUMBLE_TIME: f32 = 1.4;

/// The window a tech press stays live: press it this long before touching a
/// surface and the landing is teched. ~20 frames, the Ultimate window.
pub const TECH_WINDOW: f32 = 20.0 / 60.0;
/// A tech press that expires without touching anything locks the option out.
/// ~40 frames — long enough that mashing is worse than reading.
pub const TECH_LOCKOUT: f32 = 40.0 / 60.0;
/// Prone time before the body stands up on its own.
pub const KNOCKDOWN_TIME: f32 = 0.55;

/// Launch this body into tumble — the ONE entry point, called by whoever
/// resolved the knockback.
///
/// maneuver state is model-private (ADR 0024), so the combat side cannot
/// write the timer itself; it says *this body was launched at this speed* and
/// the kernel decides whether that is a tumble at all. `tumble_speed <= 0.0`
/// (the default) means this body does not tumble, and the call is a no-op.
/// THE JAB LOCK — does this launch PIN a body that is already prone, instead of
/// throwing it? Answers `true` when it pinned, and the caller must then not
/// apply the launch at all.
///
/// ⭐ ASKED AT THE ONE LAUNCH GATEWAY, beside `launch_into_tumble`, and for the
/// same reason: whether a body is prone is model-private maneuver state, and the
/// reaction that resolved the knockback does not hold it. A rule asked anywhere
/// else would be a follow-up call some caller forgets.
///
/// THREE THINGS HAVE TO BE TRUE and each is a different half of the mechanic:
/// the body is prone (there is nothing to lock otherwise), the hit is WEAK
/// enough (a smash launches whatever you are doing), and the lock has not been
/// spent (`jab_lock_limit`) — which is the reset that keeps this from being an
/// infinite.
pub fn jab_lock(state: &mut AxisManeuverState, tuning: AxisSweptParams, launch_speed: f32) -> bool {
    let speed = tuning.abilities.jab_lock_speed;
    if speed <= 0.0 || state.knockdown_timer <= 0.0 {
        return false;
    }
    if launch_speed > speed || state.jab_locks >= tuning.abilities.jab_lock_limit {
        return false;
    }
    state.jab_locks = state.jab_locks.saturating_add(1);
    // The pin RESTARTS the floor game rather than extending it, so a locked
    // body owes the same beat it owed the first time and the attacker's read is
    // the same read. `max` so a pin can never SHORTEN a knockdown already
    // running longer than the standard one.
    state.knockdown_timer = state.knockdown_timer.max(KNOCKDOWN_TIME);
    true
}

pub fn launch_into_tumble(
    state: &mut AxisManeuverState,
    tuning: AxisSweptParams,
    launch: crate::Vec2,
    facing: f32,
    frame: MotionFrame,
) -> bool {
    let launch_speed = launch.length();
    let threshold = tuning.abilities.tumble_speed;
    if threshold <= 0.0 || launch_speed < threshold {
        return false;
    }
    let over = launch_speed - threshold;
    enter_tumble(state, TUMBLE_TIME_PER_SPEED * over);
    let direction = LaunchDirection::of(launch, frame);
    state.launch_direction = Some(direction);
    // THE WAY IT WILL LIE, decided with the launch: on its face when thrown the
    // way it faces or spiked head first, on its back otherwise. A launch
    // throws a body away from the hit it faced, so the back is the common case.
    // Decided here and not at the landing, where the floor has already taken
    // the travel that says which way the body was going.
    state.prone_face_down = launch.dot(frame.side()) * facing > 0.0 || direction == LaunchDirection::Down;
    // ⭐⭐ A HARD ENOUGH LAUNCH CANNOT BE TECHED, and this is the only place that
    // can decide it: the launch SPEED is an input here and is gone by the time
    // the body reaches a surface. Deciding it at the wall would need the impact
    // to reconstruct how hard the hit was, which nothing downstream knows.
    //
    // `0.0` — the default — means every launch is techable, which is what every
    // body did before the rule existed.
    let untechable = tuning.abilities.untechable_launch_speed;
    state.tumble_untechable = untechable > 0.0 && launch_speed >= untechable;
    true
}

/// A footstool put this body into tumble — the same helplessness, with no
/// launch behind it.
///
/// separate from [`launch_into_tumble`] because a footstool's tumble is not
/// proportional to anything. Ultimate's footstool does not produce real
/// knockback, so the duration is AUTHORED
/// ([`crate::FootstoolTuning::air_tumble_time`]) rather than derived from the
/// shove; feeding the shove speed to `launch_into_tumble` instead would put
/// every fighter's footstool below its own tumble threshold and tumble nobody.
///
/// the body's own `tumble_speed` still gates it: a body that never tumbles
/// does not start because somebody stood on it.
pub fn tumble_from_footstool(
    state: &mut AxisManeuverState,
    tuning: AxisSweptParams,
    seconds: f32,
) -> bool {
    if tuning.abilities.tumble_speed <= 0.0 || seconds <= 0.0 {
        return false;
    }
    enter_tumble(state, seconds);
    true
}

/// A crumple's collapse: the body that sagged where it stood falls prone, on
/// its face, into the ordinary floor game (getup options, jab lock). No launch
/// is behind it and it was never in the air, so there is no tech: the sag was
/// the window, and it is spent. Answers `false`, and changes nothing, for a
/// body with no floor game (`tumble_speed <= 0.0`): it stands back up.
pub fn collapse_into_knockdown(state: &mut AxisManeuverState, tuning: AxisSweptParams) -> bool {
    if tuning.abilities.tumble_speed <= 0.0 {
        return false;
    }
    state.tumble_timer = 0.0;
    state.tumble_until_landing = false;
    state.tumble_untechable = false;
    state.tech_press_timer = 0.0;
    state.launch_direction = None;
    state.prone_face_down = true;
    state.buffer_burst = 0.0;
    state.buffer_jump = 0.0;
    state.getup_invuln_timer = 0.0;
    state.floor_recovery = None;
    state.knockdown_timer = KNOCKDOWN_TIME;
    state.jab_locks = 0;
    true
}

/// The floor-game half both tumble entry points share.
///
/// Entering tumble cancels the floor game the body was in: you cannot be prone
/// and airborne, and a getup's i-frames do not survive being put back in the
/// air.
fn enter_tumble(state: &mut AxisManeuverState, seconds: f32) {
    // ⛔ CLEARED ON EVERY ENTRY, so an untechable launch cannot leave the flag
    // latched on the NEXT tumble — a footstool is not a launch, and a body that
    // was once hit hard must not spend the rest of the stock untechable.
    state.tumble_untechable = false;
    state.launch_direction = None;
    state.prone_face_down = false;
    state.tumble_timer = state.tumble_timer.max(seconds.min(MAX_TUMBLE_TIME));
    state.tumble_until_landing = true;
    state.knockdown_timer = 0.0;
    state.getup_invuln_timer = 0.0;
    state.floor_recovery = None;
    state.tumble_unannounced = true;
}

/// Is the floor game holding the controller this tick? The simulation half
/// asks this so both phases neutralize the same input; the control half learns
/// it from [`tick_knockdown`]'s return, which is the same answer computed once.
pub(super) fn owns_control(state: &AxisManeuverState) -> bool {
    state.knockdown_timer > 0.0
        || (state.tumble_until_landing && state.tumble_timer > 0.0)
        || state.floor_recovery.is_some()
}

/// Accept the way out `kind`: its invulnerability, and, when its policy gives
/// it action time, its episode. `push` is the side speed the caller gave the
/// body for it (signed, `0.0` in place), which the episode takes back at its
/// end.
fn accept_recovery(
    state: &mut AxisManeuverState,
    policy: &FloorRecoveryTuning,
    kind: GetupKind,
    push: f32,
    events: &mut super::events::FrameEvents,
    op: MovementOp,
) {
    let timing = policy.of(kind);
    state.getup_invuln_timer = timing.invulnerable;
    state.floor_recoveries = state.floor_recoveries.wrapping_add(1);
    state.floor_recovery = (timing.seconds > 0.0).then_some(FloorRecovery {
        kind,
        occurrence: state.floor_recoveries,
        elapsed: 0.0,
        seconds: timing.seconds,
        push,
        jump_exit_after: timing.jump_exit_after,
    });
    events.operations.push(op);
}

/// Advance a recovery in progress on the body's action interval. Answers the
/// input the rest of the tick may act on while a recovery decides it: none
/// while it holds the body, or the jump that its policy lets end it. `None`
/// when no recovery holds the body, which includes the tick its action time
/// runs out: that tick takes back the side speed it gave, if the body still
/// moves at exactly that.
///
/// A jump exit keeps the speed: the jump leaves with the recovery's travel.
fn advance_recovery(
    kinematics: &mut BodyKinematics,
    state: &mut AxisManeuverState,
    input: InputState,
    action_dt: f32,
    frame: MotionFrame,
) -> Option<InputState> {
    let recovery = state.floor_recovery.as_mut()?;
    recovery.elapsed += action_dt;
    if recovery.jump_ends_it(input) {
        state.floor_recovery = None;
        return Some(without_evade(input));
    }
    if recovery.elapsed < recovery.seconds {
        return Some(InputState::default());
    }
    let push = recovery.push;
    state.floor_recovery = None;
    super::shed_side_push(kinematics, push, frame);
    None
}

/// End a recovery because something else took the body: a hit's reaction (a
/// launch that is not a push), or an owner of its pose (a captor's hold, a
/// saddle). That owner sets the body's velocity, so there is no push to take
/// back. Answers whether a recovery ended.
pub(crate) fn interrupt_recovery(state: &mut AxisManeuverState) -> bool {
    state.floor_recovery.take().is_some()
}

/// Per-tick tumble/knockdown/tech/getup resolution.
///
/// Returns the input the REST of the step may act on. Three cases, and the
/// middle one is the reason this returns an input rather than a bool:
///
/// * helpless or prone → neutral; nothing else this body does is a choice.
/// * tumbling with control back → the same input MINUS the evade press, because
///   while tumbling that press means *tech* and nothing else. measured: with
///   the press passed through, a tech attempt late in a tumble came out as an
///   AIR DASH that zeroed the launch and stalled the body in mid-air.
/// * not in the floor game → the input, untouched. it does NOT short-circuit the step the way an active ledge grab
/// does: a knocked-down body still integrates, still resolves contacts, and
/// still falls if the floor is removed underneath it.
#[allow(clippy::too_many_arguments)]
pub(super) fn tick_knockdown(
    kinematics: &mut BodyKinematics,
    state: &mut AxisManeuverState,
    ground: &BodyGroundState,
    // The surface a WALL TECH is taken off, from the previous tick's
    // contact pass. A body slammed into a wall is against it for several ticks,
    // so the frame of latency costs the read nothing.
    wall: &crate::body_clusters::BodyWallState,
    input: InputState,
    // The input interval: the tech press's lifetime and its lockout are
    // input leniency, read on the clock the body's controls are read on.
    dt: f32,
    // The body's action interval (ACT2): tumble, prone and getup are
    // maneuvers, so they progress on the time the body may act in, which a
    // freeze holds and a responsive input clock does not stretch.
    action_dt: f32,
    frame: MotionFrame,
    // The body's ways out of the floor game.
    policy: &FloorRecoveryTuning,
    events: &mut super::events::FrameEvents,
) -> InputState {
    let dec = |v: f32| (v - dt).max(0.0);
    let progress = |v: f32| (v - action_dt).max(0.0);
    state.getup_invuln_timer = progress(state.getup_invuln_timer);
    state.tech_lockout_timer = dec(state.tech_lockout_timer);

    // A recovery in progress holds the controller until its action time is
    // spent, however long its invulnerability is (ACT3).
    if let Some(input) = advance_recovery(kinematics, state, input, action_dt, frame) {
        if !input.jump_pressed() {
            state.buffer_burst = 0.0;
            state.buffer_jump = 0.0;
        }
        return input;
    }

    if state.knockdown_timer > 0.0 {
        state.knockdown_timer = progress(state.knockdown_timer);
        // See the note at the landing below: a prone body owes nothing to a
        // press that happened while it was in the air.
        state.buffer_burst = 0.0;
        state.buffer_jump = 0.0;
        resolve_getup(kinematics, state, input, frame, policy, events);
        return InputState::default();
    }

    if state.tumble_unannounced {
        state.tumble_unannounced = false;
        events.operations.push(MovementOp::Tumble);
    }

    if !state.tumble_until_landing {
        // Not tumbling: a stale tech press is just an ordinary press.
        state.tech_press_timer = 0.0;
        return input;
    }
    let helpless = state.tumble_timer > 0.0;
    state.tumble_timer = progress(state.tumble_timer);

    // The tech input is the EVADE button — the same press that means dodge
    // everywhere else. Ultimate techs with shield; `InputState::shield_held`
    // carries no rising edge in this kernel, and inventing one here would be a
    // second source of truth about when a button went down. While tumbling
    // every other meaning of the press is gone anyway, so it is unambiguous.
    // ⭐⭐ A LAUNCH TOO HARD TO TECH REFUSES THE PRESS AT THE SOURCE, not at each
    // surface. The wall, the ceiling and the floor each have their own tech arm,
    // and gating them one by one is how a fourth surface added later quietly
    // becomes techable again — so the PRESS is what an untechable tumble
    // refuses, and all three arms are covered by construction.
    //
    // ⛔ AND IT STILL SPENDS THE LOCKOUT BELOW: a player who mashes into an
    // untechable launch should not be free to keep mashing, which is the same
    // reason a missed tech has a lockout at all.
    // ⛔⛔ AND THE REFUSAL IS CHARGED HERE, WHICH IS WHAT THE SENTENCE ABOVE
    // CLAIMED AND THE CODE DID NOT DO. The lockout is only spent when
    // `tech_press_timer` EXPIRES — and an untechable press never armed that
    // timer, so mashing into a launch too hard to tech cost exactly nothing and
    // every press stayed live. "It still spends the lockout below" was true of
    // the missed-tech road and false of this one.
    //
    // ⭐ ONE GATE, THREE OUTCOMES, in the order a press is actually judged.
    if input.burst_pressed() && state.tech_lockout_timer <= 0.0 && state.tech_press_timer <= 0.0 {
        if state.tumble_untechable {
            // A guess into a launch nobody can tech is still a GUESS, and it
            // costs the option for the same reason a missed tech does.
            state.tech_lockout_timer = TECH_LOCKOUT;
        } else {
            state.tech_press_timer = TECH_WINDOW;
        }
    }
    if state.tech_press_timer > 0.0 {
        state.tech_press_timer = dec(state.tech_press_timer);
        // Expired without touching anything: that was a guess, and a guess costs
        // the option. This is the half that makes teching a READ.
        if state.tech_press_timer <= 0.0 {
            state.tech_lockout_timer = TECH_LOCKOUT;
        }
    }

    if !ground.on_ground {
        // THE WALL TECH — the floor is not the only thing you can catch
        // yourself on. A launch into a wall was a free continuation for the
        // attacker: the victim kept tumbling, hit the ground still helpless, and
        // the wall it slammed into was worth nothing to it. Ultimate lets that
        // press land on the surface.
        //
        // above the helpless gate on purpose. Being helpless is exactly
        // the state a tech exists to escape, and putting this below `!helpless`
        // would make the wall tech reachable only once the tumble had already
        // let go — which is the tick nobody needs it.
        if wall.on_wall && state.tech_press_timer > 0.0 {
            state.tech_press_timer = 0.0;
            state.tumble_timer = 0.0;
            state.tumble_until_landing = false;
            // OFF the wall along its own normal. Not a pushout: the body's
            // POSITION is untouched, and this is an impulse a timed press
            // earned. It pushes PERPENDICULAR off a surface the body must not
            // stay against; a tech roll runs along the floor it kept.
            let push = wall.wall_normal_x * policy.wall_tech.speed;
            kinematics.vel = frame.side() * push;
            accept_recovery(state, policy, GetupKind::WallTech, push, events, MovementOp::Tech);
            return after_tech(state, input);
        }
        // ⭐ THE CEILING TECH — the last surface a launch can end on, and until
        // now the only one that could not be caught. A body thrown into a
        // ceiling kept its tumble, fell the whole way back down helpless, and
        // arrived on the floor as a knockdown it had no say in: one hit bought
        // the attacker the ceiling AND the landing.
        //
        // Beside the wall arm and above the helpless gate for the same reason
        // that one is: being helpless is the state a tech exists to escape.
        if ground.head_contact && state.tech_press_timer > 0.0 {
            state.tech_press_timer = 0.0;
            state.tumble_timer = 0.0;
            state.tumble_until_landing = false;
            // DOWN, off the surface it caught: the body pushes away from the
            // ceiling the way the wall tech pushes away from the wall, into a
            // fall it now controls. What it buys is mostly the invulnerability
            // and the end of the tumble, which stops a ceiling from being a
            // free re-launch for whoever put the body there.
            kinematics.vel = frame.down() * policy.ceiling_tech.speed;
            accept_recovery(state, policy, GetupKind::CeilingTech, 0.0, events, MovementOp::Tech);
            return after_tech(state, input);
        }
        // control comes back before the tumble does. Once the helpless
        // window has passed, a jump press ACTS OUT of the tumble — the escape
        // that makes a launch a situation rather than a sentence — and the
        // landing that follows is an ordinary one.
        if !helpless {
            // not the evade button. While tumbling that press already
            // MEANS tech, and letting it also mean "act out of tumble" would
            // make the tech unreachable: every timed press would cancel the
            // tumble it was trying to survive, so the landing it was aimed at
            // was never a knockdown in the first place.
            //
            // ⛔ NOR THE ATTACK PRESS, which this kernel cannot accept. A move
            // the action authority refuses (a lock, an unaffordable cost, no
            // move bound) must not buy the escape, so the move's acceptance
            // ends the tumble instead: `MotionModel::act_out_of_tumble` (ACT1
            // step 4).
            //
            // ⛔ AND NOT THE BARE JUMP PRESS EITHER. The press passes through
            // to the simulation phase, and the tumble ends there on the jump
            // the body actually spends (`update_body_simulation_in_frame`). A
            // body with no jump to spend used to end its tumble on the press
            // and then land as from an ordinary fall.
            return without_evade(input);
        }
        return InputState::default();
    }

    // Touched down while still tumbling — the moment the floor game is decided.
    //
    // and the input buffers do not survive it. Measured: a tech press
    // that missed its window still sat in `buffer_burst`, so the body that hit
    // the floor emitted `[DodgeRoll, Knockdown]` on the same tick — it dodge
    // rolled out of a knockdown it was simultaneously entering. Neutralizing the
    // input for the rest of the step does not help: a buffer is input that
    // already happened.
    state.buffer_burst = 0.0;
    state.buffer_jump = 0.0;
    state.tumble_timer = 0.0;
    state.tumble_until_landing = false;
    let local_stick = input.local_axis();
    if state.tech_press_timer > 0.0 {
        state.tech_press_timer = 0.0;
        let rolls = local_stick.x.abs() > 0.5;
        let push = if rolls { local_stick.x.signum() * policy.tech_roll.speed } else { 0.0 };
        kinematics.vel = frame.side() * push;
        let kind = if rolls { GetupKind::TechRoll } else { GetupKind::Tech };
        accept_recovery(state, policy, kind, push, events, MovementOp::Tech);
        return after_tech(state, input);
    }
    state.knockdown_timer = KNOCKDOWN_TIME;
    // A FRESH knockdown, so the lock budget is fresh too: the count bounds one
    // trip through the floor game, not a whole stock.
    state.jab_locks = 0;
    kinematics.vel = crate::Vec2::ZERO;
    events.operations.push(MovementOp::Knockdown);
    InputState::default()
}

/// The input the rest of a tech's tick may act on: none while its recovery
/// holds the body, else the input without the press the tech consumed. A jump
/// its policy permits on the first tick ends the recovery and goes through.
fn after_tech(state: &mut AxisManeuverState, input: InputState) -> InputState {
    match state.floor_recovery {
        Some(recovery) if recovery.jump_ends_it(input) => {
            state.floor_recovery = None;
            without_evade(input)
        }
        Some(_) => InputState::default(),
        None => without_evade(input),
    }
}

/// The input with the evade press removed — the tech consumed it.
fn without_evade(mut input: InputState) -> InputState {
    input
        .movement
        .set_pressed(super::input::MovementAction::Burst, false);
    input
}

/// The prone body's options. Any of them ends the knockdown immediately; doing
/// nothing ends it when the timer runs out.
fn resolve_getup(
    kinematics: &mut BodyKinematics,
    state: &mut AxisManeuverState,
    input: InputState,
    frame: MotionFrame,
    policy: &FloorRecoveryTuning,
    events: &mut super::events::FrameEvents,
) {
    let local_stick = input.local_axis();
    if local_stick.x.abs() > 0.5 {
        let push = local_stick.x.signum() * policy.getup_roll.speed;
        kinematics.vel = frame.side() * push;
        state.knockdown_timer = 0.0;
        accept_recovery(state, policy, GetupKind::GetupRoll, push, events, MovementOp::GetupRoll);
        return;
    }
    if input.attack_pressed {
        state.knockdown_timer = 0.0;
        // The kernel does not swing: combat reads this op from the step and
        // starts the body's getup move (`attack_getup`) for the same press.
        // This recovery is only the stand and its invulnerability.
        accept_recovery(state, policy, GetupKind::GetupAttack, 0.0, events, MovementOp::GetupAttack);
        return;
    }
    if input.jump_pressed() || state.knockdown_timer <= 0.0 {
        state.knockdown_timer = 0.0;
        accept_recovery(state, policy, GetupKind::Getup, 0.0, events, MovementOp::Getup);
    }
}
