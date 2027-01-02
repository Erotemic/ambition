//! Boss spritesheet animation, parallel to `character_sprites` but with the
//! boss generator's own animation rows (rest / floor_slam / side_sweep /
//! spike_halo / dash_echo / hit / death) instead of the standard 8-row
//! `CharacterAnim` grid.
//!
//! Bosses do not walk, run, or jump like a platforming character. Reusing
//! `CharacterAnim` would force placeholder rows or wrong labels.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::character::{build_atlas_layout, record_for_sheet_key, RenderBasis};
use crate::SheetRecord;
use ambition_persistence::settings::VisualQualityBudget;

/// Boss animation rows in the order the generator emits them.
///
/// Boss sheets keep this vocabulary instead of
/// [`CharacterAnim`](crate::character::CharacterAnim). Boss rows name attack
/// verbs (`floor_slam`, `side_sweep`, `spike_halo`, `dash_echo`) that are also
/// keys into hurtbox/hitbox metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BossAnim {
    Rest = 0,
    FloorSlam = 1,
    SideSweep = 2,
    SpikeHalo = 3,
    DashEcho = 4,
    Hit = 5,
    Death = 6,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AnimRow {
    pub frame_count: usize,
    pub duration_secs: f32,
    /// The published sheet row this role draws, by its name in the record
    /// (`noodle_whip` for the spaghetti monster's `SideSweep`). Bound once
    /// when the spec meets its record ([`BossSheetSpec::bind_to_record`]), so
    /// reordering the published rows cannot hand a role another row's art.
    /// A row without one draws the record row at its own position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The row plays its own `frame_count`/`duration_secs` timing, not the
    /// timing of the published row it draws. Without it, the authored timing
    /// is a copy of the record's, and the sheet census refuses a copy that
    /// drifts (a renderer retime the spec missed). The simulation's cursor
    /// reads this spec either way: the record is art, and a headless
    /// preparation has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retimed: bool,
    /// One clip includes the windup, impact and recovery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub through_strike: bool,
    /// The frame on which the blow lands. The windup plays the frames before
    /// it and holds the last of them, and the strike starts on it. Without
    /// one, the windup plays the whole blow, stands, and strikes again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_frame: Option<usize>,
}

/// Frame layout for a boss sheet. Like `character_sprites::CharacterSheetSpec`,
/// but rows are sparse, so each boss generator can emit a different row subset
/// (for example, the mockingbird has no `FloorSlam`/`SideSweep`). Per-target
/// anchor and scale keep bosses at the right size relative to characters.
///
/// The spec is owned and serde round-trippable, so a provider can author its
/// layout as data. Provider composition lives above this crate; this module
/// supplies only the schema and the layout of a boss with no authored sheet
/// ([`BossSheetSpec::unauthored`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BossSheetSpec {
    pub label_width: u32,
    /// Per-frame size in source-image pixels after the union-bbox crop. After
    /// a regen, resync with the manifest's `frame_size` block.
    pub frame_width: u32,
    pub frame_height: u32,
    /// Animation rows in the order the generator emits them in the PNG.
    /// Sparse: a sheet may omit any row except `Rest` (the fallback).
    pub rows: Vec<(BossAnim, AnimRow)>,
    /// Multiplier on the collision box's max dimension that gives the rendered
    /// height. Width follows the frame's aspect ratio.
    pub collision_scale: f32,
    /// Sprite anchor on the y axis, tuned per sheet.
    pub feet_anchor_y: f32,
    /// Sample inset (pixels) on each URect, so bilinear filtering does not
    /// sample neighbouring frames.
    pub frame_sample_inset: u32,
    /// True for flying bosses whose body is centred in the collision box, not
    /// anchored to its bottom. Then `collision_anchor` uses `feet_anchor_y` as
    /// the body's normalized vertical offset in the sprite quad (Bevy +Y-up;
    /// 0 = sprite centre).
    pub body_centered: bool,
    /// True when the generator drew the neutral pose facing left. The renderer
    /// computes `flip_x = (facing < 0) XOR authored_faces_left`, so a
    /// left-drawn sheet faces the correct way.
    pub authored_faces_left: bool,
    /// COMPANION LAYERS, drawn over this sheet cell for cell: sheets with the
    /// same rows and frames, published beside it as
    /// `<sheet>_<layer>_spritesheet.png`. Each is packed ON ITS OWN, so every
    /// quality tier repacks it like any sheet, and an overlay finds a layer's
    /// cell by the `(row, frame)` the boss is drawn at — never by a pixel rect
    /// shared with the art. Presentation only: a layer moves no geometry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    /// The CHARACTER whose part flipbook draws this sheet, when the sheet
    /// reuses that character's art (the T-rex boss wears `trex_enemy`'s
    /// sheet). Its rows are this sheet's rows BY NAME, so the boss is drawn
    /// from parts, cell for cell, wherever rigged sprites are admitted
    /// (`ambition_render`'s `pose_boss_part_animators`). `None` draws the
    /// baked sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<String>,
    /// The warm PLACEHOLDER TELL: the renderer tints the whole sprite while an
    /// attack winds up or strikes, standing in for tells a sheet has not
    /// drawn. On by default; a sheet that draws its own tells turns it off
    /// (Jon, 2026-10-17: "a convenience placeholder ... available, but not
    /// something required").
    #[serde(default = "attack_tint_default", skip_serializing_if = "is_attack_tint_default")]
    pub attack_tint: bool,
}

fn attack_tint_default() -> bool {
    true
}

fn is_attack_tint_default(on: &bool) -> bool {
    *on
}

/// Parsed boss-sheet data used by provider catalog builders and tests.
///
/// The App-local `ambition_boss_encounter::BossCatalog` is the runtime
/// authority. This crate owns no process-global override.
#[derive(Clone, Debug, Default)]
pub struct BossSheetRegistry {
    by_key: bevy::platform::collections::HashMap<String, BossSheetSpec>,
}

impl BossSheetRegistry {
    /// Parse a boss-sheet RON document (`HashMap<boss_key, BossSheetSpec>`).
    pub fn from_ron(ron: &str) -> Self {
        let by_key = ron::from_str(ron).unwrap_or_else(|err| {
            panic!("boss_sheets.ron failed to deserialize as HashMap<String, BossSheetSpec>: {err}")
        });
        Self { by_key }
    }

    pub fn get(&self, key: &str) -> Option<&BossSheetSpec> {
        self.by_key.get(key)
    }
}

impl BossSheetSpec {
    /// The layout of a boss that has no authored sheet: its catalog authors
    /// none for it, and its provider names no fallback sheet. One `Rest` row
    /// of one frame, drawn at the size of the collision box and centred on
    /// it.
    ///
    /// It is not the layout of an authored sheet. Each authored layout has
    /// one reader, the provider's sheet data (for Ambition,
    /// `boss_sheets.ron`), and this crate holds no copy of one.
    pub fn unauthored() -> Self {
        Self {
            label_width: 0,
            frame_width: 64,
            frame_height: 64,
            rows: vec![(
                BossAnim::Rest,
                AnimRow {
                    frame_count: 1,
                    duration_secs: 1.0,
                    source: None,
                    retimed: false, through_strike: false, contact_frame: None,
                },
            )],
            collision_scale: 1.0,
            feet_anchor_y: -0.5,
            frame_sample_inset: 0,
            body_centered: false,
            authored_faces_left: false,
            layers: Vec::new(),
            parts: None,
            attack_tint: true,
        }
    }
}

/// A sheet for this crate's tests: two rows the tests address by name. It is
/// a fixture, and no shipped boss wears it.
#[cfg(test)]
fn fixture_sheet() -> BossSheetSpec {
    BossSheetSpec {
        rows: vec![
            (
                BossAnim::Rest,
                AnimRow {
                    frame_count: 4,
                    duration_secs: 0.12,
                    source: None,
                    retimed: false, through_strike: false, contact_frame: None,
                },
            ),
            (
                BossAnim::Hit,
                AnimRow {
                    frame_count: 5,
                    duration_secs: 0.09,
                    source: None,
                    retimed: false, through_strike: false, contact_frame: None,
                },
            ),
        ],
        ..BossSheetSpec::unauthored()
    }
}

impl BossSheetSpec {
    fn row_index(&self, anim: BossAnim) -> Option<usize> {
        self.rows.iter().position(|(row_anim, _)| *row_anim == anim)
    }

    /// Whether the sprite is flipped to face `facing`. This is the one source
    /// for the renderer's `Sprite::flip_x`: art faces +x, so a leftward
    /// `facing` flips it, unless `authored_faces_left` inverts the rule.
    pub fn flip_x(&self, facing: f32) -> bool {
        (facing < 0.0) ^ self.authored_faces_left
    }

    /// Resolve a requested animation against this sheet's rows. Falls back to
    /// `Rest` if the row is not shipped. A sheet without `Rest` would crash the
    /// indexer; if a future sheet omits `Rest`, make it fail with an error.
    pub fn resolve_anim(&self, anim: BossAnim) -> BossAnim {
        if self.row_index(anim).is_some() {
            anim
        } else {
            BossAnim::Rest
        }
    }

    /// The `Hit` row cell to draw for a hit reaction with `remaining_secs` of
    /// flash left, or `None` when this sheet ships no `Hit` row.
    ///
    /// Presentation only: the sim cursor never selects `Hit`, so boss geometry
    /// does not depend on flash length. The row plays forward and stops on its
    /// last frame. The caller does not draw it for a boss whose hurt parts are
    /// posed from its drawn row (a body rig): that boss stays in the sim's
    /// pose, and its hit feedback is the flash overlay.
    pub fn hit_reaction_frame(&self, remaining_secs: f32) -> Option<(BossAnim, usize)> {
        let (_, row) = self.rows.iter().find(|(anim, _)| *anim == BossAnim::Hit)?;
        if row.frame_count == 0 || remaining_secs <= 0.0 {
            return None;
        }
        let frames_left = if row.duration_secs > 0.0 {
            (remaining_secs / row.duration_secs).ceil() as usize
        } else {
            1
        };
        let frame = row.frame_count.saturating_sub(frames_left.max(1));
        Some((BossAnim::Hit, frame))
    }

    pub(crate) fn row(&self, anim: BossAnim) -> &AnimRow {
        &self.rows[self.row_position(anim)].1
    }

    /// The position in `self.rows` of the row `anim` plays (after the `Rest`
    /// fallback). A record row is found from it through the sheet's
    /// [`BossRowBinding`].
    fn row_position(&self, anim: BossAnim) -> usize {
        let resolved = self.resolve_anim(anim);
        self.row_index(resolved)
            .expect("boss sprite sheet must define a Rest row")
    }

    /// Bind each of this spec's rows to its row in `record`: by its `source`
    /// name where it states one, else at its own position. Every bound row
    /// must hold the frames (and rects) the spec plays, since the simulation's
    /// cursor counts frames from the spec.
    ///
    /// `Err` names the first row that does not bind, and why.
    pub fn bind_to_record(&self, record: &SheetRecord) -> Result<BossRowBinding, String> {
        let names = record.anim_rows();
        self.rows
            .iter()
            .enumerate()
            .map(|(position, (anim, row))| {
                let index = match &row.source {
                    Some(name) => names
                        .resolve_str(name, || format!("boss role `{anim:?}`"))
                        .map_err(|unresolved| unresolved.to_string())?
                        .slot(),
                    None => position,
                };
                let bound = record.rows.get(index).ok_or_else(|| {
                    format!(
                        "boss role `{anim:?}` is row {position}, and the sheet `{}` has {} rows",
                        record.target,
                        record.rows.len()
                    )
                })?;
                if (bound.frame_count as usize) < row.frame_count || bound.rects.len() < row.frame_count {
                    return Err(format!(
                        "boss role `{anim:?}` plays {} frames, and the sheet `{}` row `{}` has {} \
                         frames and {} rects",
                        row.frame_count,
                        record.target,
                        bound.animation,
                        bound.frame_count,
                        bound.rects.len()
                    ));
                }
                Ok(index)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(BossRowBinding)
    }

    /// True when any row names its published source row: the spec then states
    /// its relation to the record, and a record that breaks it is refused
    /// rather than replaced by a grid of the spec's own invention.
    pub fn names_its_rows(&self) -> bool {
        self.rows.iter().any(|(_, row)| row.source.is_some())
    }

    /// A [`SheetRecord`] view of this const grid, for when no published sheet
    /// RON exists (subdir bosses, headless, tests). Rows carry no rects, so the
    /// shared frame algebra derives each cell from the grid stride.
    pub fn synth_record(&self, image: &str) -> SheetRecord {
        let rows = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, (anim, row))| crate::SheetRow {
                animation: format!("{anim:?}"),
                row_index: i as u32,
                frame_count: row.frame_count as u32,
                duration_ms: (row.duration_secs * 1000.0) as u32,
                duration_secs: row.duration_secs,
                looping: None,
                page: 0,
                mirror_of: None,
                rects: Vec::new(),
            })
            .collect();
        SheetRecord {
            // A synthesized record has no key and no rig target.
            key: String::new(),
            target: String::new(),
            image: image.to_string(),
            images: Vec::new(),
            label_width: self.label_width,
            frame_width: self.frame_width,
            frame_height: self.frame_height,
            y_offset: 0,
            body_metrics: None,
            tuning: None,
            // Keep the drawn facing, as a published sheet RON would.
            authored_faces_left: self.authored_faces_left,
            column_tile: None,
            drawn_from_parts: false,
            sits_on_ground: false,
            fx: None,
            rows,
        }
    }

    pub fn frame_count(&self, anim: BossAnim) -> usize {
        self.row(anim).frame_count
    }

    /// Seconds the sheet's own `anim` row plays once, or `None` when the sheet
    /// does not draw that row (no fallback row is measured).
    pub fn row_seconds(&self, anim: BossAnim) -> Option<f32> {
        self.row_index(anim).map(|index| {
            let row = &self.rows[index].1;
            row.frame_count as f32 * row.duration_secs
        })
    }

    pub fn render_size(&self, collision: Vec2) -> Vec2 {
        // Height from collision; width keeps the frame's aspect ratio.
        let height = collision.x.max(collision.y).max(8.0) * self.collision_scale;
        let width = height * (self.frame_width as f32 / self.frame_height as f32);
        Vec2::new(width, height)
    }

    pub fn anchor(&self) -> Anchor {
        Anchor(Vec2::new(0.0, self.feet_anchor_y))
    }

    /// Where the boss's frame is drawn about its position: THE BOSS PLACEMENT
    /// LAW. A sheet that publishes the body's box (`record`'s `body_metrics`)
    /// is drawn with its frame's centre on the boss's position, which is what
    /// the simulation assumes when it measures that box into the world (the
    /// collision box at `combat_offset`, every hurtbox). The two agree by
    /// construction instead of by a hand-tuned `feet_anchor_y`.
    ///
    /// ⛔ It was [`Self::collision_anchor`] for every sheet: feet on the bottom
    /// of the coarse spawn box, from an authored guess at where the feet are.
    /// The T-rex's quad drew 56 wu above the body the simulation hit, and his
    /// stomp volume sat under the floor. A sheet with no published body keeps
    /// that rule, which is all it has.
    pub fn drawn_anchor(&self, record: &SheetRecord, collision: Vec2) -> Anchor {
        if record.body_metrics.as_ref().is_some_and(|metrics| metrics.body_pixel_bbox.is_some()) {
            Anchor::CENTER
        } else {
            self.collision_anchor(collision)
        }
    }

    /// Anchor that places the boss's feet on the bottom of the collision box.
    /// See `character_sprites::feet_anchor_for` for the derivation.
    ///
    /// For `body_centered` sheets (flying bosses), skip the feet term and use
    /// `feet_anchor_y` as the body-centre offset, so the quad does not hang
    /// below the AABB.
    pub fn collision_anchor(&self, collision: Vec2) -> Anchor {
        if self.body_centered {
            return Anchor(Vec2::new(0.0, self.feet_anchor_y));
        }
        let render_height = collision.x.max(collision.y).max(8.0) * self.collision_scale;
        let half_collision_y = collision.y * 0.5;
        let ay = self.feet_anchor_y + half_collision_y / render_height;
        Anchor(Vec2::new(0.0, ay))
    }
}

/// One page image's texture + atlas layout for a boss sheet. Length-1 for the
/// common single-PNG boss; one per page when the sheet is split to stay within
/// the GPU texture limit. Mirrors `character_sprites::CharacterSpritePage`.
#[derive(Clone)]
pub struct BossSpritePage {
    pub texture: Handle<Image>,
    pub layout: Handle<TextureAtlasLayout>,
}

#[derive(Clone)]
pub struct BossSpriteAsset {
    /// Per-page texture + layout. `pages[0]` is the primary image; the renderer
    /// swaps to the active frame's page for split sheets.
    pub pages: Vec<BossSpritePage>,
    /// The backing sheet record (published RON, or a grid-only view of the
    /// const). The shared frame algebra reads pages, flat indices, and trim
    /// from it.
    pub record: SheetRecord,
    /// The record row each of `spec`'s rows draws.
    pub rows: BossRowBinding,
    pub spec: BossSheetSpec,
    /// The companion layers [`BossSheetSpec::layers`] names that loaded.
    pub layers: Vec<BossSpriteLayer>,
}

/// One companion layer of a boss sheet: its own pages and its own record, the
/// same rows and frames as the art.
#[derive(Clone)]
pub struct BossSpriteLayer {
    pub name: String,
    pub pages: Vec<BossSpritePage>,
    pub record: SheetRecord,
}

/// Where a layer draws one cell: its page, the page-local atlas index, and
/// the trimmed `(custom_size, anchor)` (`None` for an untrimmed layer).
#[derive(Clone, Debug, PartialEq)]
pub struct BossLayerCell {
    pub page: u32,
    pub index: usize,
    pub render: Option<(Vec2, Vec2)>,
}

impl BossSpriteAsset {
    /// Primary (page-0) texture handle — the spawn-time sprite image.
    pub fn texture(&self) -> Handle<Image> {
        self.pages[0].texture.clone()
    }

    /// Primary (page-0) atlas layout handle.
    pub fn layout(&self) -> Handle<TextureAtlasLayout> {
        self.pages[0].layout.clone()
    }

    /// Page-local flat atlas index of `(anim, frame)` via the shared algebra.
    pub fn flat_index(&self, anim: BossAnim, frame: usize) -> usize {
        self.record.flat_index_in_page(self.record_row(anim), frame)
    }

    /// The record row `anim` draws.
    pub fn record_row(&self, anim: BossAnim) -> usize {
        self.rows.record_row(&self.spec, anim)
    }
}

/// Build the boss sprite asset for the gradient sentinel sheet. Returns `None`
/// if the catalog disables the asset or the profile skips optional images.
/// Callers then use the static `EntitySprite::BossCore` image, or a coloured
/// rectangle.
pub fn load_boss_sprite_in(content: &crate::SpriteContent,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    label: &str,
    sheet: BossSheetSpec,
    quality: Option<&VisualQualityBudget>,
) -> Option<BossSpriteAsset> {
    load_named_boss_sprite_via_catalog(&content, catalog, asset_server, layouts, label, sheet, quality)
}

/// Derive the published sheet's RON record key (its file root) from the resolved
/// PNG asset path, e.g. `sprites/full/flying_spaghetti_monster_boss_spritesheet.png`
/// → `flying_spaghetti_monster_boss`, or
/// `sprites/full/gnu_ton_boss/giant_gnu_spritesheet.png` → `giant_gnu`. This is the
/// key [`record_for_sheet_key`] indexes baked sheets by.
///
/// The key is the file stem and nothing else. Each sheet resolves to its own
/// record; no Rust rule maps two files to one record.
pub fn boss_ron_target(path: &str) -> Option<&str> {
    path.rsplit('/').next()?.strip_suffix("_spritesheet.png")
}

/// The baked record key for a resolved boss PNG path, carrying the quality
/// variant suffix when the path lives in a `sprites_<suffix>/` folder. A base
/// path yields `<stem>`; a variant path yields `<stem>.<suffix>` so
/// [`record_for_sheet_key`] resolves the matching scaled
/// record (whose rects address the resized PNG).
fn boss_record_key(path: &str) -> Option<String> {
    let stem = boss_ron_target(path)?;
    let suffix = crate::sprite_tree::tier_marker(path);
    Some(match suffix {
        Some(suffix) => format!("{stem}.{suffix}"),
        None => stem.to_string(),
    })
}

/// True when a published sheet record matches the const's row set, so it can
/// drive the pixels. The const owns the [`BossAnim`] row order and frame
/// counts, so each const row needs a matching record row with enough frames
/// and rects. Otherwise the boss renders from the const grid (see
/// [`BossSheetSpec::synth_record`]).
pub fn record_aligns_with_const(record: &SheetRecord, spec: &BossSheetSpec) -> bool {
    spec.bind_to_record(record).is_ok()
}

/// Which record row each of a boss spec's rows draws, resolved once when the
/// spec meets its record ([`BossSheetSpec::bind_to_record`]). Indexed by the
/// row's position in [`BossSheetSpec::rows`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossRowBinding(Vec<usize>);

impl BossRowBinding {
    /// The binding of a record built from `spec` ([`BossSheetSpec::synth_record`]),
    /// whose rows are the spec's rows in order.
    pub fn positional(spec: &BossSheetSpec) -> Self {
        Self((0..spec.rows.len()).collect())
    }

    /// The record row `anim` draws (after the `Rest` fallback).
    pub fn record_row(&self, spec: &BossSheetSpec, anim: BossAnim) -> usize {
        self.0[spec.row_position(anim)]
    }
}

/// The path a boss sheet `id` loads by: its page when the page is there to
/// load, or, for a sheet drawn from its character's parts (its record says
/// `drawn_from_parts`), the page path it declares, which no file holds: the
/// record is found by it, and its pages are never loaded
/// ([`crate::character::NO_BAKED_IMAGE`]).
pub fn boss_sheet_path(
    content: &crate::SpriteContent,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    id: &ambition_asset_manager::AssetId,
) -> Option<String> {
    catalog.try_path_for_load(id).or_else(|| {
        let declared = catalog.resolve(id).ok()?.bevy_asset_path()?;
        record_for_sheet_key(content, boss_record_key(&declared)?.as_str())?
            .drawn_from_parts
            .then_some(declared)
    })
}

pub fn load_named_boss_sprite_via_catalog(content: &crate::SpriteContent,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
    label: &str,
    spec: BossSheetSpec,
    quality: Option<&VisualQualityBudget>,
) -> Option<BossSpriteAsset> {
    let id = ambition_asset_manager::platformer_assets::ids::boss_sprite(label);
    // Use a scaled variant PNG only when its variant record was also baked and
    // matches the const, so the atlas rects address the resolution that loads.
    // Otherwise use the base PNG and record. Gameplay geometry reads the base
    // record. `boss_record_key` carries the scale suffix for a variant folder.
    let variant_path = quality
        .filter(|q| q.sprites.prefer_scaled_variants)
        .map(|q| q.sprites.resolution_scale)
        .filter(|scale| *scale != ambition_persistence::settings::TextureResolutionScale::Full)
        .and_then(|scale| {
            let variant_id = ambition_asset_manager::platformer_assets::scaled_asset_id(
                &id,
                scale.asset_id_suffix(),
            )?;
            let path = boss_sheet_path(content, catalog, &variant_id)?;
            let record = record_for_sheet_key(&content, boss_record_key(&path)?.as_str())?;
            record_aligns_with_const(record, &spec).then_some(path)
        });
    let Some(path) = variant_path.or_else(|| boss_sheet_path(content, catalog, &id)) else {
        eprintln!(
            "[boss_sprites] {label} spritesheet missing under {} profile (id {id}) — falling back to entity sprite",
            catalog.profile().label(),
        );
        return None;
    };
    // Prefer the published sheet RON, so atlas, page splits, trim, and aspect
    // follow the texture; each spec row binds its record row once, by name
    // where it names one. Without a baked record (subdir bosses, headless,
    // tests), build a grid-only record from the const. Both use the same frame
    // algebra.
    //
    // A spec that names its rows states its relation to the record, so a
    // record that breaks it is refused, not replaced by a grid the record does
    // not draw. A spec that names none keeps the old positional join.
    let mut spec = spec;
    let published = boss_record_key(&path)
        .as_deref()
        .and_then(|key| record_for_sheet_key(content, key));
    let bound = match published.map(|record| (record, spec.bind_to_record(record))) {
        Some((record, Ok(rows))) => Some((record, rows)),
        Some((record, Err(reason))) if spec.names_its_rows() => {
            eprintln!(
                "[boss_sprites] {label}: the published sheet `{}` does not draw this boss's \
                 rows ({reason}) — falling back to entity sprite",
                record.target
            );
            return None;
        }
        _ => None,
    };
    let (record, rows) = match bound {
        Some((record, rows)) => {
            spec.frame_width = record.frame_width;
            spec.frame_height = record.frame_height;
            spec.label_width = record.label_width;
            (record.clone(), rows)
        }
        None => (spec.synth_record(&boss_filename_of(&path)), BossRowBinding::positional(&spec)),
    };

    let pages = build_boss_pages(&content, &record, &spec, &path, asset_server, layouts);
    let layers = spec
        .layers
        .iter()
        .filter_map(|name| load_boss_layer(&content, &path, name, &spec, asset_server, layouts))
        .collect();
    Some(BossSpriteAsset {
        pages,
        record,
        rows,
        spec,
        layers,
    })
}

/// A companion layer, from beside the art's resolved path — the same folder,
/// so the same quality tier. Needs its baked record: a layer is addressed by
/// the art's `(row, frame)`, which only its own record can turn into a rect.
fn load_boss_layer(content: &crate::SpriteContent,
    art_path: &str,
    name: &str,
    spec: &BossSheetSpec,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
) -> Option<BossSpriteLayer> {
    let path = art_path.strip_suffix("_spritesheet.png").map(|stem| format!("{stem}_{name}_spritesheet.png"))?;
    let Some(record) = boss_record_key(&path).as_deref().and_then(|key| record_for_sheet_key(content, key)).cloned() else {
        eprintln!("[boss_sprites] layer `{name}` of {art_path} has no published record ({path}); it will not draw");
        return None;
    };
    let pages = build_boss_pages(&content, &record, spec, &path, asset_server, layouts);
    Some(BossSpriteLayer { name: name.to_string(), pages, record })
}

/// Final path component of a resolved boss PNG path (the synthetic record's
/// `image`), e.g. `sprites/full/gnu_ton_boss/gnu_ton_boss_spritesheet.png` →
/// `gnu_ton_boss_spritesheet.png`.
fn boss_filename_of(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// Build one `(texture, layout)` per page image, mirroring the character
/// loader: page 0 uses the catalog-resolved path; sibling pages resolve their
/// filename (from the record's `images` list) against page 0's directory. Each
/// page's layout comes from the shared `atlas_page` algebra.
fn build_boss_pages(content: &crate::SpriteContent,
    record: &SheetRecord,
    spec: &BossSheetSpec,
    path: &str,
    asset_server: &AssetServer,
    layouts: &mut Assets<TextureAtlasLayout>,
) -> Vec<BossSpritePage> {
    let parent = path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let page_count = record.page_count().max(1);
    (0..page_count)
        .map(|page| {
            let page_path = if page == 0 {
                path.to_string()
            } else {
                ambition_asset_manager::platformer_assets::logical_asset_path(
                    parent,
                    record.page_image(page),
                )
            };
            BossSpritePage {
                // A sheet drawn from its parts publishes no page: the boss is
                // drawn from the character its spec names (`BossSheetSpec::parts`).
                texture: if record.drawn_from_parts {
                    crate::character::NO_BAKED_IMAGE
                } else {
                    crate::game_assets::load_sheet_image(Some(&content), asset_server, "boss-sheet", page_path)
                },
                layout: layouts.add(build_atlas_layout(
                    &record.atlas_page(page, spec.frame_sample_inset),
                )),
            }
        })
        .collect()
}

/// The record `(row, frame)` a boss's sprite is drawn at this frame, published
/// beside its [`BossAnimator`] by the animation pass, so an overlay draws the
/// same cell of a companion layer ([`BossAnimator::layer_cell`]).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BossDrawnCell {
    pub row: usize,
    pub frame: usize,
    pub frame_phase: f32,
    /// While a boss drawn from parts is hit: the frame of its `Hit` row whose
    /// face it wears over the pose of this cell (a hurt expression that keeps
    /// the pose). `None` for a boss that is not hit, or not drawn from parts.
    pub hurt_face: Option<usize>,
    /// The record `(row, frame)` of each layer drawn over this cell, by slot,
    /// for a boss drawn from parts whose content pins any (`PinnedRow::layers`).
    pub layers: [Option<(usize, usize)>; crate::character::LAYER_SLOTS],
    /// The share of its health it has lost, in 255ths (0 whole): its wound
    /// tracks show this much (`RiggedSpriteAsset::wounded_by`).
    pub wounds: u8,
    /// The body frame that companion layers cover.
    pub quad: Option<BossDrawnQuad>,
}

/// The local quad of a boss frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossDrawnQuad {
    pub size: Vec2,
    pub anchor: Vec2,
    pub flips: [bool; 2],
    pub opacity: f32,
}

/// Render-side boss texture addresser. It does not own the animation cursor:
/// the sim owns it ([`BossAnimFrame`], advanced by `drive_boss_animators` and
/// published in `BossFrameIndex`). This type only turns a published
/// `(anim, frame)` into an atlas cell, page, and trimmed size. So the drawn
/// frame and the frame-tied strike geometry are always the same sim frame.
/// (`CharacterAnimator` advances locally because character hitboxes are not
/// frame-tied.) It holds only the GPU binding, set once at sprite upgrade.
#[derive(Component)]
pub struct BossAnimator {
    pub spec: BossSheetSpec,
    /// The companion layers, cloned from the asset.
    pub layers: Vec<BossSpriteLayer>,
    /// Backing sheet record, cloned from the asset.
    pub record: SheetRecord,
    /// The record row each of `spec`'s rows draws, cloned from the asset.
    pub rows: BossRowBinding,
    /// Per-page texture and layout handles, so the renderer can swap them when
    /// the frame is on another page. Length 1 for a single-PNG boss.
    pub pages: Vec<BossSpritePage>,
    /// Base render size and feet anchor set at spawn, so a trimmed sheet can
    /// compute the per-frame `custom_size` and anchor. `None` until set.
    pub render_basis: Option<RenderBasis>,
}

impl BossAnimator {
    pub fn new(asset: &BossSpriteAsset) -> Self {
        Self {
            spec: asset.spec.clone(),
            layers: asset.layers.clone(),
            record: asset.record.clone(),
            rows: asset.rows.clone(),
            pages: asset.pages.clone(),
            render_basis: None,
        }
    }

    pub fn with_render_basis(mut self, render_size: Vec2, feet_anchor: Vec2) -> Self {
        self.render_basis = Some(RenderBasis {
            render_size,
            feet_anchor,
        });
        self
    }

    /// Page-local flat atlas index of the published `(anim, frame)`. A pure
    /// lookup; the sim owns the cursor.
    pub fn flat_index(&self, anim: BossAnim, frame: usize) -> usize {
        self.record.flat_index_in_page(self.record_row(anim), frame)
    }

    /// The record row `anim` draws.
    pub fn record_row(&self, anim: BossAnim) -> usize {
        self.rows.record_row(&self.spec, anim)
    }

    /// True when the sheet is split across more than one page image, so the
    /// renderer must select the active frame's page. Single-page sheets skip it.
    pub fn is_paged(&self) -> bool {
        self.pages.len() > 1
    }

    /// The page image index `(anim, frame)` draws from (per-frame: a packed
    /// animation can span pages).
    pub fn page_of(&self, anim: BossAnim, frame: usize) -> u32 {
        self.record.frame_page_of(self.record_row(anim), frame)
    }

    /// Per-frame `(custom_size, anchor)` for `(anim, frame)`, or `None` when the
    /// sheet is untrimmed (or no basis is set) — callers then keep the fixed
    /// spawn-time size/anchor, so untrimmed boss sheets are unaffected.
    pub fn render_of(&self, anim: BossAnim, frame: usize) -> Option<(Vec2, Vec2)> {
        self.render_at(self.record_row(anim), frame)
    }

    /// The record `(row, frame)` a PINNED row draws — the first of `rows` this
    /// sheet has, at `elapsed` seconds in, looping or held on its last frame.
    /// `None` when the sheet has none of them: the caller draws its slot row.
    pub fn pinned_cell<'a>(
        &self,
        rows: impl IntoIterator<Item = &'a str>,
        elapsed: f32,
        looping: bool,
    ) -> Option<(usize, usize)> {
        let slot = self.record.first_bound_row(rows)?.slot();
        let row = self.record.rows.get(slot)?;
        let count = (row.frame_count as usize).max(1);
        let step = (elapsed.max(0.0) / row.duration_secs.max(1e-3)) as usize;
        Some((slot, if looping { step % count } else { step.min(count - 1) }))
    }

    /// The record `(row, frame)` `pin` draws: [`Self::pinned_cell`] on the
    /// pin's own clock ([`PinnedRow::frame_in`]).
    ///
    /// [`PinnedRow::frame_in`]: crate::character::PinnedRow::frame_in
    pub fn pin_cell(&self, pin: &crate::character::PinnedRow) -> Option<(usize, usize)> {
        let slot = self.record.first_bound_row(pin.rows.iter().map(String::as_str))?.slot();
        let row = self.record.rows.get(slot)?;
        Some((slot, pin.frame_in(row.frame_count as usize, row.duration_secs)))
    }

    /// Page-local flat atlas index of record `(row, frame)`.
    pub fn flat_index_at(&self, row: usize, frame: usize) -> usize {
        self.record.flat_index_in_page(row, frame)
    }

    /// The page image record `(row, frame)` draws from.
    pub fn page_at(&self, row: usize, frame: usize) -> u32 {
        self.record.frame_page_of(row, frame)
    }

    /// The named layer's cell for the art's record `(row, frame)`: the layer
    /// row with the same ANIMATION NAME (not the same position), the same
    /// frame. `None` when the layer is absent or lacks the row or frame.
    pub fn layer_cell(&self, layer: &str, row: usize, frame: usize) -> Option<(&BossSpriteLayer, BossLayerCell)> {
        let layer = self.layers.iter().find(|l| l.name == layer)?;
        let name = self.record.rows.get(row)?.animation.as_str();
        let lrow = layer.record.rows.iter().position(|r| r.animation == name)?;
        if frame >= layer.record.rows[lrow].rects.len().max(layer.record.rows[lrow].frame_count as usize) {
            return None;
        }
        let render = if layer.record.is_trimmed() {
            self.render_basis.as_ref().map(|basis| {
                crate::trimmed_render(&layer.record.frame_trim(lrow, frame), basis.render_size, basis.feet_anchor)
            })
        } else {
            None
        };
        Some((
            layer,
            BossLayerCell {
                page: layer.record.frame_page_of(lrow, frame),
                index: layer.record.flat_index_in_page(lrow, frame),
                render,
            },
        ))
    }

    /// [`Self::render_of`] for a record `(row, frame)`.
    pub fn render_at(&self, row: usize, frame: usize) -> Option<(Vec2, Vec2)> {
        if !self.record.is_trimmed() {
            return None;
        }
        let basis = self.render_basis.as_ref()?;
        let trim = self.record.frame_trim(row, frame);
        Some(crate::trimmed_render(
            &trim,
            basis.render_size,
            basis.feet_anchor,
        ))
    }
}

fn non_looping(anim: BossAnim) -> bool {
    matches!(
        anim,
        BossAnim::FloorSlam
            | BossAnim::SideSweep
            | BossAnim::SpikeHalo
            | BossAnim::DashEcho
            | BossAnim::Hit
            | BossAnim::Death
    )
}

/// Gameplay phase currently driving a boss animation row.
///
/// Separate from [`BossAnim`]: one row can serve both telegraph and strike, as
/// separate plays of the clip. Keeping the phase in the animator identity makes
/// frames, authored boxes, and debug overlays advance together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossAnimDrivePhase {
    Rest,
    Windup,
    Active,
    Death,
}

/// Sim-owned boss animation frame cursor.
///
/// Gameplay geometry reads the derived frame sample this cursor publishes;
/// render-side [`BossAnimator`] only carries texture handles and mirrors this
/// state to draw the same frame.
#[derive(Component, Clone, Debug)]
pub struct BossAnimFrame {
    pub spec: BossSheetSpec,
    pub current: BossAnim,
    pub drive_phase: BossAnimDrivePhase,
    pub frame: usize,
    pub elapsed: f32,
    pub clip_held: bool,
}

impl BossAnimFrame {
    pub fn new(spec: BossSheetSpec) -> Self {
        Self {
            spec,
            current: BossAnim::Rest,
            drive_phase: BossAnimDrivePhase::Rest,
            frame: 0,
            elapsed: 0.0,
            clip_held: false,
        }
    }

    pub fn request_for_phase(&mut self, anim: BossAnim, drive_phase: BossAnimDrivePhase) {
        if self.current == anim && self.drive_phase == drive_phase {
            return;
        }
        if self.current == anim && self.drive_phase == BossAnimDrivePhase::Windup
            && drive_phase == BossAnimDrivePhase::Active && self.spec.row(anim).through_strike
        {
            self.drive_phase = drive_phase;
            return;
        }
        let told = self.current == anim && self.drive_phase == BossAnimDrivePhase::Windup;
        self.current = anim;
        self.drive_phase = drive_phase;
        self.frame = self.spec.row(anim).contact_frame.filter(|_| told && drive_phase == BossAnimDrivePhase::Active).unwrap_or(0);
        self.elapsed = 0.0;
        self.clip_held = false;
    }

    pub fn reset(&mut self) {
        self.request_for_phase(BossAnim::Rest, BossAnimDrivePhase::Rest);
    }

    /// Fraction of the interval to the next pose. A final pose has no successor.
    pub fn frame_phase(&self) -> f32 {
        let row = self.spec.row(self.current);
        if self.clip_held || row.duration_secs <= 0.0 || (non_looping(self.current) && self.frame + 1 >= row.frame_count) {
            return 0.0;
        }
        (self.elapsed / row.duration_secs).clamp(0.0, 1.0)
    }

    pub fn tick(&mut self, dt: f32) -> usize {
        let row = self.spec.row(self.current);
        if row.frame_count == 0 || row.duration_secs <= 0.0 {
            return self.frame;
        }
        if self.clip_held {
            return self.frame;
        }
        // A windup that knows its contact ends on the frame before it.
        let frames = row
            .contact_frame
            .filter(|_| self.drive_phase == BossAnimDrivePhase::Windup)
            .map_or(row.frame_count, |contact| contact.clamp(1, row.frame_count));
        self.elapsed += dt;
        while self.elapsed >= row.duration_secs {
            self.elapsed -= row.duration_secs;
            if self.frame + 1 >= frames {
                if non_looping(self.current) || frames < row.frame_count {
                    self.frame = frames - 1;
                    self.clip_held = true;
                    break;
                } else {
                    self.frame = 0;
                }
            } else {
                self.frame += 1;
            }
        }
        self.frame
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BossAnimState {
    pub alive: bool,
    pub attack_active: bool,
    pub attack_windup: bool,
    /// Profile-resolved animation to play during windup, when the
    /// gameplay layer can map the boss's active profile onto this
    /// sheet's row vocabulary. `None` keeps the generic fallback.
    pub windup_anim: Option<BossAnim>,
    /// Profile-resolved animation to play during the strike.
    pub active_anim: Option<BossAnim>,
    pub pattern_timer: f32,
    /// The side the boss is DRAWN toward: -1.0 = left, +1.0 = right. Always
    /// +1.0 for a boss that declares no left/right variant (`Unmirrored`).
    pub facing: f32,
    pub pos: Vec2,
}

impl BossAnimState {
    pub fn drive_phase(self) -> BossAnimDrivePhase {
        if !self.alive {
            return BossAnimDrivePhase::Death;
        }
        if self.attack_windup {
            return BossAnimDrivePhase::Windup;
        }
        if self.attack_active {
            return BossAnimDrivePhase::Active;
        }
        BossAnimDrivePhase::Rest
    }
}

pub fn pick_boss_anim(state: BossAnimState) -> BossAnim {
    if !state.alive {
        return BossAnim::Death;
    }
    if state.attack_windup {
        return state.windup_anim.unwrap_or(BossAnim::SpikeHalo);
    }
    if state.attack_active {
        if let Some(anim) = state.active_anim {
            return anim;
        }
        // Rotate attack clips for variety; the AI uses one pattern today.
        let bucket = (state.pattern_timer.abs() as i32) % 3;
        return match bucket {
            0 => BossAnim::FloorSlam,
            1 => BossAnim::SideSweep,
            _ => BossAnim::DashEcho,
        };
    }
    BossAnim::Rest
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};

    #[test]
    fn additional_pages_keep_their_authored_asset_source() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Image>();
        let content = crate::SpriteContent::default();
        let spec = fixture_sheet();
        let mut layouts = Assets::<TextureAtlasLayout>::default();
        for page in [
            "content://library/sprites/full/body.1.png",
            "game://sprites/full/body.1.png",
            "body.1.png",
        ] {
            let mut record = spec.synth_record("body.png");
            record.images = vec!["body.png".into(), page.into()];
            let pages = build_boss_pages(
                &content, &record, &spec, "sprites/full/body.png",
                app.world().resource::<AssetServer>(), &mut layouts,
            );
            let expected = if page.contains("://") { page.to_string() }
                else { format!("sprites/full/{page}") };
            assert_eq!(pages[1].texture.path().unwrap().to_string(), expected);
        }
    }
}

#[cfg(test)]
mod layer_tests {
    use super::*;

    /// A companion layer's cell is found by the ART ROW'S NAME, not its
    /// position: a layer packed on its own may order its rows differently, and
    /// addressing it by position would draw the wrong pose's sauce.
    #[test]
    fn a_layer_cell_is_the_same_named_row_and_frame() {
        let spec = fixture_sheet();
        let art = spec.synth_record("art_spritesheet.png");
        let mut layer = spec.synth_record("art_sauce_spritesheet.png");
        layer.rows.reverse();
        for (i, row) in layer.rows.iter_mut().enumerate() {
            row.row_index = i as u32;
        }
        let asset = BossSpriteAsset {
            pages: Vec::new(),
            record: art.clone(),
            rows: BossRowBinding::positional(&spec),
            spec,
            layers: vec![BossSpriteLayer { name: "sauce".into(), pages: Vec::new(), record: layer.clone() }],
        };
        let animator = BossAnimator::new(&asset);
        let (art_row, frame) = (0usize, 1usize);
        let name = art.rows[art_row].animation.clone();
        let (_, cell) = animator.layer_cell("sauce", art_row, frame).expect("the layer has the art's rows");
        let same_name = layer.rows.iter().position(|r| r.animation == name).unwrap();
        assert_ne!(same_name, art_row, "the fixture must reorder the layer, or position and name agree");
        assert_eq!(cell.index, layer.flat_index_in_page(same_name, frame), "the layer cell is not the same-named row's");
        assert!(animator.layer_cell("paint", art_row, frame).is_none(), "an absent layer draws nothing");
    }
}

#[cfg(test)]
mod hit_reaction_tests {
    use super::*;

    /// The hit reaction is drawn from the flash alone: the row plays forward
    /// as the flash runs out, and a sheet without a `Hit` row keeps the cursor.
    #[test]
    fn the_hit_row_plays_forward_as_the_flash_runs_out() {
        let sheet = &fixture_sheet();
        let row = sheet.row(BossAnim::Hit);
        let full = row.duration_secs * row.frame_count as f32;
        assert_eq!(sheet.hit_reaction_frame(full), Some((BossAnim::Hit, 0)));
        assert_eq!(
            sheet.hit_reaction_frame(row.duration_secs * 0.5),
            Some((BossAnim::Hit, row.frame_count - 1)),
            "the last slice of the flash shows the last frame"
        );
        assert_eq!(sheet.hit_reaction_frame(0.0), None, "no flash, no overlay");

        let mut bare = sheet.clone();
        bare.rows.retain(|(anim, _)| *anim != BossAnim::Hit);
        assert_eq!(bare.hit_reaction_frame(full), None);
    }
}

#[cfg(test)]
mod row_binding_tests {
    use super::*;

    fn row(anim: BossAnim, frame_count: usize, source: Option<&str>) -> (BossAnim, AnimRow) {
        (anim, AnimRow { frame_count, duration_secs: 0.1, source: source.map(str::to_owned), retimed: false, through_strike: false, contact_frame: None })
    }

    /// A published record whose rows are `names`, in that order, seven framed
    /// cells each.
    fn record_of(names: &[&str]) -> SheetRecord {
        let rect: crate::FrameRect = ron::from_str("(x: 0, y: 0, w: 8, h: 8)").expect("a rect");
        let mut record = BossSheetSpec::unauthored().synth_record("sheet.png");
        record.target = "sheet".into();
        record.rows = names
            .iter()
            .enumerate()
            .map(|(index, name)| crate::SheetRow {
                animation: (*name).to_owned(),
                row_index: index as u32,
                frame_count: 7,
                duration_ms: 700,
                duration_secs: 0.7,
                looping: None,
                page: 0,
                mirror_of: None,
                rects: vec![rect.clone(); 7],
            })
            .collect();
        record
    }

    /// The spaghetti monster's two equal-capacity attack rows, named.
    fn named_spec() -> BossSheetSpec {
        BossSheetSpec {
            rows: vec![
                row(BossAnim::Rest, 6, Some("idle")),
                row(BossAnim::SideSweep, 7, Some("noodle_whip")),
                row(BossAnim::FloorSlam, 7, Some("meatball_volley")),
            ],
            ..BossSheetSpec::unauthored()
        }
    }

    #[test]
    fn a_continuous_strike_keeps_the_fraction_of_the_windup_frame() {
        let mut spec = named_spec();
        let anim = BossAnim::SideSweep;
        spec.rows.iter_mut().find(|(id, _)| *id == anim).unwrap().1.through_strike = true;
        let mut cursor = BossAnimFrame::new(spec);
        cursor.request_for_phase(anim, BossAnimDrivePhase::Windup);
        cursor.tick(0.25);
        cursor.request_for_phase(anim, BossAnimDrivePhase::Active);
        assert_eq!(cursor.frame, 2);
        assert!((cursor.frame_phase() - 0.5).abs() < 1e-5);
        cursor.tick(0.4);
        assert_eq!(cursor.frame, 6);
        assert_eq!(cursor.frame_phase(), 0.0);
        cursor.request_for_phase(anim, BossAnimDrivePhase::Windup);
        assert_eq!(cursor.frame, 0);
    }

    /// Swapping two rows of equal capacity in the published sheet moves
    /// each role with its named row. The positional join accepted the
    /// swapped record and drew `SideSweep` from `meatball_volley`.
    #[test]
    fn a_named_role_draws_its_own_row_when_the_published_rows_are_reordered() {
        let spec = named_spec();
        let shipped = record_of(&["idle", "noodle_whip", "meatball_volley"]);
        let swapped = record_of(&["idle", "meatball_volley", "noodle_whip"]);
        for record in [&shipped, &swapped] {
            let rows = spec.bind_to_record(record).expect("every named row is in the sheet");
            let drawn = |anim| record.rows[rows.record_row(&spec, anim)].animation.as_str();
            assert_eq!(
                (drawn(BossAnim::SideSweep), drawn(BossAnim::FloorSlam), drawn(BossAnim::Rest)),
                ("noodle_whip", "meatball_volley", "idle"),
            );
        }
        // The control: without names, the swapped record binds by position.
        let mut unnamed = spec.clone();
        unnamed.rows.iter_mut().for_each(|(_, row)| row.source = None);
        let rows = unnamed.bind_to_record(&swapped).expect("positional rows fit");
        assert_eq!(swapped.rows[rows.record_row(&unnamed, BossAnim::SideSweep)].animation, "meatball_volley");
    }

    /// A named row the sheet does not have, or one with fewer frames than
    /// the role plays, does not bind, and the refusal names the role.
    #[test]
    fn a_named_row_the_sheet_cannot_draw_is_refused() {
        let spec = named_spec();
        let missing = spec
            .bind_to_record(&record_of(&["idle", "noodle_whip"]))
            .expect_err("`meatball_volley` is not in the sheet");
        assert!(missing.contains("FloorSlam") && missing.contains("meatball_volley"), "{missing}");
        let mut short = record_of(&["idle", "noodle_whip", "meatball_volley"]);
        short.rows[2].frame_count = 5;
        let short = spec.bind_to_record(&short).expect_err("five frames cannot play seven");
        assert!(short.contains("FloorSlam"), "{short}");
        assert!(spec.names_its_rows() && !BossSheetSpec::unauthored().names_its_rows());
    }
}
