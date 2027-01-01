//! Runtime sprite-sheet metadata registry.
//!
//! Procedural generators emit `*_spritesheet.ron` manifests alongside the YAML
//! audit sidecars. Runtime code reads the baked RON table through [`SheetRegistry`]
//! so sprite dimensions, row layout, and body metrics stay aligned with generated
//! sheets.
//!
//! Authoring tools may keep using YAML for inspection; runtime consumers should use
//! the RON tables of the `baked_*` modules. A development build reads them off
//! the published tree when first asked ([`sprite_tree`]), so a sprite publish
//! needs a restart and no build. A build with no source tree (`static_content`,
//! wasm, Android) has them embedded by `build.rs`.
//!
//! This crate does not hold:
//!
//! - Types that `ambition_characters` must read. This crate depends on it, so
//!   such a type would invert the edge. `ActorSpriteMetrics` is here because
//!   only sheet consumers read it.
//! - Character facts. This crate describes a generated sheet: the frame, the
//!   rows, and the measured body in a frame. The catalog owns world size; see
//!   `character::catalog_join`, where the two meet and the catalog wins.

// The schema structs mirror the full generator output. Some fields are
// diagnostic or reserved for later consumers, so allow dead code here.
#![allow(
    dead_code,
    reason = "deserialize surface that mirrors the on-disk RON schema; not every field is queried at runtime yet"
)]

use bevy::platform::collections::HashMap;
use std::collections::BTreeSet;

use bevy::prelude::*;
use serde::Deserialize;
pub mod inspection;
use tracing::{info, warn};

pub mod actor_sprite_metrics;
pub mod binding;
pub use actor_sprite_metrics::ActorSpriteMetrics;
pub use binding::{AnimRow, AnimRowRef, BoundAnimRow};

mod frames;
pub use frames::{trimmed_render, AtlasPage, FrameTrim};

pub mod frame_space;
pub use frame_space::{art_is_mirrored, frame_at, FrameToBody, SampledBox};

mod library;
pub mod baked_body_rigs;
pub mod surfaces;
pub mod baked_landmarks;
// The scan of the published tree; `build.rs` includes the same file, and
// reaches the two schema modules as `super::published` and
// `super::landmarks_published`, as these two imports let the crate do.
pub(crate) mod sprite_tree;
mod published_tree;
mod published_cache;
use character::landmarks_published;
use character::rigged::published;
pub mod baked_part_flipbooks;
pub mod baked_portrait_rons;
pub mod baked_sheet_rons;
pub use baked_sheet_rons::SpriteContent;
pub mod boss;
pub mod character;
pub mod fx;
pub mod grid;
pub mod game_assets;
pub mod sprite_packs;

pub mod pack;
pub use pack::{PackCatalogError, PackFrame, PackTarget, ResolvedFrame, SpritePackCatalog};

pub mod portrait;
// The `prop_sheets` schema: a game's prop sheets, as data in its pack.
pub mod prop_sheets;
pub mod rooflines;
pub mod scenery_shapes;
pub mod sheet_mechanics;
mod snapshot_impls;
pub use portrait::{
    available_portrait_targets, baked_portrait_registry, parse_portrait_manifest,
    PortraitClipRecord, PortraitFrameRect, PortraitSheetManifest, PortraitSheetRegistry,
};

/// One sprite-sheet's metadata as serialized by the generator. Field
/// names mirror the RON shape exactly; reorder cautiously.
///
/// The RON file shape is always `[SheetRecord, SheetRecord, …]` — a
/// list, even for single-target sheets. Most lists have length 1, but
/// shared PNGs (e.g. `creator_lab_props_spritesheet.png` packs 8 props
/// into one image) carry one record per sub-target, each with a
/// distinct `y_offset`. The list shape is uniform so loaders and the
/// generator emitters don't branch.
#[derive(Debug, Clone, Deserialize)]
pub struct SheetRecord {
    /// The sheet key: the name used to look this record up. It is the product
    /// identity, plus the member name when a product packs several records.
    ///
    /// Not deserialized. The indexer assigns it ([`index_baked_table`] and
    /// `AuthoredSheets::insert_ron` use the same rule), because the key belongs
    /// to the product, which the record cannot know.
    #[serde(skip)]
    pub key: String,
    /// The authored target. It is not a lookup key.
    ///
    /// For a single-record sheet it is the rig target (the rig adapter that
    /// drew it), and many sheets share one rig (`robot`, `toon`, `goblin`). For
    /// a packed atlas it is the member name. Look sheets up by [`Self::key`];
    /// keyed by target, the last manifest loaded wins.
    pub target: String,
    /// PNG filename, relative to the sprites asset dir. May be shared
    /// across multiple records when several targets pack onto the same
    /// sheet image (in which case `y_offset` selects each target's row
    /// band). For multi-page sheets this is page 0 (same as `images[0]`).
    pub image: String,
    /// Page images for a sheet split across several PNGs, because a tall sheet
    /// can exceed the GPU texture limit (16384px). Each [`SheetRow::page`]
    /// indexes this list, and that row's `rects` use that page's own
    /// coordinates (each page starts at y=0). Empty (the common case) means the
    /// sheet is the single `image` and every row is page 0.
    #[serde(default)]
    pub images: Vec<String>,
    pub label_width: u32,
    pub frame_width: u32,
    pub frame_height: u32,
    /// `0` for sheets whose row 0 starts at the top of the image (the common case). Lab-prop
    /// entries on the shared `creator_lab_props_spritesheet.png` set this to `prop_index *
    /// frame_height` so each prop addresses its own row band of the packed image.
    #[serde(default)]
    pub y_offset: u32,
    /// Derived geometry the generator computed from the rendered art:
    /// alpha-bbox of the body, foot pixel, and the normalized foot
    /// anchor (`feet_anchor_norm.y` is what
    /// `CharacterSheetSpec::feet_anchor_y` mirrors today).
    #[serde(default)]
    pub body_metrics: Option<BodyMetrics>,
    /// Per-target gameplay tuning authored alongside the sheet. When absent,
    /// callers use their Rust fallback tuning.
    #[serde(default)]
    pub tuning: Option<SheetTuningSpec>,
    /// `true` when the generator drew the neutral pose facing left (−x). The
    /// renderer assumes that art faces +x.
    ///
    /// This is a fact about the artwork, not the character, so it lives on the
    /// sheet. The mirror rule is `flip_x = (facing < 0) XOR authored_faces_left`.
    /// The default `false` keeps sheets that omit the field unchanged. The
    /// generator emits it only when `true` (an SVG rig with
    /// `features.facing: "west"`, such as the Patent Clerk).
    ///
    /// It also applies to every gameplay rectangle the sheet publishes (hitbox,
    /// hurtbox, body box), because they are frame pixels. On a left-drawn
    /// sheet, forward is `-x` in all of them. `frame_space::FrameToBody`
    /// applies this, and it must be the only place that does.
    #[serde(default)]
    pub authored_faces_left: bool,
    /// The sheet is a column that tiles (a rope, a chain): see [`ColumnTile`].
    /// `None` (the default, and each sheet that omits the field): the frame
    /// is one picture.
    #[serde(default)]
    pub column_tile: Option<ColumnTile>,
    /// The sheet's pages are not published: every row is drawn from the
    /// sheet's part flipbook (part-first publication). `image` and `images`
    /// still name the pages a reference build writes, so a sheet's asset id
    /// and tier ids are the same either way; the game never loads them.
    #[serde(default)]
    pub drawn_from_parts: bool,
    /// The sheet's sitting rows (`sit_down`, `sit_idle`, `stand_up`) rest the
    /// body on the ground (a dog on its haunches), so it may sit wherever it
    /// stands. `false` (the default): its sit is a seated pose, hips at the
    /// height of a seat, and on a bare floor it sat on nothing.
    #[serde(default)]
    pub sits_on_ground: bool,
    /// The sheet is an effect sheet: each row is an effect, named by the row
    /// (see [`fx`]). `None` (the default): it is not. The renderer target
    /// declares it, so a new effect sheet is a publish and no Rust edit.
    #[serde(default)]
    pub fx: Option<fx::FxSheetFacts>,
    pub rows: Vec<SheetRow>,
}

/// The part of a sheet's idle frame that repeats down a column, as fractions
/// of the frame height (0 the top row, 1 under the bottom row).
///
/// The rows above `start` are the cap, the rows from `end` are the end, and
/// the rows between are one tile. The renderer draws the cap at the top of a
/// prop's box, the end at its bottom, and the tile as many times as fill the
/// space between (`CharacterSheetSpec::column_slices`), so one sheet gives a
/// column of any length. The art must join itself: the row at `end` is the
/// same as the row at `start`.
///
/// Fractions, not rows: a reduced copy of the sheet (a quality tier) has
/// fewer rows and the same fractions.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct ColumnTile {
    pub start: f32,
    pub end: f32,
}

impl SheetRecord {
    /// The alternate row for each canonical row. Both rows have one clock.
    pub(crate) fn mirror_slots(&self) -> Result<Vec<Option<usize>>, String> {
        if self.rows.iter().all(|row| row.mirror_of.is_none()) {
            return Ok(Vec::new());
        }
        let mut names = HashMap::with_capacity(self.rows.len());
        for (index, row) in self.rows.iter().enumerate() {
            if names.insert(row.animation.as_str(), index).is_some() {
                return Err(format!("Duplicate row name `{}`", row.animation));
            }
        }
        let mut slots = vec![None; self.rows.len()];
        for (index, row) in self.rows.iter().enumerate() {
            let Some(original) = row.mirror_of.as_deref() else {
                continue;
            };
            let Some(&original_slot) = names.get(original) else {
                return Err(format!("Mirror row `{}` names missing row `{original}`", row.animation));
            };
            let base = &self.rows[original_slot];
            if base.mirror_of.is_some() {
                return Err(format!("Mirror row `{}` must name a canonical row, got `{original}`", row.animation));
            }
            if base.frame_count != row.frame_count || base.duration_ms != row.duration_ms
                || base.duration_secs != row.duration_secs
            {
                return Err(format!("Mirror row `{}` and `{original}` must have the same frame count and duration", row.animation));
            }
            if let (Some(base), Some(mirror)) = (base.looping, row.looping) {
                if base != mirror {
                    return Err(format!("Mirror row `{}` and `{original}` must have the same loop rule", row.animation));
                }
            }
            if slots[original_slot].replace(index).is_some() {
                return Err(format!("More than one mirror row names `{original}`"));
            }
        }
        Ok(slots)
    }

    /// The body rectangle for the pose `anim`, in frame pixels: the box of the
    /// row that draws it, read in this sheet's row order
    /// ([`BodyMetrics::pose_body_bbox_in`]). `None` with no body metrics.
    pub fn pose_body_bbox(&self, anim: character::CharacterAnim) -> Option<PixelRect> {
        self.body_metrics.as_ref()?.pose_body_bbox_in(anim, self.rows.iter().map(|row| row.animation.as_str()))
    }

    /// How big the character is in its frame for the pose `anim`
    /// ([`BodyMetrics::body_pixel_extent_in`], in this sheet's row order).
    pub fn body_pixel_extent(&self, anim: character::CharacterAnim) -> Option<(f32, f32)> {
        self.body_metrics.as_ref()?.body_pixel_extent_in(anim, self.rows.iter().map(|row| row.animation.as_str()))
    }

    /// Seconds the row named `animation` plays once, or `None` when the sheet
    /// does not draw it.
    pub fn row_seconds(&self, animation: &str) -> Option<f32> {
        self.rows
            .iter()
            .find(|row| row.animation == animation)
            .map(|row| row.frame_count as f32 * row.duration_secs)
    }

    /// Number of distinct page images this sheet addresses. `1` for the
    /// common single-PNG case (`images` empty) and for any sheet whose rows
    /// all reference page 0. A freely-packed sheet may carry per-frame pages
    /// beyond the `images` list length, so this takes the max of both.
    pub fn page_count(&self) -> u32 {
        let by_frames = self
            .rows
            .iter()
            .map(|row| {
                let rect_max = row.rects.iter().map(|r| r.page).max().unwrap_or(0);
                row.page.max(rect_max)
            })
            .max()
            .map(|p| p + 1)
            .unwrap_or(1);
        (self.images.len() as u32).max(by_frames)
    }

    /// The pages this sheet's frames draw from.
    ///
    /// [`Self::page_count`] is the highest page index plus one. That is correct
    /// for a dedicated sheet, but not for a target in a shared pack: its frames
    /// use a sparse subset of the pack's pages, and loading `0..page_count`
    /// would load every page in between.
    ///
    /// Per-frame `rect.page` is authoritative. `row.page` counts only for rows
    /// with no rects. Returns a sorted set that is never empty, so a sheet with
    /// no rows still loads page 0.
    pub fn used_pages(&self) -> BTreeSet<u32> {
        let mut pages = BTreeSet::new();
        for row in &self.rows {
            if row.rects.is_empty() {
                pages.insert(row.page);
            } else {
                pages.extend(row.rects.iter().map(|rect| rect.page));
            }
        }
        if pages.is_empty() {
            pages.insert(0);
        }
        pages
    }

    /// Filename of the PNG holding `page`. Falls back to the single `image`
    /// when `images` is empty or the index is out of range, so single-page
    /// callers can ignore paging entirely.
    pub fn page_image(&self, page: u32) -> &str {
        self.images
            .get(page as usize)
            .map(String::as_str)
            .unwrap_or(self.image.as_str())
    }
}

/// Per-target gameplay-tuning fields embedded in the spritesheet manifest.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SheetTuningSpec {
    /// Multiplier on the actor's collision AABB that gives the rendered sprite
    /// size. `1.0` means the sprite fills the AABB; the robot uses `2.1`.
    /// Authored per character to compensate for how much of each frame the art
    /// fills after auto-crop.
    pub collision_scale: f32,
    /// Inset (pixels) applied to each frame rect when sampling the
    /// atlas. `1` (the common case) trims one pixel from every edge
    /// to avoid bilinear bleed from neighboring frames. `0` for
    /// pixel-perfect sheets that don't need the inset.
    pub frame_sample_inset: u32,
}

/// Body and hurtbox metadata emitted with the sprite sheet.
///
/// - `body_pixel_bbox`: one alpha-bbox of the idle frame, for single-piece
///   characters.
/// - `body_pixel_parts`: named rectangles for characters with disjoint pieces
///   (head, arms, legs) that gameplay addresses by name. Empty by default.
/// - `animations`: per-animation hurtbox and hitbox data, keyed by animation
///   name (`"floor_slam"`). An entry overrides the static bbox for that
///   animation.
///
/// Hurtbox rule: use the current animation's `AnimationMetrics::hurtbox` if
/// present, else `body_pixel_parts` if non-empty, else `body_pixel_bbox`. The
/// host crate's `world_space_body_aabbs_from_metrics` is the canonical use.
#[derive(Debug, Clone, Deserialize)]
pub struct BodyMetrics {
    #[serde(default)]
    pub body_pixel_bbox: Option<PixelRect>,
    /// Multi-rect hurtbox metadata. Each entry is a named pixel
    /// rectangle in sprite-frame space. Empty = use `body_pixel_bbox`
    /// as the single body.
    #[serde(default)]
    pub body_pixel_parts: Vec<NamedPixelRect>,
    #[serde(default)]
    animations: BodyAnimations,
    #[serde(default)]
    pub feet_pixel: Option<PixelPoint>,
    #[serde(default)]
    pub feet_anchor_norm: Option<NormPoint>,
    /// `true` when `body_pixel_bbox` is the authored gameplay body, not the
    /// extent of the art. Without this flag a consumer cannot tell the two
    /// apart, and correct scale depends on an unchecked
    /// [`SheetTuning::collision_scale`].
    #[serde(default)]
    pub authored_body: bool,
}

#[derive(Clone, Default)]
struct BodyAnimations {
    rows: std::collections::BTreeMap<String, AnimationMetrics>,
    /// Each pose's box, prepared once in the order of the sheet's rows
    /// ([`BodyMetrics::pose_body_bbox_in`]).
    pose_boxes: std::sync::OnceLock<Box<[Option<PixelRect>]>>,
}

/// Prints the authored rows only. The pose-box cache is derived from them, and
/// whether a reader has filled it yet is not part of the record: two indices
/// over one table printed differently once a parallel test had read a box.
impl std::fmt::Debug for BodyAnimations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.rows.fmt(f)
    }
}

impl<'de> Deserialize<'de> for BodyAnimations {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let rows = std::collections::BTreeMap::<String, AnimationMetrics>::deserialize(deserializer)?;
        Ok(Self { rows, pose_boxes: Default::default() })
    }
}

impl BodyAnimations {
    /// The box of each pose: of the rows that name it, in `order`, the first
    /// with a hurtbox box.
    fn pose_boxes<'a>(&self, order: impl IntoIterator<Item = &'a str>) -> &[Option<PixelRect>] {
        self.pose_boxes.get_or_init(|| {
            let mut pose_boxes = Vec::new();
            for name in order {
                let Some(pose) = character::CharacterAnim::from_name(name) else { continue };
                let Some(bbox) = self.rows.get(name).and_then(|row| row.hurtbox.as_ref()).and_then(|hurtbox| hurtbox.bbox) else {
                    continue;
                };
                let slot = pose as usize;
                if slot >= pose_boxes.len() {
                    pose_boxes.resize(slot + 1, None);
                }
                pose_boxes[slot].get_or_insert(bbox);
            }
            pose_boxes.into_boxed_slice()
        })
    }
}

/// Per-animation authored / derived hit + hurt box data. The
/// renderer fills `hurtbox` from each animation's alpha-bbox by
/// default; adapters declare `hitbox` rectangles explicitly for
/// each attack animation. Either may be `None` (meaning "fall
/// back to the static `body_pixel_bbox`" or "this animation has
/// no attack hitbox").
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AnimationMetrics {
    /// Optional frame duration for sampling `AnimationBox::frames`.
    /// Uses the same units as `SheetRow::duration_secs`. Generators
    /// only need to fill this when they emit per-frame gameplay boxes.
    #[serde(default)]
    pub frame_duration_secs: Option<f32>,
    /// Hurtbox for this animation (where the *player's* attacks
    /// register hits on this actor). Multi-rect if the sprite has
    /// disjoint body parts; single-rect via `bbox` for simple
    /// bodies. `None` = fall back to `BodyMetrics::body_pixel_bbox`.
    #[serde(default)]
    pub hurtbox: Option<AnimationBox>,
    /// Hitbox for this animation (where *this actor's* attack
    /// damages the player). Non-attack animations leave this `None`.
    /// Attack-flavored animations (`floor_slam`, `side_sweep`,
    /// `spike_halo`, etc.) author one or more rects.
    #[serde(default)]
    pub hitbox: Option<AnimationBox>,
    /// Named points of the drawn body, one per frame of the row, in
    /// sprite-frame pixels (the space of `hitbox`): where the art draws a part
    /// the game reads, such as the Gram Reaper's core. Sampled by frame like
    /// [`AnimationBox::frames`], at `frame_duration_secs`.
    #[serde(default)]
    pub points: std::collections::BTreeMap<String, AnimationPoint>,
}

/// One named point of the drawn body ([`AnimationMetrics::points`]).
#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
pub struct AnimationPoint {
    /// Where each frame draws it, in sprite-frame pixels.
    #[serde(default)]
    pub frames: Vec<(f32, f32)>,
}

/// One animation's hit-or-hurt box, expressed as multi-rect parts
/// + an optional fallback single bbox. Mirrors the
/// `body_pixel_parts` / `body_pixel_bbox` split.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AnimationBox {
    /// Multi-rect representation. Use `parts` when the sprite has
    /// disjoint pieces (head + arms + body). Empty = fall back to
    /// `bbox`.
    #[serde(default)]
    pub parts: Vec<NamedPixelRect>,
    /// Single-rect fallback. Most attack hitboxes are one box;
    /// most hurtboxes derived from alpha bounds are one box.
    #[serde(default)]
    pub bbox: Option<PixelRect>,
    /// Optional convex polygon (sprite-frame pixel points, same space as
    /// `bbox`). When non-empty, a consumer that supports shaped volumes (the
    /// player/actor attack hitbox) builds a convex hitbox conforming to the
    /// effect — a blade arc, a cone — instead of the `bbox`. Empty = use `bbox`.
    /// Older manifests without this field deserialize unchanged.
    #[serde(default)]
    pub poly: Vec<(f32, f32)>,
    /// Optional per-frame boxes for animation rows whose gameplay
    /// geometry should move with the drawn pose. When populated,
    /// consumers sample this by the current animation elapsed time
    /// before falling back to the coarse per-animation `parts`/`bbox`.
    #[serde(default)]
    pub frames: Vec<AnimationBoxFrame>,
}

impl AnimationBox {
    /// True iff this box has at least one rectangle (either parts,
    /// bbox, or per-frame data populated). Used by consumers as the
    /// "should I use this or fall back?" gate.
    pub fn is_populated(&self) -> bool {
        !self.parts.is_empty()
            || self.bbox.is_some()
            || !self.poly.is_empty()
            || self.frames.iter().any(AnimationBoxFrame::is_populated)
    }
}

/// One sampled frame of an [`AnimationBox`]. Same rectangle shape as
/// the coarse box, but indexed by animation time. This is intentionally
/// optional so old manifests keep deserializing unchanged.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AnimationBoxFrame {
    #[serde(default)]
    pub parts: Vec<NamedPixelRect>,
    #[serde(default)]
    pub bbox: Option<PixelRect>,
    /// Convex polygon for THIS frame, same space and precedence as the coarse
    /// [`AnimationBox::poly`]: when present it is the shape, and `parts`/`bbox`
    /// are the fallback for consumers that cannot express one.
    #[serde(default)]
    pub poly: Vec<(f32, f32)>,
}

impl AnimationBoxFrame {
    pub fn is_populated(&self) -> bool {
        !self.parts.is_empty() || self.bbox.is_some() || !self.poly.is_empty()
    }
}

impl BodyMetrics {
    /// Hurt and hit geometry by authored row name, in name order.
    pub fn animations(&self) -> &std::collections::BTreeMap<String, AnimationMetrics> {
        &self.animations.rows
    }

    /// The body rectangle for a pose, in sheet-frame pixels.
    ///
    /// A body whose silhouette changes between poses has no single correct
    /// collision rectangle. If the sheet publishes a hurtbox for `anim`, return
    /// it; else fall back to [`Self::body_pixel_bbox`].
    ///
    /// `order` is the sheet's row names in record order, the order the sheet
    /// draws a pose by (`anim_rows`: the first row that names it). Of a
    /// shared pose's rows (`slash` and `jab`), the first in that order with a
    /// box gives the box, so a pose's body comes from the row that draws it
    /// when that row has one. The table is prepared on the first call, so
    /// every call must pass the same order: read it through
    /// [`SheetRecord::pose_body_bbox`].
    pub(crate) fn pose_body_bbox_in<'a>(
        &self,
        anim: character::CharacterAnim,
        order: impl IntoIterator<Item = &'a str>,
    ) -> Option<PixelRect> {
        self.animations
            .pose_boxes(order)
            .get(anim as usize)
            .copied()
            .flatten()
            .or(self.body_pixel_bbox)
            .filter(|bbox| bbox.w > 0 && bbox.h > 0)
    }

    /// How big this character IS in its own frame, for one pose — the
    /// extent, in frame pixels, of everything the sheet calls its body.
    ///
    /// A disjoint-piece character (a boss with a head, a torso and two hands)
    /// publishes `body_pixel_parts` and its extent is their union; everything
    /// else is [`Self::pose_body_bbox_in`].
    pub(crate) fn body_pixel_extent_in<'a>(
        &self,
        anim: character::CharacterAnim,
        order: impl IntoIterator<Item = &'a str>,
    ) -> Option<(f32, f32)> {
        if !self.body_pixel_parts.is_empty() {
            let mut min = (f32::MAX, f32::MAX);
            let mut max = (f32::MIN, f32::MIN);
            for part in &self.body_pixel_parts {
                min = (min.0.min(part.x as f32), min.1.min(part.y as f32));
                max = (
                    max.0.max((part.x + part.w) as f32),
                    max.1.max((part.y + part.h) as f32),
                );
            }
            let extent = (max.0 - min.0, max.1 - min.1);
            return (extent.0 > 0.0 && extent.1 > 0.0).then_some(extent);
        }
        self.pose_body_bbox_in(anim, order)
            .map(|bbox| (bbox.w as f32, bbox.h as f32))
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PixelRect {
    /// Centre of the rectangle in the same pixel space, as floats — the
    /// quantity a consumer needs to place the rectangle against a frame.
    pub fn center(self) -> (f32, f32) {
        (
            self.x as f32 + self.w as f32 * 0.5,
            self.y as f32 + self.h as f32 * 0.5,
        )
    }
}

/// A named pixel rectangle in sprite-frame space, used for
/// multi-part body / hurtbox metadata. The `name` lets gameplay
/// code address parts individually (`head`, `body`, `left_hand`,
/// `right_hand`, …). For single-piece characters, leave
/// `body_pixel_parts` empty and use `body_pixel_bbox` instead.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct NamedPixelRect {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Convex polygon for this part, in the same frame-pixel space as the rect.
    /// The rect stays as its bounds and fallback.
    ///
    /// Parts and shape are separate axes. One hull over disjoint pieces fills
    /// the gaps between them, and a rect cannot describe a non-rectangular
    /// piece such as a hooded head.
    #[serde(default)]
    pub poly: Vec<(f32, f32)>,
}

impl NamedPixelRect {
    pub fn rect(&self) -> PixelRect {
        PixelRect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PixelPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct NormPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SheetRow {
    pub animation: String,
    pub row_index: u32,
    pub frame_count: u32,
    pub duration_ms: u32,
    pub duration_secs: f32,
    /// Whether the row repeats on its own clock. An absent rule uses the legacy policy.
    #[serde(default)]
    pub looping: Option<bool>,
    /// Which page image (index into [`SheetRecord::images`]) this row's frames
    /// live in. `0` (the default) for single-page sheets and for the first
    /// page of a split sheet. The row's `rects` are in that page's own pixel
    /// space, so two rows on different pages may legitimately share `y` values.
    #[serde(default)]
    pub page: u32,
    /// The row this one is the MIRROR IMAGE of: the same frames drawn from the
    /// character's other side, for a character whose two sides differ (the
    /// player robot's antenna rises from ONE ear, so a flip moved it to the
    /// other). When a body faces its sheet's non-authored side, the animator
    /// draws this row instead of flipping the named one. `None` for every
    /// ordinary row, and for every sheet of a symmetric character.
    #[serde(default)]
    pub mirror_of: Option<String>,
    #[serde(default)]
    pub rects: Vec<FrameRect>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FrameRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Page image (index into [`SheetRecord::images`]) this frame lives in.
    /// `0` by default. The atlas packer places frames freely for best fill, so
    /// frames of one animation may land on different pages — this is the
    /// authoritative per-frame page for packed sheets ([`SheetRow::page`] is
    /// only a per-row default kept for the unpacked multi-page layout).
    #[serde(default)]
    pub page: u32,
    /// Trim offset of this rect within the LOGICAL frame, in logical-frame
    /// pixels `(off_x, off_y)`. The atlas packer trims each frame to its opaque
    /// alpha bounding box for storage; `w`/`h` are then the trimmed size and
    /// `off` is where that trimmed box sat inside the full
    /// `frame_width`×`frame_height` logical frame. `(0, 0)` (the default) means
    /// the frame is untrimmed (`w`/`h` == the logical frame size). The runtime
    /// adds `off` back so trimmed pixels draw exactly where the full frame did.
    #[serde(default)]
    pub off: (i32, i32),
    /// Per-frame named anchors emitted by `frame_meta_fn` (e.g.
    /// `hand_anchor`, `muzzle_anchor`). Generators that don't use
    /// `frame_meta_fn` leave this empty. Two families are read by name: a
    /// portal SEAM of a limb (`seam:<slot>:a` / `:b`, presentation) and a
    /// standing SURFACE (`surface:<name>:a` / `:b`, simulation:
    /// [`crate::surfaces`]; the sheet's mechanical projection carries it).
    #[serde(default)]
    /// A `BTreeMap` for the same reason as [`BodyMetrics::animations`]:
    /// deterministic iteration order.
    pub anchors: std::collections::BTreeMap<String, NormPoint>,
}

/// Resource looked up by sprite target id. Populated at startup by
/// [`init_sheet_registry`].
#[derive(Debug, Default, Clone)]
pub struct SheetRegistry {
    sheets: HashMap<String, SheetRecord>,
    aliases: HashMap<String, String>,
    /// Targets a later record took from an earlier one with a DIFFERENT frame
    /// grid — recorded rather than warned about here. See
    /// [`Self::shadowed_targets`].
    shadowed: Vec<ShadowedTarget>,
    /// File roots a file-root-keyed build REFUSED for holding more than one
    /// record — see [`Self::ambiguous_file_roots`]. Empty for a target-keyed
    /// registry, which has no such notion.
    ambiguous_roots: Vec<AmbiguousFileRoot>,
}

/// A `*_spritesheet.ron` that holds several records, so its file root cannot
/// name one of them. For example, `creator_lab_props` packs 8 props into one
/// PNG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmbiguousFileRoot {
    pub file_root: String,
    /// Every member the file declares, in the order it was authored.
    pub targets: Vec<String>,
}

impl std::fmt::Display for AmbiguousFileRoot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "file root `{}` holds {} records ({}) — it names all of them and \
             therefore none, so it is NOT indexed by file root. Look each of \
             these up by its own member key instead.",
            self.file_root,
            self.targets.len(),
            self.targets.join(", "),
        )
    }
}

/// One target claimed twice with different frame geometry. The winner crops
/// the loser's image with the wrong grid, if anything resolves art by that
/// target. This crate sees the collision, but only a caller with a catalog
/// knows which targets are resolved (a rig name like `toon` is not; a
/// character id is). This type carries the fact to that caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowedTarget {
    pub target: String,
    pub loser_image: String,
    pub loser_frame: (u32, u32),
    pub winner_image: String,
    pub winner_frame: (u32, u32),
}

impl std::fmt::Display for ShadowedTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "target `{}` claimed twice with DIFFERENT frame geometry — {}x{} \
             (image `{}`) is replaced by {}x{} (image `{}`). One of these \
             manifests is stale; the survivor crops with the wrong grid.",
            self.target,
            self.loser_frame.0,
            self.loser_frame.1,
            self.loser_image,
            self.winner_frame.0,
            self.winner_frame.1,
            self.winner_image,
        )
    }
}

impl SheetRegistry {
    pub fn canonical_key<'a>(&'a self, target: &'a str) -> Option<&'a str> {
        if self.sheets.contains_key(target) { Some(target) } else { self.aliases.get(target).map(String::as_str) }
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.sheets.keys().chain(self.aliases.keys()).map(String::as_str)
    }

    pub fn get(&self, target: &str) -> Option<&SheetRecord> {
        self.sheets.get(self.canonical_key(target)?)
    }

    /// The record of `target` at the texture scale with this suffix
    /// (`TextureResolutionScale::asset_id_suffix`), or the full one when the
    /// target has none there. A package for a small device has no full page
    /// of a sheet that has the smaller ones, so a loader that takes
    /// [`Self::get`] and draws its image shows nothing on that device.
    pub fn get_at_scale(&self, target: &str, suffix: Option<&str>) -> Option<&SheetRecord> {
        suffix
            .and_then(|suffix| self.get(&format!("{}.{suffix}", self.canonical_key(target)?)))
            .or_else(|| self.get(target))
    }

    /// Every target a later manifest took from an earlier one with a different
    /// grid, in insertion order. The caller decides which ones matter, because
    /// only it knows which targets resolve art. See [`ShadowedTarget`].
    pub fn shadowed_targets(&self) -> &[ShadowedTarget] {
        &self.shadowed
    }

    /// Every file root a file-root-keyed build refused as ambiguous.
    ///
    /// Same division of labour as [`Self::shadowed_targets`]: this crate can see
    /// that a root names several records, but not whether anything resolves art
    /// by that root — only a caller with a catalog knows that.
    pub fn ambiguous_file_roots(&self) -> &[AmbiguousFileRoot] {
        &self.ambiguous_roots
    }

    pub fn len(&self) -> usize {
        self.sheets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &SheetRecord)> {
        self.sheets.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Look up the body metrics + frame size for a sprite target.
    /// Used by gameplay code (boss combat_size derivation, hurtbox
    /// math) so the sprite RON is the single source of truth for
    /// where the visible body sits inside the frame.
    ///
    /// Returns `(metrics, frame_width, frame_height)` when the
    /// target exists *and* has body_metrics; `None` otherwise.
    pub fn body_metrics(&self, target: &str) -> Option<(&BodyMetrics, u32, u32)> {
        let record = self.sheets.get(self.canonical_key(target)?)?;
        let metrics = record.body_metrics.as_ref()?;
        Some((metrics, record.frame_width, record.frame_height))
    }

    /// Build a registry from a baked `(file_root, ron_text)` table of
    /// `*_spritesheet.ron` manifests, keyed by [the one rule](index_baked_table).
    ///
    /// Pure (no Bevy `App`). The host crate owns the baked table and passes it
    /// in, so this crate stays content-free.
    pub fn from_baked_table<T: AsRef<str>>(table: &[(&str, T)]) -> Self {
        let table: Vec<(&str, &str)> = table.iter().map(|(key, text)| (*key, text.as_ref())).collect();
        let table = table.as_slice();
        Self::from_index(index_baked_table(table))
    }

    /// The registry of a parsed table, with its parse reported in the log.
    pub(crate) fn from_index(mut index: BakedIndex) -> Self {
        for refused in &index.shadowed { index.sheets.remove(&refused.target); }
        let aliases = library_aliases(index.sheets.keys().map(String::as_str));
        let registry = Self {
            aliases,
            sheets: index.sheets,
            shadowed: index.shadowed,
            ambiguous_roots: index.ambiguous_roots,
        };

        info!(
            "SheetRegistry: loaded {} sheets from baked table ({} failed)",
            registry.sheets.len(),
            index.failed.len(),
        );
        for (file, err) in index.failed {
            warn!("SheetRegistry: failed to parse baked {file}: {err}");
        }
        // Log at debug, not warn: a packed prop atlas is a valid authoring
        // choice, and noisy boot warnings teach people to ignore the channel.
        if !registry.ambiguous_roots.is_empty() {
            debug!(
                "SheetRegistry: {} packed file root(s) index their records by \
                 target instead. First: {}",
                registry.ambiguous_roots.len(),
                registry.ambiguous_roots[0],
            );
        }
        if !registry.shadowed.is_empty() {
            debug!(
                "SheetRegistry: {} key(s) claimed twice with different frame \
                 geometry. Under file-root keying this means one sheet FILENAME \
                 exists in two directories with different art — the same-name \
                 duplicate is normally byte-identical. First: {}. Full list: \
                 `SheetRegistry::shadowed_targets()`.",
                registry.shadowed.len(),
                registry.shadowed[0],
            );
        }
        registry
    }
}

/// What [`index_baked_table`] produces, before anything decides how loudly to
/// say it.
#[derive(Default)]
pub(crate) struct BakedIndex {
    pub(crate) sheets: HashMap<String, SheetRecord>,
    shadowed: Vec<ShadowedTarget>,
    ambiguous_roots: Vec<AmbiguousFileRoot>,
    failed: Vec<(String, String)>,
}

impl BakedIndex {
    /// A record enters under `key`, which becomes its [`SheetRecord::key`].
    ///
    /// The authored `target` is not changed, so the record keeps both its
    /// lookup key and the rig adapter that drew it.
    fn insert(&mut self, key: String, mut record: SheetRecord) {
        if let Err(error) = record.mirror_slots() {
            self.failed.push((key, error));
            return;
        }
        if let Some(prior) = self.sheets.get(&key) {
            self.failed.push((key.clone(), format!("Two records claim `{key}`: {} and {}", prior.image, record.image)));
            {
                self.shadowed.push(ShadowedTarget {
                    target: key.clone(),
                    loser_image: prior.image.clone(),
                    loser_frame: (prior.frame_width, prior.frame_height),
                    winner_image: record.image.clone(),
                    winner_frame: (record.frame_width, record.frame_height),
                });
            }
        }
        record.key = key.clone();
        self.sheets.insert(key, record);
    }
}

/// The keying rule for a baked sheet table: key a sheet by its file root,
/// because a file root names a product (one published page), and this
/// registry serves product lookups. See
/// `docs/planning/maintainer-decisions.md` (2026-08-22).
///
/// Never key by `record.target`. A renderer target is an authoring choice (the
/// rig adapter that drew the sheet), and many sheets share one (`robot`,
/// `toon`, `goblin`). Keyed by target, the last manifest loaded wins. A
/// renderer target string must not become a character package's identity.
///
/// Exception: a file that holds several records ([`AmbiguousFileRoot`]) keys
/// each record by its own target. Those roots are reported so a catalog-aware
/// caller can notice one it expected to resolve.
///
/// Do not skip quality variants. `build.rs` bakes them as `<root>.0_5x`,
/// `.0_25x`, and `.potato`, which are distinct keys.
pub(crate) fn index_baked_table(table: &[(&str, &str)]) -> BakedIndex {
    let (parsed, failed, _) = parse_sheet_files(table, None);
    index_parsed(table, &parsed, failed)
}

/// The records of each sheet file of `table`, keyed by file root, each file
/// that does not parse with its error, and how many files were parsed. A file
/// whose text is the text `previous` (a table and its parsed files) holds for
/// the same root is not parsed again: a publication then parses only what
/// changed.
pub(crate) fn parse_sheet_files(
    table: &[(&str, &str)],
    previous: Option<(&[(&'static str, std::sync::Arc<str>)], &HashMap<String, Vec<SheetRecord>>)>,
) -> (HashMap<String, Vec<SheetRecord>>, Vec<(String, String)>, usize) {
    // Each file parses on its own, and the parse of every sheet record was
    // the largest single cost of a launch (2026-12-08: 17.6% of the main
    // thread), so the files parse in parallel and merge in table order.
    let outcomes = parallel_map(table, |(file_root, text)| {
        let kept = previous.and_then(|(rons, files)| {
            let at = rons.binary_search_by(|(root, _)| (*root).cmp(file_root)).ok()?;
            (rons[at].1.as_ref() == *text).then(|| files.get(*file_root)).flatten()
        });
        match kept {
            Some(records) => (false, Ok(records.clone())),
            None => (true, ron::from_str::<Vec<SheetRecord>>(text).map_err(|err| err.to_string())),
        }
    });
    let mut parsed = HashMap::new();
    let mut failed = Vec::new();
    let mut parsed_now = 0;
    for ((file_root, _), (fresh, outcome)) in table.iter().zip(outcomes) {
        parsed_now += usize::from(fresh);
        match outcome {
            Ok(records) => {
                parsed.insert((*file_root).to_owned(), records);
            }
            Err(err) => failed.push(((*file_root).to_owned(), err)),
        }
    }
    (parsed, failed, parsed_now)
}

thread_local! {
    /// The most threads that [`parallel_map`] starts from this thread.
    static PARALLEL_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}

/// Let the sprite work that this thread asks for use `threads` threads at the
/// most. A thread that prepares sheets while a game runs leaves it the cores.
pub fn limit_parallel_work_of_this_thread(threads: usize) {
    PARALLEL_WORK.set(threads.max(1));
}

/// How many threads this thread may use for sprite work.
pub(crate) fn parallel_workers() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from).min(PARALLEL_WORK.get())
}

/// `f` of each item, in the items' order, computed on up to
/// [`parallel_workers`] threads. For independent per-file work: the result is
/// the sequential map's.
pub(crate) fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let workers = parallel_workers().min(items.len());
    if workers <= 1 {
        return items.iter().map(&f).collect();
    }
    let chunk = items.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| scope.spawn(|| part.iter().map(&f).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    })
}

/// The index of the parsed files of `table`, in the table's order: a later
/// record of one key shadows an earlier one, as the table orders them.
pub(crate) fn index_parsed(
    table: &[(&str, &str)],
    parsed: &HashMap<String, Vec<SheetRecord>>,
    failed: Vec<(String, String)>,
) -> BakedIndex {
    let mut index = BakedIndex { failed, ..BakedIndex::default() };
    for (file_root, _) in table {
        let Some(mut records) = parsed.get(*file_root).cloned() else {
            continue;
        };
        let source = quality_variant_marker(file_root)
            .and_then(|marker| sprite_tree::TIERS.iter().find(|(_, key)| *key == marker))
            .map(|(folder, _)| file_root.replacen("/sprites/full/", &format!("/{folder}/"), 1));
        let source = source.as_deref().unwrap_or(file_root);
        for record in &mut records {
            record.image = crate::library::image_in(source, &record.image);
            record.images = record.images.iter().map(|image| crate::library::image_in(source, image)).collect();
        }
        match records {
            records if records.is_empty() => {}
            records if records.len() == 1 => {
                let record = records.into_iter().next().expect("len checked");
                index.insert((*file_root).to_owned(), record);
            }
            records => {
                index.ambiguous_roots.push(AmbiguousFileRoot {
                    file_root: (*file_root).to_owned(),
                    targets: records.iter().map(|r| r.target.clone()).collect(),
                });
                // A packed atlas's own targets carry no scale marker, so the
                // variant tiers would collide with the base on `genesis_vat`.
                // The marker rides the file root; put it back on each record.
                let marker = quality_variant_marker(file_root);
                for record in records {
                    let key = match marker {
                        Some(marker) => format!("{}.{marker}", record.target),
                        None => record.target.clone(),
                    };
                    let key = if file_root.contains("://") {
                        let product = marker.map_or(*file_root, |marker| file_root.strip_suffix(&format!(".{marker}")).unwrap());
                        match marker { Some(marker) => format!("{product}/{}.{marker}", record.target), None => format!("{product}/{}", record.target) }
                    } else { key };
                    index.insert(key, record);
                }
            }
        }
    }
    index
}

/// The tier marker `build.rs::baked_key_for_path` appended, if any.
fn quality_variant_marker(file_root: &str) -> Option<&'static str> {
    ["0_5x", "0_25x", "potato"]
        .into_iter()
        .find(|marker| file_root.ends_with(&format!(".{marker}")))
}

/// Build a [`SheetRegistry`] from the build-script baked RON table.
///
/// This is headless-friendly and keeps render/tooling callers from depending on
/// the actor crate just to inspect generated sprite metadata.
pub fn baked_sheet_registry(content: &crate::SpriteContent) -> SheetRegistry {
    // A copy of the current generation's registry: the table is parsed once
    // for each generation, not again for each caller.
    baked_sheet_rons::current(&content).registry().clone()
}

/// The baked registry of the current sheet generation. Construction reads it,
/// so a headless and a visible build size a body from the same sheet.
pub fn shared_baked_sheet_registry(content: &crate::SpriteContent) -> &SheetRegistry {
    baked_sheet_rons::current(&content).registry()
}

/// Bevy plugin that installs and populates the baked character sheet registry.
pub struct SpriteContentPlugin;

/// Present once [`SpriteContentPlugin`] has built. See its `is_unique`.
#[derive(Resource)]
struct SpriteContentInstalled;

impl Plugin for SpriteContentPlugin {
    /// Idempotent, because several plugins need this: a render system that
    /// draws from a sheet cannot run without it. `WorldLabelLayoutPlugin` does
    /// the same. A marker resource is used, not `is_plugin_added`, because a
    /// plugin group can ask during its build.
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<SpriteContentInstalled>() {
            return;
        }
        app.insert_resource(SpriteContentInstalled);
        app.init_resource::<SpriteContent>()

            // Provider-authored sheets. Initialized here so a provider can
            // register in any plugin order. Never rebuilt from the baked table:
            // authored records are content, not cache.
            .init_resource::<crate::character::sheets::AuthoredSheets>()
            .add_systems(Startup, init_sheet_registry);
    }
}

fn init_sheet_registry(content: bevy::prelude::Res<crate::SpriteContent>) {
    warm_baked_indexes(&content);
}

/// Prepare the derived indexes for one admitted sprite generation.
pub fn warm_baked_indexes(content: &crate::SpriteContent) {
    crate::character::sheets::warm_record_index(&content);
    let _ = crate::fx::authored_effects(&content);
    let _ = crate::portrait::available_portrait_targets(&content);
    let _ = crate::baked_sheet_rons::current(content).pack_catalogs();
}

/// Register a sheet that a provider authored, keyed by the file root a catalog
/// row names (`manifest: "outlander_spritesheet.ron"` is file root `outlander`).
///
/// This pairs with `CharacterCatalogFragment`: the fragment says who the
/// characters are, and this says what their sheets look like. A third party
/// can add sheets without a change to the engine's asset tree.
pub trait AuthoredSheetAppExt {
    /// Panics on malformed RON, with the file root in the message. A broken
    /// sheet at plugin build is a broken character. Fail early, not as a
    /// placeholder rectangle later.
    fn register_character_sheet_ron(&mut self, file_root: &str, ron: &str) -> &mut Self;

    /// Register sheets from plain pictures ([`grid`]).
    ///
    /// Panics on a sheet that cannot be drawn, with its name and the reason.
    fn register_sprite_grids(&mut self, sheets: &grid::GridSheets) -> &mut Self;
}

impl AuthoredSheetAppExt for App {
    fn register_character_sheet_ron(&mut self, file_root: &str, ron: &str) -> &mut Self {
        self.init_resource::<crate::character::sheets::AuthoredSheets>();
        let mut authored = self
            .world_mut()
            .resource_mut::<crate::character::sheets::AuthoredSheets>();
        match authored.insert_ron(file_root, ron) {
            Ok(_) => {}
            Err(message) => panic!("{message}"),
        }
        let sheets = authored.clone();
        self.init_resource::<SpriteContent>();
        self.world_mut().resource_mut::<SpriteContent>().set_registered(&sheets);
        self
    }

    fn register_sprite_grids(&mut self, sheets: &grid::GridSheets) -> &mut Self {
        self.init_resource::<crate::character::sheets::AuthoredSheets>();
        let mut authored = self.world_mut().resource_mut::<crate::character::sheets::AuthoredSheets>();
        for (name, grid) in sheets {
            if let Err(problem) = authored.insert_grid(name, grid) {
                panic!("{problem}");
            }
        }
        let sheets = authored.clone();
        self.init_resource::<SpriteContent>();
        self.world_mut().resource_mut::<SpriteContent>().set_registered(&sheets);
        self
    }
}

#[cfg(test)]
mod tests;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct SpriteSheetDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for SpriteSheetDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}

/// Short references exist only when one library owns them.
pub(crate) fn library_aliases<'a>(keys: impl Iterator<Item = &'a str>) -> HashMap<String, String> {
    let mut aliases = HashMap::new();
    let mut ambiguous = bevy::platform::collections::HashSet::new();
    for key in keys {
        let Some((_, logical)) = key.strip_prefix("content://").and_then(|rest| rest.split_once('/')) else { continue };
        for alias in [logical, logical.rsplit('/').next().unwrap_or(logical)] {
            if let Some(previous) = aliases.insert(alias.to_owned(), key.to_owned()) {
                if previous != key { ambiguous.insert(alias.to_owned()); }
            }
        }
    }
    aliases.retain(|alias, _| !ambiguous.contains(alias));
    aliases
}

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
