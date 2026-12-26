//! The part of a backdrop picture that has paint, and the mesh that draws it.
//!
//! A backdrop layer covers the screen, but most of it is clear: hills leave
//! the sky open, and a foreground is a few leaves. A clear pixel costs the
//! GPU nearly as much as a painted one. The mesh here leaves the clear cells
//! out.

use std::collections::HashMap;

use ambition_sprite_sheet::game_assets::GameAssets;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use super::{mesh_for_quads, TextureQuad};

/// Cells along each side of a picture.
const CELLS: u32 = 48;

/// Clear texels kept around the paint, so that a filtered or minified sample
/// at the edge of the mesh fades out as it does in the whole picture.
const MARGIN_TEXELS: u32 = 8;

/// The painted cells of each backdrop picture, and their mesh for each
/// horizontal flip.
#[derive(Resource, Default)]
pub(super) struct PaintedAreas(HashMap<AssetId<Image>, PaintedArea>);

struct PaintedArea {
    cells: Vec<UVec2>,
    meshes: [Option<Handle<Mesh>>; 2],
}

impl PaintedAreas {
    /// Whether `image` has no paint at all.
    pub(super) fn is_blank(&self, image: &Handle<Image>) -> bool {
        self.0.get(&image.id()).is_some_and(|area| area.cells.is_empty())
    }

    /// The unit card of `image` without its clear cells. `None` for a picture
    /// that has no known clear cell: draw the whole card.
    pub(super) fn mesh(&mut self, image: &Handle<Image>, flip_x: bool, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>> {
        let area = self.0.get_mut(&image.id())?;
        let cells = &area.cells;
        Some(area.meshes[usize::from(flip_x)].get_or_insert_with(|| meshes.add(mesh_of(cells, flip_x))).clone())
    }
}

/// Each cell keeps its own corners on the common grid: two cells that touch
/// share an edge from end to end, and no view opens a seam between them.
fn mesh_of(cells: &[UVec2], flip_x: bool) -> Mesh {
    let grid = CELLS as f32;
    mesh_for_quads(cells.iter().map(|cell| {
        let min = cell.as_vec2() / grid;
        let max = (*cell + UVec2::ONE).as_vec2() / grid;
        let (left, right) = if flip_x { (0.5 - max.x, 0.5 - min.x) } else { (min.x - 0.5, max.x - 0.5) };
        let place = Rect::from_corners(Vec2::new(left, 0.5 - max.y), Vec2::new(right, 0.5 - min.y));
        let quad = TextureQuad {
            rect: Rect::from_corners(min, max), page: Vec2::ONE, size: place.size(),
            anchor: Vec2::ZERO, flip: [flip_x, false],
        };
        (quad, place.center())
    }))
}

/// The cells of an RGBA picture of `size` with paint in them or near them.
fn painted_cells(size: UVec2, rgba: &[u8]) -> Vec<UVec2> {
    let row = size.x as usize * 4;
    let painted = |cell: UVec2| {
        let min = (cell * size / CELLS).saturating_sub(UVec2::splat(MARGIN_TEXELS));
        let max = ((cell + UVec2::ONE) * size / CELLS + UVec2::splat(MARGIN_TEXELS)).min(size);
        (min.y as usize..max.y as usize).any(|y| {
            let texels = &rgba[y * row + min.x as usize * 4..y * row + max.x as usize * 4];
            texels.chunks_exact(4).any(|texel| texel[3] > 0)
        })
    };
    (0..CELLS)
        .flat_map(|y| (0..CELLS).map(move |x| UVec2::new(x, y)))
        .filter(|cell| painted(*cell))
        .collect()
}

/// Read each backdrop picture in the frame that it arrives. The renderer
/// takes the pixels at the end of that frame, and no copy stays.
pub(super) fn measure_backdrops(
    mut events: MessageReader<AssetEvent<Image>>,
    images: Res<Assets<Image>>,
    assets: Option<Res<GameAssets>>,
    mut areas: ResMut<PaintedAreas>,
) {
    for event in events.read() {
        match *event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                if !assets.as_ref().is_some_and(|assets| assets.parallax_layers.holds(id)) {
                    continue;
                }
                let Some(image) = images.get(id) else { continue };
                let Some(rgba) = image.data.as_ref() else { continue };
                areas.0.remove(&id);
                if matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) {
                    let cells = painted_cells(image.size(), rgba);
                    if cells.len() < (CELLS * CELLS) as usize {
                        areas.0.insert(id, PaintedArea { cells, meshes: [None, None] });
                    }
                }
            }
            AssetEvent::Removed { id } => {
                areas.0.remove(&id);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cells_near_paint_are_drawn() {
        let size = UVec2::splat(CELLS * 32);
        let mut rgba = vec![0_u8; (size.x * size.y * 4) as usize];
        assert!(painted_cells(size, &rgba).is_empty());

        // One texel in the middle of cell (3, 5): the margin does not reach
        // the next cell.
        let texel = |cell: UVec2, at: u32| (((cell.y * 32 + at) * size.x + cell.x * 32 + at) * 4 + 3) as usize;
        rgba[texel(UVec2::new(3, 5), 16)] = 1;
        assert_eq!(painted_cells(size, &rgba), [UVec2::new(3, 5)]);

        // One in a corner also keeps the three cells that filter it.
        rgba.fill(0);
        rgba[texel(UVec2::new(3, 5), 0)] = 255;
        assert_eq!(painted_cells(size, &rgba), [UVec2::new(2, 4), UVec2::new(3, 4), UVec2::new(2, 5), UVec2::new(3, 5)]);
    }

    /// Each vertex samples the texel that the whole card has at that place.
    #[test]
    fn a_trimmed_card_keeps_the_picture_in_its_place() {
        for flip_x in [false, true] {
            let mesh = mesh_of(&[UVec2::new(0, 0), UVec2::new(7, 20)], flip_x);
            let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
            for ([x, y, _], [u, v]) in positions.iter().zip(uvs) {
                let across = if flip_x { 0.5 - x } else { x + 0.5 };
                assert!((across - u).abs() < 1.0e-5 && (0.5 - y - v).abs() < 1.0e-5, "({x}, {y}) samples ({u}, {v})");
            }
        }
    }
}
