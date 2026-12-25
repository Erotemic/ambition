//! A body that walks stands on a slope: the room's surface lines are ground
//! for the ordinary (axis-swept) body too, as one-way floors.
//!
//! A [`SurfaceChain`](crate::world::SurfaceChain) is a line of any angle. The
//! surface-momentum rider has always ridden it; this is how a WALKER stands
//! on one (`docs/concepts/movement-collision.md`, "Slopes and moving supports"):
//!
//! - A segment whose outward normal is within [`WALK_SLOPE_LIMIT_DEG`] of the
//!   body's up is ground for it. A steeper one is not (it is passed, as a
//!   one-way floor is passed from the side).
//! - The FOOT SPAN is the width of the box: the body stands on the highest
//!   point of the line under the bottom of its box, so no part of the box is
//!   in the line, and a flat box top beside it is the same rule.
//! - A line is one-way. A body lands on it from above and passes it from
//!   below and from the side; a drop through passes it from above.
//! - A line that is the top of the earth ([`SurfaceChain::filled`]) is not
//!   passed: a body that rises, flies or drops into the hill slides along it.
//! - A body that stood and did not jump is held on the line where the line
//!   falls away under it within its slope limit, so it walks down a ramp, a
//!   stair or over a crest with no tick in the air and no landing. Walking
//!   up, it is put on the line where the line rises under it within the same
//!   limit. Its speed across the floor is its speed on the flat.
//! - Where lines fork (a stair off a street, the landing of a switchback),
//!   a body keeps to the line it stands on while that line goes on. It steps
//!   from other ground onto a line ahead of it, never onto one behind it, and
//!   onto a line whose [`Boarding`] is `Up` only while it holds up.
//!
//! It is stateless: what a body stands on is found again each tick from where
//! it is, as for a box top. Nothing here is rollback state.

use crate::collision_semantics::ContactBands;
use crate::world::{Boarding, World};
use crate::{Aabb, AabbExt, Vec2};

/// The steepest line a walker stands on, from the body's floor.
pub const WALK_SLOPE_LIMIT_DEG: f32 = 50.0;

/// How far up the stick is held to step onto a line whose boarding is `Up`.
pub const BOARDING_UP: f32 = 0.5;

pub(crate) fn walkable_face(normal: Vec2, down: Vec2) -> bool {
    normal.dot(-down) >= WALK_SLOPE_LIMIT_DEG.to_radians().cos()
}

pub(crate) fn supports_walker(
    face: Vec2, contact: &crate::frame::material_cast::MaterialCastHit, down: Vec2,
) -> bool {
    walkable_face(face, contact.map.direction(down))
        && walkable_face(contact.normal, down)
        && contact.map.direction(contact.normal).dot(face) > 0.5
}

/// The line a body stands on, under its foot span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSupport {
    /// The chain (an index into [`World::chains`]) and its segment.
    pub chain: usize,
    pub segment: usize,
    /// The feet coordinate after support placement in the body chart.
    pub feet_coord: f32,
    /// The point under the span the feet rest on.
    pub point: Vec2,
    /// The segment's outward normal.
    pub normal: Vec2,
    /// Two points on the support segment in the body chart.
    pub ends: [Vec2; 2],
    /// The support displacement in the body chart.
    pub velocity: Vec2,
    /// The support motion in the body chart.
    pub carry: Vec2,
}

/// The axis across the floor for gravity `down`.
fn across(down: Vec2) -> Vec2 {
    Vec2::new(-down.y, down.x)
}

/// Each walkable line under `body`'s foot span whose highest point there is
/// within `[feet - above, feet + below]` of the body's feet coordinate: one
/// for each chain, at its highest point under the span. At least
/// `edge_overlap` of a line must be under the span (the box-top rule's
/// [`ContactBands::edge_overlap`]).
pub fn lines_under_feet(world: &World, body: Aabb, down: Vec2, above: f32, below: f32, edge_overlap: f32) -> Vec<LineSupport> {
    lines_under(world, body, down, above, below, edge_overlap, false)
}

/// [`lines_under_feet`], each line measured against `body` moved by the
/// displacement that line made this tick: which line the body stood on as
/// the tick began, when the lines that move have already moved.
fn lines_under(world: &World, body: Aabb, down: Vec2, above: f32, below: f32, edge_overlap: f32, with_motion: bool) -> Vec<LineSupport> {
    let mut found: Vec<LineSupport> = Vec::new();
    if world.chains.is_empty() || down == Vec2::ZERO {
        return found;
    }
    let side = across(down);
    let half = body.half_size();
    // The half width of the box across the floor.
    let half_span = half.x * side.x.abs() + half.y * side.y.abs();
    for (ci, chain) in world.chains.iter().enumerate() {
        // Where the body would be had it moved with this line: the motion of
        // the line at its feet.
        let centre = if with_motion && chain.moves() {
            let feet_point = body.center() + down * (body.feet_coord(down) - body.center().dot(down));
            body.center() + (chain.carried(feet_point) - feet_point)
        } else {
            body.center()
        };
        let (lo, hi) = (centre.dot(side) - half_span, centre.dot(side) + half_span);
        let feet = Aabb::new(centre, half).feet_coord(down);
        let mut best: Option<LineSupport> = None;
        for si in 0..chain.segment_count() {
            let (a, b) = chain.segment(si);
            let t = b - a;
            let len = t.length();
            if len <= 1.0e-4 {
                continue;
            }
            let normal = Vec2::new(t.y, -t.x) / len;
            if !walkable_face(normal, down) {
                continue;
            }
            let (sa, sb) = (a.dot(side), b.dot(side));
            let (u0, u1) = (sa.min(sb).max(lo), sa.max(sb).min(hi));
            if u1 - u0 <= edge_overlap {
                continue;
            }
            // The line's feet coordinate at each end of the overlap; the
            // highest point is at one of them.
            let at = |u: f32| {
                let k = if (sb - sa).abs() > 1.0e-6 { (u - sa) / (sb - sa) } else { 0.0 };
                a + t * k
            };
            let (p0, p1) = (at(u0), at(u1));
            let point = if p0.dot(down) <= p1.dot(down) { p0 } else { p1 };
            let coord = point.dot(down);
            // A line that turned moved its points across the body's width by
            // different amounts: the body, carried by the motion at the middle
            // of its feet, is off its support by up to that much. A segment
            // whose ends travelled apart differs across the width by the
            // difference of its ends' travel, in proportion.
            let turned = if !with_motion {
                0.0
            } else if chain.deforms() {
                let spread = (chain.travel_at(si, 1.0) - chain.travel_at(si, 0.0)).length();
                spread * (half_span * 2.0 / len).min(1.0)
            } else {
                chain.turn.abs() * half_span * 2.0
            };
            if coord < feet - above - turned || coord > feet + below + turned {
                continue;
            }
            if best.is_none_or(|known| coord < known.feet_coord) {
                best = Some(LineSupport {
                    chain: ci,
                    segment: si,
                    feet_coord: coord,
                    point,
                    normal,
                    ends: [p0, p1],
                    velocity: if chain.deforms() { chain.travel_at(si, (point - a).dot(t) / (len * len)) } else { chain.velocity },
                    carry: chain.carried(point) - point,
                });
            }
        }
        found.extend(best);
    }
    found
}

/// The highest walkable line under `body`'s foot span within
/// `[feet - above, feet + below]` (see [`lines_under_feet`]).
pub fn line_under_feet(world: &World, body: Aabb, down: Vec2, above: f32, below: f32, edge_overlap: f32) -> Option<LineSupport> {
    lines_under_feet(world, body, down, above, below, edge_overlap)
        .into_iter()
        .min_by(|a, b| a.feet_coord.total_cmp(&b.feet_coord))
}

/// Is `body` standing on a walkable line where it is: its feet on the line,
/// or over it within the contact slop? A line above the feet (the foot of a
/// ramp the body stands beside) is not under them.
pub fn standing_on_line(world: &World, body: Aabb, down: Vec2, bands: ContactBands) -> Option<LineSupport> {
    line_under_feet(world, body, down, ON_LINE_EPSILON, bands.contact, bands.edge_overlap)
}

/// [`standing_on_line`] as a tick begins: a line that moved this tick (a
/// ridden mount's slope) is where the body stood on it once the body is
/// moved with it.
pub fn stood_on_line(world: &World, body: Aabb, down: Vec2, bands: ContactBands) -> Option<LineSupport> {
    lines_under(world, body, down, ON_LINE_EPSILON, bands.contact, bands.edge_overlap, true)
        .into_iter()
        .min_by(|a, b| a.feet_coord.total_cmp(&b.feet_coord))
}

/// The extent across the floor (coordinates along `side`) of each walkable
/// segment `body` stands on: a segment under its foot span whose highest
/// point there is at its feet, as [`standing_on_line`] finds them. The whole
/// segment, not only the part under the box: the support of a body goes on
/// past its box (`collision_semantics::footing`).
pub fn spans_underfoot(world: &World, body: Aabb, down: Vec2, side: Vec2, bands: ContactBands) -> Vec<(f32, f32)> {
    let mut spans = Vec::new();
    if world.chains.is_empty() || down == Vec2::ZERO {
        return spans;
    }
    let half = body.half_size();
    let half_span = half.x * side.x.abs() + half.y * side.y.abs();
    let centre = body.center().dot(side);
    let (lo, hi) = (centre - half_span, centre + half_span);
    let feet = body.feet_coord(down);
    let region = crate::collision_semantics::support_region(body, down, bands.contact.max(ON_LINE_EPSILON));
    for chain in world.chains.in_region(region) {
        for si in 0..chain.segment_count() {
            let (a, b) = chain.segment(si);
            let t = b - a;
            let len = t.length();
            if len <= 1.0e-4 || !walkable_face(Vec2::new(t.y, -t.x) / len, down) {
                continue;
            }
            let (sa, sb) = (a.dot(side), b.dot(side));
            let (u0, u1) = (sa.min(sb).max(lo), sa.max(sb).min(hi));
            if u1 - u0 <= bands.edge_overlap {
                continue;
            }
            let at = |u: f32| {
                let k = if (sb - sa).abs() > 1.0e-6 { (u - sa) / (sb - sa) } else { 0.0 };
                a + t * k
            };
            let highest = at(u0).dot(down).min(at(u1).dot(down));
            if highest < feet - ON_LINE_EPSILON || highest > feet + bands.contact {
                continue;
            }
            spans.push((sa.min(sb), sa.max(sb)));
        }
    }
    spans
}

/// The steepest walkable grade the body stands on: the largest
/// `rise / run` of the segments [`spans_underfoot`] counts, 0 on flat lines
/// or none.
pub fn steepest_grade_underfoot(world: &World, body: Aabb, down: Vec2, side: Vec2, bands: ContactBands) -> f32 {
    let mut steepest = 0.0f32;
    if world.chains.is_empty() || down == Vec2::ZERO {
        return steepest;
    }
    let half = body.half_size();
    let half_span = half.x * side.x.abs() + half.y * side.y.abs();
    let centre = body.center().dot(side);
    let (lo, hi) = (centre - half_span, centre + half_span);
    let feet = body.feet_coord(down);
    let region = crate::collision_semantics::support_region(body, down, bands.contact.max(ON_LINE_EPSILON));
    for chain in world.chains.in_region(region) {
        for si in 0..chain.segment_count() {
            let (a, b) = chain.segment(si);
            let t = b - a;
            let len = t.length();
            if len <= 1.0e-4 || !walkable_face(Vec2::new(t.y, -t.x) / len, down) {
                continue;
            }
            let (sa, sb) = (a.dot(side), b.dot(side));
            let (u0, u1) = (sa.min(sb).max(lo), sa.max(sb).min(hi));
            if u1 - u0 <= bands.edge_overlap || (sb - sa).abs() <= 1.0e-6 {
                continue;
            }
            let at = |u: f32| a + t * ((u - sa) / (sb - sa));
            let highest = at(u0).dot(down).min(at(u1).dot(down));
            if highest < feet - ON_LINE_EPSILON || highest > feet + bands.contact {
                continue;
            }
            steepest = steepest.max((t.dot(down) / (sb - sa)).abs());
        }
    }
    steepest
}

/// Whether a walkable line passes under the side coordinate `at` of `body`
/// with its height there between `above` and `below` (coordinates along
/// `down`).
pub fn line_under_point(world: &World, body: Aabb, down: Vec2, side: Vec2, at: f32, above: f32, below: f32) -> bool {
    if world.chains.is_empty() || down == Vec2::ZERO || !(above <= below) {
        return false;
    }
    let Some(region) = crate::collision_semantics::support_region(body, down, (below - body.feet_coord(down)).max(ON_LINE_EPSILON)) else {
        return false;
    };
    world.chains.in_region(Some(region)).any(|chain| {
        (0..chain.segment_count()).any(|si| {
            let (a, b) = chain.segment(si);
            let t = b - a;
            let len = t.length();
            if len <= 1.0e-4 || !walkable_face(Vec2::new(t.y, -t.x) / len, down) {
                return false;
            }
            let (sa, sb) = (a.dot(side), b.dot(side));
            if at < sa.min(sb) || at > sa.max(sb) {
                return false;
            }
            let k = if (sb - sa).abs() > 1.0e-6 { (at - sa) / (sb - sa) } else { 0.0 };
            let height = (a + t * k).dot(down);
            (above..=below).contains(&height)
        })
    })
}

/// Find line support with the same admitted material used by movement.
pub(crate) fn material_lines(
    world: &World, body: &crate::BodyKinematics, down: Vec2, above: f32, below: f32,
    time: f64, admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Vec<LineSupport>, crate::frame::thread::Refusal> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
    if world.chains.is_empty() || down == Vec2::ZERO { return Ok(Vec::new()); }
    let domain = body.canonical_material().map_err(numeric)?;
    let start = -down * above;
    let delta = down * (above + below);
    let map = body.material_map().and_then(|map| map.shifted(start.as_dvec2())).map_err(numeric)?;
    let cells = MaterialCast::new(MaterialPrimitive { domain: &domain, to_world: map },
        body.pos + start, delta, time..time).cells(admission)?;
    let bounds = cells.swept_bounds().reduce(|a, b| Aabb {
        min: a.min.min(b.min), max: a.max.max(b.max),
    });
    let Some(bounds) = bounds else { return Ok(Vec::new()); };
    let [start_time, end_time] = crate::frame::thread::step_window(admission);
    let mut found = Vec::new();
    for (ci, chain) in world.chains.indexed_swept_near(bounds) {
        let mut best: Option<LineSupport> = None;
        for si in 0..chain.segment_count() {
            let (a, b) = chain.segment(si);
            let face = chain.normal_at_time(si, time).map_err(numeric)?;
            // The segment where it is at the query's time. A line whose shape
            // changed is queried there as it stands, since its query interval
            // is one instant; a rigid line keeps its own motion law.
            let (a_at, b_at) = chain.segment_at_time(si, time).map_err(numeric)?;
            let deforms = chain.deforms();
            for part in cells.parts() {
                let accepts = |hit: &crate::frame::material_cast::MaterialCastHit| supports_walker(face, hit, down);
                let hit = if deforms {
                    cells.against_rigid_where(part, &[a_at.as_vec2(), b_at.as_vec2()], Vec2::ZERO, 0.0, Vec2::ZERO, accepts)?
                } else {
                    cells.against_rigid_where(part, &[a, b], chain.velocity, chain.turn, chain.pivot, accepts)?
                };
                let Some(hit) = hit else { continue; };
                let edge = b_at - a_at;
                let outward = bevy_math::DVec2::new(edge.y, -edge.x).normalize();
                if hit.toi == 0.0 && !cells.in_front_of(part, 0.0, a_at, outward)? { continue; }
                let inverse = hit.map.inverse().map_err(numeric)?;
                let ends = [inverse.point_from_wide(a_at).map_err(numeric)?, inverse.point_from_wide(b_at).map_err(numeric)?];
                let correction = -above + (above + below) * hit.toi as f32;
                let u = if edge.length_squared() > 0.0 {
                    ((hit.world_point.as_dvec2() - a_at).dot(edge) / edge.length_squared()).clamp(0.0, 1.0)
                } else { 0.0 };
                let velocity = if deforms { chain.travel_at(si, u as f32) } else { chain.velocity };
                let carry = if chain.moves() {
                    let (a0, b0) = chain.segment_at_time(si, start_time).map_err(numeric)?;
                    let (a1, b1) = chain.segment_at_time(si, end_time).map_err(numeric)?;
                    (a1.lerp(b1, u) - a0.lerp(b0, u)).as_vec2()
                } else { Vec2::ZERO };
                let line = LineSupport { chain: ci, segment: si,
                    feet_coord: body.aabb().feet_coord(down) + correction,
                    point: hit.point, normal: hit.normal, ends,
                    velocity: inverse.vector(velocity).map_err(numeric)?,
                    carry: inverse.vector(carry).map_err(numeric)?,
                };
                if best.is_none_or(|known| line.feet_coord < known.feet_coord) { best = Some(line); }
            }
        }
        found.extend(best);
    }
    Ok(found)
}

pub(crate) fn stood_on_material_line(
    world: &World, body: &crate::BodyKinematics, down: Vec2,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Option<LineSupport>, crate::frame::thread::Refusal> {
    let [start, _] = crate::frame::thread::step_window(admission);
    Ok(material_lines(world, body, down, ON_LINE_EPSILON, ContactBands::of(body.material).contact, start, admission)?
        .into_iter().min_by(|a,b| a.feet_coord.total_cmp(&b.feet_coord)))
}

/// Read the current support in a room without aperture clipping.
pub fn standing_material_line(
    world: &World, body: &crate::BodyKinematics, down: Vec2,
) -> Result<Option<LineSupport>, crate::frame::thread::Refusal> {
    if let crate::frame::EnvironmentalProfile::Paired(profile) = body.material.profile() {
        use crate::collision_semantics::ContactSource;
        use crate::movement::paired_support::{FootQuery, propose};
        let pose = propose(world, body, profile, FootQuery::standing(body, down)).map_err(|fault|
            crate::frame::thread::Refusal { path: vec![], link: None,
                reason: crate::frame::thread::RefusalReason::Numeric(fault) })?;
        return Ok(pose.support.contacts().into_iter().flatten().flatten().find_map(|contact| {
            let ContactSource::Chain { chain, segment } = contact.source else { return None };
            let (chain, segment) = (chain as usize, segment as usize);
            let (a, b) = world.chains[chain].segment(segment);
            Some(LineSupport { chain, segment, feet_coord: body.pos.dot(down) + body.size().y * 0.5,
                point: contact.point, normal: contact.normal, ends: [a, b],
                velocity: contact.surface_velocity, carry: Vec2::ZERO })
        }));
    }
    Ok(material_lines(world, body, down, ON_LINE_EPSILON, ContactBands::of(body.material).contact, 1.0, None)?
        .into_iter().min_by(|a, b| a.feet_coord.total_cmp(&b.feet_coord)))
}

/// How far a line may be above the feet of a body that stands on it: the
/// feet are put exactly on the line, so this is rounding.
const ON_LINE_EPSILON: f32 = 0.05;

/// How far a line may rise or fall under a body that moves `travel` across
/// the floor and still be walked: the slope limit's rise over that travel,
/// and the body's one-way crossing band ([`ContactBands::crossing`]).
pub fn walk_allowance(travel: f32, crossing: f32) -> f32 {
    crossing + travel.abs() * WALK_SLOPE_LIMIT_DEG.to_radians().tan()
}

/// What a step did on a line.
#[derive(Clone, Debug, PartialEq)]
pub enum LineStep {
    /// The body came down onto the line, or walked up onto it.
    Landed(LineSupport),
    /// The body stood on the line and is still on it (it walked down it, or
    /// over a crest).
    Held(LineSupport),
    /// The body rose into the earth of a hill and is put on the face of it. It
    /// is still in the air, with the speed that it had.
    Slid(LineSupport),
    /// The body followed a block support after it left its line.
    OntoBlock(crate::collision_semantics::Contact),
}

/// What a walking body did in the step that is about to be settled.
#[derive(Clone, Copy, Debug)]
pub struct WalkStep {
    /// Its velocity after the sweep.
    pub velocity: Vec2,
    /// Its feet coordinate before the gravity sweep.
    pub prev_feet: f32,
    /// How it moved before the gravity sweep (across the floor).
    pub moved: Vec2,
    /// It stood at the start of the step and did not leave the ground (a
    /// jump clears that before the sweep).
    pub was_grounded: bool,
    /// The line it stood on at the start of the step, if it stood on one.
    pub entry_line: Option<usize>,
    /// The sweep put it on a box top: a line then counts only if higher.
    pub supported_by_block: bool,
    /// It holds up: it steps onto a line whose boarding is `Up`.
    pub up_held: bool,
    pub drop_through: bool,
}

/// Put a body that has just been swept onto the walkable line under it, if
/// it reached one this step. Returns the delta to add to its position, and
/// what happened. A line that would put the box into a solid block is
/// refused.
pub fn settle_on_line(world: &World, kinematics: &crate::BodyKinematics, down: Vec2, step: WalkStep,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Option<(Vec2, LineStep)>, crate::frame::thread::Refusal> {
    let body = kinematics.aabb();
    if world.chains.is_empty() {
        return Ok(None);
    }
    // Rising or dropping: a line is passed, but the earth of a hill is not.
    let rising = step.velocity.dot(down) < 0.0;
    let passes = rising || step.drop_through;
    let earth = |chain: usize| world.chains[chain].filled && !world.chains[chain].closed;
    if passes && !world.chains.iter().any(|chain| chain.filled) {
        return Ok(None);
    }
    let feet = body.feet_coord(down);
    let side = across(down);
    let travel = step.moved.dot(side);
    let allowance = walk_allowance(travel, ContactBands::of(kinematics.material).crossing);
    // Above the feet: the line rose under a body that walked up it, or the
    // body fell through it this step. Either way the feet were not under the
    // line by more than the allowance at the start of the step.
    let above = (feet - step.prev_feet).max(0.0) + allowance;
    // Below the feet: only a body that stood is held down onto it.
    let held = step.was_grounded && !step.supported_by_block && !rising;
    let below = if held { allowance } else { 0.0 };
    let [_, end] = crate::frame::thread::step_window(admission);
    let mut candidates = material_lines(world, kinematics, down, above, below, end, admission)?;
    if passes {
        candidates.retain(|line| earth(line.chain));
    }
    let highest = |lines: &mut dyn Iterator<Item = LineSupport>| lines.min_by(|a, b| a.feet_coord.total_cmp(&b.feet_coord));
    // A line ahead: under the span it does not fall toward the way the body
    // goes (a ramp rising ahead, or flat), so the body walks onto it rather
    // than under a line that comes down behind it.
    let ahead = |line: &LineSupport| {
        let [a, b] = line.ends;
        let (lead, trail) = if (b - a).dot(side) * travel >= 0.0 { (b, a) } else { (a, b) };
        travel != 0.0 && lead.dot(down) <= trail.dot(down) + 1.0e-3
    };
    let boards = |line: &LineSupport| match world.chains[line.chain].boarding {
        Boarding::Auto => true,
        Boarding::Up => step.up_held,
    };
    let kept = step
        .entry_line
        .filter(|_| step.was_grounded)
        .and_then(|chain| candidates.iter().copied().find(|line| line.chain == chain));
    // The ground it stands on goes on under it: where another line meets it,
    // that is a fork, and the other line is taken only if it is boarded.
    let continues = step.supported_by_block || kept.is_some();
    let chosen = if !step.was_grounded {
        // A fall lands on the first line it crossed.
        highest(&mut candidates.iter().copied())
    } else {
        // Another line it may step onto: up onto one only ahead of it; at a
        // fork, only one it boards.
        let other = highest(
            &mut candidates
                .iter()
                .copied()
                .filter(|line| Some(line.chain) != kept.map(|kept| kept.chain))
                .filter(|line| line.feet_coord >= feet || ahead(line))
                .filter(|line| !continues || boards(line)),
        );
        match (kept, other) {
            // It keeps to its line, unless it holds up toward a higher one.
            (Some(kept), Some(other)) if step.up_held && other.feet_coord < kept.feet_coord => Some(other),
            (Some(kept), _) => Some(kept),
            (None, other) => other,
        }
    };
    let Some(line) = chosen else {
        if !passes && step.entry_line.is_some() && step.was_grounded && !step.supported_by_block {
            return Ok(material_block_support(world, kinematics, down, allowance, false, end, admission)?
                .map(|(delta, contact)| (delta, LineStep::OntoBlock(contact))));
        }
        return Ok(None);
    };
    if line.feet_coord > feet && !held {
        return Ok(None);
    }
    if step.supported_by_block && line.feet_coord >= feet {
        return Ok(None);
    }
    let delta = down * (line.feet_coord - feet);
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
    let domain = kinematics.canonical_material().map_err(numeric)?;
    let [_, end] = crate::frame::thread::step_window(admission);
    let cells = MaterialCast::new(MaterialPrimitive { domain: &domain,
        to_world: kinematics.material_map().map_err(numeric)? }, kinematics.pos, delta, end..end).cells(admission)?;
    let obstruction = world.first_material_contact(&cells, |collider, _, _| Ok(match collider {
        crate::world::MaterialCollider::Block(block) => crate::collision_semantics::is_full_collision_surface(block.kind),
        crate::world::MaterialCollider::Chain { chain, .. } => chain.closed && chain.kind == crate::world::SurfaceKind::Solid,
        crate::world::MaterialCollider::Rim(_) => true,
    }))?;
    if obstruction.is_some_and(|hit| hit.contact.toi < 1.0) { return Ok(None); }
    cells.admit_payloads(kinematics.vel, &[])?;
    let outcome = if rising { LineStep::Slid(line) } else if step.was_grounded { LineStep::Held(line) } else { LineStep::Landed(line) };
    Ok(Some((delta, outcome)))
}

/// Follow an admitted block support within the locomotion policy's reach.
pub(crate) fn material_block_support(
    world: &World, body: &crate::BodyKinematics, down: Vec2, reach: f32, moving_only: bool, time: f64,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Option<(Vec2, crate::collision_semantics::Contact)>, crate::frame::thread::Refusal> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
    let domain = body.canonical_material().map_err(numeric)?;
    let delta = down * reach;
    let cells = MaterialCast::new(MaterialPrimitive { domain: &domain,
        to_world: body.material_map().map_err(numeric)? }, body.pos, delta, time..time).cells(admission)?;
    let hit = world.first_material_contact(&cells, |collider, part, hit| {
        let crate::world::MaterialCollider::Block(block) = collider else { return Ok(false); };
        if !crate::collision_semantics::is_support_surface(block.kind) || hit.normal.dot(-down) < 0.5 { return Ok(false); }
        let velocity = hit.map.inverse().and_then(|map| map.vector(block.velocity)).map_err(numeric)?;
        if moving_only && velocity.dot(down) <= 0.0 { return Ok(false); }
        if hit.toi == 0.0 {
            let physical = hit.map.direction(hit.normal);
            let normal = if physical.x.abs() > physical.y.abs() {
                Vec2::X * physical.x.signum()
            } else { Vec2::Y * physical.y.signum() };
            let point = bevy_math::DVec2::new(
                f64::from(if normal.x > 0.0 { block.aabb.max.x } else { block.aabb.min.x }),
                f64::from(if normal.y > 0.0 { block.aabb.max.y } else { block.aabb.min.y }),
            ) - block.velocity.as_dvec2() * (1.0 - time);
            if !cells.in_front_of(part, 0.0, point, normal.as_dvec2())? { return Ok(false); }
        }
        Ok(true)
    })?;
    let Some(hit) = hit else { return Ok(None); };
    cells.admit_payloads(body.vel, &[])?;
    let surface_velocity = hit.contact.map.inverse().and_then(|map| map.vector(hit.collider.displacement())).map_err(numeric)?;
    Ok(Some((delta * hit.contact.toi as f32, crate::collision_semantics::Contact { met: None,
        kind: crate::collision_semantics::ContactKind::Support, point: hit.contact.point,
        normal: hit.contact.normal, toi: 0.0, surface_velocity, impact_speed: 0.0,
        involuntary: false, source: hit.collider.source(),
    })))
}

/// The chain a body is on, and its place there, in the list of chains as it is
/// now. The body is `off` from its chain, and it was on chain `chain` at `s`.
///
/// A hidden line or a portal's cut changes the list, and an index kept from the
/// last tick then names another chain, or a piece that ends before the body.
/// The body is where its chain put it, so the chain that puts it there, to
/// within `near` and the chain's own travel, is the one. `None`: it is gone.
pub(crate) fn chain_under_the_body(
    world: &World, chain: usize, s: f32, pos: Vec2, off: f32, near: f32,
) -> Option<(usize, f32)> {
    let gap = |surface: &crate::world::SurfaceChain, s: f32| {
        let at = surface.frame_at(s);
        (at.point + at.normal * off).distance(pos)
    };
    let reach = |surface: &crate::world::SurfaceChain| near + surface.velocity.length();
    if let Some(surface) = world.chains.get(chain) {
        // The points of a chain that turns or changes shape travel by more
        // than its velocity, so distance does not tell that one apart.
        if surface.turn != 0.0 || surface.deforms() || gap(surface, s) <= reach(surface) {
            return Some((chain, s));
        }
    }
    world.chains.iter().enumerate()
        .filter(|(_, surface)| surface.points.len() >= 2)
        .map(|(index, surface)| (index, surface, surface.project(pos).0))
        .map(|(index, surface, s)| (gap(surface, s), reach(surface), index, s))
        .filter(|(gap, reach, ..)| gap <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, _, index, s)| (index, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::SurfaceChain;

    const DOWN: Vec2 = Vec2::new(0.0, 1.0);

    fn world_with(points: Vec<Vec2>) -> World {
        let mut world = World::new("t", Vec2::new(2000.0, 1000.0), Vec2::ZERO, Vec::new());
        world.chains.push(SurfaceChain::open("ramp", points));
        world
    }

    #[test]
    fn a_support_carries_its_material_place_only_during_the_step_window() {
        use crate::frame::{thread::{MotionAdmission, PieceBudget, StepSpan}};

        for changing in [false, true] {
            let mut world = world_with(vec![Vec2::new(10.0, 200.0), Vec2::new(210.0, 200.0)]);
            let line = &mut world.chains[0];
            if changing {
                line.shape_before = vec![Vec2::new(0.0, 200.0), Vec2::new(160.0, 200.0)];
            } else {
                line.velocity = Vec2::X * 10.0;
            }
            let admission = |window| Some(MotionAdmission {
                links: &[],
                first: None,
                budget: PieceBudget::COMPOSED,
                span: StepSpan { window, ..Default::default() } });
            let mut body = body_at(Vec2::new(90.0, 200.0));
            let drive = |body: &crate::BodyKinematics, window| {
                stood_on_material_line(&world, body, DOWN, admission(window)).unwrap().unwrap().carry
            };
            let whole = drive(&body, [0.0, 1.0]);
            let prefix = drive(&body, [0.0, 0.5]);
            body.pos += prefix;
            let suffix = drive(&body, [0.5, 1.0]);
            assert!((whole - prefix - suffix).length() < 1.0e-4, "{changing}: {whole:?} != {prefix:?} + {suffix:?}");
            if !changing {
                assert_eq!(prefix, Vec2::X * 5.0);
            }
        }
    }

    fn step(velocity: Vec2, prev_feet: f32, travel: f32, was_grounded: bool) -> WalkStep {
        WalkStep {
            velocity,
            prev_feet,
            moved: Vec2::new(travel, 0.0),
            was_grounded,
            entry_line: None,
            supported_by_block: false,
            up_held: false,
            drop_through: false,
        }
    }

    fn body_at(feet: Vec2) -> crate::BodyKinematics {
        crate::BodyKinematics { pos: feet - Vec2::new(0.0, 23.0), canonical_size: Vec2::new(28.0, 46.0), ..Default::default() }
    }

    /// A ramp up to the right at 27 degrees (rise 1 in 2).
    fn ramp() -> World {
        world_with(vec![Vec2::new(0.0, 200.0), Vec2::new(100.0, 200.0), Vec2::new(300.0, 100.0), Vec2::new(400.0, 100.0)])
    }

    /// SUP1: a line whose shape changed is queried, carried and bounded by
    /// its shape. A floor that contracts from `[-20,20]` to `[-10,10]` about a
    /// fixed centre has no displacement and no turn, so a rigid reading saw
    /// the short line as the tick began, left the old outer parts out of its
    /// bounds, and carried a point three quarters along the old line nowhere.
    #[test]
    fn a_contracting_line_carries_its_material_and_keeps_its_old_extent() {
        let mut world = world_with(vec![Vec2::new(-10.0, 200.0), Vec2::new(10.0, 200.0)]);
        world.chains[0].shape_before = vec![Vec2::new(-20.0, 200.0), Vec2::new(20.0, 200.0)];
        let line = &world.chains[0];
        assert!(line.moves(), "a line whose shape changed moves");
        assert_eq!(line.carried(Vec2::new(10.0, 200.0)), Vec2::new(5.0, 200.0), "three quarters along stays three quarters along");
        let bounds = crate::spatial::Spatial::swept_bounds(line);
        assert!(bounds.min.x <= -20.0 && bounds.max.x >= 20.0, "the bounds keep the old extent: {bounds:?}");
        // A body over the old outer part stood on the line as the tick began,
        // and is off it now.
        let body = body_at(Vec2::new(30.0, 200.0));
        let start = material_lines(&world, &body, DOWN, 1.0, 1.0, 0.0, None).unwrap();
        assert_eq!(start.len(), 1, "the line as the tick began is under it");
        assert!(material_lines(&world, &body, DOWN, 1.0, 1.0, 1.0, None).unwrap().is_empty(), "the line now is not");
        // The material under it (at least nine tenths along) goes inward
        // with its end: 10 - 20u.
        let carry = start[0].carry;
        assert!((-10.0..=-8.0).contains(&carry.x) && carry.y == 0.0, "{carry:?}");
        assert_eq!(start[0].velocity, carry, "the point's travel is its velocity");
        // The same end pose, rigid: nothing moves, nothing is under the body.
        world.chains[0].shape_before.clear();
        assert!(!world.chains[0].moves());
        assert!(material_lines(&world, &body, DOWN, 1.0, 1.0, 0.0, None).unwrap().is_empty());
    }

    /// SUP1 portal S1: a body standing on a stretching line beside the hole
    /// a portal cuts in it is carried by its material place, on either side
    /// of the cut, exactly as on the whole line. The line stretches from
    /// `[0, 200]` to `[0, 400]` and the hole is at x 260..340.
    #[test]
    fn a_rider_beside_the_cut_keeps_its_material_place_on_both_sides() {
        let mut whole = world_with(vec![Vec2::new(0.0, 200.0), Vec2::new(200.0, 200.0), Vec2::new(400.0, 200.0)]);
        whole.chains[0].shape_before = vec![Vec2::new(0.0, 200.0), Vec2::new(100.0, 200.0), Vec2::new(200.0, 200.0)];
        let hole = crate::frame::FaceRect { center: Vec2::new(300.0, 200.0), normal: Vec2::new(0.0, -1.0), half_along: 40.0, half_out: 30.0 };
        let mut cut = whole.clone();
        cut.chains = whole.chains[0].without(&hole).into();
        assert_eq!(cut.chains.len(), 2);
        let carry_at = |world: &World, x: f32| {
            // Where it stands now: the material there began the tick further in.
            let now = material_lines(world, &body_at(Vec2::new(x, 200.0)), DOWN, 1.0, 1.0, 1.0, None).unwrap();
            assert_eq!(now.len(), 1, "one line under x {x}");
            now[0].carry
        };
        // One rider on each piece, its feet clear of the hole. The second
        // segment (now x 200..400) began the tick at x 100..200, so material
        // there travelled between 100 and 200 px.
        for x in [230.0, 370.0] {
            let (whole, cut) = (carry_at(&whole, x), carry_at(&cut, x));
            assert!((100.0..=200.0).contains(&whole.x) && whole.y == 0.0, "the whole line at x {x}: {whole:?}");
            assert!((cut - whole).length() < 1e-3, "the cut piece at x {x} carries {cut:?}, the line {whole:?}");
        }
    }

    /// SUP1: the continuous sweep meets a stretching line when its end
    /// arrives. The line's end goes from x 20 to x 30 while its start stays;
    /// a body standing still at x 25..35 is reached half way through the
    /// tick, and the surface there travels with that end. The rigid fit the
    /// line still publishes (moved 5 as a whole) put its end at 25 when the
    /// tick began, a contact at once.
    #[test]
    fn the_sweep_meets_a_stretching_line_when_its_end_arrives() {
        let mut world = world_with(vec![Vec2::new(-20.0, 5.0), Vec2::new(30.0, 5.0)]);
        world.chains[0].shape_before = vec![Vec2::new(-20.0, 5.0), Vec2::new(20.0, 5.0)];
        world.chains[0].velocity = Vec2::new(5.0, 0.0);
        let body = crate::BodyKinematics { pos: Vec2::new(30.0, 5.0), canonical_size: Vec2::splat(10.0), ..Default::default() };
        let domain = body.canonical_material().unwrap();
        let cells = crate::frame::material_cast::MaterialCast::new(crate::frame::thread::MaterialPrimitive {
            domain: &domain, to_world: body.material_map().unwrap(),
        }, body.pos, Vec2::ZERO, 0.0..1.0).cells(None).unwrap();
        let hit = world.first_material_contact(&cells, |_, _, _| Ok(true)).unwrap().expect("the end reaches the body");
        assert!((hit.contact.world_time - 0.5).abs() < 1e-6, "{}", hit.contact.world_time);
        assert!(matches!(hit.collider, crate::world::MaterialCollider::Chain { segment: 0, .. }));
        let travel = hit.collider.displacement_at(hit.contact.world_point, hit.contact.world_time);
        assert!((travel - Vec2::new(10.0, 0.0)).length() < 1e-3, "the surface there goes with its end: {travel:?}");
    }

    /// SUP1 through a portal scene: a pair admitted beside the body gives
    /// the cast a scene, and the body's uncut cell still meets the stretching
    /// line when its end arrives. Its plane (x 37) does not hold the line, so
    /// no cell sees a piece of it. A mouth on the line's own plane (y 5) is
    /// the case the rigid path splits; the line stays on that plane, so each
    /// piece is read by the line's shape motion and it is met when its end
    /// arrives there too. Its rigid fit met it at once.
    #[test]
    fn a_stretching_line_beside_a_portal_is_met_when_its_end_arrives() {
        use crate::frame::{
            material_cast::MaterialCast,
            thread::{MaterialPrimitive, MotionAdmission, PieceBudget, PortalLink},
            PortalAperture, PortalFrame,
        };
        let mut world = world_with(vec![Vec2::new(-20.0, 5.0), Vec2::new(30.0, 5.0)]);
        world.chains[0].shape_before = vec![Vec2::new(-20.0, 5.0), Vec2::new(20.0, 5.0)];
        world.chains[0].velocity = Vec2::new(5.0, 0.0);
        let body = crate::BodyKinematics { pos: Vec2::new(30.0, 5.0), canonical_size: Vec2::splat(10.0), ..Default::default() };
        let domain = body.canonical_material().unwrap();
        let aperture = |at: Vec2, normal: Vec2| PortalAperture { frame: PortalFrame::fixed(at, normal), half_length: 4.0 };
        let first = |enter: PortalAperture| {
            let links = [PortalLink::new(enter, aperture(Vec2::new(30.0, 400.0), Vec2::NEG_Y), 0, crate::frame::MapConvention::Reflection)];
            let admission = MotionAdmission { span: Default::default(), links: &links, first: None, budget: PieceBudget::COMPOSED};
            let cells = MaterialCast::new(MaterialPrimitive { domain: &domain, to_world: body.material_map().unwrap() },
                body.pos, Vec2::ZERO, 0.0..1.0).cells(Some(admission)).unwrap();
            world.first_material_contact(&cells, |_, _, _| Ok(true)).unwrap().expect("the line reaches the body")
        };
        let hit = first(aperture(Vec2::new(37.0, 5.0), Vec2::NEG_X));
        assert!((hit.contact.world_time - 0.5).abs() < 1e-6, "met when its end arrives: {}", hit.contact.world_time);
        let travel = hit.collider.displacement_at(hit.contact.world_point, hit.contact.world_time);
        assert!((travel - Vec2::new(10.0, 0.0)).length() < 1e-3, "the surface there goes with its end: {travel:?}");
        let on_the_line = first(aperture(Vec2::new(22.0, 5.0), Vec2::Y));
        assert!((on_the_line.contact.world_time - 0.5).abs() < 1e-6, "split, and read by its shape: {}",
            on_the_line.contact.world_time);
    }

    #[test]
    fn unknown_line_motion_refuses_support_until_it_has_a_finite_envelope() {
        let mut world = world_with(vec![Vec2::new(-100.0, 200.0), Vec2::new(100.0, 200.0)]);
        let mut remote = SurfaceChain::open("remote line", vec![Vec2::new(10_000.0, 200.0), Vec2::new(10_100.0, 200.0)]);
        remote.velocity.x = f32::NAN;
        world.chains.push(remote);
        let body = body_at(Vec2::new(0.0, 200.0));
        assert!(matches!(material_lines(&world, &body, DOWN, 1.0, 1.0, 1.0, None),
            Err(crate::frame::thread::Refusal {
                reason: crate::frame::thread::RefusalReason::Numeric(crate::frame::NumericFault::NonFinite), ..
            })));
        world.chains[1].velocity = Vec2::ZERO;
        // A pivot does not change a linear envelope.
        world.chains[1].pivot = Vec2::splat(f32::NAN);
        let support = material_lines(&world, &body, DOWN, 1.0, 1.0, 1.0, None).unwrap();
        assert_eq!(support.len(), 1);
        assert_eq!(support[0].chain, 0);
    }

    #[test]
    fn the_feet_rest_on_the_highest_point_of_the_line_under_the_box() {
        let world = ramp();
        // Centred at x 200 the box spans 186..214; the line is highest at 214.
        let line = standing_on_line(&world, body_at(Vec2::new(200.0, 143.0)).aabb(), DOWN, crate::collision_semantics::ContactBands::CANONICAL).expect("on the ramp");
        assert!((line.feet_coord - 143.0).abs() < 1.0e-3, "{line:?}");
        assert!((line.point.x - 214.0).abs() < 1.0e-3);
    }

    #[test]
    fn a_line_is_passed_from_below_and_a_steep_one_is_not_ground() {
        let world = ramp();
        let under = body_at(Vec2::new(200.0, 170.0));
        let rising = settle_on_line(&world, &under, DOWN, step(Vec2::new(0.0, -100.0), 175.0, 0.0, false), None).unwrap();
        assert!(rising.is_none(), "a rising body passes the line");
        let wall = world_with(vec![Vec2::new(0.0, 300.0), Vec2::new(20.0, 100.0)]);
        assert!(line_under_feet(&wall, body_at(Vec2::new(10.0, 200.0)).aabb(), DOWN, 500.0, 500.0, crate::collision_semantics::EDGE_OVERLAP_SLOP).is_none());
    }

    #[test]
    fn a_body_that_stood_walks_down_the_ramp_with_no_tick_in_the_air() {
        let world = ramp();
        // Stood at x 250 (feet 143 at its uphill edge 264 -> 118); it walks 6
        // to the left, downhill: the line under it falls 3.
        let x = 244.0;
        let line_feet = 200.0 - (x + 14.0 - 100.0) / 2.0;
        let body = body_at(Vec2::new(x, line_feet - 3.0 + 0.6));
        let walked = WalkStep { entry_line: Some(0), ..step(Vec2::new(-360.0, 36.0), line_feet - 3.0, -6.0, true) };
        let (delta, outcome) = settle_on_line(&world, &body, DOWN, walked, None).unwrap().expect("held on the line");
        assert!(matches!(outcome, LineStep::Held(_)), "{outcome:?}");
        assert!((body.aabb().feet_coord(DOWN) + delta.y - line_feet).abs() < 1.0e-3);
    }

    #[test]
    fn a_falling_body_lands_on_the_line_however_fast_it_falls() {
        let world = ramp();
        let body = body_at(Vec2::new(200.0, 400.0));
        let (delta, outcome) = settle_on_line(&world, &body, DOWN, step(Vec2::new(0.0, 3000.0), 40.0, 0.0, false), None).unwrap().expect("landed");
        assert!(matches!(outcome, LineStep::Landed(_)));
        assert!((body.aabb().feet_coord(DOWN) + delta.y - 143.0).abs() < 1.0e-3);
    }

    #[test]
    fn a_drop_through_passes_the_line() {
        let world = ramp();
        let body = body_at(Vec2::new(200.0, 146.0));
        let drop = WalkStep { drop_through: true, entry_line: Some(0), ..step(Vec2::new(0.0, 30.0), 143.0, 0.0, true) };
        assert!(settle_on_line(&world, &body, DOWN, drop, None).unwrap().is_none());
    }
}

#[cfg(test)]
mod portal_cut_tests {
    use crate::frame::FaceRect;
    use crate::world::SurfaceChain;
    use crate::Vec2;

    /// A portal's opening on a line cuts it out: the two pieces either side
    /// are left, and the line is whole where it is not cut.
    #[test]
    fn a_portal_on_a_line_cuts_its_opening_out_of_it() {
        let ramp = SurfaceChain::open("ramp", vec![Vec2::new(0.0, 200.0), Vec2::new(400.0, 0.0)]);
        let t = (Vec2::new(400.0, 0.0) - Vec2::new(0.0, 200.0)).normalize();
        let normal = Vec2::new(t.y, -t.x);
        let centre = Vec2::new(200.0, 100.0);
        let hole = FaceRect { center: centre, normal, half_along: 46.0, half_out: 30.0 };
        let pieces = ramp.without(&hole);
        assert_eq!(pieces.len(), 2);
        let gap = (pieces[1].points[0] - pieces[0].points[pieces[0].points.len() - 1]).length();
        assert!((gap - 92.0).abs() < 1.0e-2, "the gap is the opening: {gap}");
        let far = FaceRect { center: Vec2::new(900.0, 900.0), ..hole };
        assert_eq!(ramp.without(&far).len(), 1);
    }

    /// SUP1's portal case: a changing line a portal cuts keeps its material
    /// history in each piece. A line of three points stretches to twice its
    /// length this tick; a hole in its second segment leaves pieces whose
    /// points were where the same places along the same segments were at the
    /// tick's start, so each piece still reads as changing, with its own
    /// segments' history, not the whole line's (which the first piece's three
    /// points paired with the wrong segments).
    #[test]
    fn a_cut_changing_line_keeps_each_pieces_material_history() {
        let mut line = SurfaceChain::open("hump", vec![Vec2::new(0.0, 200.0), Vec2::new(200.0, 200.0), Vec2::new(400.0, 200.0)]);
        line.shape_before = vec![Vec2::new(0.0, 200.0), Vec2::new(100.0, 200.0), Vec2::new(200.0, 200.0)];
        let hole = FaceRect { center: Vec2::new(300.0, 200.0), normal: Vec2::new(0.0, -1.0), half_along: 40.0, half_out: 30.0 };
        let pieces = line.without(&hole);
        assert_eq!(pieces.len(), 2);
        let (first, second) = (&pieces[0], &pieces[1]);
        let close = |a: &[Vec2], b: &[Vec2]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.distance(*b) < 1.0e-3);
        assert!(close(&first.points, &[Vec2::new(0.0, 200.0), Vec2::new(200.0, 200.0), Vec2::new(260.0, 200.0)]), "{first:?}");
        assert!(first.deforms() && second.deforms(), "each piece still changes: {first:?} {second:?}");
        // The cut at x 260 is 30% along the second segment, which began at
        // x 100..200: the cut point was at x 130.
        let (a, b) = first.segment_before(1);
        assert!(close(&[a, b], &[Vec2::new(100.0, 200.0), Vec2::new(130.0, 200.0)]), "{a:?} {b:?}");
        assert!(close(&second.points, &[Vec2::new(340.0, 200.0), Vec2::new(400.0, 200.0)]), "{second:?}");
        let (a, b) = second.segment_before(0);
        assert!(close(&[a, b], &[Vec2::new(170.0, 200.0), Vec2::new(200.0, 200.0)]), "{a:?} {b:?}");
        // A still line's pieces carry no history.
        line.shape_before.clear();
        assert!(line.without(&hole).iter().all(|piece| piece.shape_before.is_empty() && !piece.deforms()));
    }

    /// For a level face the rectangle is a box: its bounds and its overlap
    /// test are the box's.
    #[test]
    fn a_level_face_rect_is_a_box() {
        use ambition_geometry::geometry::{Aabb, AabbExt};
        let r = FaceRect { center: Vec2::new(10.0, 20.0), normal: Vec2::new(0.0, -1.0), half_along: 46.0, half_out: 9.0 };
        let b = r.bounds();
        assert_eq!(b, Aabb::new(Vec2::new(10.0, 20.0), Vec2::new(46.0, 9.0)));
        for (c, h) in [(Vec2::new(60.0, 20.0), 5.0), (Vec2::new(52.0, 20.0), 5.0), (Vec2::new(10.0, 33.0), 4.0), (Vec2::new(10.0, 34.0), 4.0)] {
            let other = Aabb::new(c, Vec2::splat(h));
            assert_eq!(r.strict_intersects(other), b.strict_intersects(other), "{c:?}");
        }
    }
}
