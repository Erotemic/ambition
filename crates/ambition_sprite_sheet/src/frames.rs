//! The single frame-addressing algebra for every sprite sheet.
//!
//! Every runtime reader (characters, bosses, props, melee and effect visuals,
//! projectiles) addresses the same [`SheetRecord`] shape. This module holds
//! that math once, in the base crate that gameplay and render layers use, so
//! one implementation handles trimming and multi-page packing.
//!
//! Everything here is pure integer and `glam` geometry, with no Bevy
//! `TextureAtlasLayout` (a render-feature type), so this crate stays headless.
//! A consumer turns an [`AtlasPage`]'s `rects` into a `TextureAtlasLayout`
//! with a short loop (see `build_atlas_layout` in
//! `ambition_platformer2d_actor`).
//!
//! Key contract: [`SheetRecord::atlas_page`] and
//! [`SheetRecord::flat_index_in_page`] walk rows in the same order and assign
//! each cell to the same page, so a flat index from one addresses the layout
//! from the other. The tests at the end of this file guard this.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::math::{IVec2, URect, UVec2, Vec2};

use crate::{FrameRect, SheetRecord, SheetRow};

/// A single page image's atlas cells, ready to feed a `TextureAtlasLayout`.
///
/// `extent` is at least as large as the underlying page PNG (it's the max of
/// every cell's pre-inset bottom-right corner) so cell coordinates never
/// overflow the layout. `rects` are the inset atlas cells in `(row, frame)`
/// flat order — the order [`SheetRecord::flat_index_in_page`] counts in.
#[derive(Clone, Debug, Default)]
pub struct AtlasPage {
    pub extent: UVec2,
    pub rects: Vec<URect>,
}

/// Per-frame trim geometry: where a frame's opaque alpha box sat inside the
/// full logical `frame_width`×`frame_height` frame.
///
/// The atlas packer trims each frame to its opaque bounding box for storage;
/// the stored rect is then the trimmed size and [`Self::offset`] is its
/// top-left within the logical frame. An untrimmed frame reports offset `(0,0)`
/// and `trimmed == logical`, so legacy uniform sheets see the identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTrim {
    /// Offset of the trimmed rect within the logical frame, in logical pixels.
    pub offset: IVec2,
    /// Size of the trimmed rect (== the atlas rect size), in logical pixels.
    pub trimmed: UVec2,
    /// Logical (untrimmed) frame size.
    pub logical: UVec2,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameAddress {
    pub page: u32,
    pub index: usize,
    pub trim: FrameTrim,
}

/// The frame addresses and trim for a loaded sheet, in row and frame order.
#[derive(Clone, Debug)]
pub(crate) struct PreparedFrames {
    rows: Arc<[Box<[FrameAddress]>]>,
    pub is_trimmed: bool,
}

impl PreparedFrames {
    pub fn new(record: &SheetRecord) -> Self {
        let logical = UVec2::new(record.frame_width, record.frame_height);
        let mut page_lengths = BTreeMap::<u32, usize>::new();
        let rows = record
            .rows
            .iter()
            .map(|row| {
                let rects = row.explicit_rects();
                (0..row.frame_count as usize)
                    .map(|frame| {
                        let rect = rects.get(frame);
                        let page = rect.map_or(row.page, |rect| rect.page);
                        let next = page_lengths.entry(page).or_default();
                        let address = FrameAddress {
                            page,
                            index: *next,
                            trim: frame_trim(rect, logical),
                        };
                        *next += 1;
                        address
                    })
                    .collect()
            })
            .collect();
        Self {
            rows,
            is_trimmed: record.is_trimmed(),
        }
    }

    pub fn get(&self, row: usize, frame: usize) -> Option<&FrameAddress> {
        self.rows.get(row)?.get(frame)
    }
}

impl FrameTrim {
    /// The identity trim for a `logical`-sized frame (no trimming).
    pub fn identity(logical: UVec2) -> Self {
        Self {
            offset: IVec2::ZERO,
            trimmed: logical,
            logical,
        }
    }

    /// True when this frame carries no trim (drawn the legacy uniform way).
    pub fn is_identity(&self) -> bool {
        self.offset == IVec2::ZERO && self.trimmed == self.logical
    }
}

/// Given a frame's trim geometry and the untrimmed render size and anchor,
/// return the `(custom_size, anchor)` that draws the trimmed sub-rect so the
/// logical frame's anchor lands at the same world position as the untrimmed
/// frame.
///
/// For an untrimmed frame (`offset == 0`, `trimmed == logical`) this returns
/// `(base_render_size, base_anchor)`. The `trimmed_render_*` tests guard this.
pub fn trimmed_render(trim: &FrameTrim, base_render_size: Vec2, base_anchor: Vec2) -> (Vec2, Vec2) {
    let fw = trim.logical.x.max(1) as f32;
    let fh = trim.logical.y.max(1) as f32;
    let tw = trim.trimmed.x.max(1) as f32;
    let th = trim.trimmed.y.max(1) as f32;
    let ox = trim.offset.x as f32;
    let oy = trim.offset.y as f32;
    let (ax, ay) = (base_anchor.x, base_anchor.y);
    let custom = Vec2::new(tw / fw * base_render_size.x, th / fh * base_render_size.y);
    let anchor = Vec2::new(
        ((ax + 0.5) * fw - ox - tw * 0.5) / tw,
        ((ay - 0.5) * fh + oy + th * 0.5) / th,
    );
    (custom, anchor)
}

impl SheetRow {
    /// True when this row has explicit, non-negative per-frame rects (the
    /// packed or padded path). If false, the caller derives cells from the grid
    /// stride (`label_width + col*frame_width`, `y_offset + row_index*frame_height`).
    ///
    /// A row with any negative or zero-area rect is treated as grid, because
    /// the rects cannot be `UVec2` cells. The character reader does the same.
    fn uses_explicit_rects(&self) -> bool {
        !self.rects.is_empty()
            && self
                .rects
                .iter()
                .all(|r| r.x >= 0 && r.y >= 0 && r.w > 0 && r.h > 0)
    }

    fn explicit_rects(&self) -> &[FrameRect] {
        if self.uses_explicit_rects() {
            &self.rects
        } else {
            &[]
        }
    }

    /// True when this row was freely packed — its frames carry per-frame pages
    /// that differ from the row's nominal page. For unpacked (single-page or
    /// unpacked-multipage) rows every frame uses [`SheetRow::page`].
    fn is_packed(&self) -> bool {
        self.rects.iter().any(|r| r.page != self.page)
    }

    /// Number of cells preceding `limit` on `page`. Uniform rows can count
    /// directly; only freely packed rows need to inspect individual cells.
    /// This is called for each preceding row by `flat_index_in_page`, so do
    /// not recheck packing for every frame in that row.
    fn cells_on_page_before(&self, page: u32, limit: usize) -> usize {
        if !(self.uses_explicit_rects() && self.is_packed()) {
            return if self.page == page { limit } else { 0 };
        }
        let explicit = limit.min(self.rects.len());
        let on_page = self.rects[..explicit]
            .iter()
            .filter(|rect| rect.page == page)
            .count();
        // `cell_page` falls back to the nominal page for missing rects.
        on_page + if self.page == page { limit - explicit } else { 0 }
    }

    /// Which page image frame `f` of this row draws from. Per-frame for packed
    /// rows (the packer can scatter one animation across pages for fill); the
    /// row's nominal page otherwise.
    fn cell_page(&self, f: usize) -> u32 {
        self.explicit_rects().get(f).map_or(self.page, |rect| rect.page)
    }
}

/// Shrink a cell by `inset` on every side so bilinear filtering at the seam
/// can't pull pixels from neighbouring cells. The inset is clamped so a tiny
/// cell can't invert (min ≥ max).
pub(crate) fn inset_rect(r: URect, inset: u32) -> URect {
    let inset = inset.min(r.width().min(r.height()) / 4);
    URect {
        min: UVec2::new(r.min.x + inset, r.min.y + inset),
        max: UVec2::new(
            r.max.x.saturating_sub(inset).max(r.min.x + 1),
            r.max.y.saturating_sub(inset).max(r.min.y + 1),
        ),
    }
}

fn frame_rect_to_urect(r: &FrameRect) -> URect {
    URect {
        min: UVec2::new(r.x.max(0) as u32, r.y.max(0) as u32),
        max: UVec2::new((r.x + r.w).max(0) as u32, (r.y + r.h).max(0) as u32),
    }
}

fn frame_trim(rect: Option<&FrameRect>, logical: UVec2) -> FrameTrim {
    match rect {
        Some(r) => FrameTrim {
            offset: IVec2::new(r.off.0, r.off.1),
            trimmed: UVec2::new(r.w.max(0) as u32, r.h.max(0) as u32),
            logical,
        },
        None => FrameTrim::identity(logical),
    }
}

impl SheetRecord {
    /// Which page image `(row_idx, frame)` lives in. `0` for single-page
    /// sheets. Per-frame because a freely-packed sheet can scatter one
    /// animation's frames across pages.
    pub fn frame_page_of(&self, row_idx: usize, frame: usize) -> u32 {
        self.rows
            .get(row_idx)
            .map(|r| r.cell_page(frame))
            .unwrap_or(0)
    }

    /// Build one page image's atlas cells in `(row, frame)` flat order, applying
    /// `inset` to each. Only frames assigned to `page` contribute, so a packed
    /// animation that spans pages lands the right cells on each. Rows without
    /// usable rects fall back to grid stride (those are always single-page).
    ///
    /// The returned [`AtlasPage::rects`] are addressed by
    /// [`Self::flat_index_in_page`] — same row walk, same page test.
    pub fn atlas_page(&self, page: u32, inset: u32) -> AtlasPage {
        let mut rects = Vec::new();
        let mut extent = UVec2::ONE;
        for row in &self.rows {
            let count = row.frame_count as usize;
            if row.uses_explicit_rects() {
                for r in row.rects.iter().take(count) {
                    if r.page != page {
                        continue;
                    }
                    let cell = frame_rect_to_urect(r);
                    extent = extent.max(cell.max);
                    // A trimmed frame is packed with clear texels round it, so nothing bleeds
                    // in, and its edge is art: at a low tier one texel is four of the picture.
                    let packed = r.off != (0, 0);
                    rects.push(if packed { cell } else { inset_rect(cell, inset) });
                }
            } else {
                // Grid stride — grid sheets are never packed, so the whole row
                // shares `row.page`.
                if row.page != page {
                    continue;
                }
                for col in 0..row.frame_count {
                    let x = self.label_width + col * self.frame_width;
                    let y = self.y_offset + row.row_index * self.frame_height;
                    let cell = URect {
                        min: UVec2::new(x, y),
                        max: UVec2::new(x + self.frame_width, y + self.frame_height),
                    };
                    extent = extent.max(cell.max);
                    rects.push(inset_rect(cell, inset));
                }
            }
        }
        AtlasPage { extent, rects }
    }

    /// Page-local flat atlas index of `(row_idx, frame)`: its position among all
    /// frames on the *same page*, in `(row, frame)` order. For a single-page
    /// sheet this is the global index. Exactly addresses the layout
    /// [`Self::atlas_page`] builds for `frame_page_of(row_idx, frame)`.
    pub fn flat_index_in_page(&self, row_idx: usize, frame: usize) -> usize {
        let Some(target) = self.rows.get(row_idx) else {
            return 0;
        };
        let f = frame.min((target.frame_count as usize).saturating_sub(1));
        let page = target.cell_page(f);
        let mut count = 0usize;
        for (ri, row) in self.rows.iter().enumerate() {
            if ri > row_idx {
                break;
            }
            let limit = if ri == row_idx {
                f
            } else {
                row.frame_count as usize
            };
            count += row.cells_on_page_before(page, limit);
        }
        count
    }

    /// Trim geometry of `(row_idx, frame)`: the stored (trimmed) rect size + its
    /// offset within the logical frame. Untrimmed frames report offset `(0,0)`
    /// and the full logical size.
    pub fn frame_trim(&self, row_idx: usize, frame: usize) -> FrameTrim {
        let logical = UVec2::new(self.frame_width, self.frame_height);
        let Some(row) = self.rows.get(row_idx) else {
            return FrameTrim::identity(logical);
        };
        let f = frame.min((row.frame_count as usize).saturating_sub(1));
        frame_trim(row.explicit_rects().get(f), logical)
    }

    /// True when any frame of this sheet was alpha-trimmed (so a renderer must adjust sprite
    /// size + anchor per frame via [`trimmed_render`]).
    pub fn is_trimmed(&self) -> bool {
        self.rows
            .iter()
            .any(|row| row.uses_explicit_rects() && row.rects.iter().any(|r| r.off != (0, 0)))
    }
}

#[cfg(test)]
mod tests;
