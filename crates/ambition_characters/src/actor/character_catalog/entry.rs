//! Catalog entry + preset shapes. Serde-authored mirrors of the
//! `Brain` / `ActionSet` configs in `crate::brain`. Kept separate from
//! the runtime types so:
//!
//! 1. Brain cfgs can keep non-serde fields (per-actor `state`,
//!    `Vec<f32>` history buffers) without leaking serde into the
//!    tick path.
//! 2. RON authoring follows a stable, documented shape that doesn't
//!    move when an unrelated runtime detail changes.

use ambition_platformer2d_core as ae;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Legacy gallery placement size. A character with no authored body scale
/// uses the placement box to size its sprite. The Hall packs the published
/// sprite dimensions instead of allocating a fixed bay for each tier.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum CharacterTier {
    #[default]
    MainHall,
    Basement,
    Giant,
}

/// Body kind. It supplies a default standing height for standard bodies.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum CharacterBodyKind {
    #[default]
    Standard,
    Wide,
    Floating,
    Crawler,
}

impl CharacterBodyKind {
    /// The height a character of this kind stands, in world px, when its row
    /// does not say.
    ///
    /// only `Standard` answers, and that narrowness is the design. The complaint was about
    /// HUMANOIDS being mutually out of scale; a crawler, a floating drone and a wide body have
    /// no shared height to be consistent about, and inventing one for them would be changing
    /// sizes to satisfy a pattern rather than a report.
    ///
    /// 48.0 is not invented: it is the protagonist. `player_robot_v3`
    /// resolves to a 30x48 body through the sprite-authored seam, so a Standard
    /// character that states no height stands as tall as the character the
    /// player looks at most. A reference the game already contains beats a
    /// plausible number.
    ///
    /// It is the height of a row that does not say, not the height of a
    /// person. In Ambition the robot is a short character (Jon, 2026-10-12): a
    /// person's row states its own `standing_height`, taller than this (the
    /// scale is in the header of Ambition's `character_catalog.ron`, in centimetres).
    pub fn default_standing_height(self) -> Option<f32> {
        match self {
            Self::Standard => Some(48.0),
            Self::Wide | Self::Floating | Self::Crawler => None,
        }
    }
}

/// Optional composition layer for multi-part sprites (bosses, etc.).
/// Dormant scaffolding — the renderer still emits a composed sheet
/// today, so the runtime ignores this field. Reserved for future
/// layered-render work without breaking the catalog schema.
#[allow(
    dead_code,
    reason = "Reserved for future layered-rendering of multi-part sprites; ships as schema-stable scaffolding so adding composition to a catalog entry is forwards-compatible."
)]
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CompositionLayer {
    pub id: String,
    pub layer: i32,
    pub anchor_px: (f32, f32),
}

/// Per-character sprite gameplay tuning, authored in the catalog row.
///
/// The generated `*_spritesheet.ron` manifest carries everything the
/// sprite RENDERER knows (frame grid, rows, feet anchor); these are
/// the gameplay-side knobs it can't infer. Rows without this field
/// use middle-of-the-road defaults (`collision_scale: 1.5`,
/// `frame_sample_inset: 1`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct SpriteTuningSpec {
    /// render_size = aabb_size * collision_scale (the sprite is drawn
    /// larger than the collision box so silhouettes read correctly).
    pub collision_scale: f32,
    /// Pixels trimmed from each frame edge when sampling, to drop
    /// generator border bleed.
    pub frame_sample_inset: u32,
    /// Override for the manifest's `feet_anchor_norm.y` when the
    /// generated anchor doesn't sit actors on the floor correctly.
    #[serde(default)]
    pub feet_anchor_y: Option<f32>,
}

/// Surface-momentum motion feel, authored on the catalog row (Q21). The
/// gameplay-side mirror of the serde-free kernel struct
/// [`ae::MomentumParams`](ambition_platformer2d_core::MomentumParams):
/// the kernel stays serde-free (its doc's contract), so this Deserialize twin
/// lives here and hydrates via [`to_kernel`](MomentumParamsSpec::to_kernel).
///
/// Every field carries a `#[serde(default = ...)]` matching the kernel's
/// `Default` value-for-value, so authored RON omits whatever it doesn't tune —
/// `momentum: Some(())` alone yields the kernel defaults. A character row that
/// carries this field opts its body into `MotionModel::SurfaceMomentum` (the
/// surface-follower solver); a row without it stays on the axis-swept path.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct MomentumParamsSpec {
    #[serde(default = "md_ground_accel")]
    pub ground_accel: f32,
    #[serde(default = "md_brake")]
    pub brake: f32,
    #[serde(default = "md_friction")]
    pub friction: f32,
    #[serde(default = "md_slope_factor")]
    pub slope_factor: f32,
    #[serde(default = "md_top_speed")]
    pub top_speed: f32,
    #[serde(default = "md_air_accel")]
    pub air_accel: f32,
    #[serde(default = "md_jump_speed")]
    pub jump_speed: f32,
    #[serde(default = "md_stick_factor")]
    pub stick_factor: f32,
    #[serde(default = "md_min_stick_speed")]
    pub min_stick_speed: f32,
}

// Per-field defaults, read straight off the kernel `Default` so the two never
// drift (the kernel is the single source of truth for the feel baseline).
fn md_ground_accel() -> f32 {
    ae::MomentumParams::default().ground_accel
}
fn md_brake() -> f32 {
    ae::MomentumParams::default().brake
}
fn md_friction() -> f32 {
    ae::MomentumParams::default().friction
}
fn md_slope_factor() -> f32 {
    ae::MomentumParams::default().slope_factor
}
fn md_top_speed() -> f32 {
    ae::MomentumParams::default().top_speed
}
fn md_air_accel() -> f32 {
    ae::MomentumParams::default().air_accel
}
fn md_jump_speed() -> f32 {
    ae::MomentumParams::default().jump_speed
}
fn md_stick_factor() -> f32 {
    ae::MomentumParams::default().stick_factor
}
fn md_min_stick_speed() -> f32 {
    ae::MomentumParams::default().min_stick_speed
}

impl Default for MomentumParamsSpec {
    fn default() -> Self {
        // Mirrors `ae::MomentumParams::default()` field-for-field.
        Self {
            ground_accel: md_ground_accel(),
            brake: md_brake(),
            friction: md_friction(),
            slope_factor: md_slope_factor(),
            top_speed: md_top_speed(),
            air_accel: md_air_accel(),
            jump_speed: md_jump_speed(),
            stick_factor: md_stick_factor(),
            min_stick_speed: md_min_stick_speed(),
        }
    }
}

impl MomentumParamsSpec {
    /// Hydrate into the serde-free kernel struct the surface solver consumes.
    pub fn to_kernel(&self) -> ae::MomentumParams {
        ae::MomentumParams {
            ground_accel: self.ground_accel,
            brake: self.brake,
            friction: self.friction,
            slope_factor: self.slope_factor,
            top_speed: self.top_speed,
            air_accel: self.air_accel,
            jump_speed: self.jump_speed,
            stick_factor: self.stick_factor,
            min_stick_speed: self.min_stick_speed,
        }
    }
}

/// Per-character AXIS-swept movement feel, authored on the catalog row — the
/// tuning twin of [`MomentumParamsSpec`] for the axis path (and the third
/// per-body override sibling, alongside [`momentum`](CharacterCatalogEntry::momentum)
/// and [`abilities`](CharacterCatalogEntry::abilities)).
///
/// A row that carries this field spawns its PLAYABLE body with an
/// [`AuthoredMovementTuning`](ambition_platformer2d_core::AuthoredMovementTuning)
/// component, so the body's live axis parameters are refreshed from THIS instead
/// of the global F3 dev tuning — a demo protagonist with a distinct jump keeps
/// its feel instead of tracking the shared inspector sliders. A row without it
/// (the default) leaves the body on the shared editable tuning, so every
/// existing character — and the F3 dev workflow — is untouched.
///
/// Character-owned projection of the reusable axis-swept movement laws.
///
/// The common case remains sparse: omitted fields retain the shared default, so
/// `axis_tuning: Some(())` is the default feel with an authored marker (the body
/// still escapes the session F3 slider). Characters whose identity depends on
/// locomotion may select a horizontal law, a jump law, and the small set of
/// scalar limits those laws consume without forking the collision kernel.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct AxisTuningSpec {
    /// Horizontal controller selected by this character. The default preserves
    /// Ambition's responsive controller; momentum-oriented characters opt into
    /// the reusable acceleration/brake/coast law explicitly.
    #[serde(default)]
    pub horizontal_law: ae::AxisHorizontalLaw,
    /// Jump-arc controller selected by this character. The default preserves
    /// Ambition's historical velocity-cut jump.
    #[serde(default)]
    pub jump_law: ae::AxisJumpLaw,
    /// Authored gravity response magnitude (px/s²). The environment still owns
    /// direction and zones; this is only the character's response strength.
    #[serde(default = "at_gravity")]
    pub gravity: f32,
    /// Mid-air jump count. Needs the `AirJump` grant to have any effect (the
    /// grant lights the *capability*; this is the *count*). The shared default
    /// is 1 (a double jump); `2` makes `AirJump` a triple jump.
    #[serde(default = "at_air_jumps")]
    pub air_jumps: u8,
    /// Ground-jump launch speed (px/s). Apex height is `v²/(2·gravity)`, so this
    /// is the *height* knob: scaling it by `√k` makes the jump `k` times as high
    /// against the shared gravity, and the airtime grows by `√k` with it. A
    /// character whose jump ARC is its identity (a floaty, ceiling-scraping
    /// platformer hop) authors it here rather than moving the shared default,
    /// which every other body — and the F3 dev slider — rides.
    #[serde(default = "at_jump_speed")]
    pub jump_speed: f32,
    /// Top ground speed (px/s) — the character's GAIT, the horizontal sibling of
    /// [`Self::jump_speed`]'s arc. A body whose identity is how fast it moves (a
    /// deliberate plodder, a sprinter) authors it here rather than moving the
    /// shared default every other body and the F3 dev slider ride.
    #[serde(default = "at_max_run_speed")]
    pub max_run_speed: f32,
    /// Ground acceleration (px/s²) toward the target speed. This is the knob that
    /// decides whether a character SNAPS to speed or has to build it — and, on the
    /// same approach, how far it slides when reversing. Low values read as weight.
    #[serde(default = "at_run_accel")]
    pub run_accel: f32,
    /// Airborne forward acceleration along the body-local side axis.
    #[serde(default = "at_air_accel")]
    pub air_accel: f32,
    /// Gravity-relative terminal fall speed.
    #[serde(default = "at_max_fall_speed")]
    pub max_fall_speed: f32,
    /// Grounded jump forgiveness after leaving support.
    #[serde(default = "at_coyote_time")]
    pub coyote_time: f32,
    /// Pre-landing jump input buffer.
    #[serde(default = "at_jump_buffer")]
    pub jump_buffer: f32,
    /// Grounded startup owed before a jump leaves the floor ("jump-squat").
    /// `0.0` — the default — is the classic instant leap.
    #[serde(default)]
    pub jump_squat_time: f32,
    /// Top horizontal AIR speed. `0.0` — the default — inherits
    /// [`Self::max_run_speed`], which is what every body did before air speed
    /// was authorable at all.
    #[serde(default)]
    pub max_air_speed: f32,
    /// Free-flight acceleration toward the commanded 2D velocity.
    #[serde(default = "at_flight_accel")]
    pub flight_accel: f32,
    /// Free-flight braking/idle drag.
    #[serde(default = "at_flight_drag")]
    pub flight_drag: f32,
    /// Magnitude cap for free-flight coordinate velocity.
    #[serde(default = "at_flight_terminal_speed")]
    pub flight_terminal_speed: f32,
    /// Whether the flight limb takes stick × terminal speed immediately.
    ///
    /// ⚠ DORMANT AS AN AUTHORING KNOB, measured 2026-09-05, and recorded here
    /// rather than removed because that is a design call rather than a defect.
    /// The READ is live (`movement/integration.rs`), so this is not a dead
    /// field — but **no authored character sets it**, and the only production
    /// site that wants the behaviour sets it as a Rust literal two layers below
    /// the author: the boss spawn in `ambition_platformer2d_actor_spawn`'s
    /// `actor_spawn` module, whose `BossPattern` brain commands an exact
    /// per-tick velocity and needs the limb to take it unsmoothed. ⚠ That
    /// pointer said `actor_monolith`'s `spawn_actors` until 2026-09-19; the F1
    /// cut moved the spawn primitives out of the monolith into their own crate,
    /// so it named neither the right module nor the right crate.
    ///
    /// ⇒ THE OPEN QUESTION, filed rather than answered: should an authoring
    /// surface exist for a property only the engine's own spawn path asks for?
    /// Keeping it costs nothing and an author may want it; removing it would
    /// make the boss's requirement explicit at the one site that has it. ⛔ What
    /// should NOT happen is somebody discovering the gap a third time and
    /// assuming it is an oversight.
    #[serde(default)]
    pub flight_direct_velocity: bool,
    /// Optional invariant speed for proper-velocity flight.
    #[serde(default)]
    pub flight_invariant_speed: Option<f32>,
}

fn at_gravity() -> f32 {
    ae::DEFAULT_TUNING.gravity
}

fn at_max_run_speed() -> f32 {
    ae::DEFAULT_TUNING.max_run_speed
}

fn at_run_accel() -> f32 {
    ae::DEFAULT_TUNING.run_accel
}

fn at_air_accel() -> f32 {
    ae::DEFAULT_TUNING.air_accel
}

fn at_max_fall_speed() -> f32 {
    ae::DEFAULT_TUNING.max_fall_speed
}

fn at_coyote_time() -> f32 {
    ae::DEFAULT_TUNING.coyote_time
}

fn at_jump_buffer() -> f32 {
    ae::DEFAULT_TUNING.jump_buffer
}

fn at_flight_accel() -> f32 {
    ae::DEFAULT_TUNING.flight_accel
}

fn at_flight_drag() -> f32 {
    ae::DEFAULT_TUNING.flight_drag
}

fn at_flight_terminal_speed() -> f32 {
    ae::DEFAULT_TUNING.flight_terminal_speed
}

fn at_air_jumps() -> u8 {
    ae::DEFAULT_TUNING.air_jumps
}

fn at_jump_speed() -> f32 {
    ae::DEFAULT_TUNING.jump_speed
}

impl Default for AxisTuningSpec {
    fn default() -> Self {
        Self {
            horizontal_law: ae::AxisHorizontalLaw::default(),
            jump_law: ae::AxisJumpLaw::default(),
            gravity: at_gravity(),
            air_jumps: at_air_jumps(),
            jump_speed: at_jump_speed(),
            max_run_speed: at_max_run_speed(),
            run_accel: at_run_accel(),
            air_accel: at_air_accel(),
            max_fall_speed: at_max_fall_speed(),
            coyote_time: at_coyote_time(),
            jump_buffer: at_jump_buffer(),
            jump_squat_time: 0.0,
            max_air_speed: 0.0,
            flight_accel: at_flight_accel(),
            flight_drag: at_flight_drag(),
            flight_terminal_speed: at_flight_terminal_speed(),
            flight_direct_velocity: false,
            flight_invariant_speed: None,
        }
    }
}

impl AxisTuningSpec {
    /// Overlay the authored knobs onto the shared default tuning, producing the
    /// full [`MovementTuning`](ambition_platformer2d_core::MovementTuning) the axis
    /// policy projects its `AxisSweptParams` from. Only the fields this spec
    /// carries diverge from [`DEFAULT_TUNING`](ambition_platformer2d_core::DEFAULT_TUNING).
    pub fn to_kernel(&self) -> ae::MovementTuning {
        ae::MovementTuning {
            horizontal_law: self.horizontal_law,
            jump_law: self.jump_law,
            gravity: self.gravity,
            air_jumps: self.air_jumps,
            jump_speed: self.jump_speed,
            max_run_speed: self.max_run_speed,
            run_accel: self.run_accel,
            air_accel: self.air_accel,
            max_fall_speed: self.max_fall_speed,
            coyote_time: self.coyote_time,
            jump_buffer: self.jump_buffer,
            jump_squat_time: self.jump_squat_time,
            max_air_speed: self.max_air_speed,
            flight_accel: self.flight_accel,
            flight_drag: self.flight_drag,
            flight_terminal_speed: self.flight_terminal_speed,
            flight_direct_velocity: self.flight_direct_velocity,
            flight_invariant_speed: self.flight_invariant_speed,
            ..ae::DEFAULT_TUNING
        }
    }
}

/// The composable grant vocabulary a catalog row lists to define its kit.
///
/// A character is not one blessed preset; it is the composition of the grant
/// bundles it carries. The kernel owns the algebra ([`ae::AbilitySet::compose`]);
/// this is the same [`ae::AbilityGrant`] enum, re-exported so a RON row reads
/// `abilities: Some([RunJump])` — a list that unions, not a single word that
/// picks. Adding a verb to a character is appending a grant, never forking a
/// preset roster.
///
/// A row that carries this field spawns its PLAYABLE body with the union of its
/// grants as the body's [`AbilityBase`](ambition_platformer2d_core::AbilityBase),
/// which the session mask (the F3 dev editable) then gates — the per-character
/// analogue of [`momentum`](CharacterCatalogEntry::momentum). A row without it
/// (the default) keeps the shared sandbox set, so every existing character is
/// untouched. This is how a restricted-kit demo character (classic run + jump,
/// no blink/dash/wall/fly) is authored without forcing the whole multi-game host
/// into that reduced kit.
pub use ambition_platformer2d_core::AbilityGrant;

/// What water does to a character whose file states it.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum InWater {
    /// The character has no swim ability, and water kills its actor body.
    Drowns,
}

/// An occasion on which a character may speak a one-line speech bubble.
/// Each variant maps to a named pool on [`CharacterBarks`]; the firing
/// system for that occasion picks (and rotates through) lines from the
/// matching pool. Heterogeneous by design — some are events (struck,
/// provoked), some are ambient states (idling, on display) — but the data
/// model is uniform so all of a character's voice lives in one place.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum BarkSituation {
    /// Struck in combat — a peaceful NPC's retaliation warning, or an
    /// enemy/boss yelping under a hit. Event-driven; rotates with strikes.
    OnHit,
    /// The moment a peaceful NPC crosses its hostility threshold and turns
    /// to fight. Event-driven; fires once.
    Provoked,
    /// Ambient muttering while idling — a peaceful NPC standing around, or a
    /// boss between strikes. Timer-driven; rotates.
    Idle,
    /// On display in the Hall of Characters: the character's fun, often
    /// self-aware gallery line. Timer-driven; rotates.
    Hall,
    /// A conversation with this character was left rather than finished —
    /// the other party walked, fell, or was carried out of talking range.
    ///
    /// deliberately NOT "the conversation was interrupted". A conversation
    /// broken by a HIT already barks: `npc_hit_bark_line` fires on every strike
    /// and falls back to a generic line when a character authored none, so a
    /// second bubble for one event would be worse than none. Walking away is
    /// the occasion nothing in the game currently answers.
    ///
    /// Event-driven; rotates. Empty pool means silence, exactly like `Idle` and
    /// `Hall` — a character says nothing about being left until somebody writes
    /// it a line, and that line is the character's voice to author.
    ConversationCut,
    /// A short reply to an Interact press. Does not start a conversation.
    /// Only an authored pool enables this response.
    OnInteract,
}

/// Per-character speech-bubble pools, one list per [`BarkSituation`]. All
/// pools default empty — an empty pool means "no authored line for that
/// occasion", and the firing system falls back (generic mob lines for
/// `OnHit` / `Provoked`, silence for `Idle` / `Hall`).
///
/// Authored in the catalog row so a character's voice lives with its
/// identity: every system that spawns the character — a room placement, the
/// peaceful→hostile flip, the Hall gallery — draws from the same lines.
///
/// Unknown fields are refused: a row's `hall_dialogue_id` written inside its
/// `barks` was dropped without a word in 97 rows.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CharacterBarks {
    /// The default for a line with no mood of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<ambition_entity_catalog::BarkMood>,
    /// Lines when struck in combat. Rotates with strike count.
    #[serde(default)]
    pub on_hit: Vec<String>,
    /// Line(s) when a peaceful NPC turns hostile. Usually one.
    #[serde(default)]
    pub provoked: Vec<String>,
    /// Ambient idle muttering.
    #[serde(default)]
    pub idle: Vec<String>,
    /// Hall-of-Characters gallery lines (fun / self-aware).
    #[serde(default)]
    pub hall: Vec<String>,
    /// Lines when somebody walks out of a conversation with this character.
    /// See [`BarkSituation::ConversationCut`] for why a HIT is not this.
    #[serde(default)]
    pub conversation_cut: Vec<String>,
    /// Short nonblocking replies to Interact, if no dialogue node is specified.
    #[serde(default)]
    pub on_interact: Vec<String>,
    /// Lines for occasions that a game or a minigame names, such as
    /// `poker.all_in`: its table talk lives with the character's voice. An
    /// occasion with no lines is silent; it does not fall back to the
    /// character's general lines, which were written for other occasions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub occasions: BTreeMap<String, Vec<String>>,
}

impl CharacterBarks {
    /// The line pool for `situation` (possibly empty).
    pub fn pool(&self, situation: BarkSituation) -> &[String] {
        match situation {
            BarkSituation::OnHit => &self.on_hit,
            BarkSituation::Provoked => &self.provoked,
            BarkSituation::Idle => &self.idle,
            BarkSituation::Hall => &self.hall,
            BarkSituation::ConversationCut => &self.conversation_cut,
            BarkSituation::OnInteract => &self.on_interact,
        }
    }

    /// Pick a line for `situation`, rotating by `rotation` so repeated barks
    /// cycle the pool. `None` when the pool is empty.
    ///
    /// This is the situation-pool primitive, NOT the thing that answers "what
    /// does this character say" — it cannot see the row's `fallback_dialogue`.
    /// Call [`CharacterCatalogEntry::bark`] (or `CharacterCatalog::bark_line`)
    /// instead, or a character whose voice lives entirely in its fallback pool
    /// goes silent here.
    pub fn pick(&self, situation: BarkSituation, rotation: u32) -> Option<&str> {
        let pool = self.pool(situation);
        if pool.is_empty() {
            return None;
        }
        Some(pool[(rotation as usize) % pool.len()].as_str())
    }

    /// A line for the named occasion, rotating by `rotation`. `None` when the
    /// character has no lines for it.
    pub fn occasion(&self, occasion: &str, rotation: u32) -> Option<&str> {
        let pool = self.occasions.get(occasion).filter(|pool| !pool.is_empty())?;
        Some(pool[(rotation as usize) % pool.len()].as_str())
    }
}

/// The sounds a character's attacks and beats make (`sfx_registry` ids), so a
/// telegraph is heard as well as seen (Jon, 2026-10-30: enemies that "notice,
/// space, telegraph, attack" as Hollow Knight's do). Every cue defaults to
/// `None`: the engine's own sound, or none.
///
/// - `notice`: the beat it stops on when it first sees a foe.
/// - `tell`: its telegraph: the start of each strike's windup, or the windup
///   its brain times (a volley's, the hang before a dive).
/// - `swing`: each strike, as it comes out (in place of the engine's whoosh).
/// - `hit`: a strike landing (in place of the victim's own hurt sound).
///
/// The move sounds are folded onto its moves when its kit is prepared
/// (`moveset_prefabs::voice_moveset`): a move that authors its own sound at a
/// beat keeps it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct CharacterCues {
    #[serde(default)]
    pub notice: Option<String>,
    #[serde(default)]
    pub tell: Option<String>,
    #[serde(default)]
    pub swing: Option<String>,
    #[serde(default)]
    pub hit: Option<String>,
}

/// Optional independently published portrait product for dialogue and other
/// close-up presentation. The image is separate from the gameplay sheet; the
/// manifest names the default and future expression/animation clips.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct CharacterPortraitRef {
    /// Portrait-sheet image path, relative to the sandbox asset root.
    pub image: String,
    /// Portrait-sheet RON manifest path, relative to the sandbox asset root.
    pub manifest: String,
    /// Named clip shown when dialogue does not request another expression.
    pub default_clip: String,
    /// Named clip a STILL consumer draws — a select-screen or HUD box.
    ///
    /// Empty defers to the manifest's own `still_clip`, and then to
    /// `default_clip`'s first frame. Separate from `default_clip` because the
    /// clip that PLAYS and the pose a UI box shows are different choices, and a
    /// looping default's first frame is wherever the loop starts.
    #[serde(default)]
    pub still_clip: String,
}

/// The visual affection feedback a pet emits. This changes presentation only;
/// admission, contact, gesture timing and sound are independent of the style.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum PetAffectionEffect {
    #[default]
    Hearts,
    CircuitHearts,
    DigitalHearts,
}

/// A character that can be petted, and what it does about it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PettingSpec {
    /// The sound it makes when the pet starts (an `sfx_registry` id).
    #[serde(default)]
    pub sound: Option<String>,
    /// Where it is petted: an offset from its head landmark
    /// ([`crate::actor::Landmark::Head`], the point the head turns about)
    /// while it is petted, in world units along its own axes: +x the way it
    /// faces, +y down. The petter's hand goes there. `(0, 0)` is the head's
    /// own point.
    #[serde(default)]
    pub contact_offset: (f32, f32),
    /// Which heart glyph rises from the pet's head. Omitted means ordinary hearts.
    #[serde(default)]
    pub affection_effect: PetAffectionEffect,
}

/// How important a character is to the pack's story.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum CastImportance {
    #[default]
    Unclassified,
    Primary,
    Secondary,
    Tertiary,
    Background,
}

/// Cast information for authoring tools.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CharacterCast {
    #[serde(default)]
    pub importance: CastImportance,
    /// Role groups and their labels. A pack can supply its own groups and labels.
    #[serde(default)]
    pub roles: BTreeMap<String, BTreeSet<String>>,
}

impl CharacterCast {
    fn is_empty(&self) -> bool {
        self.importance == CastImportance::Unclassified && self.roles.is_empty()
    }
}

/// The reviewed visual era of a published skin.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CharacterGeneration {
    pub lineage: String,
    pub era: String,
}

/// A colour shift as a catalog row authors it (`color_shift`): degrees around
/// the colour wheel, and the saturation and value multipliers (default 1).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ColorShiftSpec {
    pub hue_degrees: f32,
    #[serde(default = "unit_scale")]
    pub saturation: f32,
    #[serde(default = "unit_scale")]
    pub value: f32,
}

fn unit_scale() -> f32 {
    1.0
}

/// One character entry in `character_catalog.ron`.
#[allow(
    dead_code,
    reason = "Public catalog schema; future consumers (Hall layout generator, dialogue UI, faction-aware spawn rules) read tier / body_kind / composition / tags. Today the validator + sprite loader use a subset."
)]
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
// An authored field nobody consumes must not be silently dropped: the mechanic
// simply never fires and the author sees content that looks correct.
#[serde(deny_unknown_fields)]
pub struct CharacterCatalogEntry {
    /// Which provider authored this row, filled in by ASSEMBLY.
    ///
    /// The cost showed up when a migrated character tried to stop naming a preset: the Hall's
    /// override validation lost the namespace and the full-host check failed.
    ///
    /// EMPTY in an unassembled fragment, which is honest rather than a gap:
    /// a fragment does not know its own provider until it is registered under
    /// one, and `#[serde(default)]` means no authored row writes this.
    #[serde(default)]
    pub provider: String,
    /// Human-facing label (UI, dialogue, debug overlays).
    pub display_name: String,
    /// Sprite-sheet RON manifest path, relative to the sandbox asset
    /// root. Today the manifest carries grid/frame info; future
    /// catalog work moves animation timing here too. The sheet image is
    /// [`Self::spritesheet`], which this path gives. A row with none has the
    /// sheet of [`super::registry::CharacterCatalogRegistry::set_default_sheet`].
    #[serde(default)]
    pub manifest: String,
    /// Optional close-up portrait sheet. This presentation asset is
    /// deliberately independent of the gameplay sprite sheet.
    #[serde(default)]
    pub portrait: Option<CharacterPortraitRef>,
    /// Gallery tier. Drives hall placement.
    pub tier: CharacterTier,
    /// Footprint hint. The hall generator does not read it; [`Self::tier`] is
    /// what sizes a hall slot.
    pub body_kind: CharacterBodyKind,
    /// How TALL this character stands, in world px, feet to the top of the
    /// visible body. `None` falls back to
    /// [`CharacterBodyKind::default_standing_height`].
    ///
    /// the one quantity a viewer actually compares, and it was authored
    /// NOWHERE. A catalog character's on-screen size was
    /// `authored LDtk spawn box × collision_scale × (body / frame)` — two
    /// per-character guesses and a room's spawn rectangle. Nothing in that
    /// product is a statement about height, so nothing could be consistent about
    /// one, and the Hall of Characters drew comparable humanoids across a 2x
    /// range: the goblin taller than the robots, one goblin half the other
    /// .
    ///
    /// A row of a game that has a metric scale states [`Self::height_cm`]
    /// instead, and [`CharacterCatalogData::resolve_heights`] writes this.
    #[serde(default)]
    pub standing_height: Option<f32>,
    /// How tall this character is, in centimetres: the authored fact of a
    /// person. The catalog's
    /// [`CharacterCatalogData::world_units_per_metre`] turns it into
    /// [`Self::standing_height`]. A row states one of the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<f32>,
    /// The boxes of the body's ordinary smaller forms (crouch, crawl, slide,
    /// ball), each a share of its standing box or a box of its own. Absent:
    /// the engine's (`BodyForms::ENGINE`). A field the row leaves out is the
    /// engine's too, so a row states only the form it changes.
    #[serde(default)]
    pub forms: Option<ambition_platformer2d_core::BodyForms>,
    /// The body's canonical material and environmental contact features.
    #[serde(default)]
    pub environmental_profile: ambition_platformer2d_core::frame::EnvironmentalProfile,
    /// Optional layered composition (multi-part sprites). `None` for
    /// single-part characters.
    #[serde(default)]
    pub composition: Option<Vec<CompositionLayer>>,
    /// Name of the preset in `brain_presets` to apply by default.
    ///
    ///  omit it and the preset dies with its last namer, which is what retirement is: one
    /// vocabulary, reached by subtraction.
    ///
    /// `#[serde(default)]` rather than `Option`, and the reason is churn:
    /// 144 shipped rows write this field as a bare string, and RON does not
    /// accept those for an `Option` without `implicit_some`. Empty had no prior
    /// meaning here, so this is the FIRST meaning on that emptiness rather than a
    /// second one — the trap `StartingCharacter::character_id`'s own doc warns
    /// about.
    #[serde(default)]
    pub default_brain: String,
    /// Name of the preset in `action_set_presets` to apply by default.
    #[serde(default)]
    pub default_action_set: String,
    /// Techniques this character exposes through the shared action scheme.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub techniques: Vec<ambition_entity_catalog::action_scheme::ActionSpec>,
    /// Free-form tags. Tooling filters by these (e.g. the hall
    /// generator uses `tags = ["boss"]` to fence basement entries).
    #[serde(default)]
    pub tags: Vec<String>,
    /// Cast information. The catalog supplies this data to authoring tools.
    #[serde(default, skip_serializing_if = "CharacterCast::is_empty")]
    pub cast: CharacterCast,
    /// Behind-the-scenes authoring context: who or what the character parodies,
    /// the name joke, visual/thematic references, and design intent that future
    /// artists and writers should preserve. This is not necessarily canonical
    /// dialogue or lore. Empty for legacy rows that have not been migrated.
    #[serde(default)]
    pub authoring_description: String,
    /// Suggested combat identity and mechanical translation of the character's
    /// source ideas. Games may adopt, revise, or ignore this design guidance.
    /// Empty for legacy rows that have not been migrated.
    #[serde(default)]
    pub gameplay_description: String,
    /// Reusable conversation lines for contexts without bespoke scene/Yarn
    /// dialogue. These are authoring defaults rather than immutable canon.
    #[serde(default)]
    pub fallback_dialogue: Vec<String>,
    /// The sheet this character's melee draws its swing from. `None` takes the
    /// sheet of the character's kit ([`ActionSetPreset::attack_vfx`]). When the
    /// kit has none either, the attack is UNAUTHORED, which is a real authored
    /// answer and not a gap to paper over.
    ///
    /// Several characters MAY name the same sheet; that is sharing, and it is
    /// fine as long as their polygons are compatible. What is not fine is
    /// inheriting one by default, which is why the default is `None`.
    ///
    /// Unauthored does not mean invisible. A body with no authored attack VFX
    /// draws its hit volume directly, as a translucent shape, so an unauthored
    /// attack is legible in play instead of silent — see
    /// `ambition_render`'s unauthored-volume pass. An unresolvable id is a
    /// different thing entirely and is reported, not defaulted.
    #[serde(default)]
    pub attack_vfx: Option<String>,
    /// The row of its sheet that shows its kit's blow, for a sheet that has no
    /// `attack_side` (`cleave`). Without it such a character strikes standing
    /// still. A move it authors names its own clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_clip: Option<String>,
    /// Gameplay sprite tuning (collision scale / sample inset / feet
    /// anchor override). `None` = defaults. Replaces the old
    /// hardcoded `*_SHEET` statics in `character_sprites/sheets.rs` (that <!-- cite-ok: records a path that is GONE; naming it is the point -->
    /// path is GONE — the name is kept because the sentence is about what this
    /// field replaced, not about where to look). <!-- cite-ok -->
    #[serde(default)]
    pub sprite_tuning: Option<SpriteTuningSpec>,
    /// Speech-bubble lines for this character, keyed by occasion. Defaults
    /// to all-empty (silent). The one source of a character's voice: an actor
    /// speaks its worn character's lines, and a boss speaks the lines of the
    /// row its encounter names as `voice`.
    #[serde(default)]
    pub barks: CharacterBarks,
    /// The sounds of its attacks and its notice ([`CharacterCues`]).
    #[serde(default)]
    pub cues: CharacterCues,
    /// How this character takes being petted. `Some` lets its conversation's
    /// `<<pet>>` choice pet it; `None` (the default) refuses the pet.
    #[serde(default)]
    pub petting: Option<PettingSpec>,
    /// Yarn node id for this character's Hall-of-Characters conversation (the
    /// line shown when the player Inspects its pedestal). `None` = no hall
    /// dialogue; the pedestal is inspect-silent. Folded into the dialogue
    /// validator's known-id set so authored nodes are checked, and read by
    /// the hall generator to populate each pedestal's `dialogue_id`.
    #[serde(default)]
    pub hall_dialogue_id: Option<String>,
    /// The character this row is a look of: a transform state (an armor, a
    /// grown form, a super form). `Some` says the row is not a second
    /// character. A body changes look by wearing the row, and the two rows
    /// are one character with more than one side. The Hall seats the
    /// character once, at the row this names, and that row's conversation
    /// offers each look (`<<transform>>`); a look states no
    /// `hall_dialogue_id` of its own. `None` (the default): the row is a
    /// character.
    #[serde(default)]
    pub form_of: Option<String>,
    /// Play this row when the body changes to this look. The default is `transform`.
    #[serde(default)]
    pub transform_clip: Option<String>,
    /// The reviewed era this row draws as a skin of `form_of`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<CharacterGeneration>,
    /// The character this row is a PART of: a limb, or the body its limbs are
    /// conducted round (the fists of the giant gnu, and the body the fight
    /// draws with no arms). `Some` says the row is not an identity: the Hall
    /// has one stand for each semantic identity of a character, and gives a
    /// part none (Jon, 2026-10-13: "The hall doesn't need to exhibit each part
    /// of multipart characters separately"). A part states no
    /// `hall_dialogue_id`. `None` (the default): the row is a character.
    #[serde(default)]
    pub part_of: Option<String>,
    /// The row of its sheet a body of this character draws when it is at rest
    /// and nothing else pins a row, in place of its idle row. For a look that
    /// is one row of a sheet a fight also draws from (the giant gnu whole,
    /// with its arms on it). `None` (the default): its idle row.
    #[serde(default)]
    pub rest_row: Option<String>,
    /// Whether a talk turns a standing body of this character to its partner.
    #[serde(default)]
    pub in_talk: InTalk,
    /// The look drawn in other colours: its hue turned, its saturation and
    /// brightness scaled (`ambition_sprite_sheet`'s `CharacterColorShift`).
    /// A recoloured skin is a look of its character (`form_of`, `generation`)
    /// that names its character's own sheet and a shift. `None`: as drawn.
    #[serde(default)]
    pub color_shift: Option<ColorShiftSpec>,
    /// Use this controller with the axis tuning of this character.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<super::AuthoredMotion>,
    /// Surface-momentum motion feel (Q21 / S2). `Some` opts this character's
    /// body into `MotionModel::SurfaceMomentum` — the surface-follower solver
    /// (slopes, loops, momentum) — whether it is spawned as an NPC or WORN by
    /// the player. `None` (the default) keeps the body on the axis-swept path,
    /// so every existing character is untouched.
    #[serde(default)]
    pub momentum: Option<MomentumParamsSpec>,
    /// Playable capability set, authored as a list of composable grants
    /// (run / jump / blink / dash / wall / fly / …). `Some` sets the body's
    /// [`AbilityBase`](ambition_platformer2d_core::AbilityBase) to the union of the
    /// grants — the per-character analogue of [`momentum`](Self::momentum).
    /// `None` (the default) keeps the shared sandbox set, so every existing row
    /// is untouched. A restricted-kit demo character authors e.g.
    /// `Some([RunJump])` (classic run + jump) instead of forcing the whole host
    /// into that kit. See [`AbilityGrant`].
    #[serde(default)]
    pub abilities: Option<Vec<AbilityGrant>>,
    /// Add these grants to the provider's default actor kit. An explicit
    /// ability list takes precedence. A seat keeps its own default kit.
    #[serde(default)]
    pub actor_default_grants: Vec<AbilityGrant>,
    /// What water does to this character as an actor. Absent, the provider
    /// answers ([`CharacterCatalogFragment::with_swimming_actors`]): an ability
    /// list without `Swim` does not mean that the character drowns.
    ///
    /// [`CharacterCatalogFragment::with_swimming_actors`]: super::CharacterCatalogFragment::with_swimming_actors
    #[serde(default)]
    pub in_water: Option<InWater>,
    /// A hard launch floors this body as an actor: it tumbles, lies down and
    /// gets up, at its provider's `ActorFootwork::tumble_speed`. For a sheet
    /// that draws the floor, or whose `death` ends with the body on it (that row
    /// backwards is then the getup). A match states its own threshold.
    #[serde(default)]
    pub tumbles: bool,
    /// Per-character axis-swept movement feel (the air-jump count today). `Some`
    /// authors this body's tuning so its live parameters come from the row
    /// instead of the global F3 dev tuning — the per-character analogue of
    /// [`momentum`](Self::momentum) for the axis path. `None` (the default) keeps
    /// the body on the shared editable tuning. See [`AxisTuningSpec`].
    #[serde(default)]
    pub axis_tuning: Option<AxisTuningSpec>,
    /// The name of an entry in the catalog's `axis_tuning_presets`, for a feel
    /// that several rows share (the forms of one character). A row states
    /// either this or [`axis_tuning`](Self::axis_tuning), never both.
    #[serde(default)]
    pub axis_tuning_preset: Option<String>,
    /// How much punishment this character's PLAYABLE body takes before it dies.
    /// `Some(1)` is the classic platformer contract: whatever armor you are
    /// wearing absorbs the hit, and once there is none left the next one is
    /// fatal. `None` (the default) keeps the host's standard pool, so every
    /// existing row is untouched.
    ///
    /// The per-character analogue of [`abilities`](Self::abilities) and
    /// [`axis_tuning`](Self::axis_tuning): a demo character declares its own
    /// fragility in its row instead of forcing the whole host onto it.
    #[serde(default)]
    pub max_health: Option<i32>,
    /// The sheet authors this body per pose (standing, crouched, curled), at one
    /// art-to-world scale. `None` (the default) sizes the body from its
    /// placement and [`standing_height`](Self::standing_height). See
    /// [`PosedBodyScale`].
    #[serde(default)]
    pub posed_body: Option<PosedBodyScale>,
    /// How this body moves under its own power: top speed, gait, surface
    /// cling. Folded at preparation under a registered definition's own.
    #[serde(default)]
    pub locomotion: Option<crate::actor::CharacterLocomotion>,
    /// The name of an entry in the catalog's `locomotion_presets`, for a gait
    /// that several characters share (the hall humanoids' walk). A row states
    /// either this or [`locomotion`](Self::locomotion), never both.
    #[serde(default)]
    pub locomotion_preset: Option<String>,
    /// What touching this body costs. `None` (the default): nothing.
    /// Folded at preparation under a registered definition's own.
    #[serde(default)]
    pub contact_damage: Option<crate::actor::ContactDamage>,
    /// The parts of this body that turn strikes aside: a shield
    /// ([`crate::actor::guard`]). Empty (the default): none.
    #[serde(default)]
    pub guards: Vec<crate::actor::GuardSpec>,
    /// This character's own autonomous policy. `None` (the default) leaves the
    /// [`default_brain`](Self::default_brain) preset in charge. Folded at
    /// preparation under a registered definition's own.
    #[serde(default)]
    pub autonomous_profile: Option<crate::brain::BrainProfile>,
    /// The name of a shared policy in the catalog's `autonomous_profiles`, for
    /// a policy that several characters share. A row states either this or
    /// [`autonomous_profile`](Self::autonomous_profile), never both.
    #[serde(default)]
    pub named_autonomous_profile: Option<String>,
    /// What this body does when it dies (explodes, divides, never dies). `None`
    /// (the default): the ordinary death. Folded at preparation under a
    /// registered definition's own.
    #[serde(default)]
    pub death_traits: Option<crate::actor::CharacterDeathTraits>,
    /// A body that exists to be hit: no aggro, no strike back, not saved, not
    /// given a path. See `CharacterDefinition::practice_target`. Either the row
    /// or a registered definition can state it.
    #[serde(default)]
    pub practice_target: bool,
    /// What wearing this character grants the body, as a list of traits:
    /// `empowered: [Untouchable, HarmsOnContact]` is a super form. Empty (the
    /// default) grants nothing. Either the row or a registered definition can
    /// state it; preparation joins the two.
    #[serde(default)]
    pub empowered: crate::actor::Empowerment,
    /// This body's positive wallet balance absorbs one hit where its game's
    /// rules allow it (Sanic's rings). Either the row or a registered
    /// definition can state it.
    #[serde(default)]
    pub wallet_shield: bool,
    /// Optional wallet balance at birth. Some(0) creates an empty wallet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starting_wallet: Option<i32>,
    /// Autonomous twins of this character share one cognitive stream. See
    /// `CharacterDefinition::preserves_mirror_symmetry`. Either the row or a
    /// registered definition can state it.
    #[serde(default)]
    pub preserves_mirror_symmetry: bool,
    /// This body has no left/right variant. See
    /// `CharacterDefinition::unmirrored`. Either the row or a registered
    /// definition can state it.
    #[serde(default)]
    pub unmirrored: bool,
    /// A body of this character carries a name label over it. `false` for a
    /// body that is a part of another (the giant gnu's hands): the whole has
    /// the label.
    #[serde(default = "carries_a_nameplate")]
    pub nameplate: bool,
    /// The hand this character's art makes a gesture with (a pet, a shot).
    /// The default is the hand nearer the viewer. State `Far` for art that is
    /// drawn three-quarter on and reaches with its far hand. A fact of the
    /// sheet, so only the row states it.
    #[serde(default)]
    pub gesture_hand: crate::actor::GestureHand,
    /// The outline of the rings that open under this body's feet (a jump off
    /// the air). A look only.
    #[serde(default)]
    pub ground_ring: ambition_entity_catalog::ground_ring::RingShape,
    /// The effect of a jump off the air, at the feet, and its size: the feathers of a wing beat. A look only.
    #[serde(default)]
    pub air_jump_vfx: Option<(String, f32)>,
    /// How heavy this body is against another body it rides or carries. `None`
    /// (the default): the engine's standard mass. Folded at preparation under a
    /// registered definition's own.
    #[serde(default)]
    pub mass: Option<f32>,
    /// POISE: a hit that deals less than this does not stagger the body while
    /// no move's armor window is open (no launch, no hitstun; the damage is
    /// paid). `None` (the default): every hit staggers, as it always has.
    /// Without it a striker who swings faster than this body's windup keeps
    /// it in hitstun and it never swings back. Folded at preparation under a
    /// registered definition's own.
    #[serde(default)]
    pub poise: Option<i32>,
    /// What this character can ride, and what it is as a mount. `None` (the
    /// default): it rides nothing and nobody rides it. Folded at preparation
    /// under a registered definition's own.
    #[serde(default)]
    pub mount: Option<crate::actor::CharacterMount>,
    /// This body's two hands, each built from a character of its own. `None`
    /// (the default): it has none. Folded at preparation under a registered
    /// definition's own.
    #[serde(default)]
    pub hands: Option<crate::actor::CharacterHands>,
    /// The seed of this character's deep-dream pass. `None` (the default): no
    /// pass. Folded at preparation under a registered definition's own.
    #[serde(default)]
    pub dream_seed: Option<f32>,
    /// The item this character holds (a gun-sword). `None` (the default): its
    /// hands are empty. Folded at preparation under a registered definition's
    /// own.
    #[serde(default)]
    pub held_item: Option<String>,
    /// The goods each body of this character carries for itself: item ids
    /// of the game's item catalog, with counts (`[("bomb", 1)]`). Empty (the
    /// default): none. They are the body's own, not a participant's: a scene
    /// draws from them (`actor.draw`), and possession does not move them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<(String, u32)>,
    /// The name of the policy in the catalog's `autonomous_profiles` that this
    /// creature adopts when provoked. `None` (the default): its provider's
    /// declared default. Folded at preparation under a registered definition's
    /// own.
    #[serde(default)]
    pub provoked_profile: Option<String>,
    /// The look of a shot this character fires when the shot's own spec states
    /// none. `None` (the default): the engine's generic look. Folded at
    /// preparation under a registered definition's own.
    #[serde(default)]
    pub ranged_vfx: Option<String>,
    /// What this body is hittable through, per pose and per move. `None` (the
    /// default): a box derived from its sprite. Folded at preparation under a
    /// registered definition's own.
    #[serde(default)]
    pub hurtboxes: Option<ambition_entity_catalog::HurtboxDoc>,
    /// A hurtbox inset from the body box by these fractions, standing and
    /// crouched. For a body whose drawn head and arms must not take hits.
    /// `None` (the default): see [`hurtboxes`](Self::hurtboxes). A row states
    /// this or `hurtboxes`, never both. It needs a `posed_body`, because the
    /// box it insets is the sheet's idle body at that scale; the registration
    /// that builds the body builds this volume from it.
    #[serde(default)]
    pub hurtbox_insets: Option<BodyInsets>,
    /// Who owns this body's ranged press. `None` (the default): a moveset verb
    /// derived from its action set. Folded at preparation under a registered
    /// definition's own.
    #[serde(default)]
    pub ranged_execution: Option<crate::brain::RangedExecution>,
    /// The character this one is a later version of (the robot's v2 names v0).
    /// Provenance only: nothing is inherited from it. Folded at preparation
    /// under a registered definition's own `lineage`.
    #[serde(default)]
    pub derived_from: Option<String>,
}

/// How far each edge of a hurtbox sits inside the body box, as a fraction of
/// the box's size on that axis. Each is at least 0, and the two on one axis
/// sum to less than 1, so a box is left; both catalog readers refuse others.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BodyInsets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// The art-to-world scale of a body that its sheet authors per pose.
///
/// Each variant fixes one measurement of the idle body, and every other pose
/// follows from the art at the same scale.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum PosedBodyScale {
    /// The idle body stands this row's `standing_height` tall.
    OwnHeight,
    /// The idle body is this many world units wide. For a creature whose width
    /// is what a level cares about (a walker in a corridor).
    Width(f32),
    /// The idle body is this many times as wide as the named character's idle
    /// body. A value derived from another character moves when that character
    /// does.
    TimesAsWideAs(f32, String),
    /// The art is drawn at this many world units per sheet pixel. For a body
    /// whose scale other bodies share (a giant and its fists).
    WorldPerPixel(f32),
    /// Use the scale of the named character's row. The forms of one character
    /// differ in size because their art differs, at one scale; a height per
    /// form would state the ratio a second time.
    SameAs(String),
}

fn carries_a_nameplate() -> bool {
    true
}

impl CharacterCatalogEntry {
    pub(crate) fn has_generation_mechanics(&self) -> bool {
        *self != Self {
            provider: self.provider.clone(),
            display_name: self.display_name.clone(),
            manifest: self.manifest.clone(),
            portrait: self.portrait.clone(),
            tier: self.tier,
            body_kind: self.body_kind,
            form_of: self.form_of.clone(),
            generation: self.generation.clone(),
            authoring_description: self.authoring_description.clone(),
            derived_from: self.derived_from.clone(),
            tags: self.tags.clone(),
            color_shift: self.color_shift,
            nameplate: carries_a_nameplate(),
            ..Self::default()
        }
    }

    /// The sprite-sheet image path: the manifest path with `.png` in place of
    /// `.ron`. The renderer writes the image and its manifest as one product,
    /// so the catalog states the path one time. Admission refuses a manifest
    /// path that does not end in `.ron`, or in `.png`: a row can name a plain
    /// picture, whose cells a grid sheet states.
    pub fn spritesheet(&self) -> String {
        if self.manifest.ends_with(".png") {
            return picture_path(&self.manifest);
        }
        let stem = self.manifest.strip_suffix(".ron").unwrap_or(&self.manifest);
        format!("{stem}.png")
    }

    /// The sheet-manifest record key for this character: the manifest filename root (e.g.
    /// `sprites/full/pirate_admiral_spritesheet.ron` -> `pirate_admiral`). Multiple catalog ids that <!-- cite-ok: an asset path relative to the content assets root, not a repo path -->
    /// point at the SAME `manifest` path share one generated sheet (texture + record both);
    /// each character with its own art reads its own manifest.
    ///
    /// The key of a plain picture is its path, as the row states it.
    pub fn manifest_target(&self) -> Option<&str> {
        if self.manifest.ends_with(".png") {
            return Some(&self.manifest);
        }
        let file = if self.manifest.contains("://") { &self.manifest } else { self.manifest.rsplit('/').next()? };
        file.strip_suffix("_spritesheet.ron")
    }

    /// A line this character says in `situation`: its authored pool for that
    /// situation, else its [`fallback_dialogue`](Self::fallback_dialogue), else
    /// `None` (the caller drops back to the engine-generic line, or stays
    /// silent).
    ///
    /// The fallback pool applies to EVERY situation deliberately. A character
    /// arrives from the sprite pipeline with a voice long before anyone writes
    /// four separate pools for it, and an in-voice line that does not quite fit
    /// the moment beats a voiceless engine-generic one — the fallback exists so
    /// a newly authored character is never mute. Writing a situation pool
    /// silences the fallback for that situation and nothing else.
    ///
    /// `rotation` cycles whichever pool answered, so repeat barks vary.
    pub fn bark(&self, situation: BarkSituation, rotation: u32) -> Option<&str> {
        pick_line(&self.barks, &self.fallback_dialogue, situation, rotation)
    }
}

/// A situation's line from `barks`, else from `fallback`, cycled by
/// `rotation`.
pub(crate) fn pick_line<'a>(
    barks: &'a CharacterBarks,
    fallback: &'a [String],
    situation: BarkSituation,
    rotation: u32,
) -> Option<&'a str> {
    if let Some(line) = barks.pick(situation, rotation) {
        return Some(line);
    }
    // A general voice does not grant an interaction capability.
    if situation == BarkSituation::OnInteract || fallback.is_empty() {
        return None;
    }
    Some(fallback[(rotation as usize) % fallback.len()].as_str())
}

/// What a standing body does with its side when somebody talks to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum InTalk {
    /// It turns to its partner, and back after the talk.
    #[default]
    Turns,
    /// It keeps its side: a thing with one front (a sign, a plant, a head on a
    /// shelf), or a drawing that already sits, lies or works at something.
    KeepsSide,
}

/// Deserialize-only mirror of `brain::StateMachineCfg`. Variant
/// names match `StateMachineCfg`; fields match the corresponding
/// `*Cfg` struct field-for-field. The catalog stores the preset
/// shape (cfg only — no per-actor `state`); resolver code constructs
/// the runtime `Brain` by pairing the preset with a default `state`.
///
/// `Patrol` uses `spawn_local_x` rather than `spawn_x` to make
/// explicit that the value is an offset from the NPC's spawn
/// position, not a world-space coordinate. The resolver adds the
/// NPC's actual spawn-X at runtime.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum BrainPreset {
    /// Stand; keep the facing it has.
    StandStill,
    /// Stand, and turn to a visitor who comes near (opt-in).
    TurnToVisitors,
    Patrol {
        spawn_local_x: f32,
        radius: f32,
        speed: f32,
        aggressiveness: f32,
        aggro_radius: f32,
        attack_range: f32,
    },
    Wanderer {
        speed: f32,
        aggressiveness: f32,
    },
    MeleeBrute {
        aggressiveness: f32,
        aggro_radius: f32,
        attack_range: f32,
        chase_speed: f32,
        /// Goes to a target on another surface by the room's routes.
        #[serde(default)]
        navigates: bool,
    },
    Skirmisher {
        aggressiveness: f32,
        aggro_radius: f32,
        standoff_px: f32,
        strafe_speed: f32,
        fire_cooldown_s: f32,
    },
    Sniper {
        aggressiveness: f32,
        aggro_radius: f32,
        fire_cooldown_s: f32,
    },
    /// Lively flyer (perch/fly/walk + land-by-player when peaceful; stalk/dive/
    /// recover when aggressive). `aggressiveness == 0` = peaceful bird.
    Aerial {
        aggressiveness: f32,
        cruise_speed: f32,
        dive_speed: f32,
        aggro_radius: f32,
        attack_range: f32,
        roam_radius: f32,
    },
    /// Go to places in the room by the navigation graph, and rest at each.
    /// `company` is how often the next place is the one nearest the player.
    Roam {
        speed: f32,
        trot_speed: f32,
        rest_min_s: f32,
        rest_max_s: f32,
        #[serde(default)]
        navigation: ambition_platformer2d_core::navigation::NavigationMethod,
        #[serde(default)]
        look_interval_s: f32,
        #[serde(default)]
        preferred_landing_margin: f32,
        #[serde(default)]
        local_trip_min_px: Option<f32>,
        #[serde(default)]
        company: f32,
        /// Farther than this from the player, the body goes to the player
        /// next. Zero: it does not keep near.
        #[serde(default)]
        stay_within: f32,
        /// How often the body runs four places with no rest, 0 to 1.
        #[serde(default)]
        playful: f32,
        #[serde(default)]
        notice_radius: f32,
        /// Nearer than this to the player, the body goes to the player at
        /// once, out of any rest. Zero: it does not.
        #[serde(default)]
        greet_within: f32,
    },
    BossPattern {
        aggressiveness: f32,
        encounter_id: String,
    },
    /// Smash-brawl reactive fighter (observe → mode → action → difficulty
    /// → emit). The strong, never-cheats melee/zoner brain — it perceives
    /// only a `BrainSnapshot` and acts only through the actor's `ActionSet`,
    /// the same seam the player uses. Always hostile by construction; the
    /// encounter swaps this in when the player picks "challenge". The
    /// `difficulty` floats are the fairness knobs (reaction lag, commit
    /// probability, aim accuracy).
    /// The FB4b fighter brain — L1 classify, L2 options, L3 rollout, on a
    /// human cadence with an APM ceiling.
    ///
    /// It existed, was tested, and no content could select it: `BrainPreset` is the only vocabulary
    /// a catalog row has for choosing a brain, and there was no variant for this one. That is the
    /// third time in a day the same shape has turned up here — a capability built, correct, and
    /// unreachable from where a consumer stands (the named-seat driver seam, the inert rollback
    /// registration, and now this).
    ///
    /// `level` picks a rung of the ladder. The other knobs are the ones a stage
    /// legitimately varies per opponent; everything else about how the brain
    /// thinks belongs to the ladder row, which is content a game ships.
    Fighter {
        /// 1..=9. Reads a rung of the fighter ladder.
        level: u8,
        /// Ticks between decisions. §5's 10-20 Hz at 60 Hz sim.
        #[serde(default = "default_fighter_decision_interval")]
        decision_interval_ticks: u32,
    },
    Smash {
        aggro_radius: f32,
        engage_distance: f32,
        attack_range: f32,
        too_close_distance: f32,
        chase_speed: f32,
        retreat_speed: f32,
        crowding_threshold: f32,
        sprint_to_close: bool,
        reaction_delay_s: f32,
        commit_probability: f32,
        accuracy: f32,
    },
}

/// The authored form of [`MeleeActionSpec`](crate::brain::MeleeActionSpec):
/// one set of parentheses, where the spec has a struct inside each variant.
/// The lowering names each field, so a field that one side lacks does not
/// compile.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub enum MeleePreset {
    Swipe {
        windup_s: f32,
        active_s: f32,
        recover_s: f32,
        damage: i32,
        reach_px: f32,
        /// Half the height of the hit volume, about the middle of the body
        /// (`SwipeSpec::half_height_px`). A tall body states more, or its
        /// swing goes over a short one.
        #[serde(default = "default_swing_half_height")]
        half_height_px: f32,
        /// Super armor through the committed half of the swing: from halfway
        /// through the windup to the end of the strike, a hit lands its damage
        /// but not its launch. The first half of the windup and the recovery
        /// stay open.
        #[serde(default)]
        armored: bool,
    },
    Lunge {
        windup_s: f32,
        active_s: f32,
        recover_s: f32,
        damage: i32,
        reach_px: f32,
        /// Half the height of the hit volume, about the middle of the body
        /// (`SwipeSpec::half_height_px`). A tall body states more, or its
        /// swing goes over a short one.
        #[serde(default = "default_swing_half_height")]
        half_height_px: f32,
        step_px: f32,
        /// A charge: the forward rush over the strike (`LungeSpec::rush_px`).
        #[serde(default)]
        rush_px: f32,
        /// A pounce: the rush leaves the ground this fast (`LungeSpec::leap_speed`).
        #[serde(default)]
        leap_speed: f32,
        /// Super armor through the committed half of the swing: from halfway
        /// through the windup to the end of the strike, a hit lands its damage
        /// but not its launch. The first half of the windup and the recovery
        /// stay open.
        #[serde(default)]
        armored: bool,
    },
    Slam {
        windup_s: f32,
        active_s: f32,
        recover_s: f32,
        damage: i32,
        reach_px: f32,
        /// Super armor through the committed half of the swing: from halfway
        /// through the windup to the end of the strike, a hit lands its damage
        /// but not its launch. The first half of the windup and the recovery
        /// stay open.
        #[serde(default)]
        armored: bool,
    },
    Bite {
        windup_s: f32,
        active_s: f32,
        recover_s: f32,
        damage: i32,
        reach_px: f32,
    },
    PunchWeak {
        windup_s: f32,
        active_s: f32,
        recover_s: f32,
        damage: i32,
        reach_px: f32,
    },
    /// A fuse, then the body ends itself in its own death blast.
    Detonate {
        fuse_s: f32,
        reach_px: f32,
    },
}

/// Mirrors `brain::action_set::RangedActionSpec`. The four short forms are a
/// shot of one style at one speed and damage; [`Weapon`](Self::Weapon) states
/// the whole spec, for a weapon with a charge, a muzzle, an aim or its own look.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum RangedPreset {
    Rock { speed: f32, damage: i32 },
    Arrow { speed: f32, damage: i32 },
    Pistol { speed: f32, damage: i32 },
    Bolt { speed: f32, damage: i32 },
    Weapon(crate::brain::RangedActionSpec),
}

/// Action-set preset (capability bundle). Each character points at
/// one of these by name in its `default_action_set` field.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ActionSetPreset {
    #[serde(default)]
    pub move_style: crate::brain::MoveStyleSpec,
    #[serde(default)]
    pub melee: Option<MeleePreset>,
    #[serde(default)]
    pub ranged: Option<RangedPreset>,
    #[serde(default)]
    pub special: Option<crate::brain::SpecialActionSpec>,
    /// The sheet that shows this kit's melee: a bite for a kit that bites. A
    /// character's own [`CharacterCatalogEntry::attack_vfx`] wins over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_vfx: Option<String>,
}

/// Top-level RON shape: brain presets + action-set presets + the
/// character map keyed by `character_id`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CharacterCatalogData {
    /// A character could carry a [`crate::brain::BrainProfile`] by VALUE
    /// (`CharacterDefinition:autonomous_profile`) or name a [`BrainPreset`] by key — and those
    /// are different vocabularies read by different roads, so the old architecture coupled
    /// autonomous policy to body identity.
    ///
    /// deliberately NOT [`BrainPreset`], and the difference is the point: a
    /// preset authors ABSOLUTE speeds (`chase_speed`, `cruise_speed`) while a
    /// profile authors normalized EFFORT against the body's own `run_speed`
    /// (§4.7). Merging the two vocabularies needs the BODY, which a preset does
    /// not know; this map sidesteps that by being the profile vocabulary from
    /// the start. The presets are untouched.
    ///
    /// namespaced per provider on assembly, exactly like the presets beside
    /// it, so two games may both author a `"striker"` without colliding.
    #[serde(default)]
    pub autonomous_profiles: BTreeMap<String, crate::brain::BrainProfile>,
    /// The scale of this game: how many world px a metre is. One file of the
    /// cast states it, and each `height_cm` is read with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_units_per_metre: Option<f32>,
    /// Named movement feels that rows share through `axis_tuning_preset`. One
    /// statement of a feel for all the forms of a character, so a form cannot
    /// jump differently from the others by a copy that drifted. Namespaced per
    /// provider on assembly, like the other preset maps.
    #[serde(default)]
    pub axis_tuning_presets: BTreeMap<String, AxisTuningSpec>,
    /// Named gaits that rows share through `locomotion_preset`, for the same
    /// reason as `axis_tuning_presets`. Namespaced per provider on assembly.
    #[serde(default)]
    pub locomotion_presets: BTreeMap<String, crate::actor::CharacterLocomotion>,
    #[serde(default)]
    pub brain_presets: BTreeMap<String, BrainPreset>,
    #[serde(default)]
    pub action_set_presets: BTreeMap<String, ActionSetPreset>,
    /// The hit tags this game's hits can carry beside the engine's own
    /// (`source.*`, `verb.<family>`): the damage types its sources declare,
    /// such as `ambition.electric`. A mortality or death condition may ask only
    /// for an engine tag or one listed here, so a misspelled tag is refused
    /// rather than never matching.
    #[serde(default)]
    pub hit_tags: Vec<String>,
    /// Named parts of `mortality` trees that rows share with `Use("name")`.
    /// Assembly copies each into the rows that use it, within its provider.
    #[serde(default)]
    pub mortality_fragments: BTreeMap<String, crate::actor::mortality::MortalityNode>,
    /// Named parts of `death` trees that rows share with `Use("name")`.
    #[serde(default)]
    pub death_fragments: BTreeMap<String, crate::actor::mortality::DeathNode>,
    #[serde(default)]
    pub characters: BTreeMap<String, CharacterCatalogEntry>,
}

impl CharacterCatalogData {
    /// Add the rows and presets of `other`, another file of the same cast.
    /// Returns each name that both files state, as `table.name`; the first
    /// statement stays.
    pub fn merge(&mut self, other: Self) -> Vec<String> {
        fn table<T>(field: &str, into: &mut BTreeMap<String, T>, from: BTreeMap<String, T>, twice: &mut Vec<String>) {
            for (name, value) in from {
                match into.entry(name) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(value);
                    }
                    std::collections::btree_map::Entry::Occupied(slot) => twice.push(format!("{field}.{}", slot.key())),
                }
            }
        }
        // Every field, so a new one is a compile error here until it merges.
        let Self {
            autonomous_profiles,
            world_units_per_metre,
            axis_tuning_presets,
            locomotion_presets,
            brain_presets,
            action_set_presets,
            hit_tags,
            mortality_fragments,
            death_fragments,
            characters,
        } = other;
        let mut twice = Vec::new();
        if world_units_per_metre.is_some() {
            if self.world_units_per_metre.is_some() {
                twice.push("world_units_per_metre".to_owned());
            } else {
                self.world_units_per_metre = world_units_per_metre;
            }
        }
        table("autonomous_profiles", &mut self.autonomous_profiles, autonomous_profiles, &mut twice);
        table("axis_tuning_presets", &mut self.axis_tuning_presets, axis_tuning_presets, &mut twice);
        table("locomotion_presets", &mut self.locomotion_presets, locomotion_presets, &mut twice);
        table("brain_presets", &mut self.brain_presets, brain_presets, &mut twice);
        table("action_set_presets", &mut self.action_set_presets, action_set_presets, &mut twice);
        table("mortality_fragments", &mut self.mortality_fragments, mortality_fragments, &mut twice);
        table("death_fragments", &mut self.death_fragments, death_fragments, &mut twice);
        table("characters", &mut self.characters, characters, &mut twice);
        for tag in hit_tags {
            if self.hit_tags.contains(&tag) {
                twice.push(format!("hit_tags.{tag}"));
            } else {
                self.hit_tags.push(tag);
            }
        }
        twice
    }

    /// Turn each `height_cm` into a `standing_height`, once the whole cast is
    /// together: a row is in one file and the scale in another. Returns the
    /// characters whose height cannot be read, with the reason.
    pub fn resolve_heights(&mut self) -> Vec<(String, String)> {
        let scale = self.world_units_per_metre;
        let mut refused = Vec::new();
        for (id, row) in &mut self.characters {
            let Some(cm) = row.height_cm else { continue };
            let problem = match scale {
                _ if !(cm.is_finite() && cm > 0.0) => Some(format!("`height_cm` is {cm}: a height is more than 0")),
                None => Some("`height_cm` needs the `world_units_per_metre` of the catalog, and no file states it".to_owned()),
                Some(scale) if !(scale.is_finite() && scale > 0.0) => Some(format!("`world_units_per_metre` is {scale}: a scale is more than 0")),
                Some(scale) => {
                    let height = cm * scale / 100.0;
                    match row.standing_height {
                        // The same value is this function's own, from an earlier read.
                        Some(stated) if stated != height => Some("the row states `height_cm` and `standing_height`: state only `height_cm`".to_owned()),
                        _ => {
                            row.standing_height = Some(height);
                            None
                        }
                    }
                }
            };
            refused.extend(problem.map(|problem| (id.clone(), problem)));
        }
        refused
    }
}

#[cfg(test)]
mod height_tests {
    use super::super::try_parse_catalog;
    use super::*;

    fn cast(scale: &str, row: &str) -> CharacterCatalogData {
        try_parse_catalog(&format!(
            r#"({scale} characters: {{ "p": (display_name: "P", manifest: "p.ron", tier: MainHall, body_kind: Standard, composition: None,
                default_brain: "b", default_action_set: "a", tags: [], {row}) }})"#
        ))
        .expect("parses")
    }

    #[test]
    fn a_height_in_centimetres_is_read_with_the_scale_of_the_game() {
        let mut data = cast("world_units_per_metre: Some(50.0),", "height_cm: Some(170.0)");
        assert!(data.resolve_heights().is_empty());
        assert_eq!(data.characters["p"].standing_height, Some(85.0));
        assert!(data.resolve_heights().is_empty(), "a second read changes nothing");
        assert_eq!(data.characters["p"].standing_height, Some(85.0));
    }

    #[test]
    fn the_scale_can_be_in_another_file_than_the_row() {
        let mut data = cast("", "height_cm: Some(170.0)");
        assert_eq!(data.clone().resolve_heights().len(), 1, "no file states the scale");
        let shared = try_parse_catalog("(world_units_per_metre: Some(50.0))").expect("parses");
        assert!(data.merge(shared.clone()).is_empty());
        assert!(data.resolve_heights().is_empty());
        assert_eq!(data.merge(shared), ["world_units_per_metre"], "one file states the scale");
    }

    #[test]
    fn a_row_states_its_height_one_time() {
        let mut data = cast("world_units_per_metre: Some(50.0),", "height_cm: Some(170.0), standing_height: Some(70.0)");
        assert_eq!(data.resolve_heights().len(), 1);
        let mut old = cast("world_units_per_metre: Some(50.0),", "standing_height: Some(70.0)");
        assert!(old.resolve_heights().is_empty());
        assert_eq!(old.characters["p"].standing_height, Some(70.0), "a height in world px stays as it is");
    }
}

#[cfg(test)]
mod momentum_spec_tests {
    use super::*;

    #[test]
    fn omitted_fields_inherit_the_kernel_defaults() {
        // Authoring only what it tunes (Sanic's fast profile) leaves every
        // other field at the kernel `Default` — the Q21 contract.
        let spec: MomentumParamsSpec =
            ron::from_str("(ground_accel: 900.0, top_speed: 1200.0, jump_speed: 700.0)")
                .expect("partial momentum spec should deserialize");
        let k = spec.to_kernel();
        let d = ae::MomentumParams::default();
        assert_eq!(k.ground_accel, 900.0, "tuned field wins");
        assert_eq!(k.top_speed, 1200.0);
        assert_eq!(k.jump_speed, 700.0);
        // Untouched fields match the kernel baseline value-for-value.
        assert_eq!(k.brake, d.brake);
        assert_eq!(k.friction, d.friction);
        assert_eq!(k.slope_factor, d.slope_factor);
        assert_eq!(k.air_accel, d.air_accel);
        assert_eq!(k.stick_factor, d.stick_factor);
        assert_eq!(k.min_stick_speed, d.min_stick_speed);
    }

    #[test]
    fn empty_spec_is_the_kernel_default() {
        let spec: MomentumParamsSpec = ron::from_str("()").expect("empty spec ok");
        assert_eq!(spec.to_kernel(), ae::MomentumParams::default());
    }
}

fn default_swing_half_height() -> f32 {
    crate::brain::action_set::SWING_HALF_HEIGHT_PX
}

fn default_fighter_decision_interval() -> u32 {
    crate::brain::fighter::data::DEFAULT_DECISION_INTERVAL_TICKS
}

/// The asset path of a plain picture that a row or a grid sheet names:
/// `sprites/hero.png` is in the game's own assets folder.
pub fn picture_path(name: &str) -> String {
    if name.contains("://") { name.to_owned() } else { format!("game://{name}") }
}
