//! A wide picture follows the surface of the planet. Each tile keeps its own UV range.

use super::*;
use bevy::mesh::VertexAttributeValues;
use bevy::sprite::TextureSlice;
use std::collections::HashMap;

#[derive(Component)]
pub(super) struct Strip {
    flat: Vec<Vec2>,
    curvature: Option<f32>,
}

#[derive(Default)]
pub(super) struct Inks(HashMap<(AssetId<Image>, [u32; 4]), AssetId<ColorMaterial>>);

impl Inks {
    pub(super) fn material(
        &mut self,
        sprite: &Sprite,
        materials: &mut Assets<ColorMaterial>,
    ) -> Handle<ColorMaterial> {
        let key = (
            sprite.image.id(),
            sprite.color.to_linear().to_f32_array().map(f32::to_bits),
        );
        if let Some(handle) = self
            .0
            .get(&key)
            .and_then(|id| materials.get_strong_handle(*id))
        {
            return handle;
        }
        let handle = materials.add(ColorMaterial {
            texture: Some(sprite.image.clone()),
            color: sprite.color,
            ..clear_material()
        });
        self.0.insert(key, handle.id());
        handle
    }
}

impl Strip {
    pub(super) fn invalidate(&mut self) {
        self.curvature = None;
    }

    pub(super) fn new(
        frame: &PreparedSpriteFrame,
        transform: &Transform,
        radius: f32,
        layouts: &Assets<TextureAtlasLayout>,
        images: &Assets<Image>,
    ) -> Option<(Self, Mesh)> {
        let sprite = &frame.raster;
        let page = images.get(&sprite.image)?.size().as_vec2();
        let region = ambition_sprite_fx::sprite_texture_region(sprite, Some(layouts), Some(page))?;
        let size = sprite.custom_size.unwrap_or(region.rect.size());
        let scale = transform.scale.truncate();
        if size.x * scale.x.abs() <= 0.03 * radius {
            return None;
        }
        let whole = TextureSlice {
            texture_rect: region.rect,
            draw_size: size,
            offset: Vec2::ZERO,
        };
        let slices = match &sprite.image_mode {
            SpriteImageMode::Tiled {
                tile_x,
                tile_y,
                stretch_value,
            } => whole.tiled(*stretch_value, (*tile_x, *tile_y)),
            SpriteImageMode::Sliced(slicer) => slicer.compute_slices(region.rect, Some(size)),
            _ => vec![whole],
        };
        let mut flat = Vec::new();
        let mut uv = Vec::new();
        let mut indices = Vec::new();
        let flip = Vec2::new(
            if sprite.flip_x { -1.0 } else { 1.0 },
            if sprite.flip_y { -1.0 } else { 1.0 },
        );
        for tile in slices {
            if tile.draw_size.min_element() <= 0.0 {
                continue;
            }
            let n = ((tile.draw_size.x * scale.x.abs() / 40.0).ceil() as u32).clamp(1, 32);
            let start = flat.len() as u32;
            for row in [0.0, 1.0] {
                for col in 0..=n {
                    let unit = Vec2::new(col as f32 / n as f32, row);
                    let texel = tile.texture_rect.min
                        + ((unit - 0.5) * flip + 0.5) * tile.texture_rect.size();
                    uv.push((texel / page).to_array());
                    let offset = tile.offset * flip - frame.anchor.0 * size;
                    let point = offset + (unit - 0.5) * Vec2::new(1.0, -1.0) * tile.draw_size;
                    flat.push((transform.rotation * (point * scale).extend(0.0)).truncate());
                }
            }
            for a in start..start + n {
                let b = a + n + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        if flat.is_empty() {
            return None;
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; flat.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices));
        Some((
            Self {
                flat,
                curvature: None,
            },
            mesh,
        ))
    }

    pub(super) fn bend(
        &mut self,
        curvature: f32,
        up: f32,
        mesh: &Handle<Mesh>,
        meshes: &mut Assets<Mesh>,
    ) {
        if self
            .curvature
            .is_some_and(|old| (old - curvature).abs() <= old * 0.01)
        {
            return;
        }
        let Some(mut mesh) = meshes.get_mut(mesh) else {
            return;
        };
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            return;
        };
        // The transform supplies the centre and its tilt. Only a change of radius changes the local curve.
        let bend = Bend {
            anchor: 0.0,
            curvature,
        };
        for (vertex, point) in vertices.iter_mut().zip(&self.flat) {
            let [x, y] = bend.place(point.x, up + point.y);
            *vertex = [x, y - up, 0.0];
        }
        self.curvature = Some(curvature);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bottom_of_a_ridge_follows_the_ground_as_the_view_turns() {
        let planet = &PLANETS[0];
        let mut images = Assets::<Image>::default();
        let frame = PreparedSpriteFrame {
            raster: Sprite {
                image: images.add(Image::default()),
                custom_size: Some(Vec2::new(512.0, 80.0)),
                ..default()
            },
            anchor: default(),
        };
        let (mut strip, mesh) = Strip::new(
            &frame,
            &Transform::IDENTITY,
            planet.radius(),
            &Assets::default(),
            &images,
        )
        .unwrap();
        let mut meshes = Assets::default();
        let handle = meshes.add(mesh);
        let centre = planet.home_x() + 900.0;
        for curvature in [0.0, planet.radius().recip()] {
            let view = Bend {
                anchor: planet.home_x(),
                curvature,
            };
            strip.bend(curvature, 40.0, &handle, &mut meshes);
            let Some(VertexAttributeValues::Float32x3(points)) = meshes
                .get(&handle)
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let origin = Vec2::from(view.place(centre, 40.0));
            let turn = Mat2::from_angle(-view.tilt(centre));
            for (point, flat) in points.iter().zip(&strip.flat) {
                let local = Vec3::from(*point).truncate();
                if curvature == 0.0 {
                    assert_eq!(local, *flat);
                } else if flat.y < 0.0 {
                    let radius = planet.radius();
                    assert!(((local + Vec2::Y * (radius + 40.0)).length() - radius).abs() < 0.5);
                }
                let expected = Vec2::from(view.place(centre + flat.x, 40.0 + flat.y));
                assert!((origin + turn * local).distance(expected) < 0.1);
            }
        }
    }
}
