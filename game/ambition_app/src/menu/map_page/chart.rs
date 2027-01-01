//! Small drawings of the rooms for the map page.
//!
//! A chart is the terrain of a room and nothing else: its ground, its ledges,
//! its water and the blocks of its large scenery, in the colour of its area.
//! It comes from the room that the game plays, so the map is always the map of
//! the room, and a gap in a wall of the room is a gap on the map.
//!
//! A chart is drawn when the map first shows its room.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use ambition_platformer2d::engine_core::BlockKind;
use ambition_platformer2d::world::rooms::{LiveRoomSpecs, RoomSpec};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

type Rgb = (u8, u8, u8);

/// The colour of a room that is in no area.
pub(crate) const NO_AREA: Rgb = (128, 150, 158);

/// World pixels in one pixel of a chart: one cell of the level grid.
const CELL: f32 = 16.0;
/// The most pixels of a chart on one side. A larger room has larger cells.
const LARGEST: f32 = 512.0;
/// Scenery that is smaller than this is furniture, and not part of the chart.
const LANDMARK: Vec2 = Vec2::new(96.0, 160.0);

/// The charts drawn so far, by room and colour.
#[derive(Resource, Default)]
pub(crate) struct MapCharts {
    drawn: BTreeMap<(String, Rgb), (Handle<Image>, Vec2)>,
    wanted: Mutex<BTreeSet<(String, Rgb)>>,
    /// The load path of each published picture, or `None` when this build does
    /// not have it. To ask costs a file lookup, so the answer is kept.
    pictures: Mutex<BTreeMap<String, Option<String>>>,
}

impl MapCharts {
    /// The path to load the published picture `path` from, on each platform.
    /// `None` when the picture is missing: the map then draws without it.
    pub(crate) fn picture(&self, path: &str, catalog: &Platformer2dAssetCatalog) -> Option<String> {
        let mut pictures = self.pictures.lock().unwrap();
        if let Some(found) = pictures.get(path) {
            return found.clone();
        }
        let found = catalog.try_image_path_for_load(path);
        if found.is_none() {
            bevy::log::warn!("the map has no picture `{path}`: run `./scripts/regen/sprites.sh --target map_dimensions`");
        }
        pictures.insert(path.to_owned(), found.clone());
        found
    }

    /// The chart of `room`, or a request for it.
    pub(crate) fn of(&self, room: &str, tint: Rgb) -> Option<(Handle<Image>, Vec2)> {
        let key = (room.to_owned(), tint);
        let found = self.drawn.get(&key).cloned();
        if found.is_none() {
            self.wanted.lock().unwrap().insert(key);
        }
        found
    }
}

/// Draw the charts that a map asked for.
pub(crate) fn draw_wanted_charts(
    mut charts: ResMut<MapCharts>,
    images: Option<ResMut<Assets<Image>>>,
    rooms: Option<LiveRoomSpecs>,
    catalog: Option<Res<Platformer2dAssetCatalog>>,
) {
    if catalog.is_some_and(|catalog| catalog.is_changed()) {
        charts.pictures.lock().unwrap().clear();
    }
    let (Some(mut images), Some(rooms)) = (images, rooms) else { return };
    if rooms.set_is_changed() && !charts.drawn.is_empty() {
        charts.drawn.clear();
    }
    if charts.wanted.lock().unwrap().is_empty() {
        return;
    }
    let wanted = std::mem::take(&mut *charts.wanted.lock().unwrap());
    for (room, tint) in wanted {
        let set = rooms.rooms();
        let Some(spec) = set.room_index_by_id(&room).and_then(|index| set.spec_at(index)) else { continue };
        let canvas = chart(spec, tint);
        let size = Vec2::new(spec.world.size.x, spec.world.size.y) / canvas.cell;
        charts.drawn.insert((room, tint), (images.add(canvas.image()), size));
    }
}

/// The colour of an area that states none: a quiet colour made from its name.
pub(crate) fn colour_of_name(name: &str) -> Rgb {
    let hash = name.bytes().fold(2_166_136_261u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619));
    let colour = Color::hsl((hash % 360) as f32, 0.38, 0.56).to_srgba();
    let byte = |part: f32| (part * 255.0).round() as u8;
    (byte(colour.red), byte(colour.green), byte(colour.blue))
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    (part(a.0, b.0), part(a.1, b.1), part(a.2, b.2))
}

struct Canvas {
    width: usize,
    height: usize,
    cell: f32,
    pixels: Vec<Rgb>,
}

impl Canvas {
    /// The pixels that a world rectangle covers: at least one each way.
    fn span(&self, min: f32, max: f32, limit: usize) -> std::ops::Range<usize> {
        let first = (min / self.cell).round().max(0.0) as usize;
        let last = (max / self.cell).round().max(0.0) as usize;
        first.min(limit)..last.max(first + 1).min(limit)
    }

    fn fill(&mut self, min: Vec2, max: Vec2, colour: Rgb) {
        let columns = self.span(min.x, max.x, self.width);
        for y in self.span(min.y, max.y, self.height) {
            self.pixels[y * self.width..][columns.clone()].fill(colour);
        }
    }

    /// The outline of a thing that stands in the room: a block with a roof.
    fn landmark(&mut self, min: Vec2, max: Vec2, colour: Rgb, lamp: Rgb) {
        let roof = ((max.x - min.x) * 0.3).min((max.y - min.y) * 0.3);
        for y in self.span(min.y, max.y, self.height) {
            let down = ((y as f32 + 0.5) * self.cell - min.y) / roof;
            let inset = (1.0 - down).clamp(0.0, 1.0) * (max.x - min.x) * 0.5;
            let columns = self.span(min.x + inset, max.x - inset, self.width);
            self.pixels[y * self.width..][columns].fill(colour);
        }
        // Lit windows, when it is large enough to be a house.
        let (columns, rows) = (self.span(min.x, max.x, self.width), self.span(min.y + roof, max.y, self.height));
        if columns.len() >= 9 && rows.len() >= 7 {
            for y in rows.clone().skip(2).step_by(4).filter(|y| y + 3 < rows.end) {
                for x in columns.clone().skip(2).step_by(3).filter(|x| x + 2 < columns.end && (x * 7 + y * 3) % 5 != 0) {
                    self.pixels[y * self.width + x] = lamp;
                }
            }
        }
    }

    /// Give the ground its depth: it goes dark away from the air, with a layer
    /// of stone here and there. The result is where the ground is.
    fn earth(&mut self, ground: Rgb, night: Rgb) -> Vec<bool> {
        let earth: Vec<bool> = self.pixels.iter().map(|pixel| *pixel == ground).collect();
        let (wide, count) = (self.width, self.pixels.len());
        let mut deep: Vec<usize> = earth.iter().map(|&earth| if earth { 99 } else { 0 }).collect();
        for index in 0..count {
            let up = if index >= wide { deep[index - wide] } else { 99 };
            let left = if index % wide > 0 { deep[index - 1] } else { 99 };
            deep[index] = deep[index].min(up.min(left) + 1);
        }
        for index in (0..count).rev() {
            let down = if index + wide < count { deep[index + wide] } else { 99 };
            let right = if index % wide + 1 < wide { deep[index + 1] } else { 99 };
            deep[index] = deep[index].min(down.min(right) + 1);
        }
        for index in (0..count).filter(|&index| earth[index]) {
            let (x, y) = (index % wide, index / wide);
            let layer = (y * 2 + (x / 7 + y * 5) % 3) % 11 == 0;
            let dark = 0.07 * deep[index].min(8) as f32 + if layer { 0.10 } else { 0.0 };
            self.pixels[index] = mix(ground, night, dark);
        }
        earth
    }

    fn image(self) -> Image {
        let data = self.pixels.iter().flat_map(|&(r, g, b)| [r, g, b, 255]).collect();
        let mut image = Image::new(
            Extent3d { width: self.width as u32, height: self.height as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        );
        // Cells stay square when the map is near, and smooth when it is far.
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Nearest,
            min_filter: ImageFilterMode::Linear,
            ..ImageSamplerDescriptor::linear()
        });
        image
    }
}

fn chart(room: &RoomSpec, tint: Rgb) -> Canvas {
    let night = (12, 24, 30);
    let (sky, far, ground) = (mix(night, tint, 0.24), mix(night, tint, 0.40), mix(night, tint, 0.68));
    let edge = mix(tint, (255, 250, 235), 0.45);
    let (water, harm) = (mix(tint, (40, 130, 190), 0.75), mix(tint, (222, 84, 60), 0.75));

    let size = Vec2::new(room.world.size.x, room.world.size.y).max(Vec2::splat(CELL));
    let cell = CELL.max(size.max_element() / LARGEST);
    let (width, height) = ((size.x / cell).ceil() as usize, (size.y / cell).ceil() as usize);
    let mut canvas = Canvas { width, height, cell, pixels: vec![sky; width * height] };

    // The sky is pale low down, and hills are far behind a wide room.
    let lamp = mix(far, (255, 214, 130), 0.62);
    let low = mix(night, tint, 0.34);
    let phase = room.id.bytes().map(f32::from).sum::<f32>();
    for y in 0..height {
        let down = y as f32 / height as f32;
        for x in 0..width {
            let along = x as f32 + phase;
            let hill = 0.66 + 0.07 * (along * 0.055).sin() + 0.045 * (along * 0.13 + 1.0).sin();
            let back = width > 60 && down > hill;
            canvas.pixels[y * width + x] = if back { mix(night, tint, 0.29) } else { mix(sky, low, down * down) };
        }
    }
    for prop in &room.props {
        let (at, half) = (Vec2::new(prop.pos.x, prop.pos.y), Vec2::new(prop.size.x, prop.size.y) * 0.5);
        // A wall behind the whole room is a backdrop, and not a landmark.
        let whole = prop.size.x > size.x * 0.45 || prop.size.y > size.y * 0.85;
        if half.cmpge(LANDMARK * 0.5).all() && !whole {
            canvas.landmark(at - half, at + half, far, lamp);
        }
    }
    let corners = |aabb: &ambition_platformer2d::engine_core::Aabb| {
        (Vec2::new(aabb.min.x, aabb.min.y), Vec2::new(aabb.max.x, aabb.max.y))
    };
    for region in &room.world.water_regions {
        let (min, max) = corners(&region.aabb);
        canvas.fill(min, max, water);
        canvas.fill(min, Vec2::new(max.x, min.y + 1.0), mix(water, (235, 250, 255), 0.45));
    }
    for region in &room.world.climbable_regions {
        let (min, max) = corners(&region.aabb);
        let middle = (min.x + max.x) * 0.5;
        canvas.fill(Vec2::new(middle - 1.0, min.y), Vec2::new(middle + 1.0, max.y), mix(ground, edge, 0.5));
    }
    for block in room.world.blocks.iter() {
        let (min, max) = corners(&block.aabb);
        match block.kind {
            BlockKind::OneWay | BlockKind::BonkOnly => {
                canvas.fill(min, Vec2::new(max.x, min.y + 1.0), mix(ground, edge, 0.6));
            }
            BlockKind::Hazard => canvas.fill(min, max, harm),
            BlockKind::PogoOrb | BlockKind::Rebound { .. } => {}
            _ => canvas.fill(min, max, ground),
        }
    }
    let earth = canvas.earth(ground, night);
    // The line that one walks on.
    for index in width..canvas.pixels.len() {
        let above = canvas.pixels[index - width];
        if earth[index] && !earth[index - width] && above != edge {
            canvas.pixels[index] = edge;
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::engine_core as ae;

    #[test]
    fn a_chart_shows_the_ground_and_leaves_an_exit_open() {
        let wall = |name: &str, min: (f32, f32), size: (f32, f32)| {
            ae::Block::solid(name, ae::Vec2::new(min.0, min.1), ae::Vec2::new(size.0, size.1))
        };
        let world = ae::World::new(
            "room",
            ae::Vec2::new(320.0, 160.0),
            ae::Vec2::new(64.0, 64.0),
            vec![wall("floor", (0.0, 128.0), (320.0, 32.0)), wall("west", (0.0, 0.0), (16.0, 128.0))],
        );
        let canvas = chart(&RoomSpec::new("room", world), (200, 100, 50));
        assert_eq!((canvas.width, canvas.height), (20, 10));
        let at = |x: usize, y: usize| canvas.pixels[y * 20 + x];
        assert_ne!(at(0, 4), at(5, 4), "the west wall");
        assert_eq!(at(19, 4), at(5, 4), "the east side is open");
        assert_ne!(at(5, 8), at(5, 9), "the ground has an edge");
    }
}
