//! Sprite-sheet specs for every character target plus per-spec
//! geometry helpers (`sprite_render_size`, `feet_anchor_for`,
//! `build_character_sprite`).
//!
//! Generator output (`tools/ambition_sprite2d_renderer`) writes a
//! `*_spritesheet.ron` next to each PNG. The RON manifest is the canonical
//! source for generator-known geometry (frame sizes, rows, anchors); this file
//! adds gameplay tuning the generator cannot infer.

#![allow(unused_imports)]
use bevy::platform::collections::HashMap;
use std::sync::OnceLock;

use bevy::math::URect;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::anim::CharacterAnim;
use super::CharacterSpriteAsset;
use crate::frames::PreparedFrames;
pub use crate::{trimmed_render, FrameTrim};
use crate::{AtlasPage, NormPoint, SheetRecord};

/// One animation row's runtime metadata. The pixel geometry (rects, pages,
/// trim) lives in the underlying [`SheetRecord`] and is read through the shared
/// [`ambition_sprite_sheet`] frame algebra; this is just the per-row timing the
/// animator advances on.
#[derive(Clone, Copy, Debug)]
pub struct RowInfo {
    pub frame_count: usize,
    pub duration_secs: f32,
}

/// Frame layout for one of the generated sheets.
///
/// Rows are sparse and ordered exactly as the generator emits them, so a
/// sandbag can list only idle/hit/death while the player can still list
/// the full movement/combat set.
///
/// The dynamic fields (`label_width`, `frame_width`, `frame_height`,
/// `rows`, `feet_anchor_y`) come from the RON manifest at first access;
/// the tuning fields (`collision_scale`, `frame_sample_inset`,
/// `y_offset`) live in this file because they're gameplay decisions
/// about how a sprite is *used*, not facts about how it was drawn.
#[derive(Clone, Debug)]
pub struct CharacterSheetSpec {
    pub label_width: u32,
    /// Pixel offset from the top of the sheet PNG before the first row. Defaults to 0 for sheets
    /// whose row 0 starts at the top of the image.
    pub y_offset: u32,
    /// Per-frame width in source-image pixels. The generator crops each
    /// sheet to the union of opaque-pixel bboxes across every frame,
    /// so this is *not* always 128 — pirate is 103, shark is 162.
    /// Authoritative value lives in the paired `*_spritesheet.ron`.
    pub frame_width: u32,
    pub frame_height: u32,
    /// Page image filenames (just the file name, resolved against the page-0
    /// image's directory at load time). `[record.image]` for a single-page
    /// sheet; one entry per page for a split sheet. Indexed by frame page.
    pub page_images: Vec<String>,
    /// The first row for each [`CharacterAnim`], in enum order. A value is the
    /// zero-based row index plus one. Rows without an enum value stay in `record`.
    anim_slots: std::sync::Arc<[Option<std::num::NonZeroUsize>]>,
    /// Per row slot: the slot of its MIRROR row (`SheetRow::mirror_of`), drawn
    /// instead of flipping it. Empty for a sheet with no mirror rows, which is
    /// every symmetric character.
    mirror_slots: Vec<Option<usize>>,
    /// The published sheet record and its frame layout. Shared: a fighter's
    /// has thousands of rectangles, and each body and each effect holds a spec.
    pub(crate) record: std::sync::Arc<SheetRecord>,
    frames: PreparedFrames,
    /// Used only by the fallback in [`sprite_render_size_scaled`], for a sheet
    /// that publishes no body (almost every sheet publishes one).
    ///
    /// It scales the collision box's largest dimension to the rendered sprite
    /// height. The normal path sizes the quad from the sheet's body rectangle
    /// instead, which needs no per-sheet correction.
    pub collision_scale: f32,
    /// Sprite anchor y (normalized; negative shifts the sprite up so feet
    /// land near the collision-box bottom). Authoritative value lives in
    /// the RON's `body_metrics.feet_anchor_norm.y`.
    pub feet_anchor_y: f32,
    /// Sprite anchor x (normalized: the body's centre as a fraction of the
    /// frame, measured from the frame's centre). Authoritative value lives in
    /// the RON's `body_metrics.feet_anchor_norm.x`.
    ///
    /// Do not hard-code `0.0`. That centres the art on the frame, but the
    /// packer's crop can leave the body off-centre (up to 25% of the frame),
    /// and the art then draws beside its own collision box.
    pub feet_anchor_x: f32,
    /// Pixel inset on every URect to prevent bilinear filtering from
    /// pulling neighboring frame pixels at the seam.
    pub frame_sample_inset: u32,
    /// The sheet's row names, resolved once: a drawing binds its chain
    /// through this every frame ([`Self::clip_slot`]).
    row_names: std::sync::Arc<ambition_platformer2d_shared_tangle::binding::Resolver<crate::binding::AnimRow>>,
    /// Loop rules in row order. A published rule takes precedence.
    row_playback: std::sync::Arc<[RowPlayback]>,
}

#[derive(Clone, Copy, Debug)]
struct RowPlayback {
    authored_loop: Option<bool>,
    default_loop: bool,
}

/// The gameplay-tuning fields that don't appear in the RON manifest.
/// One `SheetTuning` per sprite id is the smallest hand-typed delta
/// between the RON and a runnable `CharacterSheetSpec`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetTuning {
    collision_scale: f32,
    feet_anchor_y_override: Option<f32>,
    frame_sample_inset: u32,
}

impl Default for SheetTuning {
    fn default() -> Self {
        DEFAULT_TUNING
    }
}

impl SheetTuning {
    /// Build runtime tuning from a catalog row's authored sprite-tuning fields.
    pub fn from_parts(
        collision_scale: f32,
        frame_sample_inset: u32,
        feet_anchor_y: Option<f32>,
    ) -> Self {
        Self {
            collision_scale,
            feet_anchor_y_override: feet_anchor_y,
            frame_sample_inset,
        }
    }
}

impl CharacterSheetSpec {
    /// The sheet key this spec was loaded from. Use it to ask for the record
    /// again. Outside consumers (the moveset inspector's atlas table) join on it.
    pub fn sheet_key(&self) -> &str {
        &self.record.key
    }

    /// The sheet's key without a quality tier's marker (`robot.0_5x` is
    /// `robot`): the name every published product of this sheet is keyed by,
    /// its part flipbook included (a tier's table is found from it).
    pub fn base_sheet_key(&self) -> &str {
        let key = self.sheet_key();
        ["0_5x", "0_25x", "potato"]
            .into_iter()
            .find_map(|marker| key.strip_suffix(marker).and_then(|rest| rest.strip_suffix('.')))
            .unwrap_or(key)
    }

    /// The renderer target this sheet was published for (`"pirate_raider"`),
    /// which keys its other published products (body rig, part flipbook).
    pub fn target(&self) -> &str {
        &self.record.target
    }

    /// The name of `record.rows[row]` (`"idle"`, `"slash"`): the clip name a
    /// sibling realization of this sheet keys its frames by.
    pub fn row_name(&self, row: usize) -> Option<&str> {
        self.record.rows.get(row).map(|row| row.animation.as_str())
    }

    /// The named anchors of frame `frame` of `record.rows[row]`
    /// ([`crate::FrameRect::anchors`]). `None` for a row or frame the sheet
    /// does not have.
    pub fn frame_anchors(
        &self,
        row: usize,
        frame: usize,
    ) -> Option<&std::collections::BTreeMap<String, crate::NormPoint>> {
        self.record.rows.get(row)?.rects.get(frame).map(|rect| &rect.anchors)
    }

    /// The sheet's authored gameplay body in its frame for the pose `anim`,
    /// in pixels of the frame: the box the body's collision box is drawn on
    /// (`posed_body_geometry`). `None` for a sheet whose body box is measured
    /// from its art, not authored.
    pub fn authored_body_box(&self, anim: CharacterAnim) -> Option<crate::PixelRect> {
        let metrics = self.record.body_metrics.as_ref()?;
        metrics.authored_body.then(|| self.record.pose_body_bbox(anim)).flatten()
    }

    /// The pose's body, frame and offset in world units.
    pub fn posed_body_geometry(&self, anim: CharacterAnim, world_per_pixel: f32) -> Option<PosedBodyGeometry> {
        posed_body_geometry_of(&self.record, anim, world_per_pixel)
    }

    /// The names of all rows, in row order.
    pub fn row_names(&self) -> impl Iterator<Item = &str> {
        self.record.rows.iter().map(|row| row.animation.as_str())
    }

    /// Which `record.rows` index first draws this pose, if any.
    pub fn row_for_anim(&self, anim: CharacterAnim) -> Option<usize> {
        self.anim_slots.get(anim as usize).copied().flatten().map(|slot| slot.get() - 1)
    }

    /// Lift this spec's resolution-independent gameplay tuning back out as a
    /// [`SheetTuning`] — collision scale, frame-sample inset, and the resolved
    /// feet anchor (pinned as an override so a record with no `body_metrics`,
    /// e.g. a pack-synthesized record, renders with the SAME anchor).
    /// This is how the pack path inherits a base spec's tuning verbatim.
    pub fn tuning(&self) -> SheetTuning {
        SheetTuning::new(self.collision_scale, self.frame_sample_inset)
            .with_feet_anchor_y(self.feet_anchor_y)
    }

    /// Which way this sheet's art was drawn. See
    /// [`SheetRecord::authored_faces_left`]. It is read from the record, not
    /// copied, so the spec cannot disagree with its manifest.
    ///
    /// The renderer XORs this into the facing flip, as the boss path does with
    /// [`crate::boss::BossSheetSpec::flip_x`].
    pub fn authored_faces_left(&self) -> bool {
        self.record.authored_faces_left
    }

    /// The cap, the tile and the end of a sheet that is a column that tiles
    /// ([`crate::ColumnTile`]), measured on the atlas rect of its idle frame.
    /// `None` for a sheet that is one picture.
    ///
    /// The atlas rect is the frame trimmed to its art and moved in by
    /// [`Self::frame_sample_inset`], so the cap and the end are what is left
    /// of them inside that rect.
    pub fn column_slices(&self) -> Option<ColumnSlices> {
        let tile = self.record.column_tile?;
        let rect = self.texture_rect_for_flat_index(self.flat_index(CharacterAnim::Idle, 0))?.size().as_vec2();
        let trim = self.frame_trim(CharacterAnim::Idle, 0);
        // Rows of the logical frame, from its top, where the atlas rect starts
        // and ends.
        let top = trim.offset.y as f32 + self.frame_sample_inset as f32;
        let bottom = top + rect.y;
        let logical = trim.logical.y as f32;
        let cap = (tile.start * logical - top).max(0.0);
        let end = (bottom - tile.end * logical).max(0.0);
        let tile = rect.y - cap - end;
        (tile >= 1.0 && rect.x >= 1.0).then_some(ColumnSlices { rect, cap, tile, end })
    }
}

/// A column that tiles, in texels of the atlas rect of its sheet's idle frame
/// ([`CharacterSheetSpec::column_slices`]). `cap + tile + end` is the height
/// of the rect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnSlices {
    /// The size of the atlas rect.
    pub rect: Vec2,
    /// The rows at the top that are drawn one time.
    pub cap: f32,
    /// The rows that repeat.
    pub tile: f32,
    /// The rows at the bottom that are drawn one time.
    pub end: f32,
}

impl ColumnSlices {
    /// How the column fills a box `size` (world units): the scale of the cap
    /// and of the end, the number of tiles, and the scale of a tile's height.
    ///
    /// The width of the box sets the scale, as it does for the art of a
    /// narrow prop. A whole number of tiles is drawn, so the last tile ends
    /// where the end starts and the pattern is not cut: each tile is made
    /// taller to take up what is left, by less than one tile in all. A box
    /// too short for the cap, one tile and the end keeps all three and makes
    /// them shorter.
    pub fn fill(&self, size: Vec2) -> ColumnFill {
        let scale = (size.x.max(0.01) / self.rect.x).min(size.y.max(0.01) / self.rect.y);
        let between = size.y - (self.cap + self.end) * scale;
        let tiles = (between / (self.tile * scale) + 1e-4).floor().max(1.0);
        ColumnFill {
            scale,
            tiles: tiles as u32,
            tile_scale: between / (self.tile * tiles),
        }
    }
}

/// [`ColumnSlices::fill`]: how a column fills one box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnFill {
    /// World units for each texel of the cap and of the end, and for each
    /// texel of width.
    pub scale: f32,
    /// The number of whole tiles between the cap and the end.
    pub tiles: u32,
    /// World units for each texel of a tile's height. Not less than `scale`
    /// in a box that holds one tile or more at `scale`.
    pub tile_scale: f32,
}

impl SheetTuning {
    pub const fn new(collision_scale: f32, frame_sample_inset: u32) -> Self {
        Self {
            collision_scale,
            feet_anchor_y_override: None,
            frame_sample_inset,
        }
    }

    pub const fn with_feet_anchor_y(mut self, feet_anchor_y: f32) -> Self {
        self.feet_anchor_y_override = Some(feet_anchor_y);
        self
    }
}

/// Sheet declarations supplied directly by a game provider.
/// These declarations have explicit priority over library records. Conflicting
/// provider declarations are refused.
#[derive(bevy::prelude::Resource, Clone, Debug, Default)]
pub struct AuthoredSheets {
    by_target: std::collections::BTreeMap<String, AuthoredRecord>,
    /// The pictures that are drawn with sharp pixels, by asset path.
    pixel_art: std::collections::BTreeSet<String>,
}

/// One authored record plus the provenance a collision report needs: which file
/// declared it, and what that file said. The declaration text is what makes
/// "the same provider registered twice" distinguishable from "two providers
/// disagree" without a `PartialEq` bound across the whole `SheetRecord` graph.
#[derive(Clone, Debug)]
struct AuthoredRecord {
    record: SheetRecord,
    origin: String,
    declaration: std::sync::Arc<str>,
}

impl AuthoredSheets {
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.by_target.keys().map(String::as_str)
    }

    /// The same mechanical projection used for library sheet records.
    pub fn deterministic_dump(&self) -> String {
        crate::sheet_mechanics::sheet_mechanics_digest(self.by_target.values().map(|held| &held.record))
    }

    /// Index a sheet from a plain picture ([`crate::grid`]).
    pub fn insert_grid(&mut self, name: &str, grid: &crate::grid::GridSheet) -> Result<(), String> {
        let problems = grid.problems(name);
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        self.insert_ron(name, &grid.manifest(name))?;
        if !grid.smooth {
            self.pixel_art.insert(crate::grid::picture_path(name));
        }
        Ok(())
    }

    /// Whether the picture at `path` is drawn with sharp pixels.
    pub fn is_pixel_art(&self, path: &str) -> bool {
        self.pixel_art.contains(path)
    }

    /// Parse one sheet RON and atomically index every record it declares.
    ///
    /// Single-record files use `file_root` as their target. A target may be
    /// claimed once; an identical re-registration from the same declaration is a
    /// no-op, while a conflicting claim is an error. Validation completes before
    /// any record is inserted.
    pub fn insert_ron(&mut self, file_root: &str, ron: &str) -> Result<usize, String> {
        let records: Vec<SheetRecord> = ron::from_str(ron)
            .map_err(|error| format!("authored sheet '{file_root}' is malformed RON: {error}"))?;
        if records.is_empty() {
            return Err(format!("authored sheet '{file_root}' declares no records"));
        }
        let declaration: std::sync::Arc<str> = std::sync::Arc::from(ron);
        // The same keying rule as the baked index: a single-record file is
        // keyed by its root, a packed file by each member's target. Set
        // `SheetRecord::key`; do not overwrite the authored `target`.
        let single = records.len() == 1;
        let mut records: Vec<SheetRecord> = records;
        for record in records.iter_mut() {
            record.key = if single {
                file_root.to_owned()
            } else {
                record.target.clone()
            };
        }

        let mut fresh = Vec::with_capacity(records.len());
        for record in records {
            match self.by_target.get(&record.key) {
                Some(held) if held.origin == file_root && *held.declaration == *declaration => {
                    // Same file, same bytes: idempotent, not a decision.
                }
                Some(held) => {
                    return Err(format!(
                        "authored sheet key '{}' is claimed twice: '{}' declared it \
                         and '{file_root}' redeclares it differently. Two authored \
                         sheets for one key resolve by plugin-build order, so this \
                         is refused rather than silently picked — rename one sheet or \
                         register only one of the two.",
                        record.key, held.origin,
                    ));
                }
                None => fresh.push(record),
            }
        }

        let indexed = fresh.len();
        for record in fresh {
            self.by_target.insert(
                record.key.clone(),
                AuthoredRecord {
                    record,
                    origin: file_root.to_owned(),
                    declaration: std::sync::Arc::clone(&declaration),
                },
            );
        }
        Ok(indexed)
    }

    pub fn get(&self, target: &str) -> Option<&SheetRecord> {
        self.by_target.get(target).map(|held| &held.record)
    }

    pub fn is_empty(&self) -> bool {
        self.by_target.is_empty()
    }

    pub fn targets(&self) -> impl Iterator<Item = &str> {
        self.by_target.keys().map(String::as_str)
    }
}

/// A spec for `target` from the authored registry first, then the baked cache.
/// Engine characters take the same path as before, so this is safe in front
/// of every lookup.
pub fn try_load_spec_for_target_authored(content: &crate::SpriteContent,
    authored: &AuthoredSheets,
    target: &str,
    tuning: &SheetTuning,
) -> Option<CharacterSheetSpec> {
    if let Some(record) = authored.get(target) {
        let spec = spec_from_content(content, record, tuning);
        if spec.maps(CharacterAnim::Idle) {
            return Some(spec);
        }
        tracing::warn!(
            target: "ambition_platformer2d::character_sprites",
            "authored sheet '{target}' has no Idle row; falling back to the baked \
             index (placeholder rectangle if there is none)",
        );
    }
    try_load_spec_for_target(&content, target, tuning)
}

/// Build the baked record index now, so a gameplay frame does not.
///
/// Its first callers run per frame: `sync_sprite_posed_bodies` (sim schedule)
/// and `rendering/actors/animation.rs`. Warming moves the parse cost to
/// `Startup`.
pub fn warm_record_index(content: &crate::SpriteContent) {
    let _ = record_index(&content);
}

/// Index of every baked [`SheetRecord`], keyed by
/// [`crate::index_baked_table`]'s rule (file root; a packed atlas keys each
/// record by its own target): the current sheet generation's registry
/// ([`crate::baked_sheet_rons::current`]), so the index and the table it was
/// parsed from are always of one generation. It is not a content registry,
/// so it has no `install_*` seam (see
/// `docs/architecture/engine-architecture.md`).
fn record_index(content: &crate::SpriteContent) -> &HashMap<String, SheetRecord> {
    &crate::baked_sheet_rons::current(&content).registry().sheets
}

/// The digest of the mechanical projection of every baked sheet record, in
/// key order ([`crate::sheet_mechanics`]): the identity of the body metrics,
/// boxes and row timings of the current sheet generation. Computed once for
/// each generation, on first ask.
///
/// Not in the content fingerprint: whether a difference here refuses a peer
/// session is `Q157`, and its default in force is to leave it out. Ruling (a)
/// is one section beside `characters.baked-landmarks` in the provider's
/// `prepare_platformer_content`.
pub fn baked_sheet_mechanics_digest(content: &crate::SpriteContent) -> &str {
    crate::baked_sheet_rons::current(&content).mechanics_digest()
}

/// The digest of the mechanical projection of `index`, in key order.
pub(crate) fn mechanics_digest_of(index: &HashMap<String, SheetRecord>) -> String {
    let mut keys: Vec<&String> = index.keys().filter(|key| crate::quality_variant_marker(key).is_none()).collect();
    keys.sort_unstable();
    crate::sheet_mechanics::sheet_mechanics_digest(keys.into_iter().map(|key| &index[key]))
}

/// Every sheet key ([`SheetRecord::key`]) of the libraries and of the sheets
/// that a game registered itself, sorted: the names a character's `sheet` reference resolves against. These are keys, never rig
/// targets (many sheets share one rig). The list is baked, so a provider does
/// not need to supply it to catch a typo.
pub fn available_sheet_keys(content: &crate::SpriteContent) -> Vec<&str> {
    let mut out: Vec<&str> = crate::shared_baked_sheet_registry(content).keys().chain(content.registered_keys()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Look up the [`SheetRecord`] under a sheet KEY, of a sheet that a game
/// registered or of a library — the same key
/// [`try_load_spec_for_target`] resolves a spec from, so a caller holding a
/// catalog's sheet reference can read the record's generator-emitted
/// `body_metrics` / frame dims without going through the Bevy
/// [`SheetRegistry`] resource (works headless / pre-asset-load).
pub fn record_for_sheet_key<'a>(content: &'a crate::SpriteContent, key: &str) -> Option<&'a SheetRecord> {
    content.record(key)
}

/// This body's geometry comes from its spritesheet, per pose.
///
/// Presence is the opt-in. A body without it keeps the collision box its
/// spawn authored. The opt-in matters for a sheet with per-animation body
/// metrics; on other sheets every pose resolves to the static idle bbox.
///
/// Only the declaration lives here: which [`record_for_sheet_key`] key the
/// boxes come from, and the world size of one pixel. The per-tick system that
/// writes the collision box, sprite quad, and offset
/// (`sync_sprite_posed_bodies`) works on components this crate does not own,
/// so it lives above. The actor crate declares a posed body by naming this
/// type, and neither crate has to name the other.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct SpritePosedBody {
    /// The sheet manifest target the boxes are read from (`"solid_snake"`).
    pub target: String,
    /// World units per sheet pixel. The ONE authored number: it fixes the
    /// body's on-screen scale, and every box follows from the art at that
    /// scale. Uniform by construction, so the art is never distorted.
    pub world_per_pixel: f32,
}

impl SpritePosedBody {
    pub fn new(target: impl Into<String>, world_per_pixel: f32) -> Self {
        Self {
            target: target.into(),
            world_per_pixel,
        }
    }
}

/// Load a sheet spec for an explicit manifest record key with the given tuning.
/// Returns `None` when the manifest target is absent so catalog-driven sprite
/// loading can fall back to colored rectangles.
pub fn try_load_spec_for_target(content: &crate::SpriteContent, target: &str, tuning: &SheetTuning) -> Option<CharacterSheetSpec> {
    let record = crate::shared_baked_sheet_registry(content).get(target)?;
    let spec = spec_from_content(content, record, tuning);
    if spec.maps(CharacterAnim::Idle) {
        Some(spec)
    } else {
        tracing::warn!(
            target: "ambition_platformer2d::character_sprites",
            "sheet manifest for target '{target}' has no Idle row; skipping (placeholder rectangle)",
        );
        None
    }
}

/// A spec for a sheet whose rows are addressed by name, not by pose.
///
/// Unlike [`try_load_spec_for_target`], this does not refuse a sheet with no
/// idle row. The character path indexes through [`CharacterAnim`] and would
/// panic on such a sheet. An effects sheet has no poses, and its consumer
/// resolves rows through [`CharacterSheetSpec::clip_slot`]. See [`crate::fx`].
pub fn try_load_row_addressed_spec(content: &crate::SpriteContent,
    target: &str,
    tuning: &SheetTuning,
) -> Option<CharacterSheetSpec> {
    crate::shared_baked_sheet_registry(content)
        .get(target)
        .map(|r| spec_from_content(content, r, tuning))
}

/// Load the scaled-variant spec for a manifest target, when its variant
/// record was baked (the generator produced `sprites_<suffix>/…` and `build.rs`
/// embedded it). Returns `None` for `Full` or when no variant record exists, so
/// the caller falls back to the base spec — keeping the atlas rects matched to
/// whichever PNG actually loads.
///
/// The variant record carries scaled frame rects / frame size / body metrics;
/// `tuning` (collision_scale, frame-sample inset, feet anchor) is
/// resolution-independent and is reused verbatim. Gameplay collision is
/// unaffected — it reads the base record via
/// `sprite_body_collision_for_character_id`.
pub fn try_load_spec_for_target_scaled(content: &crate::SpriteContent,
    target: &str,
    tuning: &SheetTuning,
    scale: super::TextureResolutionScale,
) -> Option<CharacterSheetSpec> {
    let suffix = scale.asset_id_suffix()?;
    let record = crate::shared_baked_sheet_registry(content).get(&format!("{target}.{suffix}"))?;
    let spec = spec_from_content(content, record, tuning);
    spec.maps(CharacterAnim::Idle).then_some(spec)
}

/// Load a spec for `target` from the quality-tiered ultrapack catalogs
/// (shared-page packs installed under `assets/sprite_packs/<tier>/`).
///
/// The pack catalog's per-target [`SheetRecord`] view drops straight onto the same frame
/// algebra every other reader uses — freely-packed rows whose per-frame rects carry their own
/// page + trim offset — so a packed target needs no parallel render path.
///
/// The synthesized record has no `body_metrics`: `tuning` must carry the
/// feet anchor / collision scale (lift them from the base per-target spec),
/// and gameplay geometry keeps reading BASE data — packs are visual storage
/// truth only.
pub fn try_load_pack_spec_for_target(content: &crate::SpriteContent,
    target: &str,
    tuning: &SheetTuning,
    scale: super::TextureResolutionScale,
) -> Option<(CharacterSheetSpec, &'static str)> {
    let (tier, catalog) = crate::sprite_packs::catalog_for_scale(&content, target, scale)?;
    pack_spec_in(&content, catalog, target, tuning).map(|spec| (spec, tier))
}

/// The spec of `target` as `catalog` packs it, with what the pack cannot
/// know taken from the target's base manifest.
pub(crate) fn pack_spec_in(content: &crate::SpriteContent,
    catalog: &crate::SpritePackCatalog,
    target: &str,
    tuning: &SheetTuning,
) -> Option<CharacterSheetSpec> {
    let key = crate::shared_baked_sheet_registry(content).canonical_key(target).unwrap_or(target);
    let name = key.rsplit('/').next().unwrap_or(key);
    let mut record = catalog.to_sheet_record(name)?;
    if let Some((library, _)) = key.strip_prefix("content://").and_then(|rest| rest.split_once('/')) {
        let tier = crate::baked_sheet_rons::current(content).pack_catalogs().iter()
            .find(|(_, value)| std::ptr::eq(*value, catalog)).map(|(key, _)| key.rsplit('/').next().unwrap_or(key));
        if let Some(tier) = tier {
            record.image = format!("content://{library}/sprite_packs/{tier}/{}", record.image);
            record.images = record.images.iter().map(|image| format!("content://{library}/sprite_packs/{tier}/{image}")).collect();
        }
    }
    // A pack is storage for the same drawing, so inherit the drawing's facing
    // from the base manifest, as the caller inherits `tuning`. The synthesized
    // record cannot know it. Without this, a left-drawn sheet (Patent Clerk)
    // faces backward on the ultrapack path.
    record.authored_faces_left = record_for_sheet_key(&content, target)
        .map(|base| base.authored_faces_left)
        .unwrap_or(false);
    // The same for a column that tiles: fractions of the frame, so they hold
    // for the pack's copy of the drawing.
    record.column_tile = record_for_sheet_key(&content, target).and_then(|base| base.column_tile);
    let spec = spec_from_content(content, &record, tuning);
    spec.maps(CharacterAnim::Idle).then_some(spec)
}

pub fn try_load_spec_for_character_id(content: &crate::SpriteContent, character_id: &str) -> Option<CharacterSheetSpec> {
    let index = crate::shared_baked_sheet_registry(content);
    let record = index.get(character_id).or_else(|| {
        character_id
            .strip_prefix("npc_")
            .and_then(|stripped| index.get(stripped))
    })?;
    let spec = spec_from_content(content, record, &DEFAULT_TUNING);
    // `flat_index` falls back to `Idle` for an animation with no row, and the
    // actor renderer panics without an Idle row. Skip such manifests; the
    // caller falls back to a colored rectangle.
    if spec.maps(CharacterAnim::Idle) {
        Some(spec)
    } else {
        tracing::warn!(
            target: "ambition_platformer2d::character_sprites",
            "character_sprites: skip spec for catalog id '{character_id}' \
             (manifest has no recognized Idle row; rows = {:?})",
            spec.mapped_anims().collect::<Vec<_>>(),
        );
        None
    }
}

/// The spec of a loose sheet manifest: a `_spritesheet.ron` read from a file
/// rather than the content library (a `sprites.sh --reference` paint), with the
/// tuning a catalog id gets. `key` names it as the library would.
pub fn spec_from_manifest_text(key: &str, text: &str) -> Result<CharacterSheetSpec, String> {
    let index = crate::index_baked_table(&[(key, text)]);
    if !index.failed.is_empty() {
        return Err(format!("{:?}", index.failed));
    }
    let (_, record) = index.sheets.into_iter().next().ok_or_else(|| format!("`{key}` holds no sheet"))?;
    Ok(spec_from_record(&record, &DEFAULT_TUNING))
}

/// Fallback tuning for catalog entries with no hardcoded `SheetTuning`.
/// `collision_scale = 1.5` keeps the sprite neither tiny nor oversized, and
/// `frame_sample_inset = 1` matches most tunings.
const DEFAULT_TUNING: SheetTuning = SheetTuning::new(1.5, 1);

pub(crate) fn spec_from_record(record: &SheetRecord, tuning: &SheetTuning) -> CharacterSheetSpec {
    // Manifest-authored tuning overrides Rust fallback tuning.
    let (collision_scale, frame_sample_inset) = match record.tuning {
        Some(t) => (t.collision_scale, t.frame_sample_inset),
        None => (tuning.collision_scale, tuning.frame_sample_inset),
    };
    let mut anim_slots = Vec::new();
    for (index, row) in record.rows.iter().enumerate() {
        let Some(pose) = CharacterAnim::from_name(&row.animation) else { continue };
        let pose = pose as usize;
        if pose >= anim_slots.len() {
            anim_slots.resize(pose + 1, None);
        }
        if anim_slots[pose].is_none() {
            anim_slots[pose] = std::num::NonZeroUsize::new(index + 1);
        }
    }
    // The same authored point as `feet_anchor_y`, but with no override. A `y`
    // override is a gameplay choice about where feet plant; the horizontal
    // centre is a measurement of the art.
    let feet_anchor_x = record
        .body_metrics
        .as_ref()
        .and_then(|b| b.feet_anchor_norm)
        .map(|p: NormPoint| p.x)
        .unwrap_or(0.0);
    let feet_anchor_y = tuning.feet_anchor_y_override.unwrap_or_else(|| {
        record
            .body_metrics
            .as_ref()
            .and_then(|b| b.feet_anchor_norm)
            .map(|p: NormPoint| p.y)
            .unwrap_or(-0.5)
    });
    // Page image filenames: the explicit `images` list when the sheet was
    // split, else the single `image` as the sole page-0 entry. Resolved
    // against the page-0 image's directory at load time.
    let mirror_slots = record.mirror_slots().expect("sheet records have valid mirror pairs");
    let mut row_playback: Vec<_> = record.rows.iter().map(|row| RowPlayback {
        authored_loop: row.looping,
        default_loop: crate::character::row_loops(&row.animation),
    }).collect();
    for (base, mirror) in mirror_slots.iter().enumerate() {
        if let Some(mirror) = *mirror {
            let rule = row_playback[base].authored_loop.or(row_playback[mirror].authored_loop);
            row_playback[base].authored_loop = rule;
            row_playback[mirror].authored_loop = rule;
        }
    }
    let page_images = if record.images.is_empty() {
        vec![record.image.clone()]
    } else {
        record.images.clone()
    };
    CharacterSheetSpec {
        label_width: record.label_width,
        y_offset: record.y_offset,
        frame_width: record.frame_width,
        frame_height: record.frame_height,
        page_images,
        anim_slots: anim_slots.into(),
        mirror_slots,
        record: std::sync::Arc::new(record.clone()),
        frames: PreparedFrames::new(record),
        collision_scale,
        feet_anchor_x,
        feet_anchor_y,
        frame_sample_inset,
        row_names: std::sync::Arc::new(record.anim_rows()),
        row_playback: row_playback.into(),
    }
}

/// Read missing loop rules from the older body-rig publication.
pub(crate) fn spec_from_content(content: &crate::SpriteContent, record: &SheetRecord, tuning: &SheetTuning) -> CharacterSheetSpec {
    let mut spec = spec_from_record(record, tuning);
    if spec.row_playback.iter().all(|rule| rule.authored_loop.is_some()) {
        return spec;
    }
    if let Some(rig) = crate::baked_body_rigs::admitted_body_rig(content, &record.target) {
        let playback = std::sync::Arc::make_mut(&mut spec.row_playback);
        for (playback, row) in playback.iter_mut().zip(&record.rows) {
            if playback.authored_loop.is_none() {
                playback.authored_loop = crate::baked_body_rigs::authored_clip_loop(&rig, row.mirror_of.as_deref().unwrap_or(&row.animation));
            }
        }
    }
    spec
}

mod atlas;
mod geometry;
pub use atlas::*;
pub use geometry::*;

/// The three geometry facts one pose resolves to, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosedBodyGeometry {
    /// Collision + hurt box extents.
    pub collision: Vec2,
    /// Sprite quad extents (the whole sheet frame).
    pub render: Vec2,
    /// Where to draw the quad's centre, relative to the body's centre. It is
    /// non-zero whenever the art is not centred in its frame, which is normal.
    pub sprite_offset: Vec2,
}

/// Resolve one pose's geometry from the baked sheet registry.
///
/// `None` when the target has no record or no usable body metrics. The caller
/// then leaves the body as authored; a fallback to "the whole frame is the
/// body" would inflate every collision box on such a sheet.
pub fn posed_body_geometry(content: &crate::SpriteContent,
    target: &str,
    anim: CharacterAnim,
    world_per_pixel: f32,
) -> Option<PosedBodyGeometry> {
    let record = record_for_sheet_key(&content, target)?;
    posed_body_geometry_of(record, anim, world_per_pixel)
}

fn posed_body_geometry_of(record: &SheetRecord, anim: CharacterAnim, world_per_pixel: f32) -> Option<PosedBodyGeometry> {
    let bbox = record.pose_body_bbox(anim)?;
    let frame_w = record.frame_width.max(1) as f32;
    let frame_h = record.frame_height.max(1) as f32;
    let (cx, cy) = bbox.center();
    Some(PosedBodyGeometry {
        collision: Vec2::new(bbox.w as f32, bbox.h as f32) * world_per_pixel,
        render: Vec2::new(frame_w, frame_h) * world_per_pixel,
        // Sheet pixel space and world space both run +y downward (see the
        // `coordinate_system` block in each actor sidecar), so this is a plain
        // scale. It puts the art's body rectangle on the collision box.
        sprite_offset: Vec2::new(frame_w * 0.5 - cx, frame_h * 0.5 - cy) * world_per_pixel,
    })
}

/// The sheet's authored gameplay body, in sheet pixels. `None` when the sheet
/// only measured one (`BodyMetrics::authored_body` is false).
///
/// Uses the `Idle` pose, the standing body that `sync_sprite_posed_bodies`
/// restores `base_size` to.
pub fn authored_body_pixel_size(content: &crate::SpriteContent, target: &str) -> Option<Vec2> {
    let record = record_for_sheet_key(&content, target)?;
    let metrics = record.body_metrics.as_ref()?;
    if !metrics.authored_body {
        return None;
    }
    // Use the same function as the per-tick sync, at scale 1.0 (pixels), so
    // the two cannot disagree.
    posed_body_geometry(&content, target, CharacterAnim::Idle, 1.0)
        .map(|geometry| geometry.collision)
        .filter(|size| size.x > 0.0 && size.y > 0.0)
}

#[cfg(test)]
mod tests;
