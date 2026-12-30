//! The sky of a planet, up to space: a room source that opens the top of
//! each outdoor room of a country and hangs one sky over all of them
//! (`docs/planning/engine/continuous-space-travel-spike.md`, S2).
//!
//! The country is a ring: its rooms go round the planet. The sky is one flat
//! room at a smaller scale ([`Ring::scale`]): across is a place on the ring,
//! up is height above it. Only the picture bends ([`Bend`]), from nearly flat
//! at the bottom of the sky to a round planet at the top. So a body comes
//! down on the place that it is over, and one turn of the ring is a short
//! flight.
//!
//! The openings come from where the rooms are on the map, so new land has a
//! sky with nothing authored for it.
//!
//! Over the skies of one dimension is its space ([`SPACE`], [`SCIENCE_SPACE`]),
//! a room that is not a chart of anything. No space holds planets of two
//! dimensions: only a gate goes from one dimension to another. The
//! planets stand in it as round bodies at the size that their skies draw
//! them, each with a round well of gravity, and the view turns to the down of
//! the planet that is near. The top of a sky and the edge of its planet in
//! space are the same places ([`Planet::to_space`]), so what is seen from the
//! two sides of the crossing is one picture.

use ambition_platformer2d::world::rooms::{
    CameraClampMode, CameraComposition, CameraRegionSelection, CameraZoneSpec, GravityZoneSpec, LoadingZone, LoadingZoneActivation,
    LoadingZonePresentation, PropSpec, ResolvedRoom, RoomExit, RoomMetadata, RoomOpening, RoomSet, RoomSource, RoomSpec,
    SceneryCardSpec,
};
use ambition_platformer2d_core::{self as ae, AabbExt as _};

pub mod chart;
pub mod rocks;
pub mod warp;
pub(crate) mod course;

/// The address prefix of the skies and of space.
pub const DOMAIN: &str = "sky/";
/// The sky over the Western.
pub const WESTERN: &str = "sky/western";
/// The sky over the science dimension's planet.
pub const SCIENCE: &str = "sky/science";
/// The sky over the little moon, where the aliens live.
pub const ALIEN_MOON: &str = "sky/alien_moon";
/// The sky over the comet, where one man keeps a lawn.
pub const COMET: &str = "sky/comet";
/// The Western's space: the little moon and the comet are in it too.
pub const SPACE: &str = "sky/space";
/// The science dimension's space.
pub const SCIENCE_SPACE: &str = "sky/space_science";

/// The space at `address`, when it is one.
pub fn space_at(address: &str) -> Option<&'static chart::Space> {
    chart::chart().spaces.get(address)
}

/// The planets that are in the space at `address`.
pub fn planets_in(address: &str) -> impl Iterator<Item = &'static Planet> + Clone + '_ {
    PLANETS.iter().filter(move |planet| planet.space == address)
}

/// One planet: a country that goes round it, a sky, and a place in space.
pub struct Planet {
    /// The address of its sky.
    pub sky: &'static str,
    /// The address of the space that it is in: its dimension's.
    pub space: &'static str,
    pub title: &'static str,
    /// Which authored rooms are its country. An interior is left out later.
    is_land: fn(&str) -> bool,
    /// The room whose music and look the sky takes.
    road: &'static str,
    /// How far it is round the planet, in the sky's own units.
    pub ring: f32,
}

/// The planets, in the order that [`Planet::index`] states.
pub static PLANETS: [Planet; 4] = [
    Planet {
        sky: WESTERN,
        space: SPACE,
        title: "The Western",
        is_land: |id| id.starts_with("frontier_"),
        road: "frontier_belt",
        ring: 8192.0,
    },
    Planet {
        sky: SCIENCE,
        space: SCIENCE_SPACE,
        title: "Eureka",
        // Its land does not close yet: the sky's ring joins its two ends.
        is_land: |id| {
            matches!(
                id,
                "science_mine_yard"
                    | "eureka_test_range"
                    | "eureka_gate_court"
                    | "eureka_quad"
                    | "eureka_observatory"
                    | "eureka_elevator_station"
            )
        },
        road: "eureka_quad",
        ring: 4096.0,
    },
    Planet {
        sky: ALIEN_MOON,
        space: SPACE,
        title: "The Little Moon",
        is_land: |id| id.starts_with("alien_moon_"),
        road: "alien_moon_flats",
        ring: 2048.0,
    },
    Planet {
        sky: COMET,
        space: SPACE,
        title: "The Comet",
        is_land: |id| id.starts_with("comet_"),
        road: "comet_lawn",
        ring: 1536.0,
    },
];

/// How far a planet pulls past the top of its sky.
const PULL: f32 = 1800.0;
/// How far under the top of the sky, in space, the way into the sky begins.
/// A body that comes out of the sky arrives above it.
const RIM_DEPTH: f32 = 450.0;
/// How many pieces the way into a sky is made of, round the planet.
const RIM_PIECES: usize = 64;

/// The sky holds this many turns of the ring, side by side. The body comes in
/// on the middle one.
const TURNS: usize = 5;
/// The heights of the sky's bottom and top above the ground.
pub const BOTTOM: f32 = 900.0;
pub const TOP: f32 = 3200.0;
/// A high platform can stop a ship before it comes out of the cloud.
/// Use the clear height under the opening for the view and the descent.
pub(crate) fn clearance(world: &ae::World, x: f32, width: f32) -> f32 {
    let start = ae::Aabb::new(ae::Vec2::new(x, 1.0), ae::Vec2::new(width * 0.5, 1.0));
    world.first_body_sweep(start, ae::Vec2::Y * world.size.y.min(1500.0), |block| matches!(block.kind, ae::BlockKind::Solid))
        .map_or(world.size.y, |hit| hit.block.aabb.top().max(1.0))
}

/// Distance from the top edge to clear air in a surface room.
pub(crate) fn approach_depth(height: f32) -> f32 {
    900.0_f32.min(0.6 * height)
}

/// The ground, which is below the room: nothing stands on it here.
pub const GROUND_Y: f32 = TOP;

impl Planet {
    /// The planet whose sky is the room `address`.
    pub fn with_sky(address: &str) -> Option<&'static Planet> {
        PLANETS.iter().find(|planet| planet.sky == address)
    }

    /// The planet whose sky the room `spec` opens on.
    pub fn over(spec: &RoomSpec) -> Option<&'static Planet> {
        PLANETS.iter().filter(|planet| (planet.is_land)(&spec.id))
            .find(|_| spec.loading_zones.iter().any(|zone| zone.id.starts_with(UP_ZONE)))
    }

    pub fn index(&self) -> usize {
        PLANETS.iter().position(|planet| planet.sky == self.sky).expect("the planets are the ones listed")
    }

    /// Where its middle is in its space, as the chart states.
    pub fn at(&self) -> ae::Vec2 {
        chart::chart().spaces[self.space].planets[self.sky].into()
    }

    /// How far from its middle it pulls, in space.
    pub fn pull(&self) -> f32 {
        self.radius() + TOP + PULL
    }

    /// The radius of the planet when the picture is a full circle.
    pub fn radius(&self) -> f32 {
        self.ring / std::f32::consts::TAU
    }

    /// The left edge of the turn that the openings lead to: the place at the
    /// top of the planet in space.
    pub fn home_x(&self) -> f32 {
        self.ring * (TURNS / 2) as f32
    }

    /// The place in space of a place in this planet's sky.
    pub fn to_space(&self, at: ae::Vec2) -> ae::Vec2 {
        let (sin, cos) = ((at.x - self.home_x()) / self.radius()).sin_cos();
        self.at() + ae::Vec2::new(sin, -cos) * (self.radius() + GROUND_Y - at.y)
    }

    /// The place in this planet's sky, on its home turn, of a place in space.
    pub fn to_sky(&self, at: ae::Vec2) -> ae::Vec2 {
        let out = at - self.at();
        let round = out.x.atan2(-out.y);
        ae::Vec2::new(self.home_x() + round * self.radius(), GROUND_Y - (out.length() - self.radius()))
    }
}

/// The heights the climb is made of, above the ground.
pub mod height {
    /// The ground begins to bend, and is a full circle.
    pub const BEND: [f32; 2] = [800.0, 2600.0];
    /// The view of the country lets go for the one of the planet.
    pub const COUNTRY_VIEW: [f32; 2] = [1375.0, 2125.0];
    /// The view of the planet lets go for the one of far space.
    pub const NEAR_VIEW: [f32; 2] = [2125.0, 2550.0];
    /// The day thins to dark.
    pub const DARK: [f32; 2] = [1000.0, 2300.0];
    /// The stars come out.
    pub const STARS: [f32; 2] = [1300.0, 2600.0];
}

/// How much of the world a view shows, on the view's own scale, and how far
/// it looks from the body toward the planet.
pub struct SkyView {
    pub zoom: f32,
    pub lean: f32,
}
/// The view of the bottom of a sky. A room under it goes to this view before a
/// body leaves it (`presentation/climb.rs`).
pub const COUNTRY: SkyView = SkyView { zoom: 4.0, lean: 245.0 };
const NEAR_SPACE: SkyView = SkyView { zoom: 11.0, lean: 770.0 };
const FAR_SPACE: SkyView = SkyView { zoom: 15.0, lean: 1150.0 };
/// Among the rocks, and how far past the edge of a field that view begins.
const FIELD: SkyView = SkyView { zoom: 5.0, lean: 0.0 };
const FIELD_VIEW_EDGE: f32 = 800.0;
/// Between the planets.
const OPEN_SPACE: SkyView = SkyView { zoom: 18.0, lean: 0.0 };

/// The height of an opening, at the edge of its room.
const OPENING: f32 = 32.0;
/// A shorter piece of open edge gets no opening of its own: the openings
/// beside it take a body that leaves there.
const LEAST_OPENING: f32 = 64.0;
/// Rooms this close, one over the other, are one place: the way up from the
/// lower one is the upper one.
const STACKED: i32 = 64;
const UP_ZONE: &str = "sky_";
const DOWN_ZONE: &str = "land_";
/// The top of a sky, and the edge of a planet in space.
const OUT_ZONE: &str = "space";
const RIM_ZONE: &str = "rim_";

pub fn smoothstep([lo, hi]: [f32; 2], x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The picture of the ground from one place over it: nearly flat low down,
/// and round the planet in space, with every curve between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The place on the ring under the body, in room x: the top of the curve.
    pub anchor: f32,
    /// One over the radius the ground is drawn at: 0 is flat.
    pub curvature: f32,
}

impl Bend {
    /// The picture for a body at room x `anchor`, `height` above the ground.
    pub fn at(planet: &Planet, anchor: f32, height: f32) -> Self {
        Self { anchor, curvature: smoothstep(height::BEND, height) / planet.radius() }
    }

    /// The picture from space: a full circle, whose top is the left edge of
    /// the planet's home turn.
    pub fn round(planet: &Planet) -> Self {
        Self { anchor: planet.home_x(), curvature: 1.0 / planet.radius() }
    }

    /// Where the place `height` above the ground at room x `x` is drawn, in
    /// px right of and above the ground under the body.
    pub fn place(&self, x: f32, height: f32) -> [f32; 2] {
        let across = x - self.anchor;
        let angle = self.tilt(x);
        // The flat ground is the limit; near it the radius is past the
        // precision of an f32, so the short series is used.
        if self.curvature < 1.0e-6 {
            return [across, height - across * angle * 0.5];
        }
        let radius = 1.0 / self.curvature;
        // `1 - cos` as a square keeps its digits at a small angle.
        let half = (angle * 0.5).sin();
        [(radius + height) * angle.sin(), height * angle.cos() - 2.0 * radius * half * half]
    }

    /// How far a thing that stands at room x `x` leans to the right, in radians.
    pub fn tilt(&self, x: f32) -> f32 {
        (x - self.anchor) * self.curvature
    }
}

/// How many times faster the picture goes round `planet` than a body flies
/// across its sky at `height` above the ground: 1 on flat ground, and more as
/// the ground bends.
pub fn round_factor(planet: &Planet, height: f32) -> f32 {
    1.0 + height * Bend::at(planet, 0.0, height).curvature
}

/// The turn of the ring that brings a thing at `x` nearest to `anchor`, in px
/// to add to `x`.
pub fn nearest_turn(ring: f32, x: f32, anchor: f32) -> f32 {
    ((anchor - x) / ring).round() * ring
}

#[cfg(feature = "render")]
pub(crate) mod profile;

/// An outdoor room of the country, where the map puts it.
struct Plot<'a> {
    spec: &'a RoomSpec,
    left: i32,
    top: i32,
}

impl Plot<'_> {
    fn right(&self) -> i32 {
        self.left + self.spec.world.size.x as i32
    }

    fn bottom(&self) -> i32 {
        self.top + self.spec.world.size.y as i32
    }

    fn spans(&self, piece: [i32; 2]) -> bool {
        self.left <= piece[0] && piece[1] <= self.right()
    }

    /// The piece of this room's top edge from map x `piece[0]` to `piece[1]`,
    /// when a body can go out through all of it.
    fn opening(&self, piece: [i32; 2]) -> Option<ae::Aabb> {
        let at = ae::Vec2::new((piece[0] - self.left) as f32, 0.0);
        let opening = ae::aabb_from_min_size(at, ae::Vec2::new((piece[1] - piece[0]) as f32, OPENING));
        let closed = self.spec.world.blocks.iter().any(|block| block.aabb.strict_intersects(opening))
            || self
                .spec
                .loading_zones
                .iter()
                .any(|zone| !zone.id.starts_with(UP_ZONE) && zone.aabb.strict_intersects(opening));
        (self.spans(piece) && !closed).then_some(opening)
    }

    /// Follow connected solids up from the bottom. A gap separates a platform from the ground.
    fn ground_at(&self, x: f32) -> Option<f32> {
        let mut column: Vec<_> = self.spec.world.blocks.iter()
            .filter(|block| matches!(block.kind, ae::BlockKind::Solid))
            .map(|block| block.aabb)
            .filter(|area| area.left() <= x && x < area.right())
            .collect();
        column.sort_unstable_by(|a, b| b.bottom().total_cmp(&a.bottom()));
        let mut y = self.spec.world.size.y;
        for area in column {
            if area.bottom() < y {
                break;
            }
            y = y.min(area.top());
        }
        (y < self.spec.world.size.y).then_some(y)
    }

    /// The level that most of the room's ground is at.
    fn floor(&self) -> f32 {
        let mut levels = std::collections::BTreeMap::<i32, f32>::new();
        for block in &self.spec.world.blocks {
            if matches!(block.kind, ae::BlockKind::Solid) {
                *levels.entry(block.aabb.top() as i32).or_default() += block.aabb.width();
            }
        }
        // The lowest of equals: the last one.
        levels
            .into_iter()
            .filter(|(top, _)| *top > OPENING as i32)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(self.spec.world.size.y, |(top, _)| top as f32)
    }
}

/// One piece of the ring: the rooms that open on the sky there, highest
/// first. A body that comes down lands in the first.
struct Piece<'a> {
    span: [i32; 2],
    rooms: Vec<(&'a Plot<'a>, ae::Aabb)>,
}

/// The country as it goes round the planet.
struct Ring<'a> {
    planet: &'static Planet,
    plots: Vec<Plot<'a>>,
    west: i32,
    width: i32,
}

impl<'a> Ring<'a> {
    /// The outdoor rooms of the authored world that go round `planet`, or
    /// `None` when the world has none (another game's, or a fixture's).
    fn of(planet: &'static Planet, rooms: impl Iterator<Item = &'a RoomSpec>) -> Option<Self> {
        let plots: Vec<Plot> = rooms
            .filter(|spec| (planet.is_land)(&spec.id))
            .filter(|spec| !spec.metadata.biome.as_deref().unwrap_or("").ends_with("_interior"))
            .filter_map(|spec| spec.metadata.map_origin.map(|[left, top]| Plot { spec, left, top }))
            .collect();
        let west = plots.iter().map(|plot| plot.left).min()?;
        let width = plots.iter().map(Plot::right).max()? - west;
        Some(Self { planet, plots, west, width })
    }

    /// How much smaller the sky is than the country.
    fn scale(&self) -> f32 {
        self.width as f32 / self.planet.ring
    }

    /// Where map x `x` is on the home turn of the sky.
    fn across(&self, x: f32) -> f32 {
        self.planet.home_x() + (x - self.west as f32) / self.scale()
    }

    /// The ring, cut where any room or the open part of its top begins or
    /// ends, so that one set of rooms is under all of a piece.
    fn pieces(&self) -> Vec<Piece<'_>> {
        let mut cuts = std::collections::BTreeSet::new();
        for plot in &self.plots {
            cuts.extend([plot.left, plot.right()]);
            let edges = plot.spec.world.blocks.iter().map(|block| block.aabb);
            let ways = plot.spec.loading_zones.iter().filter(|zone| !zone.id.starts_with(UP_ZONE)).map(|zone| zone.aabb);
            for edge in edges.chain(ways).filter(|edge| edge.top() < OPENING) {
                cuts.extend(
                    [edge.left().floor(), edge.right().ceil()].map(|x| (plot.left + x as i32).clamp(plot.left, plot.right())),
                );
            }
        }
        let cuts: Vec<i32> = cuts.into_iter().collect();
        cuts.windows(2)
            .map(|pair| [pair[0], pair[1]])
            .filter(|[from, to]| (to - from) as f32 >= LEAST_OPENING)
            .filter_map(|span| {
                let under_another = |plot: &Plot| {
                    self.plots
                        .iter()
                        .filter(|over| over.top < plot.top && (plot.top - over.bottom()).abs() <= STACKED)
                        .any(|over| over.opening(span).is_some())
                };
                let mut rooms: Vec<_> = self
                    .plots
                    .iter()
                    .filter(|plot| !under_another(plot))
                    .filter_map(|plot| Some((plot, plot.opening(span)?)))
                    .collect();
                rooms.sort_by_key(|(plot, _)| plot.top);
                (!rooms.is_empty()).then_some(Piece { span, rooms })
            })
            .collect()
    }
}

fn boundary(id: String, name: &str, aabb: ae::Aabb) -> LoadingZone {
    LoadingZone {
        presentation: LoadingZonePresentation::Boundary,
        id,
        name: name.to_string(),
        activation: LoadingZoneActivation::EdgeExit,
        aabb,
    }
}

/// The room source of the skies.
pub struct Skies;

/// The digest of the files that make the rooms, which is all that [`Skies`] resolves with.
pub const IMPLEMENTATION: u64 =
    ambition_platformer2d::world::rooms::implementation_digest(&[
        include_bytes!("sky.rs"),
        include_bytes!("sky/chart.rs"),
        include_bytes!("sky/chart.ron"),
        include_bytes!("sky/rocks.rs"),
    ]);

impl RoomSource for Skies {
    fn domain(&self) -> &str {
        DOMAIN
    }

    fn identity(&self) -> String {
        format!("skies v2; implementation {IMPLEMENTATION:016x}")
    }

    fn openings(&self, authored: &[RoomSpec]) -> Vec<RoomOpening> {
        let mut openings = Vec::new();
        for ring in PLANETS.iter().filter_map(|planet| Ring::of(planet, authored.iter())) {
            for (nth, piece) in ring.pieces().iter().enumerate() {
                for (plot, aabb) in &piece.rooms {
                    openings.push(RoomOpening {
                        room: plot.spec.id.clone(),
                        zone: boundary(format!("{UP_ZONE}{nth}"), "The sky", *aabb),
                        to_room: ring.planet.sky.to_string(),
                        to_zone: format!("{DOWN_ZONE}{}_{nth}", TURNS / 2),
                    });
                }
            }
        }
        openings
    }

    fn carried(&self, from: &str, to: &str, at: ae::Vec2) -> Option<ae::Vec2> {
        match rim_between(from, to)? {
            (planet, Rim::Out) => Some(planet.to_space(at)),
            (planet, Rim::In) => Some(planet.to_sky(at)),
        }
    }

    fn carried_motion(&self, from: &str, to: &str, arrival: ae::Vec2) -> Option<ae::Mat2> {
        // Out of a sky, the sky's down becomes the way to the planet's middle,
        // and a way round grows with the distance from it.
        match rim_between(from, to)? {
            (planet, Rim::Out) => {
                let out = arrival - planet.at();
                let wider = ae::Vec2::new(out.length() / planet.radius(), 1.0);
                Some(ae::Mat2::from_angle(out.x.atan2(-out.y)) * ae::Mat2::from_diagonal(wider))
            }
            (planet, Rim::In) => {
                let turn = -(arrival.x - planet.home_x()) / planet.radius();
                let narrower = ae::Vec2::new(planet.radius() / (planet.radius() + GROUND_Y - arrival.y), 1.0);
                Some(ae::Mat2::from_diagonal(narrower) * ae::Mat2::from_angle(turn))
            }
        }
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        if space_at(address).is_some() {
            return space(address, world);
        }
        let planet = Planet::with_sky(address).ok_or_else(|| format!("no planet has the sky `{address}`"))?;
        let ring = Ring::of(planet, world.rooms().iter()).ok_or_else(|| format!("{} is not in this world", planet.title))?;
        Ok(sky_over(&ring))
    }
}

/// Which way a body goes over the edge between a sky and its space.
enum Rim {
    Out,
    In,
}

/// The planet whose edge is between the rooms `from` and `to`, if one is.
fn rim_between(from: &str, to: &str) -> Option<(&'static Planet, Rim)> {
    let edge = |sky: &str, space: &str| Planet::with_sky(sky).filter(|planet| planet.space == space);
    edge(from, to).map(|planet| (planet, Rim::Out)).or_else(|| edge(to, from).map(|planet| (planet, Rim::In)))
}

fn wall(name: &str, min: ae::Vec2, size: ae::Vec2) -> ae::Block {
    ae::Block::solid(name, min, size).with_art_color([0.0; 4])
}

fn sky_over(ring: &Ring) -> ResolvedRoom {
    let planet = ring.planet;
    let size = ae::Vec2::new(planet.ring * TURNS as f32, TOP - BOTTOM);
    // Closed at the far ends.
    let blocks = vec![
        wall("west", ae::Vec2::new(-200.0, -200.0), ae::Vec2::new(200.0, size.y + 400.0)),
        wall("east", ae::Vec2::new(size.x, -200.0), ae::Vec2::new(200.0, size.y + 400.0)),
    ];
    let spawn = ae::Vec2::new(planet.home_x() + planet.ring * 0.5, size.y - 400.0);
    let mut spec = RoomSpec::new(planet.sky, ae::World::new(planet.sky, size, spawn, blocks));
    let top = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(size.x, OPENING));
    spec.loading_zones.push(boundary(OUT_ZONE.to_string(), "Space", top));
    let mut exits =
        vec![RoomExit { zone: OUT_ZONE.to_string(), to_room: planet.space.to_string(), to_zone: rim_zone(planet, 0) }];
    for (nth, piece) in ring.pieces().iter().enumerate() {
        let [from, to] = piece.span.map(|x| ring.across(x as f32) - planet.home_x());
        let (land, _) = piece.rooms[0];
        // A piece narrower than it is high would read as a side exit.
        let high = OPENING.min((to - from) * 0.9);
        for turn in 0..TURNS {
            let id = format!("{DOWN_ZONE}{turn}_{nth}");
            let min = ae::Vec2::new(planet.ring * turn as f32 + from, size.y - high);
            let opening = ae::aabb_from_min_size(min, ae::Vec2::new(to - from, high));
            spec.loading_zones.push(boundary(id.clone(), planet.title, opening));
            exits.push(RoomExit { zone: id, to_room: land.spec.id.clone(), to_zone: format!("{UP_ZONE}{nth}") });
        }
    }
    spec.metadata = high_metadata(ring, format!("Over {}", planet.title));
    picture(ring, 0.0, &mut spec);
    spec.camera_zones = sky_views(size);
    ResolvedRoom { spec, exits }
}

/// The music and look of the road of `ring`, for a room over it.
fn high_metadata(ring: &Ring, title: String) -> RoomMetadata {
    let road = ring.plots.iter().find(|plot| plot.spec.id == ring.planet.road);
    RoomMetadata {
        map_origin: None,
        dangerous: false,
        title: Some(title),
        ..road.map(|plot| plot.spec.metadata.clone()).unwrap_or_default()
    }
}

fn rim_zone(planet: &Planet, nth: usize) -> String {
    format!("{RIM_ZONE}{}_{nth}", planet.index())
}

/// How far apart the charts of the planets' things are in the space room:
/// the space itself is before the first of them, and each planet's things have
/// the places that they have in its sky, that much farther on. The picture puts them on the planet.
pub const CHART_WIDTH: f32 = 100_000.0;

/// The space room at `address`: its planets that this world has, each a round
/// well with a way into its sky all round it.
fn space(address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
    let space = space_at(address).ok_or_else(|| format!("no space is at `{address}`"))?;
    let size = ae::Vec2::from(space.size);
    let rings: Vec<Ring> = planets_in(address).filter_map(|planet| Ring::of(planet, world.rooms().iter())).collect();
    let first = rings.first().ok_or_else(|| format!("no planet of `{address}` is in this world"))?;
    let past = ae::Vec2::splat(400.0);
    let blocks = vec![
        wall("top", ae::Vec2::new(-400.0, -400.0), ae::Vec2::new(size.x + 800.0, 400.0)),
        wall("bottom", ae::Vec2::new(-400.0, size.y), ae::Vec2::new(size.x + 800.0, 400.0)),
        wall("west", -past, ae::Vec2::new(400.0, size.y + 800.0)),
        wall("east", ae::Vec2::new(size.x, -400.0), ae::Vec2::new(400.0, size.y + 800.0)),
    ];
    let spawn = first.planet.to_space(ae::Vec2::new(first.planet.home_x(), -300.0));
    let mut spec = RoomSpec::new(address, ae::World::new(address, size, spawn, blocks));
    let mut exits = Vec::new();
    let view = |id: &str, aabb: ae::Aabb, priority: i32, view: &SkyView| view_zone(id, aabb, priority, view, size);
    spec.camera_zones.push(view("space_open", ae::aabb_from_min_size(ae::Vec2::ZERO, size), 0, &OPEN_SPACE));
    // Among the rocks the view is near, to fly and fight in.
    for field in &space.fields {
        let reach = ae::Vec2::from(field.reach) + ae::Vec2::splat(FIELD_VIEW_EDGE);
        let mut near = view(&field.id, ae::Aabb::new(field.middle.into(), reach), 2, &FIELD);
        near.composition.selection = CameraRegionSelection::BlendEdge;
        near.composition.blend_width = FIELD_VIEW_EDGE * 2.0;
        spec.camera_zones.push(near);
    }
    for ring in &rings {
        let planet = ring.planet;
        let centre = planet.at();
        let reach = planet.pull();
        spec.gravity_zones.push(GravityZoneSpec {
            id: format!("{}/well", planet.sky),
            name: planet.title.to_string(),
            center: centre,
            half_extent: ae::Vec2::splat(reach),
            dir: ae::Vec2::ZERO,
            oscillate_amplitude: 0.0,
            oscillate_freq: 0.0,
        });
        let rim = planet.radius() + TOP - RIM_DEPTH;
        let half = rim * std::f32::consts::TAU / RIM_PIECES as f32 * 0.55;
        for nth in 0..RIM_PIECES {
            let (sin, cos) = (std::f32::consts::TAU * nth as f32 / RIM_PIECES as f32).sin_cos();
            let id = rim_zone(planet, nth);
            let at = ae::Aabb::new(centre + ae::Vec2::new(sin, -cos) * rim, ae::Vec2::splat(half));
            spec.loading_zones.push(boundary(id.clone(), planet.title, at));
            exits.push(RoomExit { zone: id, to_room: planet.sky.to_string(), to_zone: OUT_ZONE.to_string() });
        }
        let mut near = view(planet.sky, ae::Aabb::new(centre, ae::Vec2::splat(reach)), 1, &FAR_SPACE);
        near.composition.selection = CameraRegionSelection::BlendEdge;
        near.composition.blend_width = PULL - 100.0;
        spec.camera_zones.push(near);
        picture(ring, CHART_WIDTH * (planet.index() + 1) as f32, &mut spec);
    }
    let wells: Vec<_> = rings.iter().map(|ring| (ring.planet.at(), ring.planet.pull())).collect();
    spec.placements = space.rocks(chart::chart().lane, &wells).iter().map(rocks::placement).collect();
    spec.metadata = RoomMetadata {
        view_frame: Some(ae::CameraReferenceFrame::SubjectFrame),
        ..high_metadata(first, "Space".to_string())
    };
    Ok(ResolvedRoom { spec, exits })
}

/// The largest things that stand in each part of a room under the open sky, on
/// the ground of the ring at the sky's scale: what the country looks like from
/// above it.
/// `chart` is how far to the right the planet's places begin.
fn picture(ring: &Ring, chart: f32, spec: &mut RoomSpec) {
    /// How far the eye is from the road when the view is on it: what makes a
    /// far card small.
    const EYE: f32 = 700.0;
    /// A smaller thing is not seen from the sky, px in the country.
    const LEAST: f32 = 90.0;
    /// How wide a part of a room is, px, and how many things it shows. A long
    /// room has many parts, so that its things are along all of it.
    const PART: f32 = 4096.0;
    const CARDS: usize = 18;
    const PROPS: usize = 12;
    /// Reserve one place for each depth in a part, then fill the part in size order.
    fn thin<T>(things: &mut Vec<T>, most: usize, at: impl Fn(&T) -> (f32, u32)) {
        let mut depths = std::collections::BTreeSet::new();
        let mut kept = std::collections::BTreeMap::<i32, usize>::new();
        let mut selected = vec![false; things.len()];
        for first_only in [true, false] {
            for (thing, selected) in things.iter().zip(&mut selected) {
                let (x, depth) = at(thing);
                let part = (x / PART).floor() as i32;
                if *selected || (first_only && !depths.insert((part, depth))) {
                    continue;
                }
                let count = kept.entry(part).or_default();
                if *count < most {
                    *count += 1;
                    *selected = true;
                }
            }
        }
        let mut selected = selected.into_iter();
        things.retain(|_| selected.next().unwrap());
    }
    let scale = ring.scale();
    let pieces = ring.pieces();
    let mut cards: Vec<(f32, SceneryCardSpec)> = Vec::new();
    for plot in &ring.plots {
        // Seen from the sky, a room under another is not there.
        let seen = |x: f32| {
            let x = plot.left as f32 + x;
            pieces
                .iter()
                .find(|piece| piece.span[0] as f32 <= x && x <= piece.span[1] as f32)
                .is_some_and(|piece| std::ptr::eq(piece.rooms[0].0, plot))
        };
        let place = |floor: f32, centre: f32, foot: f32, size: ae::Vec2, near: f32| {
            let floor = plot.ground_at(centre).unwrap_or(floor);
            let size = size * near / scale;
            ae::Vec2::new(chart + ring.across(plot.left as f32 + centre) - size.x * 0.5, GROUND_Y - (floor - foot) * near / scale - size.y)
        };
        let area = |near: f32, size: ae::Vec2| near * near * size.x * size.y;
        let mut cards_here: Vec<(f32, &SceneryCardSpec)> = plot
            .spec
            .scenery
            .iter()
            .filter(|card| card.depth <= 0.0 && seen(card.min.x + card.size.x * 0.5))
            .map(|card| (EYE / (EYE - card.depth), card))
            .filter(|(near, card)| card.size.y * near >= LEAST)
            .collect();
        cards_here.sort_by(|a, b| area(b.0, b.1.size).total_cmp(&area(a.0, a.1.size)));
        thin(&mut cards_here, CARDS, |(_, card)| (card.min.x + card.size.x * 0.5, card.depth.to_bits()));
        let mut props_here: Vec<&PropSpec> = plot
            .spec
            .props
            .iter()
            // A gate's ring and its light are drawn by the gate.
            .filter(|prop| prop.size.y >= LEAST && seen(prop.pos.x) && !prop.kind.contains("gate_"))
            .collect();
        props_here.sort_by(|a, b| area(1.0, b.size).total_cmp(&area(1.0, a.size)));
        thin(&mut props_here, PROPS, |prop| (prop.pos.x, 0));
        // Where the room's ground is out of its own picture, the lowest thing
        // stands on the planet.
        let feet = cards_here.iter().map(|(_, card)| card.min.y + card.size.y);
        let feet = feet.chain(props_here.iter().map(|prop| prop.pos.y + prop.size.y * 0.5));
        let floor = plot.floor().min(feet.fold(f32::NEG_INFINITY, f32::max));
        for (near, card) in cards_here {
            let mut small = card.clone();
            small.id = format!("{}_{}", plot.spec.id, card.id);
            small.min = place(floor, card.min.x + card.size.x * 0.5, card.min.y + card.size.y, card.size, near);
            small.size = card.size * near / scale;
            small.skirt = card.skirt * near / scale;
            cards.push((card.depth, small));
        }
        for prop in props_here {
            let mut small = prop.clone();
            small.id = format!("{}_{}", plot.spec.id, prop.id);
            small.size = prop.size / scale;
            small.pos = place(floor, prop.pos.x, prop.pos.y + prop.size.y * 0.5, prop.size, 1.0) + small.size * 0.5;
            small.scenery_depth = None;
            spec.props.push(small);
        }
    }
    // All the cards stand on the rim, in the order of their true depths.
    cards.sort_by(|a, b| b.0.total_cmp(&a.0));
    let already = spec.scenery.len();
    spec.scenery.extend(cards.into_iter().enumerate().map(|(nth, (_, mut card))| {
        card.depth = -1.0 - (already + nth) as f32;
        card
    }));
}

fn view_zone(id: &str, aabb: ae::Aabb, priority: i32, view: &SkyView, room: ae::Vec2) -> CameraZoneSpec {
    CameraZoneSpec {
        composition: CameraComposition {
            zoom_hz: Some(20.0),
            // The planet is below a sky's floor: the view goes past the room.
            transition_bounds: Some(ae::Aabb::new(room * 0.5, room + ae::Vec2::splat(20_000.0))),
            ..Default::default()
        },
        id: id.to_string(),
        name: id.to_string(),
        aabb,
        priority,
        zoom: Some(view.zoom),
        target_offset: ae::Vec2::new(0.0, view.lean),
        easing_hz: Some(45.0),
        cinematic_lock: false,
        clamp_mode: CameraClampMode::None,
        scroll_policy: Default::default(),
    }
}

/// A view of the country low down, a view of the planet above it and a wider
/// one at the top. They mix with the height, so the view pulls back all the
/// way up and never steps.
fn sky_views(size: ae::Vec2) -> Vec<CameraZoneSpec> {
    let past = size.x;
    // From `top` (in height above the ground) down, over all of the room's
    // width and past its ends.
    let zone = |id: &str, top: f32, priority: i32, view: &SkyView| {
        let min = ae::Vec2::new(-past, GROUND_Y - top);
        view_zone(id, ae::aabb_from_min_size(min, ae::Vec2::new(size.x + past * 2.0, top + past)), priority, view, size)
    };
    let blend = |zone: &mut CameraZoneSpec, [low, high]: [f32; 2]| {
        zone.composition.selection = CameraRegionSelection::BlendY;
        zone.composition.blend_width = high - low;
    };
    let far = zone("sky_far", past, 0, &FAR_SPACE);
    let mut near = zone("sky_near", height::NEAR_VIEW[1], 1, &NEAR_SPACE);
    blend(&mut near, height::NEAR_VIEW);
    let mut country = zone("sky_country", height::COUNTRY_VIEW[1], 2, &COUNTRY);
    blend(&mut country, height::COUNTRY_VIEW);
    vec![far, near, country]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In space the two ways round meet at the far side: a closed circle.
    #[test]
    fn the_ring_closes_in_space() {
        let bend = Bend::at(&PLANETS[0], 5000.0, height::BEND[1]);
        let [east, west] = [0.5, -0.5].map(|turn| bend.place(5000.0 + PLANETS[0].ring * turn, 0.0));
        assert!((east[0] - west[0]).abs() < 1.0 && (east[1] - west[1]).abs() < 1.0, "{east:?} {west:?}");
        assert!((east[1] + 2.0 * PLANETS[0].radius()).abs() < 1.0, "the far side is not a diameter away: {east:?}");
    }

    /// The picture has no jump on the way up: a step of one px of height
    /// moves no place in the view by more than a few px. This covers the
    /// change of formula near the flat ground.
    #[test]
    fn no_place_jumps_as_the_body_climbs() {
        let mut last: Option<Vec<[f32; 2]>> = None;
        for height in 780..2900 {
            let bend = Bend::at(&PLANETS[0], 5000.0, height as f32);
            let places: Vec<_> =
                (-8..=8).flat_map(|n| [0.0, 700.0].map(|up| bend.place(5000.0 + n as f32 * 500.0, up))).collect();
            if let Some(last) = last.replace(places.clone()) {
                for (a, b) in last.iter().zip(&places) {
                    let moved = (a[0] - b[0]).hypot(a[1] - b[1]);
                    assert!(moved < 8.0, "a place moves {moved} px at height {height}: {a:?} to {b:?}");
                }
            }
        }
    }

    /// The top of a sky and the edge of its planet are the same places.
    #[test]
    fn a_place_in_the_sky_is_one_place_in_space() {
        for planet in &PLANETS {
            for (turn, up) in [(-0.49, 2000.0), (-0.2, 3100.0), (0.0, 3190.0), (0.31, 2750.0)] {
                let at = ae::Vec2::new(planet.home_x() + planet.ring * turn, GROUND_Y - up);
                let back = planet.to_sky(planet.to_space(at));
                assert!((back - at).length() < 0.1, "{at:?} comes back as {back:?}");
                // A body that falls in the sky falls to the planet's middle.
                let out = planet.to_space(at);
                let to_space = Skies.carried_motion(planet.sky, planet.space, out).unwrap();
                let falls = to_space * ae::Vec2::Y;
                assert!((falls - (planet.at() - out).normalize()).length() < 1.0e-3, "{falls:?}");
                // A course does not bend at the boundary: the map is what a
                // small step in the sky is in space, and its inverse leads back.
                for course in [ae::Vec2::X, ae::Vec2::new(0.7, -0.7)] {
                    let stepped = planet.to_space(at + course * 4.0) - planet.to_space(at - course * 4.0);
                    let carried = to_space * course * 8.0;
                    assert!((carried - stepped).length() < 0.03 * stepped.length(), "{carried:?} for {stepped:?}");
                    let home = Skies.carried_motion(planet.space, planet.sky, at).unwrap() * (to_space * course);
                    assert!((home - course).length() < 1.0e-3, "{course:?} comes back as {home:?}");
                }
            }
        }
    }

    /// Only a gate goes from one dimension to another: every way up, over and
    /// down from a planet leads to a place of its own space.
    #[test]
    fn no_way_through_the_sky_leaves_a_dimension() {
        let set = country(&[
            ("frontier_road", [0, 0], [4096.0, 1536.0], false),
            ("eureka_quad", [0, 0], [4096.0, 1536.0], false),
            ("alien_moon_flats", [0, 0], [4096.0, 1536.0], false),
            ("comet_lawn", [0, 0], [4096.0, 1536.0], false),
        ]);
        for planet in &PLANETS {
            let mut reached = std::collections::BTreeSet::from([planet.sky.to_string()]);
            let mut next = vec![planet.sky.to_string()];
            while let Some(address) = next.pop() {
                // The ground's own ways are not through the sky.
                let Ok(room) = set.resolve(&address) else { continue };
                if !address.starts_with(DOMAIN) {
                    continue;
                }
                for exit in room.exits() {
                    if reached.insert(exit.to_room.clone()) {
                        next.push(exit.to_room.clone());
                    }
                }
            }
            let skies: Vec<_> = PLANETS.iter().filter(|other| reached.contains(other.sky)).map(|other| other.space).collect();
            assert!(skies.iter().all(|space| *space == planet.space), "{} reaches {reached:?}", planet.title);
            assert_eq!(skies.len(), planets_in(planet.space).count(), "{} does not reach its own space", planet.title);
            for other in PLANETS.iter().filter(|other| other.space != planet.space) {
                assert!(!reached.iter().any(|room| (other.is_land)(room)), "{} reaches {}", planet.title, other.title);
            }
        }
    }

    /// A body that comes out of a sky is outside the way back into it, and one
    /// that goes in is under the way out: no crossing starts another.
    #[test]
    fn a_crossing_does_not_start_another() {
        let set = country(&[("frontier_road", [0, 0], [4096.0, 1536.0], false)]);
        let (space, sky) = (set.resolve(SPACE).unwrap(), set.resolve(WESTERN).unwrap());
        let planet = &PLANETS[0];
        let body = |at: ae::Vec2| ae::Aabb::new(at, ae::Vec2::new(14.0, 24.0));
        for nth in 0..500 {
            let x = planet.home_x() + planet.ring * (nth as f32 / 500.0 - 0.5);
            let out = body(planet.to_space(ae::Vec2::new(x, OPENING + 24.0)));
            assert!(!space.spec().loading_zones.iter().any(|zone| zone.aabb.strict_intersects(out)), "{out:?}");
            // Straight down on the planet, the body does not get past the way in.
            let mut up = TOP;
            let entered = loop {
                let at = planet.to_space(ae::Vec2::new(x, GROUND_Y - up));
                if space.spec().loading_zones.iter().any(|zone| zone.aabb.strict_intersects(body(at))) {
                    break planet.to_sky(at);
                }
                up -= 20.0;
                assert!(up > TOP - RIM_DEPTH, "a gap in the rim at {x}");
            };
            let top = sky.spec().loading_zones.iter().find(|zone| zone.id == OUT_ZONE).unwrap();
            assert!(!top.aabb.strict_intersects(body(entered)), "{entered:?}");
        }
    }

    fn country(rooms: &[(&str, [i32; 2], [f32; 2], bool)]) -> RoomSet {
        let rooms: Vec<RoomSpec> = rooms
            .iter()
            .map(|(id, origin, size, roofed)| {
                let size = ae::Vec2::from(*size);
                let mut blocks = vec![ae::Block::solid("floor", ae::Vec2::new(0.0, size.y - 64.0), ae::Vec2::new(size.x, 64.0))];
                if *roofed {
                    blocks.push(ae::Block::solid("roof", ae::Vec2::ZERO, ae::Vec2::new(size.x * 0.5, 40.0)));
                }
                let mut spec = RoomSpec::new(*id, ae::World::new(*id, size, size * 0.5, blocks));
                spec.metadata.map_origin = Some(*origin);
                spec
            })
            .collect();
        let start = rooms[0].id.clone();
        let sources = ambition_platformer2d::world::rooms::RoomSources::new(vec![std::sync::Arc::new(Skies)]);
        RoomSet::try_from_parts_with_sources(start, rooms, Vec::new(), sources).expect("the country builds")
    }

    /// Each open room has a way up; the way down from there is to the highest
    /// room at that place; a room right under another, or under its own roof,
    /// has none.
    #[test]
    fn the_sky_opens_over_each_place_and_lands_on_the_highest() {
        let set = country(&[
            ("frontier_road", [0, 0], [4096.0, 1536.0], false),
            ("frontier_town", [1024, -2000], [1024.0, 768.0], true),
            ("frontier_shelf", [3072, -800], [1024.0, 800.0], false),
            ("elsewhere", [0, -9000], [4096.0, 768.0], false),
        ]);
        let sky = set.resolve(WESTERN).expect("the sky resolves");
        let up = |room: &str| -> Vec<[f32; 2]> {
            let room = set.definition_by_id(room).unwrap();
            room.spec().loading_zones.iter().map(|zone| [zone.aabb.left(), zone.aabb.right()]).collect()
        };
        assert_eq!(up("frontier_road"), [[0.0, 1024.0], [1024.0, 1536.0], [1536.0, 2048.0], [2048.0, 3072.0]]);
        assert_eq!(up("frontier_town"), [[512.0, 1024.0]]);
        assert_eq!(up("frontier_shelf"), [[0.0, 1024.0]]);
        assert!(up("elsewhere").is_empty());
        let lands = |x: f32| {
            let at = PLANETS[0].home_x() + x * PLANETS[0].ring / 4096.0;
            let zone = sky.spec().loading_zones.iter().find(|zone| zone.id != OUT_ZONE && zone.aabb.left() <= at && at < zone.aabb.right());
            sky.exit_through(&zone.expect("the sky has a way down here").id).unwrap().to_room.clone()
        };
        assert_eq!([500.0, 1200.0, 1700.0, 2500.0, 3500.0].map(lands), [
            "frontier_road", "frontier_road", "frontier_town", "frontier_road", "frontier_shelf"
        ]);
        // Every way leads to a zone that is there, and back.
        for room in ["frontier_road", "frontier_town", "frontier_shelf"] {
            let room = set.definition_by_id(room).unwrap();
            for exit in room.exits() {
                assert!(sky.exit_through(&exit.to_zone).is_some(), "{exit:?}");
            }
        }
        let space = set.resolve(SPACE).expect("space resolves");
        for exit in sky.exits().iter().chain(space.exits()) {
            assert!(set.has_zone(&exit.to_room, &exit.to_zone), "{exit:?}");
        }
    }
}
