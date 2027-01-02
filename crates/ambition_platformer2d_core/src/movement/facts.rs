//! The published, model-independent movement-facts vocabulary (ADR 0024).
//!
//! Axis maneuver state is policy-PRIVATE (it lives inside
//! [`AxisSweptMotion`](super::AxisSweptMotion)); animation, combat gates,
//! affordances, HUD, traces, time-control, and RL observations consume the
//! SEMANTIC facts published here instead of inspecting a policy's internals.
//! The facts are a projection: the drivers rewrite [`BodyMotionFacts`] from the
//! body's model right after each movement step, so a body running a non-axis
//! policy can never expose stale axis maneuver state — the projection of a
//! non-axis model is simply the default (no maneuver in flight).

use bevy_ecs::component::Component;

use super::model::{Evade, MotionModel};
use crate::ledge_grab::LedgeGetupKind;
use crate::Vec2;

/// Semantic ledge-engagement facts (presentation-facing; the anchor and climb
/// curves stay policy-private).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeFacts {
    /// False while hanging; true once a getup (climb/roll/attack) committed.
    pub climbing: bool,
    pub getup_kind: LedgeGetupKind,
    /// How far the getup is, `0.0` to `1.0`: its row is timed to it.
    pub progress: f32,
}

/// Indicates that a domain other than locomotion controls body pose.
///
/// Each holder claims a [`PoseHold`]. Only that holder may release
/// its claim, and the component remains while any claim is active.
/// Consumers only need to know that the pose is constrained; they
/// must not inspect the domain-specific holder to enforce this fact.
///
/// The pose owner controls displacement and contact state. The body
/// still advances clocks and combat; movement verbs and resource
/// spending are suppressed during the hold. Buffered input is not
/// erased. External hit launches remain staged for release. Do not
/// treat a held body as out of play or stop its simulation clock.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoseOwnedExternally(u8);

/// One kind of holder of a body's pose. A bit of [`PoseOwnedExternally`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PoseHold {
    /// A mount carries its rider (the saddle).
    Ride = 1 << 0,
    /// A boss's conductor poses its limb, or its whole body.
    Conductor = 1 << 1,
    /// A scripted transit carries the body (a pipe ride).
    Transit = 1 << 2,
    /// The body is on an authored path of its own (a plant in its pot).
    Path = 1 << 3,
    /// A captor holds the body (a grab, a seize): from the accepted capture
    /// to its one release.
    Capture = 1 << 4,
    /// A script carries the body along a path.
    ScriptPath = 1 << 5,
}

impl PoseOwnedExternally {
    /// A body held by exactly one holder.
    pub const fn only(hold: PoseHold) -> Self {
        Self(hold as u8)
    }

    /// Claim this hold. Idempotent.
    pub fn claim(&mut self, hold: PoseHold) {
        self.0 |= hold as u8;
    }

    /// Release this hold, and ONLY this hold.
    pub fn release(&mut self, hold: PoseHold) {
        self.0 &= !(hold as u8);
    }

    pub fn holds(&self, hold: PoseHold) -> bool {
        self.0 & (hold as u8) != 0
    }

    /// Nobody holds the pose: the movement step has it again.
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// The holds, for a rollback probe.
    pub fn bits(&self) -> u8 {
        self.0
    }
}

/// **Claim a pose hold, whatever else already holds this body.**
pub fn claim_pose_hold(commands: &mut bevy_ecs::system::Commands, body: bevy_ecs::entity::Entity, hold: PoseHold) {
    commands
        .entity(body)
        .entry::<PoseOwnedExternally>()
        .and_modify(move |mut holds| holds.claim(hold))
        .or_insert(PoseOwnedExternally::only(hold));
}

/// **Release a pose hold, and ONLY that hold.** The movement step has the
/// pose again when the LAST holder lets go. It is applied when the commands
/// are, so a claim and a release of two holders in one tick both count.
pub fn release_pose_hold(commands: &mut bevy_ecs::system::Commands, body: bevy_ecs::entity::Entity, hold: PoseHold) {
    commands
        .entity(body)
        .queue_silenced(move |mut entity: bevy_ecs::world::EntityWorldMut| release_pose_hold_on(&mut entity, hold));
}

/// [`claim_pose_hold`], for a caller with the world.
///
/// The holder moves the body from here on, so the body gives up the motion of
/// the support that it stood on or left (`movement::support_frame`): nothing
/// that a held body does would end it.
pub fn claim_pose_hold_on(entity: &mut bevy_ecs::world::EntityWorldMut, hold: PoseHold) {
    if let Some(mut flight) = entity.get_mut::<crate::body_clusters::BodyFlightState>() {
        if flight.support_run != 0.0 || flight.frame_run != 0.0 {
            (flight.support_run, flight.frame_run) = (0.0, 0.0);
        }
    }
    match entity.get_mut::<PoseOwnedExternally>() {
        Some(mut holds) => holds.claim(hold),
        None => {
            entity.insert(PoseOwnedExternally::only(hold));
        }
    }
}

/// [`release_pose_hold`], for a caller with the world.
pub fn release_pose_hold_on(entity: &mut bevy_ecs::world::EntityWorldMut, hold: PoseHold) {
    let Some(mut holds) = entity.get_mut::<PoseOwnedExternally>() else {
        return;
    };
    holds.release(hold);
    if holds.is_empty() {
        entity.remove::<PoseOwnedExternally>();
    }
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyMotionFacts {
    /// A controller can request a clip below the fighter reactions.
    pub kernel_clip: Option<&'static str>,
    /// An active dash is in flight.
    ///
    /// this is the TRAVERSAL dash — Ambition's discrete, charge-gated
    /// burst. A platform fighter's kit switches it off, so nothing that means
    /// *"is this body running"* may read it. That is [`Self::running`].
    pub dashing: bool,
    /// This body is in a RUN: grounded, steering the way it travels, at or
    /// above [`crate::MovementTuning::run_commit_frac`] of its top speed. The
    /// gait the genre's running attack comes out of.
    pub running: bool,
    /// The body has water contact and can swim. It can also touch the floor.
    pub swimming: bool,
    /// Is this body inside its INITIAL DASH — the window in which a direction
    /// change is still free ([`crate::LocomotionTuning::initial_dash_time`])?
    ///
    /// Published so animation and the rows built on this phase (foxtrot, dash
    /// dance, pivot grab) read ONE answer rather than each re-deriving it from
    /// speed, which cannot tell a dash from a run at the same speed.
    pub initial_dashing: bool,
    /// Is this body mid-TURNAROUND — committed to a run, asking to face the
    /// other way, and not there yet
    /// ([`crate::LocomotionTuning::turnaround_time`])?
    ///
    /// Published so the rows built on the phase (pivot grab, reverse aerial
    /// rush) read ONE answer rather than each comparing a stick against a
    /// facing and calling the disagreement a turnaround.
    pub turning_around: bool,
    /// Is this body standing on the BRINK — supported, but not if it leaned any
    /// further the way it faces
    /// ([`crate::LocomotionTuning::teeter_margin`])? A body with a balance
    /// ([`crate::Balance`]) also teeters, whichever way it faces, while its
    /// centre is past the end of its support within the teeter band.
    ///
    /// Published for control and animation. ⛔ It changes no collision: a
    /// teetering body may still walk off, and nothing here refuses it.
    pub teetering: bool,
    /// HOW MUCH RISE THIS BODY'S OWN AIR JUMP PUT IN AND STILL HAS — the
    /// amount a double-jump cancel may take back. `0.0` for a body that has not
    /// air-jumped, has landed, or whose jump gravity has already eaten.
    ///
    /// ⛔⛔ AN AMOUNT, NOT A PREDICATE, and the difference is the whole fact.
    /// This was a bool meaning "rising, and no faster than my own jump could
    /// push me" — a magnitude test that a weak opponent launch also passes, so
    /// an aerial deleted knockback. A quantity that only ever shrinks cannot be
    /// confused with somebody else's velocity: see
    /// [`crate::movement::MotionState::air_jump_rise_owned`].
    ///
    /// ⭐ THE CONSUMER SHEDS `min(this, actual rise)` ALONG THE BODY'S OWN RISE
    /// AXIS, so no reader needs this body's jump tuning and none can form a
    /// second opinion about it.
    pub air_jump_rise_owned: f32,
    /// WHERE THE WIRE SHE IS HANGING FROM COMES DOWN FROM, in world space, or
    /// `None` for a body that is not on one.
    ///
    /// ⭐⭐ THE ANCHOR AND NOT A FLAG, because the only consumer is a renderer
    /// that has to draw a rope from a point in the sky to her — and a `bool`
    /// would force presentation to re-derive that point from tuning it has no
    /// business reading. It is the same reasoning `air_jump_rise_owned` above is
    /// a quantity: publish what the consumer needs, not a predicate it has to
    /// reconstruct the number behind.
    ///
    /// ⛔ AND ONE SENTENCE FOR BOTH ROADS. `BodyPoseView` is the session's
    /// exploration player and `FeatureView` is every ACTOR, which is what a
    /// Smash fighter is; a rule stated on only one of them is not stated. That
    /// split is what drew the Performer under the stage for a month.
    pub wire_anchor: Option<crate::Vec2>,
    pub jump_squatting: bool,
    /// Dodge-roll i-frames are active.
    pub dodge_rolling: bool,
    /// How far through a ground roll the body is, its travel and its endlag
    /// drawn as one roll (`0..=1`). `None` outside a roll, and for a spot
    /// dodge, which shares the roll's timer.
    pub dodge_roll_progress: Option<f32>,
    /// The roll runs away from the body's facing (a back roll).
    pub dodge_roll_back: bool,
    /// Inside the evade's INVULNERABLE window — the staled half. Shorter than
    /// [`Self::dodge_rolling`] for a body that has been evading a lot.
    pub evade_invulnerable: bool,
    /// LEDGE intangibility is active — the grab's earned window, a getup roll,
    /// or a getup attack.
    ///
    /// A sibling of [`Self::dodge_rolling`], not a refinement of it, and the
    /// separation is the point: it read as a dodge roll until this fact
    /// existed, so nothing downstream could tell a body hanging on an edge from
    /// one mid-evade. Everything that only asks *"is this body untouchable
    /// right now?"* reads [`Self::evading`], which takes both.
    pub ledge_intangible: bool,
    /// The grounded evade is a SPOT DODGE, not a roll. A refinement OF
    /// [`Self::dodge_rolling`] rather than a sibling: both are true together,
    /// because the i-frames are the same and only the pose differs. Everything
    /// asking *"is this body evading?"* keeps reading [`Self::evading`].
    pub spot_dodging: bool,
    /// Air-dodge i-frames are active — a separate fact from
    /// [`Self::dodge_rolling`] on purpose, so animation and debugging can tell
    /// the aerial evade from the grounded one. Everything that only asks *"is
    /// this body evading?"* should read [`Self::evading`] instead, which is the
    /// term the damage rule takes.
    pub air_dodging: bool,
    /// The air dodge's window has closed but its endlag has not: the body is
    /// committed and no longer invulnerable. Presentation and AI read this;
    /// [`Self::evading`] deliberately does NOT include it.
    pub air_dodge_endlag: bool,
    /// The GROUND EVADE's window (a roll, or a spot dodge with a recovery) has
    /// closed but its endlag has not — the same
    /// distinction as [`Self::air_dodge_endlag`], and the beat a defender is
    /// meant to read. Not part of [`Self::evading`]: the body is committed and
    /// no longer invulnerable, which is the whole point of the state.
    pub dodge_roll_endlag: bool,
    /// This body is COMMITTED to the evade it is in and may not start a move.
    ///
    /// ⭐⭐ RESOLVED IN THE KERNEL, because only the kernel holds both the
    /// evade's remaining time and the body's tuning. A consumer that had to
    /// subtract a timer from a constant would be re-deriving the rule at every
    /// call site — which is how the two halves come to disagree.
    ///
    /// `false` for every body in a game that declares no lockout, which is what
    /// every body did before it existed: an attack cancels an evade on its first
    /// frame.
    pub evade_committed: bool,
    /// Launched and helpless — see [`crate::movement::knockdown`].
    pub tumbling: bool,
    /// Prone on the floor with getup options open.
    pub knocked_down: bool,
    /// Tech/getup invulnerability is running.
    pub getup_invulnerable: bool,
    /// Thrown by a launch and still helpless in it: which way it threw the
    /// body, decided at the launch. `None` once control comes back, while the
    /// rest of the tumble is [`Self::tumbling`] alone.
    pub launched: Option<crate::movement::knockdown::LaunchDirection>,
    /// The body lies on its face, not on its back. Read with
    /// [`Self::knocked_down`] and [`Self::getup`]; held from the knockdown
    /// through the getup that ends it.
    pub prone_face_down: bool,
    /// The way out of the floor game this body is committed to, while its
    /// action time runs (ACT3): its kind, its occurrence and its elapsed time,
    /// which the picture samples. Independent of [`Self::getup_invulnerable`],
    /// the defense, which can end sooner or later.
    pub getup: Option<crate::movement::knockdown::FloorRecovery>,
    /// The blink telegraph is showing (precision aim or charge hold).
    pub blink_telegraph: bool,
    /// Precision blink aim specifically (drives the aim preview).
    pub blink_aiming: bool,
    /// The precision-blink aim offset (body-local; presentation preview data).
    pub blink_aim_offset: Vec2,
    /// Post-blink grace i-frames are active.
    pub blink_grace: bool,
    pub wall_clinging: bool,
    pub wall_climbing: bool,
    pub gliding: bool,
    pub fast_falling: bool,
    /// Grounded braking against travel — steering opposite the body's own
    /// tangential speed while riding. NOT part of the model projection (the
    /// model alone can't know the input): the surface-momentum integration
    /// republishes it right after [`Self::from_model`] each step, exactly like
    /// the ridden-surface fact. Axis walkers leave it false today.
    pub skidding: bool,
    /// Ledge engagement, if any.
    pub ledge: Option<LedgeFacts>,
    /// This body crawls along surfaces rather than walking a gravity axis —
    /// the `AdhesiveCrawler` policy, published as a FACT.
    ///
    /// ADR 0024 §8 forbids reading `ActorTuning::surface_walker` at
    /// runtime, because that boolean is spawn-time SELECTION: it chooses the
    /// motion model once and is then a stale copy of a decision the body already
    /// carries explicitly. One consumer still read it — the brain snapshot's
    /// `turns_at_walls`, where "does a wall mean turn around" is genuinely
    /// different for a body whose whole locomotion is walls. It reads this now.
    ///
    /// a FACT, not the model: consumers outside the kernel ask what is
    /// true of the body, never which enum variant produced it. That is the same
    /// rule the animation layer follows for `tumbling` and `knocked_down`.
    pub adhesive_crawling: bool,
}

impl BodyMotionFacts {
    /// Is this body inside an evade's invulnerable window? — the ONE term
    /// the damage rule takes, so a maneuver added later cannot grant i-frames at
    /// five emit sites and miss the sixth. Adding an evade means extending this
    /// method, not auditing every caller of `body_vulnerable`.
    pub fn evading(&self) -> bool {
        self.evade_invulnerable || self.getup_invulnerable || self.ledge_intangible
    }

    /// Is this body safe from a hazard volume? The same as [`Self::evading`],
    /// but a body that HANGS on a ledge gets no immunity from its ledge window
    /// (`Q43`): spikes under a lip kill the body that hangs over them. The
    /// window still makes an attack miss, because attacks read `evading`. A
    /// ledge getup (climb, roll or attack) keeps its window against hazards.
    pub fn evading_hazards(&self) -> bool {
        let hanging = self.ledge.is_some_and(|ledge| !ledge.climbing);
        self.evade_invulnerable || self.getup_invulnerable || (self.ledge_intangible && !hanging)
    }

    /// Project the active policy's semantic facts. Non-axis policies have no
    /// axis maneuvers by construction — their projection is the default.
    /// A value of every fact, for the rollback restore audit (the census asks
    /// whether the value moved, not only whether the component is there).
    pub fn rollback_probe(&self) -> u64 {
        let flags = [
            self.dashing,
            self.running,
            self.initial_dashing,
            self.turning_around,
            self.teetering,
            self.wire_anchor.is_some(),
            self.jump_squatting,
            self.dodge_rolling,
            self.evade_invulnerable,
            self.ledge_intangible,
            self.spot_dodging,
            self.air_dodging,
            self.air_dodge_endlag,
            self.dodge_roll_endlag,
            self.evade_committed,
            self.tumbling,
            self.knocked_down,
            self.getup_invulnerable,
            self.blink_telegraph,
            self.blink_aiming,
            self.blink_grace,
            self.wall_clinging,
            self.wall_climbing,
            self.gliding,
            self.fast_falling,
            self.skidding,
            self.ledge.is_some(),
            self.ledge.is_some_and(|ledge| ledge.climbing),
            self.adhesive_crawling,
            self.prone_face_down,
            self.swimming,
        ];
        let bits = flags.iter().enumerate().fold(0u64, |bits, (i, set)| bits | (u64::from(*set) << i));
        let anchor = self.wire_anchor.unwrap_or_default();
        let amounts = [
            self.air_jump_rise_owned,
            anchor.x,
            anchor.y,
            self.blink_aim_offset.x,
            self.blink_aim_offset.y,
            self.getup.map_or(0.0, |getup| getup.elapsed),
        ];
        let codes = [
            self.launched.map_or(0, crate::movement::knockdown::LaunchDirection::code),
            self.getup.map_or(u8::MAX, |getup| getup.kind.code()),
            self.getup.map_or(0, |getup| getup.occurrence),
        ];
        let bits = codes.iter().fold(bits, |acc, code| acc.rotate_left(8) ^ u64::from(*code));
        amounts.iter().fold(bits, |acc, amount| acc.rotate_left(13) ^ u64::from(amount.to_bits()))
    }

    pub fn from_model_with(model: &MotionModel, effects: &crate::effects::BodyEffects,
        kernels: Option<&super::MotionKernels>) -> Self {
        let mut facts = Self::from_model(model, effects);
        if let MotionModel::Custom(custom) = model {
            facts.kernel_clip = custom.traits().pose.and_then(|index| {
                kernels?.get(custom.kernel)?.clips().get(usize::from(index)).copied()
            });
        }
        facts
    }

    pub fn from_model(model: &MotionModel, effects: &crate::effects::BodyEffects) -> Self {
        if let MotionModel::Custom(custom) = model {
            if let super::custom::KernelAnswer::Kernel(traits) = custom.answer {
                return Self { running: traits.running, adhesive_crawling: traits.attached, ..Self::default() };
            }
        }
        // the crawler is answered BEFORE the early return. Every fact below
        // is axis-swept state, so the old `else { return default() }` gave a
        // crawler a facts block claiming it was not crawling — which is the exact
        // reason its one consumer went on reading the spawn-time flag instead.
        if model.is_crawler() {
            return Self {
                adhesive_crawling: true,
                ..Self::default()
            };
        }
        // A MOMENTUM RIDER RUNS TOO. Its gait is its own: riding a surface
        // at least `RUN_COMMIT_FRAC` of its top speed, the same fraction an
        // axis body commits at. Without this arm every surface-momentum body
        // (Sanic) published `running: false` at any speed, and the animation
        // ladder drew `walk` at 780 px/s.
        if let Some(momentum) = model.momentum() {
            let running = match momentum.state {
                crate::movement::surface_momentum::SurfaceMotion::Riding { v_t, .. } => {
                    v_t.abs()
                        >= crate::movement::tuning::RUN_COMMIT_FRAC
                            * momentum.params_under(effects).top_speed
                }
                crate::movement::surface_momentum::SurfaceMotion::Airborne => false,
            };
            return Self {
                running,
                ..Self::default()
            };
        }
        let Some(axis) = model.axis() else {
            return Self::default();
        };
        let state = &axis.state;
        Self {
            // Answered above; an axis-swept body never crawls.
            kernel_clip: None,
            adhesive_crawling: false,
            dashing: state.dash_timer > 0.0,
            running: state.running,
            swimming: false,
            initial_dashing: state.initial_dash_timer > 0.0,
            turning_around: state.turnaround_timer > 0.0,
            teetering: state.teetering,
            air_jump_rise_owned: state.air_jump_rise_owned,
            wire_anchor: state.wire.map(|w| w.anchor),
            jump_squatting: state.jump_squat_timer > 0.0,
            dodge_rolling: state.evade.is_on_the_floor(),
            dodge_roll_progress: {
                let abilities = &axis.params.abilities;
                let window = abilities.dodge_roll_time.max(0.0);
                let total = window + abilities.dodge_roll_endlag.max(0.0);
                let elapsed = match state.evade {
                    Evade::Roll { left, .. } => Some(window - left),
                    Evade::RollRecovery { left, .. } => Some(total - left),
                    _ => None,
                };
                elapsed.filter(|_| total > 0.0).map(|elapsed| (elapsed / total).clamp(0.0, 1.0))
            },
            dodge_roll_back: matches!(
                state.evade,
                Evade::Roll { back: true, .. } | Evade::RollRecovery { back: true, .. }
            ),
            // ⭐ THE SAFE HALF OF AN EVADE, WHICH IS SHORTER THAN THE MOVE WHEN
            // THE BODY HAS BEEN SPAMMING IT. `dodge_rolling` above is the move.
            evade_invulnerable: state.evade_invuln_timer > 0.0,
            // ⛔ HANGING IS NOT YET INTANGIBLE. The first frames of a ledge
            // catch are exposed on purpose — see `LEDGE_GRAB_VULNERABLE_TIME`.
            ledge_intangible: state.ledge_invuln_timer > 0.0 && state.ledge_vulnerable_timer <= 0.0,
            spot_dodging: matches!(state.evade, Evade::Spot { .. }),
            air_dodging: state.evade.is_in_the_air(),
            air_dodge_endlag: state.evade.recovers_from_the_air(),
            dodge_roll_endlag: state.evade.recovers_from_the_floor(),
            // ⭐ COMMITTED WHILE THE EVADE HAS MORE THAN THE TAIL LEFT. `0.0`
            // disables the rule, so a game that declares nothing has none.
            evade_committed: {
                let tail = axis.params.abilities.evade_cancel_tail;
                tail > 0.0 && state.evade.is_evading() && state.evade.left() > tail
            },
            tumbling: state.tumble_until_landing,
            knocked_down: state.knockdown_timer > 0.0,
            getup_invulnerable: state.getup_invuln_timer > 0.0,
            launched: state
                .launch_direction
                .filter(|_| state.tumble_until_landing && state.tumble_timer > 0.0),
            prone_face_down: state.prone_face_down,
            getup: state.floor_recovery,
            blink_telegraph: state.blink.is_some(),
            blink_aiming: state.blink.is_some_and(|hold| hold.aim.is_some()),
            blink_aim_offset: state.blink.and_then(|hold| hold.aim).unwrap_or(Vec2::ZERO),
            blink_grace: state.blink_grace_timer > 0.0,
            wall_clinging: state.wall_hold.is_held(),
            wall_climbing: state.wall_hold == crate::WallHold::Climbing,
            gliding: state.gliding,
            fast_falling: state.fast_falling,
            // Input-relative; the integration republishes it post-projection.
            skidding: false,
            ledge: state.ledge_grab.as_ref().map(|grab| LedgeFacts {
                climbing: grab.climbing,
                getup_kind: grab.getup_kind,
                progress: grab.getup_progress(&axis.params),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{AxisSweptParams, MomentumParams};

    #[test]
    fn axis_maneuvers_project_to_semantic_facts() {
        let mut model = MotionModel::axis_swept(AxisSweptParams::default());
        let Some(axis) = model.axis_mut() else {
            unreachable!();
        };
        axis.state.dash_timer = 0.1;
        axis.state.blink = Some(crate::BlinkHold::default());
        axis.state.wall_hold = crate::WallHold::Clinging;
        let facts = BodyMotionFacts::from_model(&model, &Default::default());
        assert!(facts.dashing && facts.blink_telegraph && facts.wall_clinging);
        assert!(!facts.blink_aiming && !facts.gliding && facts.ledge.is_none());
    }

    #[test]
    fn a_non_axis_policy_can_never_expose_stale_axis_facts() {
        let model = MotionModel::surface_momentum(MomentumParams::default());
        assert_eq!(
            BodyMotionFacts::from_model(&model, &Default::default()),
            BodyMotionFacts::default()
        );
    }

    /// A surface-momentum body RUNS when it rides at its commit fraction of
    /// its own top speed. It reported `running: false` at any speed, so Sanic
    /// drew `walk` at 780 px/s.
    #[test]
    fn a_momentum_rider_at_speed_is_running_and_a_slow_or_airborne_one_is_not() {
        use crate::movement::surface_momentum::{SurfaceMotion, SurfaceRef};
        let params = MomentumParams::default();
        let riding_at = |v_t: f32| {
            let mut model = MotionModel::surface_momentum(params);
            let Some(momentum) = model.momentum_mut() else {
                unreachable!();
            };
            momentum.state = SurfaceMotion::Riding {
                on: SurfaceRef::Block(0),
                s: 0.0,
                v_t,
            };
            BodyMotionFacts::from_model(&model, &Default::default()).running
        };
        assert!(riding_at(params.top_speed), "full speed along the tangent is a run");
        assert!(riding_at(-params.top_speed), "either direction along the tangent");
        assert!(!riding_at(params.top_speed * 0.25), "a quarter of top speed is a walk");
        assert!(
            !BodyMotionFacts::from_model(&MotionModel::surface_momentum(params), &Default::default()).running,
            "an airborne body is not running"
        );
    }
}
