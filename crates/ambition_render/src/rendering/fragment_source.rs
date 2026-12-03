//! Sample a sprite for subdivision into planar pieces.

use ambition_geometry::polygon::clip_half_plane;
use ambition_platformer2d_physics_debris::partition::PiecePolygon;
use ambition_sprite_fx::{anchored_quad_corners, sprite_frame_basis};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};
use bevy::sprite_render::{AlphaMode2d, ColorMaterial};

/// One drawable quad with the presentation data of its displayed frame.
pub(crate) struct SourcePatch {
    pub(crate) frame: SourceFrame,
    uv_origin: Vec2,
    uv_span: Vec2,
    image: Option<Handle<Image>>,
    tint: Color,
}

/// The logical plane of one patch or an assembly of patches.
#[derive(Clone, Copy)]
pub(crate) struct SourceFrame {
    origin: Vec3,
    across: Vec3,
    down: Vec3,
}

impl SourceFrame {
    pub(crate) fn around(patches: &[(SourcePatch, Option<u16>)]) -> Self {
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

    pub(crate) fn size(self) -> Vec2 {
        Vec2::new(self.across.length(), self.down.length())
    }

    pub(crate) fn point(self, uv: Vec2) -> Vec3 {
        self.origin + self.across * uv.x + self.down * uv.y
    }

    fn coordinates(self, point: Vec3) -> Vec2 {
        Mat2::from_cols(self.across.truncate(), self.down.truncate()).inverse()
            * (point - self.origin).truncate()
    }

    fn winding(self) -> f32 {
        self.across.truncate().perp_dot(self.down.truncate())
    }
}

impl SourcePatch {
    pub(crate) fn from_sprite(
        sprite: &Sprite,
        anchor: Anchor,
        transform: &GlobalTransform,
        layouts: &Assets<TextureAtlasLayout>,
        images: &Assets<Image>,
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
        let (min, max) = anchored_quad_corners(frame.size, anchor.0);
        let origin = transform.transform_point(Vec3::new(min.x, max.y, 0.0));
        let across = transform.affine().transform_vector3(Vec3::X * frame.size.x);
        let down = transform.affine().transform_vector3(Vec3::NEG_Y * frame.size.y);
        if !origin.is_finite() || !across.is_finite() || !down.is_finite()
            || across.truncate().perp_dot(down.truncate()) == 0.0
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
        Some(Self { frame: SourceFrame { origin, across, down }, uv_origin, uv_span, image, tint: sprite.color })
    }

    pub(crate) fn flips(&self) -> (bool, bool) {
        (self.uv_span.x < 0.0, self.uv_span.y < 0.0)
    }

    pub(crate) fn point(&self, uv: Vec2) -> Vec3 {
        self.frame.point(uv)
    }

    pub(crate) fn material(&self) -> ColorMaterial {
        ColorMaterial {
            color: self.tint,
            texture: self.image.clone(),
            alpha_mode: AlphaMode2d::Blend,
            ..Default::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn mesh(&self, piece: &PiecePolygon) -> Mesh {
        self.mesh_at(&piece.boundary, self.point(piece.centroid))
    }

    pub(crate) fn clip_mesh(&self, frame: SourceFrame, piece: &PiecePolygon, pivot: Vec3) -> Option<Mesh> {
        let mut a: Vec<_> = piece.boundary.iter().map(|&uv| self.frame.coordinates(frame.point(uv))).collect();
        let mut b = Vec::with_capacity(a.len() + 4);
        clip_half_plane(&a, |p| p.x, &mut b);
        clip_half_plane(&b, |p| 1.0 - p.x, &mut a);
        clip_half_plane(&a, |p| p.y, &mut b);
        clip_half_plane(&b, |p| 1.0 - p.y, &mut a);
        if frame.winding().signum() != self.frame.winding().signum() {
            a.reverse();
        }
        let anchor = *a.first()?;
        let area: f32 = a[1..].windows(2).map(|edge| (edge[0] - anchor).perp_dot(edge[1] - anchor)).sum();
        (area > 1.0e-7).then(|| self.mesh_at(&a, pivot))
    }

    pub(crate) fn mesh_at(&self, boundary: &[Vec2], pivot: Vec3) -> Mesh {
        self.mesh_of(std::iter::once(boundary), pivot)
    }

    pub(crate) fn mesh_of<'a>(&self, polygons: impl IntoIterator<Item = &'a [Vec2]>, pivot: Vec3) -> Mesh {
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        let flip_winding = self.frame.winding() < 0.0;
        for boundary in polygons {
            if boundary.len() < 3 {
                continue;
            }
            let first = positions.len() as u32;
            positions.extend(boundary.iter().map(|&uv| (self.point(uv) - pivot).to_array()));
            uvs.extend(boundary.iter().map(|&uv| (self.uv_origin + uv * self.uv_span).to_array()));
            for i in first + 1..first + boundary.len() as u32 - 1 {
                let triangle = if flip_winding { [first, i + 1, i] } else { [first, i, i + 1] };
                indices.extend(triangle);
            }
        }
        let count = positions.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32(indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_physics_debris::partition::partition_rect;
    use bevy::mesh::VertexAttributeValues;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn a_fragment_samples_the_drawn_crop_from_the_original_page() {
        let mut images = Assets::<Image>::default();
        let image = images.add(Image::new_fill(
            Extent3d { width: 128, height: 96, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[255; 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
        let mut layouts = Assets::<TextureAtlasLayout>::default();
        let mut layout = TextureAtlasLayout::new_empty(UVec2::splat(64));
        let index = layout.add_texture(URect::from_corners(UVec2::new(20, 16), UVec2::new(44, 38)));
        let color = Color::srgba(0.4, 0.7, 0.9, 0.6);
        let sprite = Sprite {
            image: image.clone(),
            texture_atlas: Some(TextureAtlas { layout: layouts.add(layout), index }),
            rect: Some(Rect::from_corners(Vec2::new(3.0, 4.0), Vec2::new(18.0, 12.0))),
            custom_size: Some(Vec2::new(47.0, 21.0)),
            flip_x: true,
            flip_y: true,
            color,
            ..Default::default()
        };
        let transform = Transform::from_translation(Vec3::new(7.0, -23.0, 12.0))
            .with_scale(Vec3::new(-2.0, 1.5, 1.0))
            .with_rotation(Quat::from_rotation_z(0.7));
        let placed = GlobalTransform::from(transform);
        let anchor = Anchor(Vec2::new(0.125, -0.25));
        let patch = SourcePatch::from_sprite(&sprite, anchor, &placed, &layouts, &images).unwrap();
        assert_eq!(patch.material().texture.as_ref(), Some(&image));
        assert_eq!(patch.material().color, color);
        let piece = partition_rect(patch.frame.size(), 1, 17).remove(0);
        let mesh = patch.mesh(&piece);
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("the mesh has no texture coordinates");
        };
        let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("the mesh has no positions");
        };
        let expected_uvs = [
            Vec2::new(38.0, 28.0), Vec2::new(23.0, 28.0),
            Vec2::new(23.0, 20.0), Vec2::new(38.0, 20.0),
        ];
        for (uv, expected) in uvs.iter().zip(expected_uvs) {
            assert!(Vec2::from_array(*uv).abs_diff_eq(expected / Vec2::new(128.0, 96.0), 1e-6));
        }
        let (min, max) = anchored_quad_corners(sprite.custom_size.unwrap(), anchor.0);
        let logical_top_left = Vec3::new(min.x, max.y, 0.0);
        let world_top_left = Vec3::from_array(positions[0]) + patch.point(piece.centroid);
        assert!(world_top_left.abs_diff_eq(placed.transform_point(logical_top_left), 1e-5));
        assert_eq!(images.len(), 1);
    }
}
