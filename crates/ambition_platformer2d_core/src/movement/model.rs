//! Movement-model identity, parameters, and persistent solver state.
//!
//! A body always owns one explicit [`MotionModel`].  The variant is the
//! swappable physics policy; each variant owns the authored parameters and
//! private runtime state its solver needs.  World-space body state
//! (`BodyKinematics` and the shared clusters) remains outside the model so
//! changing policies preserves position, velocity, facing, abilities, and body
//! mode by construction.
//!
//! ## Transition semantics
//!
//! [`switch_motion_model`] is THE runtime policy-transition operation:
//!
//! - same-variant → refresh authored parameters, preserve ALL private runtime
//!   state (surface identity, arc position, tangential speed, depth lane,
//!   crawler attachment — whatever the active solver owns);
//! - cross-variant → preserve every shared body fact and initialize ONLY the
//!   destination's private state. The destination acquires support through its
//!   own same-tick contact rules — never by nearest-surface search, teleport,
//!   or a stale flag from the previous policy.
//!
//! A frame change is not a model change (nothing here reads the environment),
//! and a model change is not a frame change (nothing here writes it). The
//! operation is independent of who controls the body.

use bevy_ecs::component::Component;

use super::adhesive_crawler::{AdhesiveCrawlerMotion, CrawlerParams};
use super::surface_momentum::{MomentumParams, SurfaceMotion};
use super::{AxisSweptParams, CustomMotion, KernelBytes, MotionKernelId};
use crate::body_clusters::BodyLedgeState;
use crate::Vec2;

/// Stable identity for diagnostics, authoring, and transition tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionModelKind {
    AxisSwept,
    SurfaceMomentum,
    AdhesiveCrawler,
    Custom,
}

/// Authored/runtime request for a movement policy.
///
/// This is intentionally state-free. Apply it with [`switch_motion_model`],
/// which preserves private state when the variant is unchanged and initializes
/// only the destination solver's private state when the variant changes.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum MotionModelSpec {
    AxisSwept(AxisSweptParams),
    SurfaceMomentum(MomentumParams),
    AdhesiveCrawler(CrawlerParams),
    /// A kernel of the game, with the numbers of the walker under it.
    Custom { kernel: MotionKernelId, params: KernelBytes, walker: AxisSweptParams },
}

/// The space a new body needs before its first movement step.
#[derive(Clone, Copy, Debug)]
pub struct BodySpawnShape {
    /// Half size of the body box in world coordinates.
    pub body_half: crate::Vec2,
    /// Half size that covers the box and the movement model's contact probe.
    pub terrain_half: crate::Vec2,
    /// The surface lane of a new body. `None` permits all lanes.
    pub line_depth: Option<i8>,
}

impl MotionModelSpec {
    /// Resolve construction clearance from the body size and its initial down.
    pub fn spawn_shape(self, size: crate::Vec2, down: crate::Vec2) -> BodySpawnShape {
        let body_half = crate::AccelerationFrame::new(down).to_world_half(size * 0.5);
        let (terrain_half, line_depth) = match self {
            Self::SurfaceMomentum(_) => (
                body_half.max(crate::Vec2::splat(super::surface_momentum::body_radius(size))),
                Some(0),
            ),
            Self::AxisSwept(_) | Self::AdhesiveCrawler(_) | Self::Custom { .. } => (body_half, None),
        };
        BodySpawnShape { body_half, terrain_half, line_depth }
    }
}

/// Persistent state for a phased-gravity jump arc.
///
/// The selected launch band and release latch survive frame changes and rollback,
/// but no world-space direction is cached: every tick reinterprets the arc in
/// the environment's current [`crate::MotionFrame`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhasedJumpState {
    pub active: bool,
    pub launch_band: u8,
    pub hold_cancelled: bool,
}

impl PhasedJumpState {
    pub fn begin(&mut self, launch_band: u8) {
        self.active = true;
        self.launch_band = launch_band.min(3);
        self.hold_cancelled = false;
    }

    pub fn cancel_hold(&mut self) {
        if self.active {
            self.hold_cancelled = true;
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A BODY ON A WIRE — the flyline's persistent state, and the one maneuver whose
/// position is not a velocity.
///
/// ⭐⭐ ITS POSITION IS `(anchor, length, angle)`, WHICH IS WHY IT IS A STATE AND
/// NOT AN IMPULSE. A pendulum on a winch is not a body that was pushed: the wire
/// decides where she is, the winch decides how far up, and the stick decides
/// only which way she is swinging. Jon, 2026-08-29: *"she gets lifted up by the
/// wire… while she is being lifted by the wire her motion controls should let
/// her swing like a pendulum so she has a bit of horizontal recovery with it
/// too."*
///
/// ⛔ THE ANGLE IS BODY-LOCAL, measured from the frame's own DOWN axis toward
/// local `+x`, so a gravity-flipped stage swings the same way round without this
/// struct knowing the stage exists. `anchor` is the one world-space fact,
/// because a wire hangs from a fixed point in the room rather than from the
/// body.
///
/// ⛔⛔ THE AUTHORED KNOBS RIDE HERE TOO — `winch_speed`, `max_angle`,
/// `swing_accel`, `release_rise`. They are parameters, not state, and they are
/// still in the snapshot: the kernel cannot see the MOVE that authored them, so
/// a restore that dropped them would resume the lift with a different wire. The
/// same reason [`crate::LedgeGrabState`] carries its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireState {
    /// Where the wire comes down FROM, in world space. Fixed for the whole lift.
    pub anchor: Vec2,
    /// Rope length in world px, from `anchor` to the body's centre. The winch
    /// shortens this, and shortening it is the whole of the rise.
    pub length: f32,
    /// Radians from the frame's down axis, positive toward local `+x`.
    pub angle: f32,
    /// Radians per second.
    pub ang_vel: f32,
    /// How fast the winch reels in AT THE CATCH, in px/s.
    ///
    /// ⭐⭐ THE WINCH DECELERATES, and that is why this is the *initial* rate
    /// rather than the rate. It ramps linearly to [`Self::release_rise`] across
    /// the lift, so the speed the rope is pulling her at when it lets go is
    /// exactly the speed she leaves with — the release adds no step at all.
    ///
    /// ⛔⛔ IT WAS A CONSTANT RATE, AND THE DUMP IS WHY IT IS NOT. She rose at
    /// 764 px/s for the whole beat and was cut to 90: a hard stop at the apex,
    /// which is the teleport's own feel arriving through a different mechanic.
    /// A recovery has to hand the body back still moving the way it was moving.
    pub winch_speed: f32,
    /// Seconds of lift left. At zero the wire lets go, and that release is the
    /// ONE writer of the exit velocity.
    pub lift_remaining_s: f32,
    /// The lift's whole duration, kept so the ramp above knows where in it she
    /// is. ⛔ Not derivable from [`Self::lift_remaining_s`] alone, which is the
    /// only reason a second clock is here.
    pub lift_total_s: f32,
    /// How far the swing may reach, in radians. ⛔ A CAP, not a suggestion: an
    /// uncapped pendulum on a shortening rope gains angle every tick
    /// (the skater's spin), and Jon asked for *"a bit"* of horizontal recovery.
    pub max_angle: f32,
    /// Angular acceleration the stick contributes, in rad/s².
    pub swing_accel: f32,
    /// Upward speed the body keeps when the wire lets go, in px/s.
    ///
    /// ⭐ IT IS ALSO THE WINCH'S FINAL RATE — see [`Self::winch_speed`]. The two
    /// are one number seen from either side of the release, which is what makes
    /// the handover seamless instead of a stop.
    ///
    /// ⛔ Part of the ONE release write; nothing else may add to the exit
    /// velocity.
    pub release_rise: f32,
    /// A HELD wire (a grapple's): it has no lift clock and no winch ramp, and
    /// hangs until it is let go — a jump (which adds [`Self::release_hop`]),
    /// a let-go ([`let_go_of_the_wire`]) or a cut. False for the flyline's
    /// timed lift, whose fields above are the whole of it.
    pub held: bool,
    /// Held wire: how fast the stick reels the rope in (up) or pays it out
    /// (down), px/s.
    pub reel_speed: f32,
    /// Held wire: the shortest the reel takes the rope.
    pub min_length: f32,
    /// Held wire: the longest the reel lets the rope out.
    pub max_length: f32,
    /// Held wire: the speed a jump release adds along the frame's up, px/s.
    pub release_hop: f32,
}

impl WireState {
    /// The velocity a body leaves this wire with: the swing's own tangential
    /// speed (`d/dθ` of the hang, `(cos θ, −sin θ)` in the frame), plus `up`
    /// along the frame's up. The ONE formula both releases use.
    pub fn exit_velocity(&self, frame: crate::MotionFrame, up: f32) -> Vec2 {
        let tangent = frame.to_world(Vec2::new(self.angle.cos(), -self.angle.sin()));
        tangent * (self.ang_vel * self.length) - frame.down() * up
    }
}

/// The rope a grapple hangs a body from: the authored knobs of a held wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrappleRope {
    /// How far the swing may reach from straight down, radians. A bite
    /// farther round than this is not a swing (the caller pulls instead).
    pub max_angle: f32,
    /// Angular acceleration the stick contributes, rad/s².
    pub swing_accel: f32,
    /// How fast the stick reels, px/s.
    pub reel_speed: f32,
    /// The shortest and longest the reel takes the rope.
    pub min_length: f32,
    pub max_length: f32,
    /// What a jump release adds along up, px/s.
    pub release_hop: f32,
    /// How fast the rope takes itself in, px/s, on top of the stick's reel
    /// and down to `min_length`: a tether that swings the body up to what it
    /// bit. `0.0` leaves the length to the stick alone.
    pub winch_speed: f32,
}

/// How a body holds the wall beside it. A body that climbs also clings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallHold {
    #[default]
    None,
    Clinging,
    Climbing,
}

impl WallHold {
    /// Whether the body has the wall, still or climbing.
    pub fn is_held(self) -> bool {
        self != Self::None
    }
}

/// A blink that a body prepares: one press, hold and release (Q179).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlinkHold {
    /// Seconds of preparation, in control time.
    pub held_for: f32,
    /// The stick at the last tick of the hold (world): where a short blink goes.
    pub quick_dir: Vec2,
    /// The precision cursor, from the body (world). `None` until the hold is
    /// long enough to aim.
    pub aim: Option<Vec2>,
    /// The button was let go, and the blink it asks for is owed: a short blink
    /// waits until the hold has run `blink_min_preparation`.
    pub released: bool,
}

/// The evade that a body performs, or that it recovers from. A body has one at
/// a time: a new one replaces it.
///
/// The clock of a variant is the authored MANEUVER, and says that the evade is
/// still happening: it owns travel, animation and commitment. How long the body
/// is safe is [`AxisManeuverState::evade_invuln_timer`], which a spammed evade
/// shortens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Evade {
    #[default]
    None,
    /// A ground roll, along the floor.
    Roll {
        left: f32,
        /// The signed speed along the body's side axis that the roll put in,
        /// which its end takes back.
        ///
        /// ⛔⛔ VELOCITY IS SHARED. A roll that ended by zeroing `vel` erased
        /// the KNOCKBACK of a body struck mid-roll:
        /// `an_up_tilt_launches_much_further_at_a_high_percent` measured a
        /// victim rising 4.5px at 0% and 0.0px at 1427%. A maneuver that ends
        /// may only take back what it itself put in.
        push: f32,
        /// It runs away from the body's facing.
        back: bool,
    },
    /// The evade in place, on the floor.
    Spot { left: f32 },
    /// The aerial evade, once for each trip through the air.
    Air {
        left: f32,
        /// What the dodge put in (world px/s along its aim), which runs down to
        /// nothing over the window: it travels and then stops, rather than
        /// handing its speed to a body whose air friction is low.
        push: bevy_math::Vec2,
        aim: AirDodgeAim,
    },
    /// The end of a roll: the body can be hit, and cannot act. `back` lets the
    /// picture of the roll's end know which roll it ends.
    RollRecovery { left: f32, back: bool },
    /// The end of a spot dodge.
    SpotRecovery { left: f32 },
    /// The end of an air dodge, in the air.
    AirRecovery { left: f32, aim: AirDodgeAim },
    /// A body that landed in an air dodge or its recovery: standing, planted,
    /// unable to act.
    LandingLag { left: f32 },
}

/// How an air dodge was aimed. The aimed one has its own window, recovery and
/// landing lag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AirDodgeAim {
    Neutral,
    /// `up` is how far UP it pointed, -1 (straight down) to 1 (straight up): a
    /// dodge aimed up lands with more lag than one aimed down, as in Ultimate
    /// (11 to 19 frames by angle).
    Aimed { up: f32 },
}

impl AirDodgeAim {
    pub fn is_directional(self) -> bool {
        matches!(self, Self::Aimed { .. })
    }
}

impl Evade {
    /// This evade, or `None` when its clock has nothing on it: a game that
    /// authors no recovery has none.
    pub(crate) fn lasting(self) -> Self {
        if self.left() > 0.0 { self } else { Self::None }
    }

    /// Seconds left on the clock of the evade or of its recovery.
    pub fn left(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Roll { left, .. }
            | Self::Spot { left }
            | Self::Air { left, .. }
            | Self::RollRecovery { left, .. }
            | Self::SpotRecovery { left }
            | Self::AirRecovery { left, .. }
            | Self::LandingLag { left } => left,
        }
    }

    pub fn is_rolling(self) -> bool {
        matches!(self, Self::Roll { .. })
    }

    /// A roll or a spot dodge: the evade of a body on the floor.
    pub fn is_on_the_floor(self) -> bool {
        matches!(self, Self::Roll { .. } | Self::Spot { .. })
    }

    pub fn is_in_the_air(self) -> bool {
        matches!(self, Self::Air { .. })
    }

    /// Whether the evade itself still runs. A recovery is what it OWES, not
    /// part of it.
    pub fn is_evading(self) -> bool {
        self.is_on_the_floor() || self.is_in_the_air()
    }

    /// The recovery of a roll or of a spot dodge.
    pub fn recovers_from_the_floor(self) -> bool {
        matches!(self, Self::RollRecovery { .. } | Self::SpotRecovery { .. })
    }

    /// The recovery of an air dodge, in the air or as its landing lag.
    pub fn recovers_from_the_air(self) -> bool {
        matches!(self, Self::AirRecovery { .. } | Self::LandingLag { .. })
    }
}

/// The axis-swept policy's PRIVATE persistent maneuver state. Lives INSIDE the
/// model variant (ADR 0024): no other policy can read it, leaving axis movement
/// cannot leak stale maneuver facts, and a same-variant parameter refresh
/// preserves it by construction. The shared clusters keep only the CONTACT
/// facts the collision doctrine writes (`on_ground`, `on_wall`,
/// `wall_normal_x`) and the preserved body RESOURCES (charges, cooldowns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisManeuverState {
    pub coyote_timer: f32,
    pub drop_through_timer: f32,
    pub rebound_cooldown: f32,
    pub wall_hold: WallHold,
    pub pre_wall_vel: Vec2,
    pub pre_wall_vel_age: f32,
    /// How long this body has been OFF a ledge, in seconds, clamped at
    /// [`crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME`].
    ///
    /// what a fresh grab's intangibility is bought with — see
    /// [`crate::ledge_grab::ledge_grab_invuln_earned`]. it starts FULL, not
    /// zero: a body that has never touched a ledge has been off one forever, and
    /// a zero would hand every first grab in a match the minimum window.
    pub time_off_ledge: f32,
    /// The ledge grabs this body made since it last landed or was hit.
    /// It scales each grab's intangibility
    /// ([`crate::ledge_grab::ledge_regrab_invuln_scale`]) and refuses a grab
    /// past [`crate::ledge_grab::LEDGE_GRABS_PER_AIRTIME`].
    pub ledge_grabs: u8,
    /// Buffered MOVEMENT actions (jump/burst/blink press windows). The combat
    /// verbs (attack/pogo/grab/special) buffer on the shared
    /// `BodyActionBuffer`; both halves are live, and they decay on the same
    /// authored window.
    pub buffer_jump: f32,
    /// The BURST press window — one buffer for the one button that dodge and
    /// dash share (see [`crate::movement::abilities::BurstManeuver`]). it was
    /// `buffer_dash`, and the name was load-bearing in the wrong direction:
    /// `apply_intent` filled it only for `abilities.dash`, so a body authored
    /// with the dodge and not the traversal burst could never spend an evade.
    pub buffer_burst: f32,
    pub buffer_blink: f32,
    /// Time left in a committed jump-squat (see
    /// [`crate::movement::tuning::AxisLocomotion::jump_squat_time`]). Non-zero
    /// means the press is ALREADY SPENT and the leap is owed — it is the
    /// opposite of `buffer_jump`, which means a press is waiting to be spent.
    pub jump_squat_timer: f32,
    /// An attack was pressed in this squat. Where the squat decides the hop
    /// ([`crate::AxisJumpLaw::SquatDecided`]), that press makes it a short hop:
    /// jump and attack together is the short-hop aerial.
    pub jump_squat_attack: bool,
    pub dash_timer: f32,
    /// The blink that the body prepares, from the press to the travel.
    pub blink: Option<BlinkHold>,
    pub blink_grace_timer: f32,
    /// Seconds that the move controls side speed on the ground and in a fall,
    /// or both axes in free flight.
    pub held_velocity_timer: f32,
    /// The evade in progress, or its recovery.
    pub evade: Evade,
    /// How much longer this evade is INTANGIBLE — the staled half of an evade,
    /// and the only half staling is allowed to touch.
    ///
    /// ⭐⭐ SEPARATE FROM [`Self::evade`] BECAUSE THEY ANSWER DIFFERENT
    /// QUESTIONS. The maneuver clock says "this roll is still happening" and owns
    /// travel, endlag, animation and commitment; this one says "and it is still
    /// safe". One field answering both made a spammed roll SHORTER instead of
    /// unsafe, which is the opposite of what the mechanic is for.
    ///
    /// ⛔ ONE FIELD FOR ALL THREE EVADES: only one can run at a time, and three
    /// copies would drift apart the first time one was tuned.
    pub evade_invuln_timer: f32,
    /// How many times this trip through the floor game has been PINNED by a
    /// weak hit — the jab lock's budget
    /// ([`crate::TraversalAbilityTuning::jab_lock_limit`]).
    ///
    /// Zeroed when a fresh knockdown starts, so it bounds one knockdown rather
    /// than a whole stock. Without a bound the rule is an infinite.
    pub jab_locks: u8,
    /// THE INITIAL DASH's remaining window
    /// ([`crate::LocomotionTuning::initial_dash_time`]), and the direction it
    /// committed to. `0.0` whenever the phase is not running, which is always
    /// for a body that declares no phase.
    pub initial_dash_timer: f32,
    /// Which way this dash is going: `-1.0`, `0.0` or `+1.0` along the body's
    /// own side axis.
    pub initial_dash_dir: f32,
    /// The steer direction the ground law saw LAST tick, which is the whole of
    /// how a fresh dash is told apart from a held one.
    ///
    /// ⭐ A CHANGE of direction is the entry rule, so dash-dancing and the
    /// foxtrot are the SAME rule rather than two more mechanics: reversing
    /// restarts the phase, and re-tapping a direction restarts it too. A held
    /// direction never re-triggers, which is what lets the phase end and a run
    /// begin.
    pub prev_steer_dir: f32,
    /// THE TURNAROUND's remaining window
    /// ([`crate::LocomotionTuning::turnaround_time`]) — how long until this
    /// body actually faces the way its stick is pointing.
    ///
    /// `0.0` whenever no turnaround is running, which is always for a body
    /// that declares none and always for a body reversing inside its dash.
    pub turnaround_timer: f32,
    /// THIS BODY IS ON THE BRINK — supported where it stands, but not if it
    /// leaned any further the way it faces
    /// ([`crate::LocomotionTuning::teeter_margin`]).
    ///
    /// Derived every tick from the world, and SERIALIZED for the same reason
    /// [`Self::running`] is: a restore that lands on an edge must not present a
    /// planted body for the tick before the next integration rewrites it.
    pub teetering: bool,
    /// HOW MUCH OF THIS BODY'S RISE ITS OWN AIR JUMP PUT IN, and still has —
    /// the amount a double-jump cancel is allowed to take back (read through
    /// [`crate::BodyMotionFacts::air_jump_rise_owned`]).
    ///
    /// ⭐⭐ AN AMOUNT, NOT A PREDICATE, and that is the correction of
    /// 2026-08-25. It was `air_jump_rising: bool`, derived as *"an air jump was
    /// spent at some point AND the current rise is no faster than one"* — which
    /// is a MAGNITUDE standing in for OWNERSHIP. The resource half stays true
    /// for the whole airtime, so a fighter who had double-jumped and then been
    /// launched upward at any speed below `double_jump_speed` read as riding
    /// its own jump, and an aerial DELETED the opponent's launch.
    ///
    /// ⛔⛔ IT ONLY EVER SHRINKS. Set to the jump's authored speed when the air
    /// jump is SPENT, then each tick clamped down to whatever rise survives
    /// (`min(rise)`, floored at zero). Gravity eating the jump reduces it;
    /// somebody else's launch adding rise cannot grow it back, because nothing
    /// but a spend ever raises it. That is what makes it ownership rather than
    /// a speed test — the same rule as the roll's shed and the dash's floor,
    /// written as a quantity instead of a comparison.
    ///
    /// SERIALIZED like [`Self::running`] beside it: a restore mid-rise must not
    /// present a grounded body for the tick before integration rewrites it.
    pub air_jump_rise_owned: f32,
    /// Intangibility earned AT A LEDGE — the grab's window, the getup roll,
    /// and the getup attack's.
    ///
    /// ⛔ it was `dodge_roll_timer`, on the argument that "that field already
    /// gates damage — same pipeline, single source of truth". The pipeline was
    /// the right instinct and the FIELD was the wrong place to join it: the
    /// join belongs at [`super::BodyMotionFacts::evading`], which is what the
    /// damage rule actually reads, and sharing the timer instead made a body
    /// hanging on an edge indistinguishable from one mid-dodge-roll. Nothing
    /// downstream could tell them apart — so a stale `spot_dodging` flag drew a
    /// ledge grab as a spot dodge, and nobody could tune, blink, or reason
    /// about one without the other.
    ///
    /// Separate for the same reason [`Self::air_dodge_timer`] below is separate
    /// from the roll: two maneuvers that grant the same term are still two
    /// maneuvers.
    pub ledge_invuln_timer: f32,
    /// THE SLIVER OF EXPOSURE AT A LEDGE CATCH
    /// ([`crate::ledge_grab::LEDGE_GRAB_VULNERABLE_TIME`]) — while this runs the
    /// body is hanging but still hittable, and [`Self::ledge_invuln_timer`] is
    /// HELD rather than spent.
    pub ledge_vulnerable_timer: f32,
    /// Tumble, the helpless part: launched with no control at all, scaled by
    /// how hard the launch was. See [`super::knockdown`].
    pub tumble_timer: f32,
    /// Tumble, the part that outlives the helplessness: this body is still
    /// falling out of a launch, so its next landing is a knockdown unless it is
    /// teched.
    ///
    /// two fields because they are two facts. Ultimate's tumble works exactly
    /// this way — control comes back before the tumble does, and you either act
    /// out of it or you hit the floor — and a single timer models neither: too
    /// short and a launch that peaks high lands on its feet as if nothing
    /// happened, too long and the body is helpless for the whole arc.
    pub tumble_until_landing: bool,
    /// This tumble came from a launch too hard to TECH out of.
    ///
    /// ⭐ DECIDED AT THE LAUNCH, because that is the only moment the launch
    /// SPEED exists: by the time the body reaches a wall or the floor, nothing
    /// downstream knows how hard the hit was. Cleared on every tumble entry, so
    /// it cannot latch onto a later, gentler one.
    pub tumble_untechable: bool,
    /// A launch began a tumble and the frame has not reported it yet.
    ///
    /// A resimulation that replays the launch replays this with it.
    pub tumble_unannounced: bool,
    /// A live tech press, waiting for a surface. Expires into a lockout.
    pub tech_press_timer: f32,
    /// No teching until this runs out — the cost of a mistimed one.
    pub tech_lockout_timer: f32,
    /// Knockdown: prone on the floor, with getup options.
    pub knockdown_timer: f32,
    /// Invulnerability from a tech or a getup: the defense, a window of its
    /// own beside [`Self::floor_recovery`]'s action time.
    pub getup_invuln_timer: f32,
    /// Which way the launch that began this tumble threw the body. Decided at
    /// the launch from its velocity; `None` for a tumble with no launch (a
    /// footstool) and for a body that is not tumbling. A picture fact: nothing
    /// in the floor game reads it.
    pub launch_direction: Option<super::knockdown::LaunchDirection>,
    /// The body lies on its face, not on its back. Decided at the launch and
    /// held through the knockdown and the getup that ends it. A picture fact: it changes no
    /// collision and no option.
    pub prone_face_down: bool,
    /// The way out of the floor game the body is committed to, while its
    /// action time runs (ACT3). `None` between recoveries, and for a recovery
    /// whose policy gives it no action time.
    pub floor_recovery: Option<super::knockdown::FloorRecovery>,
    /// How many recoveries this body has taken (wrapping): each episode's
    /// [`super::knockdown::FloorRecovery::occurrence`].
    pub floor_recoveries: u8,
    pub ledge_grab: Option<crate::LedgeGrabState>,
    /// THE WIRE SHE IS HANGING FROM, or `None` for a body that is not on one.
    ///
    /// ⭐ `Option`, LIKE [`Self::ledge_grab`] BESIDE IT, and for the same reason:
    /// "on a wire" is not a flag beside eight fields that mean nothing without
    /// it. One `is_some()` is the whole of the mode test.
    pub wire: Option<WireState>,
    pub gliding: bool,
    pub fast_falling: bool,
    /// This body is in a RUN — grounded, steering the way it is travelling,
    /// at or above [`crate::MovementTuning::run_commit_frac`] of its own top
    /// speed. Written once at the end of the integration step and projected as
    /// `BodyMotionFacts::running`.
    ///
    /// not the traversal dash ([`Self::dash_timer`]), which is a discrete
    /// charge-gated burst a platform-fighter kit deliberately switches OFF. The
    /// running attack reads THIS.
    ///
    /// derived every tick and still SERIALIZED, for the same reason
    /// [`Self::gliding`] and [`Self::fast_falling`] beside it are: a restore
    /// that lands mid-run must not present a standing body for the tick before
    /// the next integration rewrites it.
    pub running: bool,
    pub flight_phase: f32,
    pub phased_jump: PhasedJumpState,
}

impl Default for AxisManeuverState {
    /// No in-flight maneuver: everything zero/false/None except the blink aim
    /// offset, which rests at "one blink forward" (matching the historical
    /// blink-state default).
    fn default() -> Self {
        Self {
            coyote_timer: 0.0,
            drop_through_timer: 0.0,
            rebound_cooldown: 0.0,
            wall_hold: WallHold::None,
            pre_wall_vel: Vec2::ZERO,
            pre_wall_vel_age: 0.0,
            time_off_ledge: crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME,
            ledge_grabs: 0,
            buffer_jump: 0.0,
            jump_squat_timer: 0.0,
            jump_squat_attack: false,
            buffer_burst: 0.0,
            buffer_blink: 0.0,
            dash_timer: 0.0,
            blink: None,
            blink_grace_timer: 0.0,
            held_velocity_timer: 0.0,
            evade: Evade::None,
            evade_invuln_timer: 0.0,
            jab_locks: 0,
            initial_dash_timer: 0.0,
            initial_dash_dir: 0.0,
            prev_steer_dir: 0.0,
            turnaround_timer: 0.0,
            teetering: false,
            air_jump_rise_owned: 0.0,
            ledge_invuln_timer: 0.0,
            ledge_vulnerable_timer: 0.0,
            tumble_timer: 0.0,
            tumble_until_landing: false,
            tumble_untechable: false,
            tumble_unannounced: false,
            tech_press_timer: 0.0,
            tech_lockout_timer: 0.0,
            knockdown_timer: 0.0,
            getup_invuln_timer: 0.0,
            launch_direction: None,
            prone_face_down: false,
            floor_recovery: None,
            floor_recoveries: 0,
            ledge_grab: None,
            wire: None,
            gliding: false,
            fast_falling: false,
            running: false,
            flight_phase: 0.0,
            phased_jump: PhasedJumpState::default(),
        }
    }
}

/// Axis-swept model-owned parameters and persistent maneuver state.
///
/// Cross-variant entry installs a fresh value (default state); a same-variant
/// parameter refresh touches only `params`, so maneuver state is preserved by
/// construction — no external initializer exists or is needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisSweptMotion {
    pub params: AxisSweptParams,
    pub state: AxisManeuverState,
}

impl AxisSweptMotion {
    pub fn new(params: AxisSweptParams) -> Self {
        Self {
            params,
            state: AxisManeuverState::default(),
        }
    }

    /// Take new numbers and keep the maneuver state.
    pub(crate) fn refresh(&mut self, params: AxisSweptParams) {
        // A same-variant refresh preserves private maneuver state — that
        // is the whole point of the in-place path (a live tuning edit
        // must not restart the arc the body is mid-way through). But the
        // JUMP LAW is what gives `phased_jump` its meaning: swapping the
        // law re-interprets, rather than re-tunes, the arc. Drop the arc
        // when the law's variant changes so a dormant phased arc cannot
        // survive a trip through `VelocityCut` and re-arm later.
        if std::mem::discriminant(&self.params.locomotion.jump_law)
            != std::mem::discriminant(&params.locomotion.jump_law)
        {
            self.state.phased_jump.clear();
        }
        self.params = params;
    }
}

impl Default for AxisSweptMotion {
    fn default() -> Self {
        Self::new(AxisSweptParams::default())
    }
}

/// Surface-momentum model-owned parameters and persistent solver state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceMomentumMotion {
    pub params: MomentumParams,
    pub state: SurfaceMotion,
    /// Simulated-depth lane retained through airborne crossover motion.
    pub depth_lane: i8,
    /// The junction half-edge most recently taken (see
    /// [`crate::RouteDeparture`]): keeps a held steering bias from re-opening
    /// the lap it just closed at a loop mouth.
    pub route_memory: Option<crate::RouteDeparture>,
    /// Foreign-lane track the current flight launched coincident with (see
    /// [`crate::OcclusionSpan`]): non-collidable until the body separates.
    /// Empty while riding.
    pub occlusions: crate::DepthOcclusions,
}

impl SurfaceMomentumMotion {
    /// A fresh surface-momentum body begins `Airborne` on the unchanged pose
    /// and velocity; it may attach only through its normal same-tick
    /// contact/sweep rules.
    /// Set the tangential speed of a riding body. Returns `false` when the
    /// body is airborne and there is no tangent to set.
    ///
    /// the SIGN CONVENTION lives here now, not in each caller. The kernel
    /// integrates `v_t += run * accel * dt` with `run = locomotion.x`, so `v_t`
    /// and facing share a sign — a fact Sanic's ball dash had written out in
    /// three separate comments because it was reaching into
    /// [`SurfaceMotion::Riding`] itself.
    ///
    /// returning `false` rather than doing nothing quietly is the point. A
    /// caller that must also handle the airborne case (the ball dash's launch
    /// writes `BodyKinematics::vel` instead) is made to say so; one that has no
    /// airborne answer, like a brake, may ignore it.
    pub fn set_tangential_speed(&mut self, speed: f32) -> bool {
        match &mut self.state {
            SurfaceMotion::Riding { v_t, .. } => {
                *v_t = speed;
                true
            }
            SurfaceMotion::Airborne => false,
        }
    }

    /// Scale the tangential speed of a riding body — a brake or a boost.
    /// Returns `false` when airborne, for the reason above.
    ///
    /// Separate from [`Self::set_tangential_speed`] because scaling preserves
    /// direction and setting does not: a brake that went through the setter would
    /// have to read the current sign back out, which is the reach-in this exists
    /// to remove.
    pub fn scale_tangential_speed(&mut self, factor: f32) -> bool {
        match &mut self.state {
            SurfaceMotion::Riding { v_t, .. } => {
                *v_t *= factor;
                true
            }
            SurfaceMotion::Airborne => false,
        }
    }

    /// The tangential speed of a riding body, or `None` airborne.
    pub fn tangential_speed(&self) -> Option<f32> {
        match &self.state {
            SurfaceMotion::Riding { v_t, .. } => Some(*v_t),
            SurfaceMotion::Airborne => None,
        }
    }

    pub fn new(params: MomentumParams) -> Self {
        Self {
            params,
            state: SurfaceMotion::Airborne,
            depth_lane: 0,
            route_memory: None,
            occlusions: crate::DepthOcclusions::default(),
        }
    }

    /// The params the kernel reads: the authored ones under the body's live
    /// effects (Speed Shoes, a rolling ball's law). The authored params are never written, so an
    /// expiry has nothing to put back, and a re-wear that replaces the params
    /// keeps the effect over the new ones.
    pub fn params_under(&self, effects: &crate::effects::BodyEffects) -> MomentumParams {
        use crate::effects::NumericAttribute;
        let mut params = self.params;
        params.top_speed = effects.resolve(NumericAttribute::TopSpeed, params.top_speed);
        params.ground_accel = effects.resolve(NumericAttribute::GroundAccel, params.ground_accel);
        params.friction = effects.resolve(NumericAttribute::GroundFriction, params.friction);
        params.brake = effects.resolve(NumericAttribute::GroundBrake, params.brake);
        params
    }
}

/// The one movement-policy component carried by a movable body.
///
/// Absence is not a policy: every integrated body carries a variant from
/// spawn, and no query may interpret a missing component as axis-swept.
/// Runtime swaps go through [`switch_motion_model`] so destination-private
/// state is initialized without touching unrelated body state.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(super::SettledMotion)]
pub enum MotionModel {
    AxisSwept(AxisSweptMotion),
    SurfaceMomentum(SurfaceMomentumMotion),
    AdhesiveCrawler(AdhesiveCrawlerMotion),
    /// In a box, so that only a body that has one pays for its bytes.
    Custom(Box<CustomMotion>),
}

impl Default for MotionModel {
    fn default() -> Self {
        Self::AxisSwept(AxisSweptMotion::default())
    }
}

/// The distance (px) a constant deceleration `decel` (px/s²) takes to stop a
/// body from `speed` (px/s). A body with no deceleration does not stop.
fn distance_to_stop(speed: f32, decel: f32) -> f32 {
    if decel <= 0.0 {
        return f32::INFINITY;
    }
    speed * speed / (2.0 * decel)
}

/// Signed travel at constant deceleration. Travel stops when speed reaches zero.
pub fn coast_displacement(speed: f32, decel: f32, duration: f32) -> f32 {
    if decel <= 0.0 {
        return speed * duration;
    }
    if decel == f32::INFINITY {
        return 0.0;
    }
    let moving_time = duration.min(speed.abs() / decel);
    moving_time * (speed - 0.5 * (decel * moving_time) * speed.signum())
}

impl MotionModel {
    /// A new body of `spec`, with the first state of its policy.
    pub fn of_spec(spec: MotionModelSpec) -> Self {
        match spec {
            MotionModelSpec::AxisSwept(params) => Self::axis_swept(params),
            MotionModelSpec::SurfaceMomentum(params) => Self::surface_momentum(params),
            MotionModelSpec::AdhesiveCrawler(params) => Self::adhesive_crawler(params),
            MotionModelSpec::Custom { kernel, params, walker } => Self::Custom(Box::new(CustomMotion::new(kernel, params, walker))),
        }
    }

    /// The axis-swept motion, for a rule about its parameters or its state. Ask
    /// this instead of a match on the variant: a game's own kernel answers with
    /// the walker under it.
    pub fn axis(&self) -> Option<&AxisSweptMotion> {
        match self {
            Self::AxisSwept(axis) => Some(axis),
            Self::Custom(custom) => Some(&custom.walker),
            Self::SurfaceMomentum(_) | Self::AdhesiveCrawler(_) => None,
        }
    }

    /// Mutable form of [`Self::axis`].
    pub fn axis_mut(&mut self) -> Option<&mut AxisSweptMotion> {
        match self {
            Self::AxisSwept(axis) => Some(axis),
            Self::Custom(custom) => Some(&mut custom.walker),
            Self::SurfaceMomentum(_) | Self::AdhesiveCrawler(_) => None,
        }
    }

    /// The surface-momentum motion, on a surface or in the air.
    pub fn momentum(&self) -> Option<&SurfaceMomentumMotion> {
        match self {
            Self::SurfaceMomentum(momentum) => Some(momentum),
            Self::AxisSwept(_) | Self::AdhesiveCrawler(_) | Self::Custom(_) => None,
        }
    }

    /// Mutable form of [`Self::momentum`].
    pub fn momentum_mut(&mut self) -> Option<&mut SurfaceMomentumMotion> {
        match self {
            Self::SurfaceMomentum(momentum) => Some(momentum),
            Self::AxisSwept(_) | Self::AdhesiveCrawler(_) | Self::Custom(_) => None,
        }
    }

    /// The crawler's motion, attached or falling.
    pub fn crawler(&self) -> Option<&AdhesiveCrawlerMotion> {
        match self {
            Self::AdhesiveCrawler(crawler) => Some(crawler),
            Self::AxisSwept(_) | Self::SurfaceMomentum(_) | Self::Custom(_) => None,
        }
    }

    /// Mutable form of [`Self::crawler`].
    pub fn crawler_mut(&mut self) -> Option<&mut AdhesiveCrawlerMotion> {
        match self {
            Self::AdhesiveCrawler(crawler) => Some(crawler),
            Self::AxisSwept(_) | Self::SurfaceMomentum(_) | Self::Custom(_) => None,
        }
    }

    /// Whether the body moves by the crawler's law.
    pub fn is_crawler(&self) -> bool {
        self.crawler().is_some()
    }

    /// Whether the body holds a surface with the crawler's law now.
    pub fn crawler_attached(&self) -> bool {
        self.crawler().is_some_and(|crawler| crawler.state.is_attached())
    }

    /// Whether a momentum body rides a surface now.
    pub fn riding_surface(&self) -> bool {
        self.momentum().is_some_and(|momentum| {
            matches!(momentum.state, super::surface_momentum::SurfaceMotion::Riding { .. })
        })
    }

    /// True when the body grips a surface above it in its gravity frame.
    pub fn grips_ceiling(&self, material: crate::frame::BodyMaterial, down: Vec2) -> bool {
        let grips = match self {
            Self::Custom(custom) => custom.traits().grips_ceiling,
            _ => self.crawler_attached(),
        };
        grips && material.orthogonal().y_axis.dot(down) < -0.5
    }

    /// Convert facing between body material and the policy's control axes.
    pub fn project_facing(&self, material: crate::frame::BodyMaterial, facing: f32, reference_side: Vec2) -> f32 {
        match self {
            // A crawler commands direction along its oriented route.
            Self::AdhesiveCrawler(_) => super::adhesive_crawler::route_facing(material, facing),
            _ => material.project_facing(facing, reference_side),
        }
    }

    pub fn axis_swept(params: AxisSweptParams) -> Self {
        Self::AxisSwept(AxisSweptMotion::new(params))
    }

    pub fn surface_momentum(params: MomentumParams) -> Self {
        Self::SurfaceMomentum(SurfaceMomentumMotion::new(params))
    }

    pub fn adhesive_crawler(params: CrawlerParams) -> Self {
        Self::AdhesiveCrawler(AdhesiveCrawlerMotion::new(params))
    }

    /// The ground distance (px) this body needs to stop from `speed` (px/s)
    /// along its side axis, if it brakes as hard as its law lets it.
    ///
    /// A brain asks this before it lets a fast body run at a ledge: a margin
    /// of one body width is enough for a walker and too short for a body
    /// that coasts. The law owns the braking rate, so the law answers. Each
    /// law takes the stronger of its two ground rates (input against the
    /// motion, hands off). The responsive law uses the sum of run acceleration
    /// and ground friction for both.
    /// A crawler sets its speed directly and stops at once.
    pub fn ground_stop_distance(&self, speed: f32) -> f32 {
        let decel = match self {
            Self::AxisSwept(axis) => axis.params.locomotion.ground_brake(),
            Self::Custom(custom) => custom.traits().brake,
            Self::SurfaceMomentum(motion) => motion.params.brake.max(motion.params.friction),
            Self::AdhesiveCrawler(_) => return 0.0,
        };
        distance_to_stop(speed, decel)
    }

    /// The ground distance (px) this body slides from `speed` (px/s) with no
    /// stick: the slide of a body that a move roots
    /// (`MoveGates::roots_steering`). A body that brakes hardest with the
    /// stick against its motion slides farther than
    /// [`Self::ground_stop_distance`] here: Sanic coasts at `friction` 400
    /// px/s², not at `brake` 1800.
    pub fn ground_coast_distance(&self, speed: f32) -> f32 {
        distance_to_stop(speed, self.ground_coast_deceleration())
    }

    /// Ground braking rate with no steering input. A crawler stops immediately.
    pub fn ground_coast_deceleration(&self) -> f32 {
        match self {
            Self::AxisSwept(axis) => axis.params.locomotion.ground_coast_deceleration(),
            Self::Custom(custom) => custom.traits().coast,
            Self::SurfaceMomentum(motion) => motion.params.friction,
            Self::AdhesiveCrawler(_) => f32::INFINITY,
        }
    }

    /// Seconds left in a committed jump-squat, or `0.0` for a policy that has
    /// no such thing. The projection an OBSERVER wants: "is this body crouching
    /// before a leap" is asked of any body, and only one variant can answer it.
    pub fn jump_squat_remaining(&self) -> f32 {
        self.axis().map_or(0.0, |axis| axis.state.jump_squat_timer)
    }

    /// Stay on the floor: drop the leap a jump squat owes. The action authority
    /// calls this when it accepts a move that keeps the floor. `false` when no
    /// squat was running.
    pub fn cancel_jump_squat(&mut self) -> bool {
        self.axis_mut().is_some_and(|axis| {
            axis.state.jump_squat_attack = false;
            std::mem::take(&mut axis.state.jump_squat_timer) > 0.0
        })
    }

    /// The gravity multiplier this body is under: its live effects on
    /// [`NumericAttribute::Gravity`], or `1.0` (the identity of the product it
    /// joins) for a policy that does not read them.
    ///
    /// [`NumericAttribute::Gravity`]: crate::effects::NumericAttribute::Gravity
    pub fn gravity_modifier(&self, effects: &crate::effects::BodyEffects) -> f32 {
        match self {
            Self::AxisSwept(_) | Self::Custom(_) => effects.resolve(crate::effects::NumericAttribute::Gravity, 1.0),
            Self::SurfaceMomentum(_) | Self::AdhesiveCrawler(_) => 1.0,
        }
    }

    /// Put this body under a timed gravity multiplier from the maneuver
    /// source ([`EffectSource::MANEUVER_GRAVITY`]): the latest request replaces
    /// the last. A non-positive duration ends it.
    ///
    /// ⚠ THE BOOL IS NOT DECORATION. `false` means the request reached a body
    /// whose policy cannot float (a momentum or crawler body); nothing is
    /// applied, and a caller that ignores it has authored a move that silently
    /// does nothing.
    ///
    /// [`EffectSource::MANEUVER_GRAVITY`]: crate::effects::EffectSource::MANEUVER_GRAVITY
    pub fn set_gravity_modifier(&self, effects: &mut crate::effects::BodyEffects, scale: f32, seconds: f32) -> bool {
        match self {
            Self::AxisSwept(_) | Self::Custom(_) => {
                effects.apply(crate::effects::EffectSource::MANEUVER_GRAVITY, crate::effects::NumericAttribute::Gravity,
                    crate::effects::NumericOp::Mul(scale), seconds);
                true
            }
            Self::SurfaceMomentum(_) | Self::AdhesiveCrawler(_) => false,
        }
    }

    /// Prevent steering and friction on the held axes for `seconds`.
    /// Returns whether the movement policy supports a hold.
    pub fn hold_velocity(&mut self, seconds: f32) -> bool {
        match self {
            Self::AxisSwept(AxisSweptMotion { state, .. }) => {
                state.held_velocity_timer = seconds.max(0.0);
                true
            }
            Self::Custom(custom) => {
                custom.walker.state.held_velocity_timer = seconds.max(0.0);
                true
            }
            Self::AdhesiveCrawler(crawler) => {
                crawler.hold_velocity(seconds);
                true
            }
            Self::SurfaceMomentum(_) => false,
        }
    }

    /// End this body's tumble because an action it pressed was ACCEPTED.
    /// Returns whether a tumble ended: `false` while the launch still holds it
    /// helpless, when it is not tumbling, and for a policy with no tumble.
    ///
    /// The jump act-out is this kernel's own verb and stays in
    /// `tick_knockdown`; a move is accepted by the action authority after the
    /// kernel steps, so that authority calls this at its start cut. A press
    /// it refuses leaves the tumble, and the knockdown it lands in, alone.
    pub fn act_out_of_tumble(&mut self) -> bool {
        let Some(AxisSweptMotion { state, .. }) = self.axis_mut() else { return false };
        if !state.tumble_until_landing || state.tumble_timer > 0.0 {
            return false;
        }
        state.tumble_until_landing = false;
        state.tech_press_timer = 0.0;
        true
    }

    /// End this body's tumble because a saddle took it: the body is carried,
    /// not falling, so the tumble that lasts "until landing" is over, with no
    /// knockdown and no tech. Unlike [`Self::act_out_of_tumble`] this also ends
    /// the helpless window. Returns whether a tumble ended.
    ///
    /// A hit taken in the saddle starts a new tumble, and the policy that ends
    /// a ride reads that one. Measured 2026-12-16, the Admiral at rung 5: he
    /// called his shark in the last of a launch's helpless window, the tumble
    /// outlived the call, and the shark threw him off as launched one tick
    /// after he boarded it.
    pub fn end_tumble_in_a_saddle(&mut self) -> bool {
        let Some(AxisSweptMotion { state, .. }) = self.axis_mut() else { return false };
        if !state.tumble_until_landing {
            return false;
        }
        state.tumble_until_landing = false;
        state.tumble_timer = 0.0;
        state.tech_press_timer = 0.0;
        state.launch_direction = None;
        true
    }

    /// Has this body caught hold of a ledge? `false` for a policy that has
    /// no such thing. The sibling of [`Self::jump_squat_remaining`], and it
    /// exists for the same reason: a hang holds a body against its frame's pull
    /// WITHOUT producing a contact, so `SupportFact` cannot see it, and
    /// "is this body still falling" is asked of any body while only one variant
    /// can answer it. Asking by matching the variant at the call site is how the
    /// question ends up answered two different ways.
    pub fn holds_a_ledge(&self) -> bool {
        self.axis().is_some_and(|axis| axis.state.ledge_grab.is_some())
    }

    /// This body's shield resource, or [`ShieldTuning::OFF`] for a policy
    /// that has no guard. The sibling of [`Self::jump_squat_remaining`]: the
    /// damage resolver has to spend the guard it just granted, and matching the
    /// variant at that call site is how one rule ends up spelled twice.
    pub fn shield_tuning(&self) -> crate::ShieldTuning {
        self.axis().map_or(crate::ShieldTuning::OFF, |axis| axis.params.abilities.shield)
    }

    /// This body's authored air-jump budget — the number a refresh restores.
    ///
    /// The sibling of [`Self::shield_tuning`], and it exists for the same
    /// reason: a caller holding the model should not have to know which policy
    /// keeps the number, and a policy with no air jumps answers `0` rather than
    /// forcing a match at every site.
    pub fn air_jumps(&self) -> u8 {
        match self {
            Self::AxisSwept(axis) => axis.params.locomotion.air_jumps,
            Self::Custom(custom) => custom.traits().air_jumps,
            Self::SurfaceMomentum(_) | Self::AdhesiveCrawler(_) => 0,
        }
    }

    /// This body's footstool rules, or [`FootstoolTuning::OFF`] for a policy
    /// that has none. The sibling of [`Self::shield_tuning`].
    pub fn footstool_tuning(&self) -> crate::FootstoolTuning {
        self.axis().map_or(crate::FootstoolTuning::OFF, |axis| axis.params.abilities.footstool)
    }

    /// What a full-deflection direct command means for this body, in px/s.
    ///
    /// The projection a CONTROLLER wants, and the sibling of
    /// [`Self::jump_squat_remaining`]: `ActorControlFrame::velocity_target` is an
    /// ABSOLUTE world-space velocity, so anything turning a normalized stick into
    /// one needs the body's own top speed. Every movement policy can name that
    /// number in its own words, which is exactly why the question belongs here —
    /// asking the body's *actor configuration* instead makes a generic controlled
    /// seam depend on one game's authoring types.
    pub fn commanded_top_speed(&self, effects: &crate::effects::BodyEffects) -> f32 {
        match self {
            Self::SurfaceMomentum(momentum) => momentum.params_under(effects).top_speed,
            _ => self.unboosted_top_speed(),
        }
    }

    /// The body's own top speed without its live effects (Speed Shoes).
    ///
    /// A picture asks this, not [`Self::commanded_top_speed`]: a classic
    /// momentum runner shows its full-speed run at its ordinary top speed, and
    /// a boost does not move that line.
    pub fn unboosted_top_speed(&self) -> f32 {
        match self {
            Self::AxisSwept(axis) => axis.params.locomotion.max_run_speed,
            Self::Custom(custom) => custom.traits().top_speed,
            Self::SurfaceMomentum(momentum) => momentum.params.top_speed,
            Self::AdhesiveCrawler(crawler) => crawler.params.crawl_speed,
        }
    }

    /// The speed along the surface that the body rides or clings to.
    pub fn ground_speed(&self, velocity: Vec2) -> Option<f32> {
        match self {
            Self::SurfaceMomentum(momentum) => match momentum.state {
                SurfaceMotion::Riding { v_t, .. } => Some(v_t.abs()),
                _ => None,
            },
            Self::AdhesiveCrawler(crawler) if crawler.state.is_attached() => Some(velocity.length()),
            Self::Custom(custom) => custom.traits().ground_speed,
            _ => None,
        }
    }

    pub const fn kind(&self) -> MotionModelKind {
        match self {
            Self::AxisSwept(_) => MotionModelKind::AxisSwept,
            Self::SurfaceMomentum(_) => MotionModelKind::SurfaceMomentum,
            Self::AdhesiveCrawler(_) => MotionModelKind::AdhesiveCrawler,
            Self::Custom(_) => MotionModelKind::Custom,
        }
    }

    pub fn spec(&self) -> MotionModelSpec {
        match self {
            Self::AxisSwept(motion) => MotionModelSpec::AxisSwept(motion.params),
            Self::SurfaceMomentum(motion) => MotionModelSpec::SurfaceMomentum(motion.params),
            Self::AdhesiveCrawler(motion) => MotionModelSpec::AdhesiveCrawler(motion.params),
            Self::Custom(motion) => MotionModelSpec::Custom {
                kernel: motion.kernel, params: motion.params, walker: motion.walker.params,
            },
        }
    }

    /// Model-internal half of a policy request: refresh parameters in place on
    /// a same-variant spec, install a fresh destination on a cross-variant one.
    ///
    /// Every variant carries its private state inside the variant value, so
    /// this IS the complete transition; [`switch_motion_model`] is the named
    /// runtime seam over it.
    pub fn apply_spec(&mut self, spec: MotionModelSpec) {
        match (self, spec) {
            (Self::AxisSwept(current), MotionModelSpec::AxisSwept(params)) => {
                current.refresh(params);
            }
            (Self::SurfaceMomentum(current), MotionModelSpec::SurfaceMomentum(params)) => {
                current.params = params;
            }
            (Self::AdhesiveCrawler(current), MotionModelSpec::AdhesiveCrawler(params)) => {
                current.params = params;
            }
            // One kernel keeps its state and takes the new numbers.
            (Self::Custom(current), MotionModelSpec::Custom { kernel, params, walker }) if current.kernel == kernel => {
                current.params = params;
                current.walker.refresh(walker);
            }
            (slot, spec) => *slot = Self::of_spec(spec),
        }
    }
}

/// THE runtime policy-transition operation (see the module doc for the
/// semantics). Shared body state — position, velocity, facing, size, body
/// mode, abilities, resources, health, identity, controller ownership — is
/// deliberately not an argument of the destination initializer and therefore
/// cannot be reset here. Every destination's fresh private state lives inside
/// the new variant value (default maneuver state / Airborne / detached), so
/// no cluster is touched: resource COUNTS (dash charges, air jumps), recharge
/// cooldowns, and ability mode facts (`fly_enabled`) survive by construction.
pub fn switch_motion_model(model: &mut MotionModel, spec: MotionModelSpec) {
    model.apply_spec(spec);
}

/// Returns the seconds of hard control lock the caller must record on the
/// body's combat state; `0.0` when the tumble this started already owns
/// control, because the floor game neutralizes input for as long as it runs and
/// a second lock beside it would only disagree with it.
///
/// the split is the mechanic. Ultimate footstools two different things:
/// a GROUNDED victim has nowhere to be shoved and takes a brief flinch — which
/// is what makes a grounded footstool a combo starter rather than a punish —
/// while an AIRBORNE one is driven down into a tumble it cannot cancel early.
/// Both are techable on landing, and that comes free: the tech window is the
/// floor game's, and this hands the body to it.
pub fn footstool_victim(
    model: &mut MotionModel,
    kinematics: &mut crate::BodyKinematics,
    grounded: bool,
    gravity_dir: Vec2,
    rules: crate::FootstoolTuning,
) -> f32 {
    if grounded {
        return rules.flinch_time;
    }
    // SET, not add: a body arriving at terminal velocity and one barely
    // falling must be driven down at the same speed, or being stood on costs
    // more the further your attacker fell to reach you.
    let along = kinematics.vel.dot(gravity_dir);
    kinematics.vel -= gravity_dir * (along - rules.press_speed);
    let Some(axis) = model.axis_mut() else {
        return rules.flinch_time;
    };
    if super::knockdown::tumble_from_footstool(&mut axis.state, axis.params, rules.air_tumble_time)
    {
        0.0
    } else {
        // A body that does not tumble still owes the shove a beat.
        rules.flinch_time
    }
}

/// PUT A BODY ON A WIRE — the typed content→movement op the flyline enters
/// through, and the only way [`AxisManeuverState::wire`] is ever set.
///
/// The caller supplies the ROPE and the anchor is derived from it: a wire comes
/// down out of the sky directly above her, so the swing starts at rest
/// (`angle == 0`) and every pixel of horizontal travel is one the player asked
/// for.
///
/// ⛔ NON-AXIS POLICIES HAVE NO WIRE and refuse, exactly as
/// [`knock_off_ledge`] does. A crawler on a rope is a different mechanic and
/// pretending otherwise would silently do nothing.
///
/// Returns false if the body runs another policy, or if the rope is degenerate
/// (a zero-length wire has no angle and its pendulum is undefined).
#[allow(clippy::too_many_arguments)]
pub fn catch_the_wire(
    model: &mut MotionModel,
    pos: Vec2,
    frame: crate::MotionFrame,
    rope_length: f32,
    lift_s: f32,
    winch_speed: f32,
    max_angle: f32,
    swing_accel: f32,
    release_rise: f32,
) -> bool {
    let Some(axis) = model.axis_mut() else {
        return false;
    };
    if !(rope_length > f32::EPSILON) || !(lift_s > 0.0) {
        return false;
    }
    axis.state.wire = Some(WireState {
        // Straight up from her, in the frame's own up: `down()` is toward the
        // feet, so the sky is the other way.
        anchor: pos - frame.down() * rope_length,
        length: rope_length,
        angle: 0.0,
        ang_vel: 0.0,
        winch_speed,
        lift_remaining_s: lift_s,
        lift_total_s: lift_s,
        max_angle,
        swing_accel,
        release_rise,
        held: false,
        reel_speed: 0.0,
        min_length: 0.0,
        max_length: 0.0,
        release_hop: 0.0,
    });
    // ⛔⛔ AND THE MANEUVERS SHE WAS MID-WAY THROUGH ARE OVER. A dash timer that
    // survived the catch resumes on the frame the wire lets go and fires her
    // sideways out of her own recovery; the same is true of a jump squat owed a
    // leap. Being lifted out of the scene outranks being busy — the rule
    // `integrate_submerged_clusters` states for the trapdoor.
    axis.state.dash_timer = 0.0;
    axis.state.jump_squat_timer = 0.0;
    axis.state.jump_squat_attack = false;
    true
}

/// HANG A BODY FROM A GRAPPLE — a held wire from `anchor`, wherever the line
/// bit, rather than the flyline's wire straight overhead.
///
/// ⭐⭐ THE SWING STARTS WHERE AND HOW FAST SHE ALREADY IS. The rope's length is
/// her distance from the anchor, its angle is where she hangs from it, and the
/// part of her velocity along the swing's tangent becomes its angular speed, so
/// a running or falling grab keeps its momentum and turns it into the swing.
/// (The part along the rope is what a taut rope takes: it does not stretch.)
///
/// Refuses — returns false and changes nothing — on a non-axis policy (no
/// pendulum), a degenerate rope, a rope longer than `rope.max_length`, or a bite
/// farther round than `rope.max_angle` (level with or below her: a rope does
/// not hold a body up from beneath; the caller pulls her instead).
pub fn catch_the_grapple(
    model: &mut MotionModel,
    pos: Vec2,
    vel: Vec2,
    frame: crate::MotionFrame,
    anchor: Vec2,
    rope: GrappleRope,
) -> bool {
    let Some(axis) = model.axis_mut() else {
        return false;
    };
    let local = frame.to_local(pos - anchor);
    let length = local.length();
    if !(length > f32::EPSILON) || length > rope.max_length {
        return false;
    }
    // Local `+y` is toward the feet: hanging straight down is angle zero.
    let angle = local.x.atan2(local.y);
    if !(angle.abs() <= rope.max_angle) {
        return false;
    }
    let tangent = Vec2::new(angle.cos(), -angle.sin());
    let ang_vel = frame.to_local(vel).dot(tangent) / length;
    axis.state.wire = Some(WireState {
        anchor,
        length,
        angle,
        ang_vel,
        winch_speed: rope.winch_speed,
        lift_remaining_s: 0.0,
        lift_total_s: 0.0,
        max_angle: rope.max_angle,
        swing_accel: rope.swing_accel,
        release_rise: 0.0,
        held: true,
        reel_speed: rope.reel_speed,
        // A bite closer than the authored minimum is not stretched out to it.
        min_length: rope.min_length.min(length),
        max_length: rope.max_length,
        release_hop: rope.release_hop,
    });
    axis.state.dash_timer = 0.0;
    axis.state.jump_squat_timer = 0.0;
    axis.state.jump_squat_attack = false;
    axis.state.buffer_jump = 0.0;
    true
}

/// LET GO OF A HELD WIRE — she leaves with the swing's own speed and nothing
/// added: the grapple's second press. Unlike [`cut_the_wire`] this IS a
/// release, and it is the wire's write of her exit velocity.
///
/// Returns the velocity she leaves with, or `None` (and writes nothing) if she
/// is on no held wire.
pub fn let_go_of_the_wire(model: &mut MotionModel, frame: crate::MotionFrame) -> Option<Vec2> {
    let Some(axis) = model.axis_mut() else {
        return None;
    };
    let wire = axis.state.wire.filter(|wire| wire.held)?;
    axis.state.wire = None;
    Some(wire.exit_velocity(frame, 0.0))
}

/// CUT THE WIRE — she is off it, and whatever velocity she has now is hers.
///
/// ⛔⛔ THIS IS NOT THE RELEASE. The release at the end of the lift is the
/// kernel's, and it WRITES an exit velocity ([`WireState::release_rise`] plus
/// the swing's own tangential speed). This is the interruption: a hit, a death,
/// a body that left the world. It writes NO velocity, because the thing that
/// interrupted the wire is the thing that owns the body's motion now — a cut
/// that also launched her would be the second authority that deleted the
/// trapdoor's leap for a month.
///
/// Returns true if she was actually on one.
pub fn cut_the_wire(model: &mut MotionModel) -> bool {
    let Some(axis) = model.axis_mut() else {
        return false;
    };
    axis.state.wire.take().is_some()
}

/// Drop any active ledge grab because the body was hit, arming a brief
/// re-grab lockout on the shared ledge cluster. Returns true if it was
/// hanging (so the caller can react — e.g. let the knockback carry it).
/// The typed combat→movement op over the axis policy's private hang state;
/// non-axis policies have no ledge grab and return false.
pub fn knock_off_ledge(model: &mut MotionModel, ledge: &mut BodyLedgeState) -> bool {
    let Some(axis) = model.axis_mut() else {
        return false;
    };
    if axis.state.ledge_grab.take().is_some() {
        ledge.release_cooldown = ledge.release_cooldown.max(axis.params.abilities.ledge.knock_off_cooldown);
        // ⛔⛔ AND THE CATCH'S UNVESTED PROTECTION GOES WITH THE CATCH. A ledge
        // catch arms its earned invulnerability immediately but holds it behind
        // `ledge_vulnerable_timer` — those are the exposed frames a hit is meant
        // to land in. Leaving the pending grant here meant a fighter struck
        // during its vulnerable catch launched away, the exposure ran out in
        // midair, and the protection it never got to use switched on: intangible
        // in the air, nowhere near the edge that granted it.
        //
        // ⭐ ONLY THE UNVESTED HALF. A window that has already opened
        // (`ledge_vulnerable_timer <= 0.0`) is protection the body is legitimately
        // spending, and it survives ledge transitions on purpose.
        if axis.state.ledge_vulnerable_timer > 0.0 {
            axis.state.ledge_vulnerable_timer = 0.0;
            axis.state.ledge_invuln_timer = 0.0;
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod ledge_knock_off_tests {
    use super::*;
    use crate::ledge_grab::{LedgeContact, LedgeGrabState};

    fn hanging() -> LedgeGrabState {
        LedgeGrabState::hanging(LedgeContact {
            wall_normal_x: 1.0,
            anchor: Vec2::ZERO,
            climb_target: Vec2::ZERO,
        })
    }

    #[test]
    fn getting_hit_knocks_the_player_off_a_ledge_grab() {
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        let MotionModel::AxisSwept(axis) = &mut model else {
            unreachable!();
        };
        axis.state.ledge_grab = Some(hanging());
        let mut ledge = BodyLedgeState {
            release_cooldown: 0.0,
            ..Default::default()
        };
        assert!(
            knock_off_ledge(&mut model, &mut ledge),
            "was hanging → reports knocked off"
        );
        let MotionModel::AxisSwept(axis) = &model else {
            unreachable!();
        };
        assert!(
            axis.state.ledge_grab.is_none(),
            "ledge grab cleared so the player falls"
        );
        assert!(
            ledge.release_cooldown >= crate::body_clusters::LEDGE_KNOCK_OFF_COOLDOWN,
            "re-grab lockout armed"
        );
    }

    #[test]
    fn knock_off_is_a_noop_when_not_grabbing() {
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        let mut ledge = BodyLedgeState::default();
        assert!(!knock_off_ledge(&mut model, &mut ledge));
        assert_eq!(
            ledge.release_cooldown, 0.0,
            "no lockout when nothing to drop"
        );

        // A non-axis policy has no ledge grab to drop.
        let mut momentum = MotionModel::surface_momentum(MomentumParams::default());
        assert!(!knock_off_ledge(&mut momentum, &mut ledge));
        assert_eq!(ledge.release_cooldown, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::super::surface_momentum::{SurfaceMotion, SurfaceRef};
    use super::*;

    #[test]
    fn same_surface_model_parameter_refresh_preserves_runtime_state() {
        let riding = SurfaceMotion::Riding {
            on: SurfaceRef::Chain(3),
            s: 42.0,
            v_t: -700.0,
        };
        let mut model = MotionModel::surface_momentum(MomentumParams::default());
        let MotionModel::SurfaceMomentum(motion) = &mut model else {
            unreachable!();
        };
        motion.state = riding;
        motion.depth_lane = -1;

        let mut updated = MomentumParams::default();
        updated.top_speed += 100.0;
        model.apply_spec(MotionModelSpec::SurfaceMomentum(updated));

        let MotionModel::SurfaceMomentum(motion) = model else {
            panic!("same-variant refresh changed movement policy");
        };
        assert_eq!(motion.state, riding);
        assert_eq!(motion.depth_lane, -1);
        assert_eq!(motion.params, updated);
    }

    /// A boost (speed shoes) moves the top speed a controller commands, and
    /// not the top speed a picture measures a run against. The ground speed is
    /// the ridden tangent speed, and there is none in the air.
    #[test]
    fn a_boost_moves_the_commanded_top_speed_only() {
        let params = MomentumParams::default();
        let mut model = MotionModel::surface_momentum(params);
        let mut effects = crate::effects::BodyEffects::default();
        effects.apply(crate::effects::EffectSource::named("test.shoes"), crate::effects::NumericAttribute::TopSpeed,
            crate::effects::NumericOp::Mul(1.4), 8.0);
        assert_eq!(model.commanded_top_speed(&effects), params.top_speed * 1.4);
        assert_eq!(model.unboosted_top_speed(), params.top_speed);
        assert_eq!(model.ground_speed(Vec2::ZERO), None);

        let MotionModel::SurfaceMomentum(motion) = &mut model else {
            unreachable!();
        };
        motion.state = SurfaceMotion::Riding {
            on: SurfaceRef::Chain(0),
            s: 0.0,
            v_t: -700.0,
        };
        assert_eq!(model.ground_speed(Vec2::ZERO), Some(700.0));
    }

    #[test]
    fn same_axis_model_parameter_refresh_preserves_phased_jump_state() {
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        let MotionModel::AxisSwept(motion) = &mut model else {
            unreachable!();
        };
        motion.state.phased_jump.begin(2);
        motion.state.phased_jump.cancel_hold();
        motion.state.coyote_timer = 0.075;

        let mut updated = AxisSweptParams::default();
        updated.locomotion.max_run_speed += 25.0;
        switch_motion_model(&mut model, MotionModelSpec::AxisSwept(updated));

        let MotionModel::AxisSwept(motion) = model else {
            panic!("same-variant refresh changed movement policy");
        };
        assert_eq!(motion.params, updated);
        assert_eq!(
            motion.state.phased_jump,
            PhasedJumpState {
                active: true,
                launch_band: 2,
                hold_cancelled: true,
            },
            "a live tuning refresh must not restart or reinterpret the active arc"
        );
        assert_eq!(motion.state.coyote_timer, 0.075);
    }

    #[test]
    fn cross_model_transition_resets_only_destination_private_state() {
        let mut model = MotionModel::surface_momentum(MomentumParams::default());
        model.apply_spec(MotionModelSpec::AxisSwept(AxisSweptParams::default()));
        assert_eq!(model.kind(), MotionModelKind::AxisSwept);

        model.apply_spec(MotionModelSpec::SurfaceMomentum(MomentumParams::default()));
        let MotionModel::SurfaceMomentum(motion) = model else {
            panic!("surface destination was not installed");
        };
        assert_eq!(motion.state, SurfaceMotion::Airborne);
        assert_eq!(motion.depth_lane, 0);
    }

    #[test]
    fn a_fresh_crawler_begins_detached_and_a_crawler_refresh_keeps_attachment() {
        use super::super::adhesive_crawler::CrawlerState;

        let mut model = MotionModel::adhesive_crawler(CrawlerParams::default());
        let MotionModel::AdhesiveCrawler(motion) = &model else {
            panic!("crawler variant was not installed");
        };
        assert!(!motion.state.is_attached(), "fresh crawler begins detached");

        let MotionModel::AdhesiveCrawler(motion) = &mut model else {
            unreachable!();
        };
        motion.state = CrawlerState::attached(crate::Vec2::new(-1.0, 0.0));
        let mut updated = CrawlerParams::default();
        updated.crawl_speed += 25.0;
        model.apply_spec(MotionModelSpec::AdhesiveCrawler(updated));
        let MotionModel::AdhesiveCrawler(motion) = &model else {
            panic!("same-variant refresh changed movement policy");
        };
        assert_eq!(
            motion.state.attachment(),
            Some(crate::movement::CrawlAttachment::Block {
                normal: crate::Vec2::new(-1.0, 0.0),
            }),
            "same-variant refresh preserves the clung surface"
        );
        assert_eq!(motion.params, updated);
    }
}

#[cfg(test)]
mod tangential_op_tests {
    use super::super::surface_momentum::{SurfaceMotion, SurfaceRef};
    use super::*;

    fn riding(v_t: f32) -> SurfaceMomentumMotion {
        let mut m = SurfaceMomentumMotion::new(MomentumParams::default());
        m.state = SurfaceMotion::Riding {
            on: SurfaceRef::Chain(0),
            s: 0.0,
            v_t,
        };
        m
    }

    /// Setting replaces, scaling preserves direction — the reason these are
    /// two operations rather than one. A brake routed through the setter would
    /// have to read the sign back out, which is the reach-in they exist to
    /// remove.
    #[test]
    fn set_replaces_and_scale_preserves_direction() {
        let mut m = riding(-700.0);
        assert!(m.scale_tangential_speed(0.5));
        assert_eq!(
            m.tangential_speed(),
            Some(-350.0),
            "a brake reversed the ride's direction"
        );
        assert!(m.set_tangential_speed(120.0));
        assert_eq!(m.tangential_speed(), Some(120.0));
    }

    /// the property the typed op ADDS: an airborne body says so.
    ///
    /// The launch has an answer (write the kinematic velocity along the local side axis); the
    /// brake does not, and silently doing nothing is correct for it. Both are now a visible
    /// `bool` rather than a branch each site had to remember to write.
    #[test]
    fn an_airborne_body_refuses_a_tangential_op_rather_than_absorbing_it() {
        let mut m = SurfaceMomentumMotion::new(MomentumParams::default());
        assert!(
            matches!(m.state, SurfaceMotion::Airborne),
            "a fresh surface-momentum body begins airborne"
        );
        assert!(
            !m.set_tangential_speed(500.0),
            "an airborne body reported that it set a tangential speed it has no \
             tangent for"
        );
        assert!(!m.scale_tangential_speed(0.5));
        assert_eq!(
            m.tangential_speed(),
            None,
            "an airborne body reported a tangential speed"
        );
        assert!(
            matches!(m.state, SurfaceMotion::Airborne),
            "a refused op still changed the motion state"
        );
    }
}

#[cfg(test)]
mod ledge_catch_grant_tests {
    use super::*;
    use crate::ledge_grab::{LedgeContact, LedgeGrabState};

    fn caught(vulnerable: f32, earned: f32) -> (MotionModel, BodyLedgeState) {
        let mut model = MotionModel::AxisSwept(Default::default());
        if let MotionModel::AxisSwept(axis) = &mut model {
            axis.state.ledge_grab = Some(LedgeGrabState::hanging(LedgeContact {
                wall_normal_x: 1.0,
                anchor: Vec2::ZERO,
                climb_target: Vec2::ZERO,
            }));
            axis.state.ledge_vulnerable_timer = vulnerable;
            axis.state.ledge_invuln_timer = earned;
        }
        (model, BodyLedgeState::default())
    }

    fn timers(model: &MotionModel) -> (f32, f32) {
        match model {
            MotionModel::AxisSwept(axis) => (
                axis.state.ledge_vulnerable_timer,
                axis.state.ledge_invuln_timer,
            ),
            _ => unreachable!("the fixture is axis-swept"),
        }
    }

    /// A CATCH INTERRUPTED IN ITS EXPOSED FRAMES TAKES ITS PROTECTION WITH IT.
    ///
    /// ⛔⛔ The catch arms the earned window at once and hides it behind the two
    /// vulnerable frames. Knocked off during those frames, the body used to keep
    /// the pending grant: the exposure expired in midair and the fighter turned
    /// intangible while launched, far from the edge that granted it.
    #[test]
    fn a_ledge_catch_knocked_off_while_exposed_loses_its_pending_invulnerability() {
        let (mut model, mut ledge) = caught(0.033, 0.5);
        assert!(
            knock_off_ledge(&mut model, &mut ledge),
            "the fixture never hung"
        );
        let (vulnerable, invuln) = timers(&model);
        assert_eq!(
            (vulnerable, invuln),
            (0.0, 0.0),
            "a catch interrupted during its exposed frames kept {invuln:.2}s of \
             invulnerability behind {vulnerable:.2}s of exposure — it will switch on \
             in midair, after the hit that took the ledge away"
        );
    }

    /// ⭐ BUT PROTECTION ALREADY RUNNING IS THE BODY'S TO SPEND. A window past its
    /// exposure survives leaving the ledge on purpose — that is what makes a
    /// ledge getup safe. Clearing indiscriminately would have deleted it.
    #[test]
    fn a_vested_ledge_window_survives_leaving_the_ledge() {
        let (mut model, mut ledge) = caught(0.0, 0.5);
        assert!(
            knock_off_ledge(&mut model, &mut ledge),
            "the fixture never hung"
        );
        let (_, invuln) = timers(&model);
        assert!(
            (invuln - 0.5).abs() < 1e-6,
            "a window that had already opened was revoked ({invuln:.2}s left of 0.50) \
             — that is the legitimate protection a getup spends"
        );
    }
}
