//! The surface graphs in use, kept by what each one is a function of.
//!
//! A full [`NavGraph`] is a pure function of the geometry it is built over, the
//! exits it avoids, the body's tuning, abilities and size, and its motion
//! frame. [`NavGraphKey`] is that function's argument as a value, and
//! [`NavGraphCache`] keeps a bounded number of graphs by that key.
//! The simulation's navigation advisor keeps one cache, and the autopilot of a
//! player's seat keeps another. Autopilot checks the request against any
//! local graph before use. A request outside its coverage needs a full build.

use std::sync::Arc;

use ambition_platformer2d_core as ae;
use ae::movement::MotionModelSpec;
use ae::navigation::{NavNext, RouteWait};
use ae::{AbilitySet, Aabb, BodyBaseSize, BodyClusterScratch, MotionFrame, Vec2, World};
use ae::frame::BodyMaterial;

use super::flight::FlightMap;
use super::graph::BuildCost;
use super::{GroundMap, NavFrame, NavGraph, NavMotion, RefinementWork};
use crate::collision::{GeometryRevision, RoomCollision};

/// What one graph is a function of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavGraphKey {
    /// The geometry and the exits, as a number ([`geometry_stamp`]).
    room: u64,
    spec: MotionModelSpec,
    abilities: AbilitySet,
    /// The canonical (unscaled) size; `material` scales it.
    size: Vec2,
    /// The body's material scale, with canonical orientation (the probe's
    /// start is aligned). The probe converts its controls by it as the
    /// runtime does, under a frame whose gravity already converted (SR1): a
    /// graph of the physical size with canonical controls was another body.
    material: BodyMaterial,
    base_size: BodyBaseSize,
    /// The whole frame, and not its net acceleration: the graph is built from
    /// which way is down, from the gravity a jump law can scale, and from the
    /// external acceleration it cannot. Two frames with one sum are two rooms
    /// to a body (found in review, 2026-10-09).
    frame: MotionFrame,
    method: GraphMethod,
    /// The part of a wide room that has links; `None` is the whole room.
    band: Option<NavBand>,
}

/// A part of a wide room: a band along the floor, and the band on each side.
///
/// The links of a map are found by moving a body through each one, so a map of
/// a whole wide room is a long stop in the tick that first asks for it. The
/// edges of the bands are fixed in the room, so bodies in one band share a map,
/// and the map stays a function of its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavBand(i32);

impl NavBand {
    /// One band along the floor (px).
    pub const LENGTH: f32 = 2560.0;

    /// Whether a room of this size is wider than a band and its two neighbours.
    pub fn divides(room: Vec2, side: Vec2) -> bool {
        (room * side).length() > 3.0 * Self::LENGTH
    }

    /// The band for a body at `feet` that wants to get to `goals`. `None`, the
    /// whole room, when the room is no wider than a band and its two
    /// neighbours, or when a goal is not in them.
    pub fn of(room: Vec2, side: Vec2, feet: Vec2, goals: impl IntoIterator<Item = Vec2>) -> Option<Self> {
        if !Self::divides(room, side) {
            return None;
        }
        let band = Self((feet.dot(side) / Self::LENGTH).floor() as i32);
        let (from, to) = band.span();
        goals.into_iter().all(|goal| (from..to).contains(&goal.dot(side))).then_some(band)
    }

    /// Where the part starts and ends along the floor.
    pub fn span(self) -> (f32, f32) {
        ((self.0 - 1) as f32 * Self::LENGTH, (self.0 + 2) as f32 * Self::LENGTH)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GraphMethod {
    Native,
    Estimated,
    Ground,
}

impl NavGraphKey {
    /// The key of the graph of `world`, avoiding `exits`, for a body of this
    /// tuning under `frame`.
    pub fn new(
        world: &World,
        exits: &[Aabb],
        spec: MotionModelSpec,
        abilities: AbilitySet,
        size: Vec2,
        material: BodyMaterial,
        base_size: BodyBaseSize,
        frame: MotionFrame,
    ) -> Self {
        Self::from_stamp(geometry_stamp(world, exits), spec, abilities, size, material, base_size, frame)
    }

    /// The key of a graph whose world and exits have the stamp `room`
    /// ([`geometry_stamp`]): for a caller that keys many bodies in one world
    /// and stamps the world once.
    pub fn from_stamp(
        room: u64,
        spec: MotionModelSpec,
        abilities: AbilitySet,
        size: Vec2,
        material: BodyMaterial,
        base_size: BodyBaseSize,
        frame: MotionFrame,
    ) -> Self {
        Self { room, spec, abilities, size, material: material.scale_only(), base_size, frame, method: GraphMethod::Native, band: None }
    }

    /// The key of a map with links only in `band`.
    pub fn in_band(self, band: Option<NavBand>) -> Self {
        Self { band, ..self }
    }

    pub fn estimated(self) -> Self {
        Self { method: GraphMethod::Estimated, ..self }
    }

    pub fn connected_ground(self) -> Self {
        Self { method: GraphMethod::Ground, ..self }
    }

    /// The stamp of the world and exits the graph was built from
    /// ([`geometry_stamp`]).
    pub fn room_stamp(&self) -> u64 {
        self.room
    }

    /// Whether the graph of this key moves a body through each of its links: the
    /// one method that takes long.
    pub fn is_simulated(&self) -> bool {
        self.method == GraphMethod::Native
    }

    /// The part of a wide room that has links, by its number along the floor;
    /// `None` is the whole room.
    pub fn band_index(&self) -> Option<i32> {
        self.band.map(|band| band.0)
    }

    /// What the body's [`NavMotion`] is a function of: this key without its
    /// room.
    fn motion_key(&self) -> NavMotionKey {
        NavMotionKey { spec: self.spec, abilities: self.abilities, size: self.size, material: self.material, base_size: self.base_size, frame: self.frame }
    }

    fn ground_key(&self) -> GroundKey {
        GroundKey {
            room: self.room,
            frame: NavFrame { side: self.frame.side(), down: self.frame.down() },
            size: self.size * self.material.scale(),
            profile: self.material.profile(),
        }
    }

    /// The probe body the graph is built for: the tuning with no history. A
    /// graph is not a fact about what a body was doing when it was asked for.
    pub fn probe_body(&self) -> BodyClusterScratch {
        let mut body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, self.abilities);
        ae::movement::switch_motion_model(&mut body.model, self.spec);
        body.kinematics.canonical_size = self.size;
        body.kinematics.material = self.material;
        body.base_size = self.base_size;
        body
    }
}

/// What one body's [`NavMotion`] is a function of: a [`NavGraphKey`]
/// without its room.
#[derive(Clone, Copy, Debug, PartialEq)]
struct NavMotionKey {
    spec: MotionModelSpec,
    abilities: AbilitySet,
    size: Vec2,
    material: BodyMaterial,
    base_size: BodyBaseSize,
    frame: MotionFrame,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct GroundKey {
    room: u64,
    frame: NavFrame,
    size: Vec2,
    profile: ae::frame::EnvironmentalProfile,
}

struct KeptGround {
    key: GroundKey,
    map: Arc<GroundMap>,
    demanded: bool,
}

/// Graphs by [`NavGraphKey`]. A key with no graph (the body has none there)
/// is kept too, so it is not built again. Beside them, at most `capacity`
/// bodies' [`NavMotion`]s, measured once for each body and frame whatever
/// room their graph is in.
///
/// THE WORKING SET. A graph asked for through `get_or_build*` since the last
/// [`Self::begin_demand`] is DEMANDED, and is never the one evicted:
/// `capacity` bounds the spare graphs, not the ones in live use. Past
/// `capacity`, the oldest spare graph goes first; with none spare, the cache
/// grows to its demand (so 17 graphs asked for in turn each tick are built
/// once, not evicted before their next use and built again every tick). A
/// caller that never begins a demand cycle has a plain FIFO.
pub struct NavGraphCache {
    kernels: Option<ae::movement::MotionKernels>,
    graphs: Vec<(NavGraphKey, Option<NavGraph>)>,
    ground: Vec<KeptGround>,
    motions: Vec<(NavMotionKey, Option<NavMotion>)>,
    demanded: Vec<NavGraphKey>,
    capacity: usize,
    motion_measures: u64,
    ground_preparations: u64,
    builds: u64,
    preparation: BuildCost,
}

impl NavGraphCache {
    /// An app registers its kernels once, before the first demand.
    pub fn bind_kernels(&mut self, kernels: &ae::movement::MotionKernels) {
        self.kernels.get_or_insert_with(|| kernels.clone());
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            kernels: None,
            graphs: Vec::with_capacity(capacity),
            ground: Vec::new(),
            motions: Vec::new(),
            demanded: Vec::new(),
            capacity: capacity.max(1),
            motion_measures: 0,
            ground_preparations: 0,
            builds: 0,
            preparation: BuildCost::default(),
        }
    }

    /// Start a demand cycle (a tick): the graphs asked for from now on are
    /// the ones in use, and the rest are spare.
    pub fn begin_demand(&mut self) {
        self.demanded.clear();
        for entry in &mut self.ground {
            entry.demanded = false;
        }
    }

    /// How many graphs `get_or_build*` built. For tests and instruments.
    pub fn builds(&self) -> u64 {
        self.builds
    }

    pub fn preparation_work(&self) -> BuildCost {
        self.preparation
    }

    /// Keep the graph of `key`, when there is one, through this cycle.
    pub fn demand(&mut self, key: NavGraphKey) {
        if !self.demanded.contains(&key) {
            self.demanded.push(key);
        }
    }

    /// How many times a body's motion was measured. For tests and instruments.
    pub fn motion_measures(&self) -> u64 {
        self.motion_measures
    }

    pub fn ground_preparations(&self) -> u64 {
        self.ground_preparations
    }

    /// Keep standing geometry by footprint. Tunings with the same footprint share it.
    pub fn ground(&mut self, key: &NavGraphKey, world: &World) -> Option<Arc<GroundMap>> {
        let key = key.ground_key();
        if let Some(entry) = self.ground.iter_mut().find(|entry| entry.key == key) {
            entry.demanded = true;
            return Some(entry.map.clone());
        }
        let map = Arc::new(GroundMap::build(world, key.frame, key.size, key.profile)?);
        self.ground_preparations += 1;
        if self.ground.len() >= self.capacity {
            if let Some(spare) = self.ground.iter().position(|entry| !entry.demanded) {
                self.ground.remove(spare);
            }
        }
        self.ground.push(KeptGround { key, map: map.clone(), demanded: true });
        Some(map)
    }

    /// The motion of `key`'s body, kept or measured now.
    fn motion(&mut self, key: &NavGraphKey) -> Option<&NavMotion> {
        if self.kept_motion(key).is_none() {
            self.keep_motion(key, NavMotion::measure_with(&key.probe_body(), key.frame, self.kernels.as_ref()));
        }
        self.kept_motion(key).flatten()
    }

    /// The kept motion of `key`'s body, whatever room `key` names:
    /// `Some(None)` when it was measured and has none, `None` when it was
    /// never measured. For a caller that builds off this thread (the seat
    /// autopilot): it hands a kept motion to its build instead of measuring
    /// the body again.
    pub fn kept_motion(&self, key: &NavGraphKey) -> Option<Option<&NavMotion>> {
        let motion_key = key.motion_key();
        self.motions.iter().find(|(known, _)| *known == motion_key).map(|(_, motion)| motion.as_ref())
    }

    /// Keep `motion`, measured for `key`'s body here or by a build off this
    /// thread; it counts as one measure. `motion` must be
    /// `NavMotion::measure_with(&key.probe_body(), key.frame, self.kernels.as_ref())`.
    pub fn keep_motion(&mut self, key: &NavGraphKey, motion: Option<NavMotion>) {
        self.motion_measures += 1;
        let motion_key = key.motion_key();
        if let Some(slot) = self.motions.iter_mut().find(|(known, _)| *known == motion_key) {
            slot.1 = motion;
            return;
        }
        if self.motions.len() >= self.capacity {
            self.motions.remove(0);
        }
        self.motions.push((motion_key, motion));
    }

    /// The kept answer for `key`, or `build(motion)` kept and returned, with
    /// the body's motion measured once whatever room `key` names.
    pub fn get_or_build_measured(
        &mut self,
        key: NavGraphKey,
        world: &World,
        exits: &[Aabb],
        pool: Option<&bevy_tasks::TaskPool>,
    ) -> Option<&NavGraph> {
        self.demand(key);
        if let Some(index) = self.graphs.iter().position(|(known, _)| *known == key) {
            return self.graphs[index].1.as_ref();
        }
        self.builds += 1;
        let ground = self.ground(&key, world);
        let air = self.air(&key);
        if key.method != GraphMethod::Ground {
            self.motion(&key);
        }
        let motion = self.kept_motion(&key).flatten();
        let graph = ground.and_then(|ground| build_graph(&key, world, exits, motion, ground, air, pool));
        self.insert(key, graph);
        self.graphs.iter().find(|(known, _)| *known == key).and_then(|(_, graph)| graph.as_ref())
    }

    /// The air of `key`'s room for its body, from a kept graph: it does not
    /// depend on the band.
    fn air(&self, key: &NavGraphKey) -> Option<Arc<FlightMap>> {
        let whole = key.in_band(None);
        self.graphs.iter().filter(|(known, _)| known.in_band(None) == whole)
            .find_map(|(_, graph)| graph.as_ref()?.flight.clone())
    }

    /// All that a build of `key`'s graph on another thread needs.
    pub fn order(&mut self, key: NavGraphKey, world: Arc<World>, exits: &[Aabb]) -> NavGraphOrder {
        NavGraphOrder {
            kernels: self.kernels.clone(),
            ground: self.ground(&key, &world),
            motion: self.kept_motion(&key).map(|motion| motion.cloned()),
            air: self.air(&key),
            key,
            world,
            exits: exits.to_vec(),
        }
    }

    /// Keep what an order built.
    pub fn keep_built(&mut self, built: BuiltNavGraph) {
        if let Some(motion) = built.measured {
            self.keep_motion(&built.key, motion);
        }
        self.builds += 1;
        self.insert(built.key, built.graph);
    }

    /// Validate selected realizations over the estimated graph for these inputs.
    pub fn refined_next(
        &mut self,
        key: NavGraphKey,
        world: &World,
        exits: &[Aabb],
        feet: Vec2,
        goal: Vec2,
        preferred_margin: f32,
        limit: usize,
    ) -> (NavNext, RefinementWork) {
        let key = key.estimated();
        let Some(graph) = self.get_or_build_measured(key, world, exits, None) else {
            return (NavNext::Waiting(RouteWait::Unsupported), RefinementWork::default());
        };
        graph.refined_next(world, exits, &key.probe_body(), key.frame, feet, goal, preferred_margin, limit)
    }

    pub fn len(&self) -> usize {
        self.graphs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.graphs.is_empty()
    }

    /// The kept answer for `key`: `Some(None)` when it has no graph, `None`
    /// when it was never built.
    pub fn get(&self, key: &NavGraphKey) -> Option<Option<&NavGraph>> {
        self.graphs.iter().find(|(known, _)| known == key).map(|(_, graph)| graph.as_ref())
    }

    /// Keep `graph` as the answer for `key`.
    pub fn insert(&mut self, key: NavGraphKey, graph: Option<NavGraph>) {
        if let Some(graph) = &graph {
            self.preparation.add(graph.cost);
        }
        if let Some(slot) = self.graphs.iter_mut().find(|(known, _)| *known == key) {
            slot.1 = graph;
            return;
        }
        if self.graphs.len() >= self.capacity {
            if let Some(spare) = self.graphs.iter().position(|(known, _)| !self.demanded.contains(known)) {
                self.graphs.remove(spare);
            }
        }
        self.graphs.push((key, graph));
    }

    /// The kept answer for `key`, or `build()` kept and returned.
    pub fn get_or_build(&mut self, key: NavGraphKey, build: impl FnOnce() -> Option<NavGraph>) -> Option<&NavGraph> {
        self.demand(key);
        let index = match self.graphs.iter().position(|(known, _)| *known == key) {
            Some(index) => index,
            None => {
                self.builds += 1;
                self.insert(key, build());
                self.graphs.len() - 1
            }
        };
        self.graphs[index].1.as_ref()
    }

    /// Each kept key and its graph.
    pub fn iter(&self) -> impl Iterator<Item = (&NavGraphKey, Option<&NavGraph>)> {
        self.graphs.iter().map(|(key, graph)| (key, graph.as_ref()))
    }
}

/// A graph to build away from the cache ([`NavGraphCache::order`]).
pub struct NavGraphOrder {
    kernels: Option<ae::movement::MotionKernels>,
    key: NavGraphKey,
    world: Arc<World>,
    exits: Vec<Aabb>,
    ground: Option<Arc<GroundMap>>,
    motion: Option<Option<NavMotion>>,
    air: Option<Arc<FlightMap>>,
}

/// What a [`NavGraphOrder`] built, for [`NavGraphCache::keep_built`].
pub struct BuiltNavGraph {
    pub key: NavGraphKey,
    graph: Option<NavGraph>,
    /// The body's motion, when the build had to measure it.
    measured: Option<Option<NavMotion>>,
}

impl NavGraphOrder {
    pub fn key(&self) -> NavGraphKey {
        self.key
    }

    /// Build it on this thread. The same graph as the cache builds.
    pub fn build(self) -> BuiltNavGraph {
        let known = self.motion.is_some();
        let motion = self.motion.unwrap_or_else(|| NavMotion::measure_with(&self.key.probe_body(), self.key.frame, self.kernels.as_ref()));
        let graph = self.ground.and_then(|ground| {
            build_graph(&self.key, &self.world, &self.exits, motion.as_ref(), ground, self.air, None)
        });
        BuiltNavGraph { key: self.key, graph, measured: (!known).then_some(motion) }
    }
}

/// The graph of `key`. `motion` is that of its body; `None` when it has none.
fn build_graph(
    key: &NavGraphKey,
    world: &World,
    exits: &[Aabb],
    motion: Option<&NavMotion>,
    ground: Arc<GroundMap>,
    air: Option<Arc<FlightMap>>,
    pool: Option<&bevy_tasks::TaskPool>,
) -> Option<NavGraph> {
    let span = key.band.map(NavBand::span);
    let body = key.probe_body();
    match key.method {
        GraphMethod::Ground => Some(NavGraph::connect_ground(world, exits, &body, key.frame, ground, span)),
        GraphMethod::Native => NavGraph::build_on_ground(world, exits, &body, key.frame, motion?, pool, None, ground, span, air),
        GraphMethod::Estimated => Some(NavGraph::estimate_on_ground(world, exits, &body, key.frame, motion?, ground, span)),
    }
}

/// One number for the world a graph is built from, and the exits it avoids.
///
/// A graph is built by stepping a probe body through the WHOLE world (its
/// rollouts call the movement kernel), so the number folds every field of the
/// world the kernel can read: each block whole, the water and climbable
/// regions, the surface chains, the edges, the size. It folds them through
/// serde, so a field added to the world later is in the number without an
/// edit here. Only `name` fields are left out: a label is not geometry. Two
/// worlds with one number have the same graph.
pub fn geometry_stamp(world: &World, exits: &[Aabb]) -> u64 {
    use serde::Serialize as _;
    let mut fold = fingerprint::Fold(0x6e61_765f_6772_6170);
    // The fold cannot fail: its error type has no value.
    let _ = world.serialize(&mut fold);
    fold.fold(exits.len() as u64);
    for exit in exits {
        fold.fold(((exit.min.x.to_bits() as u64) << 32) | exit.min.y.to_bits() as u64);
        fold.fold(((exit.max.x.to_bits() as u64) << 32) | exit.max.y.to_bits() as u64);
    }
    ae::navigation::mix(fold.0)
}

/// The stamps of live rooms' navigation ground ([`RoomCollision::navigation_ground`]:
/// the authored geometry and the platforms at rest) and the exit bounds.
/// Keep the stamp across ticks while all three inputs agree.
/// Fold the world again when the geometry, exits or still platforms
/// change. The fold reads the
/// whole world: 5 us for the median shipped room and 21 us for the largest
/// (`hall_of_characters`), in a debug build (measured 2026-10-18). A room
/// with no platform at rest has the stamp of its authored geometry, and no
/// composed copy.
#[derive(Default)]
pub struct GeometryStamps {
    /// The grounds asked for before the last [`Self::retire_unused`].
    kept: Vec<StampedGround>,
    /// The grounds asked for since.
    used: Vec<StampedGround>,
    folds: u64,
}

#[derive(Clone)]
struct StampedGround {
    exits: Vec<Aabb>,
    revision: GeometryRevision,
    /// The still platforms, folded; 0 for none.
    platforms: u64,
    stamp: u64,
    /// The authored world with the still platforms; `None` when there are
    /// none (the ground is the authored world).
    composed: Option<Arc<World>>,
}

impl GeometryStamps {
    /// The stamp of `room`'s navigation ground, and that ground when it is
    /// not the authored world ([`RoomCollision::base`]).
    pub fn of(&mut self, room: RoomCollision<'_>, exits: &[Aabb]) -> (u64, Option<Arc<World>>) {
        let revision = room.geometry_revision();
        let (blocks, lines) = room.still_platform_parts();
        let platforms = if blocks.is_empty() && lines.is_empty() {
            0
        } else {
            use serde::Serialize as _;
            let mut fold = fingerprint::Fold(0x7374_696c_6c5f_706c);
            let _ = blocks.serialize(&mut fold);
            let _ = lines.serialize(&mut fold);
            ae::navigation::mix(fold.0) | 1
        };
        let same = |ground: &&StampedGround| ground.revision == revision && ground.platforms == platforms && ground.exits == exits;
        if let Some(ground) = self.used.iter().find(same) {
            return (ground.stamp, ground.composed.clone());
        }
        let ground = match self.kept.iter().find(same) {
            Some(ground) => ground.clone(),
            None => {
                self.folds += 1;
                let composed = match room.navigation_ground() {
                    std::borrow::Cow::Borrowed(_) => None,
                    std::borrow::Cow::Owned(world) => Some(Arc::new(world)),
                };
                let stamp = geometry_stamp(composed.as_deref().unwrap_or(room.base()), exits);
                StampedGround { revision, platforms, stamp, composed, exits: exits.to_vec() }
            }
        };
        let out = (ground.stamp, ground.composed.clone());
        self.used.push(ground);
        out
    }

    /// Forget each stamp not asked for since the last call: of a room that
    /// is gone, or of geometry written since.
    pub fn retire_unused(&mut self) {
        self.kept = std::mem::take(&mut self.used);
    }

    /// How many times a world was folded. For tests and instruments.
    pub fn folds(&self) -> u64 {
        self.folds
    }
}

/// A serde serializer that folds each value into one number, with no
/// allocation: floats by their bits, strings by their bytes, an enum by its
/// variant, a sequence by its length and an end mark. Each value is folded by
/// a multiply and a rotate (as FxHash does), and the result is mixed once at
/// the end: a world has a few values for each block, and the stamp is asked
/// for each tick.
mod fingerprint {
    use serde::ser::{self, Serialize};

    pub(super) struct Fold(pub u64);

    impl Fold {
        pub(super) fn fold(&mut self, value: u64) {
            self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
        }

        fn bytes(&mut self, bytes: &[u8]) {
            self.fold(bytes.len() as u64);
            for chunk in bytes.chunks(8) {
                let mut word = [0u8; 8];
                word[..chunk.len()].copy_from_slice(chunk);
                self.fold(u64::from_le_bytes(word));
            }
        }
    }

    /// The end of a sequence, a tuple or a struct, so `[a][b]` and `[a, b]`
    /// fold apart.
    const END: u64 = 0x656e_645f_6d61_726b;

    #[derive(Debug)]
    pub(super) enum Never {}

    impl std::fmt::Display for Never {
        fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match *self {}
        }
    }

    impl std::error::Error for Never {}

    impl ser::Error for Never {
        fn custom<T: std::fmt::Display>(_: T) -> Self {
            unreachable!("the fold never fails")
        }
    }

    type Done = Result<(), Never>;

    impl ser::Serializer for &mut Fold {
        type Ok = ();
        type Error = Never;
        type SerializeSeq = Self;
        type SerializeTuple = Self;
        type SerializeTupleStruct = Self;
        type SerializeTupleVariant = Self;
        type SerializeMap = Self;
        type SerializeStruct = Self;
        type SerializeStructVariant = Self;

        fn serialize_bool(self, v: bool) -> Done { self.fold(u64::from(v)); Ok(()) }
        fn serialize_i8(self, v: i8) -> Done { self.fold(v as u64); Ok(()) }
        fn serialize_i16(self, v: i16) -> Done { self.fold(v as u64); Ok(()) }
        fn serialize_i32(self, v: i32) -> Done { self.fold(v as u64); Ok(()) }
        fn serialize_i64(self, v: i64) -> Done { self.fold(v as u64); Ok(()) }
        fn serialize_u8(self, v: u8) -> Done { self.fold(u64::from(v)); Ok(()) }
        fn serialize_u16(self, v: u16) -> Done { self.fold(u64::from(v)); Ok(()) }
        fn serialize_u32(self, v: u32) -> Done { self.fold(u64::from(v)); Ok(()) }
        fn serialize_u64(self, v: u64) -> Done { self.fold(v); Ok(()) }
        fn serialize_f32(self, v: f32) -> Done { self.fold(u64::from(v.to_bits())); Ok(()) }
        fn serialize_f64(self, v: f64) -> Done { self.fold(v.to_bits()); Ok(()) }
        fn serialize_char(self, v: char) -> Done { self.fold(u64::from(v)); Ok(()) }
        fn serialize_str(self, v: &str) -> Done { self.bytes(v.as_bytes()); Ok(()) }
        fn serialize_bytes(self, v: &[u8]) -> Done { self.bytes(v); Ok(()) }
        fn serialize_none(self) -> Done { self.fold(0); Ok(()) }
        fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Done { self.fold(1); value.serialize(self) }
        fn serialize_unit(self) -> Done { self.fold(2); Ok(()) }
        fn serialize_unit_struct(self, _: &'static str) -> Done { self.fold(2); Ok(()) }
        fn serialize_unit_variant(self, _: &'static str, index: u32, _: &'static str) -> Done {
            self.fold(u64::from(index));
            Ok(())
        }
        fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: &'static str, value: &T) -> Done {
            value.serialize(self)
        }
        fn serialize_newtype_variant<T: ?Sized + Serialize>(self, _: &'static str, index: u32, _: &'static str, value: &T) -> Done {
            self.fold(u64::from(index));
            value.serialize(self)
        }
        fn serialize_seq(self, len: Option<usize>) -> Result<Self, Never> {
            self.fold(len.map_or(u64::MAX, |len| len as u64));
            Ok(self)
        }
        fn serialize_tuple(self, _: usize) -> Result<Self, Never> { Ok(self) }
        fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Self, Never> { Ok(self) }
        fn serialize_tuple_variant(self, _: &'static str, index: u32, _: &'static str, _: usize) -> Result<Self, Never> {
            self.fold(u64::from(index));
            Ok(self)
        }
        fn serialize_map(self, len: Option<usize>) -> Result<Self, Never> {
            self.fold(len.map_or(u64::MAX, |len| len as u64));
            Ok(self)
        }
        fn serialize_struct(self, _: &'static str, _: usize) -> Result<Self, Never> { Ok(self) }
        fn serialize_struct_variant(self, _: &'static str, index: u32, _: &'static str, _: usize) -> Result<Self, Never> {
            self.fold(u64::from(index));
            Ok(self)
        }
    }

    impl ser::SerializeSeq for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Done { value.serialize(&mut **self) }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeTuple for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Done { value.serialize(&mut **self) }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeTupleStruct for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Done { value.serialize(&mut **self) }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeTupleVariant for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Done { value.serialize(&mut **self) }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeMap for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Done { key.serialize(&mut **self) }
        fn serialize_value<T: ?Sized + Serialize>(&mut self, value: &T) -> Done { value.serialize(&mut **self) }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeStruct for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Done {
            // A label is not geometry.
            if key == "name" {
                return Ok(());
            }
            value.serialize(&mut **self)
        }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }

    impl ser::SerializeStructVariant for &mut Fold {
        type Ok = ();
        type Error = Never;
        fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Done {
            if key == "name" {
                return Ok(());
            }
            value.serialize(&mut **self)
        }
        fn end(self) -> Done { self.fold(END); Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(blocks: Vec<ae::Block>) -> World {
        World::new("room", Vec2::new(800.0, 600.0), Vec2::ZERO, blocks)
    }

    /// ⭐ THE WORKING SET IS PINNED (E4). Capacity 16, and 17 distinct
    /// graphs asked for in turn each tick: a FIFO evicts each one before
    /// its next use and builds all 17 every tick. Demanded graphs are not
    /// evicted, so the second tick builds none. The control: a graph no
    /// longer asked for is spare, and it is the one that goes.
    #[test]
    fn graphs_asked_for_each_tick_are_not_evicted_before_their_next_use() {
        let body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, AbilitySet::NONE);
        let key = |room: u64| {
            NavGraphKey::from_stamp(room, body.model.spec(), body.abilities.abilities, Vec2::splat(16.0), BodyMaterial::IDENTITY, body.base_size, MotionFrame::from_direction(Vec2::Y, 980.0))
        };
        let mut cache = NavGraphCache::with_capacity(16);
        for _tick in 0..2 {
            cache.begin_demand();
            for room in 0..17 {
                let _ = cache.get_or_build(key(room), || None);
            }
        }
        assert_eq!(cache.builds(), 17, "a graph in use was evicted and built again");
        assert_eq!(cache.len(), 17, "the cache grew to its demand");
        // The control: room 0 is no longer asked for, so a new graph evicts it.
        cache.begin_demand();
        for room in 1..18 {
            let _ = cache.get_or_build(key(room), || None);
        }
        assert_eq!(cache.builds(), 18);
        assert!(cache.get(&key(0)).is_none(), "the spare graph stayed");
        assert!(cache.get(&key(1)).is_some());
    }

    /// The map of a band has the links that the map of the whole room has there,
    /// and no others. A goal past the band asks for the whole room, and a room
    /// of ordinary width has no bands.
    #[test]
    fn a_wide_room_has_the_same_links_in_the_band_near_the_body() {
        let floor = 500.0;
        let mut blocks = vec![ae::Block::solid("floor", Vec2::new(0.0, floor), Vec2::new(20_000.0, 100.0))];
        blocks.extend((0..20).map(|i| ae::Block::one_way("ledge", Vec2::new(500.0 + 1000.0 * i as f32, floor - 60.0), Vec2::new(200.0, 16.0))));
        let world = World::new("wide", Vec2::new(20_000.0, 600.0), Vec2::ZERO, blocks);
        let abilities = AbilitySet { move_horizontal: true, jump: true, ..AbilitySet::NONE };
        let body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities);
        let frame = MotionFrame::from_direction(Vec2::Y, ae::movement::GRAVITY);
        let whole = NavGraphKey::new(&world, &[], body.model.spec(), abilities, body.kinematics.canonical_size,
            body.kinematics.material, body.base_size, frame);
        let feet = Vec2::new(10_000.0, floor);
        let band = NavBand::of(world.size, frame.side(), feet, [feet + Vec2::X * NavBand::LENGTH]).expect("a wide room has bands");
        let mut cache = NavGraphCache::with_capacity(2);
        let mut links = |key| cache.get_or_build_measured(key, &world, &[], None).unwrap().clone();
        let (whole, near) = (links(whole), links(whole.in_band(Some(band))));
        let expected: Vec<_> = whole.links.iter()
            .filter(|link| [link.from, link.to].iter().all(|surface| whole.ground.surfaces[*surface].touches(Some(band.span()))))
            .map(|link| (link.from, link.to, link.leg)).collect();
        assert!(!expected.is_empty() && expected.len() < whole.links.len());
        assert_eq!(near.links.iter().map(|link| (link.from, link.to, link.leg)).collect::<Vec<_>>(), expected);

        assert_eq!(NavBand::of(world.size, frame.side(), feet, [Vec2::new(100.0, floor)]), None);
        assert_eq!(NavBand::of(Vec2::new(3.0 * NavBand::LENGTH, 600.0), frame.side(), feet, []), None);
    }

    /// Each band of a wide room has its own links and the one map of the air.
    #[test]
    fn the_bands_of_a_room_share_the_air() {
        let floor = 500.0;
        let world = World::new("wide", Vec2::new(20_000.0, 600.0), Vec2::ZERO,
            vec![ae::Block::solid("floor", Vec2::new(0.0, floor), Vec2::new(20_000.0, 100.0))]);
        let abilities = AbilitySet { move_horizontal: true, jump: true, fly: true, fly_toggle: true, ..AbilitySet::NONE };
        let body = BodyClusterScratch::new_with_abilities(Vec2::ZERO, abilities);
        let frame = MotionFrame::from_direction(Vec2::Y, ae::movement::GRAVITY);
        let key = |size: Vec2| NavGraphKey::new(&world, &[], body.model.spec(), abilities, size,
            body.kinematics.material, body.base_size, frame);
        let size = body.kinematics.canonical_size;
        let mut cache = NavGraphCache::with_capacity(4);
        let mut air = |size: Vec2, x: f32| {
            let band = NavBand::of(world.size, frame.side(), Vec2::new(x, floor), []);
            assert!(band.is_some());
            cache.get_or_build_measured(key(size).in_band(band), &world, &[], None).unwrap().flight.clone().unwrap()
        };
        let (near, far, wider) = (air(size, 3_000.0), air(size, 15_000.0), air(size * 1.5, 3_000.0));
        assert!(Arc::ptr_eq(&near, &far), "the same air was mapped again");
        assert!(!Arc::ptr_eq(&near, &wider), "another body has other air");
    }

    fn floor() -> ae::Block {
        ae::Block::solid("floor", Vec2::new(0.0, 500.0), Vec2::new(800.0, 100.0))
    }

    /// A graph's rollouts step a body through the whole world, so each part of
    /// the world the movement kernel reads moves the stamp: water, a climbable
    /// region, a surface chain, a block's kind and its velocity, the edges.
    /// The control: a new label on a block is the same geometry, and the same
    /// stamp. (Found in review, 2026-10-17: the stamp read blocks, a few kind
    /// predicates and the exits, so a dry room's graph answered for a wet one.)
    #[test]
    fn each_part_of_the_world_the_kernel_reads_moves_the_stamp() {
        let dry = room(vec![floor()]);
        let stamp = |world: &World| geometry_stamp(world, &[]);
        let base = stamp(&dry);
        let region = ae::Aabb::new(Vec2::new(300.0, 300.0), Vec2::new(200.0, 200.0));

        let mut renamed = floor();
        renamed.name = "ground".into();
        assert_eq!(stamp(&room(vec![renamed])), base, "control: a label is not geometry");

        let mut wet = dry.clone();
        wet.water_regions.push(ae::WaterRegion::new(region, ae::WaterKind::Clear, Default::default()));
        let mut ladder = dry.clone();
        ladder.climbable_regions.push(ae::ClimbableRegion::new(region, ae::ClimbableKind::Ladder, Default::default()));
        let mut sloped = dry.clone();
        sloped.chains = vec![ae::SurfaceChain::open("slope", vec![Vec2::new(0.0, 500.0), Vec2::new(400.0, 300.0)])].into();
        let mut blink = floor();
        blink.kind = ae::BlockKind::BlinkWall { tier: ae::BlinkWallTier::Soft };
        let mut moving = floor();
        moving.velocity = Vec2::new(1.0, 0.0);
        let mut moving_faster = floor();
        moving_faster.velocity = Vec2::new(2.0, 0.0);
        let mut deeper = dry.clone();
        deeper.edges.fall += 100.0;
        for (what, world) in [
            ("water", wet),
            ("a ladder", ladder),
            ("a surface chain", sloped),
            ("a block's kind", room(vec![blink])),
            ("a block's velocity", room(vec![moving.clone()])),
            ("the edges", deeper),
        ] {
            assert_ne!(stamp(&world), base, "{what} did not move the stamp");
        }
        assert_ne!(
            stamp(&room(vec![moving])),
            stamp(&room(vec![moving_faster])),
            "two speeds of one moving block have one stamp"
        );
    }

    #[derive(bevy_ecs::resource::Resource, Default)]
    struct Stamped(GeometryStamps, Vec<u64>);

    fn stamp_the_room(collision: crate::collision::CollisionWorld, mut out: bevy_ecs::system::ResMut<Stamped>) {
        let out = &mut *out;
        let (stamp, composed) = out.0.of(collision.room(None).expect("one live room"), &[]);
        assert!(composed.is_none(), "a room with no still platform is its authored world");
        // A second reader in one run reads the kept stamp.
        assert_eq!(out.0.of(collision.room(None).expect("one live room"), &[]).0, stamp);
        out.0.retire_unused();
        out.1.push(stamp);
    }

    /// A room's stamp is folded once for each write to its geometry, and not
    /// each tick; a write that keeps the count of blocks is a write.
    #[test]
    fn a_room_is_stamped_again_only_when_its_geometry_is_written() {
        use bevy_ecs::world::World as EcsWorld;
        let mut world = EcsWorld::new();
        world.init_resource::<Stamped>();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, ae::RoomGeometry(room(vec![floor()])));
        let run = world.register_system(stamp_the_room);
        world.run_system(run).unwrap();
        world.run_system(run).unwrap();
        let stamps = |world: &EcsWorld| (world.resource::<Stamped>().0.folds(), world.resource::<Stamped>().1.clone());
        let (folds, seen) = stamps(&world);
        assert_eq!(folds, 1, "an unchanged room was folded again");
        assert_eq!(seen[0], geometry_stamp(&room(vec![floor()]), &[]), "the kept stamp is the geometry's");

        let mut lower = floor();
        lower.aabb = ae::Aabb::new(Vec2::new(400.0, 560.0), Vec2::new(400.0, 50.0));
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(&mut world, ae::RoomGeometry(room(vec![lower.clone()])));
        world.run_system(run).unwrap();
        let (folds, seen) = stamps(&world);
        assert_eq!(folds, 2, "a write to the geometry, with the count of blocks kept, was not seen");
        assert_eq!(seen[2], geometry_stamp(&room(vec![lower]), &[]), "the stamp of the geometry before the write");
    }
}
