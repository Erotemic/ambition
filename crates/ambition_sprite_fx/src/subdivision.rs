//! Clip convex material in its source coordinates and retain its texture samples.

use ambition_geometry::polygon::clip_half_plane;
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A plane in the source chart. A nonnegative distance keeps the point.
#[derive(Clone, Copy, Debug)]
pub struct HalfPlane {
    pub normal: DVec2,
    pub offset: f64,
}

impl HalfPlane {
    pub fn through(point: DVec2, normal: DVec2) -> Self {
        Self { normal, offset: -point.dot(normal) }
    }

    pub fn opposite(self) -> Self {
        Self { normal: -self.normal, offset: -self.offset }
    }
}

/// Clip one convex component. Pass disconnected components separately.
pub fn clip_convex(polygon: &[DVec2], planes: &[HalfPlane]) -> Vec<DVec2> {
    if polygon.iter().any(|p| !p.is_finite()) || winding(polygon).is_none() {
        return Vec::new();
    }
    let mut vertices = polygon.to_vec();
    let mut scratch = Vec::with_capacity(polygon.len() + planes.len());
    for plane in planes {
        if !plane.normal.is_finite() || !plane.offset.is_finite() {
            return Vec::new();
        }
        clip_half_plane(&vertices, |p| p.dot(plane.normal) + plane.offset, &mut scratch);
        std::mem::swap(&mut vertices, &mut scratch);
        if vertices.len() < 3 {
            return Vec::new();
        }
    }
    if winding(&vertices).is_none() {
        vertices.clear();
    }
    vertices
}

/// Get the winding of a convex polygon. Reject a line, sliver or concave path.
fn winding(polygon: &[DVec2]) -> Option<f64> {
    let first = *polygon.first()?;
    let area = polygon[1..].windows(2)
        .map(|edge| (edge[0] - first).perp_dot(edge[1] - first))
        .sum::<f64>();
    if !area.is_finite() || area.abs() <= 1e-10 {
        return None;
    }
    let sign = area.signum();
    let n = polygon.len();
    (0..n).all(|i| {
        let a = polygon[i];
        let b = polygon[(i + 1) % n];
        let c = polygon[(i + 2) % n];
        (b - a).perp_dot(c - b) * sign >= -1e-10
    }).then_some(sign)
}

/// Texture coordinates and vertices in the same order. All faces use CCW winding.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexturedMesh {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl TexturedMesh {
    pub fn append(
        &mut self, polygon: &[DVec2],
        position: impl Fn(DVec2) -> Vec3, sample: impl Fn(DVec2) -> Vec2,
    ) {
        if winding(polygon).is_none() {
            return;
        }
        let positions: Vec<_> = polygon.iter().map(|&p| position(p)).collect();
        let uvs: Vec<_> = polygon.iter().map(|&p| sample(p)).collect();
        if positions.iter().any(|p| !p.is_finite()) || uvs.iter().any(|p| !p.is_finite()) {
            return;
        }
        let start = positions[0].truncate();
        let area: f64 = positions[1..].windows(2).map(|edge| {
            (edge[0].truncate() - start).as_dvec2().perp_dot((edge[1].truncate() - start).as_dvec2())
        }).sum();
        if area.abs() <= 1e-10 {
            return;
        }
        let base = self.positions.len() as u32;
        self.positions.extend(positions.into_iter().map(|p| p.to_array()));
        self.uvs.extend(uvs.into_iter().map(|p| p.to_array()));
        for i in base + 1..self.positions.len() as u32 - 1 {
            self.indices.extend(if area > 0.0 { [base, i, i + 1] } else { [base, i + 1, i] });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Keep buffers for pooled meshes when no part of the source is visible.
    pub fn mesh(&self, usage: RenderAssetUsages, keep_empty_buffer: bool) -> Mesh {
        let (positions, uvs, indices) = if self.is_empty() && keep_empty_buffer {
            (vec![[0.0; 3]; 3], vec![[0.0; 2]; 3], vec![0, 1, 2])
        } else {
            (self.positions.clone(), self.uvs.clone(), self.indices.clone())
        };
        let count = positions.len();
        Mesh::new(PrimitiveTopology::TriangleList, usage)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32(indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: [DVec2; 4] = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];

    #[test]
    fn complementary_cuts_preserve_the_texture_area_after_a_second_clip() {
        let trim = HalfPlane::through(DVec2::new(0.0, 0.2), DVec2::Y);
        let cut = HalfPlane::through(DVec2::splat(0.5), DVec2::new(0.5, 1.0));
        let mut pixels = 0.0;
        for plane in [cut, cut.opposite()] {
            let points = clip_convex(&SQUARE, &[trim, plane]);
            let mut mesh = TexturedMesh::default();
            mesh.append(&points, |p| Vec3::new(-p.x as f32 * 3.0, p.y as f32 * 2.0, 0.0), |p| p.as_vec2());
            for triangle in mesh.indices.chunks_exact(3) {
                let [a,b,c] = [triangle[0],triangle[1],triangle[2]].map(|i| Vec2::from_array(mesh.uvs[i as usize]));
                let [x,y,z] = [triangle[0],triangle[1],triangle[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]).truncate());
                assert!((y-x).perp_dot(z-x) >= 0.0);
                pixels += (b-a).perp_dot(c-a).abs() * 0.5;
            }
        }
        assert!((pixels - 0.8).abs() < 1e-6);
    }

    #[test]
    fn edge_only_slivers_and_concave_input_admit_no_face() {
        for x in [1.0, 1.0 - 1e-12, 2.0, f64::NAN] {
            assert!(clip_convex(&SQUARE, &[HalfPlane::through(DVec2::new(x, 0.0), DVec2::X)]).is_empty());
        }
        let concave = [DVec2::ZERO, DVec2::X, DVec2::splat(0.25), DVec2::ONE, DVec2::Y];
        assert!(clip_convex(&concave, &[]).is_empty());
    }
}
