//! Regression checks for the displayed source of a fragment.

#[cfg(test)]
mod tests {
    use ambition_sprite_fx::{anchored_quad_corners, source_frame::SourcePatch};
    use bevy::asset::RenderAssetUsages;
    use bevy::prelude::*;
    use bevy::sprite::Anchor;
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
        let mesh = patch.mesh_at(&piece.boundary, patch.point(piece.centroid));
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
