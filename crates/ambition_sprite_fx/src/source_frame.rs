//! Sample a sprite for subdivision into planar pieces.

use crate::{anchored_quad_corners, sprite_frame_basis};
use crate::subdivision::{clip_convex, HalfPlane, TexturedMesh};
use bevy::math::DVec2;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};
use bevy::sprite_render::{AlphaMode2d, ColorMaterial};

/// One drawable quad with the presentation data of its displayed frame.
#[derive(Clone)]
pub struct SourcePatch {
    pub frame: SourceFrame,
    uv_origin: Vec2,
    uv_span: Vec2,
    image: Option<Handle<Image>>,
    tint: Color,
}

/// The logical plane of one patch or an assembly of patches.
#[derive(Clone, Copy)]
pub struct SourceFrame {
    origin: Vec3,
    across: Vec3,
    down: Vec3,
}

impl SourceFrame {
    pub fn around(patches: &[(SourcePatch, Option<u16>)]) -> Self {
        let basis = patches[0].0.frame;
        if patches.len() == 1 {
            return basis;
        }
        let mut min = Vec2::ZERO;
        let mut max = Vec2::ONE;
        for (patch, _) in &patches[1..] {
            for corner in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y] {
                let projected = basis.coordinates(patch.point(corner));
                min = min.min(projected);
                max = max.max(projected);
            }
        }
        Self {
            origin: basis.point(min),
            across: basis.across * (max.x - min.x),
            down: basis.down * (max.y - min.y),
        }
    }

    pub fn size(self) -> Vec2 {
        Vec2::new(self.across.length(), self.down.length())
    }

    pub fn point(self, uv: Vec2) -> Vec3 {
        self.origin + self.across * uv.x + self.down * uv.y
    }

    pub fn coordinates(self, point: Vec3) -> Vec2 {
        Mat2::from_cols(self.across.truncate(), self.down.truncate()).inverse()
            * (point - self.origin).truncate()
    }

    /// Select a rectangle in this chart. Coordinates may extend past the crop.
    pub fn subframe(self, rect: Rect) -> Self {
        Self {
            origin: self.point(rect.min),
            across: self.across * rect.width(),
            down: self.down * rect.height(),
        }
    }

    /// Recover the untrimmed chart from the drawn crop in logical coordinates.
    pub fn untrim(self, crop: Rect) -> Self {
        self.subframe(Rect {
            min: -crop.min / crop.size(),
            max: (Vec2::ONE - crop.min) / crop.size(),
        })
    }
}

impl SourcePatch {
    pub fn from_sprite(
        sprite: &Sprite,
        anchor: Anchor,
        transform: &GlobalTransform,
        layouts: &Assets<TextureAtlasLayout>,
        images: &Assets<Image>,
    ) -> Option<Self> {
        let size = sprite_frame_basis(sprite, layouts, images)?.size;
        let (min, max) = anchored_quad_corners(size, anchor.0);
        let origin = transform.transform_point(Vec3::new(min.x, max.y, 0.0));
        let across = transform.affine().transform_vector3(Vec3::X * size.x);
        let down = transform.affine().transform_vector3(Vec3::NEG_Y * size.y);
        if !origin.is_finite() || !across.is_finite() || !down.is_finite()
            || across.truncate().perp_dot(down.truncate()) == 0.0
        {
            return None;
        }
        Self::from_frame(sprite, SourceFrame { origin, across, down }, layouts, images)
    }

    /// Sample a sprite on a chart recovered from its rendered source.
    pub fn from_frame(
        sprite: &Sprite, place: SourceFrame,
        layouts: &Assets<TextureAtlasLayout>, images: &Assets<Image>,
    ) -> Option<Self> {
        if !matches!(sprite.image_mode, SpriteImageMode::Auto) {
            return None;
        }
        let image = (sprite.image != Handle::default()).then(|| sprite.image.clone());
        if image.as_ref().is_some_and(|image| !images.contains(image.id())) {
            return None;
        }
        let frame = sprite_frame_basis(sprite, layouts, images)?;
        let uv_min = Vec2::new(frame.uv_rect.x, frame.uv_rect.y);
        let uv_max = Vec2::new(frame.uv_rect.z, frame.uv_rect.w);
        if !frame.size.is_finite() || frame.size.min_element() <= 0.0
            || !frame.uv_rect.is_finite() || (uv_max - uv_min).min_element() <= 0.0
            || uv_min.min_element() < 0.0 || uv_max.max_element() > 1.0
        {
            return None;
        }
        let mut uv_origin = uv_min;
        let mut uv_span = uv_max - uv_min;
        if sprite.flip_x {
            uv_origin.x = uv_max.x;
            uv_span.x = -uv_span.x;
        }
        if sprite.flip_y {
            uv_origin.y = uv_max.y;
            uv_span.y = -uv_span.y;
        }
        Some(Self { frame: place, uv_origin, uv_span, image, tint: sprite.color })
    }

    pub fn flips(&self) -> (bool, bool) {
        (self.uv_span.x < 0.0, self.uv_span.y < 0.0)
    }

    pub fn point(&self, uv: Vec2) -> Vec3 {
        self.frame.point(uv)
    }

    pub fn material(&self) -> ColorMaterial {
        ColorMaterial {
            color: self.tint,
            texture: self.image.clone(),
            alpha_mode: AlphaMode2d::Blend,
            ..Default::default()
        }
    }

    pub fn clip_mesh(&self, frame: SourceFrame, polygon: &[Vec2], pivot: Vec3) -> Option<Mesh> {
        let polygon: Vec<_> = polygon.iter().map(|&uv| self.frame.coordinates(frame.point(uv)).as_dvec2()).collect();
        let limits = [
            HalfPlane::through(DVec2::ZERO, DVec2::X),
            HalfPlane::through(DVec2::X, DVec2::NEG_X),
            HalfPlane::through(DVec2::ZERO, DVec2::Y),
            HalfPlane::through(DVec2::Y, DVec2::NEG_Y),
        ];
        let mut mesh = TexturedMesh::default();
        self.append(&mut mesh, &clip_convex(&polygon, &limits), pivot);
        (!mesh.is_empty()).then(|| mesh.mesh(RenderAssetUsages::default(), false))
    }

    pub fn mesh_at(&self, boundary: &[Vec2], pivot: Vec3) -> Mesh {
        self.mesh_of(std::iter::once(boundary), pivot)
    }

    pub fn mesh_of<'a>(&self, polygons: impl IntoIterator<Item = &'a [Vec2]>, pivot: Vec3) -> Mesh {
        let mut mesh = TexturedMesh::default();
        for boundary in polygons {
            let chart: Vec<_> = boundary.iter().map(|&p| p.as_dvec2()).collect();
            self.append(&mut mesh, &chart, pivot);
        }
        mesh.mesh(RenderAssetUsages::default(), false)
    }

    pub fn append(&self, mesh: &mut TexturedMesh, polygon: &[DVec2], pivot: Vec3) {
        mesh.append(polygon, |p| self.point(p.as_vec2()) - pivot,
            |p| self.uv_origin + p.as_vec2() * self.uv_span);
    }
}

/// Place a trimmed frame in its logical chart, including flips.
pub fn logical_crop(logical: UVec2, trimmed: UVec2, offset: IVec2, (flip_x, flip_y): (bool, bool)) -> Rect {
    let logical = logical.as_vec2().max(Vec2::ONE);
    let size = trimmed.as_vec2() / logical;
    let mut min = offset.as_vec2() / logical;
    if flip_x { min.x = 1.0 - min.x - size.x; }
    if flip_y { min.y = 1.0 - min.y - size.y; }
    Rect { min, max: min + size }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_piece_keeps_its_logical_offset_in_the_displayed_chart() {
        let chart = SourceFrame {
            origin: Vec3::new(43.0, 19.0, 3.0),
            across: Quat::from_rotation_z(0.4) * Vec3::new(-108.0, 0.0, 0.0),
            down: Quat::from_rotation_z(0.4) * Vec3::new(0.0, -38.0, 0.0),
        };
        let logical = UVec2::new(120, 80);
        let original = logical_crop(logical, UVec2::new(96, 52), IVec2::new(19, 17), (true, true));
        let fragment = logical_crop(logical, UVec2::new(29, 11), IVec2::new(38, 23), (true, true));
        let recovered = chart.subframe(original).untrim(original).subframe(fragment);
        for uv in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y, Vec2::splat(0.5)] {
            let sample = fragment.min + uv * fragment.size();
            assert!(recovered.point(uv).abs_diff_eq(chart.point(sample), 2e-5));
        }
    }
}
