//! A character's transform flipbook: part rasters on atlas pages, and per
//! frame an ordered list of part draws.
//!
//! This is the second realization of a character's sheet rows, beside the
//! baked [`super::CharacterSpriteAsset`]. It is keyed by the SAME row names and
//! frame counts, so the clip, frame and facing a body shows are chosen above
//! the realization (`CharacterAnimator`) and only the drawing differs.
//!
//! The draw table is published by the sprite renderer (`part_flipbook.py`) as
//! `<target>_parts.ron`, baked into the build like a body rig (it has no
//! quality tier), and parsed here into a compact form. The atlas pages are
//! images, loaded per quality tier through the sheet image funnel.
//!
//! A flipbook may realize only some rows: a hybrid. It states each row of its
//! sheet as a part clip (`clips`) or as a baked clip (`baked_clips`), and the
//! body draws a baked clip from its sheet. The choice is published with the
//! clip, so no runtime rule picks it. A sheet row that the flipbook states as
//! neither is refused ([`RiggedSpriteAsset::check_rows`]).
//!
//! Coordinates are the baked sheet's full-resolution frame pixels relative to
//! its `feet_pixel`, +y down. A draw puts its part's pivot at `at`, turned by
//! `rotation` (radians, clockwise) and scaled by `scale` in the part's axes
//! (a mirrored draw has `scale.x == -1`), at its own `opacity`. A frame of a
//! clip that fades as one picture has a frame opacity
//! ([`RiggedSpriteAsset::frame_opacity`]): its draws are composited, then the
//! composite fades.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::{URect, UVec2, Vec2, Vec3};

mod posed;
mod hierarchy;
use hierarchy::Hierarchy;
pub(crate) use ambition_sprite_part_format::parts as published;

use published::Published;
pub use posed::{Limb, PartBinding, PosedParts, Swing, TrackBinding};
pub use published::{ClipTween, Realize, RigPlacement};

/// The `<target>_parts.ron` schema this build writes and reads. Schema 2 adds
/// the track table (each draw's identity across frames) and the per-clip
/// tween policy; a schema-1 file reads as untracked clips that step. Schema 3
/// adds the placement rule, a draw's opacity and a frame's opacity; an older
/// file is snapped and opaque. Schema 4 adds landmarks; schema 5 adds an
/// optional parent graph for rigid part interpolation.
pub use ambition_sprite_part_format::SCHEMA_VERSION as PART_FLIPBOOK_SCHEMA_VERSION;

/// One part raster on an atlas page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigPart {
    pub page: u16,
    /// Page pixels (of this table's tier).
    pub rect: URect,
    /// The part's origin, in full-resolution sheet pixels from the top left of
    /// its drawn size.
    pub pivot: Vec2,
    /// The part's drawn size in full-resolution sheet pixels. In a tier table
    /// the rect is smaller; the part is drawn at this size all the same.
    pub size: Vec2,
    /// Where the mask of its paint slots is, for a part that takes its colours
    /// from the character that draws it ([`RiggedSpriteAsset::paint`]).
    pub mask: Option<PartMask>,
    /// The mask of three more slots, for a part that changes more colours.
    pub more_mask: Option<PartMask>,
}

/// The place of a part's mask: a page, and a rectangle of the size of the
/// part's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartMask {
    pub page: u16,
    pub rect: URect,
}

/// A colour in sRGB for each of the three slots of the two masks of a part.
/// It is added to the art, so a recoloured part has differences here, and they
/// can be negative.
pub type PartPaint = [Vec3; 6];

/// The masks of one draw, and their colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawPaint<'a> {
    pub mask: PartMask,
    pub more_mask: Option<PartMask>,
    pub colours: &'a PartPaint,
}

impl RigPart {
    /// The pivot as a sprite anchor: `(-0.5, -0.5)` is the bottom left.
    pub fn anchor(&self) -> Vec2 {
        Vec2::new(self.pivot.x / self.size.x - 0.5, 0.5 - self.pivot.y / self.size.y)
    }
}

/// One part drawn in one frame. Draw order is paint order: a later draw is
/// nearer the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartDraw {
    /// Where the part's pivot lands, in sheet pixels from the feet.
    pub at: Vec2,
    pub scale: Vec2,
    /// Radians, clockwise (+y down).
    pub rotation: f32,
    pub part: u16,
    /// The draw's identity across frames (an index into the flipbook's
    /// tracks): what a tween pairs. `None` in an untracked flipbook.
    pub track: Option<u16>,
    /// Parent track plus one for a binding that can change with the pose.
    pub pose_parent: Option<std::num::NonZeroU16>,
    /// The draw's colour, 8 bits a channel: a multiply on the part's stored
    /// (sRGB) values in r, g, b (one raster drawn darker or in another hue
    /// costs nothing: a back limb is its front limb shaded) and its own opacity
    /// in a. Packed so a draw stays 32 bytes (`a_draw_record_fits_the_planned_budget`);
    /// read it through [`Self::tint`] and [`Self::opacity`].
    pub color: [u8; 4],
}

impl PartDraw {
    /// The part's own opacity, in `0..=1`.
    pub fn opacity(&self) -> f32 {
        f32::from(self.color[3]) / 255.0
    }

    /// The colour multiply on the part's stored values; `Vec3::ONE` draws the
    /// part as painted.
    pub fn tint(&self) -> Vec3 {
        Vec3::new(f32::from(self.color[0]), f32::from(self.color[1]), f32::from(self.color[2])) / 255.0
    }

    /// The packed colour of a `tint` (each `0..=1`) and an `opacity`.
    pub fn pack_color(tint: Vec3, opacity: f32) -> [u8; 4] {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [q(tint.x), q(tint.y), q(tint.z), q(opacity)]
    }
}


/// One row's frames: the timing and each frame's slice of the draw list.
#[derive(Debug, Clone, PartialEq)]
pub struct RigSpriteClip {
    pub frame_duration_s: f32,
    pub tween: ClipTween,
    frames: Vec<(u32, u32)>,
    /// Each frame's opacity; empty for a clip whose frames are opaque.
    frame_opacity: Vec<f32>,
    /// [`RiggedSpriteAsset::row_draws_the_body_whole`], read once from every
    /// frame when the flipbook is prepared: its inputs are immutable.
    draws_body_whole: bool,
}

impl RigSpriteClip {
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }
}

/// A character's parsed transform flipbook.
#[derive(Debug, Clone, PartialEq)]
pub struct RiggedSpriteAsset {
    pub target: String,
    /// Atlas page texels per full-resolution sheet pixel: 1 for the published
    /// flipbook, less for a quality tier. A part keeps its full-resolution
    /// size and pivot in every tier; only its page rect shrinks.
    pub texel_scale: f32,
    /// Atlas page file names, relative to the sheet's directory.
    pub pages: Vec<String>,
    /// The baked sheet's full-resolution frame size.
    pub frame_size: UVec2,
    pub feet_pixel: Vec2,
    pub placement: RigPlacement,
    /// The road the game draws this character by (see [`Realize`]).
    pub realize: Realize,
    pub parts: Vec<RigPart>,
    /// The published part labels in draw-index order. A tier must keep this order.
    part_names: Arc<[String]>,
    /// The semantic name of each track a draw's `track` indexes (a rig part's
    /// name: `torso`, `near_arm`; `overlay:<layer>` for an effect layer).
    /// Private, so it cannot change apart from [`Self::track_roles`].
    tracks: Vec<String>,
    /// What each track's name says it is, read once when the flipbook is
    /// prepared, so a sample does not re-read names per draw.
    track_roles: Arc<[TrackRoles]>,
    authored_head: bool,
    hierarchy: Arc<Hierarchy>,
    /// How far, in sheet pixels, the art any draw makes reaches past the
    /// frame on its farthest side (0 when every draw stays inside): the room a
    /// composited cell needs around the frame so it clips nothing.
    ///
    /// It covers each published frame and each IN-BETWEEN a tweened clip
    /// draws ([`Self::tween_into`]): a part that turns between two frames
    /// reaches where neither frame does. It does not cover parts placed by a
    /// [`PartPose`], which no file states; measure those with
    /// [`Self::reach_past_frame`].
    pub art_overhang: f32,
    clips: Arc<BTreeMap<String, RigSpriteClip>>,
    /// The rows that this flipbook leaves to the baked sheet.
    baked_clips: Arc<BTreeSet<String>>,
    draws: Arc<[PartDraw]>,
    // The next frame's matching draw, as a one-based index into `draws`.
    tween_targets: Arc<[Option<std::num::NonZeroU32>]>,
    /// Aligned with `draws`: each frame's slice holds that frame's (track,
    /// offset in the frame) pairs sorted by track, then offset, so the first
    /// draw of a track in a frame is a binary search, not a scan of the
    /// frame for each draw (PVS-1 correspondence index; untracked draws sort
    /// last). Four bytes a draw.
    track_order: Arc<[(u16, u16)]>,
    max_draws: usize,
    /// The tracks that show how hurt the body is ([`is_wound_track`]).
    wound_tracks: Vec<u16>,
    /// The colours of each track that draws a part with a mask, by track.
    paints: Arc<BTreeMap<u16, PartPaint>>,
    /// The colours of each part that is in other colours than its picture, by part.
    recoloured: Arc<BTreeMap<u16, PartPaint>>,
}

/// A range of immutable draws in a flipbook's shared draw table.
#[derive(Debug, Clone)]
pub struct SharedPartFrame {
    draws: Arc<[PartDraw]>,
    span: (u32, u32),
}

impl SharedPartFrame {
    pub fn draws(&self) -> &[PartDraw] {
        let (start, len) = self.span;
        &self.draws[start as usize..(start + len) as usize]
    }

    pub fn same_frame(&self, other: &Self) -> bool {
        self.span == other.span && Arc::ptr_eq(&self.draws, &other.draws)
    }
}

/// Is a track of this name a WOUND: a picture drawn over the body that shows
/// as much as the body is hurt (eyes that go bloodshot)? By the words of its
/// name (`eyes_wounded`), as [`is_head_track`]. See
/// [`RiggedSpriteAsset::wounded_by`].
pub fn is_wound_track(name: &str) -> bool {
    name.split(['_', ':', '~']).any(|word| word == "wounded")
}

/// Is a track of this name a part of the hips, by which two rows of one body
/// are lined up ([`RiggedSpriteAsset::legs_under`])?
pub fn is_hip_track(name: &str) -> bool {
    name.split(['_', ':']).any(|word| matches!(word, "pelvis" | "hip" | "hips"))
}

/// Is a track of this name a part of the lower body: the hips and what is
/// under them?
///
/// By the words of the name, which are a rig part's (`near_leg_u`,
/// `far_foot`, `pelvis_back`). A flipbook does not state its lower body, and
/// a rig names its parts for what they are. What a foot fires is of the foot
/// (`near_jet`, `far_jet_glow`): a body that flies and swings keeps its jets.
pub fn is_lower_body_track(name: &str) -> bool {
    is_hip_track(name)
        || name.split(['_', ':']).any(|word| {
            matches!(
                word,
                "leg" | "legs" | "foot" | "feet" | "thigh" | "shin" | "calf" | "knee" | "boot" | "shoe" | "jet" | "jets" | "thruster"
            )
        })
}

/// Is a track of this name a part of the head: the head and what turns with
/// it (its face, its eyes, its antennae)? By the words of the name, as
/// [`is_lower_body_track`].
pub fn is_head_track(name: &str) -> bool {
    // TODO(compat-remove) Remove these exact names after all six tracks have bone data.
    if name.split('+').any(|part| matches!(part, "costume_bow" | "costume_patch" | "costume_patch_far"
        | "costume_band" | "costume_hood" | "costume_tails")) {
        return true;
    }
    name.split(['_', ':', '~', '+']).any(|word| {
        matches!(word, "head" | "face" | "eye" | "eyes" | "antenna" | "antennae" | "visor" | "mouth" | "brow" | "ear" | "ears" | "hat" | "hair")
    })
}

/// Is a track of this name a part of the face's EXPRESSION: what changes when
/// a body winces (its eyes, brows, mouth, jaw), and not the head it is on? By
/// the words of the name, as [`is_head_track`].
pub fn is_expression_track(name: &str) -> bool {
    name.split(['_', ':', '~']).any(|word| {
        matches!(word, "eye" | "eyes" | "brow" | "brows" | "mouth" | "jaw" | "lids" | "tongue")
    })
}

/// The feature that an expression track draws: its name without the mood, the
/// mouth shape and the mirror (`face_mouth__neutral__a~mirror` is `face_mouth`).
fn face_feature(name: &str) -> &str {
    let name = name.split('~').next().unwrap_or(name);
    name.split_once("__").map_or(name, |(feature, _)| feature)
}

/// Is a track of this name the one a layer row rides
/// ([`RiggedSpriteAsset::layer_over`]): the head itself, or the skull of a
/// body that is a head (the Inugami)?
pub fn is_layer_anchor_track(name: &str) -> bool {
    is_head_pivot_track(name) || name == "skull"
}

/// The first word of the name of a track that is a part of a limb body: the
/// parts of the limb `slot` of a body are its tracks `limb:<slot>` and
/// `limb:<slot>:<part>` (`limb:hand_left:fist`).
pub const LIMB_TRACK: &str = "limb:";

/// Is a track of this name a part of the limb `slot` of its body
/// ([`LIMB_TRACK`])? A limb that goes into a portal pair takes these parts
/// with it, and only these.
pub fn is_limb_track(name: &str, slot: &str) -> bool {
    name.strip_prefix(LIMB_TRACK)
        .and_then(|rest| rest.strip_prefix(slot))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
}

/// Is a track of this name the head itself (`head`, `head_side`): the part
/// whose pivot the head turns about?
fn is_head_pivot_track(name: &str) -> bool {
    name.split('+').any(|part| part.split(['_', ':', '~']).next() == Some("head"))
}

/// What a track is to the body that draws it. An aura follows the body and
/// what it wears; it leaves alone what the body holds, its wings and the
/// effects in its art.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Body,
    Worn,
    Held,
    Wing,
    Effect,
}

impl TrackKind {
    /// By the words of the track's name; the body, when none of them tells. A name that does not tell, or tells
    /// wrongly, states it as a first word of its own: `held:lantern`,
    /// `body:ring`.
    pub fn of(name: &str) -> Self {
        let stated = match name.split_once(':').map(|(first, _)| first) {
            Some("body") => Some(Self::Body),
            Some("worn") => Some(Self::Worn),
            Some("held") => Some(Self::Held),
            Some("wing") => Some(Self::Wing),
            Some("effect") => Some(Self::Effect),
            _ => None,
        };
        if let Some(kind) = stated {
            return kind;
        }
        // Parts drawn as one picture are of the body if any of them is.
        if name.contains('+') {
            let mut parts = name.split('+').map(Self::of);
            let first = parts.next().unwrap_or(Self::Body);
            return std::iter::once(first).chain(parts).find(|kind| kind.is_outline()).unwrap_or(first);
        }
        let words = || name.split(|c: char| !c.is_ascii_alphabetic());
        let has = |list: &[&str]| words().any(|word| list.contains(&word));
        // What crackles over a limb is named for it (`arc_hand`).
        let first = words().find(|word| !word.is_empty() && *word != "overlay");
        if has(EFFECT_WORDS) || first.is_some_and(|word| MARK_WORDS.contains(&word)) {
            Self::Effect
        } else if has(&["wing", "wings", "membrane", "primaries", "coverts", "elytron"]) {
            Self::Wing
        } else if has(WORN_WORDS) {
            Self::Worn
        } else if has(FLESH_WORDS) {
            Self::Body
        } else if has(HELD_WORDS) {
            Self::Held
        } else if has(MARK_WORDS) {
            Self::Effect
        } else {
            Self::Body
        }
    }

    /// Is it inside the outline an aura follows?
    pub fn is_outline(self) -> bool {
        matches!(self, Self::Body | Self::Worn)
    }
}

/// Words of what is drawn of a move, a blow or a power, and not of a body.
const EFFECT_WORDS: &[&str] = &[
    "fx", "dust", "spark", "sparks", "sparkle", "sparkles", "trail", "smear", "slash", "swoosh", "swipe", "streak",
    "streaks", "burst", "flash", "glow", "glint", "notice", "halo", "aura", "fire", "flame", "hellfire", "lick", "ember",
    "ether", "smoke", "steam", "ghost", "shock", "impact", "speed", "ripple", "bubble", "bubbles", "orb", "portal",
    "sliver", "ssj", "spirit", "mote", "wisp", "blast", "swirl", "exhaust", "wake", "thud", "blur", "bloom",
    "ward", "howl", "leash", "struck",
];

/// Words that are an effect's unless the name is of a part of the body
/// (`neck_ring`).
const MARK_WORDS: &[&str] = &[
    "arc", "ring", "line", "lines", "star", "stars", "catch", "catches", "breaks", "field", "wash", "kindle", "surge",
    "swing", "dirt", "grit", "hit", "cuts",
];

const WORN_WORDS: &[&str] = &[
    "belt", "skirt", "outer", "legwear", "footwear", "hat", "scarf", "cap", "glasses", "collar", "necklace", "cuff",
    "helmet", "coat", "mantle", "sleeve", "crown", "visor", "cape", "vest", "armor", "pauldron", "hood", "cloak", "sash",
    "suspenders", "armband", "headscarf", "beret", "apron", "waistcoat", "bracer", "robe", "goggles", "poncho", "shawl",
    "jacket", "cardigan", "gown", "tabard", "scabbard", "holster", "quiver", "satchel", "pouch",
];

/// A part named for the body it is on is of the body, whatever else the name
/// says (`hand_grip`, `shoulder_blade`).
const FLESH_WORDS: &[&str] = &[
    "head", "face", "neck", "torso", "body", "pelvis", "arm", "forearm", "hand", "leg", "thigh", "shin", "foot", "tail",
    "ear", "eye", "eyes", "hair", "horn", "jaw", "skull", "paw", "hoof", "claw", "shoulder", "chest",
];

const HELD_WORDS: &[&str] = &[
    "weapon", "sword", "blade", "saber", "shield", "staff", "kanabo", "wrench", "club", "guitar", "keytar", "bass", "baton",
    "pistol", "gun", "nozzle", "muzzle", "arrow", "nocked", "axe", "spear", "lance", "stick", "cane", "whip",
    "cleaver", "trumpet", "book", "held", "offhand", "hilt", "prop", "tool", "bat", "hammer", "scythe",
];

/// What a track's name says it is, for the sampling operators that join or
/// move draws by role ([`RiggedSpriteAsset::legs_under`],
/// [`RiggedSpriteAsset::face_as`], [`RiggedSpriteAsset::layer_over`],
/// [`RiggedSpriteAsset::head_turned_as`]). Each bit is one of the name
/// predicates above, applied once to the name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TrackRoles(u16);

impl TrackRoles {
    const LOWER_BODY: u16 = 1 << 0;
    const HIP: u16 = 1 << 1;
    const EXPRESSION: u16 = 1 << 2;
    const LAYER_ANCHOR: u16 = 1 << 3;
    const BEHIND: u16 = 1 << 4;
    const HEAD: u16 = 1 << 5;
    const HEAD_PIVOT: u16 = 1 << 6;
    /// Not of the body: see [`TrackKind`].
    const LOOSE: u16 = 1 << 7;

    fn of(name: &str, head: bool) -> Self {
        let mut bits = 0;
        for (role, holds) in [
            (Self::LOWER_BODY, is_lower_body_track(name)),
            (Self::HIP, is_hip_track(name)),
            (Self::EXPRESSION, is_expression_track(name)),
            (Self::LAYER_ANCHOR, is_layer_anchor_track(name)),
            (Self::BEHIND, name.split(['_', ':', '~']).any(|word| word == "behind")),
            (Self::HEAD, head),
            (Self::HEAD_PIVOT, head && is_head_pivot_track(name)),
            (Self::LOOSE, !TrackKind::of(name).is_outline()),
        ] {
            if holds {
                bits |= role;
            }
        }
        Self(bits)
    }

    fn of_all(tracks: &[String], heads: &BTreeSet<String>) -> Arc<[Self]> {
        tracks.iter().map(|name| {
            Self::of(name, if heads.is_empty() { is_head_track(name) } else { heads.contains(name) })
        }).collect()
    }
}

/// The four corners of a part's quad, from its pivot.
fn part_corners(part: &RigPart) -> [Vec2; 4] {
    [Vec2::ZERO, Vec2::new(part.size.x, 0.0), Vec2::new(0.0, part.size.y), part.size].map(|corner| corner - part.pivot)
}

/// How far past a `frame_size` frame (feet at `feet_pixel`) one draw of
/// `part` reaches: its quad, turned and scaled about its pivot and placed at
/// the draw, against the frame's four sides. Negative when the quad is inside
/// the frame: its distance from the nearest side.
fn draw_overhang(part: &RigPart, draw: &PartDraw, frame_size: Vec2, feet_pixel: Vec2) -> f32 {
    let (c, s) = (draw.rotation.cos(), draw.rotation.sin());
    let mut overhang = f32::NEG_INFINITY;
    for corner in part_corners(part) {
        let local = corner * draw.scale;
        // Clockwise with +y down, as the draw turns it.
        let at = feet_pixel + draw.at + Vec2::new(c * local.x - s * local.y, s * local.x + c * local.y);
        overhang = overhang.max(-at.x).max(-at.y).max(at.x - frame_size.x).max(at.y - frame_size.y);
    }
    overhang
}

/// How far past a `frame_size` frame (feet at `feet_pixel`) any of `draws`
/// reaches; `0` when every draw stays inside.
fn art_overhang(parts: &[RigPart], draws: &[PartDraw], frame_size: Vec2, feet_pixel: Vec2) -> f32 {
    draws
        .iter()
        .filter_map(|draw| Some(draw_overhang(parts.get(usize::from(draw.part))?, draw, frame_size, feet_pixel)))
        .fold(0.0, f32::max)
}

/// Interpolate the transform along the shorter turn.
/// The bounds use this same path in transform phase.
fn tween_pose(draw: &PartDraw, target: &PartDraw, t: f32) -> PartDraw {
    PartDraw {
        at: draw.at.lerp(target.at, t),
        scale: draw.scale.lerp(target.scale, t),
        rotation: draw.rotation + shorter_turn(draw.rotation, target.rotation) * t,
        ..*draw
    }
}

/// Draw `onto` (a new pose's draws) `t` (0..1) of the way from `from` (the
/// pose drawn before the change), POSE-CONTINUITY's clip blend: each draw
/// whose track `from` also draws starts at that draw's place, scale and angle
/// and moves to its own. It keeps its own part and colour, so the new pose's
/// pictures slide into place rather than the old ones lingering. A draw of a
/// track `from` does not draw appears where it is.
///
/// ⛔ A TURN DOES NOT BLEND. When most of the tracks both poses draw change
/// hand (an unmirrored row into a mirrored one: walking left into
/// `turnaround`, idle into `turnaround~mirrored`), the change is a turn and
/// the new pose is drawn as it is: the turn clip draws the turning. Slid,
/// Scout's side-on arms crossed his chest on their way to a front view's
/// sides, and lerped, every part's scale passed through zero and his body
/// folded to a sliver (17-19 of his 21 tracks change hand, measured
/// 2026-12-05). A lone draw that changes hand (a hand drawn mirrored) holds
/// its own place, as the frame tween holds it: it is another picture.
pub fn blend_from(from: &[PartDraw], t: f32, onto: &mut [PartDraw]) {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 || blend_is_a_turn(from, onto) {
        return;
    }
    for draw in onto.iter_mut() {
        let Some(track) = draw.track else { continue };
        let Some(before) = from.iter().find(|before| before.track == Some(track)) else {
            continue;
        };
        if changes_hand(before, draw) {
            continue;
        }
        draw.at = before.at.lerp(draw.at, t);
        draw.scale = before.scale.lerp(draw.scale, t);
        draw.rotation = before.rotation + shorter_turn(before.rotation, draw.rotation) * t;
    }
}

/// A draw of one track drawn in the other hand: its scale changes sign.
fn changes_hand(before: &PartDraw, draw: &PartDraw) -> bool {
    !(before.scale * draw.scale).cmpgt(Vec2::ZERO).all()
}

/// A clip blend that turns the body: more than half the tracks both poses
/// draw change hand ([`blend_from`]).
pub fn blend_is_a_turn(from: &[PartDraw], onto: &[PartDraw]) -> bool {
    let (mut shared, mut turned) = (0usize, 0usize);
    for draw in onto {
        let Some(track) = draw.track else { continue };
        let Some(before) = from.iter().find(|before| before.track == Some(track)) else {
            continue;
        };
        shared += 1;
        turned += usize::from(changes_hand(before, draw));
    }
    turned * 2 > shared
}

/// The turn from angle `from` to angle `to` the shorter way, in `[-PI, PI)`.
fn shorter_turn(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The draw of the next frame that `draw` tweens to: the draw of its track,
/// when it has the same picture or the source gives the track a stable
/// pose. A draw holds if the scale changes sign.
///
/// A part shared with its own mirror (`scale` -1 on an axis) that flips from
/// one frame to the next is another picture: lerped, its scale passed through
/// zero and the limb folded flat half way (33 walk and run clips, measured
/// by the renderer's in-between oracle on 2026-11-19).
fn tween_target_index(parts: &[RigPart], draw: &PartDraw, following: &[PartDraw], pose_tracks: &BTreeSet<u16>) -> Option<usize> {
    let track = draw.track?;
    following
        .iter()
        .position(|next| next.track == Some(track))
        .filter(|index| {
            let next = &following[*index];
            let unflipped = (draw.scale * next.scale).cmpgt(Vec2::ZERO).all();
            unflipped && (next.part == draw.part || pose_tracks.contains(&track) || same_picture_redrawn(parts, draw, next))
        })
}

/// Two parts within a pixel of one size, drawn at one angle and one scale,
/// a step apart no longer than the picture: one picture rasterized again as
/// it moves (the giant's 63 px hoof as it lifts, 20-26 px a frame). The draw
/// moves to the next one's place, keeping its own part until the frame
/// changes; held still, the hoof moved its whole step at once every 0.08 s.
///
/// A part change that turns or flips (a hand drawn mirrored) is another
/// picture. A step longer than the picture is a cut, not a motion: an 8 px
/// swim bubble that starts again 38 px below, a ring node that goes round
/// behind. Both hold.
fn same_picture_redrawn(parts: &[RigPart], a: &PartDraw, b: &PartDraw) -> bool {
    const EPSILON: f32 = 1.0e-4;
    let (Some(pa), Some(pb)) = (parts.get(usize::from(a.part)), parts.get(usize::from(b.part))) else {
        return false;
    };
    (pa.size - pb.size).abs().max_element() <= 1.0
        && shorter_turn(a.rotation, b.rotation).abs() <= EPSILON
        && (a.scale - b.scale).abs().max_element() <= EPSILON
        && a.at.distance(b.at) <= (pa.size * a.scale.abs()).max_element()
}

/// Maximum error of a sampled motion bound, in sheet pixels.
const TWEEN_ENVELOPE_SLACK_PX: f32 = 0.25;

/// Maximum number of motion intervals. The error bound increases when this
/// limit applies, so the envelope remains conservative.
const TWEEN_ENVELOPE_MOST_SEGMENTS: usize = 2048;

/// How far past the frame the IN-BETWEENS of the tweened clips reach: every
/// draw that [`RiggedSpriteAsset::tween_into`] moves, at every `t`.
///
/// A corner follows `at(t) + turn(t) * (scale(t) * corner)`. Translation and
/// scale are linear. Its acceleration is bounded by
/// `turn² * max(|scaled0|, |scaled1|) + 2 * |turn| * |scaled1 - scaled0|`.
/// The distance from the chord of an interval of length `h` is at most
/// `acceleration * h² / 8`. The chord stays within its endpoints' bounds.
/// Thus translation needs no samples, and rotation needs samples only when
/// the whole interval's bound exceeds the current envelope.
fn tween_overhang(
    parts: &[RigPart],
    draws: &[PartDraw],
    clips: &BTreeMap<String, RigSpriteClip>,
    tween_targets: &[Option<std::num::NonZeroU32>],
    frame_size: Vec2,
    feet_pixel: Vec2,
) -> f32 {
    let mut overhang = 0.0_f32;
    for clip in clips.values().filter(|clip| clip.tween != ClipTween::Step) {
        for index in 0..clip.frames.len() {
            let (start, len) = clip.frames[index];
            for at in start as usize..(start + len) as usize {
                let draw = &draws[at];
                let (Some(target), Some(part)) = (tween_targets[at].map(|index| &draws[index.get() as usize - 1]), parts.get(usize::from(draw.part))) else {
                    continue;
                };
                let turn = shorter_turn(draw.rotation, target.rotation).abs();
                let acceleration = part_corners(part)
                    .into_iter()
                    .map(|corner| {
                        let (from, to) = (corner * draw.scale, corner * target.scale);
                        turn * turn * from.length().max(to.length()) + 2.0 * turn * from.distance(to)
                    })
                    .fold(0.0, f32::max);
                let endpoints = draw_overhang(part, draw, frame_size, feet_pixel)
                    .max(draw_overhang(part, target, frame_size, feet_pixel));
                let error = acceleration / 8.0;
                if endpoints + error <= overhang {
                    continue;
                }
                let segments = ((error / TWEEN_ENVELOPE_SLACK_PX).sqrt().ceil() as usize)
                    .clamp(1, TWEEN_ENVELOPE_MOST_SEGMENTS);
                let slack = error / (segments as f32 * segments as f32);
                let mut reach = endpoints;
                for step in 1..segments {
                    let between = tween_pose(draw, target, step as f32 / segments as f32);
                    reach = reach.max(draw_overhang(part, &between, frame_size, feet_pixel));
                }
                overhang = overhang.max(reach + slack);
            }
        }
    }
    overhang
}

/// Why a published flipbook was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RiggedSpriteError {
    Parse(String),
    Landmarks(String),
    Hierarchy(String),
    Tween(String),
    Paint(String),
    /// A look with no base table, or one that does not fit its base.
    Look(String),
    Schema { found: u32 },
    MissingPage { part: usize, page: u16 },
    MissingPart { clip: String, frame: usize, part: u16 },
    MissingTrack { clip: String, frame: usize, track: u16 },
    EmptyClip(String),
    /// A clip's frame opacities that are not one per frame.
    FrameOpacityCount { clip: String, opacities: usize, frames: usize },
    TierMismatch {
        tier: &'static str,
        parts: usize,
        expected: usize,
    },
    TierPartMismatch { tier: &'static str, part: usize, found: String, expected: String },
    /// A row stated as a part clip and as a baked clip.
    TwoRealizations(String),
    /// A sheet row that the flipbook states as neither a part clip nor a baked
    /// clip.
    Unrealized(String),
    /// A clip for a row that the sheet does not have.
    UnknownRow(String),
}

/// How a body draws one row of its sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipRealization {
    /// From parts, with the flipbook's draws.
    Parts,
    /// From the baked sheet frame.
    Baked,
}

impl std::fmt::Display for RiggedSpriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Landmarks(error) => write!(f, "invalid landmarks: {error}"),
            Self::Hierarchy(error) => write!(f, "invalid part hierarchy: {error}"),
            Self::Tween(error) => write!(f, "invalid clip tween: {error}"),
            Self::Paint(error) => write!(f, "invalid paint: {error}"),
            Self::Look(error) => write!(f, "invalid look: {error}"),
            Self::Parse(error) => write!(f, "does not parse: {error}"),
            Self::Schema { found } => write!(
                f,
                "is schema {found}; this build reads schemas 1 to {PART_FLIPBOOK_SCHEMA_VERSION}"
            ),
            Self::MissingPage { part, page } => write!(f, "part {part} is on page {page}, which it does not list"),
            Self::MissingPart { clip, frame, part } => {
                write!(f, "`{clip}` frame {frame} draws part {part}, which it does not have")
            }
            Self::MissingTrack { clip, frame, track } => {
                write!(f, "`{clip}` frame {frame} names track {track}, which it does not list")
            }
            Self::EmptyClip(clip) => write!(f, "`{clip}` has no frames"),
            Self::FrameOpacityCount { clip, opacities, frames } => {
                write!(f, "`{clip}` has {opacities} frame opacities for {frames} frames")
            }
            Self::TierMismatch { tier, parts, expected } => write!(
                f,
                "has {parts} parts in its `{tier}` tier table and {expected} at full resolution"
            ),
            Self::TierPartMismatch { tier, part, found, expected } => write!(
                f,
                "has `{found}` at part {part} in its `{tier}` tier table and `{expected}` at full resolution"
            ),
            Self::TwoRealizations(row) => write!(f, "states `{row}` as a part clip and as a baked clip"),
            Self::Unrealized(row) => write!(f, "states the sheet row `{row}` as neither a part clip nor a baked clip"),
            Self::UnknownRow(row) => write!(f, "has a clip `{row}`, which is not a row of its sheet"),
        }
    }
}

impl std::error::Error for RiggedSpriteError {}








impl RiggedSpriteAsset {
    /// Parse and check a published `<target>_parts.ron`.
    pub fn from_published_ron(text: &str) -> Result<Self, RiggedSpriteError> {
        // A schema-2 draw writes `track: 3`, not `track: Some(3)`.
        let published = ambition_sprite_part_format::read_ron(text)
            .map_err(|error| RiggedSpriteError::Parse(error.to_string()))?;
        Self::from_published(published)
    }

    /// Decode and check a published table as `build.rs` embeds it: the RON
    /// read once at build time and written as bincode of the same schema
    /// (`published.rs`).
    ///
    /// ⭐ The game decodes, it does not parse: the 143 RON tables took 870 ms
    /// to parse (robot v3's 67 ms), all of it on the main thread the first
    /// time each sheet realized, so entering the hall of characters stalled
    /// for frames (2026-10-04, `examples/measure_part_table_parse.rs`).
    pub fn from_published_bytes(bytes: &[u8]) -> Result<Self, RiggedSpriteError> {
        let published: Published = bincode::deserialize(bytes).map_err(|error| RiggedSpriteError::Parse(error.to_string()))?;
        Self::from_published(published)
    }

    /// Check a full table. Refuse a look that is not joined with its base
    /// ([`Published::over`]).
    pub(crate) fn from_published(published: Published) -> Result<Self, RiggedSpriteError> {
        if let Some(base) = published.base() {
            return Err(RiggedSpriteError::Look(format!("the table needs its base `{base}`")));
        }
        if !(1..=PART_FLIPBOOK_SCHEMA_VERSION).contains(&published.schema_version) {
            return Err(RiggedSpriteError::Schema {
                found: published.schema_version,
            });
        }
        published.validate_landmarks().map_err(RiggedSpriteError::Landmarks)?;
        published.validate_tweens().map_err(RiggedSpriteError::Tween)?;
        published.validate_paint().map_err(RiggedSpriteError::Paint)?;
        let hierarchy = Arc::new(Hierarchy::new(published.validate_hierarchy().map_err(RiggedSpriteError::Hierarchy)?, published.tracks.len()));
        let pose_tracks = published.pose_track_ids().map_err(RiggedSpriteError::Hierarchy)?;
        let parts = published
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                if usize::from(part.page) >= published.pages.len() {
                    return Err(RiggedSpriteError::MissingPage {
                        part: index,
                        page: part.page,
                    });
                }
                let (x, y, w, h) = part.rect;
                // A tier table's rect and pivot are in its own texels.
                let scale = published.texel_scale;
                let place = |(page, (x, y, w, h)): (u16, (u32, u32, u32, u32))| PartMask { page, rect: URect::new(x, y, x + w, y + h) };
                let [mask, more_mask] = u16::try_from(index).ok().and_then(|index| published.recoloured.get(&index))
                    .map_or([part.mask, None], |painted| painted.masks);
                Ok(RigPart {
                    page: part.page,
                    rect: URect::new(x, y, x + w, y + h),
                    pivot: Vec2::new(part.pivot.0, part.pivot.1) / scale,
                    size: Vec2::new(w as f32, h as f32) / scale,
                    mask: mask.map(place),
                    more_mask: more_mask.map(place),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let baked_clips: BTreeSet<String> = published.baked_clips.into_iter().collect();
        if let Some(row) = baked_clips.iter().find(|row| published.clips.contains_key(*row)) {
            return Err(RiggedSpriteError::TwoRealizations(row.clone()));
        }
        let mut draws = Vec::new();
        let mut clips = BTreeMap::new();
        let mut max_draws = 0;
        for (name, clip) in published.clips {
            if clip.frames.is_empty() {
                return Err(RiggedSpriteError::EmptyClip(name));
            }
            if !clip.frame_opacity.is_empty() && clip.frame_opacity.len() != clip.frames.len() {
                return Err(RiggedSpriteError::FrameOpacityCount {
                    clip: name,
                    opacities: clip.frame_opacity.len(),
                    frames: clip.frames.len(),
                });
            }
            let mut frames = Vec::with_capacity(clip.frames.len());
            for (frame_index, frame) in clip.frames.iter().enumerate() {
                let start = draws.len() as u32;
                for draw in frame {
                    if usize::from(draw.part) >= parts.len() {
                        return Err(RiggedSpriteError::MissingPart {
                            clip: name,
                            frame: frame_index,
                            part: draw.part,
                        });
                    }
                    if let Some(track) = draw.track.filter(|track| usize::from(*track) >= published.tracks.len()) {
                        return Err(RiggedSpriteError::MissingTrack {
                            clip: name,
                            frame: frame_index,
                            track,
                        });
                    }
                    draws.push(PartDraw {
                        at: Vec2::new(draw.at.0, draw.at.1),
                        scale: Vec2::new(draw.scale.0, draw.scale.1),
                        rotation: draw.rotation,
                        part: draw.part,
                        track: draw.track,
                        pose_parent: draw.parent.and_then(|id| std::num::NonZeroU16::new(id + 1)),
                        color: PartDraw::pack_color(
                            draw.tint.map_or(Vec3::ONE, |(r, g, b)| Vec3::new(r, g, b)),
                            draw.opacity,
                        ),
                    });
                }
                max_draws = max_draws.max(frame.len());
                frames.push((start, frame.len() as u32));
            }
            clips.insert(
                name,
                RigSpriteClip {
                    frame_duration_s: clip.frame_duration_s,
                    tween: clip.tween,
                    frames,
                    frame_opacity: clip.frame_opacity.iter().map(|v| v.clamp(0.0, 1.0)).collect(),
                    draws_body_whole: false,
                },
            );
        }
        // The body's parts are the tracks the first `idle` frame draws.
        let key = |draw: &PartDraw| draw.track.unwrap_or(draw.part);
        let body: BTreeSet<u16> = clips
            .get("idle")
            .map(|idle: &RigSpriteClip| {
                let (start, len) = idle.frames[0];
                draws[start as usize..(start + len) as usize].iter().map(key).collect()
            })
            .unwrap_or_default();
        for clip in clips.values_mut() {
            clip.draws_body_whole = clip.frame_opacity.iter().all(|opacity| *opacity >= 1.0)
                && clip.frames.iter().all(|(start, len)| {
                    draws[*start as usize..(*start + *len) as usize]
                        .iter()
                        .all(|draw| draw.color[3] >= 254 || !body.contains(&key(draw)))
                });
        }
        let mut tween_targets = vec![None; draws.len()];
        for clip in clips.values().filter(|clip| clip.tween != ClipTween::Step) {
            for (index, &(start, len)) in clip.frames.iter().enumerate() {
                let (next, next_len) = clip.frames[(index + 1) % clip.frames.len()];
                let following = &draws[next as usize..(next + next_len) as usize];
                for at in start as usize..(start + len) as usize {
                    tween_targets[at] = tween_target_index(&parts, &draws[at], following, &pose_tracks)
                        .and_then(|index| std::num::NonZeroU32::new(next + index as u32 + 1));
                }
            }
        }
        let mut track_order = vec![(u16::MAX, 0u16); draws.len()];
        for clip in clips.values() {
            for &(start, len) in &clip.frames {
                let frame = &mut track_order[start as usize..(start + len) as usize];
                for (offset, slot) in frame.iter_mut().enumerate() {
                    *slot = (draws[start as usize + offset].track.unwrap_or(u16::MAX), offset as u16);
                }
                frame.sort_unstable();
            }
        }
        let frame_size = UVec2::new(published.frame_size.0, published.frame_size.1);
        let feet_pixel = Vec2::new(published.feet_pixel.0, published.feet_pixel.1);
        let mut art_overhang = art_overhang(&parts, &draws, frame_size.as_vec2(), feet_pixel)
            .max(tween_overhang(&parts, &draws, &clips, &tween_targets, frame_size.as_vec2(), feet_pixel));
        if !hierarchy.is_empty() {
            for clip in clips.values().filter(|clip| clip.tween != ClipTween::Step) {
                for (i, &(start, len)) in clip.frames.iter().enumerate() {
                    let (next, count) = clip.frames[(i + 1) % clip.frames.len()];
                    let range = start as usize..(start + len) as usize;
                    art_overhang = art_overhang.max(hierarchy.overhang(&parts, &draws[range.clone()],
                        &draws[next as usize..(next + count) as usize], &tween_targets[range], &draws,
                        frame_size.as_vec2(), feet_pixel));
                }
            }
        }
        Ok(Self {
            target: published.target,
            texel_scale: published.texel_scale,
            pages: published.pages,
            frame_size,
            feet_pixel,
            art_overhang,
            placement: published.placement,
            realize: published.realize,
            parts,
            part_names: published.parts.into_iter().map(|part| part.name).collect(),
            paints: Arc::new(published.paints.iter().map(|(track, [a, b, c])| {
                let none = (0.0, 0.0, 0.0);
                (*track, [*a, *b, *c, none, none, none].map(Vec3::from))
            }).collect()),
            recoloured: Arc::new(published.recoloured.iter().map(|(part, painted)| (*part, painted.change.map(Vec3::from))).collect()),
            wound_tracks: (0..published.tracks.len()).filter(|i| is_wound_track(&published.tracks[*i])).map(|i| i as u16).collect(),
            track_roles: TrackRoles::of_all(&published.tracks, &published.head_tracks),
            authored_head: !published.head_tracks.is_empty(),
            hierarchy,
            tracks: published.tracks,
            clips: Arc::new(clips),
            baked_clips: Arc::new(baked_clips),
            draws: draws.into(),
            tween_targets: tween_targets.into(),
            track_order: track_order.into(),
            max_draws,
        })
    }

    /// Check that this flipbook states every row of its sheet, and only those:
    /// each of `rows` is a part clip or a baked clip, and each clip is one of
    /// `rows`.
    pub fn check_rows<'a>(&self, rows: impl IntoIterator<Item = &'a str>) -> Result<(), RiggedSpriteError> {
        let rows: BTreeSet<&str> = rows.into_iter().collect();
        if let Some(row) = rows.iter().find(|row| self.realization(row).is_none()) {
            return Err(RiggedSpriteError::Unrealized((*row).to_owned()));
        }
        let stated = self.clips.keys().chain(self.baked_clips.iter());
        if let Some(row) = stated.into_iter().find(|row| !rows.contains(row.as_str())) {
            return Err(RiggedSpriteError::UnknownRow(row.clone()));
        }
        Ok(())
    }

    /// How a body draws `row`, or `None` when the flipbook does not state it.
    pub fn realization(&self, row: &str) -> Option<ClipRealization> {
        if self.clips.contains_key(row) {
            Some(ClipRealization::Parts)
        } else if self.baked_clips.contains(row) {
            Some(ClipRealization::Baked)
        } else {
            None
        }
    }

    pub fn baked_clip_names(&self) -> impl Iterator<Item = &str> {
        self.baked_clips.iter().map(String::as_str)
    }

    /// The table admitted with this sprite generation. Reading a realization
    /// does not decode metadata or read its source files.
    pub fn baked(content: &crate::SpriteContent, target: &str) -> Option<Self> {
        let target = crate::shared_baked_sheet_registry(content).canonical_key(target).unwrap_or(target);
        crate::baked_sheet_rons::current(content).part_tables().decoded(target).map(|mut asset| {
            asset.target = target.to_owned();
            asset.pages = asset.pages.iter().map(|page| crate::library::image_in(target, page)).collect();
            asset
        })
    }

    /// The flipbook for `tier`: the published draws, drawn from the tier's
    /// atlas pages. A tier table publishes its parts and pages alone (its
    /// clips are empty: draws have no tier). The tier keeps the full table's
    /// part count and label order. Returns `None` if the tier has no table.
    ///
    /// Each part keeps its full-resolution size and pivot, so a body draws the
    /// same size at every tier: the tier table's own sizes are rounded.
    pub fn for_tier(&self, content: &crate::SpriteContent, tier: ambition_persistence::settings::TextureResolutionScale) -> Option<Result<Self, RiggedSpriteError>> {
        let Some(suffix) = tier.asset_id_suffix() else {
            return Some(Ok(self.clone()));
        };
        let tiered = crate::baked_sheet_rons::current(content).part_tables()
            .decoded(&format!("{}.{suffix}", self.target))?;
        if tiered.parts.len() != self.parts.len() {
            return Some(Err(RiggedSpriteError::TierMismatch {
                tier: suffix,
                parts: tiered.parts.len(),
                expected: self.parts.len(),
            }));
        }
        if let Some((part, (expected, found))) = self.part_names.iter().zip(tiered.part_names.iter())
            .enumerate().find(|(_, (expected, found))| expected != found)
        {
            return Some(Err(RiggedSpriteError::TierPartMismatch {
                tier: suffix, part, found: found.clone(), expected: expected.clone(),
            }));
        }
        let parts = tiered
            .parts
            .iter()
            .zip(&self.parts)
            .map(|(tier_part, full)| RigPart {
                page: tier_part.page,
                rect: tier_part.rect,
                mask: tier_part.mask,
                more_mask: tier_part.more_mask,
                ..*full
            })
            .collect();
        let tier_target = ambition_asset_manager::platformer_assets::scaled_logical_asset_path(
            "sprites",
            tier.tier_name(),
            &self.target,
        );
        let source = tier_target.as_deref().unwrap_or(&self.target);
        Some(Ok(Self {
            texel_scale: tiered.texel_scale,
            pages: tiered.pages.iter().map(|page| crate::library::image_in(source, page)).collect(),
            parts,
            ..self.clone()
        }))
    }

    /// The mask and the colours of `draw`, when its part takes its colours from
    /// this character. `None` for a part that is drawn as it is painted.
    pub fn paint(&self, draw: &PartDraw) -> Option<DrawPaint<'_>> {
        let part = self.parts.get(usize::from(draw.part))?;
        let mask = part.mask?;
        let colours = self.recoloured.get(&draw.part).or_else(|| self.paints.get(&draw.track?))?;
        Some(DrawPaint { mask, more_mask: part.more_mask, colours })
    }

    /// The parts on `page`, in part order: the atlas layout of that page.
    pub fn parts_on_page(&self, page: u16) -> impl Iterator<Item = (usize, &RigPart)> {
        self.parts.iter().enumerate().filter(move |(_, part)| part.page == page)
    }

    pub fn clip(&self, row: &str) -> Option<&RigSpriteClip> {
        self.clips.get(row)
    }

    pub fn clip_names(&self) -> impl Iterator<Item = &str> {
        self.clips.keys().map(String::as_str)
    }

    /// Frame `index` of `row`, in draw order, or `None` when `row` is not a
    /// part clip. An index past the end holds the last frame, as a one-shot row
    /// does.
    pub fn frame(&self, row: &str, index: usize) -> Option<&[PartDraw]> {
        let (start, len) = self.frame_span(row, index)?;
        Some(&self.draws[start as usize..(start + len) as usize])
    }

    /// The published frame when playback and wounds leave its draws unchanged.
    pub fn shared_stepped_frame(&self, row: &str, index: usize, phase: f32) -> Option<SharedPartFrame> {
        let clip = self.clips.get(row)?;
        if self.wound_tracks.is_empty() && (clip.tween == ClipTween::Step || phase <= 0.0) {
            let span = clip.frames[index.min(clip.frames.len() - 1)];
            return Some(SharedPartFrame { draws: self.draws.clone(), span });
        }
        None
    }

    /// Where frame `index` of `row` lies in `draws`: (start, length).
    fn frame_span(&self, row: &str, index: usize) -> Option<(u32, u32)> {
        let clip = self.clips.get(row)?;
        Some(clip.frames[index.min(clip.frames.len() - 1)])
    }

    /// The offset in the frame at `span` of its first draw on `track`: the
    /// draw a scan of the frame for that track finds first.
    fn first_on_track(&self, (start, len): (u32, u32), track: u16) -> Option<usize> {
        let order = &self.track_order[start as usize..(start + len) as usize];
        let at = order.partition_point(|(known, _)| *known < track);
        order.get(at).filter(|(known, _)| *known == track).map(|(_, offset)| usize::from(*offset))
    }

    /// Frame `index` of `row` drawn `t` (0..1) of the way to the next frame,
    /// into `out`. `None` when `row` is not a part clip.
    ///
    /// THE RULE (the renderer's `part_flipbook.tween_draws` is its oracle and
    /// states it the same way): a clip that steps, or `t <= 0`, is the frame
    /// itself. Otherwise the current frame's draws, in its order; a draw whose
    /// track is in the next frame (the first after the last: a tweened clip
    /// loops) WITH THE SAME PART, or with the same picture redrawn (a part
    /// within a pixel of its size, at its angle and scale, no further than its
    /// own size away), interpolates its transform and keeps its own raster
    /// until the frame changes. Other draws hold their transform. A clip
    /// can ease the transform phase with SmoothPose. Opacity and tint use
    /// the linear phase. A pose track can move with a different raster at the
    /// next key. An authored hierarchy instead moves the pivots and
    /// angles in parent coordinates, even when a track changes its raster.
    /// Raster selection and opacity still follow the rules above.
    /// The frame's opacity is the current frame's ([`Self::frame_opacity`]).
    pub fn tween_into(&self, row: &str, index: usize, t: f32, out: &mut Vec<PartDraw>) -> Option<()> {
        let clip = self.clips.get(row)?;
        let index = index.min(clip.frames.len() - 1);
        let (start, len) = clip.frames[index];
        let current = &self.draws[start as usize..(start + len) as usize];
        out.clear();
        out.extend_from_slice(current);
        if clip.tween == ClipTween::Step || t <= 0.0 {
            return Some(());
        }
        let t = t.min(1.0);
        let pose_t = if clip.tween == ClipTween::SmoothPose { t * t * (3.0 - 2.0 * t) } else { t };
        for (draw, target) in out.iter_mut().zip(&self.tween_targets[start as usize..(start + len) as usize]) {
            if let Some(target) = target {
                let target = &self.draws[target.get() as usize - 1];
                let opacity = draw.opacity() + (target.opacity() - draw.opacity()) * t;
                let color = PartDraw::pack_color(draw.tint().lerp(target.tint(), t), opacity);
                *draw = PartDraw { color, ..tween_pose(draw, target, pose_t) };
            }
        }
        if !self.hierarchy.is_empty() {
            let (next, count) = clip.frames[(index + 1) % clip.frames.len()];
            self.hierarchy.tween(current, &self.draws[next as usize..(next + count) as usize], pose_t, out);
        }
        Some(())
    }

    /// The published parent graph also governs blends between clips.
    /// Unrelated tracks retain the existing independent blend.
    pub fn blend_from(&self, from: &[PartDraw], t: f32, onto: &mut [PartDraw]) {
        let t = t.clamp(0.0, 1.0);
        if t >= 1.0 || blend_is_a_turn(from, onto) { return; }
        if self.hierarchy.is_empty() {
            blend_from(from, t, onto);
        } else {
            self.hierarchy.blend(from, t, onto);
        }
    }

    pub fn has_part_hierarchy(&self) -> bool {
        !self.hierarchy.is_empty()
    }

    /// Put the LEGS of another row under the draws in `out` (a frame of a row
    /// that is the picture of the upper body: [`Self::tween_into`] made it).
    /// The legs are frame `index` of `legs_row`, `t` of the way to the next.
    ///
    /// THE RULE. A draw whose track is of the lower body (the hips and what is
    /// under them: [`is_lower_body_track`]) is the legs row's draw of that
    /// track. Each other draw is moved by what the hips moved between the two
    /// rows, so the body above the hips sits on the hips that walk. The order
    /// is the upper row's, with a legs draw in the place of the draw it
    /// replaced; a legs draw whose track the upper row does not draw goes
    /// behind them all.
    ///
    /// `false`, and `out` as it was, when the splice has no hold: `legs_row`
    /// is not a part clip, or one of the two frames draws no hips to line the
    /// rows up by.
    pub fn legs_under(&self, legs_row: &str, index: usize, t: f32, out: &mut Vec<PartDraw>, scratch: &mut Vec<PartDraw>) -> bool {
        // `scratch` is the legs frame's draws in the frame's order, so the
        // frame's correspondence index answers for it.
        let Some(span) = self.frame_span(legs_row, index) else {
            return false;
        };
        if self.tween_into(legs_row, index, t, scratch).is_none() {
            return false;
        }
        let lower = |draw: &PartDraw| self.draw_is(draw, TrackRoles::LOWER_BODY);
        let hips = |draws: &[PartDraw]| draws.iter().find(|draw| self.draw_is(draw, TrackRoles::HIP)).map(|draw| draw.at);
        let (Some(upper_hips), Some(legs_hips)) = (hips(out), hips(scratch)) else {
            return false;
        };
        let moved = legs_hips - upper_hips;
        let mut placed = vec![false; scratch.len()];
        out.retain_mut(|draw| {
            if !lower(draw) {
                draw.at += moved;
                return true;
            }
            match draw.track.and_then(|track| self.first_on_track(span, track)) {
                Some(found) => {
                    *draw = scratch[found];
                    placed[found] = true;
                    true
                }
                // The legs row does not draw this part of the legs.
                None => false,
            }
        });
        let behind: Vec<PartDraw> =
            scratch.iter().zip(&placed).filter(|(draw, placed)| !**placed && lower(draw)).map(|(draw, _)| *draw).collect();
        out.splice(0..0, behind);
        true
    }

    /// Whether any track of this flipbook is a face ([`is_expression_track`]):
    /// without one, [`Self::face_as`] has nothing to change.
    pub fn has_expression_tracks(&self) -> bool {
        self.track_roles.iter().any(|roles| roles.0 & TrackRoles::EXPRESSION != 0)
    }

    /// Give the face of the draws in `out` the expression of frame `index` of
    /// `row`, and keep their pose: a body hit mid-move winces in the pose it
    /// has, and does not jump to the pose of its `hit` row (Jon, 2026-10-24:
    /// "use part based rendering to only change some of the parts to a hurt
    /// expression, while letting the character retain its pose").
    ///
    /// THE RULE. Each draw of `out` on an expression track
    /// ([`is_expression_track`]) takes the part that the same track draws in
    /// that frame, and keeps its own place, turn, scale and colour. A track
    /// the frame does not draw is as it was, and so is every other draw.
    ///
    /// `false`, and `out` as it was, when `row` is not a part clip or the
    /// frame changes no draw of `out`.
    pub fn face_as(&self, row: &str, index: usize, out: &mut [PartDraw]) -> bool {
        let Some(span) = self.frame_span(row, index) else {
            return false;
        };
        let face = &self.draws[span.0 as usize..(span.0 + span.1) as usize];
        let expression = |draw: &PartDraw| self.draw_is(draw, TrackRoles::EXPRESSION);
        let mut changed = false;
        for draw in out.iter_mut().filter(|draw| expression(draw)) {
            if let Some(winced) = draw.track.and_then(|track| self.first_on_track(span, track)).map(|offset| &face[offset]) {
                changed |= draw.part != winced.part;
                draw.part = winced.part;
            }
        }
        changed
    }

    /// Let the face of the draws in `out` speak as frame `index` of `row` does:
    /// that frame's whole expression, moved with the head to where `out` draws it.
    ///
    /// A sheet can draw each mouth on a track of its own
    /// (`face_mouth__neutral__a`), so a face takes the place of the one of its
    /// feature ([`face_feature`]), and not only of its own track.
    ///
    /// `false`, and `out` as it was, when the two frames draw the head from
    /// different sides (another part), where the face would not sit on it.
    pub fn speak_as(&self, row: &str, index: usize, out: &mut Vec<PartDraw>) -> bool {
        let Some(face) = self.frame(row, index) else { return false };
        let head = |draws: &[PartDraw]| draws.iter().find(|draw| self.draw_is(draw, TrackRoles::HEAD_PIVOT) && !self.draw_is(draw, TrackRoles::EXPRESSION)).copied();
        let (Some(from), Some(to)) = (head(face), head(out)) else { return false };
        if from.part != to.part {
            return false;
        }
        let feature = |draw: &PartDraw| draw.track.and_then(|track| self.tracks.get(usize::from(track))).map(|name| face_feature(name));
        let turn = to.rotation - from.rotation;
        let (c, s) = (turn.cos(), turn.sin());
        let mut spoken: Vec<PartDraw> = face.iter().filter(|draw| self.draw_is(draw, TrackRoles::EXPRESSION)).map(|draw| {
            let off = draw.at - from.at;
            PartDraw { at: to.at + Vec2::new(c * off.x - s * off.y, s * off.x + c * off.y), rotation: draw.rotation + turn, ..*draw }
        }).collect();
        let mut last = None;
        for (place, draw) in out.iter_mut().enumerate().filter(|(_, draw)| self.draw_is(draw, TrackRoles::EXPRESSION)) {
            let same = spoken.iter().position(|new| new.track == draw.track)
                .or_else(|| spoken.iter().position(|new| feature(new) == feature(draw)));
            if let Some(same) = same {
                *draw = spoken.remove(same);
            }
            last = Some(place);
        }
        // A feature that the face at rest does not draw (an open mouth) goes over it.
        let over = last.or_else(|| out.iter().position(|draw| *draw == to)).map_or(out.len(), |place| place + 1);
        out.splice(over..over, spoken);
        true
    }

    /// Draw frame `index` of the layer row `row` over the draws in `out`: a
    /// ward that circles a body on a clock of its own, whatever row the body
    /// is drawn in.
    ///
    /// THE RULE. A layer row is authored about the body at rest (the first
    /// frame of its `idle` row). Each of its draws is moved by what the
    /// body's anchor ([`is_layer_anchor_track`]) moved between that rest frame
    /// and `out`, so the layer goes where the head goes. A draw on a track
    /// with the word `behind` in its name goes behind every draw of `out`, in
    /// its order; every other goes in front of them all.
    ///
    /// `mirrored`: the body is drawn mirrored. The layer is mirrored about
    /// the anchor first, so that drawn it is as authored about the turned
    /// head: a ring that circles one way goes on circling that way when the
    /// body turns round, and does not jump to its mirror image. (A part of
    /// it is drawn mirrored about its own axis; a ward's flames are.)
    ///
    /// `under`: how many draws of the layers put on before this one are
    /// behind the body (0 for the first). This layer's go over them.
    ///
    /// `false`, and `out` as it was, when `row` is not a part clip.
    pub fn layer_over(&self, row: &str, index: usize, mirrored: bool, under: &mut usize, out: &mut Vec<PartDraw>) -> bool {
        let Some(layer) = self.frame(row, index) else {
            return false;
        };
        let anchor = |draws: &[PartDraw]| draws.iter().find(|draw| self.draw_is(draw, TrackRoles::LAYER_ANCHOR)).map(|draw| draw.at);
        let now = anchor(out);
        let moved = match (now, self.frame("idle", 0).and_then(anchor)) {
            (Some(now), Some(rest)) => now - rest,
            _ => Vec2::ZERO,
        };
        let axis = now.map_or(0.0, |now| now.x);
        let behind = |draw: &PartDraw| self.draw_is(draw, TrackRoles::BEHIND);
        let placed = |draw: &PartDraw| {
            let at = draw.at + moved;
            match mirrored {
                true => PartDraw { at: Vec2::new(2.0 * axis - at.x, at.y), rotation: std::f32::consts::PI - draw.rotation, ..*draw },
                false => PartDraw { at, ..*draw },
            }
        };
        let back: Vec<PartDraw> = layer.iter().filter(|draw| behind(draw)).map(placed).collect();
        let at = (*under).min(out.len());
        *under = at + back.len();
        out.splice(at..at, back);
        out.extend(layer.iter().filter(|draw| !behind(draw)).map(placed));
        true
    }

    /// Show the wounds of the draws in `out` as much as the body is hurt:
    /// `wounds` is the share of its health it has lost (0 whole, 1 spent),
    /// and each draw on a wound track ([`is_wound_track`]) is drawn at that
    /// opacity, whatever opacity it was published at (a wound is published
    /// at none, so the baked frame is the body unhurt). Every other draw is as
    /// it was.
    pub fn wounded_by(&self, wounds: f32, out: &mut [PartDraw]) {
        if self.wound_tracks.is_empty() {
            return;
        }
        let wounds = wounds.clamp(0.0, 1.0);
        for draw in out.iter_mut().filter(|draw| draw.track.is_some_and(|track| self.wound_tracks.contains(&track))) {
            draw.color = PartDraw::pack_color(draw.tint(), wounds);
        }
    }

    /// Turn the head of the draws in `out` as `look_row` turns its head,
    /// `fraction` (0..1) of the way through its frames (tweened between two),
    /// against its first frame: the head of a body that looks up while it
    /// walks, drawn on the walk.
    ///
    /// THE RULE. The turn is the head's angle in `look_row` at `fraction` less
    /// its angle in the row's first frame. Each draw of the head
    /// turns with the parts on the head bone and its children
    /// about the pivot of the head's own draw in `out`, so the face stays on
    /// the head and the head on its neck. Every other draw is as it was.
    ///
    /// `false`, and `out` as it was, when `look_row` is not a part clip or one
    /// of the two draws no head.
    pub fn head_turned_as(&self, look_row: &str, fraction: f32, out: &mut [PartDraw]) -> bool {
        let Some(clip) = self.clips.get(look_row) else {
            return false;
        };
        let head_pivot = |draw: &&PartDraw| self.draw_is(draw, TrackRoles::HEAD_PIVOT);
        let Some(pivot) = out.iter().find(head_pivot).copied() else {
            return false;
        };
        let angle = |index: usize| {
            let frame = self.frame(look_row, index)?;
            frame
                .iter()
                .find(|draw| draw.track == pivot.track)
                .or_else(|| frame.iter().find(head_pivot))
                .map(|draw| draw.rotation)
        };
        let last = clip.frames.len().saturating_sub(1);
        let at = fraction.clamp(0.0, 1.0) * last as f32;
        let index = (at.floor() as usize).min(last);
        let (Some(level), Some(from), Some(to)) = (angle(0), angle(index), angle((index + 1).min(last))) else {
            return false;
        };
        let turn = shorter_turn(level, from + shorter_turn(from, to) * at.fract());
        let (c, s) = (turn.cos(), turn.sin());
        for draw in out.iter_mut().filter(|draw| self.draw_is(draw, TrackRoles::HEAD)) {
            // Clockwise with +y down, as a draw turns.
            let off = draw.at - pivot.at;
            draw.at = pivot.at + Vec2::new(c * off.x - s * off.y, s * off.x + c * off.y);
            draw.rotation += turn;
        }
        true
    }

    /// The opacity of frame `index` of `row` as one picture: its draws are
    /// composited, then the composite fades by this. `1` for an opaque clip and
    /// for a row that is not a part clip. An index past the end holds the last
    /// frame.
    pub fn frame_opacity(&self, row: &str, index: usize) -> f32 {
        self.clips
            .get(row)
            .and_then(|clip| clip.frame_opacity.get(index.min(clip.frames.len() - 1)))
            .copied()
            .unwrap_or(1.0)
    }

    /// Does `row` draw the body whole in each frame: no frame fades as one
    /// picture, and no part of the body fades on its own?
    ///
    /// The body's parts are the tracks the `idle` row draws (the parts
    /// themselves, in an untracked flipbook). An effect piece (a portal ring)
    /// is no part of the body, and it can fade.
    ///
    /// This is how a sheet says its blink rows are plain poses, with no new
    /// field: the engine's teleport warp ([`BodyWarp`]) takes apart a body
    /// that is drawn whole. A sheet that fades or takes apart its own body in
    /// those rows already has a blink, and a second one over it is wrong.
    ///
    /// Prepared with the flipbook from every frame of the clip (a frame the
    /// body never samples still decides it), so asking costs one lookup.
    pub fn row_draws_the_body_whole(&self, row: &str) -> bool {
        self.clips.get(row).is_some_and(|clip| clip.draws_body_whole)
    }

    /// The semantic name of each track a draw's `track` indexes (a rig part's
    /// name: `torso`, `near_arm`; `overlay:<layer>` for an effect layer).
    /// Whether `other` draws the same program: the same prepared draws and
    /// clips (a quality tier shares them through `for_tier`) and the same
    /// track names, which `with_tracks` can change apart from the draws. A
    /// part binding reads only these.
    pub fn same_program(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.draws, &other.draws) && Arc::ptr_eq(&self.clips, &other.clips) && self.tracks == other.tracks && self.track_roles == other.track_roles && self.hierarchy == other.hierarchy
    }

    pub fn tracks(&self) -> &[String] {
        &self.tracks
    }

    /// This flipbook with its tracks named `tracks`, and their roles read
    /// again from the new names.
    pub fn with_tracks(self, tracks: Vec<String>) -> Self {
        let track_roles = tracks.iter().enumerate().map(|(index, name)| {
            let head = if self.authored_head {
                self.track_roles.get(index).is_some_and(|roles| roles.0 & TrackRoles::HEAD != 0)
            } else {
                is_head_track(name)
            };
            TrackRoles::of(name, head)
        }).collect();
        Self { track_roles, tracks, ..self }
    }

    /// Is `draw` on a track whose name has `role`?
    fn draw_is(&self, draw: &PartDraw, role: u16) -> bool {
        draw.track
            .and_then(|track| self.track_roles.get(usize::from(track)))
            .is_some_and(|roles| roles.0 & role != 0)
    }

    /// Is `draw` inside the outline an aura follows: the body and what it
    /// wears ([`TrackKind::is_outline`])? A sheet with no track names is all
    /// outline.
    pub fn in_outline(&self, draw: &PartDraw) -> bool {
        !self.draw_is(draw, TrackRoles::LOOSE)
    }

    /// How far, in sheet pixels, `draws` reach past this flipbook's frame on
    /// their farthest side; `0` when every draw stays inside. The measure
    /// behind [`Self::art_overhang`], for draws that are not a published
    /// frame: a tween's in-between, parts placed by a [`PartPose`].
    pub fn reach_past_frame(&self, draws: &[PartDraw]) -> f32 {
        art_overhang(&self.parts, draws, self.frame_size.as_vec2(), self.feet_pixel)
    }

    /// The box, in frame pixels, that frame `index` of `row` draws in: the
    /// union of its parts' quads, turned and scaled as drawn. A part-drawn
    /// sheet has no trimmed frame rects, so this is its silhouette's extent.
    /// `None` when `row` is not a part clip or the frame draws nothing.
    pub fn frame_extent(&self, row: &str, index: usize) -> Option<bevy::math::Rect> {
        self.draw_extent(self.frame(row, index)?)
    }

    /// The box of already sampled draws, in pixels from the frame's top left.
    pub fn draw_extent(&self, draws: &[PartDraw]) -> Option<bevy::math::Rect> {
        let mut extent: Option<bevy::math::Rect> = None;
        for draw in draws {
            let Some(part) = self.parts.get(usize::from(draw.part)) else { continue };
            let (c, s) = (draw.rotation.cos(), draw.rotation.sin());
            for corner in part_corners(part) {
                let local = corner * draw.scale;
                let at = self.feet_pixel + draw.at + Vec2::new(c * local.x - s * local.y, s * local.x + c * local.y);
                extent = Some(match extent {
                    Some(rect) => rect.union_point(at),
                    None => bevy::math::Rect::from_corners(at, at),
                });
            }
        }
        extent
    }

    /// The most draws any frame makes: the number of reusable slots a player
    /// needs so that no frame spawns one.
    pub fn max_draws(&self) -> usize {
        self.max_draws
    }

    /// Total draws over all frames.
    pub fn draw_count(&self) -> usize {
        self.draws.len()
    }
}

/// A realized flipbook: its table for the resident tier and its atlas pages.
/// A part is drawn from its page with `Sprite::rect`, so no atlas layout is
/// needed. It rides on its sheet's [`super::CharacterSpriteAsset`], so it is
/// demanded, re-realized and retired with the sheet.
#[derive(Clone)]
pub struct RiggedSpritePages {
    pub flipbook: std::sync::Arc<RiggedSpriteAsset>,
    pub pages: Vec<bevy::asset::Handle<bevy::image::Image>>,
}

/// Whether this composition draws characters from their transform flipbooks
/// instead of their baked sheets.
///
/// ON in the shipped games since 2026-10-01 (Jon's go-ahead; it was a trial
/// switch, off by default, before that). A character that publishes no
/// flipbook draws its baked sheet either way. With it off, no flipbook page is
/// loaded and no body draws a part. It is read from this resource when the
/// composition inserts one, else from the environment
/// ([`RIGGED_SPRITE_ADMISSION_ENV`]).
#[derive(bevy::prelude::Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiggedSpriteAdmission {
    pub admit: bool,
}

/// How a part-drawn body reaches the screen
/// (`docs/systems/rigged-sprites.md`).
///
/// * `Direct` (the default): its parts are drawn in world space, each a sprite
///   of the body's own render layers, and the root draws nothing — unless
///   something reads the body as ONE image this frame ([`ComposedBodyDemand`],
///   or a frame that fades as one picture), and then it is composited into a
///   cell of a shared offscreen atlas and the root draws that cell.
/// * `Impostor`: every body is composited, always (a measuring knob: the A/B
///   against direct drawing).
///
/// Both read the same sRGB part pages and blend in one law, the world's linear
/// light (`ambition_render::rendering::WORLD_COMPOSITING`), so a body looks the
/// same on either road.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartPresentation {
    Direct,
    Impostor,
}

/// The environment switch for [`PartPresentation`].
pub const PART_PRESENTATION_ENV: &str = "AMBITION_PART_PRESENTATION";

impl PartPresentation {
    /// This process's mode: `impostor` in [`PART_PRESENTATION_ENV`] composites
    /// every body, anything else (or unset) draws them directly.
    pub fn current() -> Self {
        static MODE: std::sync::OnceLock<PartPresentation> = std::sync::OnceLock::new();
        *MODE.get_or_init(|| Self::from_setting(std::env::var(PART_PRESENTATION_ENV).ok().as_deref()))
    }

    pub fn from_setting(value: Option<&str>) -> Self {
        match value.map(|value| value.trim().to_ascii_lowercase()) {
            Some(value) if value == "impostor" => Self::Impostor,
            _ => Self::Direct,
        }
    }
}

/// Where a body's frame lies in the image its root sprite shows, as the
/// image's own normalized coordinates (+y down, before the sprite's flip). A
/// baked frame IS its image, which is the meaning of no `FrameInSprite`; a
/// composited body's image is a square impostor cell holding the frame inside
/// a margin, and the driver states it here. A reader that treats the root's
/// image as the body's frame — an overlay patterned over the body — maps its
/// coordinates through this, or its pattern is laid over the whole cell.
#[derive(bevy::ecs::component::Component, Clone, Copy, Debug, PartialEq)]
pub struct FrameInSprite {
    pub min: Vec2,
    pub max: Vec2,
}

impl FrameInSprite {
    /// A frame that is the whole image.
    pub const WHOLE: Self = Self {
        min: Vec2::ZERO,
        max: Vec2::ONE,
    };
}

/// The part-drawn bodies something reads as ONE composited image: a system
/// that samples a body's root sprite (the hit flash's silhouette, a portal's
/// clipped pieces, an overlay shader) declares the root here while it does.
/// The rigged-sprite driver composites a declared body into an impostor cell,
/// so its root sprite is that image; an undeclared body draws its parts
/// directly and its root has no image at all.
///
/// Declarations last one driver run: declare every frame the image is read,
/// in [`ComposedBodyDemandSet`], which runs before the driver. A body stays
/// composited a short while after its last declaration, so a flickering demand
/// does not move it between atlas and world every frame.
///
/// ⛔ Declare from the FACT that turns the reader on (a flash cue, a status, a
/// portal in the room), not from state the reader builds out of the composited
/// image. A reader that waits for that state before it declares never
/// declares: Mary-O's first quasar was dark until a hit flash composited her.
/// Until the image arrives (the frame after the first declaration) the reader
/// draws nothing.
#[derive(Resource, Default, Debug)]
pub struct ComposedBodyDemand(bevy::platform::collections::HashSet<Entity>, bevy::platform::collections::HashSet<Entity>);

impl ComposedBodyDemand {
    /// `root` is read as one image this frame.
    pub fn declare(&mut self, root: Entity) {
        self.0.insert(root);
    }

    pub fn is_declared(&self, root: Entity) -> bool {
        self.0.contains(&root)
    }

    /// The outline of `root` is read too this frame: an image of its body
    /// alone, without what it holds ([`RiggedSpriteAsset::in_outline`]).
    pub fn declare_outline(&mut self, root: Entity) {
        self.declare(root);
        self.1.insert(root);
    }

    pub fn outline_is_declared(&self, root: Entity) -> bool {
        self.1.contains(&root)
    }

    /// Forget every declaration: the driver read them.
    pub fn clear(&mut self) {
        self.0.clear();
        self.1.clear();
    }
}

/// A pose for a part-drawn body that is not its flipbook's: the frames of its
/// body rig's joints, by joint index, in rig space (sheet pixels from the feet,
/// +y down), as [`PreparedBodyRig::solve`] writes them. While a root carries
/// one, the renderer places each part that rides a joint from it
/// ([`PosedParts`]) instead of from the flipbook's frame: a ragdoll, a reach, a
/// procedural flinch, drawn by the same parts on the same road.
///
/// [`PreparedBodyRig::solve`]: ambition_characters::actor::PreparedBodyRig::solve
#[derive(bevy::ecs::component::Component, Debug, Clone, Default, PartialEq)]
pub struct PartPose {
    pub joints: Vec<bevy::math::Affine2>,
}

/// How a composited body is taken apart while it draws a row: the teleport
/// of a blink. The body's image is cut into vertical slivers that slide
/// apart, rise and fade (departure), or come together and solidify (arrival).
///
/// It is a property of the BLINK, and of no row. A blink is an engine
/// mechanic, and the warp is on the body in three cases, on whatever row the
/// body draws then:
///
/// - Something performs a blink ON the body ([`PerformedBodyWarp`]): the body
///   keeps the animation it has.
/// - The body draws one of the engine's blink rows (`blink_out`, `blink_in`):
///   a sheet MAY have a pose for a blink, and the warp runs over the row.
/// - The body asks for a blink pose (`CharacterAnim::BlinkOut` / `BlinkIn`)
///   and its sheet has no such row: the warp runs over the row the sheet
///   draws for it (its idle), for [`BLINK_WARP_S`].
///
/// So no sheet needs a blink row. In each case the row the body draws must
/// draw the body whole ([`RiggedSpriteAsset::row_draws_the_body_whole`]): a
/// sheet that takes its own body apart in a blink row keeps its own blink.
/// The pass that finishes the body's composited image (`ImpostorUnpremultiply`)
/// cuts the image, so each reader of the body sees the same slivers, and no
/// art is authored piece by piece. A body under a warp is read as one image,
/// as a row that fades is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyWarp {
    /// The body goes: slivers slide apart, rise and fade.
    TeleportOut,
    /// The body arrives: slivers come together and the body solidifies.
    TeleportIn,
}

impl BodyWarp {
    /// The warp of a body that asks for the pose `anim`, if a blink.
    pub fn of_anim(anim: super::CharacterAnim) -> Option<Self> {
        match anim {
            super::CharacterAnim::BlinkOut => Some(Self::TeleportOut),
            super::CharacterAnim::BlinkIn => Some(Self::TeleportIn),
            _ => None,
        }
    }

    /// The warp of the row named `row`, if it is one of the engine's blink
    /// rows.
    pub fn of_row(row: &str) -> Option<Self> {
        // A mirrored row (`blink_out~mirrored`) is the same motion.
        let row = row.split_once('~').map_or(row, |(name, _)| name);
        super::CharacterAnim::from_name(row).and_then(Self::of_anim)
    }
}

/// How long a blink's warp is on a body whose sheet has no blink row (s): the
/// length of the engine's blink rows (6 frames of 62 ms).
pub const BLINK_WARP_S: f32 = 0.37;

/// A teleport warp that something performs ON a body: the body is taken apart
/// (or comes together) on whatever row it draws, with the animation it has.
/// Presentation only. The one who performs it inserts this on the body's
/// sprite root; the renderer runs its clock and takes it off at its end.
#[derive(bevy::ecs::component::Component, Clone, Copy, Debug, PartialEq)]
pub struct PerformedBodyWarp {
    pub warp: BodyWarp,
    pub elapsed_s: f32,
    pub duration_s: f32,
}

impl PerformedBodyWarp {
    /// `warp`, from its start, for `duration_s`.
    pub fn new(warp: BodyWarp, duration_s: f32) -> Self {
        Self { warp, elapsed_s: 0.0, duration_s }
    }

    /// How far through the warp the body is, 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.duration_s > 0.0 { (self.elapsed_s / self.duration_s).clamp(0.0, 1.0) } else { 1.0 }
    }

    pub fn is_over(&self) -> bool {
        self.elapsed_s >= self.duration_s
    }
}

/// Where [`ComposedBodyDemand`] is declared: before the rigged-sprite driver
/// reads it.
#[derive(bevy::ecs::schedule::SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComposedBodyDemandSet;

/// The environment switch for [`RiggedSpriteAdmission`]: `0`, `false`, `off`
/// or `no` turns the flipbooks off; unset (or any other value) leaves them on.
pub const RIGGED_SPRITE_ADMISSION_ENV: &str = "AMBITION_RIGGED_SPRITES";

impl RiggedSpriteAdmission {
    pub const ADMIT: Self = Self { admit: true };
    pub const REFUSE: Self = Self { admit: false };

    pub fn from_env() -> Self {
        Self::from_setting(std::env::var(RIGGED_SPRITE_ADMISSION_ENV).ok().as_deref())
    }

    /// The switch for an environment value: on unless the value turns it off.
    pub fn from_setting(value: Option<&str>) -> Self {
        let off = value.is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "off" | "no"
            )
        });
        Self { admit: !off }
    }
}

/// The shipped default: the flipbooks are drawn.
impl Default for RiggedSpriteAdmission {
    fn default() -> Self {
        Self::ADMIT
    }
}

#[cfg(test)]
mod tests;
