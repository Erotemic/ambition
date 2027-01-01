//! Generated sandbox room data.
//!
//! The engine models room geometry as named blocks. The Bevy sandbox decides
//! how to draw each block; the engine only cares about collision semantics.

use crate::geometry::{aabb_from_min_size, Aabb, AabbExt};
use crate::Vec2;

/// Upgrade tier required to blink through a blink wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BlinkWallTier {
    /// Intended to be passable by an early blink-phasing upgrade.
    Soft,
    /// Intended to remain blocked until a stronger blink-phasing upgrade.
    Hard,
}

/// Collision/gameplay meaning of a generated world block.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BlockKind {
    /// Full collision on both axes, and also a hard blocker for blink pathing.
    Solid,
    /// Full collision on both axes, but blink pathing may pass through it when
    /// the player has the matching blink-through upgrade. The destination still
    /// must be open space.
    BlinkWall { tier: BlinkWallTier },
    /// Full collision on both axes, and a hard blocker for blink pathing: no
    /// blink upgrade passes it. It is an OBJECT that stands in the world (an
    /// unbroken crate), not terrain, so a reader that asks for `Solid` alone
    /// does not see it.
    ///
    /// It shares its solidity with `Solid` and `BlinkWall` through
    /// `collision_semantics::is_full_collision_surface`. A solid breakable was
    /// published as `BlinkWall { tier: Hard }` to get that solidity, and so the
    /// hard blink upgrade passed an unbroken crate (Q102, 2026-10-03).
    Barrier,
    /// Landing platform: only solid when the player crosses from above.
    OneWay,
    /// The mirror of [`BlockKind::OneWay`]: only solid when struck from
    /// BELOW. A body falls through it, walks through it, and stands where it
    /// is as if it were not there — and a head that comes up into it hits it.
    ///
    /// and it is not "no collision". A head-bonk is a CONTACT the
    /// collision system produces, so a block with no collision cannot be struck
    /// at all and the reward would vanish with the floor. One-sided solidity is
    /// the only shape that keeps both.
    BonkOnly,
    /// Reset surface. Hitting this returns the player to spawn.
    ///
    /// It is not a damage surface, and the name invites reading it as one.
    /// Touching this flags [`crate::ResetCause::Hazard`] and the body's owner
    /// teleports it home; no health, currency, or i-frame is consulted anywhere
    /// on the road. That is exactly right for a pit floor — falling out is not
    /// something that HIT you — and exactly wrong for a row of spikes, which is
    /// what an author reaching for the word "hazard" usually means.
    ///
    ///  a hazard that HURTS is an authored damage volume
    /// (`PlacementSchema::Hazard` → `ambition_platformer2d::combat::hazards`), which publishes
    /// an ordinary hit and therefore behaves like every other hit in the game.
    /// A whole demo's spike strip was drawn on this variant by mistake; see
    /// `ambition_platformer2d_ldtk::SurfaceContact::ResetToSpawn`.
    Hazard,
    /// Pogo target that refreshes movement resources when struck downward.
    PogoOrb,
    /// Momentum-conversion surface.
    Rebound { impulse: Vec2 },
}

impl BlockKind {
    /// True for authored surfaces that a downward pogo strike may
    /// bounce from.
    ///
    /// Keep this policy centralized so the control-phase pogo helper
    /// and the melee/attack-phase pogo helper cannot drift apart.
    pub fn is_pogo_target(self) -> bool {
        matches!(self, Self::PogoOrb | Self::Rebound { .. })
    }
}

/// A block as a content file states it: a name, a kind, the top-left
/// corner (y grows down) and the size. A game that states a room as data
/// (a fighting stage) writes its blocks in this shape.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredBlock {
    pub name: String,
    pub kind: BlockKind,
    pub at: (f32, f32),
    /// (width, height).
    pub size: (f32, f32),
}

impl AuthoredBlock {
    /// The room's block. Its geometry id is anonymous, as for each block a
    /// fixture constructor makes.
    pub fn block(&self) -> Block {
        Block {
            id: crate::geo_id::GeoId::anon(),
            name: self.name.clone(),
            aabb: aabb_from_min_size(Vec2::new(self.at.0, self.at.1), Vec2::new(self.size.0, self.size.1)),
            kind: self.kind,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    /// Each value a room cannot be built from, named by its field.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.name.trim().is_empty() {
            problems.push("`name` is empty".to_string());
        }
        if !(self.size.0.is_finite() && self.size.0 > 0.0 && self.size.1.is_finite() && self.size.1 > 0.0) {
            problems.push(format!("`size` must be finite and positive, not {:?}", self.size));
        }
        if !(self.at.0.is_finite() && self.at.1.is_finite()) {
            problems.push(format!("`at` must be finite, not {:?}", self.at));
        }
        problems
    }
}

/// One piece of generated room geometry.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Block {
    /// Durable geometry identity (docs/concepts/movement-collision.md). `name` stays the
    /// human label; `id` is what `WorldDelta` ops / the CC6 portal host ref /
    /// traces name. Fixture constructors default to `GeoSource::Anon`; the IR
    /// emission paths assign real sources.
    pub id: crate::geo_id::GeoId,
    pub name: String,
    pub aabb: Aabb,
    pub kind: BlockKind,
    /// Per-frame displacement of this solid (a moving platform's `last_delta`;
    /// `ZERO` for static geometry — the common case). The collision sweep carries
    /// any body resting on the block by this, so "riding a moving platform" is an
    /// emergent property of standing on a moving solid — uniform across every body
    /// (player, clone, enemy, slug), with no per-actor wiring. A static solid is
    /// just the `velocity == ZERO` degenerate case.
    pub velocity: Vec2,
    /// How fast the surface of a still block takes what stands on it, in px/s along the
    /// world's axes: a conveyor belt. The block itself does not move, so the sweeps
    /// and a ledge hang do not read it. The surface-momentum body does not either.
    #[serde(default)]
    pub drag: Vec2,
    /// Placeholder art override. `None` (the default) draws the block through
    /// the shared per-`BlockKind` art.
    ///
    /// That shared art assumes a block's footprint roughly matches its texture's aspect ratio,
    /// which is true for platforms and walls and false for anything a game authors as a long
    /// thin shape — a pole, a beam, a rope. Setting a colour says exactly that, and the render
    /// draws a flat quad instead: an honest placeholder rather than a smear.
    ///
    /// Presentation only — collision never reads it.
    #[serde(default)]
    pub art_color: Option<[f32; 4]>,
}

impl Block {
    /// The live anchor of `face_ref` on this block (see
    /// [`World::resolve_face`]); its id is not checked.
    pub fn face_anchor(&self, face_ref: &crate::GeoFaceRef) -> Option<FaceAnchor> {
        let normal = face_ref.face.normal()?;
        let (center, half) = face_geometry(self.aabb, face_ref.face)?;
        let tangent = crate::frame::tangent_of(normal);
        let along = face_ref.along.clamp(-half, half);
        Some(FaceAnchor {
            origin: center + tangent * along,
            normal,
            velocity: self.velocity,
        })
    }

    /// A total order over blocks that does not depend on which system added a
    /// block first: the durable identity, then the name, then the rectangle.
    ///
    /// Readers take the FIRST block that matches (projectile collision, ledge
    /// grab, collision semantics, held-item support), so the order of a block
    /// list is part of what it says. Geometry contributed at run time comes
    /// from systems that are unordered among themselves, each iterating a
    /// query in storage order, so it is put in this order when it is composed
    /// into a world.
    pub fn canonical_cmp(&self, other: &Self) -> std::cmp::Ordering {
        let rect = |block: &Self| {
            [
                block.aabb.min.x,
                block.aabb.min.y,
                block.aabb.max.x,
                block.aabb.max.y,
            ]
        };
        self.id
            .cmp(&other.id)
            .then_with(|| self.name.cmp(&other.name))
            .then_with(|| {
                rect(self)
                    .iter()
                    .zip(rect(other).iter())
                    .map(|(a, b)| a.total_cmp(b))
                    .find(|order| order.is_ne())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// Draw this block as a flat `[r, g, b, a]` quad instead of the shared art for
    /// its kind — the placeholder for a shape whose sprite has not been made yet.
    #[must_use]
    pub fn with_art_color(mut self, rgba: [f32; 4]) -> Self {
        self.art_color = Some(rgba);
        self
    }

    /// The block's exterior boundary as a closed, exterior-rideable
    /// [`SurfaceChain`] (positive shoelace: outward normals under the shared
    /// `n = (t.y, -t.x)` winding rule). This is what makes a solid block a
    /// SURFACE to the momentum solver — one riding model for authored chains
    /// and ordinary room geometry. Carries the block's `velocity`, so riding
    /// a moving block composes exactly like riding a moving chain.
    pub fn boundary_chain(&self) -> SurfaceChain {
        let min = self.aabb.min;
        let max = self.aabb.max;
        let mut chain = SurfaceChain::closed_loop(
            self.name.clone(),
            vec![
                Vec2::new(min.x, min.y), // top-left (y grows downward)
                Vec2::new(max.x, min.y), // top-right
                Vec2::new(max.x, max.y), // bottom-right
                Vec2::new(min.x, max.y), // bottom-left
            ],
        );
        chain.velocity = self.velocity;
        chain
    }

    pub fn solid(name: impl Into<String>, min: Vec2, size: Vec2) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::Solid,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    pub fn blink_wall(name: impl Into<String>, min: Vec2, size: Vec2, tier: BlinkWallTier) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::BlinkWall { tier },
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    /// A point of the face that looks along `normal`, at `time` of the tick. The
    /// box is where the block is at the end of the tick.
    pub(crate) fn face_at(&self, normal: Vec2, time: f64) -> bevy_math::DVec2 {
        bevy_math::DVec2::new(
            f64::from(if normal.x > 0.0 { self.aabb.max.x } else { self.aabb.min.x }),
            f64::from(if normal.y > 0.0 { self.aabb.max.y } else { self.aabb.min.y }),
        ) - self.velocity.as_dvec2() * (1.0 - time)
    }

    /// Test the occupied part of the body against the one-way crossing band.
    pub fn started_above(&self, cell: &crate::frame::material_cast::MaterialCell,
        polygon: &[Vec2], normal: Vec2, start: f64, crossing: f32,
    ) -> Result<bool, crate::frame::thread::Refusal> {
        let points: Vec<_> = polygon.iter().map(|v| v.as_dvec2()).collect();
        let edge = self.face_at(normal, start) - normal.as_dvec2() * f64::from(crossing);
        cell.polygon_in_front_of(&points, 0.0, edge, normal.as_dvec2())
    }

    pub fn one_way(name: impl Into<String>, min: Vec2, size: Vec2) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::OneWay,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    pub fn hazard(name: impl Into<String>, min: Vec2, size: Vec2) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::Hazard,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    pub fn pogo_orb(name: impl Into<String>, center: Vec2, radius: f32) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: Aabb::new(center, Vec2::new(radius, radius)),
            kind: BlockKind::PogoOrb,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    pub fn rebound(name: impl Into<String>, min: Vec2, size: Vec2, impulse: Vec2) -> Self {
        Self {
            id: crate::geo_id::GeoId::anon(),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::Rebound { impulse },
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    /// A solid surface drawn from the shared tiled block-art path (32px tiles
    /// that repeat to fill the footprint) rather than a single stretched sprite.
    ///
    /// This is the constructor a game should reach for when authoring real
    /// surfaces: [`Block::solid`] leaves the block on the `Anon` render source (one
    /// stretched entity sprite, or a flat colored quad fallback), which reads
    /// poorly as ground; a ground/platform reads as tiles. The only difference is
    /// provenance — the block's [`GeoId`](crate::geo_id::GeoId) is stamped
    /// `TileLayer`, which the renderer routes through the tiled path. `layer` names
    /// the tile layer these blocks belong to and `index` disambiguates blocks that
    /// share one layer. Mirrors the manual `block.id = GeoId::tile_layer(..)`
    /// override, promoted to a one-call primitive so "surfaces are tiles" is the
    /// easy default.
    pub fn solid_tiled(
        name: impl Into<String>,
        min: Vec2,
        size: Vec2,
        layer: impl Into<String>,
        index: u16,
    ) -> Self {
        Self {
            id: crate::geo_id::GeoId::tile_layer(layer, index),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::Solid,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }

    /// A one-way (jump-through) platform drawn from the tiled block-art path.
    /// The tiled analogue of [`Block::one_way`]; see [`Block::solid_tiled`] for why
    /// tiles are the surface default.
    pub fn one_way_tiled(
        name: impl Into<String>,
        min: Vec2,
        size: Vec2,
        layer: impl Into<String>,
        index: u16,
    ) -> Self {
        Self {
            id: crate::geo_id::GeoId::tile_layer(layer, index),
            name: name.into(),
            aabb: aabb_from_min_size(min, size),
            kind: BlockKind::OneWay,
            velocity: Vec2::ZERO,
            drag: Vec2::ZERO,
            art_color: None,
        }
    }
}

/// Authored water volume tuning. The simulation reads this when the
/// player is inside the AABB.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaterVolumeSpec {
    /// Multiplier on gravity while submerged (1.0 = normal, 0.25 ≈
    /// "floaty"). Default 0.30.
    pub gravity_scale: f32,
    /// Linear drag coefficient applied to vel each tick while
    /// submerged. 0.0 = no drag, 1.0 = instant stop. Default 0.08.
    pub drag: f32,
    /// Cap on vertical fall speed inside the water. Default 220.
    pub max_fall_speed: f32,
    /// Per-press upward impulse applied when jump is pressed while
    /// submerged AND the player has the `swim` ability. Mario-style:
    /// each press is one stroke; repeated presses rise. Default 240. With the
    /// head out of the water a press is a jump, if that is more.
    pub swim_up_impulse: f32,
}

impl Default for WaterVolumeSpec {
    fn default() -> Self {
        Self {
            gravity_scale: 0.30,
            drag: 0.08,
            max_fall_speed: 220.0,
            swim_up_impulse: 240.0,
        }
    }
}

/// Visual / gameplay flavor of a water region. Backend stays
/// source-agnostic: the runtime only cares about the kind for things
/// like obscuring vision (Murky) or unique tuning. Authoring layer
/// chooses entities or IntGrid per-room based on shape needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaterKind {
    /// Mostly transparent. Player and submerged geometry stay visible.
    Clear,
    /// Opaque-ish; hides what's under the surface.
    Murky,
}

/// One axis-aligned water region on the world grid. Multiple regions
/// may exist in the same room; queries return the first that contains
/// the player AABB.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaterRegion {
    pub aabb: Aabb,
    pub kind: WaterKind,
    pub spec: WaterVolumeSpec,
}

impl WaterRegion {
    pub fn new(aabb: Aabb, kind: WaterKind, spec: WaterVolumeSpec) -> Self {
        Self { aabb, kind, spec }
    }

    /// The contact of a body whose highest point in this water is at `top`.
    /// y grows downward: a top at the surface is barely dipping in
    /// (submersion ≈ 0); a top below it by the body's full `height` is fully
    /// submerged (submersion = 1).
    fn contact(&self, top: f32, height: f32) -> WaterContact {
        let surface_y = self.aabb.top();
        let depth_into_water = (top - surface_y).max(0.0);
        WaterContact {
            kind: self.kind,
            region_aabb: self.aabb,
            surface_y,
            submersion: (depth_into_water / height.max(1.0)).clamp(0.0, 1.0),
            spec: self.spec,
        }
    }
}

/// Do the convex `polygon` and `aabb` overlap by more than a touch? Separating
/// axes: the box's two and each edge normal of the polygon. A shared face or
/// corner is apart, as `Aabb::strict_intersects` has it, so a turned part
/// whose bounds overlap a region it only touches is not in it.
pub fn convex_strictly_overlaps(polygon: &[Vec2], aabb: Aabb) -> bool {
    if polygon.is_empty() { return false; }
    let apart = |axis: Vec2| {
        let (lo, hi) = polygon.iter().map(|p| p.dot(axis))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), d| (lo.min(d), hi.max(d)));
        let corners = [aabb.min, Vec2::new(aabb.max.x, aabb.min.y), aabb.max, Vec2::new(aabb.min.x, aabb.max.y)];
        let (box_lo, box_hi) = corners.iter().map(|p| p.dot(axis))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), d| (lo.min(d), hi.max(d)));
        hi <= box_lo || box_hi <= lo
    };
    if apart(Vec2::X) || apart(Vec2::Y) { return false; }
    let edges = polygon.iter().zip(polygon.iter().cycle().skip(1));
    !edges.map(|(a, b)| (*b - *a).perp()).filter(|n| *n != Vec2::ZERO).any(apart)
}

/// Does `part`'s map keep the root's up as up? A climb moves the body along
/// its own chart's axes, so only such a part admits one.
fn keeps_up(part: &crate::frame::thread::OccupiedPart) -> bool {
    part.to_root.direction(Vec2::NEG_Y).normalize_or_zero().dot(Vec2::NEG_Y) > 0.999
}

/// One region a body's admitted material touches ([`World::regions_touched`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionTouch {
    pub region: TouchedRegion,
    pub response: TouchResponse,
}

/// A region by kind and native index (`World::water_regions`,
/// `World::climbable_regions`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchedRegion {
    Water(usize),
    Climbable(usize),
}

/// What the movement response does with a touched region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchResponse {
    /// The contact the body's response reads.
    Answers,
    /// Touched, but an earlier region of its kind in native order answers.
    Shadowed,
    /// A climbable touched only through a map that turns or flips up: no
    /// climb is admitted, and it grants no passability.
    UpTurned,
}

impl TouchResponse {
    /// Why the response does not read this region (`None`: it does).
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Answers => None,
            Self::Shadowed => Some("an earlier region answers"),
            Self::UpTurned => Some("met through a map that turns up: no climb is admitted"),
        }
    }
}

/// Snapshot of "the player's relationship to water" for one frame.
/// Movement queries this rather than touching the underlying region
/// list, so future water sources (entity, IntGrid, generated) all
/// look identical to the simulator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterContact {
    pub kind: WaterKind,
    pub region_aabb: Aabb,
    /// Top edge of the water region in world coordinates. Lower
    /// y-values mean higher in screen space.
    pub surface_y: f32,
    /// 0.0 ≈ player AABB just dipping into the surface;
    /// 1.0 = player fully submerged (top of body below surface).
    pub submersion: f32,
    pub spec: WaterVolumeSpec,
}

/// Visual / gameplay flavor of a climbable surface. Backend stays
/// source-agnostic: movement only reads `kind` for behavior tweaks
/// (vine sway, ladder-rung snap). Authoring layer chooses entities or
/// IntGrid per-room based on shape needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ClimbableKind {
    /// Rigid ladder; vertical + minor horizontal movement allowed.
    Ladder,
    /// Climbable wall surface (rock face, ivy). Same mechanics, the
    /// kind exists so sprites / sfx can branch.
    Wall,
    /// Hanging vine. Allows pendulum-style sway in a future patch;
    /// for now mechanically identical to Ladder.
    Vine,
}

/// Authored tuning for a climbable region. Mirrors `WaterVolumeSpec`
/// so authoring layers can opt into per-region tuning when the
/// default needs an override.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClimbableSpec {
    /// Vertical climb speed (px/sec). Default 180 — slower than walk
    /// (≈ 360) so climbing reads as a deliberate movement choice.
    pub climb_speed: f32,
    /// Horizontal climb speed as a share of `climb_speed`. 0.0 locks the
    /// body to the climbable's axis. Default 1.0: moving sideways on a
    /// ladder is as fast as climbing it (Jon, 2026-12-04, after 0.25 read as
    /// stuck).
    pub strafe_factor: f32,
}

impl Default for ClimbableSpec {
    fn default() -> Self {
        Self {
            climb_speed: 180.0,
            strafe_factor: 1.0,
        }
    }
}

/// One axis-aligned climbable region. Multiple regions may exist in
/// the same room; queries return the first that contains the player
/// AABB.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ClimbableRegion {
    pub aabb: Aabb,
    pub kind: ClimbableKind,
    pub spec: ClimbableSpec,
}

impl ClimbableRegion {
    pub fn new(aabb: Aabb, kind: ClimbableKind, spec: ClimbableSpec) -> Self {
        Self { aabb, kind, spec }
    }

    /// The contact of a body on this region. Its box and metrics stay in
    /// the region's own chart: climb passability is bound to the native
    /// blocks inside it.
    fn contact(&self) -> ClimbableContact {
        ClimbableContact {
            kind: self.kind,
            region_aabb: self.aabb,
            top_y: self.aabb.top(),
            bottom_y: self.aabb.bottom(),
            center_x: 0.5 * (self.aabb.min.x + self.aabb.max.x),
            spec: self.spec,
        }
    }

    /// Convenience: ladder with default spec.
    pub fn ladder(aabb: Aabb) -> Self {
        Self::new(aabb, ClimbableKind::Ladder, ClimbableSpec::default())
    }
}

/// Snapshot of "the player's relationship to a climbable surface" for
/// one frame. Mirrors `WaterContact`'s shape so the simulator's
/// climbable handling can stay symmetric.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClimbableContact {
    pub kind: ClimbableKind,
    pub region_aabb: Aabb,
    /// Top edge of the climbable region. Used by movement to detect
    /// "stepping off the top of a ladder onto solid ground".
    pub top_y: f32,
    pub bottom_y: f32,
    /// X-center of the region. Movement may snap the player to this
    /// for ladder-rung-style alignment.
    pub center_x: f32,
    pub spec: ClimbableSpec,
}

/// Gameplay meaning of a [`SurfaceChain`]. Deliberately tiny — semantics grow
/// when content demands them (design-balance: knobs when use cases land).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SurfaceKind {
    /// A rideable ground surface (slopes, hills, loop tracks).
    Ground,
    /// A closed convex outline that is solid inside: what a portal pair
    /// carries of a block when it turns it (`glue_portal_pair`), which a box
    /// cannot be. Its edges that face up are ground as any line's are; a body
    /// in it is put out the shortest way (`crate::solid_lines`).
    Solid,
}

/// One endpoint/vertex participating in a [`SurfaceJunction`].
///
/// Most junctions connect repeated occurrences inside their owning chain and
/// use `Local`. `Chain` connects a different authored chain, which lets a
/// continuous floor split into a raised ramp without requiring an airborne
/// hop or a demo-specific transfer system.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum SurfacePort {
    /// Vertex on the chain that owns the junction declaration.
    Local(usize),
    /// Vertex on another authored chain in `World::chains`.
    Chain { chain: usize, vertex: usize },
}

impl SurfacePort {
    pub fn local(vertex: usize) -> Self {
        Self::Local(vertex)
    }

    pub fn chain(chain: usize, vertex: usize) -> Self {
        Self::Chain { chain, vertex }
    }
}

/// One topological switch shared by coincident vertices, potentially across
/// multiple authored [`SurfaceChain`]s.
///
/// A port is a route occurrence, not merely a screen-space point. The follower
/// preserves the authored continuation unless meaningful directional input is
/// better aligned with another port's LOOKAHEAD direction. This expresses
/// classic 2.5D loop mouths and floor/ramp forks without geometric ambiguity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SurfaceJunction {
    pub ports: Vec<SurfacePort>,
}

impl SurfaceJunction {
    /// Declare a switch among repeated vertices on the owning chain.
    pub fn new(vertices: Vec<usize>) -> Self {
        Self {
            ports: vertices.into_iter().map(SurfacePort::Local).collect(),
        }
    }

    /// Declare a switch whose ports may span authored chains.
    pub fn across(ports: Vec<SurfacePort>) -> Self {
        Self { ports }
    }
}

/// The local frame of a chain at an arc-length position: where you are, which
/// way the surface runs, which way is off the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceFrame {
    pub point: Vec2,
    /// Unit tangent along increasing arc length.
    pub tangent: Vec2,
    /// Unit outward normal — `(t.y, -t.x)`, the side a body rides on. Matches
    /// the [`crate::collision_semantics::Contact`] winding (a floor chain
    /// authored left→right has tangent `(1,0)` and normal `(0,-1)` = up).
    pub normal: Vec2,
    /// Index of the segment this frame lies on.
    pub segment: usize,
}

/// Conventions:
/// - One-sided by winding: bodies ride the `+normal` side, where
///   `normal = (t.y, -t.x)`. Author floors left→to→right (normals up, with y
///   growing downward). A rideable loop INTERIOR is a closed chain with
///   negative shoelace [`SurfaceChain::signed_area`].
/// - Normals are DERIVED, never authored — a validator checks the geometry
///   instead ([`SurfaceChain::validate`]), so inverted normals /
///   discontinuous joins can't masquerade as physics bugs.
/// - `velocity` is the chain's own per-frame motion (a moving surface's
///   `last_delta`, like [`Block::velocity`]); contact carry falls out of the
///   contact frame, not a special case.
/// - The surface-momentum rider rides a chain on its law. A walking (axis
///   swept) body stands on a segment within its slope limit as a one-way
///   floor and passes the rest (`crate::walkable_lines`); its box never
///   sweeps against a chain.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SurfaceChain {
    pub name: String,
    /// Polyline vertices. For a `closed` chain the last point connects back
    /// to the first (do NOT duplicate the first point at the end).
    pub points: Vec<Vec2>,
    pub closed: bool,
    pub kind: SurfaceKind,
    /// Optional per-segment simulated-depth lanes for 2.5D track crossings.
    ///
    /// Empty means every segment lives on lane `0`. Non-empty vectors must have
    /// exactly [`Self::segment_count`] entries. Riding remains one-dimensional by
    /// arc length; presentation draws negative lanes behind the player and
    /// positive lanes in front. An airborne rider retains its current lane and
    /// collides only with segments on that same lane. Route traversal may move a
    /// rider between lanes without an airborne collision, while solid blocks
    /// remain depth-agnostic. Proper geometric intersections stay invalid;
    /// junctions connect repeated/coincident vertex occurrences.
    #[serde(default)]
    pub depth_lanes: Vec<i8>,
    /// Explicit topological route switches.
    ///
    /// Empty is the ordinary polyline case. Local ports distinguish repeated
    /// visits to one projected point (a loop mouth); external ports connect
    /// another authored chain (a floor splitting into a ramp). Geometric
    /// proximity alone never creates a branch.
    #[serde(default)]
    pub junctions: Vec<SurfaceJunction>,
    /// Per-frame displacement of this surface (`ZERO` for static geometry).
    pub velocity: Vec2,
    /// This chain is the top of the ground: the earth beneath it, down to the
    /// room's floor, is drawn filled. Presentation only; what collides is the
    /// chain. A hill a rider climbs is a line to the solver and a hill to the
    /// eye, and without this it was drawn as a thin strip over empty sky.
    #[serde(default)]
    pub filled: bool,
    /// Painted earth, drawn filled: convex polygons in world space.
    /// Presentation only, like [`Self::filled`] — what collides is the chain.
    ///
    /// A painted terrain layer (the LDtk `Terrain` IntGrid) lowers to several
    /// chains, one per stretch of outline, and the earth they bound goes on
    /// the first of them, so a region is drawn exactly as it was painted:
    /// overhangs, caves and all, where [`Self::filled`] can only fill DOWN.
    #[serde(default)]
    pub earth: Vec<Vec<Vec2>>,
    /// The chain is not drawn: the art of the room draws what it is (a
    /// stair's steps, a ramp of planks). Presentation only.
    #[serde(default)]
    pub hidden: bool,
    /// How a walking body that stands on other ground steps onto this line
    /// where the two meet (`crate::walkable_lines`).
    #[serde(default)]
    pub boarding: Boarding,
    /// How far the line turned this tick (radians, `+` turns `+x` toward
    /// `+y`), about `pivot`, after it moved by `velocity`: a turning
    /// platform. Zero for a line that does not turn.
    #[serde(default)]
    pub turn: f32,
    /// The point it turned about, where it is now.
    #[serde(default)]
    pub pivot: Vec2,
    /// The body this line is part of (a mount's back), by the key that body
    /// casts its material with (`MaterialCast::carried_by`). That body does
    /// not collide with it: the line moves with it and lies inside it, and a
    /// body cut by a portal saw its own line cross the cut already inside its
    /// material, which no search can resolve.
    #[serde(default)]
    pub carrier: Option<u64>,
    /// The line's points as the tick began, when its SHAPE changed this tick
    /// (a support a sheet draws, which stretches and bends as it is drawn):
    /// each point went in a straight line from here to its place in `points`
    /// over the tick. A place on such a line is a segment and a fraction
    /// along it, not a distance, because the line's length changes. Empty for
    /// a line that keeps its shape, whose motion is `velocity` and `turn`
    /// alone. When it is set, `velocity`, `turn` and `pivot` are only the
    /// rigid fit that the continuous sweeps read (SUP1 has not moved those);
    /// carry, support, ledges, point velocity and bounds read the shape.
    #[serde(default)]
    pub shape_before: Vec<Vec2>,
}

/// How a walking body standing on other ground steps onto a line where they
/// meet. A body that falls onto a line lands on it either way, and a body on
/// a line keeps to it while it goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Boarding {
    /// It walks onto it: a ramp, a hill, a ramp up to a plinth.
    #[default]
    Auto,
    /// Only while it holds up: a stair beside a street, so the street can be
    /// walked past the foot of the stair.
    Up,
}

impl SurfaceChain {
    /// Where the point of the line that was at `p` a tick ago is now: moved by
    /// `velocity`, then turned by `turn` about `pivot`. What a body standing
    /// on it at `p` is carried to. A line whose shape changed carries `p` by
    /// its material place: the same fraction along the same segment.
    pub fn carried(&self, p: Vec2) -> Vec2 {
        if self.deforms() {
            let (segment, u) = self.place_before(p);
            return p + self.travel_at(segment, u);
        }
        let moved = p + self.velocity;
        if self.turn == 0.0 {
            return moved;
        }
        let (sin, cos) = self.turn.sin_cos();
        let r = moved - self.pivot;
        self.pivot + Vec2::new(r.x * cos - r.y * sin, r.x * sin + r.y * cos)
    }

    /// Does the line move this tick?
    pub fn moves(&self) -> bool {
        self.velocity != Vec2::ZERO || self.turn != 0.0 || self.deforms()
    }

    /// Does the line's shape change this tick ([`Self::shape_before`])?
    pub fn deforms(&self) -> bool {
        self.shape_before.len() == self.points.len() && self.shape_before != self.points
    }

    /// Segment `i` as the tick began.
    pub fn segment_before(&self, i: usize) -> (Vec2, Vec2) {
        if !self.deforms() {
            let (a, b) = self.segment(i);
            return (self.carried_back(a), self.carried_back(b));
        }
        let n = self.shape_before.len();
        (self.shape_before[i % n], self.shape_before[(i + 1) % n])
    }

    /// Where a rigid line's point now was as the tick began.
    fn carried_back(&self, p: Vec2) -> Vec2 {
        if self.turn == 0.0 {
            return p - self.velocity;
        }
        let (sin, cos) = (-self.turn).sin_cos();
        let r = p - self.pivot;
        self.pivot + Vec2::new(r.x * cos - r.y * sin, r.x * sin + r.y * cos) - self.velocity
    }

    /// The material place of `p` on the line as the tick began: the nearest
    /// segment and how far along it (`0..=1`). Ties go to the lower segment.
    pub fn place_before(&self, p: Vec2) -> (usize, f32) {
        let mut best = (0, 0.0, f32::INFINITY);
        for segment in 0..self.segment_count() {
            let (a, b) = self.segment_before(segment);
            let edge = b - a;
            let u = if edge.length_squared() > 0.0 { ((p - a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
            let distance = p.distance_squared(a + edge * u);
            if distance < best.2 {
                best = (segment, u, distance);
            }
        }
        (best.0, best.1)
    }

    /// How far the material point `u` along `segment` travelled this tick.
    /// For a line whose shape changed, the two ends of a segment travel apart
    /// and a point between them goes the same fraction of each.
    pub fn travel_at(&self, segment: usize, u: f32) -> Vec2 {
        if !self.deforms() {
            let (a, b) = self.segment(segment);
            let p = a + (b - a) * u;
            return p - self.carried_back(p);
        }
        let (a0, b0) = self.segment_before(segment);
        let (a1, b1) = self.segment(segment);
        (a1 - a0) * (1.0 - u) + (b1 - b0) * u
    }

    /// Segment `i` at `time` in the tick (`0` as it began, `1` now), in the
    /// shared comparison clock: a rigid line turned and moved back, a line
    /// whose shape changed with each end the same fraction of its way.
    pub fn segment_at_time(&self, i: usize, time: f64) -> Result<(bevy_math::DVec2, bevy_math::DVec2), crate::frame::NumericFault> {
        use crate::frame::NumericFault;
        if !time.is_finite() || !self.turn.is_finite() || !self.velocity.is_finite() || (self.turn != 0.0 && !self.pivot.is_finite()) {
            return Err(NumericFault::NonFinite);
        }
        if !(0.0..=1.0).contains(&time) || i >= self.segment_count() { return Err(NumericFault::InvalidFrame); }
        let (a, b) = self.segment(i);
        if self.deforms() {
            let (a0, b0) = self.segment_before(i);
            let at = |p0: Vec2, p1: Vec2| p0.as_dvec2() + (p1.as_dvec2() - p0.as_dvec2()) * time;
            return Ok((at(a0, a), at(b0, b)));
        }
        let rotation = crate::frame::rotation_ending_at(f64::from(self.turn), time);
        let at = |p: Vec2| self.pivot.as_dvec2() + rotation * (p.as_dvec2() - self.pivot.as_dvec2())
            - self.velocity.as_dvec2() * (1.0 - time);
        Ok((at(a), at(b)))
    }

    /// This chain with the part inside `hole` cut out (a portal's opening on
    /// a slope): the pieces that are left, each an open chain with this one's
    /// name, kind, motion and boarding. A closed loop, a chain with junctions
    /// or depth lanes is left whole: no portal is opened on one yet.
    pub fn without(&self, hole: &crate::frame::FaceRect) -> Vec<SurfaceChain> {
        if self.closed || !self.junctions.is_empty() || !self.depth_lanes.is_empty() || self.points.len() < 2 {
            return vec![self.clone()];
        }
        // A changing line's pieces keep their material history: each point of
        // a piece is where it was at the tick's start, the same place along
        // the same segment of `shape_before` (SUP1). The whole line's history
        // on a piece of it paired its segments with the wrong ones.
        let deforms = self.deforms();
        let before = |i: usize, t: f32| {
            let (a, b) = (self.shape_before[i], self.shape_before[i + 1]);
            a + (b - a) * t
        };
        let mut pieces: Vec<(Vec<Vec2>, Vec<Vec2>)> = Vec::new();
        let mut current = (vec![self.points[0]], Vec::new());
        if deforms { current.1.push(self.shape_before[0]); }
        let mut cut = false;
        for (i, pair) in self.points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            match hole.clip_segment(a, b) {
                None => {
                    current.0.push(b);
                    if deforms { current.1.push(self.shape_before[i + 1]); }
                }
                Some((t0, t1)) => {
                    cut = true;
                    if t0 > 0.0 {
                        current.0.push(a + (b - a) * t0);
                        if deforms { current.1.push(before(i, t0)); }
                    }
                    pieces.push(std::mem::take(&mut current));
                    if t1 < 1.0 {
                        current = (vec![a + (b - a) * t1, b], Vec::new());
                        if deforms { current.1 = vec![before(i, t1), self.shape_before[i + 1]]; }
                    }
                }
            }
        }
        if !cut {
            return vec![self.clone()];
        }
        pieces.push(current);
        pieces
            .into_iter()
            .filter(|(points, _)| points.len() >= 2 && points.windows(2).any(|w| (w[1] - w[0]).length() > 1.0e-3))
            .map(|(points, shape_before)| SurfaceChain {
                points,
                shape_before,
                junctions: Vec::new(),
                depth_lanes: Vec::new(),
                earth: Vec::new(),
                filled: false,
                ..self.clone()
            })
            .collect()
    }

    pub fn open(name: impl Into<String>, points: Vec<Vec2>) -> Self {
        Self {
            name: name.into(),
            points,
            closed: false,
            kind: SurfaceKind::Ground,
            depth_lanes: Vec::new(),
            junctions: Vec::new(),
            velocity: Vec2::ZERO,
            filled: false,
            earth: Vec::new(),
            hidden: false,
            boarding: Boarding::Auto,
            turn: 0.0,
            pivot: Vec2::ZERO,
            carrier: None,
            shape_before: Vec::new(),
        }
    }

    pub fn closed_loop(name: impl Into<String>, points: Vec<Vec2>) -> Self {
        Self {
            name: name.into(),
            points,
            closed: true,
            kind: SurfaceKind::Ground,
            depth_lanes: Vec::new(),
            junctions: Vec::new(),
            velocity: Vec2::ZERO,
            filled: false,
            earth: Vec::new(),
            hidden: false,
            boarding: Boarding::Auto,
            turn: 0.0,
            pivot: Vec2::ZERO,
            carrier: None,
            shape_before: Vec::new(),
        }
    }

    /// A solid convex outline ([`SurfaceKind::Solid`]), wound so each edge's
    /// outward normal (`(t.y, -t.x)`) points out of it.
    pub fn solid(name: impl Into<String>, mut points: Vec<Vec2>) -> Self {
        let twice_area: f32 = (0..points.len()).map(|i| points[i].perp_dot(points[(i + 1) % points.len()])).sum();
        if twice_area < 0.0 {
            points.reverse();
        }
        Self { kind: SurfaceKind::Solid, hidden: true, ..Self::closed_loop(name, points) }
    }

    pub fn segment_count(&self) -> usize {
        if self.points.len() < 2 {
            0
        } else if self.closed {
            self.points.len()
        } else {
            self.points.len() - 1
        }
    }

    /// Simulated-depth lane of segment `i` (`0` for ordinary planar track).
    pub fn segment_depth(&self, i: usize) -> i8 {
        self.depth_lanes.get(i).copied().unwrap_or(0)
    }

    /// Attach one simulated-depth lane per segment.
    ///
    /// Validation reports a length mismatch; keeping construction infallible is
    /// consistent with the rest of the authored world IR.
    pub fn with_segment_depths(mut self, depth_lanes: Vec<i8>) -> Self {
        self.depth_lanes = depth_lanes;
        self
    }

    /// Attach explicit route switches between coincident vertex occurrences.
    /// Mark this chain as the top of filled ground (see [`Self::filled`]).
    pub fn as_filled_ground(mut self) -> Self {
        self.filled = true;
        self
    }

    pub fn with_junctions(mut self, junctions: Vec<SurfaceJunction>) -> Self {
        self.junctions = junctions;
        self
    }

    pub fn arc_at_vertex(&self, vertex: usize) -> f32 {
        self.segments()
            .take(vertex)
            .map(|(a, b)| (b - a).length())
            .sum()
    }

    /// The segments in index order, with the closing segment last.
    pub(crate) fn segments(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let closing = if self.closed && self.points.len() >= 2 {
            Some((self.points[self.points.len() - 1], self.points[0]))
        } else {
            None
        };
        self.points.windows(2).map(|pair| (pair[0], pair[1])).chain(closing)
    }

    /// Endpoints of segment `i` (wraps for the closing segment).
    pub fn segment(&self, i: usize) -> (Vec2, Vec2) {
        let a = self.points[i % self.points.len()];
        let b = self.points[(i + 1) % self.points.len()];
        (a, b)
    }

    pub fn segment_length(&self, i: usize) -> f32 {
        let (a, b) = self.segment(i);
        (b - a).length()
    }

    pub fn tangent(&self, i: usize) -> Vec2 {
        let (a, b) = self.segment(i);
        (b - a).normalize_or_zero()
    }

    /// Outward normal of segment `i`: the tangent rotated by the shared
    /// winding rule `n = (t.y, -t.x)`.
    pub fn normal(&self, i: usize) -> Vec2 {
        let t = self.tangent(i);
        Vec2::new(t.y, -t.x)
    }

    /// The oriented surface normal at one time in the published tick.
    pub fn normal_at_time(&self, segment:usize, time:f64) -> Result<Vec2,crate::frame::NumericFault> {
        use crate::frame::{NumericFault,Sim2};
        if !time.is_finite() || !self.turn.is_finite() { return Err(NumericFault::NonFinite); }
        if !(0.0..=1.0).contains(&time) || segment>=self.segment_count() { return Err(NumericFault::InvalidFrame); }
        if self.deforms() {
            let (a,b)=self.segment_at_time(segment,time)?;
            if !a.is_finite() || !b.is_finite() { return Err(NumericFault::NonFinite); }
            let edge=b-a;
            if edge==bevy_math::DVec2::ZERO { return Err(NumericFault::InvalidFrame); }
            return Sim2::IDENTITY.vector_from_wide(bevy_math::DVec2::new(edge.y,-edge.x).normalize());
        }
        let (a,b)=self.segment(segment);
        if !a.is_finite() || !b.is_finite() { return Err(NumericFault::NonFinite); }
        let edge=b.as_dvec2()-a.as_dvec2();
        if edge==bevy_math::DVec2::ZERO { return Err(NumericFault::InvalidFrame); }
        let normal=bevy_math::DVec2::new(edge.y,-edge.x).normalize();
        Sim2::IDENTITY.vector_from_wide(crate::frame::rotation_ending_at(f64::from(self.turn),time)*normal)
    }

    pub fn total_length(&self) -> f32 {
        self.arc_at_vertex(self.segment_count())
    }

    /// The surface frame at arc length `s`. `s` WRAPS on a closed chain and
    /// CLAMPS to the ends of an open one (falling off an open end is the
    /// solver's job, not the geometry's).
    pub fn frame_at(&self, s: f32) -> SurfaceFrame {
        let total = self.total_length();
        debug_assert!(total > 0.0, "frame_at on a degenerate chain");
        let s = if self.closed {
            s.rem_euclid(total)
        } else {
            s.clamp(0.0, total)
        };
        let count = self.segment_count();
        // ⛔ ACCUMULATE, never subtract. The segment's start is the running
        // sum `start += len`, the same additions in the same order as
        // [`Self::arc_at_vertex`] — so a vertex's arc is the SAME float here as
        // there. This walked `s -= len` instead, which rounds differently, and on
        // a long chain (a painted level's outline, ~66k px) the two disagreed by
        // more than the solver's joint nudge: a rider stepped past a joint by
        // `arc_at_vertex`, was told by this it had not, and crossed the same
        // joint forever — frozen at full speed.
        let mut start = 0.0;
        for (i, (a, b)) in self.segments().enumerate() {
            let edge = b - a;
            let len = edge.length();
            let end = start + len;
            if s <= end || i == count - 1 {
                let t = edge.normalize_or_zero();
                let f = if len > 0.0 {
                    ((s - start) / len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return SurfaceFrame {
                    point: a + edge * f,
                    tangent: t,
                    normal: Vec2::new(t.y, -t.x),
                    segment: i,
                };
            }
            start = end;
        }
        unreachable!("segment walk covers the arc length");
    }

    /// Project `p` onto the chain: returns `(arc_length, signed_distance)`
    /// of the closest point, where `signed_distance > 0` means `p` is on the
    /// rideable (`+normal`) side of that segment.
    pub fn project(&self, p: Vec2) -> (f32, f32) {
        let mut best: Option<(f32, f32, f32)> = None; // (|d|, s, signed d)
        let mut arc = 0.0;
        for i in 0..self.segment_count() {
            let (a, b) = self.segment(i);
            let ab = b - a;
            let len_sq = ab.length_squared();
            let t = if len_sq > 0.0 {
                ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let closest = a + ab * t;
            let d = (p - closest).length();
            let signed = (p - closest).dot(self.normal(i));
            let s = arc + ab.length() * t;
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, s, signed));
            }
            arc += ab.length();
        }
        let (_, s, signed) = best.expect("project on a chain with segments");
        (s, signed)
    }

    /// Shoelace signed area of a CLOSED chain (0 for open chains). With the
    /// engine's y-down screen coordinates and the `n = (t.y, -t.x)` winding,
    /// a NEGATIVE area means the normals face the enclosed interior — the
    /// authoring for a rideable loop inside.
    pub fn signed_area(&self) -> f32 {
        if !self.closed || self.points.len() < 3 {
            return 0.0;
        }
        let mut twice_area = 0.0;
        for i in 0..self.points.len() {
            let a = self.points[i];
            let b = self.points[(i + 1) % self.points.len()];
            twice_area += a.x * b.y - b.x * a.y;
        }
        twice_area * 0.5
    }

    /// Authoring validation (the pragmatic tier from `docs/architecture/spatial-model.md`:
    /// catch the geometry that would masquerade as physics bugs). Returns
    /// human-readable problems; empty = valid.
    pub fn validate(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let min_points = if self.closed { 3 } else { 2 };
        if self.points.len() < min_points {
            problems.push(format!(
                "chain '{}': needs at least {min_points} points ({} authored)",
                self.name,
                self.points.len()
            ));
            return problems;
        }
        if self
            .points
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite())
        {
            problems.push(format!("chain '{}': non-finite point", self.name));
            return problems;
        }
        let count = self.segment_count();
        if !self.depth_lanes.is_empty() && self.depth_lanes.len() != count {
            problems.push(format!(
                "chain '{}': depth_lanes has {} entries but the chain has {count} segments",
                self.name,
                self.depth_lanes.len()
            ));
        }
        for (ji, junction) in self.junctions.iter().enumerate() {
            if junction.ports.len() < 2 {
                problems.push(format!(
                    "chain '{}': junction {ji} needs at least two route ports",
                    self.name
                ));
                continue;
            }
            let mut seen = std::collections::BTreeSet::new();
            let mut local_anchor = None;
            for &port in &junction.ports {
                if !seen.insert(port) {
                    problems.push(format!(
                        "chain '{}': junction {ji} repeats port {port:?}",
                        self.name
                    ));
                    continue;
                }
                let SurfacePort::Local(vertex) = port else {
                    // Cross-chain range/coincidence validation needs the World
                    // that owns both chains; the follower still validates the
                    // referenced port when resolving it.
                    continue;
                };
                let Some(point) = self.points.get(vertex) else {
                    problems.push(format!(
                        "chain '{}': junction {ji} local vertex {vertex} is out of range for {} points",
                        self.name,
                        self.points.len()
                    ));
                    continue;
                };
                if let Some((first, anchor)) = local_anchor {
                    if point.distance(anchor) > 1.0e-3 {
                        problems.push(format!(
                            "chain '{}': junction {ji} local vertices are not coincident ({first} at {anchor:?}, {vertex} at {point:?})",
                            self.name
                        ));
                    }
                } else {
                    local_anchor = Some((vertex, *point));
                }
            }
        }
        for i in 0..count {
            if self.segment_length(i) < 1.0e-3 {
                problems.push(format!(
                    "chain '{}': segment {i} is degenerate (zero length) — joins must share \
                     a single vertex, not duplicate it",
                    self.name
                ));
            }
        }
        if self.closed && self.points.first() == self.points.last() && self.points.len() > 1 {
            problems.push(format!(
                "chain '{}': closed chain duplicates its first point at the end — the closing \
                 segment is implicit",
                self.name
            ));
        }
        // Self-intersection: any two non-adjacent segments crossing makes
        // support ambiguous. O(n²) — validation-time only.
        for i in 0..count {
            for j in (i + 2)..count {
                if self.closed && i == 0 && j == count - 1 {
                    continue; // adjacent through the wrap
                }
                let (a1, a2) = self.segment(i);
                let (b1, b2) = self.segment(j);
                if segments_cross(a1, a2, b1, b2) {
                    problems.push(format!(
                        "chain '{}': segments {i} and {j} cross — self-intersecting surface",
                        self.name
                    ));
                }
            }
        }
        problems
    }
}

/// Strict proper-crossing test (shared endpoints / collinear touches don't count).
fn segments_cross(a1: Vec2, a2: Vec2, b1: Vec2, b2: Vec2) -> bool {
    fn orient(a: Vec2, b: Vec2, c: Vec2) -> f32 {
        (b - a).perp_dot(c - a)
    }
    let d1 = orient(b1, b2, a1);
    let d2 = orient(b1, b2, a2);
    let d3 = orient(a1, a2, b1);
    let d4 = orient(a1, a2, b2);
    (d1 * d2 < 0.0) && (d3 * d4 < 0.0)
}

impl crate::spatial::Spatial for Block {
    fn spatial_bounds(&self) -> Aabb {
        self.aabb
    }
    fn swept_bounds(&self) -> Aabb {
        if !self.velocity.is_finite() || !self.aabb.min.is_finite() || !self.aabb.max.is_finite() {
            return crate::layered::UNBOUNDED;
        }
        Aabb { min:self.aabb.min.min(self.aabb.min-self.velocity),max:self.aabb.max.max(self.aabb.max-self.velocity) }
    }
}

impl crate::spatial::Spatial for SurfaceChain {
    fn spatial_bounds(&self) -> Aabb {
        crate::layered::bounds_of(&self.points)
    }
    fn swept_bounds(&self) -> Aabb {
        let rigid = surface_swept_bounds(&self.points, self.velocity, self.turn, self.pivot);
        if !self.deforms() {
            return rigid;
        }
        // Each point went straight from its start to its end, so the two
        // shapes' bounds hold every place between, a shrink's old extent too.
        let before = crate::layered::bounds_of(&self.shape_before);
        if !before.min.is_finite() || !before.max.is_finite() {
            return crate::layered::UNBOUNDED;
        }
        Aabb { min: rigid.min.min(before.min), max: rigid.max.max(before.max) }
    }
}

impl crate::layered::SpatialMotion for Block {
    fn moves(&self) -> bool {
        self.velocity != Vec2::ZERO
    }
}

impl crate::layered::SpatialMotion for SurfaceChain {
    fn moves(&self) -> bool {
        SurfaceChain::moves(self)
    }
}

fn surface_swept_bounds(points: &[Vec2], velocity: Vec2, turn: f32, pivot: Vec2) -> Aabb {
    if !velocity.is_finite() || !turn.is_finite() || (turn != 0.0 && !pivot.is_finite()) {
        return crate::layered::UNBOUNDED;
    }
    let bounds = crate::layered::bounds_of(points);
    if !bounds.min.is_finite() || !bounds.max.is_finite() {
        return crate::layered::UNBOUNDED;
    }
    if turn == 0.0 {
        let min = bounds.min.min(bounds.min - velocity);
        let max = bounds.max.max(bounds.max - velocity);
        return Aabb {
            min: Vec2::new(min.x.next_down(), min.y.next_down()),
            max: Vec2::new(max.x.next_up(), max.y.next_up()),
        };
    }
    let radius = points.iter().map(|p| p.as_dvec2().distance(pivot.as_dvec2())).fold(0.0_f64, f64::max);
    let radius = Vec2::splat((radius as f32).next_up());
    let min = pivot.min(pivot - velocity) - radius;
    let max = pivot.max(pivot - velocity) + radius;
    Aabb {
        min: Vec2::new(min.x.next_down(), min.y.next_down()),
        max: Vec2::new(max.x.next_up(), max.y.next_up()),
    }
}

/// Complete generated room spec.
///
/// Engine-side `World` carries only simulation primitives: blocks,
/// source-agnostic water + climbable regions, surface chains, and the room's
/// nominal size / spawn / display name. Authored entities (hazards, pickups,
/// chests, enemies, bosses, NPCs, switches, labels) live on the
/// sandbox-side `RoomSpec` in per-family Vecs — see
/// `crate::rooms::RoomSpec` in `ambition_platformer2d_actor`. The engine has no
/// authored-entity IR.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct World {
    pub name: String,
    pub size: Vec2,
    pub spawn: Vec2,
    /// One shared list for the room, and a layer per world over it
    /// ([`crate::layered::Layered`]): what a body in a portal pair meets is
    /// the room's world with a few blocks hidden and a few added.
    pub blocks: crate::layered::Layered<Block>,
    /// Source-agnostic water regions. Authoring may come from LDtk
    /// entities, an LDtk IntGrid water layer, or generated content.
    /// Movement only reads this list (via `water_at`), never the
    /// upstream sources.
    pub water_regions: Vec<WaterRegion>,
    /// Source-agnostic climbable regions (ladders, vines, climbable
    /// walls). Same authoring contract as `water_regions`: the
    /// simulator only queries `climbable_at`, never iterates this list
    /// directly.
    pub climbable_regions: Vec<ClimbableRegion>,
    /// Rideable surface chains. EMPTY for every room with no slope, and the
    /// zero-chain case returns at once. The surface-momentum rider rides them;
    /// a walking body stands on the ones within its slope limit, as one-way
    /// floors (`walkable_lines`).
    pub chains: crate::layered::Layered<SurfaceChain>,
    /// How far past `size` a body may travel on each axis before the world
    /// declares it gone. See [`WorldEdgeMargins`].
    #[serde(default)]
    pub edges: WorldEdgeMargins,
    /// A one-way support that pinches a body lets go of it (the body falls
    /// through), rather than reporting the pinch for the body's crush
    /// response: the crush policy's `one_way_yields`, which the game sets on
    /// every room it builds. On unless a game says otherwise.
    #[serde(default = "one_way_yields_by_default")]
    pub one_way_yields: bool,
}

fn one_way_yields_by_default() -> bool {
    true
}

/// HOW FAR PAST THE WORLD A BODY MAY GET BEFORE THE WORLD IS DONE WITH IT, per
/// axis role.
///
/// ⭐⭐ **the engine owns the GEOMETRY; the game owns the MEANING.** Exceeding a
/// margin emits [`crate::ResetCause::LeftTheWorld`] and nothing more — a
/// platform fighter loses a stock, a platformer respawns from a pit, Ambition
/// calls it out of bounds. One engine fact, three games.
///
/// ⛔⛔ **named for the AXIS ROLE, never for a genre.** These fields were
/// `blast_margin` / `side_blast_margin` / `ceiling_blast_margin` until
/// 2026-08-22, which put a platform-fighter noun in every world in the tree —
/// Mary-O's `World` had a `blast_margin`, and so did TwinTrack's. The number was
/// always generic; only the word was not. (Jon's ruling,
/// 2026-08-22, in `docs/planning/maintainer-decisions.md`.)
///
/// ⛔ readers DESTRUCTURE this exhaustively — see `apply_world_hazard_gate` — so
/// a fourth axis is a compile error at every gate rather than a comparison
/// somebody forgot to add. Same shape as `CapabilityLanes`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldEdgeMargins {
    /// Along the fall direction: the pit floor. Always present, because every
    /// world has a bottom a body can be gone past.
    #[serde(default = "WorldEdgeMargins::default_fall")]
    pub fall: f32,
    /// Across the fall direction, both ways.
    ///
    /// Opt-in because the two genres this engine serves disagree completely
    /// about what a side edge MEANS. A platformer walking off the left edge of
    /// a room is transitioning to the next room, and killing there would break
    /// every corridor in the game. A platform fighter thrown off the left edge
    /// has lost a stock — and that is where a platform fighter loses MOST of
    /// them, which is why a fall-direction-only margin is not enough for one.
    #[serde(default)]
    pub side: Option<f32>,
    /// AGAINST the fall direction — the one a strong upward launch scores on.
    /// `None` (the default) means a body can rise forever, which is correct for
    /// a platformer with tall rooms.
    #[serde(default)]
    pub rise: Option<f32>,
}

impl WorldEdgeMargins {
    /// The fall margin a world gets when nobody authors one, and the value every
    /// world used when the number was a literal in two copies of the
    /// out-of-bounds gate. Generous: a platformer wants a body that fell in a
    /// pit to be gone, not a body that clipped a corner to be dead.
    pub const DEFAULT_FALL: f32 = 200.0;

    /// `serde` default so every world serialized before the margin was
    /// authorable still deserializes with the behaviour it was saved under.
    fn default_fall() -> f32 {
        Self::DEFAULT_FALL
    }
}

impl Default for WorldEdgeMargins {
    fn default() -> Self {
        Self {
            fall: Self::DEFAULT_FALL,
            side: None,
            rise: None,
        }
    }
}

/// First collision along a swept body path.
#[derive(Clone, Copy, Debug)]
pub struct SweepHit<'a> {
    pub block: &'a Block,
    /// Normalized time along the requested delta, in `[0, 1]`.
    pub time_of_impact: f32,
    /// Contact normal reported for the moving body by the underlying shape cast.
    pub normal1: Vec2,
}

/// The source collider remains in its authored world chart.
#[derive(Clone, Copy, Debug)]
pub enum MaterialCollider<'a> {
    Block(&'a Block),
    Chain { chain: &'a SurfaceChain, index: usize, segment: usize },
    /// An end of an opening the body goes through, or the no-worse floor
    /// beside it (portal P3, [`crate::frame::material_cast::RimObstacle`]).
    Rim(crate::frame::material_cast::RimObstacle),
}

impl MaterialCollider<'_> {
    /// Prove that the full source stays outside this obstacle after contact.
    /// Curved or rotating shapes retain the continuous solver's result.
    pub fn clears_material_contact(self, cell: &crate::frame::material_cast::MaterialCell,
        polygon: &[Vec2], hit: &crate::frame::material_cast::MaterialCastHit, time_span: f64,
    ) -> Result<bool, crate::frame::NumericFault> {
        match self {
            Self::Block(block) => {
                let a = block.aabb;
                cell.clears_obstacle(polygon, &[a.min, Vec2::new(a.max.x, a.min.y), a.max,
                    Vec2::new(a.min.x, a.max.y)], block.velocity, hit, time_span)
            }
            Self::Chain { chain, segment, .. } if chain.turn == 0.0 && !chain.deforms() => {
                if chain.closed && chain.kind == SurfaceKind::Solid {
                    cell.clears_obstacle(polygon, &chain.points, chain.velocity, hit, time_span)
                } else {
                    let (a, b) = chain.segment(segment);
                    cell.clears_obstacle(polygon, &[a, b], chain.velocity, hit, time_span)
                }
            }
            _ => Ok(false),
        }
    }

    pub(crate) fn cmp_identity(self, other: Self) -> std::cmp::Ordering {
        match (self, other) {
            (MaterialCollider::Block(a),MaterialCollider::Block(b)) => a.id.cmp(&b.id)
                .then_with(|| a.aabb.min.x.total_cmp(&b.aabb.min.x))
                .then_with(|| a.aabb.min.y.total_cmp(&b.aabb.min.y))
                .then_with(|| a.aabb.max.x.total_cmp(&b.aabb.max.x))
                .then_with(|| a.aabb.max.y.total_cmp(&b.aabb.max.y)),
            (MaterialCollider::Block(_),MaterialCollider::Chain { .. }) => std::cmp::Ordering::Less,
            (MaterialCollider::Chain { .. },MaterialCollider::Block(_)) => std::cmp::Ordering::Greater,
            (MaterialCollider::Chain { chain:a,segment:i,.. },MaterialCollider::Chain { chain:b,segment:j,.. }) => a.name.cmp(&b.name).then(i.cmp(&j)),
            (MaterialCollider::Rim(a),MaterialCollider::Rim(b)) => a.cmp_identity(&b),
            (MaterialCollider::Rim(_),_) => std::cmp::Ordering::Greater,
            (_,MaterialCollider::Rim(_)) => std::cmp::Ordering::Less,
        }
    }

    pub fn source(self) -> crate::collision_semantics::ContactSource {
        match self {
            Self::Block(block) => crate::collision_semantics::ContactSource::Block { kind: block.kind, id: block.id.clone() },
            Self::Chain { index, segment, .. } => crate::collision_semantics::ContactSource::Chain { chain: index as u32, segment: segment as u32 },
            Self::Rim(rim) => crate::collision_semantics::ContactSource::Rim { link: rim.link, end: rim.end },
        }
    }

    /// The drag of a belt, px/s in the world, less the part that goes into the
    /// face with this `normal`: a belt does not push what is at its end.
    fn drag_along(self, normal: Vec2) -> Vec2 {
        match self { Self::Block(block) => block.drag - normal * block.drag.dot(normal), _ => Vec2::ZERO }
    }

    pub fn displacement(self) -> Vec2 {
        match self { Self::Block(block) => block.velocity, Self::Chain { chain, .. } => chain.velocity, Self::Rim(rim) => rim.displacement }
    }

    /// The tick's displacement of the surface's material at a contact
    /// (`point` where the surface is at `time`): [`Self::displacement`], except
    /// on a line whose shape changes, whose ends travel apart, and on a line
    /// that turns, whose point at `point` also goes round its pivot (the
    /// per-tick rate of [`Self::velocity_at`]'s law). Without the turn a bar
    /// spinning about a still pivot read as still, and every contact it made
    /// read as separating.
    pub fn displacement_at(self, point: Vec2, time: f64) -> Vec2 {
        match self {
            Self::Chain { chain, segment, .. } if chain.deforms() => {
                let Ok((a, b)) = chain.segment_at_time(segment, time.clamp(0.0, 1.0)) else { return chain.velocity };
                let edge = b - a;
                let u = if edge.length_squared() > 0.0 { ((point.as_dvec2() - a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                chain.travel_at(segment, u as f32)
            }
            Self::Chain { chain, .. } if chain.turn != 0.0 => {
                let pivot = chain.pivot.as_dvec2() - chain.velocity.as_dvec2() * (1.0 - time.clamp(0.0, 1.0));
                let r = point.as_dvec2() - pivot;
                (chain.velocity.as_dvec2() + bevy_math::DVec2::new(-r.y, r.x) * f64::from(chain.turn)).as_vec2()
            }
            Self::Rim(rim) if rim.turn != 0.0 => {
                let pivot = rim.pivot.as_dvec2() - rim.displacement.as_dvec2() * (1.0 - time.clamp(0.0, 1.0));
                let r = point.as_dvec2() - pivot;
                (rim.displacement.as_dvec2() + bevy_math::DVec2::new(-r.y, r.x) * f64::from(rim.turn)).as_vec2()
            }
            _ => self.displacement(),
        }
    }

    /// How far the material point under `contact` travels in this tick,
    /// pulled back into the cast body's root chart: the surface's own step,
    /// less what each portal on the path carries (`uncarry_displacement`). A
    /// step has no clock, so a surface, an aperture and the body compare in
    /// it whatever pace each one's room runs at.
    pub fn step_in_root(self, contact: &crate::frame::material_cast::MaterialCastHit,
        admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    ) -> Result<Vec2, crate::frame::thread::Refusal> {
        let step = self.displacement_at(contact.world_point, contact.world_time);
        match admission.filter(|_| !contact.path.is_empty()) {
            Some(links) => links.uncarry_displacement(&contact.path, contact.world_point, step, contact.world_time),
            None => contact.map.inverse().and_then(|inverse| inverse.vector(step)).map_err(|fault|
                crate::frame::thread::Refusal { path: contact.path.clone(), link: None,
                    reason: crate::frame::thread::RefusalReason::Numeric(fault) }),
        }
    }

    /// The surface's velocity at `contact` in the cast body's root chart, on
    /// the caller's clock: [`Self::step_in_root`] over the caller's own `dt`,
    /// and the drag of a belt.
    /// A body in a room at half pace passes half the shared tick, so a
    /// surface or aperture that moves with it reads its own speed, not twice
    /// or half of it.
    pub fn velocity_in_root(self, contact: &crate::frame::material_cast::MaterialCastHit,
        dt: f32, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    ) -> Result<Vec2, crate::frame::thread::Refusal> {
        let numeric = |reason| {
            let mut path = contact.path.clone();
            let link = path.pop();
            crate::frame::thread::Refusal { path, link, reason: crate::frame::thread::RefusalReason::Numeric(reason) }
        };
        let step = self.step_in_root(contact, admission)?;
        let normal = contact.map.vector(contact.normal).map_err(numeric)?.normalize_or_zero();
        let mut drag = self.drag_along(normal);
        if drag != Vec2::ZERO {
            drag = contact.map.inverse().and_then(|inverse| inverse.vector(drag)).map_err(numeric)?;
        }
        if !step.is_finite() || !dt.is_finite() { return Err(numeric(crate::frame::NumericFault::NonFinite)); }
        if step == Vec2::ZERO { return Ok(drag); }
        if dt <= 0.0 { return Err(numeric(crate::frame::NumericFault::InvalidFrame)); }
        crate::frame::Sim2::IDENTITY.vector_from_wide(step.as_dvec2() / f64::from(dt) + drag.as_dvec2()).map_err(numeric)
    }

    /// Surface speed at the physical contact point, in world units per second.
    pub fn velocity_at(self, point: Vec2, dt: f32, time: f64) -> Result<Vec2, crate::frame::NumericFault> {
        use crate::frame::{NumericFault, Sim2};
        let displacement = self.displacement();
        let turn = match self { Self::Chain { chain, .. } => chain.turn, Self::Rim(rim) => rim.turn, _ => 0.0 };
        if !point.is_finite() || !displacement.is_finite() || !turn.is_finite() || !dt.is_finite() || !time.is_finite() {
            return Err(NumericFault::NonFinite);
        }
        if !(0.0..=1.0).contains(&time) { return Err(NumericFault::InvalidFrame); }
        if let Self::Chain { chain, segment, .. } = self {
            if chain.deforms() {
                // The material point under the contact at its time, and how far
                // that point travels in the tick.
                if dt <= 0.0 { return Err(NumericFault::InvalidFrame); }
                let (a, b) = chain.segment_at_time(segment, time)?;
                let edge = b - a;
                let u = if edge.length_squared() > 0.0 { ((point.as_dvec2() - a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                return Sim2::IDENTITY.vector_from_wide(chain.travel_at(segment, u as f32).as_dvec2() / f64::from(dt));
            }
        }
        if displacement == Vec2::ZERO && turn == 0.0 { return Ok(Vec2::ZERO); }
        if dt <= 0.0 { return Err(NumericFault::InvalidFrame); }
        let mut velocity = displacement.as_dvec2() / f64::from(dt);
        let pivot = match self { Self::Chain { chain, .. } => Some(chain.pivot), Self::Rim(rim) => Some(rim.pivot), _ => None };
        if let Some(pivot) = pivot {
            if !pivot.is_finite() { return Err(NumericFault::NonFinite); }
            let pivot = pivot.as_dvec2()-displacement.as_dvec2()*(1.0-time);
            let r = point.as_dvec2()-pivot;
            velocity += bevy_math::DVec2::new(-r.y,r.x) * (f64::from(turn)/f64::from(dt));
        }
        Sim2::IDENTITY.vector_from_wide(velocity)
    }

}

#[derive(Clone, Debug)]
pub struct MaterialWorldHit<'a> {
    pub collider: MaterialCollider<'a>,
    pub contact: crate::frame::material_cast::MaterialCastHit,
}

impl MaterialWorldHit<'_> {
    fn precedes(&self, other: &Self) -> bool {
        self.contact.toi.total_cmp(&other.contact.toi).then(self.collider.cmp_identity(other.collider))
            .then_with(|| self.contact.path.cmp(&other.contact.path)).is_lt()
    }
}

/// A resolved host-face anchor: where an identified face IS this frame.
/// The world-frame triple a host-attached aperture re-derives from
/// (docs/concepts/movement-collision.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceAnchor {
    /// World point on the face at the reference's (clamped) `along`.
    pub origin: Vec2,
    /// Outward unit face normal.
    pub normal: Vec2,
    /// The host block's authoritative velocity (kernel `surface_velocity`
    /// convention: the per-tick displacement the movers publish).
    pub velocity: Vec2,
}

/// Center + tangent half-extent of an AABB face (`+y` grows DOWN: `Top` is the
/// `min.y` face). `Segment` faces are chain vocabulary — not AABB geometry.
fn face_geometry(aabb: Aabb, face: crate::Face) -> Option<(Vec2, f32)> {
    let c = aabb.center();
    let h = aabb.half_size();
    match face {
        crate::Face::Top => Some((Vec2::new(c.x, aabb.min.y), h.x)),
        crate::Face::Bottom => Some((Vec2::new(c.x, aabb.max.y), h.x)),
        crate::Face::Left => Some((Vec2::new(aabb.min.x, c.y), h.y)),
        crate::Face::Right => Some((Vec2::new(aabb.max.x, c.y), h.y)),
        crate::Face::Segment(_) => None,
    }
}

impl World {
    /// Approximate near-level surfaces on other bodies as one-way support bands.
    pub fn carried_support_bounds(
        &self, down: Vec2, subject: Option<u64>,
    ) -> impl Iterator<Item = Aabb> + '_ {
        self.chains.iter()
            .filter(move |line| line.carrier.is_some() && line.carrier != subject)
            .flat_map(move |line| {
                (0..line.segment_count()).filter_map(move |segment| {
                    let (a, b) = line.segment(segment);
                    let edge = b - a;
                    if line.normal(segment).dot(-down) < 0.98 || edge.dot(down).abs() > 6.0 {
                        return None;
                    }
                    Some(Aabb::new((a + b + down) * 0.5, (edge.abs() + down.abs()) * 0.5))
                })
            })
    }

    /// Resolve a durable [`GeoId`](crate::GeoId) to its block in THIS view of
    /// the world (§3.6 rule 3: a lookup, not a pointer — composed views are
    /// re-derived per frame, so consumers re-resolve per frame). Anonymous ids
    /// never resolve: fixture/derived geometry has no durable identity.
    pub fn block_by_id(&self, id: &crate::GeoId) -> Option<&Block> {
        if matches!(id.source, crate::GeoSource::Anon) {
            return None;
        }
        self.blocks.iter().find(|b| &b.id == id)
    }

    /// The drag (px/s) of the belt that `support` rests on: zero for all else.
    pub fn drag_of(&self, support: &crate::collision_semantics::Contact) -> Vec2 {
        let crate::collision_semantics::ContactSource::Block { id, .. } = &support.source else { return Vec2::ZERO };
        self.blocks
            .swept_near(Aabb::new(support.point, Vec2::ONE))
            .find(|block| block.drag != Vec2::ZERO && block.id == *id)
            .map_or(Vec2::ZERO, |belt| belt.drag)
    }

    /// Resolve a host-face reference to its live world-frame anchor: the face
    /// point at (clamped) `along`, the outward face normal, and the host
    /// block's authoritative `velocity` (the same `surface_velocity` the
    /// kernels read — NEVER finite-differenced from positions). `None` when
    /// the host geometry is gone from this view or the face is not an AABB
    /// face (chains carry no `GeoId` yet).
    pub fn resolve_face(&self, face_ref: &crate::GeoFaceRef) -> Option<FaceAnchor> {
        self.block_by_id(&face_ref.geo)?.face_anchor(face_ref)
    }

    /// Anonymous (fixture/derived) blocks are skipped: only durably-identified geometry can host.
    /// Ties resolve to the smallest plane distance.
    pub fn attribute_face(
        &self,
        point: Vec2,
        normal: Vec2,
        max_dist: f32,
    ) -> Option<crate::GeoFaceRef> {
        let face = crate::Face::of_normal(normal)?;
        let tangent = crate::frame::tangent_of(normal);
        let mut best: Option<(f32, crate::GeoFaceRef)> = None;
        for block in &self.blocks {
            if matches!(block.id.source, crate::GeoSource::Anon) {
                continue;
            }
            let Some((center, half)) = face_geometry(block.aabb, face) else {
                continue;
            };
            let plane_dist = (point - center).dot(normal).abs();
            let along = (point - center).dot(tangent);
            if plane_dist > max_dist || along.abs() > half + 1e-3 {
                continue;
            }
            if best.as_ref().is_none_or(|(d, _)| plane_dist < *d) {
                best = Some((
                    plane_dist,
                    crate::GeoFaceRef::new(block.id.clone(), face, along),
                ));
            }
        }
        best.map(|(_, r)| r)
    }

    pub fn new(name: impl Into<String>, size: Vec2, spawn: Vec2, blocks: Vec<Block>) -> Self {
        Self {
            name: name.into(),
            size,
            spawn,
            blocks: blocks.into(),
            water_regions: Vec::new(),
            climbable_regions: Vec::new(),
            chains: (Vec::new()).into(),
            edges: WorldEdgeMargins::default(),
            one_way_yields: true,
        }
    }

    /// Builder-style setter for [`Self::one_way_yields`].
    pub fn with_one_way_yields(mut self, yields: bool) -> Self {
        self.one_way_yields = yields;
        self
    }

    /// The fall margin a world gets when nobody authors one. Kept on `World`
    /// as well as on [`WorldEdgeMargins`] because most callers reach for it
    /// through the world they are building.
    pub const DEFAULT_FALL_OUT_MARGIN: f32 = WorldEdgeMargins::DEFAULT_FALL;

    /// Builder-style setter for the FALL margin. A stage tightens this when
    /// leaving it is supposed to be the LOSS CONDITION rather than an accident
    /// — a platform fighter's blast zone is exactly this number, authored small.
    pub fn with_fall_out_margin(mut self, margin: f32) -> Self {
        self.edges.fall = margin;
        self
    }

    /// Builder-style setter for the SIDE margin. Opting in says "leaving me
    /// sideways is losing", which is a fighting stage's statement and never a
    /// platformer corridor's.
    pub fn with_side_out_margin(mut self, margin: f32) -> Self {
        self.edges.side = Some(margin);
        self
    }

    /// Builder-style setter for the RISE margin.
    pub fn with_rise_out_margin(mut self, margin: f32) -> Self {
        self.edges.rise = Some(margin);
        self
    }

    /// ALL THREE margins at once, for a lowering pass that has authored values
    /// or nothing.
    ///
    /// Together, deliberately. A forwarding site that applies them one at a
    /// time is a site that can forget one, and a forgotten margin is SILENT —
    /// the field keeps its default and the room looks fine. `fall` is `Option`
    /// here (unlike [`Self::with_fall_out_margin`]) because a lowering pass has
    /// "the author said nothing", which is not the same as a number.
    pub fn with_edge_margins(
        mut self,
        fall: Option<f32>,
        side: Option<f32>,
        rise: Option<f32>,
    ) -> Self {
        self.edges = WorldEdgeMargins {
            fall: fall.unwrap_or(WorldEdgeMargins::DEFAULT_FALL),
            side,
            rise,
        };
        self
    }

    /// Builder-style setter for surface chains. Mirrors `with_water_regions`
    /// so every authoring source (LDtk entity, generated IR, native RON room)
    /// flows through one entry point.
    pub fn with_chains(mut self, chains: Vec<SurfaceChain>) -> Self {
        self.chains = (chains).into();
        self
    }

    /// Validate route ports that require the owning world to resolve.
    ///
    /// [`SurfaceChain::validate`] owns local geometry. This companion catches
    /// cross-chain index errors and verifies that every port in one junction is
    /// coincident in projected world space.
    pub fn validate_surface_junctions(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (owner_index, owner) in self.chains.iter().enumerate() {
            for (junction_index, junction) in owner.junctions.iter().enumerate() {
                let mut seen = std::collections::BTreeSet::new();
                let mut anchor = None;
                for &port in &junction.ports {
                    let (chain_index, vertex) = match port {
                        SurfacePort::Local(vertex) => (owner_index, vertex),
                        SurfacePort::Chain { chain, vertex } => (chain, vertex),
                    };
                    if !seen.insert((chain_index, vertex)) {
                        problems.push(format!(
                            "chain '{}': junction {junction_index} repeats resolved port ({chain_index}, {vertex})",
                            owner.name
                        ));
                        continue;
                    }
                    let Some(chain) = self.chains.get(chain_index) else {
                        problems.push(format!(
                            "chain '{}': junction {junction_index} references missing chain {chain_index}",
                            owner.name
                        ));
                        continue;
                    };
                    let Some(&point) = chain.points.get(vertex) else {
                        problems.push(format!(
                            "chain '{}': junction {junction_index} references missing vertex {vertex} on chain '{}'",
                            owner.name, chain.name
                        ));
                        continue;
                    };
                    if let Some((anchor_chain, anchor_vertex, anchor_point)) = anchor {
                        if point.distance(anchor_point) > 1.0e-3 {
                            problems.push(format!(
                                "chain '{}': junction {junction_index} ports are not coincident: ({anchor_chain}, {anchor_vertex}) at {anchor_point:?}, ({chain_index}, {vertex}) at {point:?}",
                                owner.name
                            ));
                        }
                    } else {
                        anchor = Some((chain_index, vertex, point));
                    }
                }
            }
        }
        problems
    }

    pub fn with_water_regions(mut self, regions: Vec<WaterRegion>) -> Self {
        self.water_regions = regions;
        self
    }

    /// Builder-style setter for climbable regions. Mirrors
    /// `with_water_regions`; preferred over reaching into
    /// `world.climbable_regions` directly so future authoring sources
    /// (LDtk IntGrid, LDtk entity, generated) flow through one entry
    /// point.
    pub fn with_climbable_regions(mut self, regions: Vec<ClimbableRegion>) -> Self {
        self.climbable_regions = regions;
        self
    }

    /// Return the first water region intersecting `body`, with
    /// derived submersion + surface metrics. `None` when out of
    /// water. Source-agnostic: callers must not iterate
    /// `water_regions` directly.
    pub fn water_at(&self, body: Aabb) -> Option<WaterContact> {
        // AMBITION_REVIEW(discrete_ok): water is an ENTER/EXIT state region, not
        // a first-TOI trigger. A thick region can't be tunnelled (the body is
        // inside it for many frames); the ONLY tunnel risk is a region thinner
        // than one frame's travel, which `thin_region_warnings` flags at
        // authoring time — CC2 §3.3 sweeps the AUTHORING, not this per-frame
        // read (which RL steps millions of times).
        let region = self
            .water_regions
            .iter()
            .find(|r| r.aabb.strict_intersects(body))?;
        Some(region.contact(body.top(), body.height()))
    }

    /// The water a body's admitted material is in: `parts` are its occupied
    /// world polygons (`MotionAdmission::occupied`), cut at the openings it
    /// is in and carried through them. The first region in native order that
    /// any part overlaps by more than a touch wins, as in [`Self::water_at`].
    /// Depth is measured as there: down from that region's surface to the
    /// highest point of the parts in it, over `height`, the body's root box
    /// height. One whole box part answers as `water_at` of that box.
    pub fn water_touched(&self, parts: &[crate::frame::thread::OccupiedPart], height: f32) -> Option<WaterContact> {
        self.water_regions.iter().find_map(|region| {
            let top = parts.iter()
                .filter(|part| part.strictly_overlaps(region.aabb))
                .flat_map(|part| part.region.iter().map(|p| p.y))
                .reduce(f32::min)?;
            Some(region.contact(top, height))
        })
    }

    /// Return the first climbable region intersecting `body`, with
    /// derived top/bottom/center metrics. `None` when the player is
    /// not touching any climbable. Source-agnostic: callers must not
    /// iterate `climbable_regions` directly so future authoring
    /// sources (LDtk IntGrid, LDtk entity, generated) all look
    /// identical to the simulator. Mirrors `water_at`.
    pub fn climbable_at(&self, body: Aabb) -> Option<ClimbableContact> {
        // AMBITION_REVIEW(discrete_ok): climbable is an ENTER/EXIT state region (same rationale
        // as `water_at`).
        let region = self
            .climbable_regions
            .iter()
            .find(|r| r.aabb.strict_intersects(body))?;
        Some(region.contact())
    }

    /// The climbable a body's admitted material is on (`parts`, as for
    /// [`Self::water_touched`]): the first region in native order that a
    /// part overlaps by more than a touch, through a map that keeps the
    /// region's up as the body's up. The climb moves the body along its own
    /// chart's axes, so a region met only through a map that turns or
    /// flips up is not climbed. It is touched, but no response is admitted
    /// for it, and it grants no passability.
    pub fn climbable_touched(&self, parts: &[crate::frame::thread::OccupiedPart]) -> Option<ClimbableContact> {
        self.climbable_regions.iter().find_map(|region| {
            parts.iter()
                .filter(|part| part.strictly_overlaps(region.aabb))
                .any(keeps_up)
                .then(|| region.contact())
        })
    }

    /// Every water and climbable region a body's admitted material touches,
    /// and what the response does with it: the inspection side of
    /// [`Self::water_touched`] and [`Self::climbable_touched`], by the same
    /// tests and in the same order. It keeps what the response drops, a
    /// climbable met only through a map that turns up and a region that an
    /// earlier one shadows.
    pub fn regions_touched(&self, parts: &[crate::frame::thread::OccupiedPart]) -> Vec<RegionTouch> {
        let mut out = Vec::new();
        let mut answered = false;
        for (index, region) in self.water_regions.iter().enumerate() {
            if parts.iter().any(|part| part.strictly_overlaps(region.aabb)) {
                let response = if answered { TouchResponse::Shadowed } else { TouchResponse::Answers };
                answered = true;
                out.push(RegionTouch { region: TouchedRegion::Water(index), response });
            }
        }
        let mut answered = false;
        for (index, region) in self.climbable_regions.iter().enumerate() {
            let mut touching = parts.iter().filter(|part| part.strictly_overlaps(region.aabb)).peekable();
            if touching.peek().is_none() {
                continue;
            }
            let response = if !touching.any(keeps_up) {
                TouchResponse::UpTurned
            } else if answered {
                TouchResponse::Shadowed
            } else {
                answered = true;
                TouchResponse::Answers
            };
            out.push(RegionTouch { region: TouchedRegion::Climbable(index), response });
        }
        out
    }

    /// True if `body` overlaps any block accepted by `predicate`.
    pub fn body_overlaps_any<F>(&self, body: Aabb, mut predicate: F) -> bool
    where
        F: FnMut(&Block) -> bool,
    {
        self.blocks
            .iter()
            .any(|block| predicate(block) && body.strict_intersects(block.aabb))
    }

    pub fn first_overlapping_block<F>(&self, body: Aabb, mut predicate: F) -> Option<&Block>
    where
        F: FnMut(&Block) -> bool,
    {
        self.blocks
            .iter()
            .find(|block| predicate(block) && body.strict_intersects(block.aabb))
    }

    /// Blocks within the full path of a body, in source order.
    pub(crate) fn body_sweep_candidates(&self, body: Aabb, delta: Vec2) -> Vec<&Block> {
        let moved = body.translated(delta);
        let reach = Aabb::new(
            (body.min.min(moved.min) + body.max.max(moved.max)) * 0.5,
            (body.max.max(moved.max) - body.min.min(moved.min)) * 0.5 + Vec2::splat(1.0),
        );
        self.blocks.near(reach)
    }

    /// Return the earliest Parry-backed swept-AABB hit for `body` moving by `delta`.
    ///
    /// The predicate lets callers ask different gameplay questions from the same
    /// geometry routine: player movement solids, blink blockers, one-way landing
    /// tests, spawn blockers, and enemy collision can all share this path.
    pub fn first_body_sweep<F>(
        &self,
        body: Aabb,
        delta: Vec2,
        mut predicate: F,
    ) -> Option<SweepHit<'_>>
    where
        F: FnMut(&Block) -> bool,
    {
        let mut best: Option<SweepHit<'_>> = None;
        // Only the blocks the swept box can reach (the room's index,
        // `Layered::near`): a superset of every block it can hit, so the
        // answer is the scan's.
        for block in self.body_sweep_candidates(body, delta) {
            if !predicate(block) {
                continue;
            }
            let Some(sweep_hit) = body.sweep_hit(delta, block.aabb) else {
                continue;
            };
            // ⛔⛔ **A STRICT `<` HANDS AN EXACT TIE TO `self.blocks` ORDER.** Two
            // colliders a body reaches at the same instant — a tile seam, two
            // authored solids flush against each other — compared equal, so the
            // winner was whichever the vector happened to list first. That is
            // broad-phase iteration order deciding a contact, which the
            // projectile contact protocol forbids by name and which a rollback
            // resimulation is not obliged to reproduce.
            //
            // ⇒ A TOTAL DETERMINISTIC ORDER: time of impact, then the collider's
            // position, then its durable `GeoId`. `GeoId` is `Ord` precisely so
            // that a holder needing determinism does not have to re-argue it.
            // Nothing about a non-tie changes; only the tie stops being an
            // accident.
            let better = match best {
                None => true,
                Some(hit) => sweep_hit
                    .time_of_impact
                    .total_cmp(&hit.time_of_impact)
                    .then_with(|| block.aabb.center().x.total_cmp(&hit.block.aabb.center().x))
                    .then_with(|| block.aabb.center().y.total_cmp(&hit.block.aabb.center().y))
                    .then_with(|| block.id.cmp(&hit.block.id))
                    .is_lt(),
            };
            if better {
                best = Some(SweepHit {
                    block,
                    time_of_impact: sweep_hit.time_of_impact,
                    normal1: sweep_hit.normal1,
                });
            }
        }
        best
    }

    /// Find support under occupied body material at a fixed world-tick time.
    /// The probe follows root gravity; carried pieces keep their physical maps.
    pub fn material_support<'w>(&'w self, body: crate::BodyKinematics, down: Vec2,
        reach: f32, time: f64, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    ) -> Result<Option<MaterialWorldHit<'w>>, crate::frame::thread::Refusal> {
        use crate::frame::{NumericFault, Sim2, thread::{Refusal, RefusalReason}};
        let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
        if !down.is_finite() || !reach.is_finite() { return Err(numeric(NumericFault::NonFinite)); }
        if reach <= 0.0 { return Err(numeric(NumericFault::InvalidScale)); }
        let down = down.as_dvec2().try_normalize().ok_or_else(|| numeric(NumericFault::InvalidFrame))?;
        let delta = Sim2::IDENTITY.vector_from_wide(down * f64::from(reach)).map_err(numeric)?;
        self.material_probe_inner(body, delta, down.as_vec2(), time, admission, 0.5)
    }

    pub(crate) fn material_probe(&self, body: crate::BodyKinematics, delta: Vec2, gravity: Vec2,
        time: f64, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    ) -> Result<Option<MaterialWorldHit<'_>>, crate::frame::thread::Refusal> {
        self.material_probe_inner(body, delta, gravity, time, admission, 0.0)
    }

    fn material_probe_inner(&self, body: crate::BodyKinematics, delta: Vec2, gravity: Vec2,
        time: f64, admission: Option<crate::frame::thread::MotionAdmission<'_>>, threshold: f64,
    ) -> Result<Option<MaterialWorldHit<'_>>, crate::frame::thread::Refusal> {
        use crate::frame::{material_cast::{InitialOverlap, MaterialCast},
            thread::{MaterialPrimitive, Refusal, RefusalReason}};
        let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
        let direction = delta.as_dvec2().normalize();
        let domain = body.canonical_material().map_err(numeric)?;
        let cast = MaterialCast::new(MaterialPrimitive { domain: &domain, to_world: body.material_map().map_err(numeric)? },
            body.pos, delta, time..time).with_initial_overlap(InitialOverlap::Report);
        self.first_material_sweep(cast, admission, |collider, _, hit| {
            if hit.normal.as_dvec2().dot(-direction) <= threshold { return Ok(false); }
            Ok(match collider {
                MaterialCollider::Block(block) => crate::collision_semantics::is_full_collision_surface(block.kind)
                    || (hit.normal.dot(gravity) < -0.5 && crate::collision_semantics::is_support_surface(block.kind)),
                MaterialCollider::Chain { chain, segment, .. } => match chain.kind {
                    SurfaceKind::Solid => true,
                    SurfaceKind::Ground => hit.map.direction(hit.normal)
                        .dot(chain.normal_at_time(segment, hit.world_time).map_err(numeric)?) > 0.5,
                },
                // A body held at an end of an opening stands on it.
                MaterialCollider::Rim(_) => true,
            })
        })
    }

    /// Cast the actual material through its spatial cells against room geometry.
    pub fn first_material_sweep<'w, F>(
        &'w self,
        cast: crate::frame::material_cast::MaterialCast<'_>,
        admission: Option<crate::frame::thread::MotionAdmission<'_>>,
        accepts: F,
    ) -> Result<Option<MaterialWorldHit<'w>>, crate::frame::thread::Refusal>
    where F: FnMut(MaterialCollider<'w>, &crate::frame::material_cast::MaterialCell, &crate::frame::material_cast::MaterialCastHit)
            -> Result<bool, crate::frame::thread::Refusal>,
    {
        let cells = cast.cells(admission)?;
        self.first_material_contact(&cells, accepts)
    }

    /// Find an admitted solid stop before a refused part of the proposal.
    /// Without an earlier contact, retain the complete query's refusal.
    pub fn first_material_sweep_prefix<'w, F>(
        &'w self, cast: crate::frame::material_cast::MaterialCast<'_>, until: f64,
        admission: Option<crate::frame::thread::MotionAdmission<'_>>, accepts: F,
    ) -> Result<Option<MaterialWorldHit<'w>>, crate::frame::thread::Refusal>
    where F: Copy + FnMut(MaterialCollider<'w>, &crate::frame::material_cast::MaterialCell,
        &crate::frame::material_cast::MaterialCastHit) -> Result<bool, crate::frame::thread::Refusal>,
    {
        match self.first_material_sweep(cast.clone().prefix(until)?, admission, accepts) {
            Ok(contact) => Ok(contact),
            Err(refusal) => {
                cast.clone().prefix(0.0)?.cells(admission)?;
                let (mut valid, mut refused) = (0.0, until);
                for _ in 0..128 {
                    let middle = valid + (refused - valid) * 0.5;
                    if middle == valid || middle == refused { break; }
                    match self.first_material_sweep(cast.clone().prefix(middle)?, admission, accepts) {
                        Ok(Some(hit)) => return Ok(Some(hit)),
                        Ok(None) => valid = middle,
                        Err(_) => refused = middle,
                    }
                }
                Err(refusal)
            }
        }
    }

    /// Query an admitted material program without building its cells again.
    pub fn first_material_contact<'w, F>(
        &'w self,
        cells: &crate::frame::material_cast::MaterialCastCells<'_>,
        mut accepts: F,
    ) -> Result<Option<MaterialWorldHit<'w>>, crate::frame::thread::Refusal>
    where F: FnMut(MaterialCollider<'w>, &crate::frame::material_cast::MaterialCell, &crate::frame::material_cast::MaterialCastHit)
            -> Result<bool, crate::frame::thread::Refusal>,
    {
        let mut best: Option<MaterialWorldHit<'w>> = None;
        let mut refused: Option<(MaterialWorldHit<'w>, crate::frame::thread::Refusal)> = None;
        let mut consider = |hit: MaterialWorldHit<'w>, part: &crate::frame::material_cast::MaterialCell| {
            match accepts(hit.collider, part, &hit.contact) {
                Ok(true) => { if best.as_ref().is_none_or(|best| hit.precedes(best)) { best=Some(hit); } true },
                Ok(false) => false,
                Err(reason) => { if refused.as_ref().is_none_or(|(first,_)| hit.precedes(first)) { refused=Some((hit,reason)); } true },
            }
        };
        for (part,bounds) in cells.bounded_parts() {
            let Some(bounds) = bounds else { continue; };
            for block in self.blocks.swept_near(bounds) {
                let collider = MaterialCollider::Block(block);
                let a = block.aabb;
                let polygon = [a.min,Vec2::new(a.max.x,a.min.y),a.max,Vec2::new(a.min.x,a.max.y)];
                if let Some(contact) = cells.against(part,&polygon,block.velocity)? {
                    let hit = MaterialWorldHit { collider,contact };
                    consider(hit,part);
                }
            }
            for (index,chain) in self.chains.indexed_swept_near(bounds) {
                if chain.carrier.is_some() && chain.carrier == cells.carrier() { continue; }
                if !chain.velocity.is_finite() || !chain.turn.is_finite() || !chain.pivot.is_finite()
                    || chain.points.iter().any(|p| !p.is_finite()) {
                    return Err(crate::frame::thread::Refusal { path: part.path.clone(), link: None,
                        reason: crate::frame::thread::RefusalReason::Numeric(crate::frame::NumericFault::NonFinite) });
                }
                if chain.closed && chain.kind == SurfaceKind::Solid && chain.points.len() >= 3 {
                    let _ = cells.against_rigid_where(part,&chain.points,chain.velocity,chain.turn,chain.pivot,|contact| {
                        let pivot = chain.pivot.as_dvec2()-chain.velocity.as_dvec2()*(1.0-contact.world_time);
                        let point = chain.pivot.as_dvec2()+crate::frame::rotation_ending_at(f64::from(chain.turn),contact.world_time).transpose()
                            *(contact.world_point.as_dvec2()-pivot);
                        let distance = |segment| {
                            let (a,b) = chain.segment(segment);
                            let a = a.as_dvec2(); let edge = b.as_dvec2()-a;
                            let along = if edge == bevy_math::DVec2::ZERO { 0.0 }
                                else { ((point-a).dot(edge)/edge.length_squared()).clamp(0.0,1.0) };
                            point.distance_squared(a+edge*along)
                        };
                        let segment = (0..chain.segment_count()).min_by(|a,b| distance(*a).total_cmp(&distance(*b)).then(a.cmp(b)))
                            .expect("a solid polygon has edges");
                        consider(MaterialWorldHit { collider: MaterialCollider::Chain { chain,index,segment },contact:contact.clone() },part)
                    })?;
                    continue;
                }
                for (segment, (a, b)) in chain.segments().enumerate() {
                    let edge = [a, b];
                    let collider = MaterialCollider::Chain { chain,index,segment };
                    if chain.deforms() {
                        // Its ends travel apart: the segment's own motion.
                        let (a0, b0) = chain.segment_before(segment);
                        let swept = Aabb { min: a.min(b).min(a0).min(b0), max: a.max(b).max(a0).max(b0) };
                        if !crate::spatial::touches(bounds, swept) { continue; }
                        let _ = cells.against_deforming_where(part, [a0, b0], edge, (chain.velocity, chain.turn, chain.pivot), |contact| {
                            consider(MaterialWorldHit { collider,contact:contact.clone() },part)
                        })?;
                        continue;
                    }
                    // The chain bounds can cover terrain far from this cell.
                    if !crate::spatial::touches(bounds, surface_swept_bounds(&edge, chain.velocity, chain.turn, chain.pivot)) {
                        continue;
                    }
                    let _ = cells.against_rigid_where(part,&edge,chain.velocity,chain.turn,chain.pivot,|contact| {
                        consider(MaterialWorldHit { collider,contact:contact.clone() },part)
                    })?;
                }
            }
        }
        // The ends of the openings the body goes through, met by the whole
        // body in its root chart (portal P3).
        if let Some((rim, part, contact)) = cells.first_rim_contact()? {
            consider(MaterialWorldHit { collider: MaterialCollider::Rim(rim), contact }, part);
        }
        match refused { Some((_,reason)) => Err(reason), None => Ok(best) }
    }

    /// Visit static polygon contacts through the admitted material cells.
    pub(crate) fn material_axis_contacts<'w>(
        &'w self, cells: &crate::frame::material_cast::MaterialCastCells<'_>, direction: Vec2,
    ) -> Result<Vec<(MaterialCollider<'w>, crate::frame::material_cast::PolygonAxisContact)>, crate::frame::thread::Refusal> {
        let mut contacts = Vec::new();
        for (part,bounds) in cells.bounded_parts() {
            let Some(bounds) = bounds else { continue; };
            let probe = cells.polygon_axis_probe(part, direction);
            for block in self.blocks.swept_near(bounds) {
                let a = block.aabb;
                let polygon = [a.min, Vec2::new(a.max.x, a.min.y), a.max, Vec2::new(a.min.x, a.max.y)];
                if let Some(contact) = probe.contact(&polygon)? {
                    contacts.push((MaterialCollider::Block(block), contact));
                }
            }
            for (index, chain) in self.chains.indexed_swept_near(bounds) {
                if chain.carrier.is_some() && chain.carrier == cells.carrier() { continue; }
                if !chain.velocity.is_finite() || !chain.turn.is_finite() || !chain.pivot.is_finite()
                    || chain.points.iter().any(|point| !point.is_finite()) {
                    return Err(crate::frame::thread::Refusal { path: part.path.clone(), link: None,
                        reason: crate::frame::thread::RefusalReason::Numeric(crate::frame::NumericFault::NonFinite) });
                }
                if chain.closed && chain.kind == SurfaceKind::Solid && chain.points.len() >= 3 {
                    if let Some(contact) = probe.contact(&chain.points)? {
                        let point = contact.contact.world_point;
                        let segment = (0..chain.segment_count()).min_by(|a, b| {
                            let distance = |segment| {
                                let (a, b) = chain.segment(segment);
                                let edge = b - a;
                                let t = if edge == Vec2::ZERO { 0.0 } else { ((point - a).dot(edge) / edge.length_squared()).clamp(0.0, 1.0) };
                                point.distance_squared(a + edge * t)
                            };
                            distance(*a).total_cmp(&distance(*b)).then(a.cmp(b))
                        }).unwrap();
                        contacts.push((MaterialCollider::Chain { chain, index, segment }, contact));
                    }
                } else {
                    for segment in 0..chain.segment_count() {
                        let (a, b) = chain.segment(segment);
                        for contact in cells.polygon_axis_contacts(part, &[a, b], direction)? {
                            contacts.push((MaterialCollider::Chain { chain, index, segment }, contact));
                        }
                    }
                }
            }
        }
        Ok(contacts)
    }

    /// CC2 §3.3 (the sweep law, authoring half): water + climbable regions are
    /// read DISCRETELY per frame (`water_at`/`climbable_at`) because they are
    /// ENTER/EXIT state regions, not first-TOI triggers — sweeping them every
    /// frame would cost the RL loop dearly for no gameplay gain. The ONE way a
    /// discrete region read can silently miss is a region thinner than a fast
    /// body's single-frame travel along the thin axis (the body starts one side
    /// and ends the other, never sampled inside). So the sweep moves to
    /// AUTHORING: this flags any region whose smaller dimension is under
    /// [`MIN_STATE_REGION_THICKNESS`], the floor below which a
    /// [`MAX_EXPECTED_BODY_SPEED`] body could tunnel it in a 60 Hz frame.
    /// Authors thicken the strip (or, for a genuinely thin trigger, convert the
    /// reader to a swept check). Non-fatal — returns human-readable warnings.
    pub fn thin_region_warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        let flag = |kind: &str, aabb: Aabb, out: &mut Vec<String>| {
            let thickness = aabb.width().min(aabb.height());
            if thickness < MIN_STATE_REGION_THICKNESS {
                out.push(format!(
                    "{kind} region at ({:.0}, {:.0}) is {thickness:.0}px thin — under the \
                     {MIN_STATE_REGION_THICKNESS:.0}px floor a fast body can tunnel in one \
                     frame; thicken it or make the reader swept (CC2 §3.3)",
                    aabb.center().x,
                    aabb.center().y,
                ));
            }
        };
        for region in &self.water_regions {
            flag("water", region.aabb, &mut warnings);
        }
        for region in &self.climbable_regions {
            flag("climbable", region.aabb, &mut warnings);
        }
        warnings
    }
}

/// The fastest sustained body speed CC2's authoring validator plans for —
/// comfortably above [`crate::movement::tuning::FLIGHT_TERMINAL_SPEED`] (760)
/// to cover dash / Sanic-momentum bursts. Blink is a discrete teleport handled
/// by its own swept path, so it is deliberately NOT the reference here.
pub const MAX_EXPECTED_BODY_SPEED: f32 = 1560.0;

/// Minimum thickness (px) an ENTER/EXIT state region (water / climbable) must
/// have so a [`MAX_EXPECTED_BODY_SPEED`] body cannot tunnel it in one 60 Hz
/// frame: `MAX_EXPECTED_BODY_SPEED / 60 = 26px`.
pub const MIN_STATE_REGION_THICKNESS: f32 = MAX_EXPECTED_BODY_SPEED / 60.0;

/// The active room's authored static spatial geometry — collision blocks,
/// water/climbable regions, bounds, spawn — exposed as a Bevy resource wrapping
/// [`World`].
///
/// This is the authored BASE, write-once-per-room: it is replaced wholesale at
/// a room boundary (load / reset / LDtk hot-reload), not mutated incrementally
/// mid-room. The collision the simulation actually sweeps against is a per-frame
/// derived *view* over this base plus dynamic overlay contributions (moving
/// platforms, ECS solids, portal carves) — built sandbox-side by the world
/// overlay (`world_with_sandbox_solids` in `ambition_platformer2d_actor`).
/// `RoomGeometry` is the geometry; the view is what you collide against.
#[derive(bevy_ecs::component::Component, Clone)]
pub struct RoomGeometry(pub World);

#[cfg(test)]
mod face_anchor_tests;
#[cfg(test)]
mod pogo_policy_tests;
#[cfg(test)]
mod tests;
