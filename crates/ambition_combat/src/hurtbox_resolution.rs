//! Hurtboxes resolved from simulation state and clocks, independent of rendering.
//!
//! Combat geometry over prepared character facts; the actor kernel schedules the
//! two systems and registers the components. (Carved from the kernel's
//! `character_runtime`, D33, 2026-09-03.)
//!
//! Active move overrides use the move clock; body status poses use their own
//! deterministic timers or locomotion phase; default shapes are static. A body
//! without authored hurtboxes may use the sprite-derived compatibility box, but
//! rendered frames never become gameplay authority.

use bevy::prelude::*;

use ambition_characters::actor::BodyCombat;
use ambition_entity_catalog::{HurtboxDoc, HurtboxVolume};
use ambition_platformer2d_core::{BodyMotionFacts, movement::GaitTuning};

/// A body's authored hurtbox document. Absence selects the sprite-derived
/// compatibility box.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AuthoredHurtboxes(pub HurtboxDoc);

/// Authoritative body-state pose and gait, each with its elapsed proper time.
/// Pose ids are gameplay facts from [`BODY_POSES`], not renderer animation
/// rows. The gait is how a grounded body moves ([`grounded_gait`]); it is kept
/// apart from the pose, so the hurtbox profiles keyed by pose id do not change
/// when a body walks.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct BodyPoseClock {
    pub pose: String,
    /// Seconds since this pose was entered, in the body's own proper time.
    pub elapsed_s: f32,
    pub gait: Gait,
    /// Sample time within the current gait row.
    pub gait_elapsed_s: f32,
    pub gait_cycles: GaitCycles,
}

/// Ground travel and duration of the locomotion rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GaitCycles {
    tuning: GaitTuning,
    walk: Option<GaitCycle>,
    run: Option<GaitCycle>,
    sprint: Option<GaitCycle>,
    frame_height: f32,
    /// The height of the body in sheet pixels, or 0 when the sheet does not state it.
    body_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct GaitCycle {
    distance_px: f32,
    duration_s: f32,
    /// Use the stride from the movement settings for this row.
    guessed: bool,
}

const CADENCE_HEIGHT: f32 = 80.0;
/// No body runs at less than this speed (its own heights in a second, at
/// [`CADENCE_HEIGHT`]): one with a very short stride would else run at all times.
const RUNS_FROM: f32 = 1.0;

/// How fast the legs of a body `height` px high can go (cycles per second). Short legs
/// swing faster, as a short pendulum does.
fn cadence(tuning: GaitTuning, gait: Gait, height: f32) -> f32 {
    let most = match gait {
        Gait::Running => tuning.run,
        Gait::Sprinting => tuning.sprint,
        _ => tuning.walk,
    };
    most.max(0.0) * quickness(height)
}

/// How much quicker the legs of a body `height` px high are than those of one
/// [`CADENCE_HEIGHT`] px high.
fn quickness(height: f32) -> f32 {
    (CADENCE_HEIGHT / height.max(1.0)).sqrt().clamp(0.7, 1.35)
}

impl GaitCycles {
    /// The cycles of a sheet, on which the body is `body_height` px high.
    pub fn from_landmarks(table: &ambition_characters::actor::BodyLandmarkTable, body_height: Option<f32>) -> Self {
        let tuning = GaitTuning::default();
        let body_height = body_height.unwrap_or(0.0);
        let cycle = |name| {
            let clip = table.clip(name)?;
            // A run with no stated travel must still be a run: without a cycle of its
            // own, the body would be drawn in its walk.
            let usual = match name {
                "walk" => Some(tuning.walk_stride),
                "run" => Some(tuning.run_stride),
                _ => None,
            }
            .filter(|_| body_height > 0.0)
            .map(|stride| stride * body_height);
            let distance_px = clip.gait_cycle_px.or(usual)?;
            (clip.looping && distance_px > 0.0 && clip.frame_duration_s > 0.0 && !clip.frames.is_empty())
                .then(|| GaitCycle {
                    distance_px,
                    duration_s: clip.frame_duration_s * clip.frames.len() as f32,
                    guessed: clip.gait_cycle_px.is_none(),
                })
        };
        Self { tuning, walk: cycle("walk"), run: cycle("run"), sprint: cycle("sprint"), frame_height: table.frame_height, body_height }
    }

    fn apply_tuning(&mut self, tuning: GaitTuning) {
        if self.tuning == tuning { return; }
        self.tuning = tuning;
        for (cycle, stride) in [(&mut self.walk, tuning.walk_stride), (&mut self.run, tuning.run_stride)] {
            if let Some(cycle) = cycle.as_mut().filter(|cycle| cycle.guessed) {
                cycle.distance_px = self.body_height * stride.max(f32::EPSILON);
            }
        }
    }

    /// The gait that carries a body at `speed`: a walk whose legs cannot keep up is a
    /// run, and a run whose legs cannot is a sprint, if the art has one whose travel is
    /// known. `was` is the gait now.
    fn hurried(self, mut gait: Gait, was: Gait, speed: f32, pixels_to_world: Option<f32>) -> Gait {
        let Some(scale) = pixels_to_world.filter(|_| self.body_height > 0.0) else { return gait };
        for (slow, fast, row) in [(Gait::Walking, Gait::Running, "run"), (Gait::Running, Gait::Sprinting, "sprint")] {
            let Some((_, legs)) = self.cycle(slow).filter(|_| gait == slow && self.cycle(fast).is_some_and(|(name, _)| name == row)) else {
                continue;
            };
            // One who runs goes on until a walk is enough.
            let from = if was as u8 >= fast as u8 { 1.0 } else { self.tuning.hurry_factor };
            let height = self.body_height * scale;
            let keeps_up = cadence(self.tuning, slow, height) * legs.distance_px * scale;
            let least = if slow == Gait::Walking { RUNS_FROM * height * quickness(height) } else { 0.0 };
            if speed > keeps_up.max(least) * from {
                gait = fast;
            }
        }
        gait
    }

    pub fn has_travel(self) -> bool {
        self.walk.is_some() || self.run.is_some()
    }

    fn cycle(self, gait: Gait) -> Option<(&'static str, GaitCycle)> {
        match gait {
            Gait::Walking => self.walk.map(|cycle| ("walk", cycle)),
            Gait::Running => self.run.map(|cycle| ("run", cycle))
                .or_else(|| self.walk.map(|cycle| ("walk", cycle))),
            Gait::Sprinting => self.sprint.map(|cycle| ("sprint", cycle)).or_else(|| self.cycle(Gait::Running)),
            _ => None,
        }
    }
}

/// Reaction beats with separate time origins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionBeat {
    Recoil,
    Launch,
    Tumble,
}

impl ReactionBeat {
    fn active(combat: &BodyCombat, motion: Option<&BodyMotionFacts>) -> Option<Self> {
        if let Some(motion) = motion.filter(|motion| motion.tumbling) {
            return Some(if motion.launched.is_some() { Self::Launch } else { Self::Tumble });
        }
        (combat.is_in_hitstun() || combat.hit_flash > 0.0).then_some(Self::Recoil)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ReactionClock {
    beat: ReactionBeat,
    occurrence: u32,
    elapsed_s: f32,
}

impl ReactionClock {
    fn matches(self, beat: ReactionBeat, struck: u32) -> bool {
        self.beat == beat && (beat == ReactionBeat::Tumble || self.occurrence == struck)
    }
}

impl BodyPoseClock {
    pub fn new(pose: impl Into<String>, elapsed_s: f32) -> Self {
        Self {
            pose: pose.into(),
            elapsed_s,
            gait: Gait::Standing,
            gait_elapsed_s: 0.0,
            gait_cycles: GaitCycles::default(),
        }
    }

    /// The row and sample time for a locomotion loop driven by distance.
    pub fn distance_gait(&self) -> Option<(&'static str, f32)> {
        let (row, _) = self.gait_cycles.cycle(self.gait)?;
        (self.pose == POSE_IDLE).then_some((row, self.gait_elapsed_s))
    }

    /// How far through its stride the body is, 0 to 1, while its legs go with the ground.
    pub fn stride_phase(&self) -> Option<f32> {
        let (_, cycle) = self.gait_cycles.cycle(self.gait)?;
        Some(self.gait_elapsed_s / cycle.duration_s)
    }

    /// Continue the current stride on a copy of the clock for presentation.
    pub fn continue_stride(
        &mut self,
        travel: f32,
        posed: Option<&ambition_sprite_sheet::character::SpritePosedBody>,
        size: Option<&crate::components::ActorRenderSize>,
        dt: f32,
    ) {
        let scale = crate::body_landmarks::drawn_world_per_pixel(posed, size, self.gait_cycles.frame_height);
        self.advance_gait(self.gait, travel, scale, dt);
    }

    fn advance_gait(&mut self, gait: Gait, travel: f32, pixels_to_world: Option<f32>, dt: f32) {
        self.gait_elapsed_s = if let Some((_, cycle)) = self.gait_cycles.cycle(gait) {
            let phase = self.gait_cycles.cycle(self.gait)
                .map_or(0.0, |(_, previous)| self.gait_elapsed_s / previous.duration_s);
            let own = dt / cycle.duration_s;
            let height = self.gait_cycles.body_height;
            let advance = pixels_to_world.map_or(own, |scale| {
                let on_the_ground = travel / (cycle.distance_px * scale);
                let tuning = self.gait_cycles.tuning;
                let most = if height > 0.0 { cadence(tuning, gait, height * scale) * dt } else { f32::INFINITY };
                if cycle.guessed && travel != 0.0 {
                    return on_the_ground.abs().max(own * tuning.slowest_fraction).min(most);
                }
                on_the_ground.clamp(-most, most)
            });
            (phase + advance).rem_euclid(1.0) * cycle.duration_s
        } else if self.gait == gait {
            self.gait_elapsed_s + dt
        } else {
            0.0
        };
        self.gait = gait;
    }
}

/// The action clock for a sheet's reaction pose.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyReactionClock(Option<ReactionClock>);

impl BodyReactionClock {
    /// Occurrence and proper seconds for the requested reaction. A strike
    /// that lands after the clock step first shows at its time origin.
    pub fn sample(&self, beat: ReactionBeat, struck: u32) -> (u32, f32) {
        self.0
            .filter(|clock| clock.matches(beat, struck))
            .map_or((struck, 0.0), |clock| (clock.occurrence, clock.elapsed_s))
    }

    fn advanced(self, combat: &BodyCombat, motion: Option<&BodyMotionFacts>, dt: f32) -> Self {
        Self(ReactionBeat::active(combat, motion).map(|beat| {
            let occurrence = combat.struck_occurrence;
            match self.0.filter(|clock| clock.matches(beat, occurrence)) {
                Some(clock) => ReactionClock { elapsed_s: clock.elapsed_s + dt, ..clock },
                None => {
                    // The strike was published at the previous combat cut.
                    // A new movement beat first appears at this cut.
                    let after_strike = beat == ReactionBeat::Recoil
                        || self.0.is_some_and(|clock| clock.beat == beat);
                    ReactionClock { beat, occurrence, elapsed_s: if after_strike { dt } else { 0.0 } }
                }
            }
        }))
    }

    pub(crate) fn probe(&self) -> u64 {
        self.0.map_or(0, |reaction| {
            u64::from(reaction.elapsed_s.to_bits()).rotate_left(11)
                ^ (u64::from(reaction.occurrence) << 32)
                ^ (reaction.beat as u64 + 1)
        })
    }
}

/// How a grounded body moves, from simulation facts only. Presentation picks
/// its Idle / Walk / Run row with the same rule ([`grounded_gait`]) but with
/// its own dead band, so the sprite row and the rig clip of a body agree
/// outside that band.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Gait {
    #[default]
    Standing,
    Walking,
    Running,
    /// A run that its legs cannot keep up with ([`GaitCycles`]).
    Sprinting,
    Skidding,
}

/// Below this speed in canonical body units per second along its run axis,
/// a body stands. One value for every body: the gait selects the rig clip
/// that the hurt geometry and the
/// attachments are solved from, so it is a gameplay fact.
///
/// ⛔ NOT THE SPRITE DEAD BAND. The sprite pickers keep their own (12 for a
/// player, 8 for an actor) in `ambition_character_sprites`. Until 2026-09-30
/// this rule took the player's 12 when the body had a
/// `PlayerBlinkCameraState`, so two bodies at speed 11 with the same motion
/// facts had different hurt geometry because one had a camera state.
pub const STANDING_BELOW: f32 = 8.0;

/// The gait of a grounded body. `speed` is the speed along its run axis or
/// ridden surface, in canonical body units per second (not total speed).
/// `running` and `skidding` are `BodyMotionFacts`.
pub fn grounded_gait(speed: f32, running: bool, skidding: bool, standing_below: f32) -> Gait {
    if skidding {
        Gait::Skidding
    } else if speed < standing_below {
        Gait::Standing
    } else if running {
        Gait::Running
    } else {
        Gait::Walking
    }
}

impl Default for BodyPoseClock {
    fn default() -> Self {
        Self::new(POSE_IDLE, 0.0)
    }
}

/// Body-state pose ids the engine writes. Content may author a profile for any of
/// them; an unauthored one falls through to the default shapes.
///
/// this list is a CONTRACT, not a wish list. An id documented here that
/// [`body_pose`] can never produce is worse than a missing feature: content
/// authors a profile for it, the profile validates, and it is silently never
/// selected. [`BODY_POSES`] and `body_pose`'s reachable set are pinned equal by
/// a test, so a pose cannot be named without also being written.
pub const POSE_IDLE: &str = "idle";
pub const POSE_HITSTUN: &str = "hitstun";
pub const POSE_AIRBORNE: &str = "airborne";
pub const POSE_CROUCH: &str = "crouch";

/// Every pose id the engine writes. See the note on [`POSE_IDLE`].
pub const BODY_POSES: [&str; 4] = [POSE_HITSTUN, POSE_CROUCH, POSE_AIRBORNE, POSE_IDLE];

/// The pose selection rule, from authoritative simulation facts only.
///
/// Precedence is by how much the state overrides the body's shape: hitstun is a
/// reaction the body does not choose, a crouch is a stance it does, and airborne
/// is merely where it is. crouch outranks airborne because `BodyMode` only
/// reaches `Crouching` through a grounded stance change — the two are not
/// expected to be true at once, and if they ever are, the stance is the thing
/// that actually changed the silhouette.
pub fn body_pose(hitstun: bool, crouching: bool, airborne: bool) -> &'static str {
    if hitstun {
        POSE_HITSTUN
    } else if crouching {
        POSE_CROUCH
    } else if airborne {
        POSE_AIRBORNE
    } else {
        POSE_IDLE
    }
}

/// The volumes a body is damageable through THIS tick, and where they came from.
///
/// Derived every tick before anything tests against it, so it is rollback-derived
/// rather than rollback state.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct ResolvedHurtboxes {
    pub volumes: Vec<HurtboxVolume>,
    pub source: HurtboxSelection,
}

/// Which authored source answered, so a wrong box is diagnosable without
/// guessing which of three timelines won.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HurtboxSelection {
    /// A move-time override, sampled on the move clock.
    MoveOverride,
    /// A body pose/status profile, sampled on that state's timer.
    PoseProfile,
    /// The hurt parts of the body's semantic rig at its resolved pose
    /// (`crate::body_rig`). Outranks the authored pose profiles and default,
    /// and is outranked by a move override.
    RigDefault,
    /// The authored default shapes.
    Default,
    /// Nothing authored. The caller keeps its sprite-derived compatibility box —
    /// distinct from "authored an empty timeline", which would mean invulnerable.
    #[default]
    Unauthored,
}

/// Resolve one body's hurtboxes from its authored doc and its live clocks.
///
/// Pure, and takes the clocks as values: that is what makes it testable headless
/// and what keeps a renderer from being able to reach it.
pub fn resolve_hurtboxes(
    doc: &HurtboxDoc,
    active_move: Option<(&str, f32)>,
    pose: Option<(&str, f32)>,
) -> ResolvedHurtboxes {
    resolve_hurtboxes_with_rig(Some(doc), || None, active_move, pose)
}

/// [`resolve_hurtboxes`] for a body that may also carry a semantic rig.
///
/// One precedence, no reconciliation: an authored MOVE override, else the
/// rig's hurt parts (`rig_volumes`, asked only when no move override
/// answered), else the authored pose profile, else the authored default.
/// A rig with no hurt parts answers `None` and changes nothing.
pub fn resolve_hurtboxes_with_rig(
    doc: Option<&HurtboxDoc>,
    rig_volumes: impl FnOnce() -> Option<Vec<HurtboxVolume>>,
    active_move: Option<(&str, f32)>,
    pose: Option<(&str, f32)>,
) -> ResolvedHurtboxes {
    if let (Some(doc), Some((move_id, elapsed_s))) = (doc, active_move) {
        if let Some(volumes) = doc
            .moves
            .get(move_id)
            .and_then(|timeline| timeline.volumes_at(elapsed_s))
        {
            return ResolvedHurtboxes {
                volumes: volumes.to_vec(),
                source: HurtboxSelection::MoveOverride,
            };
        }
    }
    if let Some(volumes) = rig_volumes() {
        return ResolvedHurtboxes {
            volumes,
            source: HurtboxSelection::RigDefault,
        };
    }
    match doc {
        Some(doc) => resolve_authored_defaults(doc, pose),
        None => ResolvedHurtboxes::default(),
    }
}

fn resolve_authored_defaults(doc: &HurtboxDoc, pose: Option<(&str, f32)>) -> ResolvedHurtboxes {
    // Ask the sources in precedence order individually rather than taking
    // `volumes_for`'s answer blind, because the CALLER needs to know which one
    // won: "the box is wrong" is unactionable until you know whether a move
    // override, the rig, a pose profile, or the default produced it.
    if let Some((pose_id, elapsed_s)) = pose {
        if let Some(volumes) = doc
            .poses
            .get(pose_id)
            .and_then(|timeline| timeline.volumes_at(elapsed_s))
        {
            return ResolvedHurtboxes {
                volumes: volumes.to_vec(),
                source: HurtboxSelection::PoseProfile,
            };
        }
    }
    match doc
        .default
        .as_ref()
        .and_then(|timeline| timeline.volumes_at(0.0))
    {
        Some(volumes) => ResolvedHurtboxes {
            volumes: volumes.to_vec(),
            source: HurtboxSelection::Default,
        },
        None => ResolvedHurtboxes::default(),
    }
}

/// Publish every authored body's resolved hurtboxes for this tick.
///
/// Reads the MOVE clock from `MovePlayback.t` — the owner's proper time since the
/// move started, which is the same clock the move's own hit windows use, so a
/// move's hurtbox timeline and its hitbox timeline cannot disagree about when they
/// are. A retimed move's hurt keys stay on its source timeline: they are read
/// at `MoveSpec::source_motion`'s source instant of that clock. The pose clock comes from the body state.
///
/// Deliberately NOT a query for `CharacterAnimator`, `Sprite`, or anything in
/// `ambition_render`. This crate cannot even name them, which is the strongest
/// available form of §4.11's prohibition.
/// The set [`resolve_body_hurtboxes`] runs in — **published so a consumer can
/// order against a PHASE instead of against this function's identity.**
///
/// ⭐⭐ IT EXISTS BECAUSE A CONSUMER WAS NAMING THE SYSTEM, and the consumer said
/// so in its own words: *"the one intra-crate edge that is genuinely between two
/// systems: the character runtime resolves the silhouette this reads."* The edge
/// is real — `refresh_body_damageable_volumes` reads what this publishes — but
/// expressing it required `ambition_platformer2d_actor` to name a
/// function in this crate, which is private cross-domain ordering authority.
/// It did so because there was nothing else to name.
///
/// ⛔ THE MEMBERSHIP IS THE INSTALLER'S TO DECLARE. This crate publishes the
/// vocabulary; whoever composes the schedule decides which phase it sits in and
/// what shares it — the same split `HazardTickSet` above states, and the reason
/// this is a bare marker with no `configure_sets` beside it.
///
/// ⚠ ONE MEMBER TODAY, so `.after(BodyHurtboxesResolved)` is exactly
/// `.after(resolve_body_hurtboxes)` — and that is the point rather than a
/// caveat: the consumer gets the same guarantee it had, expressed in vocabulary
/// this crate can widen later without every consumer being rewritten.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyHurtboxesResolved;

pub fn resolve_body_hurtboxes(
    mut bodies: Query<(
        Option<&AuthoredHurtboxes>,
        Option<(&crate::body_rig::BodyRig, &crate::body_rig::BodyRigPose)>,
        Option<&crate::moveset::MovePlayback>,
        Option<&BodyPoseClock>,
        Option<&ambition_platformer2d_core::BodyKinematics>,
        Option<&crate::body_rig::RigFeetOffset>,
        &mut ResolvedHurtboxes,
    )>,
) {
    for (authored, rig, playback, pose, kin, feet, mut resolved) in &mut bodies {
        if authored.is_none() && rig.is_none() {
            // Nothing authors this body's hurtboxes now. Whatever an authored
            // document or a rig put here is taken back: a body that changes
            // to a form with neither must not keep the last form's hurt shape.
            if resolved.source != HurtboxSelection::Unauthored {
                *resolved = ResolvedHurtboxes::default();
            }
            continue;
        }
        // A move's hurt keys are authored on its source timeline, so a
        // retimed move reads them at the source instant of its clock (CLIP3).
        let active_move = playback.map(|p| {
            let source_t = p.spec.source_motion.as_ref().map_or(p.t, |map| map.source_s(p.t));
            (p.spec.id.as_str(), source_t)
        });
        let pose_clock = pose.map(|p| (p.pose.as_str(), p.elapsed_s));
        // The rig is feet-anchored and a hurt volume is centre-relative, so
        // the rig asks where the body's feet are from its centre.
        let rig_volumes = || {
            let (rig, rig_pose) = rig?;
            rig_pose.hurt_volumes(&rig.0, crate::body_rig::rig_feet_from_centre(feet, kin))
        };
        let next = resolve_hurtboxes_with_rig(
            authored.map(|authored| &authored.0),
            rig_volumes,
            active_move,
            pose_clock,
        );
        // Change detection: a pose holds for many ticks, and this feeds consumers
        // that key on `Changed`.
        if *resolved != next {
            *resolved = next;
        }
    }
}

/// How far a body went the way it looks, in canonical body units, from its travel along
/// `side`. A mirrored portal turns the body over and keeps its `facing`, so the way it
/// looks comes from its material too: else its legs run backward.
fn travel_forward(travel: f32, kin: &ambition_platformer2d_core::BodyKinematics, side: ambition_platformer2d_core::Vec2) -> f32 {
    travel * kin.material.project_facing(kin.facing.signum(), side) / kin.material.scale()
}

/// Advance the body's pose clocks by the action time released this step.
///
/// Hitstun outranks airborne outranks idle. The gait is written for a body on
/// the ground and is `Standing` in the air. Both the actors (in `WorldPrep`)
/// and the players (in `PlayerSimulation`) have moved this tick before this
/// runs in `Combat`, so the gait reads this tick's motion.
#[allow(clippy::type_complexity)]
pub fn advance_body_pose_clocks(
    active: Option<Res<ambition_platformer2d_core::ActiveMovementTuning>>,
    world_time: Res<ambition_time::WorldTime>,
    tick: Option<Res<ambition_time::SimTick>>,
    // A connect's room holds its bodies' pose clocks too (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    mut bodies: Query<(
        Entity,
        (
            (&ambition_characters::actor::BodyCombat, Option<&ambition_characters::actor::BodyActionStep>),
            Option<&ambition_platformer2d_core::BodyGroundState>,
            Option<&ambition_platformer2d_core::BodyModeState>,
            (Option<&ambition_time::ProperTimeScale>, Option<&ambition_time::ClockDilation>),
        ),
        (
            Option<&ambition_platformer2d_core::BodyKinematics>,
            Option<&ambition_platformer2d_core::BodyMotionFacts>,
            Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
            Option<&ambition_platformer2d_core::BodyFrameOutput>,
            Option<&ambition_platformer2d_core::MotionModel>,
        ),
        (
            Option<&ambition_sprite_sheet::character::SpritePosedBody>,
            Option<&crate::components::ActorRenderSize>,
        ),
        (Option<&mut BodyPoseClock>, Option<&mut BodyReactionClock>),
    ), Or<(With<BodyPoseClock>, With<BodyReactionClock>)>>,
) {
    for (entity, ((combat, step), ground, body_mode, scale),
        (kinematics, facts, frame, movement, model), (posed, render_size), (clock, reaction)) in &mut bodies
    {
        // The body's OWN proper time, the same clock `advance_move_playback` uses.
        // A dilated body's hitstun profile and its move profile must not disagree
        // about how much time passed, or a bullet-time hit resolves against a
        // silhouette from a different instant.
        // A body whose action is held (hitlag, held in place) holds its pose
        // clock with it, as its move and its travel do (ACT2).
        let dt = world_time.entity_dt(ambition_time::ProperTimeScale::dilated(scale.0, scale.1))
            * freeze.scale_of(entity)
            * ambition_characters::actor::BodyActionStep::share(step, combat);
        if let Some(mut reaction) = reaction {
            let next = reaction.advanced(combat, facts, dt);
            reaction.set_if_neq(next);
        }
        let Some(mut clock) = clock else { continue; };
        if let Some(active) = active.as_deref() {
            clock.gait_cycles.apply_tuning(active.gait);
        }
        let pose = body_pose(
            combat.is_in_hitstun(),
            body_mode.is_some_and(|m| {
                m.body_mode == ambition_platformer2d_core::player_state::BodyMode::Crouching
            }),
            ground.is_some_and(|g| !g.on_ground),
        );
        if clock.pose == pose {
            clock.elapsed_s += dt;
        } else {
            clock.pose = pose.to_string();
            clock.elapsed_s = 0.0;
        }
        let pixels_to_world = clock.gait_cycles.has_travel().then(|| {
            crate::body_landmarks::drawn_world_per_pixel(posed, render_size, clock.gait_cycles.frame_height)
        }).flatten();
        let side = frame.map_or_else(
            || ambition_platformer2d_core::AccelerationFrame::new(ambition_platformer2d_core::DEFAULT_GRAVITY_DIR),
            |frame| frame.basis(),
        )
        .side;
        let gait = match (ground.is_some_and(|g| g.on_ground), kinematics, facts) {
            (true, Some(kinematics), Some(facts)) => {
                let speed = model
                    .and_then(|model| model.ground_speed(kinematics.vel))
                    .unwrap_or_else(|| kinematics.vel.dot(side).abs())
                    / kinematics.material.scale();
                let running = facts.running || (clock.gait_cycles.has_travel() && facts.initial_dashing);
                let gait = grounded_gait(speed, running, facts.skidding, STANDING_BELOW);
                clock.gait_cycles.hurried(gait, clock.gait, speed, pixels_to_world)
            }
            _ => Gait::Standing,
        };
        let events = movement.and_then(|output| output.events_at(tick.as_ref().map(|tick| tick.0)));
        let travel = events
            .filter(|events| events.chart_changes.is_empty() && events.blinks.is_empty() && events.reset.is_none())
            .zip(kinematics)
            .map_or(0.0, |(events, kin)| travel_forward(events.ground_travel, kin, side));
        clock.advance_gait(gait, travel, pixels_to_world, dt);
    }
}

#[cfg(test)]
mod tests;

impl ResolvedHurtboxes {
    /// Canonical damageable regions with pose facing applied once.
    /// Absence permits the body's collision material as a fallback.
    pub fn canonical_volumes(
        &self,
        facing: f32,
    ) -> Option<impl Iterator<Item = ambition_platformer2d_core::CombatVolume> + '_> {
        use ambition_platformer2d_core::{Aabb, CombatVolume, Vec2};
        if self.source == HurtboxSelection::Unauthored {
            return None;
        }
        let face = if facing < 0.0 { -1.0 } else { 1.0 };
        Some(
            self.volumes
                .iter()
                .filter(|volume| volume.defense.is_vulnerable())
                .map(move |volume| match volume.shape {
                    ambition_entity_catalog::VolumeShape::Rect { offset, half_extents } => CombatVolume::aabb(Aabb::new(
                        Vec2::new(offset.0 * face, offset.1),
                        Vec2::new(half_extents.0, half_extents.1),
                    )),
                    ambition_entity_catalog::VolumeShape::Circle { offset, radius } => {
                        CombatVolume::Circle {
                            center: Vec2::new(offset.0 * face, offset.1),
                            radius,
                        }
                    }
                }),
        )
    }
}
