//! The standing surfaces of a room: where one body can stand.
//!
//! A standing surface is a stretch of the top of the room's support blocks,
//! or a flat of a still surface chain (painted terrain's floors, a flat on an
//! authored line), with room above it for the body. Pieces that touch at one
//! height are one surface. A wall, a low ceiling, painted earth or a hazard
//! takes its stretch out.
//!
//! A chain's flat is ground when it has no earth over it (a ceiling's
//! underside is no floor) and either earth under it (painted earth or a
//! solid outline just below its middle) or a body's width of it clear of
//! the other still flats for half a body's height (`chain_walks`). The
//! presentation fill of a chain is not read: a bare authored floor is ground,
//! and a stack of lines no body stands between is not (the Hanoi room's 64
//! disk tops, which as surfaces took its dog graph from 43 ms to 8 s). The
//! parts of a chain between its flats
//! are its slope pieces (`chain_walks`), which a slope leg walks from one
//! surface to the next.
//!
//! Positions are in the body's motion frame: `along` is the side axis and
//! `below` is the direction the body falls ([`NavFrame`]). The top of a
//! surface is the face against the fall.

use ambition_platformer2d_core as ae;
use ae::collision_semantics::{is_full_collision_surface, is_support_surface};
use ae::frame::EnvironmentalProfile;
use ae::navigation::{mix, NavLeg, NavLegKind, NavNext, ARRIVE_TOLERANCE, LAND_TOLERANCE, NAV_WAYPOINTS};
use ae::{BlockKind, GeoId, SurfaceKind, Vec2, World};

/// A cardinal motion frame, as two axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavFrame {
    pub side: Vec2,
    pub down: Vec2,
}

impl NavFrame {
    pub(super) fn body_half(self, size: Vec2) -> Option<Vec2> {
        if !is_cardinal(self.side) || !is_cardinal(self.down) {
            return None;
        }
        Some(Vec2::new((size * self.side).length(), (size * self.down).length()) * 0.5)
    }

    pub fn along(&self, point: Vec2) -> f32 {
        point.dot(self.side)
    }

    pub fn below(&self, point: Vec2) -> f32 {
        point.dot(self.down)
    }

    /// The world point at `along` on the side axis and `below` on the fall axis.
    pub fn point(&self, along: f32, below: f32) -> Vec2 {
        self.side * along + self.down * below
    }

    /// A box as (along min, along max, below min, below max).
    pub(super) fn span(&self, aabb: &ae::Aabb) -> (f32, f32, f32, f32) {
        let (a, b) = (self.along(aabb.min), self.along(aabb.max));
        let (c, d) = (self.below(aabb.min), self.below(aabb.max));
        (a.min(b), a.max(b), c.min(d), c.max(d))
    }
}

fn is_cardinal(axis: Vec2) -> bool {
    (axis.x.abs() < 1e-4 && (axis.y.abs() - 1.0).abs() < 1e-4)
        || (axis.y.abs() < 1e-4 && (axis.x.abs() - 1.0).abs() < 1e-4)
}

/// One stretch a body can stand on.
#[derive(Clone, Debug, PartialEq)]
pub struct StandSurface {
    /// The first block of the surface: its durable identity.
    pub id: GeoId,
    /// Where the body's feet centre can be, along the side axis.
    pub left: f32,
    pub right: f32,
    /// The top of the surface, on the fall axis.
    pub top: f32,
    /// Try vertical passage on a mixed deck. The movement probe checks the actual contact.
    pub one_way: bool,
    /// Root positions with at least one foot on the support, before clearance cuts.
    pub(super) foot_band: Option<[f32; 2]>,
}

impl StandSurface {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn clamp(&self, along: f32) -> f32 {
        along.clamp(self.left, self.right)
    }

    /// Whether any of the surface is in `span`; each one is in no span at all.
    pub(super) fn touches(&self, span: Option<(f32, f32)>) -> bool {
        span.is_none_or(|(from, to)| self.right >= from && self.left <= to)
    }

    pub fn arrival_span(&self, half_width: f32) -> [f32; 2] {
        let [left, right] = [self.left - half_width, self.right + half_width];
        self.foot_band.map_or([left, right], |[lo, hi]| [left.max(lo), right.min(hi)])
    }
}

/// The room's standing geometry for one physical footprint and set of axes.
#[derive(Clone, Debug)]
pub struct GroundMap {
    pub frame: NavFrame,
    pub half: Vec2,
    pub surfaces: Vec<StandSurface>,
    pub(super) slope_pieces: Vec<(Vec2, Vec2)>,
    pub(super) slope_sources: Vec<SlopeSource>,
}

impl GroundMap {
    pub fn build(world: &World, frame: NavFrame, physical_size: Vec2, profile: EnvironmentalProfile) -> Option<Self> {
        let half = frame.body_half(physical_size)?;
        let walks = chain_walks(world, frame, half * 2.0);
        let surfaces = standing_with_flats(world, frame, half * 2.0, walks.flats, profile);
        let surfaces = split_at_touchdowns(surfaces, &walks.pieces, frame, half.x);
        Some(Self { frame, half, surfaces, slope_pieces: walks.pieces, slope_sources: walks.sources })
    }

    /// A grounded start on one continuous support. The feet may stand
    /// anywhere `surface_at` puts them on it, including past the clearance
    /// span where a foot still holds the support (a body resting at a ledge
    /// or wall); the walk lands back inside the span.
    pub fn walk(&self, feet: Vec2, goal: Vec2) -> Option<NavNext> {
        let from = self.surface_at(feet)?;
        let span = &self.surfaces[from];
        if (self.frame.below(feet) - span.top).abs() > 1.0 || self.surface_at(goal)? != from {
            return None;
        }
        Some(self.walk_on(from, feet, goal))
    }

    pub(super) fn walk_on(&self, surface: usize, feet: Vec2, goal: Vec2) -> NavNext {
        let land = self.point_on(surface, self.frame.along(goal));
        if (self.frame.along(land) - self.frame.along(feet)).abs() <= ARRIVE_TOLERANCE {
            return NavNext::Arrived;
        }
        let span = &self.surfaces[surface];
        let land_span = span.arrival_span(self.half.x);
        NavNext::Leg(NavLeg { kind: NavLegKind::Walk, start: land, takeoff: land, land, land_span, admitted_s: None })
    }

    /// Preserve the native destination choice when only one support exists.
    pub fn only_support_waypoints(&self, feet: Vec2, seed: u64) -> Option<([Vec2; NAV_WAYPOINTS], u8)> {
        if self.surfaces.len() != 1 {
            return None;
        }
        self.local_waypoints(feet, seed)
    }

    pub fn local_waypoints(&self, feet: Vec2, seed: u64) -> Option<([Vec2; NAV_WAYPOINTS], u8)> {
        self.local_trip(feet, seed, None)
    }

    pub fn local_trip(&self, feet: Vec2, seed: u64, minimum: Option<f32>) -> Option<([Vec2; NAV_WAYPOINTS], u8)> {
        let surface = self.surface_at(feet)?;
        self.walk(feet, feet)?;
        let mut destination = self.waypoint(surface, seed);
        if let Some(minimum) = minimum.filter(|minimum| destination.distance(feet) <= *minimum) {
            let span = &self.surfaces[surface];
            let along = self.frame.along(feet);
            let end = if along - span.left > span.right - along { span.left } else { span.right };
            let distance = end - along;
            if distance.abs() <= minimum {
                return None;
            }
            let offset = (minimum + distance.abs()) * 0.5 * distance.signum();
            destination = self.point_on(surface, along + offset);
        }
        let mut points = [Vec2::ZERO; NAV_WAYPOINTS];
        points[0] = destination;
        Some((points, 1))
    }

    pub(super) fn waypoint(&self, surface: usize, seed: u64) -> Vec2 {
        let stretch = &self.surfaces[surface];
        let fraction = (mix(seed.rotate_left(17) ^ surface as u64) % 1000) as f32 / 999.0;
        self.frame.point(stretch.left + stretch.width() * fraction, stretch.top)
    }

    /// The surface the feet point `feet` stands on.
    pub fn surface_at(&self, feet: Vec2) -> Option<usize> {
        let (along, below) = (self.frame.along(feet), self.frame.below(feet));
        self.surfaces
            .iter()
            .enumerate()
            .filter(|(_, surface)| {
                let [left, right] = surface.arrival_span(self.half.x);
                (surface.top - below).abs() <= LAND_TOLERANCE && left <= along && along <= right
            })
            .min_by(|(_, a), (_, b)| (a.clamp(along) - along).abs().total_cmp(&(b.clamp(along) - along).abs()))
            .map(|(index, _)| index)
    }

    /// The feet point at `along` on `surface`, kept on the surface.
    pub fn point_on(&self, surface: usize, along: f32) -> Vec2 {
        let surface = &self.surfaces[surface];
        self.frame.point(surface.clamp(along), surface.top)
    }

    /// The nearest standing point at or below the destination.
    pub fn standing_destination(&self, destination: Vec2) -> Option<Vec2> {
        (0..self.surfaces.len())
            .map(|index| self.point_on(index, self.frame.along(destination)))
            .filter(|feet| self.frame.below(*feet) >= self.frame.below(destination) - 1.0)
            .min_by(|a, b| (*a - destination).length_squared().total_cmp(&(*b - destination).length_squared()))
    }

    /// The nearest surface under `point` (a body's centre, or its feet),
    /// no more than `depth` below it.
    pub fn surface_under(&self, point: Vec2, depth: f32) -> Option<usize> {
        let (along, below) = (self.frame.along(point), self.frame.below(point));
        (0..self.surfaces.len())
            .filter(|index| {
                let surface = &self.surfaces[*index];
                along >= surface.left - self.half.x
                    && along <= surface.right + self.half.x
                    && surface.top >= below - LAND_TOLERANCE
                    && surface.top <= below + depth
            })
            .min_by(|a, b| self.surfaces[*a].top.total_cmp(&self.surfaces[*b].top).then(a.cmp(b)))
    }

    /// For feet that stand above a surface on a support the map does not
    /// hold (another body: a fighter that lands on a beaten one): the
    /// surface under the feet, and a point on it toward `toward`, at most a
    /// body width past the feet, as a slope leg lands; it routes from there
    /// (or, still on a wider support, is advised another step). `None` when
    /// the feet
    /// stand on a surface, or nothing is under them within `depth`.
    pub fn step_off(&self, feet: Vec2, toward: Vec2, depth: f32) -> Option<(usize, Vec2)> {
        let under = self.surface_under(feet, depth)?;
        let span = &self.surfaces[under];
        if span.top - self.frame.below(feet) <= LAND_TOLERANCE {
            return None;
        }
        let along = self.frame.along(feet);
        let offset = self.frame.along(toward) - along;
        let direction = if offset != 0.0 {
            offset.signum()
        } else if along - span.left > span.right - along {
            -1.0
        } else {
            1.0
        };
        Some((under, self.point_on(under, along + direction * (self.half.x * 2.0 + ARRIVE_TOLERANCE))))
    }

    /// The start support, the target support, and the point beside the target.
    pub fn approach(&self, feet: Vec2, target: Vec2, beside: f32, depth: f32) -> Option<(usize, usize, Vec2)> {
        let from = self.surface_at(feet)?;
        let to = self.surface_under(target, depth)?;
        let along = self.frame.along(target);
        let side = if self.frame.along(feet) < along { -1.0 } else { 1.0 };
        Some((from, to, self.point_on(to, along + side * beside)))
    }

    /// For feet that stand on a slope piece and on no surface: the surface
    /// at the piece's end toward `toward`, and the point just onto it, as a
    /// slope leg lands (a body knocked onto the cart's ramp walks down it to
    /// the floor past its foot, or up it onto the cart). `None` when the feet
    /// are on no piece, or that end joins no surface.
    ///
    /// Read the source segment selected by the native support query.
    pub fn slope_exit(&self, support: ae::walkable_lines::LineSupport, feet: Vec2, toward: Vec2) -> Option<(usize, Vec2)> {
        let along = self.frame.along(feet);
        let source = self.slope_sources.iter().position(|source| source.contains(support))?;
        let piece = self.slope_pieces[source];
        let direction = (self.frame.along(toward) - along).signum();
        let exit = |direction: f32| {
            let end = if (self.frame.along(piece.1) - self.frame.along(piece.0)) * direction >= 0.0 { piece.1 } else { piece.0 };
            let end_along = self.frame.along(end);
            let ahead = |span: &StandSurface| if direction > 0.0 { span.right > end_along } else { span.left < end_along };
            let surface = self.near_slope_end(end).find(|index| ahead(&self.surfaces[*index]))?;
            let span = &self.surfaces[surface];
            let onto = (self.half.x + 4.0).min(span.width() * 0.5);
            Some((surface, self.point_on(surface, end_along + direction * onto)))
        };
        if direction != 0.0 { exit(direction) } else {
            [-1.0, 1.0].into_iter().filter_map(exit)
                .min_by(|(_, a), (_, b)| a.distance_squared(feet).total_cmp(&b.distance_squared(feet)))
        }
    }

    pub(super) fn near_slope_end(&self, point: Vec2) -> impl Iterator<Item = usize> + '_ {
        let along = self.frame.along(point);
        let top = self.frame.below(point);
        let width = self.half.x + SLOPE_END_REACH;
        let height = SLOPE_END_REACH * 0.5;
        let first = self.surfaces.partition_point(|span| span.top < top - height);
        self.surfaces[first..].iter().enumerate()
            .take_while(move |(_, span)| span.top <= top + height)
            .filter(move |(_, span)| along >= span.left - width && along <= span.right + width)
            .map(move |(index, _)| index + first)
    }
}

/// A still chain's flats and slope pieces, in the motion frame.
pub(crate) struct ChainWalks {
    /// (top, along min, along max, one way, id), as block tops are.
    pub flats: Vec<(f32, f32, f32, bool, GeoId)>,
    /// Each part of a chain between two flats, or between a flat and the
    /// chain's end, as its two end points (world).
    pub pieces: Vec<(Vec2, Vec2)>,
    sources: Vec<SlopeSource>,
}

/// Segment occurrence range in the world used to build the ground map.
#[derive(Clone, Copy, Debug)]
pub(super) struct SlopeSource {
    chain: usize,
    first: usize,
    count: usize,
    segments: usize,
}

impl SlopeSource {
    fn contains(self, support: ae::walkable_lines::LineSupport) -> bool {
        self.chain == support.chain && support.segment < self.segments
            && (support.segment + self.segments - self.first) % self.segments < self.count
    }
}

/// How level a chain segment is to count as flat, on the fall axis.
const FLAT_TOLERANCE: f32 = 0.5;
/// How far over and under a flat the probes for open air and ground look.
const OVER_PROBE: f32 = 2.0;

/// The share of a body's height within which another still line above a bare
/// flat makes the two one stack (`chain_walks`), not a floor and a ledge
/// over it: a hill's flat under a platform is still ground.
const STACK_SHARE: f32 = 0.5;

/// The flats and slope pieces of the room's still chains. A chain that
/// moves or turns is no ground to plan on, as a block that moves is not.
///
/// A flat with solid under it is ground. A flat with none is ground where a
/// body of `body` size (along, tall) can stand on it clear of the other still
/// flats: no flat lies above it within [`STACK_SHARE`] of a body's height,
/// or at least a body's width of it is clear of those. That is a navigation rule over native lines, not the chain's
/// presentation fill. It keeps a filled hill's flats and a bare authored
/// floor, and it leaves out a stack of lines no body stands between: the
/// Hanoi room's 64 disk tops are 8 px apart, and only each peg's top disk
/// is clear.
pub(crate) fn chain_walks(world: &World, frame: NavFrame, body: Vec2) -> ChainWalks {
    let solids: Vec<&Vec<Vec2>> = solid_polygons(world).collect();
    let solid_at = |p: Vec2, q: Vec2, offset: f32| {
        let middle = (p + q) * 0.5;
        let probe = frame.point(frame.along(middle), frame.below(middle) + offset);
        solids.iter().any(|polygon| inside(polygon, probe))
    };
    // Every still level segment, as (lo, hi, below): what can cover a flat.
    let levels: Vec<(f32, f32, f32)> = world
        .chains
        .iter()
        .filter(|chain| chain.points.len() >= 2 && !chain.moves() && chain.carrier.is_none())
        .flat_map(|chain| {
            let points = &chain.points;
            let segments = if chain.closed { points.len() } else { points.len() - 1 };
            (0..segments).map(move |i| (points[i], points[(i + 1) % points.len()]))
        })
        .filter(|(p, q)| (frame.below(*q) - frame.below(*p)).abs() < FLAT_TOLERANCE)
        .map(|(p, q)| {
            let (a, b) = (frame.along(p), frame.along(q));
            (a.min(b), a.max(b), frame.below(p))
        })
        .collect();
    let clear_to_stand = |p: Vec2, q: Vec2| {
        let (a, b) = (frame.along(p), frame.along(q));
        let (lo, hi, at) = (a.min(b), a.max(b), frame.below(p));
        let mut covers: Vec<(f32, f32)> = levels
            .iter()
            .filter(|(_, _, above)| *above < at - FLAT_TOLERANCE && *above >= at - body.y * STACK_SHARE)
            .map(|(l, h, _)| (l.max(lo), h.min(hi)))
            .filter(|(l, h)| h > l)
            .collect();
        covers.sort_by(|x, y| x.0.total_cmp(&y.0));
        let (mut covered, mut reach) = (0.0_f32, lo);
        for (l, h) in covers {
            covered += (h - l.max(reach)).max(0.0);
            reach = reach.max(h);
        }
        // Uncovered, any width a native body stands on; partly covered, a
        // body's width of it clear.
        covered <= FLAT_TOLERANCE || hi - lo - covered >= body.x
    };
    let mut walks = ChainWalks { flats: Vec::new(), pieces: Vec::new(), sources: Vec::new() };
    for (index, chain) in world.chains.iter().enumerate() {
        let points = &chain.points;
        if points.len() < 2 || chain.moves() || chain.carrier.is_some() {
            continue;
        }
        let segments = if chain.closed { points.len() } else { points.len() - 1 };
        let segment = |i: usize| (points[i % points.len()], points[(i + 1) % points.len()]);
        let flat = |i: usize| {
            let (p, q) = segment(i);
            (frame.below(q) - frame.below(p)).abs() < FLAT_TOLERANCE
                && (frame.along(q) - frame.along(p)).abs() >= FLAT_TOLERANCE
                && !solid_at(p, q, -OVER_PROBE)
                && (solid_at(p, q, OVER_PROBE) || clear_to_stand(p, q))
        };
        // A closed chain is walked from a segment that is no flat, so no run
        // is cut in two by where the list starts.
        let first = if chain.closed {
            match (0..segments).find(|i| !flat(*i)) {
                Some(i) => i,
                None => continue,
            }
        } else {
            0
        };
        let mut piece_start = segment(first).0;
        let mut piece_start_n = 0usize;
        let source = |from: usize, to: usize| SlopeSource {
            chain: index, first: (first + from) % segments, count: to - from, segments,
        };
        let mut runs: Vec<(Vec2, Vec2)> = Vec::new();
        let mut run_starts: Vec<usize> = Vec::new();
        let mut opening_piece: Option<(Vec2, Vec2)> = None;
        let mut opening_end = 0usize;
        let mut n = 0;
        while n < segments {
            let i = first + n;
            if !flat(i) {
                n += 1;
                continue;
            }
            let run_start = segment(i).0;
            let mut end = n;
            while end + 1 < segments && flat(first + end + 1) {
                end += 1;
            }
            let run_end = segment(first + end).1;
            if piece_start != run_start {
                let piece = (piece_start, run_start);
                if chain.closed && runs.is_empty() {
                    opening_piece = Some(piece);
                    opening_end = n;
                } else {
                    walks.pieces.push(piece);
                    walks.sources.push(source(piece_start_n, n));
                }
            }
            runs.push((run_start, run_end));
            run_starts.push(n);
            piece_start = run_end;
            piece_start_n = end + 1;
            n = end + 1;
        }
        let end_point = if chain.closed { segment(first).0 } else { points[points.len() - 1] };
        match (chain.closed, opening_piece) {
            // Round the closing join, from the last flat to the first.
            (true, Some((_, to))) => {
                walks.pieces.push((piece_start, to));
                walks.sources.push(source(piece_start_n, segments + opening_end));
            }
            (true, None) if !runs.is_empty() && piece_start != runs[0].0 => {
                walks.pieces.push((piece_start, runs[0].0));
                walks.sources.push(source(piece_start_n, segments + run_starts[0]));
            }
            (false, _) if piece_start != end_point => {
                walks.pieces.push((piece_start, end_point));
                walks.sources.push(source(piece_start_n, segments));
            }
            _ => {}
        }
        for (k, (p, q)) in runs.into_iter().enumerate() {
            let (a, b) = (frame.along(p), frame.along(q));
            walks.flats.push((
                frame.below(p),
                a.min(b),
                a.max(b),
                // A walking body stands on a line as a one-way floor.
                chain.kind == SurfaceKind::Ground,
                GeoId::tile_layer(chain.name.clone(), u16::try_from(k).unwrap_or(u16::MAX)),
            ));
        }
    }
    walks
}

/// Painted earth and solid outlines: the room's solid that is no block.
fn solid_polygons(world: &World) -> impl Iterator<Item = &Vec<Vec2>> {
    world.chains.iter().flat_map(|chain| {
        chain.earth.iter().chain((chain.kind == SurfaceKind::Solid && chain.closed).then_some(&chain.points))
    })
}

/// The spans along the frame's side axis that `polygon` covers between the
/// heights `head` and `feet` (below-coordinates, `head < feet`): where a body
/// whose box spans those heights would be in it. Its bounding box is not the
/// answer: a slanted face leaves open the corner beside it.
///
/// Between two vertex heights each inside-span's ends move linearly, so the
/// spans a slab covers are the hulls of its matching spans at its two ends.
/// A horizontal edge is touched, not entered, and adds nothing.
fn along_cover(polygon: &[Vec2], frame: NavFrame, head: f32, feet: f32) -> Vec<(f32, f32)> {
    if polygon.len() < 3 || feet <= head {
        return Vec::new();
    }
    let pts: Vec<(f32, f32)> = polygon.iter().map(|p| (frame.along(*p), frame.below(*p))).collect();
    let edges: Vec<((f32, f32), (f32, f32))> = (0..pts.len()).map(|i| (pts[i], pts[(i + 1) % pts.len()])).collect();
    let (lowest, highest) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    if highest <= head || lowest >= feet {
        return Vec::new();
    }
    let mut heights: Vec<f32> = vec![head.max(lowest), feet.min(highest)];
    heights.extend(pts.iter().map(|p| p.1).filter(|y| *y > head && *y < feet));
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    let along_at = |((a0, b0), (a1, b1)): ((f32, f32), (f32, f32)), y: f32| a0 + (a1 - a0) * (y - b0) / (b1 - b0);
    let mut spans: Vec<(f32, f32)> = Vec::new();
    for slab in heights.windows(2) {
        let (y0, y1) = (slab[0], slab[1]);
        if y1 <= y0 {
            continue;
        }
        let middle = (y0 + y1) * 0.5;
        let mut crossing: Vec<(f32, f32, f32)> = edges
            .iter()
            .filter(|((_, b0), (_, b1))| b0.min(*b1) <= y0 && b0.max(*b1) >= y1 && b0 != b1)
            .map(|edge| (along_at(*edge, middle), along_at(*edge, y0), along_at(*edge, y1)))
            .collect();
        crossing.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in crossing.chunks_exact(2) {
            let (left, right) = (pair[0], pair[1]);
            spans.push((left.1.min(left.2), right.1.max(right.2)));
        }
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (s0, s1) in spans {
        match merged.last_mut() {
            Some(last) if s0 <= last.1 => last.1 = last.1.max(s1),
            _ => merged.push((s0, s1)),
        }
    }
    merged
}

/// Whether `p` is inside the polygon (even-odd).
fn inside(polygon: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for i in 0..polygon.len() {
        let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// How far from the end of a stretch the feet centre stays.
const EDGE_INSET: f32 = 2.0;
/// How far from the side of the room a surface stops. The side of a room is
/// an exit, and a route does not leave the room.
const ROOM_SIDE_INSET: f32 = 8.0;

/// The standing surfaces of `world` for a body `body_size` wide and tall (in
/// the frame: x along, y against the fall).
///
/// A block that moves is no surface: a route is planned one time for the room.
/// The order is by height, then along the side axis, so it is the same for the
/// same room.
pub fn standing_surfaces(world: &World, frame: NavFrame, body_size: Vec2) -> Vec<StandSurface> {
    standing_with_flats(world, frame, body_size, chain_walks(world, frame, body_size).flats, EnvironmentalProfile::Rectangle)
}

fn standing_with_flats(
    world: &World,
    frame: NavFrame,
    body_size: Vec2,
    flats: Vec<(f32, f32, f32, bool, GeoId)>,
    profile: EnvironmentalProfile,
) -> Vec<StandSurface> {
    let half_width = body_size.x * 0.5;
    let (foot_offset, material_bottom) = match profile {
        EnvironmentalProfile::Rectangle => (0.0, 0.0),
        EnvironmentalProfile::Paired(pair) => {
            let half = body_size * 0.5;
            (pair.anchors(half)[1].x, pair.torso(half)[2].y - half.y)
        }
    };
    let mut tops: Vec<(f32, f32, f32, bool, GeoId)> = world
        .blocks
        .iter()
        .filter(|block| is_support_surface(block.kind) && block.velocity == Vec2::ZERO)
        .map(|block| {
            let (a0, a1, top, _) = frame.span(&block.aabb);
            (top, a0, a1, block.kind == BlockKind::OneWay, block.id.clone())
        })
        .collect();
    tops.extend(flats);
    tops.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));

    // Blocks that touch at one height are one stretch.
    let mut stretches: Vec<(f32, f32, f32, bool, GeoId)> = Vec::new();
    for top in tops {
        match stretches.last_mut() {
            Some(last) if (last.0 - top.0).abs() < 0.5 && top.1 <= last.2 + 1.0 => {
                last.2 = last.2.max(top.2);
                last.3 |= top.3;
            }
            _ => stretches.push(top),
        }
    }

    // What takes room from a body that stands at a height: a solid or a hazard.
    let obstructions: Vec<(f32, f32, f32, f32)> = world
        .blocks
        .iter()
        .filter(|block| is_full_collision_surface(block.kind) || block.kind == BlockKind::Hazard)
        .map(|block| frame.span(&block.aabb))
        .collect();
    // Painted earth and solid outlines (a cave's roof) take room by their own
    // shape, at the height of each stretch, below.
    let polygons: Vec<&Vec<Vec2>> = solid_polygons(world).collect();
    let room = frame.span(&ae::aabb_from_min_size(Vec2::ZERO, world.size));
    let (room_left, room_right) = (room.0 + half_width + ROOM_SIDE_INSET, room.1 - half_width - ROOM_SIDE_INSET);

    let mut surfaces = Vec::new();
    for (top, a0, a1, one_way, id) in stretches {
        // Between the contact bands of a narrow perch, neither foot reaches it.
        let bands = if a1 - a0 < 2.0 * foot_offset {
            [Some([a0 - foot_offset, a1 - foot_offset]), Some([a0 + foot_offset, a1 + foot_offset])]
        } else {
            [Some([a0 - foot_offset, a1 + foot_offset]), None]
        };
        let (head, bottom) = (top - body_size.y + 0.5, top + material_bottom - 0.5);
        let mut cuts: Vec<(f32, f32)> = obstructions
            .iter()
            .filter(|(_, _, top_of, bottom_of)| *top_of < bottom && *bottom_of > head)
            .map(|(o0, o1, _, _)| (*o0, *o1))
            .collect();
        for polygon in &polygons {
            cuts.extend(along_cover(polygon, frame, head, bottom));
        }
        for [left, right] in bands.into_iter().flatten() {
            let mut free = vec![(left.max(room_left), right.min(room_right))];
            for &(o0, o1) in &cuts {
                let (cut0, cut1) = (o0 - half_width, o1 + half_width);
                free = free
                    .into_iter()
                    .flat_map(|(f0, f1)| [(f0, f1.min(cut0)), (f0.max(cut1), f1)])
                    .filter(|(f0, f1)| f1 > f0)
                    .collect();
            }
            for (f0, f1) in free {
                let inset = if f1 - f0 > 4.0 * EDGE_INSET { EDGE_INSET } else { 0.0 };
                if f1 - f0 >= 1.0 {
                    let foot_band = (foot_offset != 0.0).then_some([left, right]);
                    surfaces.push(StandSurface { id: id.clone(), left: f0 + inset, right: f1 - inset, top, one_way, foot_band });
                }
            }
        }
    }
    if foot_offset != 0.0 {
        surfaces.sort_by(|a, b| a.top.total_cmp(&b.top).then_with(|| a.left.total_cmp(&b.left)));
    }
    surfaces
}
/// Maximum distance from a slope end to the support that joins it.
pub(super) const SLOPE_END_REACH: f32 = 12.0;

/// Each surface cut where a slope piece touches down inside it from above. A
/// walking body that reaches the touchdown leaves the floor up the slope (the
/// charging cart's ramp comes down onto the middle of the workshop's floor),
/// so the floor on the two sides of it is two surfaces: the body's feet stop
/// half a body short of the touchdown on each.
fn split_at_touchdowns(surfaces: Vec<StandSurface>, pieces: &[(Vec2, Vec2)], frame: NavFrame, half_width: f32) -> Vec<StandSurface> {
    let mut out = Vec::with_capacity(surfaces.len());
    for surface in surfaces {
        let mut cuts: Vec<f32> = pieces
            .iter()
            .flat_map(|&(p, q)| [(p, q), (q, p)])
            .filter(|(touch, other)| {
                let along = frame.along(*touch);
                (frame.below(*touch) - surface.top).abs() <= SLOPE_END_REACH / 2.0
                    && frame.below(*other) < surface.top - SLOPE_END_REACH
                    && along - half_width > surface.left
                    && along + half_width < surface.right
            })
            .map(|(touch, _)| frame.along(touch))
            .collect();
        cuts.sort_by(f32::total_cmp);
        let mut left = surface.left;
        for cut in cuts {
            if cut - half_width > left {
                out.push(StandSurface { left, right: cut - half_width, ..surface.clone() });
            }
            left = left.max(cut + half_width);
        }
        if left <= surface.right {
            out.push(StandSurface { left, ..surface });
        }
    }
    out
}
