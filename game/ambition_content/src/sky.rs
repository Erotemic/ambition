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

use ambition_platformer2d::world::rooms::{
    CameraClampMode, CameraComposition, CameraRegionSelection, CameraZoneSpec, LoadingZone, LoadingZoneActivation,
    LoadingZonePresentation, PropSpec, ResolvedRoom, RoomExit, RoomOpening, RoomSet, RoomSource, RoomSpec,
    SceneryCardSpec,
};
use ambition_platformer2d_core::{self as ae, AabbExt as _};

/// The address prefix of the skies.
pub const DOMAIN: &str = "sky/";
/// The sky over the Western.
pub const WESTERN: &str = "sky/western";
/// What the id of each room of the Western starts with.
const WESTERN_ROOMS: &str = "frontier_";
/// The room whose music and look the sky takes.
const WESTERN_ROAD: &str = "frontier_belt_sage_basin";

/// How far it is round the planet, in the sky's own units.
pub const RING: f32 = 8192.0;
/// The radius of the planet when the picture is a full circle.
pub const RADIUS: f32 = RING / std::f32::consts::TAU;
/// The sky holds this many turns of the ring, side by side. The body comes in
/// on the middle one.
const TURNS: usize = 5;
/// The left edge of the turn that the openings lead to.
pub const HOME_X: f32 = RING * (TURNS / 2) as f32;
/// The heights of the sky's bottom and top above the ground.
pub const BOTTOM: f32 = 900.0;
pub const TOP: f32 = 5000.0;
/// The ground, which is below the room: nothing stands on it here.
pub const GROUND_Y: f32 = TOP;

/// The heights the climb is made of, above the ground.
pub mod height {
    /// The ground begins to bend, and is a full circle.
    pub const BEND: [f32; 2] = [800.0, 2600.0];
    /// The view of the country lets go for the one of the planet.
    pub const COUNTRY_VIEW: [f32; 2] = [1000.0, 2600.0];
    /// The view of the planet lets go for the one of far space.
    pub const NEAR_VIEW: [f32; 2] = [2600.0, 4500.0];
    /// The day thins to dark.
    pub const DARK: [f32; 2] = [1000.0, 2300.0];
    /// The stars come out.
    pub const STARS: [f32; 2] = [1300.0, 2600.0];
}

/// How much of the world a view shows, on the view's own scale, and how far
/// it looks from the body toward the planet.
struct SkyView {
    zoom: f32,
    lean: f32,
}
const COUNTRY: SkyView = SkyView { zoom: 4.0, lean: 500.0 };
const NEAR_SPACE: SkyView = SkyView { zoom: 11.0, lean: 1500.0 };
const FAR_SPACE: SkyView = SkyView { zoom: 24.0, lean: 3400.0 };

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
    pub fn at(anchor: f32, height: f32) -> Self {
        Self { anchor, curvature: smoothstep(height::BEND, height) / RADIUS }
    }

    /// Where the place `height` above the ground at room x `x` is drawn, in
    /// px right of and above the ground under the body.
    pub fn place(&self, x: f32, height: f32) -> [f32; 2] {
        let across = x - self.anchor;
        let angle = self.tilt(x);
        // The flat ground is the limit; near it the radius is past the
        // precision of an f32, so the short series is used.
        if self.curvature * RADIUS < 1.0e-3 {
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

/// The turn of the ring that brings a thing at `x` nearest to `anchor`, in px
/// to add to `x`.
pub fn nearest_turn(x: f32, anchor: f32) -> f32 {
    ((anchor - x) / RING).round() * RING
}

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
    plots: Vec<Plot<'a>>,
    west: i32,
    width: i32,
}

impl<'a> Ring<'a> {
    /// The outdoor rooms of the authored world that go round the planet, or
    /// `None` when the world has none (another game's, or a fixture's).
    fn of(rooms: impl Iterator<Item = &'a RoomSpec>) -> Option<Self> {
        let plots: Vec<Plot> = rooms
            .filter(|spec| spec.id.starts_with(WESTERN_ROOMS))
            .filter(|spec| !spec.metadata.biome.as_deref().unwrap_or("").ends_with("_interior"))
            .filter_map(|spec| spec.metadata.map_origin.map(|[left, top]| Plot { spec, left, top }))
            .collect();
        let west = plots.iter().map(|plot| plot.left).min()?;
        let width = plots.iter().map(Plot::right).max()? - west;
        Some(Self { plots, west, width })
    }

    /// How much smaller the sky is than the country.
    fn scale(&self) -> f32 {
        self.width as f32 / RING
    }

    /// Where map x `x` is on the home turn of the sky.
    fn across(&self, x: f32) -> f32 {
        HOME_X + (x - self.west as f32) / self.scale()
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
                        .any(|over| over.spans(span) && over.top < plot.top && (plot.top - over.bottom()).abs() <= STACKED)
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

/// The digest of this file, which is all that [`Skies`] resolves with.
pub const IMPLEMENTATION: u64 =
    ambition_platformer2d::world::rooms::implementation_digest(&[include_bytes!("sky.rs")]);

impl RoomSource for Skies {
    fn domain(&self) -> &str {
        DOMAIN
    }

    fn identity(&self) -> String {
        format!("skies v1; implementation {IMPLEMENTATION:016x}")
    }

    fn openings(&self, authored: &[RoomSpec]) -> Vec<RoomOpening> {
        let Some(ring) = Ring::of(authored.iter()) else { return Vec::new() };
        let mut openings = Vec::new();
        for (nth, piece) in ring.pieces().iter().enumerate() {
            for (plot, aabb) in &piece.rooms {
                openings.push(RoomOpening {
                    room: plot.spec.id.clone(),
                    zone: boundary(format!("{UP_ZONE}{nth}"), "The sky", *aabb),
                    to_room: WESTERN.to_string(),
                    to_zone: format!("{DOWN_ZONE}{}_{nth}", TURNS / 2),
                });
            }
        }
        openings
    }

    fn resolve(&self, address: &str, world: &RoomSet) -> Result<ResolvedRoom, String> {
        if address != WESTERN {
            return Err(format!("no planet has the sky `{address}`"));
        }
        let ring = Ring::of(world.rooms().iter()).ok_or("the Western is not in this world")?;
        Ok(sky_over(&ring))
    }
}

fn sky_over(ring: &Ring) -> ResolvedRoom {
    let size = ae::Vec2::new(RING * TURNS as f32, TOP - BOTTOM);
    // Closed at the top and at the far ends, all the way past the room.
    let wall = |name: &str, min: ae::Vec2, size: ae::Vec2| ae::Block::solid(name, min, size).with_art_color([0.0; 4]);
    let blocks = vec![
        wall("top", ae::Vec2::new(0.0, -200.0), ae::Vec2::new(size.x, 200.0)),
        wall("west", ae::Vec2::new(-200.0, -200.0), ae::Vec2::new(200.0, size.y + 400.0)),
        wall("east", ae::Vec2::new(size.x, -200.0), ae::Vec2::new(200.0, size.y + 400.0)),
    ];
    let spawn = ae::Vec2::new(HOME_X + RING * 0.5, size.y - 400.0);
    let mut spec = RoomSpec::new(WESTERN, ae::World::new(WESTERN, size, spawn, blocks));
    let mut exits = Vec::new();
    for (nth, piece) in ring.pieces().iter().enumerate() {
        let [from, to] = piece.span.map(|x| ring.across(x as f32) - HOME_X);
        let (land, _) = piece.rooms[0];
        for turn in 0..TURNS {
            let id = format!("{DOWN_ZONE}{turn}_{nth}");
            let min = ae::Vec2::new(RING * turn as f32 + from, size.y - OPENING);
            // A piece narrower than it is high would read as a side exit.
            let opening = ae::aabb_from_min_size(min, ae::Vec2::new(to - from, OPENING.min((to - from) * 0.9)));
            let down = size.y - opening.height();
            let opening = ae::aabb_from_min_size(ae::Vec2::new(min.x, down), opening.half_size() * 2.0);
            spec.loading_zones.push(boundary(id.clone(), "The Western", opening));
            exits.push(RoomExit { zone: id, to_room: land.spec.id.clone(), to_zone: format!("{UP_ZONE}{nth}") });
        }
    }
    if let Some(road) = ring.plots.iter().find(|plot| plot.spec.id == WESTERN_ROAD) {
        spec.metadata = road.spec.metadata.clone();
    }
    spec.metadata.map_origin = None;
    spec.metadata.dangerous = false;
    spec.metadata.title = Some("Over the Western".to_string());
    picture(ring, &mut spec);
    spec.camera_zones = camera_zones(size);
    ResolvedRoom { spec, exits }
}

/// The largest things that stand in each room under the open sky, on the
/// ground of the ring at the sky's scale: what the country looks like from
/// above it.
fn picture(ring: &Ring, spec: &mut RoomSpec) {
    /// How far the eye is from the road when the view is on it: what makes a
    /// far card small.
    const EYE: f32 = 700.0;
    /// A smaller thing is not seen from the sky, px in the country.
    const LEAST: f32 = 90.0;
    const CARDS: usize = 18;
    const PROPS: usize = 12;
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
            let size = size * near / scale;
            ae::Vec2::new(ring.across(plot.left as f32 + centre) - size.x * 0.5, GROUND_Y - (floor - foot) * near / scale - size.y)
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
        cards_here.truncate(CARDS);
        let mut props_here: Vec<&PropSpec> = plot
            .spec
            .props
            .iter()
            // A gate's ring and its light are drawn by the gate.
            .filter(|prop| prop.size.y >= LEAST && seen(prop.pos.x) && !prop.kind.contains("gate_"))
            .collect();
        props_here.sort_by(|a, b| area(1.0, b.size).total_cmp(&area(1.0, a.size)));
        props_here.truncate(PROPS);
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
    spec.scenery.extend(cards.into_iter().enumerate().map(|(nth, (_, mut card))| {
        card.depth = -1.0 - nth as f32;
        card
    }));
}

/// A view of the country low down, a view of the planet above it and a wider
/// one far out. They mix with the height, so the view pulls back all the way
/// up and never steps.
fn camera_zones(size: ae::Vec2) -> Vec<CameraZoneSpec> {
    let past = size.x;
    // From `top` (in height above the ground) down, over all of the room's
    // width and past its ends.
    let zone = |id: &str, top: f32, priority: i32, view: &SkyView| CameraZoneSpec {
        composition: CameraComposition {
            zoom_hz: Some(10.0),
            // The ground is below the room: the view goes past its floor.
            transition_bounds: Some(ae::aabb_from_min_size(ae::Vec2::splat(-past), ae::Vec2::splat(past * 3.0))),
            ..Default::default()
        },
        id: id.to_string(),
        name: id.to_string(),
        aabb: ae::aabb_from_min_size(ae::Vec2::new(-past, GROUND_Y - top), ae::Vec2::new(size.x + past * 2.0, top + past)),
        priority,
        zoom: Some(view.zoom),
        target_offset: ae::Vec2::new(0.0, view.lean),
        easing_hz: Some(12.0),
        cinematic_lock: false,
        clamp_mode: CameraClampMode::None,
        scroll_policy: Default::default(),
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
        let bend = Bend::at(5000.0, height::BEND[1]);
        let [east, west] = [0.5, -0.5].map(|turn| bend.place(5000.0 + RING * turn, 0.0));
        assert!((east[0] - west[0]).abs() < 1.0 && (east[1] - west[1]).abs() < 1.0, "{east:?} {west:?}");
        assert!((east[1] + 2.0 * RADIUS).abs() < 1.0, "the far side is not a diameter away: {east:?}");
    }

    /// The picture has no jump on the way up: a step of one px of height
    /// moves no place in the view by more than a few px. This covers the
    /// change of formula near the flat ground.
    #[test]
    fn no_place_jumps_as_the_body_climbs() {
        let mut last: Option<Vec<[f32; 2]>> = None;
        for height in 780..2900 {
            let bend = Bend::at(5000.0, height as f32);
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
            let at = HOME_X + x * RING / 4096.0;
            let zone = sky.spec().loading_zones.iter().find(|zone| zone.aabb.left() <= at && at < zone.aabb.right());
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
        for exit in sky.exits() {
            assert!(set.has_zone(&exit.to_room, &exit.to_zone), "{exit:?}");
        }
    }
}
