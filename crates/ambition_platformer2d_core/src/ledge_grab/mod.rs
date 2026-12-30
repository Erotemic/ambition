//! Ledge grab probe, state, and movement-pipeline tick helpers.
//!
//! The probe answers: "is there a ledge corner I can snap onto, and
//! where is the hang / pull-up path?" The state machine is engine-owned so
//! ledge grab participates in the same movement tick as gravity, collision,
//! water, and wall state instead of running as a post-update sandbox mutator.

#![allow(unused_imports)]
use crate::Vec2;
use crate::geometry::{Aabb, AabbExt};
use crate::movement::{AxisSweptParams, InputState, MovementOp, MovementTuning};
use crate::world::{BlockKind, World};

/// Duration of the standard ledge pull-up transition.
pub const LEDGE_CLIMB_TIME: f32 = 0.24;

/// Duration of a Smash-Bros-style ledge ROLL: shorter than the climb
/// because the player commits horizontally and lands further inboard.
/// The whole window grants invulnerability via the existing dodge-roll
/// timer.
pub const LEDGE_ROLL_TIME: f32 = 0.30;

/// Duration of a getup-attack (Smash-style "ledge attack"). The
/// player lifts to the platform on the same curve as the climb while
/// combat plays the body's ledge attack move; the first part of the lift
/// is intangible ([`LEDGE_GETUP_ATTACK_INVULN`]). Tuned slightly longer
/// than a plain climb to give the swing time to read.
pub const LEDGE_GETUP_ATTACK_TIME: f32 = 0.30;

/// How much of a ledge getup ATTACK is intangible: the swing, not the tail.
///
/// The genre's answer rather than a preference. Every Smash title covers the
/// early part of a ledge attack and leaves its recovery exposed, and that
/// exposure is the mechanic — it is what makes contesting an edge a READ
/// instead of a coin flip, because the defender who guesses the attack has
/// something to punish.
///
/// ⛔ it was the WHOLE attack, and nobody chose that: the getup attack borrowed
/// the dodge roll's timer for its full duration, so an attack thrown from the
/// edge was untouchable through its own recovery — free, and the one ledge
/// option with no punish. That is a rule the engine fell into by which field
/// somebody reached for.
///
/// HALF, because a ledge attack swings early in the lift: the covered half is
/// the swing and the exposed half is the body still rising with nothing left
/// to hit you with. That is the same claim the moveset road spells as "cover
/// through the last Active window". The kernel arms this window when it takes
/// the press, before combat selects the move, so it cannot read the move's
/// windows; the fraction is how it says it.
pub const LEDGE_GETUP_ATTACK_INVULN: f32 = LEDGE_GETUP_ATTACK_TIME * 0.5;

/// How much further inboard the roll lands than the climb. The roll
/// target is `climb_target + into_axis * LEDGE_ROLL_OVERSHOOT`,
/// chosen so the roll covers ~1 player width past the platform edge
/// — enough that the player visibly tumbles past the lip, like the
/// "ledge roll" option in Smash Bros.
pub const LEDGE_ROLL_OVERSHOOT: f32 = 36.0;

/// Require a tiny hang beat before held horizontal input into the platform
/// auto-starts the climb.
pub const LEDGE_TOWARD_CLIMB_DELAY: f32 = 0.045;

/// Minimum hang time before any climb/roll input can fire. Tightened
/// from 0.16 to 0.06 (≈ one frame at 60Hz of debounce) for Smash-Bros
/// snap-and-act feel — the original 160 ms felt mushy because most of
/// the time the player is grabbing INTENTIONALLY and wants to act
/// immediately.
pub const LEDGE_MIN_CLIMB_DELAY: f32 = 0.06;

/// Intangibility window granted at the moment the player grabs a
/// ledge. Mirrors Smash's "ledge intangibility" so a grab can't be
/// punished by edge-guards on contact. Plumbed through
/// `AxisManeuverState::ledge_invuln_timer`, which is the ledge's own window and
/// engine's "invuln while rolling" gate; reusing it keeps the damage
/// pipeline single-source.
pub const LEDGE_GRAB_INVULN_TIME: f32 = 0.50;

/// How long a body must spend OFF a ledge to earn the full window.
///
/// The clock only punishes the stall. The grab count ([`LEDGE_GRABS_PER_AIRTIME`])
/// is the second half of the same rule: it resets on landing and on a hit, so it
/// does not punish a body that was knocked away and recovered.
///
/// the CURVE is rough and the numbers are placeholders. What is confirmed
/// about the genre is the shape — airtime buys the window — not the constants.
pub const LEDGE_INVULN_FULL_AIRTIME: f32 = 1.20;

/// The window a body earns however fast it re-caught the edge. Not zero: a grab
/// that granted nothing at all would make the ledge itself a punish, and the
/// re-grab cooldown ([`LEDGE_REGRAB_COOLDOWN`]) is what actually forbids the
/// instant stall.
pub const LEDGE_INVULN_MIN_TIME: f32 = 0.10;

/// THE TWO-FRAME LEDGE VULNERABILITY — how long after catching an edge a body
/// is still hittable, before its earned intangibility begins.
///
/// ⭐⭐ IT IS WHAT MAKES CONTESTING A LEDGE POSSIBLE. Without it the edge is an
/// unconditional safe point: reach it and you are untouchable, so an opponent
/// covering the ledge has nothing to hit and the recovery is decided entirely
/// off-stage. The genre's answer is a sliver of exposure at the catch, and a
/// two-frame read is exactly the kind of thing this ruleset is trying to have.
///
/// ⛔ IT DELAYS THE WINDOW, IT DOES NOT SPEND IT. The earned intangibility is
/// held at full value while this runs — a fighter who bought 0.5s of edge with
/// a long recovery still gets 0.5s, starting two frames later. Letting both
/// clocks run would quietly shorten every window by the vulnerability.
///
/// The legacy value of [`LedgeCatchProtection::exposure`].
pub const LEDGE_GRAB_VULNERABLE_TIME: f32 = 2.0 / 60.0;

/// What this grab's intangibility is worth, given how long the body has been
/// off a ledge. Linear between [`LEDGE_INVULN_MIN_TIME`] and
/// [`LEDGE_GRAB_INVULN_TIME`].
pub fn ledge_grab_invuln_earned(time_off_ledge: f32) -> f32 {
    let t = (time_off_ledge / LEDGE_INVULN_FULL_AIRTIME).clamp(0.0, 1.0);
    LEDGE_INVULN_MIN_TIME + (LEDGE_GRAB_INVULN_TIME - LEDGE_INVULN_MIN_TIME) * t
}

/// How many ledge grabs a body may make before it lands or is hit
/// (`AxisManeuverState::ledge_grabs`). The next grab is refused. Ultimate's
/// number (SmashWiki "Edge", 2026-10-08).
pub const LEDGE_GRABS_PER_AIRTIME: u8 = 6;

/// The fraction of the earned window ([`ledge_grab_invuln_earned`]) that a
/// grab gets, given the grabs this body made before it since it landed or was
/// hit. Ultimate: the first grab gets all of it, the first regrab 0.8, the
/// second 0.5, and the third and later none (SmashWiki "Edge" and "Ledge",
/// 2026-10-08).
pub fn ledge_regrab_invuln_scale(grabs_before: u8) -> f32 {
    match grabs_before {
        0 => 1.0,
        1 => 0.8,
        2 => 0.5,
        _ => 0.0,
    }
}

/// How long a body may hang before the ledge lets go of it. `0.0` disables the
/// limit entirely.
///
/// ⛔⛔ THE GENRE HAS ONE, and the belief that it does not is what kept this
/// unbuilt. D201's first research said Melee and Ultimate both allow an
/// indefinite hang; they do not — Smash 4 and Ultimate force the fighter off
/// after 6.5 s below 100% damage and 5 s at or above it. "No limit is the
/// genre's answer" was never a valid rationale.
///
/// ⭐ ONE DURATION, NOT TWO — and that is a decision rather than an oversight.
/// The percent split needs the victim's damage inside the movement kernel, which
/// is a crate boundary the kernel deliberately does not cross (the same boundary
/// that keeps damage-scaled getup speed out of it). Shipping the MECHANIC with a
/// single number is the SMASH-LIKE answer: where the games differ, ship the
/// knob. The value is Ultimate's lower bound, so a camper at any percent is
/// treated as the game treats its most punishable one.
///
/// The legacy value of [`LedgeRules::hang_limit`]: a ruleset authors its own
/// (the adventure has none, 2026-12-14).
pub const LEDGE_HANG_MAX_TIME: f32 = 5.0;

/// Cooldown blocking a fresh ledge grab right after the player
/// voluntarily released a ledge (drop / ledge-jump / ledge-release).
/// At typical gravity (~1500 px/s²) a player accelerating from rest
/// clears the chin-band in about 200 ms; pad to 250 ms so the same
/// lip can't re-snap on the very next fall sample, and also so the
/// player gets a clear "I'm dropping" beat before any auto-snap can
/// re-engage. Tune up for stickier feel, down for snappier recovery.
pub const LEDGE_REGRAB_COOLDOWN: f32 = 0.25;

/// How far a hang holds the body into the wall of its lip.
pub(crate) const LEDGE_HANG_OVERLAP: f32 = 1.0;

/// How far above the player's head a ledge top can be and still count
/// as reachable. This is intentionally more generous than the old
/// chin-band so a slightly low jump can still catch the lip.
pub const LEDGE_REACH_UP: f32 = 28.0;

/// How far below the player's head a ledge top can be and still count
/// as reachable. This covers fast descents and frame-to-frame motion
/// where the head has already dipped past the lip before the probe runs.
pub const LEDGE_REACH_DOWN: f32 = 30.0;

/// Horizontal magnet distance from the player's reaching side to the
/// ledge face. The old 4px tolerance only worked after exact wall
/// contact; 10px catches near-misses without pulling from across gaps.
pub const LEDGE_HORIZONTAL_REACH: f32 = 10.0;

/// A body's ledge reach, in its own units (SCALE-FEEL SR2).
///
/// The reach band, the roll's overshoot and the fall speed that arms the
/// auto-snap are the canonical body's: a body at half size reaches half as
/// far, rolls half as far past the lip and falls half as fast. The latch and
/// join tolerances match one geometric surface against another and do not
/// convert.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeReach {
    pub up: f32,
    pub down: f32,
    pub horizontal: f32,
    pub roll_overshoot: f32,
    pub fall_snap_speed: f32,
    /// The precise band inside it, and the steepest surface it catches.
    pub precise_up: f32,
    pub precise_down: f32,
    pub precise_out: f32,
    pub max_tilt_deg: f32,
}

impl LedgeReach {
    /// The reach of a body at its canonical scale.
    pub const CANONICAL: Self = Self {
        up: LEDGE_REACH_UP,
        down: LEDGE_REACH_DOWN,
        horizontal: LEDGE_HORIZONTAL_REACH,
        roll_overshoot: LEDGE_ROLL_OVERSHOOT,
        fall_snap_speed: runtime::FALL_SNAP_MIN_VY,
        precise_up: LEDGE_PRECISE_REACH_UP,
        precise_down: LEDGE_PRECISE_REACH_DOWN,
        precise_out: LEDGE_PRECISE_HORIZONTAL_REACH,
        max_tilt_deg: LEDGE_TILT_LIMIT_DEG,
    };

    /// The catch reach `rules` author, for a body of `material`: canonical
    /// units at the body's scale, applied once.
    pub fn of_rules(rules: LedgeRules, material: crate::frame::BodyMaterial) -> Self {
        let scale = material.scale();
        Self {
            up: rules.reach_up * scale,
            down: rules.reach_down * scale,
            horizontal: rules.reach_out * scale,
            roll_overshoot: rules.roll_overshoot * scale,
            fall_snap_speed: rules.fall_snap_speed * scale,
            precise_up: rules.precise_up * scale,
            precise_down: rules.precise_down * scale,
            precise_out: rules.precise_out * scale,
            max_tilt_deg: rules.max_tilt_deg,
        }
    }

    /// The reach of a body of `material`: the canonical reach at its scale.
    pub fn of(material: crate::frame::BodyMaterial) -> Self {
        Self::of_rules(LedgeRules::LEGACY, material)
    }
}

/// The steepest a ledge's standing surface may tilt from level (degrees)
/// for a body to grab its lip, and to keep hanging on it: the end of a
/// tilted one-way line is a ledge up to this tilt, and a body that hangs on
/// one that tilts past it falls off. A block's corner is level.
pub const LEDGE_TILT_LIMIT_DEG: f32 = 20.0;

/// Horizontal input threshold used only to request an airborne ledge
/// probe. Hanging/getup choices keep their stronger 0.4 dead-zone below
/// so climbing/dropping from a ledge does not become accidental.
pub const LEDGE_GRAB_INTENT_DEADZONE: f32 = 0.25;

/// How far down the stick must be held for the body to be descending on
/// purpose: no ledge catches it, by the directed reach or the falling snap.
/// The platform drop's own threshold (`DROP_THROUGH_DESCEND`), so the press
/// that drops a body through a one-way is the one that keeps it from catching
/// the lip beside it.
pub const LEDGE_DESCEND_SUPPRESS: f32 = 0.35;

/// The original, tighter vertical reach above the player's head. A grab
/// inside this old window is considered "precise" and keeps the
/// momentum-carry getup reward.
pub const LEDGE_PRECISE_REACH_UP: f32 = 12.0;

/// The original, tighter vertical reach below the player's head. The
/// outer forgiving band still catches the player, but does not earn the
/// boost unless the lip was also inside this precise band.
pub const LEDGE_PRECISE_REACH_DOWN: f32 = 18.0;

/// The original wall-face tolerance. Grabs within this horizontal band
/// are precise; the wider `LEDGE_HORIZONTAL_REACH` is only a safety net.
pub const LEDGE_PRECISE_HORIZONTAL_REACH: f32 = 4.0;

/// What surface, and where, does the probe accept a ledge grab?
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeContact {
    /// X-direction the wall pushes the player toward (+1 = wall on
    /// player's left, ‑1 = wall on player's right).
    pub wall_normal_x: f32,
    /// World position the player should snap to (their center while
    /// hanging on the ledge). The vertical pos is the top of the
    /// ledge; the horizontal pos hugs the wall edge.
    pub anchor: Vec2,
    /// Top-left of the platform the player would climb up onto. Used
    /// by the climb animation so the player can ease toward this
    /// point on Up + Jump.
    pub climb_target: Vec2,
}

impl LedgeContact {
    /// A point fixed to the ledge's corner, the same for every body that
    /// hangs on it whatever its size.
    ///
    /// The probe puts `anchor` at the corner plus `(half_side - 1, half_down - 4)`
    /// and `climb_target` at the corner minus `(half_side + 4, half_down + 1)`,
    /// both in the body's frame. Their midpoint is the corner plus
    /// `(-2.5, -2.5)` in that frame: the body's half size cancels. Two bodies
    /// on one corner in one frame have the same key; compare `wall_normal_x`
    /// too, because the two faces of a one-block-wide pillar share a lip.
    pub fn edge_key(&self) -> Vec2 {
        (self.anchor + self.climb_target) * 0.5
    }
}

/// Which getup the player chose when leaving the hang. The state
/// machine interpolates position differently for each variant, and
/// the sandbox HUD reads this to label the action ("Climb" / "Roll")
/// at the bottom of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgeGetupKind {
    /// Standard pull-up: short arc from anchor to `climb_target`.
    Climb,
    /// Smash-Bros style ledge roll: faster, covers more ground past
    /// the platform edge, and grants invulnerability for the whole
    /// duration via `AxisManeuverState::ledge_invuln_timer`.
    Roll,
    /// Smash-Bros style ledge getup attack: the player swings onto the
    /// platform, attacking on the way up. Movement follows the same
    /// curve as `Climb`, and the first part of the lift is intangible
    /// (`LEDGE_GETUP_ATTACK_INVULN`). The swing is combat's: the body's
    /// ledge attack move (`attack_ledge`), or its ordinary attack when it
    /// binds none.
    Attack,
    /// Over the lip in one motion from where the body is, with no hang
    /// ([`LedgeRules::vault_reach`]). It ends at the run speed when the stick
    /// is still held toward the platform.
    Vault,
}

/// Whether a grab was earned inside the original tight ledge probe or
/// recovered through the wider forgiveness band.
///
/// The catch itself is valid either way, but only [`LedgeGrabQuality::Precise`]
/// gets momentum-carry and fast-getup rewards. This keeps accessibility from
/// erasing the skill reward for clean, on-window grabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgeGrabQuality {
    /// The ledge face and top lip were both inside the original tight
    /// chin/face probe window.
    Precise,
    Forgiving,
}

impl LedgeGrabQuality {
    pub fn is_precise(self) -> bool {
        matches!(self, Self::Precise)
    }
}

/// Engine-owned ledge-grab state for the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeGrabState {
    pub contact: LedgeContact,
    /// Seconds since the cling-snap fired. Used for input affordances such as
    /// giving held-into-wall input a tiny beat before it auto-starts the climb.
    pub elapsed: f32,
    /// True once a getup (climb or roll) has been requested. While
    /// true, the movement tick interpolates the player along the
    /// chosen getup curve.
    pub climbing: bool,
    /// Which getup is in progress. Only meaningful while
    /// ``climbing``; ignored while hanging.
    pub getup_kind: LedgeGetupKind,
    /// Seconds spent in the pull-up / roll transition.
    pub climb_elapsed: f32,
    /// Side and down speeds in the frame of the catch.
    pub momentum_at_grab: Vec2,
    pub grab_quality: LedgeGrabQuality,
    /// Where the body is from the place it hangs. A hang eases it to zero
    /// ([`LedgeRules::settle_time`]); a getup starts from it.
    pub offset: Vec2,
    /// A getup pressed before the hang answers ([`LedgeRules::act_delay`]).
    pub queued: Option<LedgeGetupKind>,
}

impl LedgeGrabState {
    pub fn hanging(contact: LedgeContact) -> Self {
        Self {
            contact,
            elapsed: 0.0,
            climbing: false,
            getup_kind: LedgeGetupKind::Climb,
            climb_elapsed: 0.0,
            momentum_at_grab: Vec2::ZERO,
            // Directly constructed/test states model the old precise grab
            // unless the real latch path overwrites this from geometry.
            grab_quality: LedgeGrabQuality::Precise,
            offset: Vec2::ZERO,
            queued: None,
        }
    }

    /// Hanging state with an explicit grab-quality classification.
    pub fn hanging_with_quality(contact: LedgeContact, grab_quality: LedgeGrabQuality) -> Self {
        Self {
            grab_quality,
            ..Self::hanging(contact)
        }
    }

    /// Compatibility helper for call sites/tests that classify the grab as a
    /// boolean. Prefer [`LedgeGrabQuality`] in new code so the precision reward
    /// remains visible in type signatures.
    pub fn hanging_with_precision(contact: LedgeContact, precise_grab: bool) -> Self {
        Self::hanging_with_quality(
            contact,
            if precise_grab {
                LedgeGrabQuality::Precise
            } else {
                LedgeGrabQuality::Forgiving
            },
        )
    }

    /// Convenience constructor for tests: hanging-on-ledge state with
    /// a specific incoming-momentum vector, so boost-eligible getup
    /// paths can be exercised without spelling out every field.
    #[cfg(test)]
    pub fn hanging_with_momentum(contact: LedgeContact, momentum: Vec2) -> Self {
        Self {
            momentum_at_grab: momentum,
            ..Self::hanging(contact)
        }
    }

    fn vault_speed(self, tuning: &AxisSweptParams) -> f32 {
        let rules = tuning.abilities.ledge;
        let toward = (self.momentum_at_grab.x * into_platform_axis(self.contact)).max(0.0);
        tuning.locomotion.max_run_speed.max((toward * rules.vault_keep + rules.vault_boost).min(rules.vault_speed_cap))
    }

    /// Duration of the active getup at this state's `getup_kind`.
    pub fn getup_duration(self, tuning: &AxisSweptParams) -> f32 {
        let rules = tuning.abilities.ledge;
        match self.getup_kind {
            LedgeGetupKind::Climb => rules.climb_time * ledge_getup_duration_scale(self, tuning),
            LedgeGetupKind::Roll => rules.roll_time * ledge_getup_duration_scale(self, tuning),
            LedgeGetupKind::Attack => rules.attack_time * ledge_getup_duration_scale(self, tuning),
            LedgeGetupKind::Vault => {
                let speed = self.vault_speed(tuning);
                let ratio = if speed > 0.0 { tuning.locomotion.max_run_speed / speed } else { 1.0 };
                rules.vault_time * ratio.clamp(0.35, 1.0)
            }
        }
    }

    /// How far the getup in progress is, `0.0` to `1.0`; `0.0` in a hang.
    pub fn getup_progress(self, tuning: &AxisSweptParams) -> f32 {
        if !self.climbing {
            return 0.0;
        }
        (self.climb_elapsed / self.getup_duration(tuning).max(1.0e-6)).clamp(0.0, 1.0)
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn quadratic_bezier(start: Vec2, control: Vec2, end: Vec2, t: f32) -> Vec2 {
    let t = t.clamp(0.0, 1.0);
    let one_t = 1.0 - t;
    start * (one_t * one_t) + control * (2.0 * one_t * t) + end * (t * t)
}

fn into_platform_world_axis_in_frame(contact: LedgeContact, gravity_dir: Vec2) -> Vec2 {
    let frame = crate::AccelerationFrame::new(gravity_dir);
    frame.side * into_platform_axis(contact)
}

fn climb_control_point_in_frame(contact: LedgeContact, target: Vec2, gravity_dir: Vec2) -> Vec2 {
    // Smash-style curved climb: first move away from the feet along the ledge
    // wall, then arc inboard onto the platform. This must be authored in the
    // controlled body's acceleration frame: the inboard component is local side,
    // while the lift component is local up/away-from-feet. Do not infer the
    // inboard axis from the larger world-space delta; for a normal ledge the
    // vertical lift can be longer than the horizontal step, and for sideways
    // gravity either component may dominate.
    let into = into_platform_world_axis_in_frame(contact, gravity_dir);
    let delta = target - contact.anchor;
    let inboard = into * delta.dot(into);
    contact.anchor + (delta - inboard)
}

fn climb_position_in_frame(contact: LedgeContact, offset: Vec2, progress: f32, gravity_dir: Vec2) -> Vec2 {
    let t = smoothstep(progress);
    let control = climb_control_point_in_frame(contact, contact.climb_target, gravity_dir);
    quadratic_bezier(contact.anchor + offset, control, contact.climb_target, t)
}

/// The vault's curve: the climb's, with no ease. It starts straight up and
/// ends straight across, each at a constant speed for its way, so it takes the
/// body over from its own rise and gives it back to its own run.
fn vault_position_in_frame(contact: LedgeContact, offset: Vec2, progress: f32, gravity_dir: Vec2) -> Vec2 {
    let control = climb_control_point_in_frame(contact, contact.climb_target, gravity_dir);
    quadratic_bezier(contact.anchor + offset, control, contact.climb_target, progress)
}

#[cfg(test)]
fn climb_position(contact: LedgeContact, progress: f32) -> Vec2 {
    climb_position_in_frame(contact, Vec2::ZERO, progress, Vec2::new(0.0, 1.0))
}

/// Roll target: ``climb_target`` plus an extra ``LEDGE_ROLL_OVERSHOOT``
/// along the into-platform axis, so the player lands a body-width
/// past the lip rather than right at the edge.
fn roll_target_in_frame(contact: LedgeContact, gravity_dir: Vec2, overshoot: f32) -> Vec2 {
    contact.climb_target
        + into_platform_world_axis_in_frame(contact, gravity_dir) * overshoot
}

#[cfg(test)]
fn roll_target(contact: LedgeContact) -> Vec2 {
    roll_target_in_frame(contact, Vec2::new(0.0, 1.0), LEDGE_ROLL_OVERSHOOT)
}

fn roll_position_in_frame(contact: LedgeContact, offset: Vec2, progress: f32, gravity_dir: Vec2, overshoot: f32) -> Vec2 {
    // Roll should not read as a diagonal drift. Use the same
    // "rise onto the platform, then sweep inboard" arc as climb, but
    // keep the roll's fast-commit timing by mirroring the easing so
    // the horizontal commitment starts immediately and settles
    // smoothly into the landing.
    let t = 1.0 - smoothstep(1.0 - progress.clamp(0.0, 1.0));
    let target = roll_target_in_frame(contact, gravity_dir, overshoot);
    let control = climb_control_point_in_frame(contact, target, gravity_dir);
    quadratic_bezier(contact.anchor + offset, control, target, t)
}

#[cfg(test)]
fn roll_position(contact: LedgeContact, progress: f32) -> Vec2 {
    roll_position_in_frame(contact, Vec2::ZERO, progress, Vec2::new(0.0, 1.0), LEDGE_ROLL_OVERSHOOT)
}

fn getup_position(state: LedgeGrabState, progress: f32, gravity_dir: Vec2, reach: LedgeReach) -> Vec2 {
    match state.getup_kind {
        LedgeGetupKind::Climb => climb_position_in_frame(state.contact, state.offset, progress, gravity_dir),
        LedgeGetupKind::Vault => vault_position_in_frame(state.contact, state.offset, progress, gravity_dir),
        LedgeGetupKind::Roll => roll_position_in_frame(state.contact, state.offset, progress, gravity_dir, reach.roll_overshoot),
        // Attack uses the same arc as Climb — only the timing,
        // invuln, and triggered slash differ.
        LedgeGetupKind::Attack => climb_position_in_frame(state.contact, state.offset, progress, gravity_dir),
    }
}

fn getup_end_position(state: LedgeGrabState, gravity_dir: Vec2, reach: LedgeReach) -> Vec2 {
    match state.getup_kind {
        LedgeGetupKind::Climb | LedgeGetupKind::Vault => state.contact.climb_target,
        LedgeGetupKind::Roll => roll_target_in_frame(state.contact, gravity_dir, reach.roll_overshoot),
        LedgeGetupKind::Attack => state.contact.climb_target,
    }
}

pub fn into_platform_axis(contact: LedgeContact) -> f32 {
    -contact.wall_normal_x
}

pub fn away_from_platform_axis(contact: LedgeContact) -> f32 {
    contact.wall_normal_x
}

fn ledge_surface_kind(kind: BlockKind) -> bool {
    crate::collision_semantics::is_support_surface(kind)
}

fn ledge_clearance_blocker_kind(kind: BlockKind) -> bool {
    crate::collision_semantics::is_support_surface(kind)
}

/// Probe for a grabbable ledge while the player is wall-clinging.
///
/// Inputs:
/// - `player_pos` — center of the player AABB.
/// - `player_size` — full size of the player AABB.
/// - `wall_normal_x` — what `Player::wall_normal_x` reads (+/-1).
/// - `world` — the active collision world.
///
/// The probe scans for a standable ledge surface (`Solid`, `BlinkWall`, or
mod runtime;
pub use runtime::*;

#[cfg(test)]
mod feel_tests;
#[cfg(test)]
mod tests;

/// A ruleset's ledge rules: what a catch grants, what a repeat costs, and how
/// a body lets go (`docs/planning/engine/ledge-interaction.md` §4). Authored
/// per game on the movement tuning (`MovementTuning::ledge`) and per match on
/// [`crate::MatchBody::ledge`], so Adventure and Smash choose different rules
/// in data. Every field is a plain number the kernel reads; no rule is keyed
/// on a game's name.
///
/// [`Self::LEGACY`] is every rule as the module constants had it, and the
/// default: a body authored before this existed plays exactly as before.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LedgeRules {
    /// Catches a body may make before it lands or is hit; the next is
    /// refused. `None` is unlimited (not "none allowed").
    pub max_grabs: Option<u8>,
    /// Seconds a body may hang before the ledge lets go of it. `0.0` is no
    /// limit. A committed getup always finishes.
    pub hang_limit: f32,
    /// Seconds after letting go (a drop, a ledge jump, the hang limit) before
    /// any ledge catches the body again.
    pub release_cooldown: f32,
    /// What a catch grants against damage. `None` grants nothing: getup
    /// roll and attack protection, dodges and respawn are untouched.
    pub catch_protection: Option<LedgeCatchProtection>,
    /// The falling snap: a body falling faster than its reach's snap speed
    /// catches a lip in reach with no stick input. Off, only a body reaching
    /// toward the lip (or clinging to its wall) catches it.
    pub fall_snap: bool,
    /// Stick held down past this is a deliberate descent: no catch, by
    /// either path. `None`: holding down never refuses a catch (a committed
    /// platform drop still does).
    pub descend_suppress: Option<f32>,
    /// Letting go of a ledge locks out THAT lip until the body has left its
    /// reach or lands, so a voluntary release is not an involuntary
    /// recapture; any other lip may catch once [`Self::release_cooldown`]
    /// has run. Off: only the cooldown, for every lip alike.
    pub same_ledge_lockout: bool,
    /// Holding toward the platform climbs it (after
    /// [`LEDGE_TOWARD_CLIMB_DELAY`]). Off: only up or interact climbs.
    pub climb_on_toward: bool,
    /// A DIRECT MANTLE: a catch climbs at once with no input, unless the body
    /// chooses another way off (roll, jump, attack, release, or down/away to
    /// drop) first. The genre's hang becomes a step.
    pub mantle: bool,
    /// How much of its protection a getup roll or getup attack grants: `1.0`
    /// all of it, `0.0` none. Independent of the catch's protection.
    pub getup_protection: f32,
    /// The reach band a catch is found in, canonical units (a body's scale
    /// multiplies it once): how far ABOVE its head a lip may be, how far
    /// BELOW it, and how far OUT from its side. The precise band inside it
    /// (the momentum reward's) stays the engine's.
    pub reach_up: f32,
    pub reach_down: f32,
    pub reach_out: f32,
    /// How fast (canonical units/s, toward the feet) a body falls before the
    /// falling snap catches for it with no input.
    pub fall_snap_speed: f32,
    /// How far sideways the stick must lean to reach for a ledge in the air.
    pub grab_intent_deadzone: f32,
    /// A catch refills the body's aerial resources (air jumps, dash, air
    /// dodge, recovery). Off: the catch still ends a spent recovery's
    /// helplessness, and refills nothing.
    pub refresh_on_catch: bool,
    /// A catch waits while the body's own motion still brings its hands to
    /// the lip, and a jump that will clear the lip is never caught. Off: a lip
    /// anywhere in reach catches at once, however far the body then moves.
    pub wait_for_hands: bool,
    /// THE VAULT: a body that reaches toward a lip, with its feet at most
    /// this far below it (canonical units), goes over the lip in one motion,
    /// with no hang, and leaves it at least at run speed. Holding toward the
    /// platform in a hang vaults too. `0.0`: no vault.
    pub vault_reach: f32,
    /// A body that falls faster than this (canonical units/s) is caught by
    /// its hands, and does not vault from the fall.
    pub vault_max_fall: f32,
    /// Seconds of a vault. Its last speed is about twice the way across the
    /// lip divided by this, so choose it to meet the run speed.
    pub vault_time: f32,
    /// Fraction of the incoming speed toward the lip to keep.
    pub vault_keep: f32,
    /// Extra speed toward the platform in units per second.
    pub vault_boost: f32,
    /// Maximum speed carried through a vault in units per second.
    pub vault_speed_cap: f32,
    /// Seconds in which a caught body eases to where it hangs. `0.0`: it is
    /// there on the tick of the catch.
    pub settle_time: f32,
    /// Seconds of hang before a press (jump, attack, shield, interact, up) is
    /// answered. A jump, attack or shield pressed earlier is kept.
    pub act_delay: f32,
    /// Seconds of hang before a stick held toward the platform climbs it.
    pub toward_delay: f32,
    /// How far the stick must lean to climb, drop or let go of a hang.
    pub getup_deadzone: f32,
    /// Seconds of each getup, before a carried momentum shortens it
    /// ([`crate::movement::LedgeMomentumTuning::getup_speedup_gain`]).
    pub climb_time: f32,
    pub roll_time: f32,
    pub attack_time: f32,
    /// Seconds of protection of a getup roll and a getup attack, before
    /// [`Self::getup_protection`] scales them.
    pub roll_protected: f32,
    pub attack_protected: f32,
    /// How much further in than a climb a roll lands (canonical units).
    pub roll_overshoot: f32,
    /// The sideways speed of a ledge jump over the platform, as a fraction of
    /// the jump speed.
    pub jump_into: f32,
    /// The precise band inside the reach (canonical units): a catch in it
    /// earns the momentum rewards.
    pub precise_up: f32,
    pub precise_down: f32,
    pub precise_out: f32,
    /// Seconds before a body that was knocked off a ledge can catch one.
    pub knock_off_cooldown: f32,
    /// The steepest tilt from level (degrees) of a surface that has a ledge.
    pub max_tilt_deg: f32,
}

/// A catch's protection, earned by time off a ledge and worn down by
/// regrabs before the body lands or is hit (the genre's shape; the numbers
/// are a starting point, not a claim of parity).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LedgeCatchProtection {
    /// The window a catch earns however fast the body re-caught.
    pub min: f32,
    /// The window a catch earns after [`Self::full_after`] off a ledge.
    pub max: f32,
    /// Seconds off a ledge that earn [`Self::max`].
    pub full_after: f32,
    /// How much of the earned window the 2nd, 3rd and 4th-and-later catch
    /// get (the first gets all of it).
    pub second: f32,
    pub third: f32,
    pub later: f32,
    /// Seconds of exposure at the catch before the window starts; the window
    /// is held, not spent, meanwhile. What makes contesting a ledge possible.
    pub exposure: f32,
}

impl LedgeCatchProtection {
    pub const LEGACY: Self = Self {
        min: LEDGE_INVULN_MIN_TIME,
        max: LEDGE_GRAB_INVULN_TIME,
        full_after: LEDGE_INVULN_FULL_AIRTIME,
        second: 0.8,
        third: 0.5,
        later: 0.0,
        exposure: LEDGE_GRAB_VULNERABLE_TIME,
    };

    /// The window this catch earns: by time off a ledge, then by the catches
    /// made before it since the body landed or was hit.
    pub fn earned(&self, time_off_ledge: f32, grabs_before: u8) -> f32 {
        let t = if self.full_after > 0.0 { (time_off_ledge / self.full_after).clamp(0.0, 1.0) } else { 1.0 };
        let scale = match grabs_before {
            0 => 1.0,
            1 => self.second,
            2 => self.third,
            _ => self.later,
        };
        (self.min + (self.max - self.min) * t) * scale
    }
}

impl Default for LedgeCatchProtection {
    fn default() -> Self {
        Self::LEGACY
    }
}

impl LedgeRules {
    /// The rules as the module constants had them.
    pub const LEGACY: Self = Self {
        max_grabs: Some(LEDGE_GRABS_PER_AIRTIME),
        hang_limit: LEDGE_HANG_MAX_TIME,
        release_cooldown: LEDGE_REGRAB_COOLDOWN,
        catch_protection: Some(LedgeCatchProtection::LEGACY),
        fall_snap: true,
        descend_suppress: Some(LEDGE_DESCEND_SUPPRESS),
        same_ledge_lockout: false,
        climb_on_toward: true,
        mantle: false,
        getup_protection: 1.0,
        reach_up: LEDGE_REACH_UP,
        reach_down: LEDGE_REACH_DOWN,
        reach_out: LEDGE_HORIZONTAL_REACH,
        fall_snap_speed: runtime::FALL_SNAP_MIN_VY,
        grab_intent_deadzone: LEDGE_GRAB_INTENT_DEADZONE,
        refresh_on_catch: true,
        wait_for_hands: false,
        vault_reach: 0.0,
        vault_max_fall: 0.0,
        vault_time: LEDGE_CLIMB_TIME,
        vault_keep: 0.85,
        vault_boost: 0.0,
        vault_speed_cap: 420.0,
        settle_time: 0.0,
        act_delay: LEDGE_MIN_CLIMB_DELAY,
        toward_delay: LEDGE_MIN_CLIMB_DELAY,
        getup_deadzone: 0.4,
        climb_time: LEDGE_CLIMB_TIME,
        roll_time: LEDGE_ROLL_TIME,
        attack_time: LEDGE_GETUP_ATTACK_TIME,
        roll_protected: LEDGE_ROLL_TIME + 0.10,
        attack_protected: LEDGE_GETUP_ATTACK_INVULN,
        roll_overshoot: LEDGE_ROLL_OVERSHOOT,
        jump_into: 0.35,
        precise_up: LEDGE_PRECISE_REACH_UP,
        precise_down: LEDGE_PRECISE_REACH_DOWN,
        precise_out: LEDGE_PRECISE_HORIZONTAL_REACH,
        knock_off_cooldown: crate::body_clusters::LEDGE_KNOCK_OFF_COOLDOWN,
        max_tilt_deg: LEDGE_TILT_LIMIT_DEG,
    };

    /// A platform fighter's match: the legacy rules, which are the genre's.
    pub const PLATFORM_FIGHTER: Self = Self::LEGACY;

    /// The catch count refuses another catch.
    pub fn grabs_exhausted(&self, grabs: u8) -> bool {
        self.max_grabs.is_some_and(|max| grabs >= max)
    }
}

impl Default for LedgeRules {
    fn default() -> Self {
        Self::LEGACY
    }
}

/// What the move a body is playing does to its ledge catches this tick (a
/// move's `ledge_catch` gate, carried on [`crate::movement::InputState`]).
/// Overrides the ruleset only while the move plays; never the
/// deliberate-descent veto, the catch budget or a release lockout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LedgeCatchGate {
    /// The ruleset's catches.
    #[default]
    Rules,
    /// No catch while the move plays.
    Refuse,
    /// A lip in reach catches without input, at any speed.
    Snap,
}
