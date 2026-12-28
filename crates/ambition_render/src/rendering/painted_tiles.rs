//! Draw the tiles that a map paints in a room ([`RoomPaint`]): on its ground,
//! on a wall behind doors and ladders, and in front of bodies.
//!
//! Each picture is copied into an atlas where a border of one pixel repeats
//! the edge of each tile. So no filter and no sample outside a tile shows the
//! next tile of the picture, at any zoom, and no shader is necessary. A layer
//! is drawn as a mesh for each square of the room ([`SKIN_CHUNK`]).
//!
//! The default look of a block, a slope or a ladder is always there first. The
//! paint takes it over ([`PaintFootprint`]) when it is on the screen and covers
//! all of it. So with a picture that does not load, the room keeps the look
//! that it has with no paint, and the log names the file. Only ground paint
//! takes anything over.
//!
//! A layer with a parallax factor is one mesh, and each view that frames the
//! room places its own ([`PaintedParallax`]).

use bevy::asset::{AssetId, LoadState, RenderAssetUsages};
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite_render::AlphaMode2d;

use ambition_platformer2d_core::config::{WORLD_Z_BLOCK, WORLD_Z_PLAYER};
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sim_view::PresentedForView;
use ambition_platformer2d_world::rooms::{PaintParallax, PaintPlace, PaintedGround, PaintedLayer, PaintedTile, RoomPaint, TileSheet};

use super::per_view::{FollowEachViewAppExt, FollowsEachView, ViewCopySet, ViewSights};
use super::planar_mesh::PreparedPlanarMesh;
use super::primitives::EntityArt;
use super::terrain_skin::{TerrainSurface, TerrainSurfaceKind, SKIN_CHUNK};
use super::world::RemovedBlockVisual;

/// The pixels round each tile of an atlas that repeat its edge.
const BORDER: u32 = 1;
/// The largest side of a tileset picture, in pixels.
const PICTURE_AT_MOST: u32 = 4096;
/// How long the atlas of a picture that no room shows is kept.
const KEEP_UNUSED_S: f32 = 60.0;
/// A sloped ground is painted when the cells this far below its line are.
const BELOW_LINE: f32 = 4.0;
/// How far apart the line of a sloped ground is looked at.
const LINE_STEP: f32 = 8.0;

/// Painted ground is over the default look of ground that it does not take (a
/// block, the skin of a theme, the turf of a slope at 2.0) and under the
/// scenery, doors and ladders.
const GROUND_Z: f32 = WORLD_Z_BLOCK + 2.5;

/// A wall is behind the earth of a line (-0.5) and the posts of a structure
/// (-0.25), and in front of water, motes and the backdrop.
const BACK_Z: f32 = WORLD_Z_BLOCK - 0.9;
/// A far layer is in front of the panels of the room's backdrop (-18 to -15).
const FAR_Z: f32 = WORLD_Z_BLOCK - 14.0;
/// Over bodies and under effects.
const FRONT_Z: f32 = WORLD_Z_PLAYER + 6.0;

/// The z of layer `index` of the layers of its place, counted from the bottom.
fn layer_z(place: PaintPlace, far: bool, index: usize) -> f32 {
    let bottom = match place {
        PaintPlace::Back if far => FAR_Z,
        PaintPlace::Back => BACK_Z,
        PaintPlace::Ground => GROUND_Z,
        PaintPlace::Front => FRONT_Z,
    };
    bottom + 0.0005 * index as f32
}

/// The paint of a room: the root of its meshes. It leaves with the room.
#[derive(Component, Debug)]
pub struct RoomPaintVisual {
    paint: RoomPaint,
    world_size: Vec2,
    /// `None` while it waits for a picture.
    laid: Option<LaidPaint>,
}

/// What the meshes of a room show.
#[derive(Clone, Debug)]
struct LaidPaint {
    /// The state of its pictures.
    state: u64,
    takes: PaintedGround,
    /// The cells that its ground covers.
    cells: PaintedCells,
}

impl RoomPaintVisual {
    /// The root for `paint`, or `None` when it changes nothing in the room.
    pub fn new(paint: &RoomPaint, world_size: Vec2) -> Option<Self> {
        let paints = paint.ground == PaintedGround::Only || !paint.layers.is_empty();
        paints.then(|| Self { paint: paint.clone(), world_size, laid: None })
    }

    /// Whether it draws all that it can.
    pub fn is_laid(&self) -> bool {
        self.laid.is_some()
    }

    /// The first picture it shows, for a report.
    pub fn picture(&self) -> &str {
        self.paint.layers.first().map_or("no picture", |layer| layer.sheet.image.as_str())
    }

    fn ground(&self) -> impl Iterator<Item = &PaintedLayer> {
        self.paint.layers.iter().filter(|layer| layer.place == PaintPlace::Ground)
    }
}

/// A mesh of painted tiles: a child of its [`RoomPaintVisual`], or a view's
/// copy of one.
#[derive(Component, Clone, Copy, Debug)]
pub struct PaintedMesh;

/// A painted layer that moves with the camera of the view it is drawn for.
#[derive(Component, Clone, Copy, Debug)]
pub struct PaintedParallax {
    parallax: PaintParallax,
    room: Vec2,
    z: f32,
}

impl PaintedParallax {
    /// The place of the layer for a camera at `camera`, both from the middle
    /// of the room, y up. The rule is LDtk's (`Camera.getParallaxOffsetX`,
    /// `LayerDef.getScale`): in a room of one level the game shows what the
    /// editor shows.
    fn at(&self, camera: Vec2) -> Transform {
        let factor = Vec2::new(self.parallax.factor.x, self.parallax.factor.y);
        let mut offset = camera * factor;
        let mut scale = 1.0;
        if self.parallax.scales {
            if factor.x != 0.0 {
                scale = (1.0 - factor.x).max(0.01);
            }
            // LDtk scales from the upper left corner of the level, and by the
            // factor for x only.
            offset += self.room * 0.5 * Vec2::new(scale + factor.x - 1.0, 1.0 - scale - factor.y);
        }
        Transform::from_translation(offset.extend(self.z)).with_scale(Vec3::new(scale, scale, 1.0))
    }
}

impl FollowsEachView for PaintedParallax {
    type Sources = ();

    fn copies(builder: &mut bevy::ecs::entity::EntityClonerBuilder<'_, bevy::ecs::entity::OptIn>) {
        builder.allow::<(PreparedPlanarMesh<ColorMaterial>, PaintedMesh)>();
    }
}

/// Place each parallax layer against the camera of its view. One that no view
/// frames is hidden.
pub fn place_painted_parallax(
    sights: Res<ViewSights>,
    mut layers: Query<(
        &PaintedParallax, &mut Transform, &mut Visibility, Option<&PresentedForView>, Option<&InRoomInstance>,
    )>,
) {
    for (layer, mut transform, mut visibility, key, stamp) in &mut layers {
        let sight = sights.sight_for(key, stamp);
        visibility.set_if_neq(if sight.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(sight) = sight {
            transform.set_if_neq(layer.at(sight.center));
        }
    }
}

/// The atlas of each tileset picture that a room paints with.
#[derive(Resource, Default)]
pub struct PaintedTilesets(HashMap<TileSheet, Tileset>);

struct Tileset {
    source: Handle<Image>,
    atlas: SheetState,
    unused_s: f32,
}

enum SheetState {
    Loading,
    Ready { image: Handle<Image>, grid: AtlasGrid, revision: u64 },
    Failed,
}

/// The tiles of an atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AtlasGrid {
    columns: u32,
    rows: u32,
    tile: u32,
    /// From one tile to the next in the source, and to the first one.
    pitch: u32,
    padding: u32,
}

impl AtlasGrid {
    fn of(sheet: &TileSheet, size: UVec2) -> Option<Self> {
        let (tile, spacing, padding) = (u32::from(sheet.tile), u32::from(sheet.spacing), u32::from(sheet.padding));
        let count = |side: u32| (side + spacing).saturating_sub(2 * padding) / (tile + spacing);
        let grid = Self { columns: count(size.x), rows: count(size.y), tile, pitch: tile + spacing, padding };
        (grid.columns > 0 && grid.rows > 0).then_some(grid)
    }

    fn cell(&self) -> u32 {
        self.tile + 2 * BORDER
    }

    fn size(&self) -> UVec2 {
        UVec2::new(self.columns, self.rows) * self.cell()
    }

    /// The inner square of the tile at `src` of the source, as UVs.
    fn uvs(&self, src: [u16; 2]) -> Option<Rect> {
        let place = |src: u16| u32::from(src).checked_sub(self.padding).map(|at| at / self.pitch);
        let (column, row) = (place(src[0])?, place(src[1])?);
        (column < self.columns && row < self.rows).then(|| {
            let min = (UVec2::new(column, row) * self.cell() + BORDER).as_vec2();
            let size = self.size().as_vec2();
            Rect { min: min / size, max: (min + self.tile as f32) / size }
        })
    }

    /// `source` (4 bytes a pixel, `width` wide) with a border round each tile.
    fn atlas(&self, source: &[u8], width: u32) -> Vec<u8> {
        let size = self.size();
        let mut out = vec![0; (size.x * size.y * 4) as usize];
        let edge = self.tile - 1;
        for y in 0..size.y {
            for x in 0..size.x {
                let (column, row) = (x / self.cell(), y / self.cell());
                let inside = |at: u32| (at % self.cell()).saturating_sub(BORDER).min(edge);
                let from = UVec2::new(column, row) * self.pitch + self.padding + UVec2::new(inside(x), inside(y));
                let (from, to) = (((from.y * width + from.x) * 4) as usize, ((y * size.x + x) * 4) as usize);
                out[to..to + 4].copy_from_slice(&source[from..from + 4]);
            }
        }
        out
    }
}

/// The atlas of `source`, or why it has none.
fn atlas_of(sheet: &TileSheet, source: &Image) -> Result<(Image, AtlasGrid), String> {
    let size = source.size();
    if size.max_element() > PICTURE_AT_MOST {
        return Err(format!("it is {} by {} pixels, and a side can have {PICTURE_AT_MOST}", size.x, size.y));
    }
    let grid = AtlasGrid::of(sheet, size)
        .ok_or_else(|| format!("it is {} by {} pixels, which holds no tile of {}", size.x, size.y, sheet.tile))?;
    let rgba = if source.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb {
        None
    } else {
        Some(source.convert(TextureFormat::Rgba8UnormSrgb).ok_or("its pixel format cannot be read")?)
    };
    let pixels = rgba.as_ref().unwrap_or(source).data.as_deref().ok_or("its pixels are not in memory")?;
    let atlas = grid.size();
    let mut image = Image::new(
        Extent3d { width: atlas.x, height: atlas.y, depth_or_array_layers: 1 },
        TextureDimension::D2,
        grid.atlas(pixels, size.x),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = if sheet.smooth { ImageSampler::linear() } else { ImageSampler::nearest() };
    Ok((image, grid))
}

/// The mesh of `tiles`, in the frame of the visuals of a room of `world_size`
/// (its middle is the origin, y up). Tiles that touch have the same corner.
fn tiles_mesh<'a>(tiles: impl Iterator<Item = (&'a PaintedTile, Rect)>, side: i32, world_size: Vec2) -> Mesh {
    let (mut positions, mut uvs, mut indices): (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = Default::default();
    let x_of = |x: i32| x as f32 - world_size.x * 0.5;
    let y_of = |y: i32| world_size.y * 0.5 - y as f32;
    for (tile, uv) in tiles {
        let [left, top] = tile.at;
        let (x0, x1, y0, y1) = (x_of(left), x_of(left + side), y_of(top), y_of(top + side));
        let (mut u0, mut u1, mut v0, mut v1) = (uv.min.x, uv.max.x, uv.min.y, uv.max.y);
        if tile.flip & 1 != 0 {
            std::mem::swap(&mut u0, &mut u1);
        }
        if tile.flip & 2 != 0 {
            std::mem::swap(&mut v0, &mut v1);
        }
        let base = positions.len() as u32;
        positions.extend([[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]]);
        uvs.extend([[u0, v0], [u1, v0], [u1, v1], [u0, v1]]);
        indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The cells of a room that painted ground covers, on the coarsest grid that
/// each tile fits.
#[derive(Clone, Debug, Default, PartialEq)]
struct PaintedCells {
    side: i32,
    columns: i32,
    rows: i32,
    bits: Vec<u64>,
}

impl PaintedCells {
    fn of(layers: &[&PaintedLayer], world_size: Vec2) -> Self {
        fn gcd(a: i32, b: i32) -> i32 {
            if b == 0 { a } else { gcd(b, a % b) }
        }
        let side = layers.iter().fold(0, |side, layer| {
            layer.tiles.iter().fold(gcd(side, i32::from(layer.sheet.tile)), |side, tile| {
                gcd(gcd(side, tile.at[0].abs()), tile.at[1].abs())
            })
        });
        if side == 0 {
            return Self::default();
        }
        let cells = |length: f32| (length.ceil() as i32).div_euclid(side) + 1;
        let (columns, rows) = (cells(world_size.x), cells(world_size.y));
        let mut out = Self { side, columns, rows, bits: vec![0; (columns as usize * rows as usize).div_ceil(64)] };
        for layer in layers {
            let across = i32::from(layer.sheet.tile) / side;
            for tile in layer.tiles.iter() {
                let (column, row) = (tile.at[0].div_euclid(side), tile.at[1].div_euclid(side));
                for row in row.max(0)..(row + across).min(rows) {
                    for column in column.max(0)..(column + across).min(columns) {
                        let bit = row as usize * columns as usize + column as usize;
                        out.bits[bit / 64] |= 1 << (bit % 64);
                    }
                }
            }
        }
        out
    }

    fn covers(&self, at: IVec2) -> bool {
        if at.x < 0 || at.y < 0 || at.x >= self.columns || at.y >= self.rows {
            return false;
        }
        let bit = at.y as usize * self.columns as usize + at.x as usize;
        self.bits[bit / 64] & (1 << (bit % 64)) != 0
    }

    /// Whether paint covers all of the part of `shape` that is in the room.
    fn cover(&self, shape: &FootprintShape, room: Vec2) -> bool {
        if self.side == 0 {
            return false;
        }
        let cell = |at: Vec2| (at / self.side as f32).floor().as_ivec2();
        match shape {
            FootprintShape::Rect { min, size } => {
                // A corner a hair past a cell's line is on the line.
                let from = cell((*min + 0.01).max(Vec2::ZERO));
                let to = cell((*min + *size - 0.01).min(room - 0.01));
                from.x <= to.x && from.y <= to.y
                    && (from.y..=to.y).all(|y| (from.x..=to.x).all(|x| self.covers(IVec2::new(x, y))))
            }
            FootprintShape::Line(points) => {
                points.len() > 1
                    && points.windows(2).all(|pair| {
                        let steps = (pair[0].distance(pair[1]) / LINE_STEP).ceil().max(1.0) as u32;
                        // In the middle of each step: the end of a line is on
                        // the edge of the last tile.
                        (0..steps)
                            .map(|step| pair[0].lerp(pair[1], (step as f32 + 0.5) / steps as f32) + Vec2::Y * BELOW_LINE)
                            .filter(|at| at.x > 0.0 && at.x < room.x && at.y > 0.0 && at.y < room.y)
                            .all(|at| self.covers(cell(at)))
                    })
            }
        }
    }
}

/// What paint must cover to take over a visual, in the coordinates of its room
/// (y is down).
#[derive(Clone, Debug, PartialEq)]
pub enum FootprintShape {
    Rect { min: Vec2, size: Vec2 },
    /// The line of a sloped ground.
    Line(Vec<Vec2>),
}

/// The default look of a piece of ground, which paint can take over.
#[derive(Component, Clone, Debug)]
pub struct PaintFootprint {
    shape: FootprintShape,
    /// The state of the paint that it was compared with.
    judged: Option<u64>,
}

impl PaintFootprint {
    pub fn new(shape: FootprintShape) -> Self {
        Self { shape, judged: None }
    }
}

/// On a visual that is hidden because paint draws its ground.
#[derive(Component, Clone, Copy, Debug)]
pub struct PaintedOver;

/// Keep the atlases, and lay the meshes of each room whose pictures are here.
#[allow(clippy::too_many_arguments)]
pub fn lay_painted_tiles(
    mut commands: Commands,
    server: Option<Res<AssetServer>>,
    images: Option<ResMut<Assets<Image>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<ColorMaterial>>>,
    mut sheets: ResMut<PaintedTilesets>,
    mut changes: MessageReader<AssetEvent<Image>>,
    time: Option<Res<Time<Real>>>,
    mut rooms: Query<(Entity, &mut RoomPaintVisual, Option<&InRoomInstance>)>,
    drawn: Query<(Entity, &ChildOf), With<PaintedMesh>>,
) {
    // A picture that is saved again. One that failed and is here now is new.
    let mut saved: Vec<(AssetId<Image>, bool)> = Vec::new();
    for change in changes.read() {
        match change {
            AssetEvent::Modified { id } => saved.push((*id, false)),
            AssetEvent::Added { id } => saved.push((*id, true)),
            _ => {}
        }
    }
    let (Some(server), Some(mut images), Some(mut meshes), Some(mut materials)) = (server, images, meshes, materials)
    else {
        return;
    };
    let waited = time.map_or(0.0, |time| time.delta_secs());
    sheets.0.retain(|_, sheet| {
        sheet.unused_s += waited;
        sheet.unused_s < KEEP_UNUSED_S
    });
    for layer in rooms.iter().flat_map(|(_, room, _)| room.paint.layers.iter()) {
        let sheet = sheets.0.entry(layer.sheet.clone()).or_insert_with(|| Tileset {
            // The atlas is the only copy that the GPU needs.
            source: server
                .load_builder()
                .with_settings(|image: &mut ImageLoaderSettings| image.asset_usage = RenderAssetUsages::MAIN_WORLD)
                .load(layer.sheet.image.clone()),
            atlas: SheetState::Loading,
            unused_s: 0.0,
        });
        sheet.unused_s = 0.0;
    }
    for (wanted, sheet) in &mut sheets.0 {
        let was_failed = matches!(sheet.atlas, SheetState::Failed);
        let saved = saved.iter().any(|(id, new)| *id == sheet.source.id() && (!new || was_failed));
        if !saved && !matches!(sheet.atlas, SheetState::Loading) {
            continue;
        }
        let failed = |why: String| {
            warn!("the tileset {} is not drawn: {why}", wanted.image);
            SheetState::Failed
        };
        let Some(source) = images.get(&sheet.source) else {
            if let LoadState::Failed(why) = server.load_state(&sheet.source) {
                sheet.atlas = failed(why.to_string());
            }
            continue;
        };
        sheet.atlas = match atlas_of(wanted, source) {
            Err(why) => failed(why),
            Ok((image, grid)) => match &sheet.atlas {
                SheetState::Ready { image: drawn, revision, .. } => {
                    let _ = images.insert(drawn, image);
                    SheetState::Ready { image: drawn.clone(), grid, revision: revision + 1 }
                }
                _ => SheetState::Ready { image: images.add(image), grid, revision: 1 },
            },
        };
    }
    for (root, mut room, stamp) in &mut rooms {
        let state_of = |layer: &PaintedLayer| sheets.0.get(&layer.sheet).map(|sheet| &sheet.atlas);
        if room.paint.layers.iter().any(|layer| matches!(state_of(layer), None | Some(SheetState::Loading))) {
            continue;
        }
        let state = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            for layer in room.paint.layers.iter() {
                if let Some(SheetState::Ready { revision, .. }) = state_of(layer) {
                    (&layer.sheet, revision).hash(&mut hasher);
                }
            }
            hasher.finish()
        };
        if room.laid.as_ref().is_some_and(|laid| laid.state == state) {
            continue;
        }
        for (mesh, _) in drawn.iter().filter(|(_, parent)| parent.parent() == root) {
            commands.entity(mesh).try_despawn();
        }
        let ready = |layer: &&PaintedLayer| matches!(state_of(layer), Some(SheetState::Ready { .. }));
        for (index, layer) in room.paint.layers.iter().enumerate() {
            let Some(SheetState::Ready { image, grid, .. }) = state_of(layer) else {
                continue;
            };
            let side = i32::from(layer.sheet.tile);
            let mut squares: std::collections::BTreeMap<(i32, i32), Vec<(&PaintedTile, Rect)>> = Default::default();
            for tile in layer.tiles.iter() {
                let Some(uvs) = grid.uvs(tile.src) else { continue };
                let middle = ((IVec2::from(tile.at).as_vec2() + side as f32 * 0.5) / SKIN_CHUNK).floor().as_ivec2();
                // One mesh for a layer that moves: each view places it.
                let square = if layer.parallax.is_some() { (0, 0) } else { (middle.x, middle.y) };
                squares.entry(square).or_default().push((tile, uvs));
            }
            if squares.is_empty() {
                continue;
            }
            let material = materials.add(ColorMaterial {
                texture: Some(image.clone()),
                alpha_mode: AlphaMode2d::Blend,
                ..ColorMaterial::from_color(Color::WHITE.with_alpha(layer.opacity))
            });
            let same = |other: &&PaintedLayer| other.place == layer.place && other.parallax.is_some() == layer.parallax.is_some();
            let z = layer_z(layer.place, layer.parallax.is_some(), room.paint.layers[..index].iter().filter(same).count());
            for tiles in squares.into_values() {
                let mut mesh = commands.spawn((
                    PreparedPlanarMesh {
                        mesh: meshes.add(tiles_mesh(tiles.into_iter(), side, room.world_size)),
                        material: material.clone(),
                    },
                    Transform::from_xyz(0.0, 0.0, z),
                    PaintedMesh,
                    Name::new(format!("Painted tiles: {}", layer.name)),
                    ChildOf(root),
                ));
                if let Some(parallax) = layer.parallax {
                    mesh.insert((PaintedParallax { parallax, room: room.world_size, z }, Visibility::Hidden));
                    // Each view finds the room of what it draws on the drawing.
                    if let Some(stamp) = stamp {
                        mesh.insert(*stamp);
                    }
                }
            }
        }
        let cells = PaintedCells::of(&room.ground().filter(ready).collect::<Vec<_>>(), room.world_size);
        // A picture that is not here must not leave a wall that nobody sees.
        let bare = room.paint.ground == PaintedGround::Only && !room.ground().all(|layer| ready(&layer));
        let takes = if bare { PaintedGround::Auto } else { room.paint.ground };
        room.laid = Some(LaidPaint { state, takes, cells });
    }
}

/// Hide the default look of each piece of ground that the paint of its room
/// draws. A visual with art of its own keeps it. One that is hidden because its
/// block is not in the room is looked at when it is back.
pub fn take_painted_ground(
    mut commands: Commands,
    rooms: Query<(Entity, &RoomPaintVisual)>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut ground: Query<
        (Entity, &mut PaintFootprint, &mut Visibility, Option<&mut TerrainSurface>),
        (Without<PaintedOver>, Without<RemovedBlockVisual>, Without<EntityArt>),
    >,
) {
    for (entity, mut footprint, mut visibility, surface) in &mut ground {
        let place = live.of(entity);
        let Some((_, room)) = rooms.iter().find(|(root, _)| live.of(*root) == place) else {
            continue;
        };
        let Some(laid) = room.laid.as_ref().filter(|laid| footprint.judged != Some(laid.state)) else {
            continue;
        };
        footprint.judged = Some(laid.state);
        let taken = match laid.takes {
            PaintedGround::Only => true,
            PaintedGround::Under => false,
            PaintedGround::Auto => laid.cells.cover(&footprint.shape, room.world_size),
        };
        if !taken {
            continue;
        }
        commands.entity(entity).insert(PaintedOver);
        *visibility = Visibility::Hidden;
        // The skin of the theme draws nothing on it, and no trim beside it.
        if let Some(mut surface) = surface {
            surface.kind = TerrainSurfaceKind::Cover;
        }
    }
}

/// Draws the painted tiles of each room.
pub struct PaintedTilesPlugin;

impl Plugin for PaintedTilesPlugin {
    fn build(&self, app: &mut App) {
        app.follow_each_view::<PaintedParallax>().add_systems(
            Update,
            place_painted_parallax.after(ViewCopySet).run_if(any_with_component::<PaintedParallax>),
        );
        app.init_resource::<PaintedTilesets>().add_systems(
            Update,
            (lay_painted_tiles, take_painted_ground)
                .chain()
                .run_if(|rooms: Query<(), With<RoomPaintVisual>>, sheets: Res<PaintedTilesets>| !rooms.is_empty() || !sheets.0.is_empty())
                .after(super::world::apply_entity_art)
                .before(super::terrain_skin::lay_room_terrain)
                .before(ViewCopySet)
                .before(super::presentation_settling::PresentationSettlingSet),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(tile: u16, spacing: u16, padding: u16) -> TileSheet {
        TileSheet { image: "tiles.png".into(), tile, spacing, padding, smooth: false }
    }

    fn layer(tile: u16, tiles: &[[i32; 2]]) -> PaintedLayer {
        PaintedLayer {
            name: "Ground".into(),
            sheet: sheet(tile, 0, 0),
            place: PaintPlace::Ground,
            parallax: None,
            opacity: 1.0,
            tiles: tiles.iter().map(|at| PaintedTile { at: *at, src: [0, 0], flip: 0 }).collect(),
        }
    }

    /// Two tiles of 2 by 2 with a space between them. Each one has a border
    /// that repeats its own edge, and the space is not in the atlas.
    #[test]
    fn each_tile_of_an_atlas_has_a_border_of_its_own_edge() {
        let grid = AtlasGrid::of(&sheet(2, 1, 1), UVec2::new(7, 4)).expect("two tiles fit");
        assert_eq!((grid.columns, grid.rows, grid.size()), (2, 1, UVec2::new(8, 4)));
        // A pixel is its number; 0 is the padding and the space.
        #[rustfmt::skip]
        let source = [
            0, 0, 0, 0, 0, 0, 0,
            0, 1, 2, 0, 5, 6, 0,
            0, 3, 4, 0, 7, 8, 0,
            0, 0, 0, 0, 0, 0, 0,
        ];
        let bytes: Vec<u8> = source.iter().flat_map(|pixel| [*pixel; 4]).collect();
        let atlas: Vec<u8> = grid.atlas(&bytes, 7).chunks(4).map(|pixel| pixel[0]).collect();
        #[rustfmt::skip]
        assert_eq!(atlas, [
            1, 1, 2, 2, 5, 5, 6, 6,
            1, 1, 2, 2, 5, 5, 6, 6,
            3, 3, 4, 4, 7, 7, 8, 8,
            3, 3, 4, 4, 7, 7, 8, 8,
        ]);
        // The second tile's inner square: pixels 5 and 6 of 8 across.
        assert_eq!(grid.uvs([4, 1]), Some(Rect::new(5.0 / 8.0, 1.0 / 4.0, 7.0 / 8.0, 3.0 / 4.0)));
        assert_eq!(grid.uvs([7, 1]), None, "a place with no tile draws nothing");
    }

    #[test]
    fn painted_ground_is_over_the_skin_of_a_theme_and_under_the_scenery() {
        let ground = |index| layer_z(PaintPlace::Ground, false, index);
        assert!(ground(0) > super::super::terrain_skin::SkinLayer::Decor.z());
        assert!(ground(8) < ambition_platformer2d_core::config::WORLD_Z_DUMMY);
    }

    /// In each place the first layer is over what it must cover, and under
    /// what must show over it.
    #[test]
    fn a_wall_is_behind_the_earth_and_a_front_layer_is_over_bodies() {
        assert!(layer_z(PaintPlace::Back, false, 0) > layer_z(PaintPlace::Back, true, 50));
        assert!(layer_z(PaintPlace::Back, true, 0) > -15.0, "behind the backdrop");
        assert!(layer_z(PaintPlace::Back, false, 50) < WORLD_Z_BLOCK - 0.5);
        assert!(layer_z(PaintPlace::Front, false, 0) > WORLD_Z_PLAYER);
        assert!(layer_z(PaintPlace::Front, false, 50) < ambition_platformer2d_core::config::WORLD_Z_FX);
    }

    /// LDtk draws pixel `p` of a level at `p * (1 - x) + focus * factor` when
    /// the layer scales, and at `p + (focus - middle) * factor` when not.
    #[test]
    fn a_far_layer_is_where_the_editor_draws_it() {
        let room = Vec2::new(640.0, 360.0);
        let focus = Vec2::new(500.0, 100.0);
        let pixel = Vec2::new(32.0, 48.0);
        let ours = |scales: bool, factor: Vec2| {
            let from_middle = |at: Vec2| (at - room * 0.5) * Vec2::new(1.0, -1.0);
            let layer = PaintedParallax { parallax: PaintParallax { factor: ambition_platformer2d_core::Vec2::new(factor.x, factor.y), scales }, room, z: 0.0 };
            let drawn = layer.at(from_middle(focus)).transform_point(from_middle(pixel).extend(0.0)).truncate();
            drawn * Vec2::new(1.0, -1.0) + room * 0.5
        };
        let factor = Vec2::new(0.5, 0.25);
        assert!(ours(true, factor).distance(pixel * 0.5 + focus * factor) < 0.01);
        assert!(ours(false, factor).distance(pixel + (focus - room * 0.5) * factor) < 0.01);
    }

    /// Two views at two places of one room each draw the layer, at the place
    /// for their own camera.
    #[test]
    fn each_view_of_a_split_places_its_own_parallax() {
        use bevy::ecs::system::RunSystemOnce;
        use super::super::per_view::testing::Views;
        let room = ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::default();
        let mut fixture = Views::new(&[(-100.0, Some(room)), (300.0, Some(room))], Vec2::new(640.0, 360.0));
        let parallax = PaintParallax { factor: ambition_platformer2d_core::Vec2::new(0.5, 0.0), scales: false };
        fixture.world.spawn((
            PaintedParallax { parallax, room: Vec2::new(2000.0, 360.0), z: 0.0 },
            PaintedMesh,
            PreparedPlanarMesh::<ColorMaterial> { mesh: Handle::default(), material: Handle::default() },
            Visibility::Hidden,
            InRoomInstance(room),
        ));
        fixture.mirror::<PaintedParallax>();
        fixture.world.run_system_once(place_painted_parallax).unwrap();
        let mut drawn: Vec<(f32, Visibility)> = fixture
            .world
            .query_filtered::<(&Transform, &Visibility), (With<PaintedMesh>, With<PreparedPlanarMesh<ColorMaterial>>)>()
            .iter(&fixture.world)
            .map(|(at, visibility)| (at.translation.x, *visibility))
            .collect();
        drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(drawn, [(-50.0, Visibility::Inherited), (150.0, Visibility::Inherited)]);
    }

    #[test]
    fn two_tiles_that_touch_have_the_same_corners() {
        let tiles = [PaintedTile { at: [160, 32], src: [0, 0], flip: 0 }, PaintedTile { at: [176, 32], src: [0, 0], flip: 1 }];
        let uv = Rect::new(0.25, 0.25, 0.75, 0.75);
        let mesh = tiles_mesh(tiles.iter().map(|tile| (tile, uv)), 16, Vec2::new(641.0, 361.0));
        let corners = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!((corners[1], corners[2]), (corners[4], corners[7]));
        let bevy::mesh::VertexAttributeValues::Float32x2(uvs) = mesh.attribute(Mesh::ATTRIBUTE_UV_0).unwrap() else {
            panic!("UVs have two numbers");
        };
        assert_eq!((uvs[0], uvs[4]), ([0.25, 0.25], [0.75, 0.25]), "the second one is mirrored");
    }

    #[test]
    fn paint_covers_what_each_cell_of_it_covers() {
        let room = Vec2::new(64.0, 64.0);
        // Three of the four tiles of the block, and a small tile in the last.
        let (large, small) = (layer(16, &[[0, 0], [16, 0], [0, 16]]), layer(8, &[[16, 16], [24, 16], [16, 24]]));
        let layers = [large, small];
        let cells = PaintedCells::of(&layers.each_ref(), room);
        let rect = |x, y, w, h| FootprintShape::Rect { min: Vec2::new(x, y), size: Vec2::new(w, h) };
        assert!(cells.cover(&rect(0.0, 0.0, 32.0, 24.0), room));
        assert!(!cells.cover(&rect(0.0, 0.0, 32.0, 32.0), room), "a corner is bare");
        assert!(cells.cover(&rect(-16.0, -16.0, 32.0, 32.0), room), "what is outside the room is not looked at");
        let line = |points: &[[f32; 2]]| FootprintShape::Line(points.iter().map(|at| Vec2::from(*at)).collect());
        assert!(cells.cover(&line(&[[0.0, 0.0], [32.0, 16.0]]), room));
        assert!(!cells.cover(&line(&[[0.0, 0.0], [32.0, 28.0]]), room));
        assert!(!PaintedCells::default().cover(&rect(0.0, 0.0, 16.0, 16.0), room), "no paint covers nothing");
    }

    /// The paint takes a block that it covers, with its place in the skin of
    /// the theme. A block with a bare cell keeps its look, and so does each
    /// block when the picture of the paint is not here.
    #[test]
    fn paint_takes_only_the_blocks_that_it_covers() {
        use super::super::terrain_skin::{TerrainSurface, TerrainSurfaceKind};
        use ambition_sprite_sheet::game_assets::ParallaxTheme;

        let looks = |ground: PaintedGround, picture_is_here: bool| {
            let mut app = App::new();
            app.add_systems(Update, take_painted_ground);
            let paint = RoomPaint { ground, layers: [layer(16, &[[0, 48], [16, 48], [32, 48]])].into() };
            let size = Vec2::new(128.0, 64.0);
            let mut room = RoomPaintVisual::new(&paint, size).expect("the room has painted ground");
            let layers: Vec<&PaintedLayer> = paint.layers.iter().filter(|_| picture_is_here).collect();
            let takes = if picture_is_here { ground } else { PaintedGround::Auto };
            room.laid = Some(LaidPaint { state: 1, takes, cells: PaintedCells::of(&layers, size) });
            app.world_mut().spawn(room);
            let blocks = [0.0, 32.0].map(|x| {
                let (min, size) = (Vec2::new(x, 48.0), Vec2::new(32.0, 16.0));
                app.world_mut()
                    .spawn((
                        PaintFootprint::new(FootprintShape::Rect { min, size }),
                        Visibility::Inherited,
                        TerrainSurface { theme: ParallaxTheme::new("cave"), kind: TerrainSurfaceKind::Solid, min, size },
                    ))
                    .id()
            });
            app.update();
            blocks.map(|block| {
                let block = app.world().entity(block);
                let hidden = *block.get::<Visibility>().unwrap() == Visibility::Hidden;
                assert_eq!(hidden, block.get::<TerrainSurface>().unwrap().kind == TerrainSurfaceKind::Cover);
                hidden
            })
        };
        assert_eq!(looks(PaintedGround::Auto, true), [true, false]);
        assert_eq!(looks(PaintedGround::Only, true), [true, true]);
        assert_eq!(looks(PaintedGround::Under, true), [false, false]);
        assert_eq!(looks(PaintedGround::Only, false), [false, false], "a wall that nobody sees");
    }
}
