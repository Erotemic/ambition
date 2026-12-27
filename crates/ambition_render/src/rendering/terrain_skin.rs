//! Lay the terrain skin of a room's theme on its blocks.
//!
//! A room is made of collision blocks: rectangles. With no skin, each block
//! draws the tile of its kind, the same grey brick in each biome. A theme
//! that has a skin (`RoomDressingSet` in `ambition_sprite_sheet`) gives each
//! solid block its fill, and gives each edge of the block that no other
//! block covers a trim: a cap on a top edge, an underside on a bottom edge
//! and a shade on a left or right edge. A one-way platform draws the skin's
//! platform. A few things of the theme's decor (a barrel, a crystal, a stone
//! lantern) stand on the open top edges, clear of each thing of the play
//! ([`TerrainKeepOut`]).
//!
//! The pattern of a skin is fixed to the room, not to a block: each part is
//! cut in pieces where the pattern repeats ([`anchored_pieces`]), and each
//! piece shows the part of the picture that is at its place in the room. So
//! the pattern goes on with no break from a block to the block next to it. A
//! room whose ground is many small blocks (each intro room is cells of 16)
//! would show the same corner of the picture on each one.
//!
//! A piece is a [`SkinQuad`], not an entity: the skin of a room is
//! presentation, and a room can have thousands of pieces. [`lay_room_skin`]
//! lays the quads of a room's blocks, and [`lay_room_terrain`] draws them as
//! a few meshes for each room ([`RoomTerrain`]): one for each picture, layer
//! and square of [`SKIN_CHUNK`]. The block stays the authority on what is
//! there. When a block goes (a broken brick) or gets art of its own, its room
//! lays its skin again, so the blocks next to it get the trims of the edges
//! that are open now, and only the meshes whose quads changed are built
//! again.
//!
//! The art is published textures on plain textured meshes: the terrain of a
//! room looks the same with each shader off.
//!
//! The sizes below are in world units and are the sizes the art is drawn to
//! (`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/terrain/skins.py`).
//! Change the two together. The structural roles
//! ([`RoomDressingPart::ROLES`]: a pillar, what hangs below a platform, the
//! end of a ledge) are the exception: each is laid at the size of its own
//! picture, so one theme's underhang can be an arcade and another's the
//! foliage under a branch.
//!
//! A block with art of its own (`EntityArt`) and a lock wall keep their art.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::sprite_render::ColorMaterial;
use super::planar_mesh::PreparedPlanarMesh;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sprite_sheet::game_assets::{
    GameAssets, ParallaxTheme, RoomDressingPart, BURIED_VARIANTS, DECOR_CELL_PX, DECOR_VARIANTS, LEDGE_END_VARIANTS, PILLAR_MAX_WIDTH,
    PILLAR_MIN_HEIGHT,
};

use super::primitives::EntityArt;
use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};
use super::world::BoundEntitySprite;

/// Texture pixels to the world unit in each part of a skin.
pub const SKIN_PX_PER_UNIT: f32 = 2.0;
/// The height of the cap picture.
pub const CAP_HEIGHT: f32 = 20.0;
/// How far below the top of the cap picture its line is drawn.
const CAP_LINE: f32 = 4.0;
/// How far into the cap a body and a thing stand. The line is soft (a texel of
/// the half-size picture is one unit), so what ended at it showed a gap: feet,
/// props and walls, in each room.
const FOOT_IN_CAP: f32 = 1.5;
/// How far below the top of the cap picture the surface of the block is.
pub const CAP_SURFACE: f32 = CAP_LINE + FOOT_IN_CAP;
/// The height of the underside picture.
pub const UNDER_HEIGHT: f32 = 16.0;
/// How far below the top of the underside picture the bottom of the block is.
pub const UNDER_EDGE: f32 = 4.0;
/// The width of the side picture.
pub const SIDE_WIDTH: f32 = 16.0;
/// The side of one square of the decor, in world units. The player is 48
/// high: a barrel is a third of that and a lamp post is three quarters.
pub const DECOR_SIZE: f32 = 44.0;
/// The distance after which each part of a skin repeats, along the direction
/// it is laid in. (The one-way platform repeats down each 16.)
pub const SKIN_PERIOD: f32 = 64.0;
/// A block whose fill would be more pieces than this draws it as one sprite
/// that repeats from the corner of the block. The pattern of so large a block
/// meets no other block's.
const MOST_FILL_PIECES: usize = 4096;
/// An open edge shorter than this gets no trim.
const SHORTEST_TRIM: f32 = 4.0;
/// Two blocks this near are in contact.
const CONTACT: f32 = 0.5;
/// How far into a blink wall the line of light on its edge goes, in world
/// units (`terrain/fixtures.py`, `BLINK_EDGE`).
/// How many times the side of a thing of the decor the side of its pool of
/// light is (`GLOW_SCALE` in `terrain/decor.py`).
const DECOR_GLOW_SCALE: f32 = 3.0;
const BLINK_EDGE_HEIGHT: f32 = 6.0;
/// How far into a hazard the spikes on its edge go, in world units
/// (`terrain/fixtures.py`, `HAZARD_EDGE`).
const HAZARD_EDGE_HEIGHT: f32 = 12.0;

/// What a block is to the skin of its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainSurfaceKind {
    /// Solid ground: it takes the fill and the trims.
    Solid,
    /// A one-way platform: it takes the platform picture. It covers no edge
    /// of a block next to it.
    OneWay,
    /// A wall that is drawn its own way. It takes no skin, and it covers the
    /// edges of the solid blocks it is in contact with.
    Cover,
    /// A wall a blink goes through. It takes the field of light and a line
    /// of light on each open edge, and it covers edges as [`Self::Cover`]
    /// does.
    BlinkSoft,
    /// A wall no blink goes through. It takes the armour and the line.
    BlinkHard,
    /// A surface that sends a body back to its start. It takes the danger
    /// fill and a row of spikes on each open edge, which point out of it. It
    /// covers no edge of a block next to it.
    Hazard,
}

/// A block visual the skin of its room can be laid on. `spawn_block` puts it
/// on the sprite of a block whose room names a theme.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TerrainSurface {
    pub theme: ParallaxTheme,
    pub kind: TerrainSurfaceKind,
    /// The upper left corner of the block, in the coordinates of its room
    /// (y is down).
    pub min: Vec2,
    pub size: Vec2,
}

impl TerrainSurface {
    fn max(&self) -> Vec2 {
        self.min + self.size
    }

    fn covers_edges(&self) -> bool {
        !matches!(self.kind, TerrainSurfaceKind::OneWay | TerrainSurfaceKind::Hazard)
    }
}

/// Where the decor of a room must not stand: the footprint of each thing of
/// the play (a door, a pickup, a hazard, a place an actor comes in). One for
/// each room, from `spawn_room_visuals`. Each rectangle is `(min, max)` in the
/// coordinates of the room.
#[derive(Component, Clone, Debug, Default)]
pub struct TerrainKeepOut(pub Vec<(Vec2, Vec2)>);

/// The tops of a room's sloped ground (its filled chains), a segment each,
/// and the floor its earth goes down to, in the coordinates of the room. A
/// block's side or top that this earth is against is not an open edge. One for
/// each room with a slope, on its terrain entity.
#[derive(Component, Clone, Debug, Default)]
pub struct SlopedGround {
    pub tops: Vec<(Vec2, Vec2)>,
    pub floor: f32,
}

impl SlopedGround {
    /// The earth just past each side of `block`: a sliver that covers the
    /// part of the side under the slope's line.
    fn beside(&self, block: &TerrainSurface) -> impl Iterator<Item = TerrainSurface> + '_ {
        let block = *block;
        [block.min.x - CONTACT, block.max().x + CONTACT].into_iter().flat_map(move |x| {
            self.tops.iter().filter(move |(a, b)| a.x < x && x < b.x).map(move |(a, b)| {
                let top = a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
                TerrainSurface {
                    theme: block.theme,
                    kind: TerrainSurfaceKind::Cover,
                    min: Vec2::new(x - CONTACT * 0.5, top),
                    size: Vec2::new(CONTACT, (self.floor - top).max(0.0)),
                }
            })
        })
    }

    /// The earth on the top of `block`: a sliver over each part of the top
    /// that is under the slope's line. A cave has a roof of `blocks` between
    /// the line and its floor, and that floor stays open.
    fn over(&self, block: &TerrainSurface, blocks: &[TerrainSurface]) -> Vec<TerrainSurface> {
        let past = block.min.y - CONTACT;
        self.tops
            .iter()
            .filter(|(a, b)| a.x < b.x && a.x < block.max().x && block.min.x < b.x)
            .flat_map(|(a, b)| {
                let height = |x: f32| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
                let (mut from, mut to) = (a.x.max(block.min.x), b.x.min(block.max().x));
                if a.y != b.y {
                    let level = a.x + (past - a.y) * (b.x - a.x) / (b.y - a.y);
                    if b.y < a.y { from = from.max(level) } else { to = to.min(level) }
                } else if a.y >= past {
                    to = from;
                }
                let roofs = blocks.iter().filter(|other| other.covers_edges() && other.max().y <= past).filter_map(move |other| {
                    let (x0, x1) = (other.min.x.max(from), other.max().x.min(to));
                    (x0 < x1 && height(x0).max(height(x1)) < other.max().y).then_some((x0, x1))
                });
                open_spans(from, to, roofs)
            })
            .map(|(x0, x1)| TerrainSurface {
                theme: block.theme,
                kind: TerrainSurfaceKind::Cover,
                min: Vec2::new(x0, past - CONTACT * 0.5),
                size: Vec2::new(x1 - x0, CONTACT),
            })
            .collect()
    }
}

impl TerrainKeepOut {
    /// True when a thing of the decor that stands at `x` on a surface at
    /// height `surface` is clear of each rectangle.
    pub fn clear_at(&self, x: f32, surface: f32) -> bool {
        // A thing of the decor is `DECOR_SIZE` wide and high. The margin
        // keeps it from the edge of a door frame or of a sprite that is
        // larger than its footprint.
        let (left, right) = (x - DECOR_SIZE * 0.5 - 4.0, x + DECOR_SIZE * 0.5 + 4.0);
        let (top, bottom) = (surface - DECOR_SIZE - 8.0, surface + 4.0);
        !self
            .0
            .iter()
            .any(|(min, max)| min.x < right && max.x > left && min.y < bottom && max.y > top)
    }
}

/// Which rooms get the scattered decor when they do not say it themselves
/// (`RoomVisualProfile::scatter_decor`).
#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DecorRooms {
    /// Each room with a theme that has decor: a level looks furnished before
    /// anyone furnishes it.
    #[default]
    Every,
    /// Only a room that asks for it: the game places its props by hand.
    Asking,
}

/// How much decor a room has.
#[derive(Resource, Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(Resource)]
pub struct TerrainDecorDensity {
    /// The mean distance between two things of the decor on an open top
    /// edge, in world units. 0 or less puts no decor.
    pub spacing: f32,
    pub rooms: DecorRooms,
}

impl Default for TerrainDecorDensity {
    fn default() -> Self {
        Self { spacing: 150.0, rooms: DecorRooms::Every }
    }
}

impl TerrainDecorDensity {
    /// The spacing in a room that `asks` for the decor, refuses it, or says
    /// nothing.
    fn spacing_in(&self, asks: Option<bool>) -> f32 {
        if asks.unwrap_or(self.rooms == DecorRooms::Every) { self.spacing } else { 0.0 }
    }
}

/// A number from 0 to 1 for `n`, the same each time.
fn dice(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x7F4A_7C15;
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Where the decor stands on the open top span `a..b` of a block whose top
/// is at `surface`, and which square of the strip each one is: `(x, variant)`.
/// The answer is the same each time for one span.
pub fn decor_on_span(a: f32, b: f32, surface: f32, spacing: f32, keep_out: Option<&TerrainKeepOut>) -> Vec<(f32, u32)> {
    let margin = DECOR_SIZE * 0.5 + 2.0;
    if spacing <= 0.0 || b - a < 2.0 * margin + 8.0 {
        return Vec::new();
    }
    let seed = (a as i32 as u32).wrapping_mul(73_856_093) ^ (surface as i32 as u32).wrapping_mul(19_349_663);
    let mut out = Vec::new();
    let mut index = 0u32;
    let mut x = a + margin + dice(seed) * spacing;
    while x < b - margin {
        let roll = |salt: u32| dice(seed.wrapping_add(index.wrapping_mul(2_654_435_761)).wrapping_add(salt));
        if keep_out.is_none_or(|keep_out| keep_out.clear_at(x, surface)) {
            let variant = ((roll(1) * DECOR_VARIANTS as f32) as u32).min(DECOR_VARIANTS - 1);
            out.push((x, variant));
        }
        // A step is never less than a quarter of a decor: a spacing near zero
        // is a small number of decor, and a step too small to move `x` is no
        // step.
        let next = x + (spacing * (0.55 + 0.9 * roll(2))).max(DECOR_SIZE * 0.25);
        if next <= x {
            break;
        }
        x = next;
        index += 1;
    }
    out
}

/// A door visual of a room that names a theme: it takes the door of the
/// theme when the theme has one. `spawn_loading_zone` puts it on.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemedDoor(pub ParallaxTheme);

/// The skin question of this block is answered: it has its skin, or its
/// theme has none.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct TerrainSkinned;

/// The block's own presentation, kept while the skin draws it: a block whose
/// skin goes (its kind or its theme changes) draws as it did before.
#[derive(Component, Clone, Debug)]
pub struct SkinTookSprite {
    sprite: Sprite,
    bound: Option<BoundEntitySprite>,
}

/// A piece of the art of a fixture (a ladder, a body of water): a child of
/// the fixture.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(crate::rendering::WorldSprite)]
pub struct FixtureArtPiece;

/// An edge of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// The parts of `lo..hi` that none of `covers` covers, in order.
pub fn open_spans(lo: f32, hi: f32, covers: impl IntoIterator<Item = (f32, f32)>) -> Vec<(f32, f32)> {
    let mut covers: Vec<(f32, f32)> = covers
        .into_iter()
        .map(|(a, b)| (a.max(lo), b.min(hi)))
        .filter(|(a, b)| b > a)
        .collect();
    covers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut open = Vec::new();
    let mut at = lo;
    for (a, b) in covers {
        if a > at {
            open.push((at, a));
        }
        at = at.max(b);
    }
    if hi > at {
        open.push((at, hi));
    }
    open
}

/// The parts of `edge` of `block` that no block of `others` is in contact
/// with: along x for the top and the bottom, along y for the left and the
/// right. `others` may have `block` in it.
pub fn open_edge_spans(block: &TerrainSurface, edge: Edge, others: &[TerrainSurface]) -> Vec<(f32, f32)> {
    let (min, max) = (block.min, block.max());
    let covers = others.iter().filter(|other| other.covers_edges() && *other != block).filter_map(|other| {
        let (omin, omax) = (other.min, other.max());
        // `other` covers the edge where it has a point just past the edge.
        let past = match edge {
            Edge::Top => min.y - CONTACT,
            Edge::Bottom => max.y + CONTACT,
            Edge::Left => min.x - CONTACT,
            Edge::Right => max.x + CONTACT,
        };
        match edge {
            Edge::Top | Edge::Bottom => (omin.y < past && omax.y > past).then_some((omin.x, omax.x)),
            Edge::Left | Edge::Right => (omin.x < past && omax.x > past).then_some((omin.y, omax.y)),
        }
    });
    let (lo, hi) = match edge {
        Edge::Top | Edge::Bottom => (min.x, max.x),
        Edge::Left | Edge::Right => (min.y, max.y),
    };
    open_spans(lo, hi, covers).into_iter().filter(|(a, b)| b - a >= SHORTEST_TRIM).collect()
}

/// Cut `lo..hi` where a pattern of `period` repeats: `(start, end, offset)`
/// for each piece, in order. `offset` is how far into the pattern the piece
/// starts. The pattern is fixed to the coordinates: a piece at 70..100 of a
/// pattern of 64 starts 6 into it, in each block that has that place.
pub fn anchored_pieces(lo: f32, hi: f32, period: f32) -> Vec<(f32, f32, f32)> {
    let mut out = Vec::new();
    let mut at = lo;
    while at < hi - 1e-3 {
        let cell = (at / period + 1e-4).floor();
        let end = ((cell + 1.0) * period).min(hi);
        out.push((at, end, (at - cell * period).max(0.0)));
        at = end;
    }
    out
}

/// A sprite that shows the part of `image` that starts at `texture_min` and
/// is `size`, both in world units, at the scale of the skins.
fn piece(image: Handle<Image>, texture_min: Vec2, size: Vec2, flip_x: bool) -> Sprite {
    Sprite {
        image,
        rect: Some(Rect::from_corners(texture_min * SKIN_PX_PER_UNIT, (texture_min + size) * SKIN_PX_PER_UNIT)),
        custom_size: Some(size),
        flip_x,
        ..Default::default()
    }
}

/// A sprite of `size` that repeats `image` from its own corner, at the scale
/// of the skins: the fill of a block that is too large for pieces.
fn repeated(image: Handle<Image>, size: Vec2) -> Sprite {
    // A tile is `texture px * stretch_value` units. A large surface makes
    // each tile a whole number of times larger, so the count of tiles on an
    // axis stays under the limit of the sprite slicer (`spawn_block`).
    const MOST_TILES: f32 = 32.0;
    let larger = (size.x.max(size.y) / SKIN_PERIOD / MOST_TILES).max(1.0).ceil();
    Sprite {
        image,
        custom_size: Some(size),
        image_mode: bevy::sprite::SpriteImageMode::Tiled {
            tile_x: true,
            tile_y: true,
            stretch_value: larger / SKIN_PX_PER_UNIT,
        },
        ..Default::default()
    }
}

/// The sprites of a picture that fills `min..min + size`, with a pattern of
/// `period` fixed to the room: `(sprite, place from the middle of the
/// rectangle)` for each. A period of 0 on an axis is a picture that does not
/// repeat on it: one piece, from its start. `None` when there would be more
/// than [`MOST_FILL_PIECES`].
fn pieces_of(image: &Handle<Image>, min: Vec2, size: Vec2, period: Vec2, z: f32) -> Option<Vec<(Sprite, Vec3)>> {
    let max = min + size;
    let cut = |lo: f32, hi: f32, period: f32| {
        if period > 0.0 { anchored_pieces(lo, hi, period) } else { vec![(lo, hi, 0.0)] }
    };
    let across = cut(min.x, max.x, period.x);
    let down = cut(min.y, max.y, period.y);
    if across.len() * down.len() > MOST_FILL_PIECES {
        return None;
    }
    let centre = min + size * 0.5;
    let mut out = Vec::with_capacity(across.len() * down.len());
    for &(x0, x1, ox) in &across {
        for &(y0, y1, oy) in &down {
            out.push((
                piece(image.clone(), Vec2::new(ox, oy), Vec2::new(x1 - x0, y1 - y0), false),
                Vec3::new((x0 + x1) * 0.5 - centre.x, centre.y - (y0 + y1) * 0.5, z),
            ));
        }
    }
    Some(out)
}

/// The layer of a part of a skin, in front of the block it is on: the fill
/// at the back, the decor at the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SkinLayer {
    /// What hangs in a bay below a platform, behind its underhang.
    Pendant,
    /// What hangs below a platform. It is behind each block: a floor covers
    /// the foot of what hangs over it.
    Underhang,
    /// What trails below the end of a platform, in front of its underhang.
    Trailing,
    /// The fill of a block, the field of a blink wall or a hazard, a one-way
    /// platform.
    Fill,
    /// What lies in the ground.
    Buried,
    /// The motif on a large wall face.
    Motif,
    /// The shade on a left or right edge.
    Side,
    /// The underside of a bottom edge, and the line of a blink wall or the
    /// spikes of a hazard on an open edge.
    Under,
    /// The cap of a top edge.
    Cap,
    /// The treatment of an open top corner.
    LedgeEnd,
    /// The pool of light of a thing of the decor.
    DecorGlow,
    /// A thing of the decor.
    Decor,
}

impl SkinLayer {
    /// How far in front of its block the layer is drawn.
    pub fn z(self) -> f32 {
        match self {
            SkinLayer::Pendant => -0.012,
            SkinLayer::Underhang => -0.01,
            SkinLayer::Trailing => -0.008,
            SkinLayer::Fill => 0.005,
            SkinLayer::Buried => 0.006,
            SkinLayer::Motif => 0.007,
            SkinLayer::Side => 0.01,
            SkinLayer::Under => 0.02,
            SkinLayer::Cap => 0.03,
            SkinLayer::LedgeEnd => 0.032,
            SkinLayer::DecorGlow => 0.035,
            SkinLayer::Decor => 0.04,
        }
    }
}

/// A turn of a quad of a skin about its centre, counterclockwise as the room
/// is drawn (y up).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuarterTurn {
    None,
    Left,
    Half,
    Right,
}

impl QuarterTurn {
    /// `v`, turned (y up).
    fn apply(self, v: Vec2) -> Vec2 {
        match self {
            QuarterTurn::None => v,
            QuarterTurn::Left => Vec2::new(-v.y, v.x),
            QuarterTurn::Half => -v,
            QuarterTurn::Right => Vec2::new(v.y, -v.x),
        }
    }
}

/// One rectangle of a picture of a skin: the unit the skin of a room is laid
/// in. It is presentation only: the block it is on (`owner`) is the
/// authority on what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinQuad {
    /// The block visual it is part of.
    pub owner: Entity,
    pub part: RoomDressingPart,
    pub layer: SkinLayer,
    /// Its centre, in the coordinates of its room (y is down).
    pub centre: Vec2,
    /// Its size along the axes of its picture, before the turn, in world
    /// units.
    pub size: Vec2,
    /// The part of the picture it shows, in texture pixels.
    pub texture: Rect,
    pub turn: QuarterTurn,
    pub flip_x: bool,
}

impl SkinQuad {
    /// A quad that shows the part of its picture that starts at `texture_min`
    /// and is `size`, both in world units, at the scale of the skins.
    fn at_scale(owner: Entity, part: RoomDressingPart, layer: SkinLayer, centre: Vec2, size: Vec2, texture_min: Vec2) -> Self {
        Self {
            owner,
            part,
            layer,
            centre,
            size,
            texture: Rect::from_corners(texture_min * SKIN_PX_PER_UNIT, (texture_min + size) * SKIN_PX_PER_UNIT),
            turn: QuarterTurn::None,
            flip_x: false,
        }
    }

    /// The area it covers, in world units.
    pub fn area(&self) -> f32 {
        self.size.x * self.size.y
    }
}

/// What the skin of one block is.
#[derive(Clone, Debug, PartialEq)]
pub enum BlockSkin {
    /// The theme has no picture for it: it keeps its own sprite.
    Untouched,
    /// Its quads draw it, and its own sprite draws nothing.
    Laid,
    /// Its fill is too large for quads: its own sprite repeats this picture.
    /// The quads of its edges are laid.
    OwnFill(RoomDressingPart),
}

/// Which pictures the theme of a room has, and the size of each structural
/// role's picture in world units: the size the role is laid at. The size of
/// a part that is not a role is not read.
pub trait SkinParts {
    fn size(&self, part: RoomDressingPart) -> Option<Vec2>;

    fn has(&self, part: RoomDressingPart) -> bool {
        self.size(part).is_some()
    }
}

impl<F: Fn(RoomDressingPart) -> Option<Vec2>> SkinParts for F {
    fn size(&self, part: RoomDressingPart) -> Option<Vec2> {
        self(part)
    }
}

/// The quads of a picture that fills `min..min + size` with a pattern of
/// `period` fixed to the room. `false` when they would be more than
/// [`MOST_FILL_PIECES`]. A period of 0 on an axis is a picture that does not
/// repeat on it.
fn fill_quads(owner: Entity, part: RoomDressingPart, min: Vec2, size: Vec2, period: Vec2, out: &mut Vec<SkinQuad>) -> bool {
    let max = min + size;
    let cut = |lo: f32, hi: f32, period: f32| {
        if period > 0.0 { anchored_pieces(lo, hi, period) } else { vec![(lo, hi, 0.0)] }
    };
    let across = cut(min.x, max.x, period.x);
    let down = cut(min.y, max.y, period.y);
    if across.len() * down.len() > MOST_FILL_PIECES {
        return false;
    }
    for &(x0, x1, ox) in &across {
        for &(y0, y1, oy) in &down {
            out.push(SkinQuad::at_scale(
                owner,
                part,
                SkinLayer::Fill,
                Vec2::new(x0 + x1, y0 + y1) * 0.5,
                Vec2::new(x1 - x0, y1 - y0),
                Vec2::new(ox, oy),
            ));
        }
    }
    true
}

/// The line on each open edge of `surface` (the light of a blink wall, the
/// spikes of a hazard): the quads, each turned so that the top row of the
/// picture is on the edge. A line goes `height` into the block, and half of
/// the block at most when the edge across from it is open too.
fn edge_line_quads(owner: Entity, part: RoomDressingPart, surface: &TerrainSurface, others: &[TerrainSurface], height: f32, out: &mut Vec<SkinQuad>) {
    let open = |edge: Edge| open_edge_spans(surface, edge, others);
    let across = |edge: Edge| match edge {
        Edge::Top => Edge::Bottom,
        Edge::Bottom => Edge::Top,
        Edge::Left => Edge::Right,
        Edge::Right => Edge::Left,
    };
    let (min, max) = (surface.min, surface.max());
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        let depth_of = |edge: Edge| {
            let through = match edge {
                Edge::Top | Edge::Bottom => surface.size.y,
                Edge::Left | Edge::Right => surface.size.x,
            };
            let room_for_it = if open(across(edge)).is_empty() { through } else { through * 0.5 };
            height.min(room_for_it)
        };
        let depth = depth_of(edge);
        // A line on a side stops where the line of the top or of the bottom
        // is: the two would be one on the other in the corner.
        let (from, to) = match edge {
            Edge::Top | Edge::Bottom => (f32::NEG_INFINITY, f32::INFINITY),
            Edge::Left | Edge::Right => (
                if open(Edge::Top).is_empty() { f32::NEG_INFINITY } else { min.y + depth_of(Edge::Top) },
                if open(Edge::Bottom).is_empty() { f32::INFINITY } else { max.y - depth_of(Edge::Bottom) },
            ),
        };
        for (a, b) in open(edge) {
            let (a, b) = (a.max(from), b.min(to));
            if b - a < 0.5 {
                continue;
            }
            for (lo, hi, offset) in anchored_pieces(a, b, SKIN_PERIOD) {
                let along = (lo + hi) * 0.5;
                let (centre, turn) = match edge {
                    Edge::Top => (Vec2::new(along, min.y + depth * 0.5), QuarterTurn::None),
                    Edge::Bottom => (Vec2::new(along, max.y - depth * 0.5), QuarterTurn::Half),
                    Edge::Left => (Vec2::new(min.x + depth * 0.5, along), QuarterTurn::Left),
                    Edge::Right => (Vec2::new(max.x - depth * 0.5, along), QuarterTurn::Right),
                };
                let mut quad = SkinQuad::at_scale(owner, part, SkinLayer::Under, centre, Vec2::new(hi - lo, depth), Vec2::new(offset, 0.0));
                quad.turn = turn;
                out.push(quad);
            }
        }
    }
}

/// Lay the skin on one block: push its quads to `out` and say what its own
/// sprite is. `others` are the blocks near it in its room (it may be among
/// them); `keep_out` is where its decor must not stand.
pub fn lay_block_skin(
    owner: Entity,
    surface: &TerrainSurface,
    others: &[TerrainSurface],
    keep_out: Option<&TerrainKeepOut>,
    decor_spacing: f32,
    parts: &impl SkinParts,
    out: &mut Vec<SkinQuad>,
) -> BlockSkin {
    let (min, max) = (surface.min, surface.max());
    let fill = |part: RoomDressingPart, period: Vec2, out: &mut Vec<SkinQuad>| {
        if fill_quads(owner, part, min, surface.size, period, out) { BlockSkin::Laid } else { BlockSkin::OwnFill(part) }
    };
    match surface.kind {
        TerrainSurfaceKind::Cover => BlockSkin::Untouched,
        TerrainSurfaceKind::BlinkSoft | TerrainSurfaceKind::BlinkHard | TerrainSurfaceKind::Hazard => {
            let (field, line, height) = match surface.kind {
                TerrainSurfaceKind::BlinkSoft => (RoomDressingPart::BlinkSoft, RoomDressingPart::BlinkEdge, BLINK_EDGE_HEIGHT),
                TerrainSurfaceKind::BlinkHard => (RoomDressingPart::BlinkHard, RoomDressingPart::BlinkEdge, BLINK_EDGE_HEIGHT),
                _ => (RoomDressingPart::HazardFill, RoomDressingPart::HazardEdge, HAZARD_EDGE_HEIGHT),
            };
            if !parts.has(field) {
                return BlockSkin::Untouched;
            }
            let skin = fill(field, Vec2::splat(SKIN_PERIOD), out);
            if parts.has(line) {
                edge_line_quads(owner, line, surface, others, height, out);
            }
            skin
        }
        TerrainSurfaceKind::OneWay => {
            if !parts.has(RoomDressingPart::OneWay) {
                return BlockSkin::Untouched;
            }
            let skin = fill(RoomDressingPart::OneWay, Vec2::new(SKIN_PERIOD, 16.0), out);
            let top_spans = open_edge_spans(surface, Edge::Top, others);
            lay_ornaments(owner, surface, others, &top_spans, keep_out, parts, out);
            skin
        }
        TerrainSurfaceKind::Solid => {
            if !parts.has(RoomDressingPart::Fill) {
                return BlockSkin::Untouched;
            }
            // A pillar is one thing, with its own light on its sides.
            let pillar_picture = parts.size(RoomDressingPart::Pillar).filter(|_| is_pillar(surface.size));
            let pillar = pillar_picture.is_some();
            let skin = if let Some(picture) = pillar_picture {
                pillar_quads(owner, surface, picture, out);
                BlockSkin::Laid
            } else {
                fill(RoomDressingPart::Fill, Vec2::splat(SKIN_PERIOD), out)
            };
            if let Some(picture) = parts.size(RoomDressingPart::SideTrim).filter(|_| !pillar) {
                lay_side_trim(owner, surface, others, keep_out, picture, out);
            } else if parts.has(RoomDressingPart::Side) && !pillar {
                let width = SIDE_WIDTH.min(surface.size.x);
                for edge in [Edge::Left, Edge::Right] {
                    let right = edge == Edge::Right;
                    let x = if right { max.x - width * 0.5 } else { min.x + width * 0.5 };
                    for (a, b) in open_edge_spans(surface, edge, others) {
                        for (y0, y1, oy) in anchored_pieces(a, b, SKIN_PERIOD) {
                            let mut quad = SkinQuad::at_scale(
                                owner,
                                RoomDressingPart::Side,
                                SkinLayer::Side,
                                Vec2::new(x, (y0 + y1) * 0.5),
                                Vec2::new(width, y1 - y0),
                                Vec2::new(0.0, oy),
                            );
                            quad.flip_x = right;
                            out.push(quad);
                        }
                    }
                }
            }
            if parts.has(RoomDressingPart::Under) {
                for (a, b) in open_edge_spans(surface, Edge::Bottom, others) {
                    for (x0, x1, ox) in anchored_pieces(a, b, SKIN_PERIOD) {
                        out.push(SkinQuad::at_scale(
                            owner,
                            RoomDressingPart::Under,
                            SkinLayer::Under,
                            Vec2::new((x0 + x1) * 0.5, max.y - UNDER_EDGE + UNDER_HEIGHT * 0.5),
                            Vec2::new(x1 - x0, UNDER_HEIGHT),
                            Vec2::new(ox, 0.0),
                        ));
                    }
                }
            }
            let top_spans = open_edge_spans(surface, Edge::Top, others);
            if parts.has(RoomDressingPart::Cap) {
                for &(a, b) in &top_spans {
                    for (x0, x1, ox) in anchored_pieces(a, b, SKIN_PERIOD) {
                        out.push(SkinQuad::at_scale(
                            owner,
                            RoomDressingPart::Cap,
                            SkinLayer::Cap,
                            // The top of the cap picture is `CAP_SURFACE` over
                            // the top of the block.
                            Vec2::new((x0 + x1) * 0.5, min.y - CAP_SURFACE + CAP_HEIGHT * 0.5),
                            Vec2::new(x1 - x0, CAP_HEIGHT),
                            Vec2::new(ox, 0.0),
                        ));
                    }
                }
            }
            lay_ornaments(owner, surface, others, &top_spans, keep_out, parts, out);
            if let Some(motif) = parts.size(RoomDressingPart::Motif).filter(|_| !pillar) {
                for centre in motifs_on(surface, motif, keep_out) {
                    out.push(SkinQuad::at_scale(owner, RoomDressingPart::Motif, SkinLayer::Motif, centre, motif, Vec2::ZERO));
                }
            }
            if parts.has(RoomDressingPart::Decor) {
                let cell = DECOR_CELL_PX as f32;
                let glow = parts.has(RoomDressingPart::DecorGlow);
                for &(a, b) in &top_spans {
                    for (x, variant) in decor_on_span(a, b, min.y, decor_spacing, keep_out) {
                        let texture = Rect::new(variant as f32 * cell, 0.0, (variant + 1) as f32 * cell, cell);
                        // It stands on the surface, one unit into the cap.
                        let centre = Vec2::new(x, min.y - DECOR_SIZE * 0.5 + 1.5);
                        let quad = |part, layer, side| SkinQuad {
                            owner,
                            part,
                            layer,
                            centre,
                            size: Vec2::splat(side),
                            texture,
                            turn: QuarterTurn::None,
                            flip_x: false,
                        };
                        out.push(quad(RoomDressingPart::Decor, SkinLayer::Decor, DECOR_SIZE));
                        // The pool of light of the thing: the same square of
                        // its own picture, larger, behind it. The square of a
                        // thing with no light is empty.
                        if glow {
                            out.push(quad(RoomDressingPart::DecorGlow, SkinLayer::DecorGlow, DECOR_SIZE * DECOR_GLOW_SCALE));
                        }
                    }
                }
            }
            skin
        }
    }
}

/// Place the side strip across the exposed edge. Cut it at openings.
fn lay_side_trim(
    owner: Entity,
    surface: &TerrainSurface,
    others: &[TerrainSurface],
    keep_out: Option<&TerrainKeepOut>,
    picture: Vec2,
    out: &mut Vec<SkinQuad>,
) {
    let overhang = picture.x * 0.5;
    let inset = overhang.min(surface.size.x * 0.5);
    let width = overhang + inset;
    for edge in [Edge::Left, Edge::Right] {
        let right = edge == Edge::Right;
        let (left, right_bound) = if right {
            (surface.max().x - inset, surface.max().x + overhang)
        } else {
            (surface.min.x - overhang, surface.min.x + inset)
        };
        for (start, end) in open_edge_spans(surface, edge, others) {
            let blocked = keep_out.into_iter().flat_map(|area| area.0.iter()).filter_map(|(min, max)| {
                (min.x < right_bound && max.x > left).then_some((min.y, max.y))
            });
            for (lo, hi) in open_spans(start, end, blocked) {
                for (y0, y1, offset) in anchored_pieces(lo, hi, picture.y) {
                    let mut quad = SkinQuad::at_scale(
                        owner, RoomDressingPart::SideTrim, SkinLayer::Side,
                        Vec2::new((left + right_bound) * 0.5, (y0 + y1) * 0.5),
                        Vec2::new(width, y1 - y0), Vec2::new(0.0, offset),
                    );
                    quad.flip_x = right;
                    out.push(quad);
                }
            }
        }
    }
}

// The structural roles ([`RoomDressingPart::ROLES`]): what a block has once
// for its shape, and not in a pattern that repeats. Each is laid at the size
// of its own picture. What is fixed here is which blocks have each, where it
// goes, and the proportions of a picture the game reads (where the ends of a
// bay of the underhang are, where the corner is in a ledge end), each as a
// fraction of the picture. A theme draws to those (the hub's are
// `terrain/ornaments.py` of the sprite renderer).

/// The right part of the pillar picture that a narrower pillar keeps at its
/// right side (its shaded edge), as a fraction of the picture's width.
const PILLAR_EDGE: f32 = 1.0 / 6.0;
/// Each end of a bay of the underhang, as a fraction of its picture's width.
/// The ends keep their size when the bay is longer or shorter.
const UNDERHANG_END: f32 = 0.12;
/// How far below the platform the middle of a bay of the underhang is, as a
/// fraction of its picture's height: a medallion hangs from it.
const UNDERHANG_CROWN: f32 = 0.125;
/// A bay this long or longer, as a fraction of the underhang picture's
/// width, can have a pendant.
const PENDANT_MIN_BAY: f32 = 110.0 / 150.0;
/// Where the corner of the block is in a square of the ledge end, as a
/// fraction of the square: the treatment reaches past the end of the block
/// and over its top.
const LEDGE_END_CORNER: Vec2 = Vec2::new(11.0 / 64.0, 8.0 / 52.0);
/// A block this wide or wider can have a ledge end, and is a platform when
/// it is [`PLATFORM_MAX_HEIGHT`] high or less.
const LEDGE_END_MIN_WIDTH: f32 = 96.0;
const PLATFORM_MAX_HEIGHT: f32 = 40.0;
/// The distance between two motifs on one face, and the least size of a
/// face that has one.
const MOTIF_PERIOD: f32 = 320.0;
const MOTIF_MIN_FACE: f32 = 150.0;
/// How far the edge of a motif stays inside its face: from each side, and
/// from the bottom (below the cap it stays 16 more).
const MOTIF_CLEARANCE: Vec2 = Vec2::new(24.0, 8.0);
/// The size of the motif as a medallion in a bay of the underhang, as a
/// fraction of its size on a wall.
const MEDALLION_SCALE: f32 = 0.5;

/// A strip of [`LEDGE_END_VARIANTS`] squares: the size of one.
fn square_of(strip: Vec2) -> Vec2 {
    Vec2::new(strip.x / LEDGE_END_VARIANTS as f32, strip.y)
}

fn is_pillar(size: Vec2) -> bool {
    size.x <= PILLAR_MAX_WIDTH && size.y > PILLAR_MIN_HEIGHT
}

fn is_platform(size: Vec2) -> bool {
    size.y <= PLATFORM_MAX_HEIGHT && size.x >= LEDGE_END_MIN_WIDTH
}

/// A number for a block, the same for each state of a two-state theme: the
/// ornaments of the two states are on the same blocks at the same places.
fn block_seed(surface: &TerrainSurface) -> u32 {
    (surface.min.x as i32 as u32).wrapping_mul(73_856_093) ^ ((surface.min.y + surface.size.y) as i32 as u32).wrapping_mul(19_349_663)
}

/// True when the rectangle `min..max` is clear of each thing of the play.
fn clear_of(keep_out: Option<&TerrainKeepOut>, min: Vec2, max: Vec2) -> bool {
    keep_out.is_none_or(|keep_out| !keep_out.0.iter().any(|(a, b)| a.x < max.x && b.x > min.x && a.y < max.y && b.y > min.y))
}

/// The quads of a pillar: the picture (`picture` in world units) from its
/// left side, and its shaded right edge at the right side of a pillar
/// narrower than the picture. It repeats down from the top of the block.
fn pillar_quads(owner: Entity, surface: &TerrainSurface, picture: Vec2, out: &mut Vec<SkinQuad>) {
    let (min, size) = (surface.min, surface.size);
    let edge = picture.x * PILLAR_EDGE;
    // (start in the picture, start in the block, width)
    let across: Vec<(f32, f32, f32)> = if size.x >= picture.x || size.x < edge * 2.0 {
        vec![(0.0, 0.0, size.x.min(picture.x))]
    } else {
        vec![(0.0, 0.0, size.x - edge), (picture.x - edge, size.x - edge, edge)]
    };
    for (y0, y1, oy) in anchored_pieces(0.0, size.y, picture.y) {
        for &(tx, x0, w) in &across {
            out.push(SkinQuad::at_scale(
                owner,
                RoomDressingPart::Pillar,
                SkinLayer::Fill,
                Vec2::new(min.x + x0 + w * 0.5, min.y + (y0 + y1) * 0.5),
                Vec2::new(w, y1 - y0),
                Vec2::new(tx, oy),
            ));
        }
    }
}

/// The square `variant` of a strip whose squares are `size`, as a quad.
fn strip_quad(owner: Entity, part: RoomDressingPart, layer: SkinLayer, centre: Vec2, size: Vec2, variant: u32, flip_x: bool) -> SkinQuad {
    let mut quad = SkinQuad::at_scale(owner, part, layer, centre, size, Vec2::new(variant as f32 * size.x, 0.0));
    quad.flip_x = flip_x;
    quad
}

/// The structural roles of one solid block or one-way platform: what hangs
/// below a platform, a pendant or a medallion in each long bay of it, and the
/// treatment of its open top corners with what trails below them.
fn lay_ornaments(
    owner: Entity,
    surface: &TerrainSurface,
    others: &[TerrainSurface],
    top_spans: &[(f32, f32)],
    keep_out: Option<&TerrainKeepOut>,
    parts: &impl SkinParts,
    out: &mut Vec<SkinQuad>,
) {
    let (min, max, size) = (surface.min, surface.max(), surface.size);
    let seed = block_seed(surface);
    // What hangs below a platform hangs from one whose whole underside is open.
    let bottom = open_edge_spans(surface, Edge::Bottom, others);
    let open_below = matches!(bottom.as_slice(), [(a, b)] if *a <= min.x + CONTACT && *b >= max.x - CONTACT);
    let platform = is_platform(size) && open_below;
    if let Some(underhang) = parts.size(RoomDressingPart::Underhang).filter(|_| platform) {
        let bays = (size.x / underhang.x).round().max(1.0);
        let bay = size.x / bays;
        let y = max.y + underhang.y * 0.5;
        let end = underhang.x * UNDERHANG_END;
        let middle = underhang.x - end * 2.0;
        for i in 0..bays as u32 {
            let x0 = min.x + i as f32 * bay;
            // (start in the picture, width in the picture, start in the bay,
            // width in the bay)
            for (tx, tw, bx, bw) in [
                (0.0, end, 0.0, end),
                (end, middle, end, bay - end * 2.0),
                (underhang.x - end, end, bay - end, end),
            ] {
                let mut quad = SkinQuad::at_scale(
                    owner,
                    RoomDressingPart::Underhang,
                    SkinLayer::Underhang,
                    Vec2::new(x0 + bx + bw * 0.5, y),
                    Vec2::new(tw, underhang.y),
                    Vec2::new(tx, 0.0),
                );
                quad.size.x = bw;
                out.push(quad);
            }
            if bay < underhang.x * PENDANT_MIN_BAY {
                continue;
            }
            let pendant = dice(seed.wrapping_add(i.wrapping_mul(2_654_435_761)).wrapping_add(660)) < 0.55;
            match (pendant, parts.size(RoomDressingPart::Pendant), parts.size(RoomDressingPart::Motif)) {
                (true, Some(picture), _) => {
                    let centre = Vec2::new(x0 + bay * 0.5, max.y + picture.y * 0.5);
                    out.push(SkinQuad::at_scale(owner, RoomDressingPart::Pendant, SkinLayer::Pendant, centre, picture, Vec2::ZERO));
                }
                (false, _, Some(motif)) => {
                    // A bay with no pendant has the motif as a medallion,
                    // hung from the middle of the bay.
                    let size = motif * MEDALLION_SCALE;
                    let centre = Vec2::new(x0 + bay * 0.5, max.y + underhang.y * UNDERHANG_CROWN + size.y * 0.5);
                    let mut quad = SkinQuad::at_scale(owner, RoomDressingPart::Motif, SkinLayer::Pendant, centre, motif, Vec2::ZERO);
                    quad.size = size;
                    out.push(quad);
                }
                _ => {}
            }
        }
    }
    let Some(ledge_end) = parts.size(RoomDressingPart::LedgeEnd).map(square_of) else {
        return;
    };
    if size.x < LEDGE_END_MIN_WIDTH {
        return;
    }
    let corner_in_square = ledge_end * LEDGE_END_CORNER;
    let left_open = open_edge_spans(surface, Edge::Left, others);
    let right_open = open_edge_spans(surface, Edge::Right, others);
    for right in [false, true] {
        if dice(seed.wrapping_add(700 + right as u32 * 13)) >= 0.55 {
            continue;
        }
        // The corner is open: the top at that end, and the side at its top.
        let reach = ledge_end.x - corner_in_square.x;
        let top_open = top_spans.iter().any(|&(a, b)| if right { b >= max.x - CONTACT && b - a >= reach } else { a <= min.x + CONTACT && b - a >= reach });
        let side_open = (if right { &right_open } else { &left_open }).first().is_some_and(|&(a, _)| a <= min.y + CONTACT);
        if !top_open || !side_open {
            continue;
        }
        let variant = ((dice(seed.wrapping_add(701 + right as u32 * 13)) * LEDGE_END_VARIANTS as f32) as u32).min(LEDGE_END_VARIANTS - 1);
        let from_corner = ledge_end * 0.5 - corner_in_square;
        let corner = Vec2::new(if right { max.x } else { min.x }, min.y);
        let centre = corner + Vec2::new(if right { -from_corner.x } else { from_corner.x }, from_corner.y);
        if !clear_of(keep_out, centre - ledge_end * 0.5, centre + ledge_end * 0.5) {
            continue;
        }
        out.push(strip_quad(owner, RoomDressingPart::LedgeEnd, SkinLayer::LedgeEnd, centre, ledge_end, variant, right));
        if let Some(trailing) = parts.size(RoomDressingPart::Trailing).map(square_of).filter(|_| platform) {
            let x = if right { max.x - trailing.x * 0.5 } else { min.x + trailing.x * 0.5 };
            let centre = Vec2::new(x, max.y + trailing.y * 0.5);
            out.push(strip_quad(owner, RoomDressingPart::Trailing, SkinLayer::Trailing, centre, trailing, variant, right));
        }
    }
}

/// The middles of the motifs (each `motif` in world units) on the face of a
/// large solid block: one each [`MOTIF_PERIOD`] from the middle of the face,
/// each whole on the face, below its cap, and clear of each thing of the
/// play.
fn motifs_on(surface: &TerrainSurface, motif: Vec2, keep_out: Option<&TerrainKeepOut>) -> Vec<Vec2> {
    let (min, size) = (surface.min, surface.size);
    if size.x < MOTIF_MIN_FACE || size.y < MOTIF_MIN_FACE {
        return Vec::new();
    }
    let margin = motif * 0.5 + MOTIF_CLEARANCE;
    let along = |length: f32, margin_lo: f32, margin_hi: f32| {
        let reach = ((length * 0.5) / MOTIF_PERIOD).ceil() as i32;
        (-reach..=reach)
            .map(move |k| length * 0.5 + k as f32 * MOTIF_PERIOD)
            .filter(move |at| *at >= margin_lo && *at <= length - margin_hi)
    };
    let mut out = Vec::new();
    for x in along(size.x, margin.x, margin.x) {
        for y in along(size.y, margin.y + 16.0, margin.y) {
            let centre = min + Vec2::new(x, y);
            if clear_of(keep_out, centre - motif * 0.5, centre + motif * 0.5) {
                out.push(centre);
            }
        }
    }
    out
}

/// The blocks of a room, found by place: the blocks near a block are the
/// ones whose edges it can be in contact with.
struct NearBlocks {
    cells: bevy::platform::collections::HashMap<(i32, i32), Vec<usize>>,
}

impl NearBlocks {
    const CELL: f32 = SKIN_PERIOD;

    fn cells_of(min: Vec2, max: Vec2) -> impl Iterator<Item = (i32, i32)> {
        let lo = ((min - Vec2::splat(CONTACT)) / Self::CELL).floor();
        let hi = ((max + Vec2::splat(CONTACT)) / Self::CELL).floor();
        (lo.x as i32..=hi.x as i32).flat_map(move |x| (lo.y as i32..=hi.y as i32).map(move |y| (x, y)))
    }

    fn new(surfaces: &[TerrainSurface]) -> Self {
        let mut cells: bevy::platform::collections::HashMap<(i32, i32), Vec<usize>> = bevy::platform::collections::HashMap::new();
        for (index, surface) in surfaces.iter().enumerate() {
            for cell in Self::cells_of(surface.min, surface.max()) {
                cells.entry(cell).or_default().push(index);
            }
        }
        Self { cells }
    }

    /// The blocks that touch or overlap `surface`'s box grown by the contact
    /// distance, into `out` (cleared first), each one time.
    fn near(&self, surface: &TerrainSurface, surfaces: &[TerrainSurface], indices: &mut Vec<usize>, out: &mut Vec<TerrainSurface>) {
        indices.clear();
        for cell in Self::cells_of(surface.min, surface.max()) {
            if let Some(found) = self.cells.get(&cell) {
                indices.extend_from_slice(found);
            }
        }
        indices.sort_unstable();
        indices.dedup();
        out.clear();
        out.extend(indices.iter().map(|&index| surfaces[index]));
    }
}

/// Lay the skin of a whole room: each block's [`BlockSkin`], in the order
/// of `blocks`, and every quad. A block with art of its own (`with_art`)
/// lays no skin, but it still covers the edges of the blocks next to it.
pub fn lay_room_skin(
    blocks: &[(Entity, TerrainSurface, bool)],
    keep_out: Option<&TerrainKeepOut>,
    decor_spacing: f32,
    parts: &impl SkinParts,
) -> (Vec<BlockSkin>, Vec<SkinQuad>) {
    let surfaces: Vec<TerrainSurface> = blocks.iter().map(|(_, surface, _)| *surface).collect();
    let index = NearBlocks::new(&surfaces);
    let (mut indices, mut near) = (Vec::new(), Vec::new());
    let mut quads = Vec::new();
    let skins: Vec<BlockSkin> = blocks
        .iter()
        .map(|(owner, surface, with_art)| {
            if *with_art {
                return BlockSkin::Untouched;
            }
            index.near(surface, &surfaces, &mut indices, &mut near);
            lay_block_skin(*owner, surface, &near, keep_out, decor_spacing, parts, &mut quads)
        })
        .collect();
    if let Some(strip) = parts.size(RoomDressingPart::Buried) {
        lay_buried(blocks, &skins, &surfaces, &index, keep_out, strip, &mut quads);
    }
    (skins, quads)
}

/// The distance between two places in the ground that can have something
/// buried, and how many of them have it.
const BURIED_PITCH: Vec2 = Vec2::new(100.0, 78.0);
const BURIED_SHARE: f32 = 0.8;
/// How much ground there is on each side of a buried thing. The top has more:
/// the line that a player walks stays clear.
const BURIED_CLEARANCE: Vec2 = Vec2::new(6.0, 6.0);
const BURIED_BELOW_TOP: f32 = 22.0;

/// Put the buried things of the theme (`strip` is their picture, in world
/// units) in the ground of a room. A thing can lie across the join of two
/// blocks, so its place is found in the room and not in a block. It lies whole
/// in ground that draws the fill, and clear of each thing of the play.
fn lay_buried(
    blocks: &[(Entity, TerrainSurface, bool)],
    skins: &[BlockSkin],
    surfaces: &[TerrainSurface],
    index: &NearBlocks,
    keep_out: Option<&TerrainKeepOut>,
    strip: Vec2,
    out: &mut Vec<SkinQuad>,
) {
    let size = Vec2::new(strip.x / BURIED_VARIANTS as f32, strip.y);
    let ground = |at: usize| {
        surfaces[at].kind == TerrainSurfaceKind::Solid
            && matches!(skins[at], BlockSkin::Laid | BlockSkin::OwnFill(RoomDressingPart::Fill))
            && !is_pillar(surfaces[at].size)
    };
    let inside = |at: usize, point: Vec2| surfaces[at].min.cmple(point).all() && point.cmple(surfaces[at].max()).all();
    let places: std::collections::BTreeSet<(i32, i32)> = (0..surfaces.len())
        .filter(|&at| ground(at))
        .flat_map(|at| {
            let lo = (surfaces[at].min / BURIED_PITCH).floor();
            let hi = (surfaces[at].max() / BURIED_PITCH).floor();
            (lo.x as i32..=hi.x as i32).flat_map(move |x| (lo.y as i32..=hi.y as i32).map(move |y| (x, y)))
        })
        .collect();
    for (x, y) in places {
        let seed = (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663);
        let roll = |salt: u32| dice(seed.wrapping_add(salt.wrapping_mul(2_654_435_761)));
        if roll(1) > BURIED_SHARE {
            continue;
        }
        let centre = (Vec2::new(x as f32, y as f32) + Vec2::new(0.25 + 0.5 * roll(2), 0.25 + 0.5 * roll(3))) * BURIED_PITCH;
        let (min, max) = (centre - size * 0.5, centre + size * 0.5);
        if !clear_of(keep_out, min, max) {
            continue;
        }
        let (from, to) = (min - Vec2::new(BURIED_CLEARANCE.x, BURIED_BELOW_TOP), max + BURIED_CLEARANCE);
        let near: std::collections::BTreeSet<usize> =
            NearBlocks::cells_of(from, to).filter_map(|cell| index.cells.get(&cell)).flatten().copied().filter(|&at| ground(at)).collect();
        // One block that holds all of the place has no hole in it. This is most
        // places of a large mass, and the pass runs for the whole room each
        // time a block with a skin goes or comes.
        let held = near.iter().any(|&at| inside(at, from) && inside(at, to));
        // A step of half the smallest block (16) sees each hole. The block of
        // one point is mostly the block of the next.
        let steps = ((to - from) / 8.0).ceil();
        let mut last = near.first().copied();
        let whole = held || (0..=steps.x as i32).all(|i| {
            (0..=steps.y as i32).all(|j| {
                let point = from + (to - from) * Vec2::new(i as f32 / steps.x, j as f32 / steps.y);
                if !last.is_some_and(|at| inside(at, point)) {
                    last = near.iter().copied().find(|&at| inside(at, point));
                }
                last.is_some()
            })
        });
        let Some(&owner) = near.iter().find(|&&at| whole && inside(at, centre)) else { continue };
        let variant = ((roll(4) * BURIED_VARIANTS as f32) as u32).min(BURIED_VARIANTS - 1);
        let mut quad = SkinQuad::at_scale(
            blocks[owner].0,
            RoomDressingPart::Buried,
            SkinLayer::Buried,
            centre,
            size,
            Vec2::new(variant as f32 * size.x, 0.0),
        );
        quad.flip_x = roll(5) < 0.5;
        out.push(quad);
    }
}

/// The side of the square of the room one mesh of its skin covers, in world
/// units: a whole number of [`SKIN_PERIOD`]s. A block that changes rebuilds
/// only the meshes its quads are in.
pub const SKIN_CHUNK: f32 = SKIN_PERIOD * 8.0;

/// One mesh of a room's skin: the quads of one picture and one layer whose
/// centres are in one chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct SkinChunkKey {
    cell: (i32, i32),
    layer: SkinLayer,
    part: u8,
}

struct SkinChunk {
    entity: Entity,
    mesh: Handle<Mesh>,
    /// A number for its quads: a chunk whose number is the same is not built
    /// again.
    stamp: u64,
}

/// The skin of a room, drawn as a few meshes and not as an entity for each
/// piece of each block. One for each room whose metadata names a theme, on
/// the room's terrain entity (with its [`TerrainKeepOut`]); the meshes are its
/// children, so they go with the room and its view layers.
#[derive(Component)]
pub struct RoomTerrain {
    /// The theme whose pictures this terrain lays.
    pub theme: ParallaxTheme,
    /// The theme of the blocks it is laid on: [`Self::theme`], or for the
    /// second state of a two-state theme (`ParallaxTheme::corrupted`) the
    /// theme the room names. Only the terrain of the room's own theme owns
    /// the blocks' sprites; the other is laid over the same blocks.
    pub blocks_of: ParallaxTheme,
    /// The size of the room, which places it in the frame of the room's
    /// visuals.
    pub world_size: Vec2,
    /// What the room says of the scattered decor.
    scatter_decor: Option<bool>,
    /// The blocks or the art of the room changed: lay its skin again.
    dirty: bool,
    /// The pictures its last try had no size for. It is not tried again before
    /// they are loaded: a try lays the whole room.
    waiting_for: Vec<RoomDressingPart>,
    owners: bevy::platform::collections::HashSet<Entity>,
    quads: Vec<SkinQuad>,
    chunks: std::collections::BTreeMap<SkinChunkKey, SkinChunk>,
    materials: bevy::platform::collections::HashMap<RoomDressingPart, Handle<ColorMaterial>>,
}

impl RoomTerrain {
    pub fn new(theme: ParallaxTheme, world_size: Vec2) -> Self {
        Self::state_of(theme, theme, world_size)
    }

    /// The terrain that lays the pictures of `theme` on the blocks of
    /// `blocks_of`.
    pub fn state_of(blocks_of: ParallaxTheme, theme: ParallaxTheme, world_size: Vec2) -> Self {
        Self {
            theme,
            blocks_of,
            world_size,
            scatter_decor: None,
            dirty: true,
            waiting_for: Vec::new(),
            owners: Default::default(),
            quads: Vec::new(),
            chunks: Default::default(),
            materials: Default::default(),
        }
    }

    /// The room's own word on the scattered decor
    /// (`RoomVisualProfile::scatter_decor`).
    pub fn scattering(mut self, scatter_decor: Option<bool>) -> Self {
        self.scatter_decor = scatter_decor;
        self
    }

    /// The quads of the block visual `owner` that the skin of the room has
    /// now.
    pub fn quads_of(&self, owner: Entity) -> impl Iterator<Item = &SkinQuad> {
        self.quads.iter().filter(move |quad| quad.owner == owner)
    }

    /// Whether its skin is laid on the blocks it has now.
    pub fn is_laid(&self) -> bool {
        !self.dirty
    }

    /// How many meshes draw the skin of the room.
    pub fn mesh_count(&self) -> usize {
        self.chunks.len()
    }

    /// Whether this terrain owns the sprites of its blocks.
    fn owns_blocks(&self) -> bool {
        self.blocks_of == self.theme
    }
}

/// A mesh of the skin of a room: a child of its [`RoomTerrain`].
#[derive(Component, Clone, Copy, Debug)]
pub struct TerrainSkinMesh {
    /// The theme whose pictures it shows.
    pub theme: ParallaxTheme,
    /// The middle of its square of the room ([`SKIN_CHUNK`]), in the
    /// coordinates of its room (y is down). A look that shows one state of a
    /// two-state theme in each part of a room decides by it.
    pub centre: Vec2,
}

/// The middle of the square of the room of `key`.
fn chunk_centre(key: &SkinChunkKey) -> Vec2 {
    (Vec2::new(key.cell.0 as f32, key.cell.1 as f32) + Vec2::splat(0.5)) * SKIN_CHUNK
}

fn chunk_key(quad: &SkinQuad) -> SkinChunkKey {
    let cell = (quad.centre / SKIN_CHUNK).floor();
    SkinChunkKey { cell: (cell.x as i32, cell.y as i32), layer: quad.layer, part: quad.part as u8 }
}

fn chunk_stamp<'a>(quads: impl Iterator<Item = &'a SkinQuad>, image_size: Vec2) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    // The UVs are each quad's rectangle over the size of its picture.
    image_size.x.to_bits().hash(&mut hasher);
    image_size.y.to_bits().hash(&mut hasher);
    for quad in quads {
        for value in [quad.centre.x, quad.centre.y, quad.size.x, quad.size.y, quad.texture.min.x, quad.texture.min.y, quad.texture.max.x, quad.texture.max.y] {
            value.to_bits().hash(&mut hasher);
        }
        quad.turn.hash(&mut hasher);
        quad.flip_x.hash(&mut hasher);
    }
    hasher.finish()
}

/// The mesh of `quads` of one picture of `image_size` pixels, in the frame of
/// the visuals of a room of `world_size` (its middle is the origin, y up).
fn skin_mesh<'a>(quads: impl Iterator<Item = &'a SkinQuad>, world_size: Vec2, image_size: Vec2) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for quad in quads {
        let centre = Vec2::new(quad.centre.x - world_size.x * 0.5, world_size.y * 0.5 - quad.centre.y);
        let half = quad.size * 0.5;
        let (mut u0, mut u1) = (quad.texture.min.x / image_size.x, quad.texture.max.x / image_size.x);
        let (v0, v1) = (quad.texture.min.y / image_size.y, quad.texture.max.y / image_size.y);
        if quad.flip_x {
            std::mem::swap(&mut u0, &mut u1);
        }
        let base = positions.len() as u32;
        // The corners of the picture, from its top left, y up.
        for (corner, uv) in [
            (Vec2::new(-half.x, half.y), [u0, v0]),
            (Vec2::new(half.x, half.y), [u1, v0]),
            (Vec2::new(half.x, -half.y), [u1, v1]),
            (Vec2::new(-half.x, -half.y), [u0, v1]),
        ] {
            let at = centre + quad.turn.apply(corner);
            positions.push([at.x, at.y, 0.0]);
            uvs.push(uv);
        }
        indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Keep the skin of each room in step with its blocks.
///
/// A room lays its skin when its theme's skin has been asked for (the room's
/// loader does that with the parallax of the theme) and the pictures are
/// loaded, and again when a block of it comes, goes (a broken brick), or gets
/// or loses art of its own: the edges of the blocks next to a block that went are open
/// now, and they get their trims. Only the meshes whose quads changed are
/// built again. It runs after `apply_entity_art`: a block with art of its own
/// keeps it.
#[allow(clippy::too_many_arguments)]
pub fn lay_room_terrain(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    images: Res<Assets<Image>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<ColorMaterial>>>,
    density: Option<Res<TerrainDecorDensity>>,
    mut image_events: MessageReader<AssetEvent<Image>>,
    mut rooms: Query<(Entity, &mut RoomTerrain, Ref<TerrainKeepOut>, Option<&InRoomInstance>)>,
    slopes: Query<&SlopedGround>,
    // A block that comes, or one whose rectangle, kind or theme is written.
    added: Query<Option<&InRoomInstance>, Changed<TerrainSurface>>,
    arted: Query<Option<&InRoomInstance>, (With<TerrainSurface>, Added<EntityArt>)>,
    mut removed: RemovedComponents<TerrainSurface>,
    // A block whose art goes is skinned again: its own sprite is still the
    // art's until the skin writes it.
    mut unarted: RemovedComponents<EntityArt>,
    mut blocks: Query<(
        Entity,
        &TerrainSurface,
        WorldSpriteRaster,
        Option<&InRoomInstance>,
        Has<EntityArt>,
        Has<TerrainSkinned>,
        Option<&BoundEntitySprite>,
        Option<&SkinTookSprite>,
    )>,
) {
    let stamp = |room: Option<&InRoomInstance>| room.map(|room| room.0);
    for room in added.iter().chain(arted.iter()) {
        let room = stamp(room);
        for (_, mut terrain, _, at) in &mut rooms {
            if stamp(at) == room && !terrain.dirty {
                terrain.dirty = true;
            }
        }
    }
    for gone in removed.read().chain(unarted.read()) {
        for (_, mut terrain, ..) in &mut rooms {
            if terrain.owners.contains(&gone) {
                terrain.dirty = true;
            }
        }
    }
    // A picture written in place can have another size, and the UVs are
    // over its size.
    let pictures_changed: Vec<AssetId<Image>> = image_events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    let density_changed = density.as_ref().is_some_and(|density| density.is_changed());
    let (Some(assets), Some(mut meshes), Some(mut materials)) = (assets, meshes, materials) else {
        return;
    };
    let skins = &assets.room_dressing;
    let density = density.map(|density| *density).unwrap_or_default();
    for (root, mut terrain, keep_out, at) in &mut rooms {
        let theme = terrain.theme;
        // A part whose picture is another handle now (a reload, a quality
        // change) draws the new one; one written in place is laid again.
        let mut pictures_moved = false;
        for (part, material) in &terrain.materials {
            let wanted = skins.get(theme, *part);
            if wanted.is_some_and(|handle| pictures_changed.contains(&handle.id())) {
                pictures_moved = true;
            }
            if materials.get(material).is_some_and(|drawn| drawn.texture.as_ref() != wanted) {
                if let Some(mut drawn) = materials.get_mut(material) {
                    drawn.texture = wanted.cloned();
                }
                pictures_moved = true;
            }
        }
        if (pictures_moved || density_changed || keep_out.is_changed()) && !terrain.dirty {
            terrain.dirty = true;
        }
        if !terrain.dirty || !skins.attempted(terrain.theme) {
            continue;
        }
        let loaded = |part: &RoomDressingPart| skins.get(theme, *part).is_none_or(|handle| images.contains(handle));
        if !terrain.waiting_for.iter().all(loaded) {
            continue;
        }
        let room = stamp(at);
        let laid: Vec<(Entity, TerrainSurface, bool)> = blocks
            .iter()
            .filter(|(_, _, _, block_room, ..)| stamp(*block_room) == room)
            .map(|(entity, surface, _, _, with_art, ..)| {
                // Ground of another look (`LookZoneSpec`) is not this skin's to
                // draw, and the ground goes on into it: no trim between them.
                (entity, *surface, with_art || surface.theme != terrain.blocks_of)
            })
            .collect();
        // Each structural role is laid at the size of its picture: a room
        // whose role pictures are not here yet waits.
        let mut role_sizes: bevy::platform::collections::HashMap<RoomDressingPart, Vec2> = bevy::platform::collections::HashMap::new();
        let mut roles_waiting = false;
        for &part in RoomDressingPart::ROLES {
            if let Some(handle) = skins.get(theme, part) {
                match images.get(handle) {
                    Some(image) => {
                        role_sizes.insert(part, image.size().as_vec2() / SKIN_PX_PER_UNIT);
                    }
                    None => roles_waiting = true,
                }
            }
        }
        if roles_waiting {
            continue;
        }
        // A part that is not a role is not laid by its size.
        let parts = |part| skins.get(theme, part).map(|_| role_sizes.get(&part).copied().unwrap_or(Vec2::ZERO));
        let mut ground = laid.clone();
        if let Ok(slopes) = slopes.get(root) {
            let blocks: Vec<TerrainSurface> = laid.iter().map(|(_, surface, _)| *surface).collect();
            let earth = blocks.iter().flat_map(|block| slopes.beside(block).chain(slopes.over(block, &blocks)));
            ground.extend(earth.map(|earth| (root, earth, true)));
        }
        let (block_skins, quads) = lay_room_skin(&ground, Some(&*keep_out), density.spacing_in(terrain.scatter_decor), &parts);
        // Each picture the quads show must be loaded: its size places the
        // quads in it. A room whose pictures are not here yet waits.
        let mut sizes: bevy::platform::collections::HashMap<RoomDressingPart, Vec2> = bevy::platform::collections::HashMap::new();
        let mut waiting: Vec<RoomDressingPart> = Vec::new();
        for quad in &quads {
            if sizes.contains_key(&quad.part) || waiting.contains(&quad.part) {
                continue;
            }
            match skins.get(theme, quad.part).and_then(|handle| images.get(handle)) {
                Some(image) => {
                    sizes.insert(quad.part, image.size().as_vec2());
                }
                None => waiting.push(quad.part),
            }
        }
        terrain.waiting_for = waiting;
        if !terrain.waiting_for.is_empty() {
            continue;
        }
        // Each block's own sprite: nothing where its quads draw it, the
        // repeated fill where it is too large for quads.
        let owns_blocks = terrain.owns_blocks();
        for ((entity, surface, with_art), skin) in laid.iter().zip(&block_skins).filter(|_| owns_blocks) {
            // A block with art of its own keeps its sprite as the art made it.
            if *with_art {
                continue;
            }
            let Ok((_, _, mut raster, _, _, skinned, bound, took)) = blocks.get_mut(*entity) else {
                continue;
            };
            if !skinned {
                commands.entity(*entity).try_insert(TerrainSkinned);
            }
            // Save the block's own raster while the skin draws the block.
            raster.edit(|sprite| {
                match (skin, took) {
                    (BlockSkin::Untouched, Some(took)) => {
                        let mut own = took.sprite.clone();
                        if own.custom_size.is_some() {
                            own.custom_size = Some(surface.size);
                        }
                        // A quality change while the skin drew it moved the tile.
                        if let Some(bound) = took.bound {
                            if let Some(handle) = assets.entities.get(bound.key) {
                                own.image = handle.clone();
                            }
                            commands.entity(*entity).try_insert(bound);
                        }
                        **sprite = own;
                        commands.entity(*entity).try_remove::<SkinTookSprite>();
                    }
                    (BlockSkin::Laid | BlockSkin::OwnFill(_), None) => {
                        commands.entity(*entity).try_insert(SkinTookSprite { sprite: sprite.clone(), bound: bound.copied() });
                    }
                    _ => {}
                }
                match skin {
                    BlockSkin::Untouched => {}
                    BlockSkin::Laid => {
                        // The quality refresh rebinds a `BoundEntitySprite` to the
                        // tile of its kind, which would put it back.
                        commands.entity(*entity).try_remove::<BoundEntitySprite>();
                        if sprite.color != Color::NONE || sprite.image != Handle::default() {
                            **sprite = Sprite::from_color(Color::NONE, surface.size);
                        }
                    }
                    BlockSkin::OwnFill(part) => {
                        commands.entity(*entity).try_remove::<BoundEntitySprite>();
                        // The fill is its picture, its size and its tiles: a
                        // block that grows keeps its picture and needs the rest.
                        if let Some(image) = skins.get(theme, *part) {
                            let fill = repeated(image.clone(), surface.size);
                            if sprite.image != fill.image || sprite.custom_size != fill.custom_size || sprite.image_mode != fill.image_mode {
                                **sprite = fill;
                            }
                        }
                    }
                }
            });
        }
        // The meshes: build those whose quads changed, and drop those with
        // none left.
        let mut groups: std::collections::BTreeMap<SkinChunkKey, Vec<usize>> = std::collections::BTreeMap::new();
        for (index, quad) in quads.iter().enumerate() {
            groups.entry(chunk_key(quad)).or_default().push(index);
        }
        let terrain = &mut *terrain;
        let gone: Vec<SkinChunkKey> = terrain.chunks.keys().filter(|key| !groups.contains_key(key)).copied().collect();
        for key in gone {
            if let Some(chunk) = terrain.chunks.remove(&key) {
                commands.entity(chunk.entity).try_despawn();
            }
        }
        for (key, members) in &groups {
            let part = quads[members[0]].part;
            let chunk_stamp = chunk_stamp(members.iter().map(|&index| &quads[index]), sizes[&part]);
            if terrain.chunks.get(key).is_some_and(|chunk| chunk.stamp == chunk_stamp) {
                continue;
            }
            let mesh = skin_mesh(members.iter().map(|&index| &quads[index]), terrain.world_size, sizes[&part]);
            match terrain.chunks.get_mut(key) {
                Some(chunk) => {
                    // The same asset, built again: nothing else holds it.
                    let _ = meshes.insert(&chunk.mesh, mesh);
                    chunk.stamp = chunk_stamp;
                }
                None => {
                    let material = terrain
                        .materials
                        .entry(part)
                        .or_insert_with(|| {
                            materials.add(ColorMaterial {
                                texture: skins.get(theme, part).cloned(),
                                // A skin picture has clear parts (a shade, a
                                // pool of light). `from_color` of an opaque
                                // colour would draw them opaque.
                                alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
                                ..ColorMaterial::from_color(Color::WHITE)
                            })
                        })
                        .clone();
                    let handle = meshes.add(mesh);
                    let entity = commands
                        .spawn((
                            PreparedPlanarMesh { mesh: handle.clone(), material },
                            Transform::from_xyz(0.0, 0.0, key.layer.z()),
                            TerrainSkinMesh { theme, centre: chunk_centre(key) },
                            Name::new("Terrain skin mesh"),
                            ChildOf(root),
                        ))
                        .id();
                    terrain.chunks.insert(*key, SkinChunk { entity, mesh: handle, stamp: chunk_stamp });
                }
            }
        }
        terrain.owners = laid.iter().map(|(entity, ..)| *entity).collect();
        terrain.quads = quads;
        terrain.dirty = false;
    }
}

/// What a fixture of a room is to the art of its theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThemedFixtureKind {
    Ladder,
    WaterClear,
    WaterMurky,
    /// The surface strip. Depth is the height of the authored water body.
    WaterSurface { murky: bool, depth: f32 },
    /// Opaque scenery between parallax and water, bounded by the water volume.
    WaterBackdrop,
    /// An upright of a built structure: its picture repeats down it and is
    /// as wide as it is.
    StructurePost,
    /// A beam of a built structure: its picture repeats along it and is as
    /// high as it is.
    StructureBeam,
    /// A railing of a built structure, as a beam is.
    StructureRail,
}

/// A fixture visual of a room that names a theme (a ladder, a body of water,
/// the line of its surface): it is drawn as a flat colour until the art of
/// the theme takes its place. `min` and `size` are its rectangle in the
/// coordinates of its room (y is down).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ThemedFixture {
    pub theme: ParallaxTheme,
    pub kind: ThemedFixtureKind,
    pub min: Vec2,
    pub size: Vec2,
}

/// The height of the surface picture of water, and how far below its top the
/// line of the water is (`terrain/fixtures.py`).
const WATER_SURFACE_HEIGHT: f32 = 8.0;
const WATER_SURFACE_LINE: f32 = 2.6;

// Shared atlas layout: terrain/liquid_motion.py. Keep the guards outside
// each sprite rectangle so linear sampling does not read the next frame.
const LIQUID_PERIOD: f32 = 128.0;
const LIQUID_BODY_HEIGHT: f32 = 64.0;
const LIQUID_SURFACE_HEIGHT: f32 = 16.0;
const LIQUID_SURFACE_LINE: f32 = 5.0;
const LIQUID_FRAMES: usize = 16;
const LIQUID_COLUMNS: usize = 2;
const LIQUID_GUARD: u32 = 1;
const LIQUID_FRAME_MILLIS: u128 = 100;

fn liquid_tile_px(surface: bool) -> UVec2 {
    (Vec2::new(LIQUID_PERIOD, if surface { LIQUID_SURFACE_HEIGHT } else { LIQUID_BODY_HEIGHT })
        * SKIN_PX_PER_UNIT).as_uvec2()
}

fn liquid_atlas_size(tile: UVec2) -> UVec2 {
    (tile + UVec2::splat(2 * LIQUID_GUARD)) * UVec2::new(LIQUID_COLUMNS as u32, (LIQUID_FRAMES / LIQUID_COLUMNS) as u32)
}

fn liquid_frame_rect(rect: Rect, tile: UVec2, frame: usize) -> Rect {
    let cell = UVec2::new((frame % LIQUID_COLUMNS) as u32, (frame / LIQUID_COLUMNS) as u32);
    let offset = (cell * (tile + UVec2::splat(2 * LIQUID_GUARD)) + UVec2::splat(LIQUID_GUARD)).as_vec2();
    Rect::from_corners(rect.min + offset, rect.max + offset)
}

fn liquid_frame(time: Option<&Time>) -> usize {
    time.map_or(0, |time| (time.elapsed().as_millis() / LIQUID_FRAME_MILLIS % LIQUID_FRAMES as u128) as usize)
}

/// Each piece keeps its crop relative to the tile, not to an atlas frame.
/// All pieces use the same presentation clock, including those in portal views.
#[derive(Component, Clone, Copy, Debug)]
pub struct LiquidFixtureMotion {
    rect: Rect,
    tile: UVec2,
    frame: usize,
}

pub(crate) fn animate_liquid_fixtures(
    time: Option<Res<Time>>,
    mut pieces: Query<(&mut PreparedSpriteFrame, Option<&mut Sprite>, &mut LiquidFixtureMotion)>,
) {
    let frame = liquid_frame(time.as_deref());
    for (mut art, sprite, mut motion) in &mut pieces {
        if motion.frame != frame {
            art.raster.rect = Some(liquid_frame_rect(motion.rect, motion.tile, frame));
            if let Some(mut sprite) = sprite {
                sprite.rect = art.raster.rect;
            }
            motion.frame = frame;
        }
    }
}

fn liquid_motion_parts(kind: ThemedFixtureKind) -> Option<(RoomDressingPart, RoomDressingPart, bool)> {
    use RoomDressingPart as P;
    match kind {
        ThemedFixtureKind::WaterClear => Some((P::WaterClearMotion, P::WaterSurfaceMotion, false)),
        ThemedFixtureKind::WaterMurky => Some((P::WaterMurkyMotion, P::WaterMurkySurfaceMotion, false)),
        ThemedFixtureKind::WaterSurface { murky: false, .. } => Some((P::WaterClearMotion, P::WaterSurfaceMotion, true)),
        ThemedFixtureKind::WaterSurface { murky: true, .. } => Some((P::WaterMurkyMotion, P::WaterMurkySurfaceMotion, true)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LiquidMotionState { Static, Loading, Ready }

// Select the pair together. A missing or invalid atlas must not leave half
// of a volume on the animated path and half on the static path.
fn liquid_motion_state(
    assets: &GameAssets, images: Option<&Assets<Image>>, server: Option<&AssetServer>,
    theme: ParallaxTheme, body: RoomDressingPart, surface: RoomDressingPart,
) -> LiquidMotionState {
    let mut loading = false;
    for (part, is_surface) in [(body, false), (surface, true)] {
        let Some(handle) = assets.room_dressing.get(theme, part) else { return LiquidMotionState::Static; };
        if let Some(image) = images.and_then(|images| images.get(handle)) {
            if image.size() != liquid_atlas_size(liquid_tile_px(is_surface)) {
                return LiquidMotionState::Static;
            }
        } else if server.is_some_and(|server| matches!(server.get_load_state(handle.id()), Some(bevy::asset::LoadState::Loading | bevy::asset::LoadState::NotLoaded | bevy::asset::LoadState::Loaded))) {
            loading = true;
        } else {
            return LiquidMotionState::Static;
        }
    }
    if loading { LiquidMotionState::Loading } else { LiquidMotionState::Ready }
}


/// The width of the ladder picture, and how much of it at each side is a rail
/// with the end of a rung (`terrain/fixtures.py`: a rail is at 2.2 and at
/// 13.8, and what holds a rung to it is 1.2 each way).
const LADDER_WIDTH: f32 = 16.0;
const LADDER_RAIL: f32 = 5.0;

/// The pieces of a ladder that is wider than its picture: one ladder with
/// long rungs, and not two ladders side by side. Each row of the picture is
/// cut in three: the left rail, the right rail, and the middle of the rung,
/// which is made as long as the ladder needs.
fn wide_ladder_pieces(image: &Handle<Image>, min: Vec2, size: Vec2, z: f32) -> Vec<(Sprite, Vec3)> {
    let centre = min + size * 0.5;
    let middle = size.x - LADDER_RAIL * 2.0;
    // (start in the picture, width in the picture, start in the room, width
    // in the room)
    let across = [
        (0.0, LADDER_RAIL, min.x, LADDER_RAIL),
        (LADDER_RAIL, LADDER_WIDTH - LADDER_RAIL * 2.0, min.x + LADDER_RAIL, middle),
        (LADDER_WIDTH - LADDER_RAIL, LADDER_RAIL, min.x + LADDER_RAIL + middle, LADDER_RAIL),
    ];
    let mut out = Vec::new();
    for (y0, y1, oy) in anchored_pieces(min.y, min.y + size.y, 32.0) {
        for (tx, tw, x0, w) in across {
            let mut sprite = piece(image.clone(), Vec2::new(tx, oy), Vec2::new(tw, y1 - y0), false);
            sprite.custom_size = Some(Vec2::new(w, y1 - y0));
            out.push((sprite, Vec3::new(x0 + w * 0.5 - centre.x, centre.y - (y0 + y1) * 0.5, z)));
        }
    }
    out
}

/// The size of the post picture, and of the beam and the railing pictures,
/// in world units (`terrain/fixtures.py`).
const STRUCTURE_POST: Vec2 = Vec2::new(16.0, 32.0);
const STRUCTURE_SPAN: Vec2 = Vec2::new(32.0, 16.0);

/// The pieces of a picture of `picture` size that repeats along one axis of
/// `min..min + size` (down it when `down`, else along it) and is stretched to
/// fill the other: a post as wide as the cells it is painted on, and not a
/// row of thin posts side by side.
pub fn stretched_pieces(image: &Handle<Image>, min: Vec2, size: Vec2, picture: Vec2, down: bool, z: f32) -> Vec<(Sprite, Vec3)> {
    let centre = min + size * 0.5;
    let (lo, hi, period) = if down { (min.y, min.y + size.y, picture.y) } else { (min.x, min.x + size.x, picture.x) };
    let mut out = Vec::new();
    for (a, b, offset) in anchored_pieces(lo, hi, period) {
        let (texture_min, texture_size, room_size, at) = if down {
            (Vec2::new(0.0, offset), Vec2::new(picture.x, b - a), Vec2::new(size.x, b - a), Vec2::new(centre.x, (a + b) * 0.5))
        } else {
            (Vec2::new(offset, 0.0), Vec2::new(b - a, picture.y), Vec2::new(b - a, size.y), Vec2::new((a + b) * 0.5, centre.y))
        };
        let mut sprite = piece(image.clone(), texture_min, texture_size, false);
        sprite.custom_size = Some(room_size);
        out.push((sprite, Vec3::new(at.x - centre.x, centre.y - at.y, z)));
    }
    out
}

/// Give each ladder and each body of water of a room that names a theme the
/// art of that theme, in pieces that are fixed to the room.
///
/// The flat colour and the rungs of the placeholder go when the art comes.
/// A theme with no art for a fixture leaves the placeholder as it is.
pub fn dress_themed_fixtures(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    images: Option<Res<Assets<Image>>>,
    server: Option<Res<AssetServer>>,
    time: Option<Res<Time>>,
    mut fixtures: Query<(Entity, &ThemedFixture, &mut Sprite), Without<TerrainSkinned>>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, fixture, mut sprite) in &mut fixtures {
        if !assets.room_dressing.attempted(fixture.theme) {
            continue;
        }
        let motion = liquid_motion_parts(fixture.kind);
        let mut animated = None;
        if let Some((body, surface, is_surface)) = motion {
            match liquid_motion_state(&assets, images.as_deref(), server.as_deref(), fixture.theme, body, surface) {
                LiquidMotionState::Loading => continue,
                LiquidMotionState::Ready => animated = Some((if is_surface { surface } else { body }, liquid_tile_px(is_surface))),
                LiquidMotionState::Static => (),
            }
        }
        commands.entity(entity).try_insert(TerrainSkinned);
        let (part, period, min, size) = match fixture.kind {
            ThemedFixtureKind::Ladder => (RoomDressingPart::Ladder, Vec2::new(16.0, 32.0), fixture.min, fixture.size),
            ThemedFixtureKind::WaterClear => (RoomDressingPart::WaterClear, Vec2::splat(SKIN_PERIOD), fixture.min, fixture.size),
            ThemedFixtureKind::WaterMurky => (RoomDressingPart::WaterMurky, Vec2::splat(SKIN_PERIOD), fixture.min, fixture.size),
            ThemedFixtureKind::WaterBackdrop => (RoomDressingPart::WaterBackdrop, Vec2::ZERO, fixture.min, fixture.size),
            ThemedFixtureKind::StructurePost => (RoomDressingPart::StructurePost, STRUCTURE_POST, fixture.min, fixture.size),
            ThemedFixtureKind::StructureBeam => (RoomDressingPart::StructureBeam, STRUCTURE_SPAN, fixture.min, fixture.size),
            ThemedFixtureKind::StructureRail => (RoomDressingPart::StructureRail, STRUCTURE_SPAN, fixture.min, fixture.size),
            // The picture is higher than the strip it takes the place of, and
            // its line goes on the top of the water.
            ThemedFixtureKind::WaterSurface { .. } => (
                RoomDressingPart::WaterSurface,
                Vec2::new(SKIN_PERIOD, 0.0),
                Vec2::new(fixture.min.x, fixture.min.y - WATER_SURFACE_LINE),
                Vec2::new(fixture.size.x, WATER_SURFACE_HEIGHT),
            ),
        };
        let (part, period, min, size) = if let Some((part, _)) = animated {
            match fixture.kind {
                ThemedFixtureKind::WaterSurface { depth, .. } => (
                    part, Vec2::new(LIQUID_PERIOD, 0.0),
                    Vec2::new(fixture.min.x, fixture.min.y - LIQUID_SURFACE_LINE),
                    Vec2::new(fixture.size.x, LIQUID_SURFACE_LINE + depth.max(0.0).min(LIQUID_SURFACE_HEIGHT - LIQUID_SURFACE_LINE)),
                ),
                _ => (part, Vec2::new(LIQUID_PERIOD, LIQUID_BODY_HEIGHT), min, size),
            }
        } else { (part, period, min, size) };
        let Some(image) = assets.room_dressing.get(fixture.theme, part) else {
            continue;
        };
        // A backdrop is one scene, not a repeating texture. Fit it to the
        // authored water volume. The volume clips it at the true waterline,
        // and its own opaque pixels cover the camera-relative background.
        if fixture.kind == ThemedFixtureKind::WaterBackdrop {
            let frame = PreparedSpriteFrame::centered(Sprite {
                image: image.clone(),
                custom_size: Some(fixture.size),
                ..default()
            });
            *sprite = frame.raster.clone();
            commands.entity(entity).try_insert(frame);
            continue;
        }
        // The pieces are placed from the middle of the rectangle they fill,
        // and the sprite is at the middle of the fixture: the difference.
        let shift = (min + size * 0.5) - (fixture.min + fixture.size * 0.5);
        let pieces = if fixture.kind == ThemedFixtureKind::Ladder && size.x > LADDER_WIDTH {
            Some(wide_ladder_pieces(image, min, size, 0.005))
        } else if fixture.kind == ThemedFixtureKind::StructurePost {
            Some(stretched_pieces(image, min, size, period, true, 0.005))
        } else if matches!(fixture.kind, ThemedFixtureKind::StructureBeam | ThemedFixtureKind::StructureRail) {
            Some(stretched_pieces(image, min, size, period, false, 0.005))
        } else {
            pieces_of(image, min, size, period, 0.005)
        };
        let Some(pieces) = pieces else {
            continue;
        };
        let frame = PreparedSpriteFrame::centered(Sprite::from_color(Color::NONE, fixture.size));
        *sprite = frame.raster.clone();
        commands.entity(entity).try_insert(frame);
        let frame = liquid_frame(time.as_deref());
        commands.queue(move |world: &mut World| {
            let Ok(mut body) = world.get_entity_mut(entity) else {
                return;
            };
            let plane = body.get::<super::world::FixturePlane>().copied();
            body.despawn_related::<Children>();
            body.with_children(|parent| {
                for (mut sprite, at) in pieces {
                    let at = at + Vec3::new(shift.x, -shift.y, 0.0);
                    let motion = animated.and_then(|(_, tile)| sprite.rect.map(|rect| {
                        sprite.rect = Some(liquid_frame_rect(rect, tile, frame));
                        LiquidFixtureMotion { rect, tile, frame }
                    }));
                    let mut child = parent.spawn((
                        PreparedSpriteFrame::centered(sprite).with_plane(),
                        Transform::from_translation(at),
                        FixtureArtPiece,
                        Name::new("Fixture art piece"),
                    ));
                    if let Some(plane) = plane {
                        child.insert(plane);
                    }
                    if let Some(motion) = motion {
                        child.insert(motion);
                    }
                }
            });
        });
    }
}

/// Give each door of a room that names a theme the door of that theme.
///
/// A door keeps its size and its place: the door of each theme has the shape
/// of the door of the entity sheet. A door the look of a room has dressed
/// (`EntityArt`) keeps that art.
pub fn dress_themed_doors(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    mut doors: Query<(Entity, &ThemedDoor, WorldSpriteRaster), (Without<TerrainSkinned>, Without<EntityArt>)>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, ThemedDoor(theme), mut raster) in &mut doors {
        if !assets.room_dressing.attempted(*theme) {
            continue;
        }
        commands.entity(entity).try_insert(TerrainSkinned);
        if let Some(image) = assets.room_dressing.get(*theme, RoomDressingPart::Door) {
            raster.edit(|sprite| sprite.image = image.clone());
            // The quality refresh rebinds a `BoundEntitySprite` to the door
            // of the entity sheet.
            commands.entity(entity).try_remove::<BoundEntitySprite>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// A ladder takes the ladder of its theme in pieces that cover it, and its
    /// placeholder rungs go. The surface of a body of water is higher than the
    /// strip it takes the place of, and its line is on the top of the water.
    /// The control is a theme with no art: the placeholder stays.
    #[test]
    fn a_fixture_takes_the_art_of_its_theme_and_its_placeholder_goes() {
        let mut world = World::new();
        let mut assets = GameAssets::default();
        for &part in RoomDressingPart::ALL {
            assets.room_dressing.insert(ParallaxTheme::new("cave"), part, Handle::default());
        }
        assets.room_dressing.mark_attempted(ParallaxTheme::new("lab"));
        assets.room_dressing.insert(
            ParallaxTheme::new("pirate_port"),
            RoomDressingPart::WaterBackdrop,
            Handle::default(),
        );
        world.insert_resource(assets);
        let fixture = |world: &mut World, theme: ParallaxTheme, kind: ThemedFixtureKind, min: Vec2, size: Vec2| {
            let body = world.spawn((ThemedFixture { theme, kind, min, size }, Sprite::from_color(Color::WHITE, size))).id();
            world.entity_mut(body).with_children(|parent| {
                parent.spawn(Name::new("rung"));
            });
            body
        };
        let ladder = fixture(&mut world, ParallaxTheme::new("cave"), ThemedFixtureKind::Ladder, Vec2::new(96.0, 64.0), Vec2::new(16.0, 96.0));
        let surface = fixture(&mut world, ParallaxTheme::new("cave"), ThemedFixtureKind::WaterSurface { murky: false, depth: 144.0 }, Vec2::new(0.0, 200.0), Vec2::new(128.0, 4.0));
        let backdrop = fixture(&mut world, ParallaxTheme::new("pirate_port"), ThemedFixtureKind::WaterBackdrop, Vec2::new(0.0, 784.0), Vec2::new(2816.0, 144.0));
        let plain = fixture(&mut world, ParallaxTheme::new("lab"), ThemedFixtureKind::Ladder, Vec2::new(96.0, 64.0), Vec2::new(16.0, 96.0));
        world.run_system_once(dress_themed_fixtures).unwrap();

        let pieces = fixture_pieces(&mut world, ladder);
        assert_eq!(pieces.iter().map(|(size, _)| size.x * size.y).sum::<f32>(), 16.0 * 96.0, "the pieces cover the ladder");
        assert_eq!(world.entity(ladder).get::<Children>().unwrap().len(), pieces.len(), "the rung of the placeholder is gone");
        assert_eq!(world.entity(ladder).get::<Sprite>().unwrap().color, Color::NONE);

        let painted = world.entity(backdrop).get::<Sprite>().unwrap();
        assert_eq!(painted.custom_size, Some(Vec2::new(2816.0, 144.0)));
        assert_eq!(painted.color, Color::WHITE, "the authored scene replaces the placeholder");

        let strip = fixture_pieces(&mut world, surface);
        assert!(strip.iter().all(|(size, _)| size.y == WATER_SURFACE_HEIGHT));
        // The strip is 4 high with its middle 2 below the top of the water.
        // The top of the picture is `WATER_SURFACE_LINE` over the top of the
        // water, so its middle is 4 - 2.6 = 1.4 below the top: 0.6 over the
        // middle of the strip.
        assert!(strip.iter().all(|(_, at)| (at.y - 0.6).abs() < 1e-4), "{strip:?}");

        // A ladder wider than its picture is one ladder: a rail at each
        // side, and the middle of each rung made as long as the ladder needs.
        let wide = fixture(&mut world, ParallaxTheme::new("cave"), ThemedFixtureKind::Ladder, Vec2::new(200.0, 0.0), Vec2::new(40.0, 32.0));
        world.run_system_once(dress_themed_fixtures).unwrap();
        let mut widths: Vec<f32> = fixture_pieces(&mut world, wide).iter().map(|(size, _)| size.x).collect();
        widths.sort_by(f32::total_cmp);
        assert_eq!(widths, vec![LADDER_RAIL, LADDER_RAIL, 40.0 - LADDER_RAIL * 2.0]);

        assert_eq!(world.entity(plain).get::<Sprite>().unwrap().color, Color::WHITE, "a theme with no ladder");
        assert_eq!(world.entity(plain).get::<Children>().unwrap().len(), 1, "and its rung stays");
    }

    #[test]
    fn liquid_motion_keeps_partial_tiles_and_shallow_water_in_phase() {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        let mut assets = GameAssets::default();
        let theme = ParallaxTheme::new("pirate_port");
        for (part, surface) in [(RoomDressingPart::WaterClearMotion, false), (RoomDressingPart::WaterSurfaceMotion, true)] {
            let size = liquid_atlas_size(liquid_tile_px(surface));
            let image = images.add(Image::new_fill(
                bevy::render::render_resource::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                bevy::render::render_resource::TextureDimension::D2,
                &[255, 255, 255, 255],
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::all(),
            ));
            assets.room_dressing.insert(theme, part, image);
        }
        world.insert_resource(images);
        world.insert_resource(assets);
        world.insert_resource(Time::<()>::default());
        let min = Vec2::new(117.0, 29.0);
        let size = Vec2::new(269.0, 3.0);
        let body = world.spawn((ThemedFixture { theme, kind: ThemedFixtureKind::WaterClear, min, size }, Sprite::from_color(Color::WHITE, size))).id();
        let strip_size = Vec2::new(size.x, 4.0);
        let strip = world.spawn((ThemedFixture { theme, kind: ThemedFixtureKind::WaterSurface { murky: false, depth: size.y }, min, size: strip_size }, Sprite::from_color(Color::WHITE, strip_size))).id();
        world.run_system_once(dress_themed_fixtures).unwrap();
        assert_eq!(fixture_pieces(&mut world, body).iter().map(|(size, _)| size.x * size.y).sum::<f32>(), size.x * size.y);
        let crest = fixture_pieces(&mut world, strip);
        assert_eq!(crest.iter().map(|(size, _)| size.x).sum::<f32>(), size.x);
        assert!(crest.iter().all(|(size, at)| size.y == 8.0 && (at.y - 3.0).abs() < 1e-4));
        for frame in [0, 1, 15, 0] {
            let elapsed = world.resource::<Time>().elapsed();
            let next = if frame == 0 && !elapsed.is_zero() { 1600 } else { frame as u64 * 100 };
            world.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(next).saturating_sub(elapsed));
            world.run_system_once(animate_liquid_fixtures).unwrap();
            let mut pieces = world.query::<(&PreparedSpriteFrame, &Sprite, &LiquidFixtureMotion)>();
            let mut count = 0;
            for (art, sprite, motion) in pieces.iter(&world) {
                assert_eq!(motion.frame, frame);
                assert_eq!(art.raster.rect, Some(liquid_frame_rect(motion.rect, motion.tile, frame)));
                assert_eq!(sprite.rect, art.raster.rect);
                count += 1;
            }
            assert!(count > 2);
        }
        assert_eq!(liquid_atlas_size(liquid_tile_px(false)), UVec2::new(516, 1040));
        assert_eq!(liquid_atlas_size(liquid_tile_px(true)), UVec2::new(516, 272));
    }

    fn fixture_pieces(world: &mut World, body: Entity) -> Vec<(Vec2, Vec3)> {
        let children: Vec<Entity> = world.entity(body).get::<Children>().map(|c| c.iter().collect()).unwrap_or_default();
        children
            .into_iter()
            .filter(|child| world.entity(*child).contains::<FixtureArtPiece>())
            .map(|child| {
                let entity = world.entity(child);
                (entity.get::<Sprite>().unwrap().custom_size.unwrap(), entity.get::<Transform>().unwrap().translation)
            })
            .collect()
    }

    /// A door of a room whose theme has a door takes it and keeps its size.
    /// The controls: a theme with no door leaves the sprite as it is, and a
    /// door the look of a room has dressed keeps that art.
    #[test]
    fn a_door_takes_the_door_of_its_theme_and_keeps_its_size() {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        let themed = images.add(Image::default());
        let plain = images.add(Image::default());
        let mut assets = GameAssets::default();
        assets.room_dressing.insert(ParallaxTheme::new("cave"), RoomDressingPart::Door, themed.clone());
        assets.room_dressing.mark_attempted(ParallaxTheme::new("lab"));
        world.insert_resource(assets);
        let door = |world: &mut World, theme: ParallaxTheme| {
            world
                .spawn((ThemedDoor(theme), Sprite { image: plain.clone(), custom_size: Some(Vec2::new(40.0, 80.0)), ..Default::default() }))
                .id()
        };
        let (cave, lab) = (door(&mut world, ParallaxTheme::new("cave")), door(&mut world, ParallaxTheme::new("lab")));
        let dressed = door(&mut world, ParallaxTheme::new("cave"));
        world.entity_mut(dressed).insert(EntityArt(ambition_sprite_sheet::game_assets::EntitySprite::DoorZone));
        world.run_system_once(dress_themed_doors).unwrap();
        let sprite = |world: &World, entity: Entity| world.entity(entity).get::<Sprite>().unwrap().clone();
        assert_eq!(sprite(&world, cave).image, themed);
        assert_eq!(sprite(&world, cave).custom_size, Some(Vec2::new(40.0, 80.0)));
        assert_eq!(sprite(&world, lab).image, plain, "a theme with no door");
        assert_eq!(sprite(&world, dressed).image, plain, "a door with art of its own");
    }

    fn surface(kind: TerrainSurfaceKind, x: f32, y: f32, w: f32, h: f32) -> TerrainSurface {
        TerrainSurface { theme: ParallaxTheme::new("cave"), kind, min: Vec2::new(x, y), size: Vec2::new(w, h) }
    }

    #[test]
    fn the_open_part_of_a_span_is_what_no_cover_takes() {
        assert_eq!(open_spans(0.0, 100.0, []), vec![(0.0, 100.0)]);
        assert_eq!(open_spans(0.0, 100.0, [(20.0, 40.0), (30.0, 60.0), (90.0, 140.0)]), vec![(0.0, 20.0), (60.0, 90.0)]);
        assert_eq!(open_spans(0.0, 100.0, [(-10.0, 110.0)]), vec![]);
    }

    /// A floor with a wall that stands on its left part and a platform over
    /// its right part. The top of the floor is open only where the wall is
    /// not: a one-way platform covers nothing, and a wall of a blink kind
    /// covers as a solid one does.
    #[test]
    fn an_edge_is_open_where_no_solid_block_is_in_contact_with_it() {
        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0);
        let wall = surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 48.0, 100.0);
        let blink = surface(TerrainSurfaceKind::Cover, 150.0, 60.0, 16.0, 40.0);
        let platform = surface(TerrainSurfaceKind::OneWay, 60.0, 84.0, 60.0, 16.0);
        let far_block = surface(TerrainSurfaceKind::Solid, 100.0, 20.0, 40.0, 30.0);
        let all = [floor, wall, blink, platform, far_block];
        assert_eq!(open_edge_spans(&floor, Edge::Top, &all), vec![(48.0, 150.0), (166.0, 200.0)]);
        assert_eq!(open_edge_spans(&floor, Edge::Bottom, &all), vec![(0.0, 200.0)]);
        assert_eq!(open_edge_spans(&wall, Edge::Bottom, &all), vec![], "the wall stands on the floor");
        assert_eq!(open_edge_spans(&wall, Edge::Right, &all), vec![(0.0, 100.0)]);
        assert_eq!(
            open_edge_spans(&far_block, Edge::Bottom, &all),
            vec![(100.0, 140.0)],
            "control: a block in the air has its whole underside open"
        );
    }

    #[test]
    fn a_span_is_cut_where_the_pattern_repeats() {
        assert_eq!(anchored_pieces(0.0, 64.0, 64.0), vec![(0.0, 64.0, 0.0)]);
        assert_eq!(
            anchored_pieces(48.0, 200.0, 64.0),
            vec![(48.0, 64.0, 48.0), (64.0, 128.0, 0.0), (128.0, 192.0, 0.0), (192.0, 200.0, 0.0)]
        );
        assert_eq!(anchored_pieces(-20.0, 10.0, 64.0), vec![(-20.0, 0.0, 44.0), (0.0, 10.0, 0.0)]);
        assert!(anchored_pieces(5.0, 5.0, 64.0).is_empty());
    }

    /// Every picture of a skin but the structural roles, or none.
    fn every_part(part: RoomDressingPart) -> Option<Vec2> {
        (!RoomDressingPart::ROLES.contains(&part)).then_some(Vec2::splat(SKIN_PERIOD))
    }

    /// Every picture, each role at the size the hub draws it.
    fn with_ornaments(part: RoomDressingPart) -> Option<Vec2> {
        use RoomDressingPart::*;
        Some(match part {
            SideTrim => return None,
            Pillar => Vec2::new(48.0, 224.0),
            Underhang => Vec2::new(150.0, 48.0),
            Pendant => Vec2::new(28.0, 80.0),
            LedgeEnd => Vec2::new(64.0 * 3.0, 52.0),
            Trailing => Vec2::new(40.0 * 3.0, 120.0),
            Motif => MOTIF,
            _ => Vec2::splat(SKIN_PERIOD),
        })
    }

    const MOTIF: Vec2 = Vec2::new(76.0, 108.0);

    #[test]
    fn side_trim_projects_past_the_wall_and_stops_at_openings_and_joins() {
        let wall = surface(TerrainSurfaceKind::Solid, 100.0, 0.0, 80.0, 180.0);
        let neighbour = surface(TerrainSurfaceKind::Solid, 36.0, 32.0, 64.0, 32.0);
        let keep_out = TerrainKeepOut(vec![(Vec2::new(92.0, 90.0), Vec2::new(112.0, 130.0))]);
        let parts = |part| match part {
            RoomDressingPart::SideTrim => Some(Vec2::new(22.0, 192.0)),
            _ => every_part(part),
        };
        let (_, quads) = lay_room_skin(
            &[(owner(0), wall, false), (owner(1), neighbour, false)],
            Some(&keep_out), 64.0, &parts,
        );
        let mut spans: Vec<_> = quads.iter()
            .filter(|quad| quad.owner == owner(0) && quad.part == RoomDressingPart::SideTrim && !quad.flip_x)
            .map(|quad| {
                assert_eq!(quad.centre.x - quad.size.x * 0.5, 89.0);
                (quad.centre.y - quad.size.y * 0.5, quad.centre.y + quad.size.y * 0.5)
            }).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(spans, vec![(0.0, 32.0), (64.0, 90.0), (130.0, 180.0)]);
    }

    /// A tall narrow block is a pillar: the pillar picture covers it in
    /// place of the fill, and it has no side shade (the pillar has its own).
    /// The control is the same block in a theme with no pillar: the fill.
    #[test]
    fn a_tall_narrow_block_is_a_pillar_in_a_theme_that_has_one() {
        for width in [48.0, 32.0, 12.0] {
            let pillar = surface(TerrainSurfaceKind::Solid, 100.0, 0.0, width, 300.0);
            let (skins, quads) = lay(&[pillar], &with_ornaments);
            assert_eq!(skins, vec![BlockSkin::Laid]);
            assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Pillar), width * 300.0, "width {width}");
            assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Fill), 0.0);
            assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Side), 0.0);
            let (_, quads) = lay(&[pillar], &every_part);
            assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Fill), width * 300.0);
        }
    }

    /// A platform whose underside is open has an underhang along all of it,
    /// in whole bays of its picture's width. One that lies on a floor has
    /// none.
    #[test]
    fn an_underhang_hangs_below_a_platform_with_an_open_underside() {
        let platform = surface(TerrainSurfaceKind::OneWay, 64.0, 200.0, 400.0, 16.0);
        let (_, quads) = lay(&[platform], &with_ornaments);
        let bays: Vec<&SkinQuad> = quads.iter().filter(|quad| quad.part == RoomDressingPart::Underhang).collect();
        let width: f32 = bays.iter().map(|quad| quad.size.x).sum();
        assert!((width - 400.0).abs() < 1e-3, "the underhang is {width} long");
        // 400 is near three bays of 150: three pieces to a bay.
        assert_eq!(bays.len(), 9);
        assert!(bays.iter().all(|quad| quad.centre.y - 48.0 * 0.5 == 216.0), "it hangs from the bottom of the platform");

        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 216.0, 600.0, 64.0);
        let (_, quads) = lay(&[platform, floor], &with_ornaments);
        assert!(!quads.iter().any(|quad| quad.owner == owner(0) && quad.part == RoomDressingPart::Underhang));
    }

    /// A motif is whole on its face and clear of each thing of the play;
    /// a small face has none.
    #[test]
    fn a_motif_is_whole_on_a_large_face_and_clear_of_the_play() {
        let wall = surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 700.0, 400.0);
        let centres = motifs_on(&wall, MOTIF, None);
        assert!(!centres.is_empty());
        for centre in &centres {
            let (lo, hi) = (*centre - MOTIF * 0.5, *centre + MOTIF * 0.5);
            assert!(lo.cmpge(wall.min).all() && hi.cmple(wall.max()).all(), "a motif at {centre} is cut by the edge");
        }
        let door = TerrainKeepOut(vec![(centres[0] - Vec2::splat(10.0), centres[0] + Vec2::splat(10.0))]);
        assert_eq!(motifs_on(&wall, MOTIF, Some(&door)).len(), centres.len() - 1);
        assert!(motifs_on(&surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 140.0, 400.0), MOTIF, None).is_empty());
    }

    /// Buried things lie whole in the ground of a large mass, also across the
    /// join of its blocks, below its top and clear of a hole. A thin floor has
    /// none.
    #[test]
    fn buried_things_lie_whole_in_a_large_mass() {
        let size = Vec2::new(80.0, 56.0);
        let parts = |part| match part {
            RoomDressingPart::Buried => Some(Vec2::new(size.x * BURIED_VARIANTS as f32, size.y)),
            _ => every_part(part),
        };
        // A mass of cells of 16, with a cave in the middle.
        let hole = (Vec2::new(400.0, 200.0), Vec2::new(560.0, 320.0));
        let cells: Vec<_> = (0..60)
            .flat_map(|x| (0..32).map(move |y| Vec2::new(x as f32, y as f32) * 16.0))
            .filter(|at| !(at.cmpge(hole.0).all() && at.cmplt(hole.1).all()))
            .enumerate()
            .map(|(at, min)| (owner(at), surface(TerrainSurfaceKind::Solid, min.x, min.y, 16.0, 16.0), false))
            .collect();
        let buried = |blocks: &[(Entity, TerrainSurface, bool)]| {
            let (_, quads) = lay_room_skin(blocks, None, 0.0, &parts);
            quads.into_iter().filter(|quad| quad.part == RoomDressingPart::Buried).collect::<Vec<_>>()
        };
        let found = buried(&cells);
        assert!(found.len() >= 12, "a mass of 960 by 512 has {} buried things", found.len());
        for quad in &found {
            let (min, max) = (quad.centre - size * 0.5, quad.centre + size * 0.5);
            assert!(min.x >= 0.0 && min.y >= BURIED_BELOW_TOP && max.x <= 960.0 && max.y <= 512.0, "{quad:?} is not in the mass");
            assert!(max.x <= hole.0.x || min.x >= hole.1.x || max.y <= hole.0.y || min.y >= hole.1.y, "{quad:?} is over the cave");
        }
        let one_block = [(owner(0), surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 960.0, 64.0), false)];
        assert!(buried(&one_block).is_empty(), "a floor of 64 is too thin");
    }

    fn no_part(_: RoomDressingPart) -> Option<Vec2> {
        None
    }

    /// The blocks of a test room, each its own owner, with no art and no decor.
    fn lay(blocks: &[TerrainSurface], parts: &impl SkinParts) -> (Vec<BlockSkin>, Vec<SkinQuad>) {
        let owned: Vec<(Entity, TerrainSurface, bool)> =
            blocks.iter().enumerate().map(|(index, surface)| (Entity::from_raw_u32(index as u32 + 1).unwrap(), *surface, false)).collect();
        lay_room_skin(&owned, None, 0.0, parts)
    }

    fn owner(index: usize) -> Entity {
        Entity::from_raw_u32(index as u32 + 1).unwrap()
    }

    fn area_of(quads: &[SkinQuad], owner: Entity, part: RoomDressingPart) -> f32 {
        quads.iter().filter(|quad| quad.owner == owner && quad.part == part).map(SkinQuad::area).sum()
    }

    /// The pattern is fixed to the room. Two cells of 16 side by side (the
    /// ground of an intro room) show two parts of the fill that are side by
    /// side in the picture. Before, each block began the picture at its own
    /// corner, and each cell showed the same corner of it.
    #[test]
    fn two_blocks_side_by_side_show_two_parts_of_the_picture_side_by_side() {
        let cells = [surface(TerrainSurfaceKind::Solid, 80.0, 96.0, 16.0, 16.0), surface(TerrainSurfaceKind::Solid, 96.0, 96.0, 16.0, 16.0)];
        let (_, quads) = lay(&cells, &every_part);
        let fill = |index: usize| {
            quads.iter().find(|quad| quad.owner == owner(index) && quad.part == RoomDressingPart::Fill).expect("a cell has one piece of fill").texture
        };
        // 80 and 96 are 16 and 32 into the pattern of 64; 96 down is 32 into it.
        assert_eq!(fill(0), Rect::new(32.0, 64.0, 64.0, 96.0));
        assert_eq!(fill(1), Rect::new(64.0, 64.0, 96.0, 96.0));
        assert_eq!(fill(0).max.x, fill(1).min.x, "the right cell goes on where the left one ends");
    }

    /// The floor gets its fill and a cap on the part of its top the wall
    /// does not stand on, with the surface line of the cap picture on the
    /// top of the block. The control is the same room with a theme that has
    /// no skin: no block is laid, and no quad.
    #[test]
    fn a_block_gets_its_fill_and_a_trim_on_each_open_edge() {
        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0);
        let wall = surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 48.0, 100.0);
        let (skins, quads) = lay(&[floor, wall], &every_part);
        assert_eq!(skins, vec![BlockSkin::Laid, BlockSkin::Laid]);
        assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Fill), 200.0 * 32.0, "the pieces of the fill cover the block");
        assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Cap), 152.0 * CAP_HEIGHT, "from the wall (48) to the end (200)");
        assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Under), 200.0 * UNDER_HEIGHT, "the whole underside is open");
        let mut caps: Vec<&SkinQuad> = quads.iter().filter(|quad| quad.owner == owner(0) && quad.part == RoomDressingPart::Cap).collect();
        caps.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x));
        // The first piece of the cap is 48..64.
        assert_eq!(caps[0].centre.x, 56.0);
        // The top of the cap picture is CAP_SURFACE over the top of the block.
        assert!(caps.iter().all(|quad| quad.centre.y - CAP_HEIGHT * 0.5 == 100.0 - CAP_SURFACE));
        assert_eq!(area_of(&quads, owner(1), RoomDressingPart::Under), 0.0, "the wall stands on the floor");

        let (skins, quads) = lay(&[floor, wall], &no_part);
        assert_eq!(skins, vec![BlockSkin::Untouched, BlockSkin::Untouched]);
        assert!(quads.is_empty());
    }

    /// A blink wall takes the field of its kind and a line of light on each
    /// open edge. The wall stands on the floor, so its bottom edge has no
    /// line, and the floor has no cap under it.
    #[test]
    fn a_blink_wall_takes_its_field_and_a_line_on_each_open_edge() {
        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0);
        let wall = surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 48.0, 100.0);
        let blink = surface(TerrainSurfaceKind::BlinkSoft, 100.0, 60.0, 32.0, 40.0);
        let (_, quads) = lay(&[floor, wall, blink], &every_part);
        assert_eq!(area_of(&quads, owner(2), RoomDressingPart::BlinkSoft), 32.0 * 40.0);
        // The top (32) and the two sides are open. A side is 40, less the
        // corner the line of the top is in.
        let side = 40.0 - BLINK_EDGE_HEIGHT;
        assert_eq!(area_of(&quads, owner(2), RoomDressingPart::BlinkEdge), (32.0 + side + side) * BLINK_EDGE_HEIGHT);
        // Each line is inside the wall, against its edge, and a line is cut
        // where the pattern repeats (x 128): two pieces on the top, one on a
        // side.
        let rims: Vec<&SkinQuad> = quads.iter().filter(|quad| quad.part == RoomDressingPart::BlinkEdge).collect();
        let inset = BLINK_EDGE_HEIGHT * 0.5;
        let top: Vec<_> = rims.iter().filter(|quad| quad.centre.y == 60.0 + inset).collect();
        assert_eq!(top.len(), 2, "the top: {rims:?}");
        assert!(top.iter().all(|quad| quad.turn == QuarterTurn::None));
        assert_eq!(rims.iter().filter(|quad| quad.centre.x == 100.0 + inset && quad.turn == QuarterTurn::Left).count(), 1, "the left: {rims:?}");
        assert_eq!(rims.iter().filter(|quad| quad.centre.x == 132.0 - inset && quad.turn == QuarterTurn::Right).count(), 1, "the right: {rims:?}");
        assert_eq!(rims.len(), 4);
        let caps: f32 = quads.iter().filter(|quad| quad.owner == owner(0) && quad.part == RoomDressingPart::Cap).map(|quad| quad.size.x).sum();
        assert_eq!(caps, 200.0 - 48.0 - 32.0, "no cap under the wall of the room or under the blink wall");
    }

    /// A hazard takes the danger fill and a row of spikes on each open edge.
    /// A strip that lies on the floor has spikes on its top and its two
    /// ends, and none on the floor side. The spikes of two edges that are
    /// across from each other share the strip: each row is half of it deep.
    /// The floor keeps its cap under the strip: a hazard covers no edge.
    #[test]
    fn a_hazard_takes_spikes_that_point_out_of_each_open_edge() {
        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0);
        let wall = surface(TerrainSurfaceKind::Solid, 0.0, 0.0, 48.0, 100.0);
        let strip = surface(TerrainSurfaceKind::Hazard, 64.0, 84.0, 64.0, 16.0);
        let (_, quads) = lay(&[floor, wall, strip], &every_part);
        let rims: Vec<&SkinQuad> = quads.iter().filter(|quad| quad.part == RoomDressingPart::HazardEdge).collect();
        // The top: 64 long and the full height of the spikes. Each end is
        // 16, less the corner the spikes of the top are in: 4 long.
        let top: Vec<_> = rims.iter().filter(|quad| quad.size.x == 64.0 && quad.centre.y == 84.0 + HAZARD_EDGE_HEIGHT * 0.5).collect();
        assert_eq!(top.len(), 1, "{rims:?}");
        assert_eq!(top[0].size.y, HAZARD_EDGE_HEIGHT);
        assert_eq!(rims.iter().filter(|quad| quad.size.x == 16.0 - HAZARD_EDGE_HEIGHT).count(), 2, "the two ends: {rims:?}");
        assert_eq!(rims.len(), 3, "no spikes on the floor side: {rims:?}");
        let caps: f32 = quads.iter().filter(|quad| quad.owner == owner(0) && quad.part == RoomDressingPart::Cap).map(|quad| quad.size.x).sum();
        assert_eq!(caps, 200.0 - 48.0, "the floor keeps its cap under the strip");
    }

    /// A block with art of its own lays no skin, and it still covers the edge
    /// of the block next to it. The control is the same block with no art.
    #[test]
    fn a_block_with_art_lays_no_skin_and_still_covers_its_neighbour() {
        let floor = surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0);
        let brick = surface(TerrainSurfaceKind::Solid, 64.0, 84.0, 16.0, 16.0);
        for with_art in [false, true] {
            let blocks = [(owner(0), floor, false), (owner(1), brick, with_art)];
            let (skins, quads) = lay_room_skin(&blocks, None, 0.0, &every_part);
            assert_eq!(skins[1] == BlockSkin::Untouched, with_art);
            assert_eq!(quads.iter().any(|quad| quad.owner == owner(1)), !with_art);
            assert_eq!(area_of(&quads, owner(0), RoomDressingPart::Cap), (200.0 - 16.0) * CAP_HEIGHT, "with art {with_art}");
        }
    }

    /// A turned quad of the mesh: its picture's top row is on the edge it is
    /// turned to, and a flipped one shows its picture mirrored.
    #[test]
    fn a_turned_quad_puts_the_top_of_its_picture_on_its_edge() {
        let mut quad = SkinQuad::at_scale(owner(0), RoomDressingPart::BlinkEdge, SkinLayer::Under, Vec2::new(10.0, 10.0), Vec2::new(4.0, 2.0), Vec2::ZERO);
        quad.turn = QuarterTurn::Left;
        let mesh = skin_mesh(std::iter::once(&quad), Vec2::ZERO, Vec2::new(128.0, 128.0));
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions");
        };
        // Room (10, 10) is (10, -10) y up. Turned left, the top left corner
        // of the picture (-2, 1) goes to (-1, -2): the top row is on the left.
        assert_eq!(positions[0], [9.0, -12.0, 0.0]);
        assert_eq!(positions[1], [9.0, -8.0, 0.0]);
    }

    /// The decor of a span is the same each time, each thing is inside the
    /// span, and none stands on a thing of the play. The control is the same
    /// span with no keep-out: it has a thing where the keep-out is. A spacing
    /// near zero ends, with a bounded number of things.
    #[test]
    fn the_decor_of_a_span_is_inside_it_and_clear_of_the_play() {
        let free = decor_on_span(0.0, 2000.0, 300.0, 100.0, None);
        assert_eq!(free, decor_on_span(0.0, 2000.0, 300.0, 100.0, None), "the same each time");
        assert!(free.len() >= 10, "{}", free.len());
        assert!(free.iter().all(|(x, variant)| *x > DECOR_SIZE * 0.5 && *x < 2000.0 - DECOR_SIZE * 0.5 && *variant < DECOR_VARIANTS));
        assert!(free.iter().map(|(_, variant)| *variant).collect::<bevy::platform::collections::HashSet<_>>().len() >= 4, "it uses the strip");
        // A door 40 wide and 80 high that stands on the surface at each place
        // the free span has a thing.
        let doors = TerrainKeepOut(free.iter().map(|(x, _)| (Vec2::new(x - 20.0, 220.0), Vec2::new(x + 20.0, 300.0))).collect());
        assert!(decor_on_span(0.0, 2000.0, 300.0, 100.0, Some(&doors)).is_empty());
        // A thing of the play far over the surface is not in the way.
        let high = TerrainKeepOut(vec![(Vec2::new(0.0, 0.0), Vec2::new(2000.0, 200.0))]);
        assert_eq!(decor_on_span(0.0, 2000.0, 300.0, 100.0, Some(&high)), free);
        assert!(decor_on_span(0.0, 50.0, 300.0, 100.0, None).is_empty(), "a short ledge has none");
        assert!(decor_on_span(0.0, 2000.0, 300.0, 0.0, None).is_empty(), "no spacing, no decor");
        // A spacing too small to move a place near 1000 ends, with at most
        // one decor each quarter of a decor.
        let dense = decor_on_span(1000.0, 1200.0, 300.0, 1e-6, None);
        assert!(!dense.is_empty() && dense.len() as f32 <= 200.0 / (DECOR_SIZE * 0.25) + 1.0, "{}", dense.len());
    }

    /// A room with every picture of the Cave skin loaded, a floor and a
    /// brick on it.
    fn terrain_world(asked_for: bool) -> (World, Entity, Entity, Entity) {
        let mut world = World::new();
        let mut images = Assets::<Image>::default();
        let mut assets = GameAssets::default();
        if asked_for {
            // A theme with a skin and no ornaments, as each one but the hub.
            for &part in RoomDressingPart::ALL.iter().filter(|part| every_part(**part).is_some()) {
                let image = images.add(Image::new_fill(
                    bevy::render::render_resource::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                    bevy::render::render_resource::TextureDimension::D2,
                    &[255, 255, 255, 255],
                    bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::all(),
                ));
                assets.room_dressing.insert(ParallaxTheme::new("cave"), part, image);
            }
        }
        world.insert_resource(assets);
        world.insert_resource(images);
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<ColorMaterial>>();
        world.insert_resource(TerrainDecorDensity { spacing: 0.0, ..Default::default() });
        world.init_resource::<Messages<AssetEvent<Image>>>();
        let room = world.spawn((RoomTerrain::new(ParallaxTheme::new("cave"), Vec2::new(512.0, 256.0)), TerrainKeepOut::default(), Transform::default())).id();
        let block = |world: &mut World, s: TerrainSurface| world.spawn((s, Sprite::from_color(Color::WHITE, s.size))).id();
        let floor = block(&mut world, surface(TerrainSurfaceKind::Solid, 0.0, 100.0, 200.0, 32.0));
        let brick = block(&mut world, surface(TerrainSurfaceKind::Solid, 64.0, 84.0, 16.0, 16.0));
        (world, room, floor, brick)
    }

    fn meshes_of(world: &World, room: Entity) -> Vec<Entity> {
        world.entity(room).get::<Children>().map(|children| children.iter().collect()).unwrap_or_default()
    }

    /// A room waits for its skin, then draws it as meshes, and its blocks
    /// draw nothing themselves; no block has a child.
    #[test]
    fn a_room_waits_for_its_skin_then_draws_it_as_meshes() {
        let (mut world, room, floor, _) = terrain_world(false);
        world.run_system_once(lay_room_terrain).unwrap();
        assert!(meshes_of(&world, room).is_empty(), "the skin is not asked for yet");
        assert_eq!(world.entity(floor).get::<Sprite>().unwrap().color, Color::WHITE);

        let (mut world, room, floor, brick) = terrain_world(true);
        world.run_system_once(lay_room_terrain).unwrap();
        let meshes = meshes_of(&world, room);
        assert!(!meshes.is_empty());
        assert!(meshes.iter().all(|mesh| world.entity(*mesh).contains::<PreparedPlanarMesh<ColorMaterial>>()));
        assert_eq!(world.entity(room).get::<RoomTerrain>().unwrap().mesh_count(), meshes.len());
        for block in [floor, brick] {
            assert_eq!(world.entity(block).get::<Sprite>().unwrap().color, Color::NONE, "its quads draw it");
            assert!(world.entity(block).get::<Children>().is_none(), "a piece of skin is not an entity");
            assert!(world.entity(block).contains::<TerrainSkinned>());
        }
    }

    /// A brick that goes takes its quads with it, and the floor under it
    /// gets the cap of the edge that is open now. The meshes of the far
    /// chunk of the room are not built again.
    #[test]
    fn a_block_that_goes_opens_the_edge_of_its_neighbour() {
        let (mut world, room, floor, brick) = terrain_world(true);
        // A block far away, in another chunk.
        let far = world.spawn((surface(TerrainSurfaceKind::Solid, 1100.0, 100.0, 64.0, 32.0), Sprite::from_color(Color::WHITE, Vec2::new(64.0, 32.0)))).id();
        world.run_system_once(lay_room_terrain).unwrap();
        let cap = |world: &World| -> f32 {
            world.entity(room).get::<RoomTerrain>().unwrap().quads_of(floor).filter(|quad| quad.part == RoomDressingPart::Cap).map(|quad| quad.size.x).sum()
        };
        assert_eq!(cap(&world), 200.0 - 16.0, "the brick covers the floor");
        let far_mesh = |world: &World| -> Vec<AssetId<Mesh>> {
            let terrain = world.entity(room).get::<RoomTerrain>().unwrap();
            let far_cell = ((1100.0 / SKIN_CHUNK).floor() as i32, 0);
            terrain.chunks.iter().filter(|(key, _)| key.cell.0 == far_cell.0).map(|(_, chunk)| chunk.mesh.id()).collect()
        };
        let before = far_mesh(&world);
        assert!(!before.is_empty());
        let far_entities = |world: &World| -> Vec<Entity> {
            let terrain = world.entity(room).get::<RoomTerrain>().unwrap();
            terrain.chunks.iter().filter(|(key, _)| key.cell.0 == (1100.0 / SKIN_CHUNK).floor() as i32).map(|(_, chunk)| chunk.entity).collect()
        };
        let entities_before = far_entities(&world);

        world.despawn(brick);
        world.run_system_once(lay_room_terrain).unwrap();
        assert_eq!(cap(&world), 200.0, "the floor gets the cap where the brick was");
        assert_eq!(world.entity(room).get::<RoomTerrain>().unwrap().quads_of(brick).count(), 0);
        assert_eq!(far_mesh(&world), before, "the far chunk keeps its mesh");
        assert_eq!(far_entities(&world), entities_before, "and its entities");
        assert!(world.entity(room).get::<RoomTerrain>().unwrap().quads_of(far).count() > 0);
    }

    /// The high block at the end of a slope has earth against its side, up to
    /// the slope's line; its other side is open.
    #[test]
    fn a_slope_closes_the_side_of_the_block_it_climbs_to() {
        let high = surface(TerrainSurfaceKind::Solid, 200.0, 100.0, 96.0, 200.0);
        let slopes = SlopedGround { tops: vec![(Vec2::new(0.0, 200.0), Vec2::new(200.0, 100.0)), (Vec2::new(200.0, 100.0), Vec2::new(232.0, 100.0))], floor: 300.0 };
        let mut near = vec![high];
        assert_eq!(open_edge_spans(&high, Edge::Left, &near), [(100.0, 300.0)], "the premise: alone, the side is open");
        near.extend(slopes.beside(&high));
        assert_eq!(open_edge_spans(&high, Edge::Left, &near), []);
        assert_eq!(open_edge_spans(&high, Edge::Right, &near), [(100.0, 300.0)]);
        // A block half under the slope is open above its line.
        let half = surface(TerrainSurfaceKind::Solid, 100.5, 50.0, 96.0, 200.0);
        near = slopes.beside(&half).collect();
        assert_eq!(open_edge_spans(&half, Edge::Left, &near), [(50.0, 150.0)]);
    }

    /// A block whose art goes is skinned like its neighbours, though its
    /// surface is not written: its quads draw it, and its own sprite is clear.
    #[test]
    fn a_block_whose_art_goes_takes_the_skin() {
        let (mut world, room, floor, brick) = terrain_world(true);
        world.entity_mut(brick).insert(EntityArt(ambition_sprite_sheet::game_assets::EntitySprite::DoorZone));
        let lay = world.register_system(lay_room_terrain);
        world.run_system(lay).unwrap();
        let terrain = |world: &World| world.entity(room).get::<RoomTerrain>().unwrap().quads_of(brick).count();
        assert_eq!(terrain(&world), 0, "the premise: a block with art lays no skin");
        assert_eq!(world.entity(brick).get::<Sprite>().unwrap().color, Color::WHITE, "the premise: it keeps its sprite");
        assert_eq!(world.entity(floor).get::<Sprite>().unwrap().color, Color::NONE);

        world.entity_mut(brick).remove::<EntityArt>();
        world.run_system(lay).unwrap();
        assert!(terrain(&world) > 0, "the block whose art went has no skin");
        assert_eq!(world.entity(brick).get::<Sprite>().unwrap().color, Color::NONE, "its own sprite still draws");
    }

    /// A block draws as its skin says now, whatever the skin said before:
    /// laid, it draws nothing of its own; filling itself, its picture
    /// repeated at its size; untouched, its own sprite as it was before the
    /// skin took it. Each transition between the three, and art of its own
    /// that comes and goes over them.
    #[test]
    fn a_block_draws_as_its_skin_says_after_each_change() {
        let (mut world, _, _, brick) = terrain_world(true);
        let own = world.entity(brick).get::<Sprite>().unwrap().clone();
        let small = world.entity(brick).get::<TerrainSurface>().unwrap().size;
        let huge = Vec2::new(10_000.0, 2_000.0);
        let lay = world.register_system(lay_room_terrain);
        #[derive(Debug, PartialEq)]
        enum Look {
            Clear,
            Fill(Option<Vec2>),
            Own(Option<Vec2>),
            Other,
        }
        let look = |world: &World| {
            let sprite = world.entity(brick).get::<Sprite>().unwrap();
            if sprite.color == Color::NONE {
                Look::Clear
            } else if matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Tiled { .. }) {
                Look::Fill(sprite.custom_size)
            } else if sprite.image == own.image && sprite.color == own.color {
                Look::Own(sprite.custom_size)
            } else {
                Look::Other
            }
        };
        let step = |world: &mut World, kind: TerrainSurfaceKind, size: Vec2| {
            let mut surface = world.entity_mut(brick);
            let mut surface = surface.get_mut::<TerrainSurface>().unwrap();
            surface.kind = kind;
            surface.size = size;
            world.run_system(lay).unwrap();
            look(world)
        };
        use TerrainSurfaceKind::{Cover, Solid};
        assert_eq!(step(&mut world, Solid, small), Look::Clear, "untouched to laid");
        assert_eq!(step(&mut world, Cover, small), Look::Own(Some(small)), "laid to untouched");
        assert_eq!(step(&mut world, Solid, small), Look::Clear, "untouched to laid, again");
        assert_eq!(step(&mut world, Solid, huge), Look::Fill(Some(huge)), "laid to its own fill");
        assert_eq!(step(&mut world, Cover, huge), Look::Own(Some(huge)), "its own fill to untouched, at its size now");
        assert_eq!(step(&mut world, Solid, huge), Look::Fill(Some(huge)), "untouched to its own fill");
        assert_eq!(step(&mut world, Solid, small), Look::Clear, "its own fill to laid");
        // Art of its own comes while it is laid, and goes when its kind has
        // no skin: it draws as before the skin took it.
        world.entity_mut(brick).insert(EntityArt(ambition_sprite_sheet::game_assets::EntitySprite::DoorZone));
        world.run_system(lay).unwrap();
        world.entity_mut(brick).remove::<EntityArt>();
        assert_eq!(step(&mut world, Cover, small), Look::Own(Some(small)), "art gone, untouched");
        assert_eq!(step(&mut world, Cover, small), Look::Own(Some(small)), "the control: nothing changed");
    }

    /// A block too large for quads fills itself with its picture repeated;
    /// when it grows, the fill grows with it, though the picture is the same.
    #[test]
    fn a_block_that_fills_itself_keeps_its_fill_at_its_size() {
        let (mut world, _, _, _) = terrain_world(true);
        let huge = surface(TerrainSurfaceKind::Solid, 0.0, 400.0, 10_000.0, 2_000.0);
        let block = world.spawn((huge, Sprite::from_color(Color::WHITE, huge.size))).id();
        let lay = world.register_system(lay_room_terrain);
        world.run_system(lay).unwrap();
        let fill = |world: &World| {
            let sprite = world.entity(block).get::<Sprite>().unwrap();
            (sprite.custom_size, matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Tiled { .. }))
        };
        assert_eq!(fill(&world), (Some(huge.size), true), "the premise: the block fills itself");

        let grown = Vec2::new(12_000.0, 2_000.0);
        world.entity_mut(block).get_mut::<TerrainSurface>().unwrap().size = grown;
        world.run_system(lay).unwrap();
        assert_eq!(fill(&world), (Some(grown), true), "the fill kept the size of the block before it grew");
    }

    /// The skin is laid again when any of what it is made of changes in
    /// place, not only when a block comes or goes: a block's rectangle, the
    /// room's keep-out and the decor density (the quads), the size of a
    /// picture (the UVs), and the picture a part draws (the material). The
    /// control: a frame where nothing changed builds no mesh.
    #[test]
    fn the_skin_follows_each_of_its_inputs_changed_in_place() {
        let (mut world, room, floor, brick) = terrain_world(true);
        // One system, run each time: its change filters read what changed
        // since its last run, as in the app (a system made for one run sees
        // everything as changed).
        let lay = world.register_system(lay_room_terrain);
        world.run_system(lay).unwrap();
        let cap = |world: &World| -> f32 {
            world.entity(room).get::<RoomTerrain>().unwrap().quads_of(floor).filter(|quad| quad.part == RoomDressingPart::Cap).map(|quad| quad.size.x).sum()
        };
        let quad_count = |world: &World| world.entity(room).get::<RoomTerrain>().unwrap().quads.len();
        let stamps = |world: &World| -> Vec<u64> { world.entity(room).get::<RoomTerrain>().unwrap().chunks.values().map(|chunk| chunk.stamp).collect() };

        let before = stamps(&world);
        world.run_system(lay).unwrap();
        assert_eq!(stamps(&world), before, "control: nothing changed, nothing built");

        // The brick moves off the floor, in place.
        assert_eq!(cap(&world), 200.0 - 16.0);
        world.entity_mut(brick).get_mut::<TerrainSurface>().unwrap().min.x = 400.0;
        world.run_system(lay).unwrap();
        assert_eq!(cap(&world), 200.0, "a block's rectangle written in place");

        // Decor comes with a density, and goes with a keep-out over it.
        let bare = quad_count(&world);
        world.resource_mut::<TerrainDecorDensity>().spacing = 40.0;
        world.run_system(lay).unwrap();
        let decorated = quad_count(&world);
        assert!(decorated > bare, "the decor density written in place ({bare} quads, then {decorated})");
        world.resource_mut::<TerrainDecorDensity>().rooms = DecorRooms::Asking;
        world.run_system(lay).unwrap();
        assert_eq!(quad_count(&world), bare, "a game that places its own props, and a room that does not ask");
        world.entity_mut(room).get_mut::<RoomTerrain>().unwrap().scatter_decor = Some(true);
        world.resource_mut::<TerrainDecorDensity>().set_changed();
        world.run_system(lay).unwrap();
        assert_eq!(quad_count(&world), decorated, "a room that asks");
        world.entity_mut(room).get_mut::<TerrainKeepOut>().unwrap().0 = vec![(Vec2::new(-1000.0, -1000.0), Vec2::new(2000.0, 2000.0))];
        world.run_system(lay).unwrap();
        assert_eq!(quad_count(&world), bare, "the room's keep-out written in place");

        // The cap's picture is written in place at twice the size.
        let cap_picture = world.resource::<GameAssets>().room_dressing.get(ParallaxTheme::new("cave"), RoomDressingPart::Cap).unwrap().clone();
        let before = stamps(&world);
        let larger = Image::new_fill(
            bevy::render::render_resource::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            &[255, 255, 255, 255],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        );
        let _ = world.resource_mut::<Assets<Image>>().insert(&cap_picture, larger);
        world.write_message(AssetEvent::<Image>::Modified { id: cap_picture.id() });
        world.run_system(lay).unwrap();
        assert_ne!(stamps(&world), before, "a picture's size written in place (its UVs)");

        // The cap draws another picture.
        let other = world.resource_mut::<Assets<Image>>().add(Image::default());
        world.resource_mut::<GameAssets>().room_dressing.insert(ParallaxTheme::new("cave"), RoomDressingPart::Cap, other.clone());
        world.run_system(lay).unwrap();
        let material = world.entity(room).get::<RoomTerrain>().unwrap().materials[&RoomDressingPart::Cap].clone();
        assert_eq!(
            world.resource::<Assets<ColorMaterial>>().get(&material).unwrap().texture.as_ref(),
            Some(&other),
            "the picture a part draws, moved to another handle"
        );
    }
}
