//! IntGrid layer decoding: grid-cell values → engine collision/water/climbable.
//!
//! Owns the layer-name and IntGrid-value constants and the emit helpers that
//! merge cells into rectangles and turn them into `ae::Block`s, water regions,
//! and climbable regions. All `pub(super)`; used by sibling `conversion`.

use ambition_platformer2d_core as ae;

use super::LdtkLayerInstance;

pub(super) const AMBITION_LAYER: &str = "Ambition";
pub(super) const COLLISION_LAYER: &str = "Collision";
pub(super) const WATER_LAYER: &str = "Water";
pub(super) const CLIMBABLE_LAYER: &str = "Climbable";
pub(super) const STRUCTURE_LAYER: &str = "Structure";
pub(super) const GRID: i32 = 16;

/// IntGrid Water layer values. Distinct from Collision values because
/// they live on a separate layer (see `WATER_LAYER`).
pub(super) const WATER_INT_GRID_CLEAR: i32 = 1;
pub(super) const WATER_INT_GRID_MURKY: i32 = 2;

/// IntGrid Climbable layer values. A separate layer keeps ladders, vines, and
/// climbable walls out of the collision value space. Each cell run on the
/// `Climbable` layer becomes a `ClimbableRegion` of the matching `kind`.
pub(super) const CLIMBABLE_INT_GRID_LADDER: i32 = 1;
pub(super) const CLIMBABLE_INT_GRID_VINE: i32 = 2;
pub(super) const CLIMBABLE_INT_GRID_WALL: i32 = 3;

/// IntGrid Structure layer values. A separate layer keeps the posts, beams
/// and railings of a built structure out of the collision value space: no
/// body touches them. Each cell run becomes a `StructurePiece`.
pub(super) const STRUCTURE_INT_GRID_POST: i32 = 1;
pub(super) const STRUCTURE_INT_GRID_BEAM: i32 = 2;
pub(super) const STRUCTURE_INT_GRID_RAIL: i32 = 3;

// IntGrid value → engine block kind.
//
// The source of truth is the authored LDtk project's IntGrid layer
// definitions. `tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/intgrid.py`
// mirrors them for tooling. A value here that the project does not cover
// fails validation at compose time.
pub(super) const INT_GRID_SOLID: i32 = 1;
pub(super) const INT_GRID_ONE_WAY: i32 = 2;
pub(super) const INT_GRID_BLINK_SOFT: i32 = 3;
pub(super) const INT_GRID_BLINK_HARD: i32 = 4;
pub(super) const INT_GRID_HAZARD: i32 = 5;

pub(super) fn int_grid_value_to_block(
    value: i32,
    min: ae::Vec2,
    size: ae::Vec2,
) -> Result<ae::Block, String> {
    match value {
        INT_GRID_SOLID => Ok(ae::Block::solid("ldtk solid", min, size)),
        INT_GRID_ONE_WAY => Ok(ae::Block::one_way("ldtk one-way", min, size)),
        INT_GRID_BLINK_SOFT => Ok(ae::Block::blink_wall(
            "ldtk blink-soft",
            min,
            size,
            ae::BlinkWallTier::Soft,
        )),
        INT_GRID_BLINK_HARD => Ok(ae::Block::blink_wall(
            "ldtk blink-hard",
            min,
            size,
            ae::BlinkWallTier::Hard,
        )),
        // Reset tile: it returns the toucher to spawn and does not damage.
        // `BlockKind::Hazard` sets `ResetCause::Hazard` and `integrate_home_body`
        // teleports.
        //
        // A hazard that hurts is a `DamageVolume` entity, static or moving. IntGrid
        // cannot carry a per-cell damage amount or motion path, so damage is
        // entity-only.
        INT_GRID_HAZARD => Ok(ae::Block::hazard("ldtk hazard", min, size)),
        other => Err(format!("unknown IntGrid value {other}")),
    }
}

/// Two-pass rectangle merge over the IntGrid:
///   1. Per-row horizontal coalesce: each row collapses adjacent
///      same-value cells into a single run.
///   2. Per-column vertical merge: adjacent rows that produced the
///      *exact same span* (same x extent, same value) are stacked into
///      one taller block.
///
/// Invariant: every cell ends up covered by exactly one rectangle.
pub(super) fn merge_intgrid_rects(
    layer: &LdtkLayerInstance,
    offset: ae::Vec2,
) -> Result<Vec<(i32, ae::Vec2, ae::Vec2)>, String> {
    let cw = layer.c_wid;
    let ch = layer.c_hei;
    let grid = layer.grid_size as f32;
    if cw <= 0 || ch <= 0 || layer.int_grid_csv.is_empty() {
        return Ok(Vec::new());
    }
    let expected = (cw as usize) * (ch as usize);
    if layer.int_grid_csv.len() != expected {
        return Err(format!(
            "intGridCsv length {} does not match cWid*cHei = {}*{} = {expected}",
            layer.int_grid_csv.len(),
            cw,
            ch
        ));
    }
    let cells = &layer.int_grid_csv;
    let cw_usize = cw as usize;
    let ch_usize = ch as usize;

    // Pass 1: produce per-row runs as (cx, x_end, cy, value).
    let mut runs: Vec<(usize, usize, usize, i32)> = Vec::new();
    for cy in 0..ch_usize {
        let mut cx = 0;
        while cx < cw_usize {
            let value = cells[cy * cw_usize + cx];
            if value == 0 {
                cx += 1;
                continue;
            }
            let mut x_end = cx + 1;
            while x_end < cw_usize && cells[cy * cw_usize + x_end] == value {
                x_end += 1;
            }
            runs.push((cx, x_end, cy, value));
            cx = x_end;
        }
    }

    // Pass 2: stack runs vertically when the next-row run has the same
    // [cx, x_end) span and value.
    let mut consumed = vec![false; runs.len()];
    let mut by_row_cx: std::collections::HashMap<(usize, usize), usize> =
        std::collections::HashMap::with_capacity(runs.len());
    for (i, &(cx, _, cy, _)) in runs.iter().enumerate() {
        by_row_cx.insert((cy, cx), i);
    }

    let mut rects = Vec::new();
    for i in 0..runs.len() {
        if consumed[i] {
            continue;
        }
        let (cx, x_end, cy, value) = runs[i];
        let mut y_end = cy + 1;
        while y_end < ch_usize {
            let Some(&next_idx) = by_row_cx.get(&(y_end, cx)) else {
                break;
            };
            let (n_cx, n_x_end, _, n_value) = runs[next_idx];
            if consumed[next_idx] || n_cx != cx || n_x_end != x_end || n_value != value {
                break;
            }
            consumed[next_idx] = true;
            y_end += 1;
        }
        let min = ae::Vec2::new(cx as f32 * grid, cy as f32 * grid) + offset;
        let size = ae::Vec2::new((x_end - cx) as f32 * grid, (y_end - cy) as f32 * grid);
        rects.push((value, min, size));
    }
    Ok(rects)
}

pub(super) fn emit_collision_blocks_from_intgrid(
    layer: &LdtkLayerInstance,
    offset: ae::Vec2,
    geo_layer_key: &str,
) -> Result<Vec<ae::Block>, String> {
    let rects = merge_intgrid_rects(layer, offset)?;
    let mut blocks = Vec::with_capacity(rects.len());
    for (ordinal, (value, min, size)) in rects.into_iter().enumerate() {
        let mut block = int_grid_value_to_block(value, min, size)
            .map_err(|message| format!("rect value={value} {size:?}: {message}"))?;
        // Durable identity (docs/concepts/movement-collision.md): the merge is
        // deterministic (row-major coalesce, then column stack), so the ordinal is
        // stable for a map. `geo_layer_key` is level-scoped ("{level}/{layer}")
        // because an active area can span many levels with this layer.
        block.id = ae::GeoId::tile_layer(geo_layer_key, ordinal as u16);
        blocks.push(block);
    }
    Ok(blocks)
}

/// Lower a Water IntGrid layer to `WaterRegion` rectangles. Value 1 gives
/// `WaterKind::Clear`; value 2 gives `WaterKind::Murky`. Tuning is
/// `WaterVolumeSpec::default()`; per-volume tuning uses the entity path.
pub(super) fn emit_water_regions_from_intgrid(
    layer: &LdtkLayerInstance,
    offset: ae::Vec2,
) -> Result<Vec<ae::WaterRegion>, String> {
    let rects = merge_intgrid_rects(layer, offset)?;
    let mut regions = Vec::with_capacity(rects.len());
    for (value, min, size) in rects {
        let kind = match value {
            WATER_INT_GRID_CLEAR => ae::WaterKind::Clear,
            WATER_INT_GRID_MURKY => ae::WaterKind::Murky,
            other => return Err(format!("unknown Water IntGrid value {other}")),
        };
        regions.push(ae::WaterRegion::new(
            ae::aabb_from_min_size(min, size),
            kind,
            ae::WaterVolumeSpec::default(),
        ));
    }
    Ok(regions)
}

/// Lower a Climbable IntGrid layer to `ClimbableRegion` rectangles, like
/// `emit_water_regions_from_intgrid`. Value 1 → Ladder, 2 → Vine, 3 → Wall.
/// Tuning is `ClimbableSpec::default()` (180 px/sec climb_speed, 0.25
/// strafe_factor).
pub(super) fn emit_climbable_regions_from_intgrid(
    layer: &LdtkLayerInstance,
    offset: ae::Vec2,
) -> Result<Vec<ae::ClimbableRegion>, String> {
    let rects = merge_intgrid_rects(layer, offset)?;
    let mut regions = Vec::with_capacity(rects.len());
    for (value, min, size) in rects {
        let kind = match value {
            CLIMBABLE_INT_GRID_LADDER => ae::ClimbableKind::Ladder,
            CLIMBABLE_INT_GRID_VINE => ae::ClimbableKind::Vine,
            CLIMBABLE_INT_GRID_WALL => ae::ClimbableKind::Wall,
            other => return Err(format!("unknown Climbable IntGrid value {other}")),
        };
        regions.push(ae::ClimbableRegion::new(
            ae::aabb_from_min_size(min, size),
            kind,
            ae::ClimbableSpec::default(),
        ));
    }
    Ok(regions)
}

/// Lower a Structure IntGrid layer to `StructurePiece` rectangles, like
/// `emit_climbable_regions_from_intgrid`. Value 1 → Post, 2 → Beam, 3 → Rail.
pub(super) fn emit_structure_pieces_from_intgrid(
    layer: &LdtkLayerInstance,
    offset: ae::Vec2,
) -> Result<Vec<ambition_platformer2d_world::rooms::StructurePiece>, String> {
    use ambition_platformer2d_world::rooms::{StructureKind, StructurePiece};
    let rects = merge_intgrid_rects(layer, offset)?;
    let mut pieces = Vec::with_capacity(rects.len());
    for (value, min, size) in rects {
        let kind = match value {
            STRUCTURE_INT_GRID_POST => StructureKind::Post,
            STRUCTURE_INT_GRID_BEAM => StructureKind::Beam,
            STRUCTURE_INT_GRID_RAIL => StructureKind::Rail,
            other => return Err(format!("unknown Structure IntGrid value {other}")),
        };
        pieces.push(StructurePiece { kind, aabb: ae::aabb_from_min_size(min, size) });
    }
    Ok(pieces)
}

#[cfg(test)]
mod intgrid_tests {
    //! Pure coverage for the IntGrid -> collision-rect lowering.
    use super::*;

    const G: f32 = 16.0;

    fn layer(c_wid: i32, c_hei: i32, csv: Vec<i32>) -> LdtkLayerInstance {
        LdtkLayerInstance {
            identifier: "Collision".into(),
            layer_type: "IntGrid".into(),
            c_wid,
            c_hei,
            grid_size: G as i32,
            entity_instances: Vec::new(),
            int_grid_csv: csv,
            grid_tiles: Vec::new(),
        }
    }

    fn merge(c_wid: i32, c_hei: i32, csv: Vec<i32>) -> Vec<(i32, ae::Vec2, ae::Vec2)> {
        merge_intgrid_rects(&layer(c_wid, c_hei, csv), ae::Vec2::ZERO).expect("merge ok")
    }

    #[test]
    fn horizontal_floor_merges_to_one_block_and_applies_offset() {
        let rects =
            merge_intgrid_rects(&layer(4, 1, vec![1, 1, 1, 1]), ae::Vec2::new(100.0, 200.0))
                .unwrap();
        assert_eq!(rects.len(), 1);
        let (value, min, size) = rects[0];
        assert_eq!(value, INT_GRID_SOLID);
        assert_eq!(min, ae::Vec2::new(100.0, 200.0));
        assert_eq!(size, ae::Vec2::new(4.0 * G, G));
    }

    #[test]
    fn vertical_wall_stacks_to_one_block() {
        let rects = merge(1, 3, vec![1, 1, 1]);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].2, ae::Vec2::new(G, 3.0 * G));
    }

    #[test]
    fn staircase_stays_per_row() {
        // widths 1, 2, 3 down the rows -> no two adjacent rows share a span.
        let rects = merge(3, 3, vec![1, 0, 0, 1, 1, 0, 1, 1, 1]);
        assert_eq!(rects.len(), 3, "staircase must not vertically merge");
    }

    #[test]
    fn adjacent_different_values_do_not_merge() {
        let rects = merge(1, 2, vec![INT_GRID_SOLID, INT_GRID_ONE_WAY]);
        assert_eq!(rects.len(), 2);
        let values: Vec<i32> = rects.iter().map(|r| r.0).collect();
        assert!(values.contains(&INT_GRID_SOLID) && values.contains(&INT_GRID_ONE_WAY));
    }

    #[test]
    fn every_nonzero_cell_is_covered_exactly_once() {
        // Mixed grid; the documented invariant is total rect area == #nonzero.
        let csv = vec![1, 1, 0, 1, 1, 2, 0, 2, 2];
        let nonzero = csv.iter().filter(|&&v| v != 0).count();
        let rects = merge(3, 3, csv);
        let covered: f32 = rects
            .iter()
            .map(|(_, _, size)| (size.x / G) * (size.y / G))
            .sum();
        assert_eq!(covered as usize, nonzero);
    }

    #[test]
    fn length_mismatch_is_an_error() {
        let err = merge_intgrid_rects(&layer(2, 2, vec![1, 1, 1]), ae::Vec2::ZERO);
        assert!(err.is_err(), "csv len 3 != 2*2 must error");
    }

    #[test]
    fn empty_grid_yields_no_rects() {
        assert!(merge(0, 0, vec![]).is_empty());
        assert!(merge(2, 2, vec![0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn value_to_block_maps_known_values_and_rejects_unknown() {
        let min = ae::Vec2::ZERO;
        let size = ae::Vec2::new(G, G);
        for v in [
            INT_GRID_SOLID,
            INT_GRID_ONE_WAY,
            INT_GRID_BLINK_SOFT,
            INT_GRID_BLINK_HARD,
            INT_GRID_HAZARD,
        ] {
            assert!(
                int_grid_value_to_block(v, min, size).is_ok(),
                "value {v} should map"
            );
        }
        assert!(int_grid_value_to_block(99, min, size).is_err());
    }

    /// §3.6 determinism contract: tile geometry is named by the level-scoped layer
    /// key and the row-major merge ordinal. Two separate runs get distinct, stable
    /// ids.
    #[test]
    fn intgrid_blocks_carry_level_scoped_tile_layer_geo_ids() {
        let blocks = emit_collision_blocks_from_intgrid(
            &layer(3, 1, vec![1, 0, 1]),
            ae::Vec2::ZERO,
            "wake_room/Collision",
        )
        .expect("merge succeeds");
        assert_eq!(blocks.len(), 2);
        assert_eq!(
            blocks[0].id,
            ae::GeoId::tile_layer("wake_room/Collision", 0)
        );
        assert_eq!(
            blocks[1].id,
            ae::GeoId::tile_layer("wake_room/Collision", 1)
        );
    }
}

impl super::project::LdtkLevel {

    pub(super) fn collision_layer(&self) -> Option<&LdtkLayerInstance> {
        self.layer_instances
            .iter()
            .find(|layer| layer.identifier == COLLISION_LAYER)
    }

    pub(super) fn water_layer(&self) -> Option<&LdtkLayerInstance> {
        self.layer_instances
            .iter()
            .find(|layer| layer.identifier == WATER_LAYER)
    }

    pub(super) fn climbable_layer(&self) -> Option<&LdtkLayerInstance> {
        self.layer_instances
            .iter()
            .find(|layer| layer.identifier == CLIMBABLE_LAYER)
    }

    pub(super) fn structure_layer(&self) -> Option<&LdtkLayerInstance> {
        self.layer_instances
            .iter()
            .find(|layer| layer.identifier == STRUCTURE_LAYER)
    }

}
