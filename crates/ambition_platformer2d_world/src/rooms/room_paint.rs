//! The tiles that a map paints in a room.
//!
//! Pictures only: collision never reads them, so they are not in the room's
//! serialized form, in its fingerprint or in a snapshot. Two peers with
//! another picture can play together.

use std::sync::Arc;

use ambition_platformer2d_core as ae;

/// What the map paints in a room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomPaint {
    pub ground: PaintedGround,
    /// In paint order: the first is beneath.
    pub layers: Arc<[PaintedLayer]>,
}

/// When the default look of the ground gives way to the paint (the level
/// field `painted_ground`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintedGround {
    /// Where paint covers all of a piece of ground.
    #[default]
    Auto,
    /// Always: this room has no default look for ground.
    Only,
    /// Never: the default look is drawn below the paint.
    Under,
}

impl PaintedGround {
    pub const NAMES: [&'static str; 3] = ["auto", "only", "under"];

    /// The value with this name ([`Self::NAMES`]).
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "only" => Some(Self::Only),
            "under" => Some(Self::Under),
            _ => None,
        }
    }
}

/// One layer of tiles of one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedLayer {
    pub name: String,
    pub sheet: TileSheet,
    pub place: PaintPlace,
    pub parallax: Option<PaintParallax>,
    pub opacity: f32,
    /// In paint order: the first is beneath.
    pub tiles: Arc<[PaintedTile]>,
}

/// Where a painted layer is among the things of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintPlace {
    /// Behind doors and ladders: a wall.
    Back,
    /// The ground, behind bodies.
    Ground,
    /// In front of bodies. It is fixed in the room: it has no parallax.
    Front,
}

/// How a layer moves with the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintParallax {
    /// 0 is the room itself, 1 stands still on the screen.
    pub factor: ae::Vec2,
    /// Whether a far layer is also smaller.
    pub scales: bool,
}

/// A picture cut into square tiles.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TileSheet {
    /// The asset path of the picture.
    pub image: String,
    /// The side of a tile, the space between two tiles and the space at the
    /// edge, in pixels.
    pub tile: u16,
    pub spacing: u16,
    pub padding: u16,
    /// Linear filter in place of nearest.
    pub smooth: bool,
}

/// One tile of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintedTile {
    /// Its upper left corner in the room, in pixels (y is down).
    pub at: [i32; 2],
    /// Its upper left corner in the picture.
    pub src: [u16; 2],
    /// Bit 0 mirrors it left to right, bit 1 top to bottom.
    pub flip: u8,
}
