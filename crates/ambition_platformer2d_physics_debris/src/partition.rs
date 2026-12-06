//! Partition a visual surface into bounded pieces.

use ambition_geometry::polygon::clip_half_plane;
use ambition_platformer2d_core::sim_random::sim_random;
use bevy::math::{DVec2, Vec2};

pub use ambition_vfx::fracture_pattern::PiecePolygon;
use ambition_vfx::fracture_pattern::MAX_FRACTURE_PIECES;

const RECT: [DVec2; 4] = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
const SITE_RANDOM: u64 = 0x1734_0000_F3A1_0003;

/// Sections of a rectangle of the given aspect ratio.
///
/// One site in each grid cell keeps the pieces separated. Clip each region
/// against the same site bisectors to give adjacent pieces the same seams.
pub fn partition_rect(size: Vec2, count: usize, seed: u64) -> Vec<PiecePolygon> {
    let count = count.min(MAX_FRACTURE_PIECES);
    if count == 0 || !size.is_finite() || size.min_element() <= 0.0 {
        return Vec::new();
    }
    let size = size.as_dvec2();
    let metric = (size / size.max_element()).powf(2.0);
    let rows = ((count as f64 * size.y / size.x).sqrt().round() as usize).clamp(1, count);
    let mut sites = Vec::with_capacity(count);
    for row in 0..rows {
        let columns = count / rows + usize::from(row < count % rows);
        for column in 0..columns {
            let key = sites.len();
            let x = (column as f64 + offset(seed, key, 0)) / columns as f64;
            let y = (row as f64 + offset(seed, key, 1)) / rows as f64;
            sites.push(DVec2::new(x, y));
        }
    }

    let mut boundary = Vec::with_capacity(count + RECT.len());
    let mut clipped = Vec::with_capacity(boundary.capacity());
    let mut pieces = Vec::with_capacity(count);
    for (key, &site) in sites.iter().enumerate() {
        boundary.clear();
        boundary.extend(RECT);
        for &other in &sites {
            let midpoint = (site + other) * 0.5;
            let normal = (site - other) * metric;
            clip_half_plane(&boundary, |point| (point - midpoint).dot(normal), &mut clipped);
            std::mem::swap(&mut boundary, &mut clipped);
        }
        pieces.extend(PiecePolygon::from_boundary(key, &boundary));
    }
    pieces
}

/// Maximum number of collision-free cells from one source.
pub const MAX_CELL_DISSOLVE_PIECES: usize = 24;

/// Divide a source into a rectangular cell grid. All cells have the same
/// boundaries in texture and room coordinates. Choose the grid for the
/// available piece budget, so a lower quality does not leave missing cells.
pub fn partition_cell_grid(size: Vec2, count: usize) -> Vec<PiecePolygon> {
    let count = count.min(MAX_CELL_DISSOLVE_PIECES);
    if count == 0 || !size.is_finite() || size.min_element() <= 0.0 {
        return Vec::new();
    }
    let rows = ((count as f64 * f64::from(size.y) / f64::from(size.x)).sqrt().round() as usize).clamp(1, count);
    let cols = count / rows;
    let mut pieces = Vec::with_capacity(rows * cols);
    for row in 0..rows {
        for col in 0..cols {
            let x0 = col as f64 / cols as f64;
            let x1 = (col + 1) as f64 / cols as f64;
            let y0 = row as f64 / rows as f64;
            let y1 = (row + 1) as f64 / rows as f64;
            let boundary = [DVec2::new(x0, y0), DVec2::new(x1, y0), DVec2::new(x1, y1), DVec2::new(x0, y1)];
            pieces.extend(PiecePolygon::from_boundary(row * cols + col, &boundary));
        }
    }
    pieces
}

fn offset(seed: u64, site: usize, axis: u64) -> f64 {
    let bits = sim_random(SITE_RANDOM, seed, site as u64, axis);
    0.2 + f64::from((bits >> 32) as u32) * (0.6 / (f64::from(u32::MAX) + 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_grid_covers_the_source_at_each_budget() {
        for size in [Vec2::splat(48.0), Vec2::new(24.0, 80.0), Vec2::new(96.0, 24.0)] {
            for count in 1..=MAX_CELL_DISSOLVE_PIECES {
                let pieces = partition_cell_grid(size, count);
                assert!(!pieces.is_empty() && pieces.len() <= count);
                assert!((pieces.iter().map(|p| p.area).sum::<f32>() - 1.0).abs() < 1e-5);
                assert!(pieces.iter().all(|p| p.boundary.len() == 4 && (p.area - pieces[0].area).abs() < 1e-6));
                for (i, a) in pieces.iter().enumerate() {
                    assert_eq!(a.key, i);
                    for b in &pieces[i+1..] {
                        let lo = a.boundary[0].max(b.boundary[0]);
                        let hi = a.boundary[2].min(b.boundary[2]);
                        assert!((hi-lo).min_element() <= 1e-6);
                    }
                }
            }
        }
        assert!(partition_cell_grid(Vec2::ZERO, 8).is_empty());
    }

    #[test]
    fn pieces_cover_the_source_and_keep_their_keys() {
        for size in [Vec2::splat(100.0), Vec2::new(12.0, 160.0), Vec2::new(320.0, 8.0)] {
            for count in [1, 6, MAX_FRACTURE_PIECES] {
                let pieces = partition_rect(size, count, 17);
                assert_eq!(pieces, partition_rect(size, count, 17));
                assert_eq!(pieces.len(), count);
                assert!((pieces.iter().map(|piece| piece.area).sum::<f32>() - 1.0).abs() < 1e-5);
                for (key, piece) in pieces.iter().enumerate() {
                    assert_eq!(piece.key, key);
                    assert!(piece.area > 0.005);
                    for (&a, &b) in piece.boundary.iter().zip(piece.boundary.iter().cycle().skip(1)) {
                        assert!(a.cmpge(Vec2::ZERO).all() && a.cmple(Vec2::ONE).all());
                        assert!((b - a).perp_dot(piece.centroid - a) >= -1e-6);
                    }
                }
            }
        }
    }
}
