//! Presentation-time body poses sampled from tick read-models.
//!
//! Simulation poses update on fixed ticks while rendering and camera easing run per
//! frame. [`PresentedPose`] extrapolates from the two most recent authoritative poses:
//!
//! `presented = current + phase * ((current - previous) / ticks_spanned)`
//!
//! or, for a game that asks for it (`CastFramingTuning::interpolate_poses`),
//! interpolates between them, one tick behind and never past a stop:
//!
//! `presented = current - (1 - phase) * ((current - previous) / ticks_spanned)`
//!
//! Sprite placement, camera focus, and attached visuals must use the same presented
//! pose or they drift relative to one another. Extrapolating measured displacement
//! preserves collision clamping, hitstop, pause, and other movement that is not
//! represented by raw velocity. The discontinuity guard suppresses extrapolation
//! across teleports and other implausible jumps.

use ambition_platformer2d_core::Vec2;
use ambition_time::SimTick;
use bevy::prelude::{
    Commands, Component, Entity, Fixed, IntoScheduleConfigs, Local, Query, Res, ResMut, Resource,
    SystemSet, Time, Update,
};

use crate::pose_view::BodyPoseView;
use crate::view_index::FeatureViewIndex;

/// Plausibility bound for the discontinuity guard — NOT a clock.
const NOMINAL_TICK_DT: f32 = 1.0 / 60.0;

/// Slack on that bound, absorbing collision response and within-tick velocity
/// change before a move is judged a teleport.
const TRAVEL_SLACK: f32 = 4.0;
const TRAVEL_FLOOR_PX: f32 = 32.0;

/// Where the current rendered frame sits inside the current sim tick, as a
/// fraction of one tick.
///
/// `0.0` means a tick just completed. Stays `0.0` on hosts where the question
/// is meaningless or unanswerable, which degrades exactly to today's behaviour:
///
/// * frame-stepped host — the sim advances once per rendered frame, so the
///   published pose is already current and there is nothing to extrapolate.
/// * rollback (GGRS) host — answered by reading the driver's own
///   accumulator, which requires a patched build widening its visibility. See
///   [`sample_ggrs_accumulator_phase`].
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct PresentationPhase {
    phase: f32,
}

impl PresentationPhase {
    /// Fraction of a tick elapsed since the newest published pose, in `[0, 1)`.
    #[inline]
    pub fn get(self) -> f32 {
        self.phase
    }

    /// Publish this frame's phase. For a host whose clock this crate cannot see
    /// — the rollback driver banks its own accumulator — the owning crate
    /// samples it and sets it here, in [`PresentedPoseSet`], before
    /// [`advance_presented_body_poses`].
    ///
    /// Clamped: extrapolating past a whole tick is never wanted, and a
    /// catch-up frame can legitimately bank more than one step.
    #[inline]
    pub fn set(&mut self, phase: f32) {
        self.phase = phase.clamp(0.0, 1.0);
    }
}

/// Read the exact intra-tick remainder Bevy already computed.
///
/// Deliberately not reimplemented as a hand-rolled accumulator — an approximation of this
/// quantity produces uneven per-frame steps and reduces the shake instead of removing it.
pub fn sample_fixed_overstep_phase(fixed: Res<Time<Fixed>>, mut phase: ResMut<PresentationPhase>) {
    phase.phase = fixed.overstep_fraction().clamp(0.0, 1.0);
}

/// The presented position of one body, plus the two ticks it was derived from.
///
/// Attached automatically to every entity carrying [`BodyKinematics`] — every
/// simulated BODY, not only the player-bodied ones that publish a
/// [`BodyPoseView`]. Presentation-only: the simulation never reads it, so a
/// rollback resim neither restores nor consults it.
///
/// [`BodyKinematics`]: ambition_platformer2d_core::BodyKinematics
#[derive(Component, Clone, Copy, Debug)]
pub struct PresentedPose {
    exit: Vec2,
    previous: Vec2,
    current: Vec2,
    /// How many sim ticks the gap `previous → current` spans.
    ///
    /// Not always one, and that is the whole reason this field exists. A
    /// host banks unspent real time and then spends it in whole ticks, so a
    /// single rendered frame can advance the simulation twice — and this pose is
    /// pushed once per FRAME, not once per tick, because a rendered frame is the
    /// only moment presentation gets to look. `previous` is therefore the pose
    /// from `spanned` ticks ago, and dividing by it is what turns the gap back
    /// into the ONE-tick step [`Self::tick_delta`] promises.
    spanned: u32,
    presented: Vec2,
    tick: u64,
    /// The body's size at `current`. A body that changes size with its feet
    /// planted (a crouch, a stand) moves its centre without travelling; see
    /// [`resize_shift`].
    size: Vec2,
    /// THE HITLAG SHAKE: a struck body is drawn a step off its true place on
    /// alternate ticks of its freeze, the genre's tell that a hit landed.
    /// Presentation only: the simulation pose never moves, so nothing
    /// anchored to the body by its true position (a hit volume, a grab) is
    /// disturbed. Zero for every body that is not frozen by a hit it took.
    jitter: Vec2,
    /// THE POSTURE A REACTION DRAWS: a buried body is drawn sunk into the
    /// floor along its frame's down by [`BURY_SINK_FRACTION`] of its height,
    /// a crumpling one sagging by [`CRUMPLE_SAG_FRACTION`].
    /// Presentation only, as the shake is: its box stays on the floor, so a
    /// burial is never collision embedding. Zero for every other body.
    posture: Vec2,
    /// The material of the leg the body is drawn on ([`CrossingLeg::material`]),
    /// `None` when it is drawn on its arrival or with no crossing.
    leg_material: Option<ambition_platformer2d_core::frame::BodyMaterial>,
    /// How many of the last tick's crossings the drawn sample has not reached
    /// yet: zero unless the body is drawn interpolated on a leg before one.
    ahead: u8,
    /// The last tick put the body here by a warp ([`Self::push_warped`]).
    /// Interpolated, it is drawn at the warp's exit for that tick: its
    /// history reaches back along its new heading, which may be the far side
    /// of the warp.
    warped: bool,
    /// When the warp was one portal crossing in the last tick, where the body
    /// went inside that tick ([`PresentedCrossing`]): interpolated, it is
    /// drawn on the entry side until it crossed and on the exit side after.
    crossing: Option<PresentedCrossing>,
}

/// One straight leg of a body's travel inside a tick, over `[start, end]`
/// (fractions of the tick), in the chart it was made in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CrossingLeg {
    pub from: Vec2,
    pub to: Vec2,
    pub start: f32,
    pub end: f32,
    /// The body's material on this leg, in its chart: a body drawn before
    /// its crossing is drawn with the turn, scale and parity it had there,
    /// not the ones the crossing gave it (portal R6).
    pub material: ambition_platformer2d_core::frame::BodyMaterial,
}

/// The most legs one tick's projection holds, the composed budget's hop
/// count. A longer chain (a tuning with more hops) has no projection: the
/// body is cut to its tick's end pose (portal R6).
pub const MAX_CROSSING_LEGS: usize = 4;

/// The portal crossings inside one tick, as presentation draws them (portal
/// M4): the body's legs before its arrival, each cut at the crossing that
/// ended it, then the arrival, from `arrived_at` at `at` (the last crossing
/// point carried by its map) straight to the tick's end pose. An interpolated
/// view changes the body's side at each crossing time and at no other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentedCrossing {
    legs: [CrossingLeg; MAX_CROSSING_LEGS],
    count: u8,
    pub arrived_at: Vec2,
    pub at: f32,
}

impl PresentedCrossing {
    /// The crossings of `legs` (in order, each ending where the next crossing
    /// was), arriving at `arrived_at` at `at`. `None` with no leg, and with
    /// more than [`MAX_CROSSING_LEGS`]: the history is incomplete then, and
    /// drawing a kept leg over a dropped one's interval would put the body on
    /// the wrong side of a crossing and count fewer crossings ahead than it
    /// has. With no projection the warp is an explicit cut to the tick's end
    /// pose, and nothing waits for the body to be drawn past a crossing.
    pub fn new(legs: &[CrossingLeg], arrived_at: Vec2, at: f32) -> Option<Self> {
        if legs.is_empty() || legs.len() > MAX_CROSSING_LEGS {
            return None;
        }
        let mut held = [CrossingLeg::default(); MAX_CROSSING_LEGS];
        held[..legs.len()].copy_from_slice(legs);
        Some(Self { legs: held, count: legs.len() as u8, arrived_at, at })
    }

    pub fn legs(&self) -> &[CrossingLeg] {
        &self.legs[..usize::from(self.count)]
    }

    /// The body's material `time` of the way through the tick: its leg's,
    /// or `None` on the arrival, which has the body's own.
    pub fn material_at(&self, time: f32) -> Option<ambition_platformer2d_core::frame::BodyMaterial> {
        self.legs().iter().find(|leg| time < leg.end).map(|leg| leg.material)
    }

    /// Where the body was `time` of the way through the tick that ended at
    /// `end`.
    pub fn position(&self, time: f32, end: Vec2) -> Vec2 {
        let along = |a: Vec2, b: Vec2, t0: f32, t1: f32| {
            if t1 <= t0 {
                b
            } else {
                a.lerp(b, ((time - t0) / (t1 - t0)).clamp(0.0, 1.0))
            }
        };
        for leg in self.legs() {
            if time < leg.end {
                return along(leg.from, leg.to, leg.start, leg.end);
            }
        }
        along(self.arrived_at, end, self.at, 1.0)
    }
}

/// How much of a buried body's height is drawn under the floor.
pub const BURY_SINK_FRACTION: f32 = 0.45;

/// How far a crumpling body is drawn sagging toward the floor before it
/// collapses, as a share of its height. Its box does not move.
pub const CRUMPLE_SAG_FRACTION: f32 = 0.12;

/// How far a struck body is drawn off its place at a reference-strength hit
/// (px). Ultimate shakes about 2 units.
const HITLAG_JITTER_PX: f32 = 2.0;

/// The shake of a struck body this tick: `strength` is the hit's strength in
/// `0..=1` as the hitlag law reads it back, `side` the body's frame's side
/// axis. Alternates each tick so the body reads as vibrating, not displaced.
pub fn hitlag_jitter(frozen: bool, strength: f32, tick: u64, side: Vec2) -> Vec2 {
    if !frozen {
        return Vec2::ZERO;
    }
    let sign = if tick % 2 == 0 { 1.0 } else { -1.0 };
    side * (sign * HITLAG_JITTER_PX * (0.5 + strength.clamp(0.0, 1.0)))
}

impl PresentedPose {
    /// A pose with no history, at `pos` on tick `tick`.
    pub fn at(pos: Vec2, tick: u64) -> Self {
        Self::new(pos, tick)
    }

    fn new(pos: Vec2, tick: u64) -> Self {
        Self {
            exit: Vec2::ZERO,
            previous: pos,
            current: pos,
            spanned: 1,
            presented: pos,
            tick,
            size: Vec2::ZERO,
            jitter: Vec2::ZERO,
            posture: Vec2::ZERO,
            warped: false,
            crossing: None,
            leg_material: None,
            ahead: 0,
        }
    }

    /// The position to draw this body and everything anchored to it at.
    #[inline]
    pub fn presented(self) -> Vec2 {
        self.presented + self.jitter + self.posture
    }

    /// The body's size at its last pushed pose.
    pub fn size(self) -> Vec2 {
        self.size
    }

    /// The material to draw this body with, given its `current` one: the
    /// material of the crossing leg it is drawn on, so its position and its
    /// turn, scale and parity are of one sample (portal R6).
    #[inline]
    pub fn material(self, current: ambition_platformer2d_core::frame::BodyMaterial) -> ambition_platformer2d_core::frame::BodyMaterial {
        self.leg_material.unwrap_or(current)
    }

    /// Whether this body is drawn on a leg before a crossing it made this
    /// tick: in that sample it has not crossed yet.
    #[inline]
    pub fn before_crossing(self) -> bool {
        self.leg_material.is_some()
    }

    /// How many crossings of tick [`Self::tick`] the drawn sample has not
    /// reached: a presentation that consumes those transfers (the camera's
    /// chart fold) waits until it has (portal R6/PV2). At most
    /// [`MAX_CROSSING_LEGS`]; a longer chain is a cut, with none ahead.
    #[inline]
    pub fn crossings_ahead(self) -> usize {
        usize::from(self.ahead)
    }

    /// The sim tick of the newest pose.
    #[inline]
    pub fn tick(self) -> u64 {
        self.tick
    }

    /// The newest tick position, unsmoothed.
    ///
    /// No shipped overlay draws from this. The debug collision box deliberately
    /// does NOT: gizmos are drawn through a camera that advances on the render
    /// clock, so a box placed here is a step function sampled by a smoothly
    /// moving observer and visibly shakes — while the simulation behind it is
    /// perfectly regular. Kept for a deliberate second overlay that wants to
    /// SHOW the extrapolation lead, which is the only thing this reveals that
    /// [`Self::presented`] does not.
    #[inline]
    pub fn authoritative(self) -> Vec2 {
        self.current
    }

    /// Displacement the simulation actually produced across ONE tick — the
    /// per-tick step, never the whole gap the last push happened to span.
    #[inline]
    pub fn tick_delta(self) -> Vec2 {
        (self.current - self.previous) / self.spanned.max(1) as f32
    }

    /// The one translation everything rigidly attached to this body takes.
    ///
    /// `presented − authoritative`: how far this frame's drawn body has been
    /// carried away from the tick position every authoritative geometry row was
    /// resolved against. A consumer holding tick-clock geometry for this body —
    /// its collision envelope, its hurtboxes, a strike anchored to it — moves
    /// the WHOLE rigid group by this and by nothing else.
    ///
    /// Shape, size and relative placement are never touched — this is a rigid
    /// translation of already-resolved geometry, never a recomputation.
    #[inline]
    pub fn delta(self) -> Vec2 {
        self.presented - self.current
    }

    /// Accept a newly published tick pose. `continuous` false means the body did
    /// not TRAVEL here (portal, room change, respawn, possession swap): the
    /// history collapses so the jump is drawn as a jump and never extrapolated
    /// along.
    ///
    /// `resized` is how far a change of size moved the centre since the last
    /// pose ([`resize_shift`]). It is not travel: the history is moved by it, so
    /// the step that is extrapolated is only what the body travelled.
    fn push(&mut self, pos: Vec2, tick: u64, continuous: bool, resized: Vec2) {
        // Clamped to at least one: a host that republished the same tick would
        // divide by zero, and a rollback that somehow moved the counter
        // backwards would underflow. Neither is reachable through
        // `advance_presented_body_poses` (it only pushes on a CHANGED tick, and
        // GGRS resimulates forward to the frame it already reached), but the
        // arithmetic must not depend on that being true.
        self.spanned = tick.saturating_sub(self.tick).clamp(1, u32::MAX as u64) as u32;
        self.previous = if continuous { self.current + resized } else { pos };
        self.current = pos;
        self.tick = tick;
        self.warped = false;
        self.crossing = None;
    }

    /// A warp carried the body here (it did not travel): it keeps the pace it
    /// had, along the way it now moves (its velocity, which the warp turned
    /// with it), so it is drawn neither a whole hop ahead nor parked. At rest
    /// it parks.
    ///
    /// `crossing` is the crossing inside the last tick, when the warp was
    /// portal crossings in it. It is kept however many ticks the push spans:
    /// an interpolated view draws only the last tick, which is the interval
    /// the crossing's legs cover.
    fn push_warped(&mut self, pos: Vec2, vel: Vec2, tick: u64, crossing: Option<PresentedCrossing>) {
        let pace = self.tick_delta().length();
        self.spanned = tick.saturating_sub(self.tick).clamp(1, u32::MAX as u64) as u32;
        self.previous = pos - vel.normalize_or_zero() * pace * self.spanned as f32;
        self.current = pos;
        self.tick = tick;
        self.warped = true;
        self.crossing = crossing;
    }

    /// A warp carried the body in an earlier tick than the last one of this
    /// push (a frame that ran several ticks): the last tick was travel on
    /// the far side, so it is drawn travelling along its new heading at the
    /// pace it had, not parked at the warp's exit.
    fn push_warped_before(&mut self, pos: Vec2, vel: Vec2, tick: u64) {
        self.push_warped(pos, vel, tick, None);
        self.warped = false;
    }

    /// Follow a point that is not a body's (a moving platform): take its tick
    /// position when the tick changed, and resample it for this frame's
    /// phase, as a feature row is ([`advance_presented_feature_poses`]). A
    /// move of more than `leap` per tick is a jump, drawn as one, and so is a
    /// move on the same tick (a restore).
    pub fn follow(&mut self, pos: Vec2, tick: u64, leap: f32, phase: f32, interpolate: bool) {
        if self.tick != tick {
            let spanned = tick.saturating_sub(self.tick).clamp(1, u32::MAX as u64) as f32;
            let continuous = self.current.distance(pos) <= leap.max(TRAVEL_FLOOR_PX) * spanned;
            self.push(pos, tick, continuous, Vec2::ZERO);
        } else if self.current != pos {
            *self = Self::new(pos, tick);
        }
        self.resample(phase, interpolate);
    }

    /// Where to draw the body `phase` of a tick on: a tick AHEAD of the last
    /// pose (extrapolated), or BETWEEN the last two (`interpolate`: one tick
    /// behind, and never past where the body stopped).
    fn resample(&mut self, phase: f32, interpolate: bool) {
        let drawn_crossing = self.crossing.filter(|_| interpolate && self.warped);
        self.leg_material = drawn_crossing.and_then(|crossing| crossing.material_at(phase));
        self.ahead = drawn_crossing
            .map_or(0, |crossing| crossing.legs().iter().filter(|leg| phase < leg.end).count() as u8);
        self.presented = if !interpolate {
            self.current + self.tick_delta() * phase
        } else if let (true, Some(crossing)) = (self.warped, self.crossing) {
            // One tick behind: `phase` of the way through the tick that
            // crossed, on whichever side the body was then.
            crossing.position(phase, self.current)
        } else if self.warped {
            self.current
        } else {
            self.current - self.tick_delta() * (1.0 - phase)
        };
    }
}

/// How far a body's centre moved because its size changed from `before` to
/// `now` with its feet planted (`ae::resize_feet_planted`: the centre moves by
/// half the shrink along `down`). The feet did not move, so neither did the
/// body: a crouch must not be drawn, or framed, as a step down.
pub fn resize_shift(before: Vec2, now: Vec2, down: Vec2) -> Vec2 {
    down * ((before - now) * 0.5)
}

/// The one call every body-anchored visual makes instead of reading
/// `BodyPoseView::pos`.
///
/// Falls back to the tick pose when no history exists yet or the host reports
/// no phase, so a consumer is always correct — just not smoothed.
#[inline]
pub fn draw_pos(pose: &BodyPoseView, presented: Option<&PresentedPose>) -> Vec2 {
    presented.map_or(pose.pos, |presented| presented.presented() + presented.exit) + pose.pose_offset
}

/// Could a body carrying `vel` have travelled `from → to` in `ticks` ticks under
/// its own power? A teleport answers no, and must not be extrapolated across.
///
/// Shared with the camera's cast framing, which must not CHASE a body that did
/// not travel any more than this must extrapolate one. Both are asking "did
/// this body get here by moving", and one predicate is how they cannot drift.
pub(crate) fn travelled_under_own_power(from: Vec2, to: Vec2, vel: Vec2, ticks: u32) -> bool {
    let expected = vel.length() * NOMINAL_TICK_DT * ticks.max(1) as f32;
    from.distance(to) <= expected * TRAVEL_SLACK + TRAVEL_FLOOR_PX
}

/// The bodies a warp carried to their pose since the last frame (a portal
/// pair): they did not travel there, however short the hop. The system that
/// knows declares them. Two observers read the frame's declarations, each
/// only when its own pose takes a new tick: [`advance_presented_feature_poses`]
/// (a body drawn by its feature row), then [`advance_presented_body_poses`],
/// which clears them. That clear is the retention cut: a declaration lives
/// one frame, the frame whose ticks wrote it.
/// The travel guess cannot see a short hop: a thin-wall door moves a body
/// 16 px, which it takes for a step and draws the whole hop ahead.
#[derive(bevy::prelude::Resource, Default, Debug)]
pub struct DeclaredPoseWarps(Vec<(bevy::prelude::Entity, DeclaredWarp)>);

/// One declared warp of a body.
#[derive(Clone, Copy, Debug)]
pub enum DeclaredWarp {
    /// In the last tick, with where the body went inside it when known.
    Last(Option<PresentedCrossing>),
    /// In an earlier tick of the frame: the last tick was travel after it.
    Before,
}

impl DeclaredPoseWarps {
    pub fn declare(&mut self, body: bevy::prelude::Entity) {
        self.0.push((body, DeclaredWarp::Last(None)));
    }

    /// A warp that was portal crossings in the last tick, with where the body
    /// went inside that tick.
    pub fn declare_crossing(&mut self, body: bevy::prelude::Entity, crossing: PresentedCrossing) {
        self.0.push((body, DeclaredWarp::Last(Some(crossing))));
    }

    /// A warp in an earlier tick than the last one the frame ran.
    pub fn declare_before(&mut self, body: bevy::prelude::Entity) {
        self.0.push((body, DeclaredWarp::Before));
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn of(&self, body: bevy::prelude::Entity) -> Option<DeclaredWarp> {
        // Declarations come in tick order: the last of a body is its newest.
        self.0.iter().rev().find(|(entity, _)| *entity == body).map(|(_, warp)| *warp)
    }
}

/// Resample each body's position for the current frame.
/// Add a sample from body kinematics after each new simulation tick.
pub fn advance_presented_body_poses(
    mut commands: Commands,
    tick: Res<SimTick>,
    phase: Res<PresentationPhase>,
    // Optional: an app that registers this system alone has no warps.
    mut warps: Option<ResMut<DeclaredPoseWarps>>,
    // The hitlag law's reference, for the shake's strength (see `pose_view`).
    feel: Option<Res<ambition_combat::feel::FeelTuning>>,
    // Whether this game draws bodies between ticks or ahead of them.
    framing: Option<Res<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>>,
    rules: ambition_combat::rules::CombatTuningOf,
    mut bodies: Query<(
        Entity,
        &ambition_platformer2d_core::BodyKinematics,
        Option<&mut PresentedPose>,
        // The body's own down, the one its feet-planted resizes hold to.
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        // Is this body frozen by a hit it took? Then it shakes.
        Option<&ambition_characters::actor::BodyCombat>,
    )>,
) {
    let phase = phase.get();
    let interpolate = framing.is_some_and(|framing| framing.interpolate_poses);
    let world_hitlag_reference = feel.as_deref().map_or(0.0, |feel| feel.hitlag_time);
    for (entity, pose, presented, frame, combat) in &mut bodies {
        let Some(mut presented) = presented else {
            // First sight: no history, so it presents exactly where it spawned
            // rather than extrapolating away from a default.
            let mut first = PresentedPose::new(pose.pos, tick.0);
            first.size = pose.size();
            commands.entity(entity).insert(first);
            continue;
        };
        // Update the sample only if the simulation tick changed.
        if presented.tick != tick.0 {
            let spanned = tick
                .0
                .saturating_sub(presented.tick)
                .clamp(1, u32::MAX as u64) as u32;
            if let Some(warp) = warps.as_ref().and_then(|warps| warps.of(entity)) {
                match warp {
                    DeclaredWarp::Last(crossing) => presented.push_warped(pose.pos, pose.vel, tick.0, crossing),
                    DeclaredWarp::Before => presented.push_warped_before(pose.pos, pose.vel, tick.0),
                }
            } else {
                let down = frame
                    .map_or(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR, |frame| frame.down());
                let resized = resize_shift(presented.size, pose.size(), down);
                let continuous = travelled_under_own_power(
                    presented.current + resized,
                    pose.pos,
                    pose.vel,
                    spanned,
                );
                presented.push(pose.pos, tick.0, continuous, resized);
            }
            presented.size = pose.size();
            // The shake belongs to the VICTIM: the body a hit flashed and froze.
            // The attacker shares the freeze and holds still.
            // A paralyzed body crackles the same way, at the freeze's least
            // strength, for as long as it is held.
            let frozen = combat.is_some_and(|c| (c.is_in_hitlag() && c.hit_flash > 0.0) || c.is_paralyzed());
            presented.jitter = if frozen {
                let strength = crate::defense_view::hit_strength(
                    entity,
                    combat.map_or(0.0, |c| c.hitstop_timer),
                    &rules,
                    world_hitlag_reference,
                );
                let side = frame.map_or(Vec2::X, |frame| frame.down().perp());
                hitlag_jitter(true, strength, tick.0, side)
            } else {
                Vec2::ZERO
            };
            let down = frame.map_or(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR, |frame| frame.down());
            presented.posture = match combat {
                Some(c) if c.is_buried() => down * (presented.size.y * BURY_SINK_FRACTION),
                Some(c) if c.is_crumpling() => down * (presented.size.y * CRUMPLE_SAG_FRACTION),
                _ => Vec2::ZERO,
            };
        }
        // Resample EVERY frame — that is the entire point.
        presented.resample(phase, interpolate);
    }
    if let Some(warps) = warps.as_mut() {
        warps.0.clear();
    }
}

/// Room-qualified presented poses for feature and actor visuals (enemies, NPCs,
/// bosses, moving props).
///
/// A body's presented pose is a component because its sprite lives on the body
/// entity; feature visuals join by live room and semantic identity, so their
/// history lives in one index beside the read-model it mirrors.
#[derive(Resource, Default, Debug)]
pub struct PresentedFeaturePoses {
    poses: bevy::platform::collections::HashMap<Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        bevy::platform::collections::HashMap<String, PresentedPose>>,
}

impl PresentedFeaturePoses {
    /// The position to draw feature `id` at, falling back to `authoritative`
    /// for a row with no history yet.
    #[inline]
    pub fn presented(&self, id: &str, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, authoritative: Vec2) -> Vec2 {
        self.poses
            .get(&room).and_then(|rows| rows.get(id))
            .map_or(authoritative, |pose| pose.presented())
    }

    /// What everything attached to feature `id` moves by, to stay on it where it
    /// is drawn ([`PresentedPose::delta`]).
    #[inline]
    pub fn delta(&self, id: &str, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>) -> Vec2 {
        self.poses.get(&room).and_then(|rows| rows.get(id)).map_or(Vec2::ZERO, |pose| pose.delta())
    }

    /// The material to draw feature `id` with, given its `current` one: that
    /// of the crossing leg it is drawn on ([`PresentedPose::material`]).
    #[inline]
    pub fn material(&self, id: &str, room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        current: ambition_platformer2d_core::frame::BodyMaterial) -> ambition_platformer2d_core::frame::BodyMaterial {
        self.poses
            .get(&room).and_then(|rows| rows.get(id))
            .map_or(current, |pose| pose.material(current))
    }
}

/// The feature-side counterpart of [`advance_presented_body_poses`].
///
/// `FeatureView` carries no velocity, so continuity is judged against the row's
/// own size instead: nothing walks several body-lengths in a tick, but a portal
/// or a room change moves it arbitrarily far.
pub fn advance_presented_feature_poses(
    tick: Res<SimTick>,
    phase: Res<PresentationPhase>,
    views: Res<FeatureViewIndex>,
    mut presented: ResMut<PresentedFeaturePoses>,
    framing: Option<Res<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>>,
    // A row whose body a warp carried (a portal pair) is drawn as the body's
    // own pose is: the size guess cannot see a short hop.
    warps: Option<Res<DeclaredPoseWarps>>,
    bodies: Query<(&ambition_combat::components::FeatureId, &ambition_platformer2d_core::BodyKinematics)>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut warped: Local<Vec<(String, Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, Vec2, DeclaredWarp)>>,
) {
    let phase = phase.get();
    let interpolate = framing.is_some_and(|framing| framing.interpolate_poses);
    warped.clear();
    if let Some(warps) = warps.as_deref().filter(|warps| !warps.is_empty()) {
        for &(body, _) in &warps.0 {
            let Ok((id, kinematics)) = bodies.get(body) else { continue };
            let room = live.of(body);
            if warped.iter().any(|(seen, seen_room, ..)| seen == &id.0 && *seen_room == room) {
                continue;
            }
            if let Some(warp) = warps.of(body) {
                warped.push((id.0.clone(), room, kinematics.vel, warp));
            }
        }
    }
    for (id, view) in views.iter() {
        let rows = presented.poses.entry(view.room).or_default();
        match rows.get_mut(id) {
            Some(pose) => {
                let warp = warped.iter().find(|(warped, room, ..)| warped == id && *room == view.room);
                if let (true, Some(&(_, _, vel, warp))) = (pose.tick != tick.0, warp) {
                    match warp {
                        DeclaredWarp::Last(crossing) => pose.push_warped(view.pos, vel, tick.0, crossing),
                        DeclaredWarp::Before => pose.push_warped_before(view.pos, vel, tick.0),
                    }
                } else if pose.tick != tick.0 {
                    // Per TICK, times the ticks this frame actually spanned —
                    // the body-side guard scales the same way and for the same
                    // reason.
                    let spanned = tick.0.saturating_sub(pose.tick).clamp(1, u32::MAX as u64) as f32;
                    let leap = view.size.max_element().max(TRAVEL_FLOOR_PX) * 3.0 * spanned;
                    let continuous = pose.current.distance(view.pos) <= leap;
                    // A row carries no frame, so a change of its size cannot
                    // be told from travel here.
                    pose.push(view.pos, tick.0, continuous, Vec2::ZERO);
                }
                pose.resample(phase, interpolate);
            }
            None => {
                rows.insert(id.to_string(), PresentedPose::new(view.pos, tick.0));
            }
        }
    }
    // Drop history for rows the read-model no longer publishes, so a long
    // session does not retain one entry per feature ever spawned.
    presented.poses.retain(|room, rows| {
        rows.retain(|id, _| views.get_in(id, *room).is_some());
        !rows.is_empty()
    });
}

/// Ordering handle for presented-pose resampling.
/// Consumers of [`PresentedPose`] must run after this set or they may read the
/// previous frame's pose while other presentation reads the current one.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PresentedPoseSet;

/// Ordered stages for presented-pose resampling.
///
/// Every phase sampler joins [`Self::SamplePhase`]; every pose resampler joins
/// [`Self::Resample`]. The set order prevents consumers from resampling against a
/// stale intra-tick phase without requiring per-system ordering edges.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentedPoseStage {
    /// Publish this frame's intra-tick phase into [`PresentationPhase`]. One
    /// member per host; only the host's own sampler is installed.
    SamplePhase,
    /// Roll every presented pose forward and resample it for that phase.
    Resample,
}


/// Motion on the source side while the crossing holds the real body.
#[cfg(feature = "simulation")]
struct ExitStride {
    body: Entity,
    frame: i32,
    zone: String,
    speed: Vec2,
    distance: f32,
    gait: Option<ambition_combat::hurtbox_resolution::BodyPoseClock>,
}

#[cfg(feature = "simulation")]
fn finish_edge_exit(
    time: Option<Res<Time>>,
    pending: Option<Res<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    mut stride: Local<Option<ExitStride>>,
    mut views: Query<(
        &mut PresentedPose,
        &mut BodyPoseView,
        Option<&ambition_combat::hurtbox_resolution::BodyPoseClock>,
        Option<&ambition_sprite_sheet::character::SpritePosedBody>,
        Option<&ambition_combat::components::ActorRenderSize>,
    )>,
) {
    use ambition_platformer2d_core::AabbExt as _;
    let active = pending.as_ref().and_then(|pending| {
        let op = pending.peek().filter(|op| op.kind.edge_exit())?;
        let body = bodies.entity_of(&op.kind.transfers().next()?.subject)?;
        Some((body, op.frame, op.kind.source_zone()?))
    });
    if let Some(last) = stride.as_ref().filter(|last| active != Some((last.body, last.frame, last.zone.as_str())))
    {
        if let Ok((mut presented, ..)) = views.get_mut(last.body) {
            presented.exit = Vec2::ZERO;
        }
        *stride = None;
    }
    let Some((body, frame, id)) = active else { return };
    let Ok((mut presented, mut pose, clock, sprite, size)) = views.get_mut(body) else { return };
    if stride.is_none() {
        let Some(spec) = rooms.as_ref().and_then(|rooms| rooms.spec_of(body)) else { return };
        let Some(zone) = spec.loading_zones.iter().find(|zone| zone.id == id) else { return };
        let center = zone.aabb.center();
        let mut speed = pose.vel;
        if zone.is_side_exit() {
            if zone.aabb.left() > 48.0 && zone.aabb.right() < spec.world.size.x - 48.0 { return; }
            speed.x = speed.x.abs().max(105.0) * (center.x - spec.world.size.x * 0.5).signum();
        } else {
            if zone.aabb.top() > 48.0 && zone.aabb.bottom() < spec.world.size.y - 48.0 { return; }
            speed.y = speed.y.abs().max(105.0) * (center.y - spec.world.size.y * 0.5).signum();
        }
        *stride = Some(ExitStride { body, frame, zone: id.to_owned(), speed, distance: 0.0, gait: clock.cloned() });
    }
    let Some(exit) = stride.as_mut() else { return };
    let dt = time.map_or(0.0, |time| time.delta_secs()).min(0.05);
    let travel = (exit.speed.length() * dt).min((256.0 + pose.size.length() - exit.distance).max(0.0));
    exit.distance += travel;
    let direction = exit.speed.normalize_or_zero();
    presented.exit = direction * exit.distance;
    if let Some(gait) = exit.gait.as_mut().filter(|gait| gait.distance_gait().is_some())
    {
        gait.continue_stride((direction.x * travel).abs() / pose.material.scale(), sprite, size, dt);
        pose.clip = crate::ClipRequest::distance_gait(Some(gait), pose.anim, true);
    }
}

/// Installs the frame-clock sampling layer.
pub struct PresentedPosePlugin;

impl bevy::prelude::Plugin for PresentedPosePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;

        #[cfg(feature = "simulation")]
        app.add_systems(Update, finish_edge_exit
            .after(advance_presented_body_poses)
            .in_set(PresentedPoseStage::Resample));
        app.init_resource::<PresentationPhase>();
        app.init_resource::<PresentedFeaturePoses>();
        app.init_resource::<DeclaredPoseWarps>();

        // Publish the phase before any presented pose is resampled from it.
        app.configure_sets(
            Update,
            (
                PresentedPoseStage::SamplePhase,
                PresentedPoseStage::Resample,
            )
                .chain()
                .in_set(PresentedPoseSet),
        );

        // Only a host that banks unspent real time between sim steps HAS an
        // intra-tick phase — and the two that do bank it in different places.
        // A frame-stepped host has none: it publishes a pose every rendered
        // frame, so there is nothing to sample between.
        if app.sim_is(bevy::prelude::FixedUpdate) {
            app.add_systems(
                Update,
                sample_fixed_overstep_phase.in_set(PresentedPoseStage::SamplePhase),
            );
        }
        // When the frame-stepped host runs simulation in `Update`, Bevy needs an explicit
        // same-schedule edge from the sim's read-model tail. Without it this set may sample
        // yesterday's BodyPoseView/FeatureViewIndex while the portal continuity pass has
        // already observed today's authoritative body — exactly one frame of whole-portal
        // camera lag.
        if app.sim_is(bevy::prelude::Update) {
            app.configure_sets(
                Update,
                PresentedPoseSet
                    .after(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureViewSync),
            );
        }
        // The rollback host's phase lives in the GGRS driver's own accumulator,
        // so its sampler belongs to the crate that owns GGRS — this one must
        // not learn about netcode. It publishes through
        // [`PresentationPhase::set`] and joins
        // [`PresentedPoseStage::SamplePhase`], which is all it has to know.
        app.add_systems(
            Update,
            (
                // The feature rows read the frame's declared warps before the
                // body poses clear them.
                advance_presented_feature_poses,
                advance_presented_body_poses,
            )
                .chain()
                .in_set(PresentedPoseStage::Resample),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose_at(pos: Vec2) -> PresentedPose {
        PresentedPose::new(pos, 0)
    }

    /// The integer-nanosecond tick period every banking host uses — `bevy_ggrs`
    /// computes it exactly this way, and `Time<Fixed>` at 60 Hz agrees.
    const TICK_NS: u64 = 1_000_000_000 / 60;

    /// Replay a display clock against the sim's banked accumulator.
    ///
    /// This is the arithmetic a real host performs: bank the frame's real delta,
    /// spend it in whole ticks, keep the remainder as the phase. A body moving at
    /// a constant `vel` is the one case where "where it should be drawn" has a
    /// closed form, so any deviation is the presentation layer's own error rather
    /// than the simulation's.
    ///
    /// Returns, per rendered frame, `(drawn_x, true_x)`.
    fn replay_display_clock(frame_dts_ns: &[u64], vel: f32) -> Vec<(f32, f32)> {
        let per_tick = vel / 60.0;
        let mut accumulator = 0u64;
        let mut tick = 0u64;
        let mut banked = 0u64;
        let mut pose = pose_at(Vec2::ZERO);
        let mut rows = Vec::with_capacity(frame_dts_ns.len());
        for &dt in frame_dts_ns {
            accumulator += dt;
            banked += dt;
            while accumulator >= TICK_NS {
                accumulator -= TICK_NS;
                tick += 1;
            }
            // Exactly what `advance_presented_body_poses` does, once per FRAME.
            if pose.tick != tick {
                pose.push(Vec2::new(per_tick * tick as f32, 0.0), tick, true, Vec2::ZERO);
            }
            pose.resample(accumulator as f32 / TICK_NS as f32, false);
            // Truth on the sim's own terms: `per_tick` of travel for every
            // `TICK_NS` of real time that has been banked, fraction included.
            rows.push((
                pose.presented().x,
                per_tick * (banked as f64 / TICK_NS as f64) as f32,
            ));
        }
        rows
    }

    /// ~60 fps with deterministic sub-millisecond jitter — the frame clock an unlocked or
    /// barely-keeping-up host actually produces.
    fn jittery_60fps(frames: usize, jitter_ns: i64) -> Vec<u64> {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        (0..frames)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let offset = (seed % (2 * jitter_ns as u64)) as i64 - jitter_ns;
                (TICK_NS as i64 + offset) as u64
            })
            .collect()
    }

    /// The metric is the DRAWN position against closed-form truth, because the
    /// smoothness the eye judges is a property of the drawn sequence and nothing
    /// else. Absent the fix the worst deviation here is a full tick of travel.
    #[test]
    fn a_jittery_frame_clock_draws_a_moving_body_exactly_where_it_is() {
        let rows = replay_display_clock(&jittery_60fps(600, 1_500_000), 400.0);
        let worst = rows
            .iter()
            .skip(20) // the first frames have no history to extrapolate from
            .map(|(drawn, truth)| (drawn - truth).abs())
            .fold(0.0f32, f32::max);
        assert!(
            worst < 0.05,
            "a constant-velocity body must be drawn where it truly is on every \
             frame; worst deviation {worst:.3} px. A value near one tick of \
             travel (6.7 px here) means the extrapolation is riding a multi-tick \
             gap as if it were one tick — see PresentedPose::tick_delta"
        );
    }

    /// The mechanism of the above, stated directly: a frame that banked two ticks
    /// must not double the lead the next frame extrapolates.
    #[test]
    fn a_frame_that_advanced_two_ticks_extrapolates_one_tick_of_travel() {
        let mut pose = pose_at(Vec2::ZERO);
        // ONE frame, TWO ticks: 6 px of travel each.
        pose.push(Vec2::new(12.0, 0.0), 2, true, Vec2::ZERO);
        assert_eq!(
            pose.tick_delta(),
            Vec2::new(6.0, 0.0),
            "tick_delta is the per-TICK step, never the whole gap"
        );
        // The next frame advances NO tick and banks 95% of one. The lead is 95%
        // of ONE tick (5.7 px), not of the two-tick gap (11.4 px).
        pose.resample(0.95, false);
        assert!(
            (pose.presented().x - 17.7).abs() < 1e-3,
            "drew at {} px, expected 17.7",
            pose.presented().x
        );
    }

    /// A steady clock at any rate — locked, faster than the sim, slower than it — was already
    /// exact, and must stay exact.
    #[test]
    fn a_steady_frame_clock_of_any_rate_is_exact() {
        for hz in [60.0, 59.94, 144.0, 120.0, 50.0, 30.0] {
            let dt = (1e9 / hz) as u64;
            let rows = replay_display_clock(&vec![dt; 400], 400.0);
            let worst = rows
                .iter()
                .skip(20)
                .map(|(drawn, truth)| (drawn - truth).abs())
                .fold(0.0f32, f32::max);
            assert!(worst < 0.05, "{hz} Hz display: worst {worst:.3} px");
        }
    }

    #[test]
    fn frame_stepped_presented_pose_runs_after_feature_view_sync() {
        use ambition_platformer2d_shared_tangle::schedule::{
            Platformer2dSimulationPhase, SimScheduleExt as _,
        };
        use bevy::ecs::schedule::{NodeId, Schedules};
        use bevy::prelude::{App, IntoScheduleConfigs as _, Update};

        let mut app = App::new();
        app.set_sim_schedule(Update);
        app.add_plugins(PresentedPosePlugin);
        // Touch the producer set explicitly; the presented-pose systems already
        // register their consumer set through the plugin.
        app.add_systems(
            Update,
            (|| {}).in_set(Platformer2dSimulationPhase::FeatureViewSync),
        );

        let schedules = app.world().resource::<Schedules>();
        let schedule = schedules
            .get(Update)
            .expect("Update schedule must exist after PresentedPosePlugin");
        let graph = schedule.graph();
        let producer = graph
            .system_sets
            .get_key(Platformer2dSimulationPhase::FeatureViewSync.intern())
            .expect("FeatureViewSync must be registered");
        let consumer = graph
            .system_sets
            .get_key(PresentedPoseSet.intern())
            .expect("PresentedPoseSet must be registered");
        assert!(
            graph
                .dependency()
                .graph()
                .contains_edge(NodeId::Set(producer), NodeId::Set(consumer)),
            "frame-stepped hosts require FeatureViewSync -> PresentedPoseSet; otherwise the camera can sample a stale pre-portal pose"
        );
    }

    /// Every resampler is ordered after the phase it resamples against.
    ///
    /// Stated on the SETS, so it holds for the rollback host's sampler too — that one lives in
    /// `ambition_platformer2d_runtime` (this crate must not learn about netcode) and cannot be
    /// reached from here.
    #[test]
    fn the_phase_is_sampled_before_every_pose_is_resampled() {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        use bevy::ecs::schedule::{NodeId, Schedules};
        use bevy::prelude::{App, FixedUpdate};

        let mut app = App::new();
        app.set_sim_schedule(FixedUpdate);
        app.add_plugins(PresentedPosePlugin);

        let schedules = app.world().resource::<Schedules>();
        let graph = schedules
            .get(Update)
            .expect("Update exists after PresentedPosePlugin")
            .graph();
        let sample = graph
            .system_sets
            .get_key(PresentedPoseStage::SamplePhase.intern())
            .expect("SamplePhase must be registered");
        let resample = graph
            .system_sets
            .get_key(PresentedPoseStage::Resample.intern())
            .expect("Resample must be registered");
        assert!(
            graph
                .dependency()
                .graph()
                .contains_edge(NodeId::Set(sample), NodeId::Set(resample)),
            "a pose resampled against a phase nobody has published yet is drawn \
             a whole tick off on the frame a tick lands, then snapped back — a \
             per-frame stutter"
        );
    }

    #[test]
    fn presented_leads_the_tick_pose_by_the_phase() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);

        pose.resample(0.0, false);
        assert_eq!(
            pose.presented(),
            Vec2::new(6.0, 0.0),
            "phase 0 draws the tick pose exactly — no latency"
        );
        pose.resample(0.5, false);
        assert_eq!(pose.presented(), Vec2::new(9.0, 0.0));
    }

    /// INTERPOLATED, a body moving steadily is drawn exactly one tick behind
    /// its last pose, at every phase.
    #[test]
    fn interpolated_draws_a_steady_body_one_tick_behind() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        for phase in [0.0, 0.25, 0.5, 1.0] {
            pose.resample(phase, true);
            assert!((pose.presented().x - 6.0 * phase).abs() < 1e-4, "phase {phase}: {:?}", pose.presented());
        }
    }

    /// INTERPOLATED, a body that stops is never drawn past where it stopped:
    /// the overshoot and snap-back extrapolation draws at every stop.
    #[test]
    fn interpolated_never_draws_a_stopped_body_past_its_stop() {
        let mut ahead = pose_at(Vec2::ZERO);
        let mut between = pose_at(Vec2::ZERO);
        for (tick, x) in [(1, 6.0), (2, 12.0), (3, 12.0)] {
            ahead.push(Vec2::new(x, 0.0), tick, true, Vec2::ZERO);
            between.push(Vec2::new(x, 0.0), tick, true, Vec2::ZERO);
            for phase in [0.0, 0.5, 0.99] {
                ahead.resample(phase, false);
                between.resample(phase, true);
                assert!(between.presented().x <= 12.0 + 1e-4, "tick {tick} phase {phase}: drawn past the stop");
            }
        }
        // Extrapolated, the last moving tick drew it most of a step past 12.
        let mut probe = pose_at(Vec2::ZERO);
        probe.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        probe.push(Vec2::new(12.0, 0.0), 2, true, Vec2::ZERO);
        probe.resample(0.99, false);
        assert!(probe.presented().x > 17.0);
    }

    /// INTERPOLATED, a warped body is drawn at the warp's exit, never back
    /// along its heading, which may be the far side of the warp.
    #[test]
    fn interpolated_draws_a_warped_body_at_the_exit() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        pose.push_warped(Vec2::new(500.0, 0.0), Vec2::new(360.0, 0.0), 2, None);
        pose.resample(0.0, true);
        assert_eq!(pose.presented(), Vec2::new(500.0, 0.0));
    }

    /// INTERPOLATED, a body a pair carried in an earlier tick of a frame that
    /// ran two travelled on the far side through the last one, so it is drawn
    /// moving there, a pace behind its pose at the frame's start, not parked
    /// at the exit (portal M4). The parked control is a warp in the last tick.
    #[test]
    fn interpolated_draws_an_earlier_ticks_warp_travelling_on_the_far_side() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        pose.push_warped_before(Vec2::new(500.0, 0.0), Vec2::new(360.0, 0.0), 3);
        pose.resample(0.0, true);
        assert_eq!(pose.presented(), Vec2::new(494.0, 0.0), "a pace behind, along its heading");
        pose.resample(0.5, true);
        assert_eq!(pose.presented(), Vec2::new(497.0, 0.0));
        let mut parked = pose_at(Vec2::ZERO);
        parked.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        parked.push_warped(Vec2::new(500.0, 0.0), Vec2::new(360.0, 0.0), 3, None);
        parked.resample(0.0, true);
        assert_eq!(parked.presented(), Vec2::new(500.0, 0.0), "control: a last-tick warp parks");
    }

    /// INTERPOLATED, a body that crossed a portal pair inside the drawn tick
    /// is drawn on the entry side until the crossing time and on the exit
    /// side from it (portal M4): the chart change is applied when the body
    /// crossed, not at the start of the tick it crossed in. The control is
    /// the same warp declared with no crossing, which is drawn at the exit
    /// for the whole tick.
    #[test]
    fn interpolated_draws_a_crossing_on_its_side_of_the_crossing_time() {
        let leg = CrossingLeg { from: Vec2::ZERO, to: Vec2::new(10.0, 0.0), start: 0.0, end: 0.5, ..Default::default() };
        let crossing = PresentedCrossing::new(&[leg], Vec2::new(500.0, 0.0), 0.5).unwrap();
        let end = Vec2::new(510.0, 0.0);
        let drawn = |crossing: Option<PresentedCrossing>, phase: f32| {
            let mut pose = pose_at(Vec2::ZERO);
            pose.push_warped(end, Vec2::new(1200.0, 0.0), 1, crossing);
            pose.resample(phase, true);
            pose.presented()
        };
        assert_eq!(drawn(Some(crossing), 0.0), Vec2::new(0.0, 0.0));
        assert_eq!(drawn(Some(crossing), 0.25), Vec2::new(5.0, 0.0), "before it crossed: the entry side");
        assert_eq!(drawn(Some(crossing), 0.5), Vec2::new(500.0, 0.0), "at the crossing: the mapped point");
        assert_eq!(drawn(Some(crossing), 0.75), Vec2::new(505.0, 0.0), "after: the exit side");
        assert_eq!(drawn(None, 0.25), end, "control: a warp with no crossing parks at the exit");
        // Spanning two ticks, the view still draws only the last one, which
        // the crossing covers: the same entry side.
        let mut late = pose_at(Vec2::ZERO);
        late.push_warped(end, Vec2::new(1200.0, 0.0), 2, Some(crossing));
        late.resample(0.25, true);
        assert_eq!(late.presented(), Vec2::new(5.0, 0.0));
        // Extrapolated views draw after the tick's end, so the crossing is behind them.
        let mut ahead = pose_at(Vec2::ZERO);
        ahead.push_warped(end, Vec2::new(1200.0, 0.0), 1, Some(crossing));
        ahead.resample(0.25, false);
        assert!(ahead.presented().x >= end.x);
    }

    /// A chain of crossings in one tick is drawn leg by leg: each leg in its
    /// own chart over its own interval, then the arrival from the last
    /// crossing (the two-pair witness of `placement/tests.rs`: A at x 0 to
    /// 100, B at x 150 to 300).
    #[test]
    fn interpolated_draws_a_chain_of_crossings_leg_by_leg() {
        let legs = [
            CrossingLeg { from: Vec2::new(-10.0, 0.0), to: Vec2::new(0.0, 0.0), start: 0.0, end: 0.125, ..Default::default() },
            CrossingLeg { from: Vec2::new(100.0, 0.0), to: Vec2::new(150.0, 0.0), start: 0.125, end: 0.75, ..Default::default() },
        ];
        let crossing = PresentedCrossing::new(&legs, Vec2::new(300.0, 0.0), 0.75).unwrap();
        let end = Vec2::new(320.0, 0.0);
        let drawn = |phase: f32| {
            let mut pose = pose_at(Vec2::ZERO);
            pose.push_warped(end, Vec2::new(4800.0, 0.0), 1, Some(crossing));
            pose.resample(phase, true);
            pose.presented()
        };
        assert_eq!(drawn(0.0625), Vec2::new(-5.0, 0.0), "before the first crossing");
        assert_eq!(drawn(0.4375), Vec2::new(125.0, 0.0), "between the pairs, in A's exit chart");
        assert_eq!(drawn(0.875), Vec2::new(310.0, 0.0), "after the second crossing");
        assert!(PresentedCrossing::new(&[], end, 0.5).is_none());
        // A chain past the cap has no projection: its warp is a cut.
        let x = |from: f32, start: f32, end: f32| CrossingLeg {
            from: Vec2::new(from, 0.0), to: Vec2::new(from + 10.0, 0.0), start, end, ..Default::default()
        };
        let long = [x(0.0, 0.0, 0.2), x(100.0, 0.2, 0.25), x(200.0, 0.25, 0.4), x(300.0, 0.4, 0.55), x(400.0, 0.55, 0.7)];
        assert!(PresentedCrossing::new(&long, Vec2::new(500.0, 0.0), 0.7).is_none());
        assert!(PresentedCrossing::new(&long[..4], Vec2::new(500.0, 0.0), 0.7).is_some());
    }

    #[test]
    fn a_resting_body_never_drifts() {
        let mut pose = pose_at(Vec2::new(10.0, 20.0));
        pose.push(Vec2::new(10.0, 20.0), 1, true, Vec2::ZERO);
        for phase in [0.0, 0.5, 0.99] {
            pose.resample(phase, false);
            assert_eq!(pose.presented(), Vec2::new(10.0, 20.0));
        }
    }

    #[test]
    fn a_blocked_body_extrapolates_only_as_far_as_it_actually_moved() {
        // Running at 400 px/s would cover ~6.7 px, but collision stopped it
        // after 1.0. Extrapolation rides the REAL displacement, so it cannot
        // predict deep into the wall.
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(1.0, 0.0), 1, true, Vec2::ZERO);
        pose.resample(1.0, false);
        assert_eq!(pose.presented(), Vec2::new(2.0, 0.0));
    }

    #[test]
    fn a_body_that_crouches_is_not_drawn_stepping_down() {
        // A feet-planted crouch halves the box and moves the centre down by a
        // quarter of the standing height; the feet hold still. Extrapolating
        // that move as travel drew the body, and framed the camera, a further
        // step down for a frame.
        let mut pose = pose_at(Vec2::ZERO);
        pose.size = Vec2::new(20.0, 40.0);
        let crouched = Vec2::new(20.0, 20.0);
        let resized = resize_shift(pose.size, crouched, Vec2::new(0.0, 1.0));
        assert_eq!(resized, Vec2::new(0.0, 10.0));
        pose.push(Vec2::new(0.0, 10.0), 1, true, resized);
        pose.resample(0.75, false);
        assert_eq!(pose.presented(), Vec2::new(0.0, 10.0));
        assert_eq!(pose.tick_delta(), Vec2::ZERO);
    }

    #[test]
    fn a_teleport_is_drawn_as_a_jump_not_flung_further() {
        let vel = Vec2::new(400.0, 0.0);
        assert!(travelled_under_own_power(
            Vec2::ZERO,
            Vec2::new(6.7, 0.0),
            vel,
            1
        ));
        assert!(!travelled_under_own_power(
            Vec2::ZERO,
            Vec2::new(900.0, 0.0),
            vel,
            1
        ));
        // ...and the same 900 px IS honest travel when the frame banked a
        // backlog: 40 ticks at 400 px/s covers it. A one-tick budget would call
        // this a teleport and drop the smoothing for that frame.
        assert!(travelled_under_own_power(
            Vec2::ZERO,
            Vec2::new(900.0, 0.0),
            vel,
            40
        ));

        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(900.0, 0.0), 1, false, Vec2::ZERO);
        pose.resample(1.0, false);
        assert_eq!(
            pose.presented(),
            Vec2::new(900.0, 0.0),
            "a discontinuous move parks at the destination for the whole tick"
        );
    }

    #[test]
    fn a_short_warp_keeps_the_pace_and_is_not_drawn_a_hop_ahead() {
        // Walking 4.5 px a tick, then a thin-wall door carries it 16 px more.
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(4.5, 0.0), 1, true, Vec2::ZERO);
        pose.push_warped(Vec2::new(25.0, 0.0), Vec2::new(270.0, 0.0), 2, None);
        pose.resample(1.0, false);
        assert_eq!(pose.presented(), Vec2::new(29.5, 0.0));
        // A pair that turns it: the pace goes the way it now moves.
        let mut turned = pose_at(Vec2::ZERO);
        turned.push(Vec2::new(4.0, 0.0), 1, true, Vec2::ZERO);
        turned.push_warped(Vec2::new(50.0, 50.0), Vec2::new(0.0, -240.0), 2, None);
        turned.resample(0.5, false);
        assert_eq!(turned.presented(), Vec2::new(50.0, 48.0));
        // At rest it parks.
        let mut rest = pose_at(Vec2::ZERO);
        rest.push(Vec2::new(4.0, 0.0), 1, true, Vec2::ZERO);
        rest.push_warped(Vec2::new(50.0, 0.0), Vec2::ZERO, 2, None);
        rest.resample(1.0, false);
        assert_eq!(rest.presented(), Vec2::new(50.0, 0.0));
    }

    #[test]
    fn slow_motion_shrinks_the_extrapolation_with_the_displacement() {
        // Same speed, a tenth of the sim dt: the tick delta shrinks, so the
        // presented lead shrinks with it. Nothing reads `time_scale` to do it.
        let mut full = pose_at(Vec2::ZERO);
        full.push(Vec2::new(6.7, 0.0), 1, true, Vec2::ZERO);
        full.resample(0.5, false);

        let mut slow = pose_at(Vec2::ZERO);
        slow.push(Vec2::new(0.67, 0.0), 1, true, Vec2::ZERO);
        slow.resample(0.5, false);

        assert!(slow.presented().x < full.presented().x * 0.2);
    }

    #[test]
    fn authoritative_stays_the_tick_pose() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(6.0, 0.0), 1, true, Vec2::ZERO);
        pose.resample(1.0, false);
        assert_eq!(
            pose.authoritative(),
            Vec2::new(6.0, 0.0),
            "debug overlays that must not lie read this, not the presented pose"
        );
    }

    ///  THE POPULATION IS EVERY BODY, and it was not.
    ///
    /// A boss or an actor carries `BodyKinematics` and no `BodyPoseView` — that
    /// read model is rebuilt only `With<PlayerVisual>`. While this system joined
    /// on the view, every such body published no presented pose at all, and each
    /// consumer that looked one up took its "no history" fallback forever. The
    /// visible cost was a combat overlay drawing a player's strike on the frame
    /// clock beside a boss's on the tick clock.
    #[test]
    fn a_body_with_no_pose_view_still_gets_a_presented_pose() {
        use ambition_platformer2d_core::BodyKinematics;
        use bevy::prelude::{App, Update};

        let mut app = App::new();
        app.init_resource::<SimTick>();
        #[cfg(feature = "simulation")]
        app.add_systems(Update, finish_edge_exit
            .after(advance_presented_body_poses)
            .in_set(PresentedPoseStage::Resample));
        app.init_resource::<PresentationPhase>();
        app.add_systems(Update, advance_presented_body_poses);

        let mut kin = BodyKinematics::default();
        kin.pos = Vec2::new(120.0, 40.0);
        // A feature body: kinematics, no player pose view.
        let feature_body = app.world_mut().spawn(kin.clone()).id();
        // A player-bodied one, which already worked.
        let player_body = app
            .world_mut()
            .spawn((kin.clone(), BodyPoseView::default()))
            .id();

        app.update();

        for (label, entity) in [("feature", feature_body), ("player", player_body)] {
            let presented = app
                .world()
                .entity(entity)
                .get::<PresentedPose>()
                .unwrap_or_else(|| panic!("the {label} body must publish a presented pose"));
            assert_eq!(
                presented.presented(),
                kin.pos,
                "first sight presents exactly where the body is",
            );
            assert_eq!(
                presented.delta(),
                Vec2::ZERO,
                "and a body with no history is drawn where it was resolved",
            );
        }
    }

    /// The delta is what a rigidly attached row is translated by, and it is
    /// the same number for every row of one body.
    #[test]
    fn the_delta_is_the_presented_lead_over_the_authoritative_pose() {
        let mut pose = pose_at(Vec2::ZERO);
        pose.push(Vec2::new(10.0, 0.0), 1, true, Vec2::ZERO);
        pose.resample(0.5, false);
        assert_eq!(pose.authoritative(), Vec2::new(10.0, 0.0));
        assert_eq!(pose.presented(), Vec2::new(15.0, 0.0));
        assert_eq!(
            pose.delta(),
            pose.presented() - pose.authoritative(),
            "the delta IS that difference; a consumer must never re-derive it \
             from a second source that can disagree",
        );
    }

    ///  WHY THE CAMERA CARRIES ITS FRAMING POSE BY THE DELTA.
    ///
    /// That is correct only when the pose being framed IS the followed body's own — and it silently
    /// is not when the camera frames a CAST, where the pose is the pair's CENTRE and the presented
    /// sample comes from one anchor seat. Assigning then throws the centre away and points the
    /// camera at that seat. It was unreachable only while fighters published no presented pose.
    #[test]
    fn carrying_by_the_delta_equals_replacing_only_for_the_bodys_own_pose() {
        let mut pose = pose_at(Vec2::new(100.0, 0.0));
        pose.push(Vec2::new(112.0, 0.0), 1, true, Vec2::ZERO);
        pose.resample(0.5, false);

        let own = pose.authoritative();
        assert_eq!(
            own + pose.delta(),
            pose.presented(),
            "for the followed body's own pose the two rules agree exactly",
        );

        // A framing centre between two bodies is NOT the anchor's pose.
        let centre = Vec2::new(60.0, 0.0);
        assert_eq!(centre + pose.delta(), Vec2::new(66.0, 0.0));
        assert_ne!(
            centre + pose.delta(),
            pose.presented(),
            "replacing would have snapped the camera from the centre onto the \
             anchor seat — 46px here, and half the cast's span in general",
        );
    }
}
