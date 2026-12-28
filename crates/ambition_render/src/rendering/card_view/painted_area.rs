//! The parts of a backdrop picture that have paint, the meshes that draw
//! them, and the pictures of the terrain that are solid.
//!
//! A backdrop layer covers the screen, but much of it is clear: hills leave
//! the sky open, and a foreground is a few leaves. A clear pixel costs the
//! GPU nearly as much as a painted one, so the meshes here leave the clear
//! cells out. Other parts are solid: a card draws them in the opaque pass, and
//! the GPU does not shade what stands behind them.

use std::collections::{HashMap, HashSet};

use ambition_sprite_sheet::game_assets::GameAssets;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use super::{mesh_for_quads, TextureQuad};

/// Cells along each side of a picture.
const CELLS: u32 = 48;
const ALL_CELLS: usize = (CELLS * CELLS) as usize;

/// Clear texels kept around the paint, so that a filtered or minified sample
/// at the edge of the mesh fades out as it does in the whole picture.
const MARGIN_TEXELS: u32 = 8;

/// A part of a picture that one mesh draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Each cell with paint.
    Painted,
    /// The cells in which each texel is solid.
    Solid,
    /// The painted cells for a card in front of its solid part. The two
    /// overlap by one cell, so no seam opens between them.
    Edge,
}

/// What the pictures of the room paint.
#[derive(Resource, Default)]
pub(super) struct PaintedAreas {
    /// The painted cells of each backdrop picture, and their meshes.
    backdrops: HashMap<AssetId<Image>, PaintedArea>,
    /// The pictures of a room dressing with only solid texels.
    solid_dressing: HashSet<AssetId<Image>>,
}

struct PaintedArea {
    cells: Cells,
    /// By part and horizontal flip.
    meshes: [Option<Handle<Mesh>>; 6],
}

impl PaintedAreas {
    fn forget(&mut self, image: AssetId<Image>) {
        self.backdrops.remove(&image);
        self.solid_dressing.remove(&image);
    }

    /// Whether `image` has no paint at all.
    pub(super) fn is_blank(&self, image: &Handle<Image>) -> bool {
        self.backdrops.get(&image.id()).is_some_and(|area| area.cells.painted.is_empty())
    }

    /// Whether `image` is a part of a room dressing with only solid texels.
    pub(super) fn is_solid_dressing(&self, image: &Handle<Image>) -> bool {
        self.solid_dressing.contains(&image.id())
    }

    pub(super) fn has_solid(&self, image: &Handle<Image>) -> bool {
        self.backdrops.get(&image.id()).is_some_and(|area| !area.cells.solid.is_empty())
    }

    /// Whether each texel of `image` is solid.
    pub(super) fn is_solid(&self, image: &Handle<Image>) -> bool {
        self.backdrops.get(&image.id()).is_some_and(|area| area.cells.solid.len() == ALL_CELLS)
    }

    /// The unit card of one part of `image`. `None` if that is the whole card.
    pub(super) fn mesh(&mut self, image: &Handle<Image>, part: Part, flip_x: bool, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>> {
        let area = self.backdrops.get_mut(&image.id())?;
        let edge;
        let cells = match part {
            Part::Painted => &area.cells.painted,
            Part::Solid => &area.cells.solid,
            Part::Edge => {
                edge = area.cells.edge();
                &edge
            }
        };
        if cells.len() == ALL_CELLS {
            return None;
        }
        let mesh = &mut area.meshes[part as usize * 2 + usize::from(flip_x)];
        Some(mesh.get_or_insert_with(|| meshes.add(mesh_of(cells, flip_x))).clone())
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

/// The cells of one picture, by rows.
#[derive(Debug, Default, PartialEq)]
struct Cells {
    /// With paint in them or near them.
    painted: Vec<UVec2>,
    /// With only solid texels in them and near them.
    solid: Vec<UVec2>,
}

impl Cells {
    /// Measure an RGBA picture of `size`.
    fn of(size: UVec2, rgba: &[u8]) -> Self {
        let row = size.x as usize * 4;
        let mut cells = Self::default();
        for cell in (0..CELLS).flat_map(|y| (0..CELLS).map(move |x| UVec2::new(x, y))) {
            let min = (cell * size / CELLS).saturating_sub(UVec2::splat(MARGIN_TEXELS));
            let max = ((cell + UVec2::ONE) * size / CELLS + UVec2::splat(MARGIN_TEXELS)).min(size);
            let (mut paint, mut solid) = (false, true);
            for y in min.y as usize..max.y as usize {
                let texels = &rgba[y * row + min.x as usize * 4..y * row + max.x as usize * 4];
                for texel in texels.chunks_exact(4) {
                    paint |= texel[3] > 0;
                    solid &= texel[3] == u8::MAX;
                }
                if paint && !solid {
                    break;
                }
            }
            if paint {
                cells.painted.push(cell);
                if solid {
                    cells.solid.push(cell);
                }
            }
        }
        cells
    }

    /// The painted cells that are not surrounded by solid ones.
    fn edge(&self) -> Vec<UVec2> {
        let solid: HashSet<UVec2> = self.solid.iter().copied().collect();
        let inside = |cell: UVec2| {
            (-1..=1).all(|y| (-1..=1).all(|x| {
                let near = cell.as_ivec2() + IVec2::new(x, y);
                near.min_element() >= 0 && solid.contains(&near.as_uvec2())
            }))
        };
        self.painted.iter().copied().filter(|cell| !inside(*cell)).collect()
    }
}

/// Read each picture of a backdrop or a room dressing in the frame that it
/// arrives. The renderer takes the pixels at the end of that frame, and no
/// copy stays.
pub(super) fn measure_pictures(
    mut events: MessageReader<AssetEvent<Image>>,
    images: Res<Assets<Image>>,
    assets: Option<Res<GameAssets>>,
    mut areas: ResMut<PaintedAreas>,
) {
    for event in events.read() {
        match *event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                let Some(assets) = assets.as_ref() else { continue };
                let backdrop = assets.parallax_layers.holds(id);
                if !backdrop && !assets.room_dressing.holds(id) {
                    continue;
                }
                let Some(image) = images.get(id) else { continue };
                let Some(rgba) = image.data.as_ref() else { continue };
                areas.forget(id);
                if matches!(image.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) {
                    if backdrop {
                        let cells = Cells::of(image.size(), rgba);
                        areas.backdrops.insert(id, PaintedArea { cells, meshes: default() });
                    } else if rgba.chunks_exact(4).all(|texel| texel[3] == u8::MAX) {
                        areas.solid_dressing.insert(id);
                    }
                }
            }
            AssetEvent::Removed { id } => areas.forget(id),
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
        assert!(Cells::of(size, &rgba).painted.is_empty());

        // One texel in the middle of cell (3, 5): the margin does not reach
        // the next cell.
        let texel = |cell: UVec2, at: u32| (((cell.y * 32 + at) * size.x + cell.x * 32 + at) * 4 + 3) as usize;
        rgba[texel(UVec2::new(3, 5), 16)] = 1;
        assert_eq!(Cells::of(size, &rgba).painted, [UVec2::new(3, 5)]);

        // One in a corner also keeps the three cells that filter it.
        rgba.fill(0);
        rgba[texel(UVec2::new(3, 5), 0)] = 255;
        assert_eq!(Cells::of(size, &rgba).painted, [UVec2::new(2, 4), UVec2::new(3, 4), UVec2::new(2, 5), UVec2::new(3, 5)]);
    }

    /// A solid block of 5 by 5 cells in a clear picture.
    #[test]
    fn the_edge_overlaps_the_solid_part_by_one_cell() {
        let size = UVec2::splat(CELLS * 32);
        let mut rgba = vec![0_u8; (size.x * size.y * 4) as usize];
        for y in 10 * 32 - MARGIN_TEXELS..15 * 32 + MARGIN_TEXELS {
            for x in 10 * 32 - MARGIN_TEXELS..15 * 32 + MARGIN_TEXELS {
                rgba[((y * size.x + x) * 4 + 3) as usize] = 255;
            }
        }
        let cells = Cells::of(size, &rgba);
        assert_eq!(cells.solid.len(), 25);
        let edge = cells.edge();
        assert_eq!(edge.iter().filter(|cell| cells.solid.contains(cell)).count(), 16, "the ring of the block");
        assert!(cells.painted.iter().all(|cell| edge.contains(cell) || cells.solid.contains(cell)));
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
