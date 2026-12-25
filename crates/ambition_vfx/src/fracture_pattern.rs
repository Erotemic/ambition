//! Geometry data for a fracture source.

use ambition_geometry::polygon::clip_half_plane;
use bevy::math::{DVec2, Vec2};
use serde::Deserialize;

pub const MAX_FRACTURE_PIECES: usize = 12;
pub const PROGRESSIVE_PIECES: usize = 6;

pub fn source_seed(
    object: &ambition_platformer2d_shared_tangle::sim_id::SimId, look: Option<&str>,
) -> u64 {
    use ambition_platformer2d_core::sim_random::sim_salt_for_name;
    sim_salt_for_name(object.as_str())
        ^ look.map_or(0, |look| sim_salt_for_name(look).rotate_left(17))
}

/// The number of depleted shapes for this health value.
pub fn depleted_count(total: usize, hp: i32, max_hp: i32) -> usize {
    if max_hp <= 0 {
        return 0;
    }
    let damage = i64::from(max_hp - hp.clamp(0, max_hp));
    (total.min(MAX_FRACTURE_PIECES) as i64 * damage / i64::from(max_hp)) as usize
}

pub fn sort_by_height(pieces: &mut [PiecePolygon]) {
    pieces.sort_by(|a, b| a.centroid.y.total_cmp(&b.centroid.y).then(a.key.cmp(&b.key)));
}
const MAX_VERTICES_PER_CUT: usize = 10;
const AREA_TOLERANCE: f64 = 0.00001;
const SIDE_TOLERANCE: f64 = 0.000000001;

/// One shape in the source frame. The origin is at the top left.
#[derive(Clone, Debug, PartialEq)]
pub struct PiecePolygon {
    pub key: usize,
    pub boundary: Vec<Vec2>,
    pub centroid: Vec2,
    pub area: f32,
}

impl PiecePolygon {
    pub fn from_boundary(key: usize, boundary: &[DVec2]) -> Option<Self> {
        let (area, center) = area_and_centroid(boundary)?;
        Some(Self {
            key,
            boundary: boundary.iter().map(|point| point.as_vec2()).collect(),
            centroid: center.as_vec2(),
            area: area as f32,
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FracturePattern {
    /// The polygon has positive signed area in source coordinates.
    /// Omit the closing vertex.
    cuts: Option<Vec<Vec<(f64, f64)>>>,
    coverage: Option<SourceCoverage>,
    post: Option<SeverPost>,
}

/// The cross section of a single rooted support in the logical source frame.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeverPost {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub foot: f32,
}

impl SeverPost {
    fn valid(self) -> bool {
        [self.left, self.right, self.top, self.foot].into_iter().all(|v| (0.0..=1.0).contains(&v))
            && self.left < self.right && self.top < self.foot
    }
}

impl FracturePattern {
    pub fn has_cuts(&self) -> bool {
        self.cuts.is_some()
    }

    pub fn problems(&self) -> Result<(), &'static str> {
        if let Some(cuts) = &self.cuts {
            validate_cuts(cuts)?;
        }
        if let Some(coverage) = &self.coverage {
            if coverage.version != 1 || !coverage.rows.iter().any(|&row| row != 0) {
                return Err("Coverage requires version 1 and at least one occupied cell.");
            }
        }
        if self.post.is_some_and(|post| !post.valid()) {
            return Err("A sever post requires a positive rectangle in the logical frame.");
        }
        Ok(())
    }

    pub fn post(&self) -> Option<SeverPost> {
        self.post
    }

    pub fn pieces(&self, flip_x: bool, flip_y: bool) -> Option<Vec<PiecePolygon>> {
        let cuts = self.cuts.as_ref()?;
        Some(cuts.iter().enumerate().filter_map(|(key, cut)| {
            let mut boundary = as_points(cut);
            for point in &mut boundary {
                if flip_x {
                    point.x = 1.0 - point.x;
                }
                if flip_y {
                    point.y = 1.0 - point.y;
                }
            }
            if flip_x != flip_y {
                boundary.reverse();
            }
            PiecePolygon::from_boundary(key, &boundary)
        }).collect())
    }

    pub fn coverage(&self, frame: u16) -> Option<&SourceCoverage> {
        self.coverage.as_ref().filter(|coverage| coverage.frame == frame)
    }
}

const OCCUPANCY_SIZE: usize = 16;

/// Conservative occupancy of the sampled rectangle of one idle frame.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceCoverage {
    version: u8,
    frame: u16,
    rows: [u16; OCCUPANCY_SIZE],
}

impl SourceCoverage {
    /// Measure the area of a cut within occupied cells.
    /// Geometry retains its original boundary and texture coordinates.
    pub fn area(&self, piece: &PiecePolygon, flip_x: bool, flip_y: bool) -> f32 {
        let boundary: Vec<_> = piece.boundary.iter().map(|point| {
            let mut point = point.as_dvec2();
            if flip_x {
                point.x = 1.0 - point.x;
            }
            if flip_y {
                point.y = 1.0 - point.y;
            }
            point
        }).collect();
        let min = boundary.iter().copied().reduce(DVec2::min).unwrap_or_default();
        let max = boundary.iter().copied().reduce(DVec2::max).unwrap_or_default();
        let mut a = Vec::with_capacity(boundary.len() + 4);
        let mut b = Vec::with_capacity(a.capacity());
        let step = 1.0 / OCCUPANCY_SIZE as f64;
        let mut area = 0.0;
        for (row, &mask) in self.rows.iter().enumerate() {
            let top = row as f64 * step;
            if min.y >= top + step || max.y <= top {
                continue;
            }
            for col in 0..OCCUPANCY_SIZE {
                let left = col as f64 * step;
                if mask & (1_u16 << col) == 0 || min.x >= left + step || max.x <= left {
                    continue;
                }
                clip_half_plane(&boundary, |point| point.y - top, &mut a);
                clip_half_plane(&a, |point| top + step - point.y, &mut b);
                clip_half_plane(&b, |point| point.x - left, &mut a);
                clip_half_plane(&a, |point| left + step - point.x, &mut b);
                if flip_x != flip_y {
                    b.reverse();
                }
                area += area_and_centroid(&b).map_or(0.0, |(area, _)| area);
            }
        }
        area as f32
    }
}

fn as_points(cut: &[(f64, f64)]) -> Vec<DVec2> {
    cut.iter().map(|&(x, y)| DVec2::new(x, y)).collect()
}

fn validate_cuts(cuts: &[Vec<(f64, f64)>]) -> Result<(), &'static str> {
    if cuts.is_empty() || cuts.len() > MAX_FRACTURE_PIECES {
        return Err("The partition requires one to twelve cuts.");
    }
    if cuts.iter().any(|cut| !(3..=MAX_VERTICES_PER_CUT).contains(&cut.len())) {
        return Err("Each cut requires three to ten vertices.");
    }
    let cuts: Vec<_> = cuts.iter().map(|cut| as_points(cut)).collect();
    let mut used_area = 0.0;
    for cut in &cuts {
        if cut.iter().any(|point| !point.cmpge(DVec2::ZERO).all() || !point.cmple(DVec2::ONE).all()) {
            return Err("Cut coordinates must be finite and between 0 and 1.");
        }
        if cut.iter().enumerate().any(|(index, &point)| {
            cut[index + 1..].iter().any(|&other| (point - other).length_squared() < SIDE_TOLERANCE)
        }) {
            return Err("Each cut requires distinct vertices.");
        }
        for (&a, &b) in edges(cut) {
            let side = b - a;
            if side.length_squared() < SIDE_TOLERANCE
                || cut.iter().any(|&point| side.perp_dot(point - a) < -SIDE_TOLERANCE)
            {
                return Err("Each cut requires a convex boundary in positive signed area.");
            }
        }
        let Some((area, _)) = area_and_centroid(cut) else {
            return Err("Each cut requires a positive area.");
        };
        if area < AREA_TOLERANCE {
            return Err("A cut has too little area.");
        }
        used_area += area;
    }
    let mut intersection = Vec::with_capacity(MAX_VERTICES_PER_CUT * 2);
    let mut clipped = Vec::with_capacity(intersection.capacity());
    for (i, first) in cuts.iter().enumerate() {
        for second in &cuts[i + 1..] {
            intersection.clone_from(first);
            for (&a, &b) in edges(second) {
                clip_half_plane(&intersection, |point| (b - a).perp_dot(point - a), &mut clipped);
                std::mem::swap(&mut intersection, &mut clipped);
            }
            if area_and_centroid(&intersection).is_some_and(|(area, _)| area > AREA_TOLERANCE) {
                return Err("Two cuts overlap.");
            }
        }
    }
    if (used_area - 1.0).abs() > AREA_TOLERANCE {
        return Err("The cuts must cover the complete source rectangle.");
    }
    Ok(())
}

fn edges(cut: &[DVec2]) -> impl Iterator<Item = (&DVec2, &DVec2)> {
    cut.iter().zip(cut.iter().cycle().skip(1))
}

fn area_and_centroid(boundary: &[DVec2]) -> Option<(f64, DVec2)> {
    let (&anchor, rest) = boundary.split_first()?;
    let mut twice_area = 0.0;
    let mut center_sum = DVec2::ZERO;
    for edge in rest.windows(2) {
        let a = edge[0] - anchor;
        let b = edge[1] - anchor;
        let wedge = a.perp_dot(b);
        twice_area += wedge;
        center_sum += (a + b) * wedge;
    }
    (twice_area > 0.0).then(|| (twice_area * 0.5, anchor + center_sum / (3.0 * twice_area)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(edge: f64) -> Vec<(f64, f64)> {
        vec![(0.0, 0.0), (edge, 0.0), (edge, 1.0), (0.0, 1.0)]
    }

    fn right(edge: f64) -> Vec<(f64, f64)> {
        vec![(edge, 0.0), (1.0, 0.0), (1.0, 1.0), (edge, 1.0)]
    }

    #[test]
    fn authored_cuts_require_complete_nonoverlapping_convex_shapes() {
        assert!(validate_cuts(&[left(0.4), right(0.4)]).is_ok());
        assert!(validate_cuts(&[left(0.6), right(0.4)]).is_err());
        assert!(validate_cuts(&[left(0.4), right(0.6)]).is_err());
        assert!(validate_cuts(&[vec![(0.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)]]).is_err());
        assert!(validate_cuts(&[left(f64::NAN)]).is_err());
    }

    #[test]
    fn sparse_coverage_measures_the_same_cut_after_a_flip() {
        let mut rows = [0; OCCUPANCY_SIZE];
        rows[0] = 0b1000_0000_0000_0001;
        rows[15] = 0b1000_0000_0000_0001;
        let pattern = FracturePattern {
            cuts: Some(vec![left(0.30), right(0.30)]),
            coverage: Some(SourceCoverage { version: 1, frame: 3, rows }),
            post: None,
        };
        assert!(pattern.coverage(2).is_none());
        let mask = pattern.coverage(3).unwrap();
        let ordinary = pattern.pieces(false, false).unwrap();
        let reflected = pattern.pieces(true, false).unwrap();
        for (a, b) in ordinary.iter().zip(reflected.iter()) {
            assert_eq!(a.key, b.key);
            assert_eq!(mask.area(a, false, false), mask.area(b, true, false));
            assert!(mask.area(a, false, false) > 0.0);
            assert!(mask.area(a, false, false) < a.area / 4.0);
        }
    }
}
