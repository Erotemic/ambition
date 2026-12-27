//! Body placement in room coordinates.
//!
//! A requested destination can be repaired. A body can also be placed near
//! another body. Both policies use the same terrain clearance test.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;

use super::{LoadingZone, LoadingZoneActivation, RoomSide};

pub(super) fn block_kind_label(kind: ae::BlockKind) -> &'static str {
    match kind {
        ae::BlockKind::Solid => "solid",
        ae::BlockKind::BlinkWall { .. } => "blink wall",
        ae::BlockKind::Barrier => "barrier",
        ae::BlockKind::OneWay => "one-way platform",
        ae::BlockKind::BonkOnly => "bonk-only block",
        ae::BlockKind::Hazard => "hazard",
        ae::BlockKind::PogoOrb => "pogo orb",
        ae::BlockKind::Rebound { .. } => "rebound pad",
    }
}

pub(super) const WALL: f32 = 36.0;
pub(super) const EDGE_ARRIVAL_INSET: f32 = 92.0;
pub(super) const PLAYER_HALF_W: f32 = 14.0;
/// Half of the standing height of the `Standard` body, which Scout wears.
pub(super) const PLAYER_HALF_H: f32 = 24.0;
pub(super) const SPAWN_MARGIN: f32 = 3.0;
/// How far a clear place may touch into the terrain. A body that rests on a
/// floor, or fits a corridor its own height, overlaps it by float error: a
/// place a body stands in is clear for a body of its size.
const RESTING_SLACK: f32 = 0.01;

pub(super) fn arrival_from_target_zone(world: &ae::World, zone: &LoadingZone) -> ae::Vec2 {
    match zone.activation {
        // `Walk` zones can be anywhere in the room, so they use the `Door`
        // rule: the target zone defines the landing point.
        LoadingZoneActivation::Door | LoadingZoneActivation::Walk => door_arrival(zone.aabb),
        LoadingZoneActivation::EdgeExit => edge_arrival(world, zone.aabb),
    }
}

fn edge_arrival(world: &ae::World, zone: ae::Aabb) -> ae::Vec2 {
    // Classify by shape: a tall narrow zone is a side seam (left/right edge);
    // a wide short zone is a top/bottom seam. The author does not need to
    // declare the edge.
    if !is_side_seam(zone) {
        // Top/bottom edge: inset Y, center X over the zone.
        let y = if zone.top() <= WALL + 1.0 {
            EDGE_ARRIVAL_INSET
        } else if zone.bottom() >= world.size.y - WALL - 1.0 {
            world.size.y - EDGE_ARRIVAL_INSET
        } else {
            zone.center().y
        };
        ae::Vec2::new(zone.center().x, y)
    } else {
        // A side exit starts at the path. The open height can change
        // without moving the feet of a traveler who has no crossing pose.
        let x = if zone.left() <= WALL + 1.0 {
            EDGE_ARRIVAL_INSET
        } else if zone.right() >= world.size.x - WALL - 1.0 {
            world.size.x - EDGE_ARRIVAL_INSET
        } else {
            zone.center().x
        };
        ae::Vec2::new(x, zone.bottom() - PLAYER_HALF_H - SPAWN_MARGIN)
    }
}

fn door_arrival(zone: ae::Aabb) -> ae::Vec2 {
    ae::Vec2::new(
        zone.center().x,
        zone.bottom() - PLAYER_HALF_H - SPAWN_MARGIN,
    )
}

/// Find clear space near a body in its reference frame.
/// The collision world and occupied boxes must describe the same room.
/// Search adjacent positions first, then nearby rings. Refuse when no point fits.
/// Where the feet stand at a transition's `arrival`: an arrival is the centre
/// of the standard body (`PLAYER_HALF_H`), and a door's puts those feet just
/// over the floor. A body of another height keeps them.
pub fn arrival_feet(arrival: ae::Vec2) -> f32 {
    arrival.y + PLAYER_HALF_H
}

/// The open run of room edge beside the edge exit `zone`, where a body
/// leaving the room crosses through that exit though it misses the doorway:
/// for a side exit (at the left or right edge) the run above the doorway, up
/// to terrain, another loading zone or the top of the room; for a top or
/// bottom exit the runs to either side of it along that edge, to terrain or
/// another zone. `None` for a zone that is not an edge exit at an edge, or
/// with no open run beside it. The zone itself is unchanged: its doorway and
/// its authored arrival stand (`edge_crossing_arrival` places a body that
/// crossed beside it).
pub fn edge_seam(zone: &LoadingZone, zones: &[LoadingZone], world: &ae::World) -> Option<ae::Aabb> {
    const STEP: f32 = 4.0;
    const PROBE: ae::Vec2 = ae::Vec2::new(8.0, 8.0);
    let aabb = zone.aabb;
    if zone.activation != LoadingZoneActivation::EdgeExit {
        return None;
    }
    let side = is_side_seam(aabb);
    let at_edge = if side {
        aabb.left() <= WALL + 1.0 || aabb.right() >= world.size.x - WALL - 1.0
    } else {
        aabb.top() <= WALL + 1.0 || aabb.bottom() >= world.size.y - WALL - 1.0
    };
    if !at_edge {
        return None;
    }
    let blocked = |point: ae::Vec2| {
        let probe = ae::Aabb::new(point, PROBE * 0.5);
        !body_clear(world, point, PROBE * 0.5, None)
            || zones.iter().any(|other| other.id != zone.id && other.aabb.strict_intersects(probe))
    };
    let mut seam = aabb;
    if side {
        let x = aabb.center().x;
        let mut top = aabb.top();
        while top - STEP >= 0.0 && !blocked(ae::Vec2::new(x, top - STEP * 0.5 - PROBE.y * 0.5)) {
            top -= STEP;
        }
        seam.min.y = top;
    } else {
        // Probe just inside the room: the edge itself is its bound.
        let y = aabb.center().y.clamp(PROBE.y * 1.5, world.size.y - PROBE.y * 1.5);
        let mut left = aabb.left();
        while left - STEP >= 0.0 && !blocked(ae::Vec2::new(left - STEP * 0.5 - PROBE.x * 0.5, y)) {
            left -= STEP;
        }
        let mut right = aabb.right();
        while right + STEP <= world.size.x && !blocked(ae::Vec2::new(right + STEP * 0.5 + PROBE.x * 0.5, y)) {
            right += STEP;
        }
        seam.min.x = left;
        seam.max.x = right;
    }
    (seam != aabb).then_some(seam)
}

/// The part of an exit's opening that the standing `gates` leave open: all of
/// it when none stands in it, `None` when one fills it. A gate that fills a
/// side opening from its foot up leaves the run above the gate.
pub fn open_beside_gates(opening: ae::Aabb, gates: &[ae::Aabb]) -> Option<ae::Aabb> {
    const SLACK: f32 = 1.0;
    let mut open = opening;
    // From the foot up: a gate that stands on another closes the run above it.
    let mut gates: Vec<&ae::Aabb> = gates.iter().collect();
    gates.sort_by(|a, b| b.bottom().total_cmp(&a.bottom()));
    for gate in gates {
        let across = gate.left() <= open.left() + SLACK && gate.right() >= open.right() - SLACK;
        if !across || gate.bottom() < open.bottom() - SLACK || gate.top() >= open.bottom() {
            continue;
        }
        if gate.top() <= open.top() + SLACK {
            return None;
        }
        if is_side_seam(opening) {
            open.max.y = gate.top();
        }
    }
    Some(open)
}

/// A side seam is a tall zone at the left or right of a room; a wide one is
/// a top or bottom seam.
fn is_side_seam(aabb: ae::Aabb) -> bool {
    aabb.bottom() - aabb.top() >= aabb.right() - aabb.left()
}

impl LoadingZone {
    pub fn is_side_exit(&self) -> bool {
        self.activation == LoadingZoneActivation::EdgeExit && is_side_seam(self.aabb)
    }
}

/// Preserve the distance of the feet above the path through a side exit.
/// The paths meet even when the two openings have different heights.
/// A vertical crossing preserves its horizontal offset, or its share of the
/// opening's width across a [`Boundary`](super::LoadingZonePresentation::Boundary). Use the nominal
/// arrival if the body cannot fit in the same passage on the other side.
pub fn edge_crossing_arrival(
    world: &ae::World,
    zones: &[LoadingZone],
    near: &LoadingZone,
    far: &LoadingZone,
    body: ae::Aabb,
) -> Option<ae::Vec2> {
    if near.activation != LoadingZoneActivation::EdgeExit
        || far.activation != LoadingZoneActivation::EdgeExit
        || is_side_seam(near.aabb) != is_side_seam(far.aabb)
    {
        return None;
    }
    let base = edge_arrival(world, far.aabb);
    let half = body.half_size();
    let at = if is_side_seam(near.aabb) {
        let height = (near.aabb.bottom() - body.bottom()).max(0.0);
        let feet = far.aabb.bottom() - height;
        // A high jump must not enter the passage above a dividing floor.
        if feet < far.aabb.top() && feet < edge_seam(far, zones, world)?.top() {
            return None;
        }
        // Where the scene goes on, the body is as far past this side as it is
        // past the side that it left, so what carries it keeps its place.
        let past = past_a_side(near, body.center());
        let y = (feet - half.y).max(half.y + SPAWN_MARGIN);
        if near.presentation == far.presentation {
            let x = match far.continuing_side(world.size.x) {
                Some(RoomSide::Left) => Some(past),
                Some(RoomSide::Right) => Some(world.size.x - past),
                None => None,
            };
            if let Some(at) = x.map(|x| ae::Vec2::new(x, y)).filter(|at| fits_across_a_side(world, *at, half)) {
                return Some(at);
            }
        }
        ae::Vec2::new(base.x, y)
    } else {
        let mut along = body.center().x - near.aabb.center().x;
        if near.presentation == super::LoadingZonePresentation::Boundary && near.presentation == far.presentation {
            along *= far.aabb.width() / near.aabb.width();
        }
        let margin = half.x + SPAWN_MARGIN;
        if world.size.x < 2.0 * margin { return None; }
        let x = (far.aabb.center().x + along).clamp(margin, world.size.x - margin);
        ae::Vec2::new(x, base.y)
    };
    body_clear(world, at, half, None).then_some(at)
}

/// Whether a body of `size` centred at `center` fits whole in `world`, as a
/// spawn point must. There is no search.
pub fn body_fits(world: &ae::World, center: ae::Vec2, size: ae::Vec2) -> bool {
    body_clear(world, center, size * 0.5, None)
}

/// Whether a body of `size` that walks through a door can stand with its
/// centre at `center`. This is [`body_fits`], but a one-way platform above the
/// middle of the body does not stop it: the body stands in front of a shelf.
pub fn body_walks_in(world: &ae::World, center: ae::Vec2, size: ae::Vec2) -> bool {
    clear_where(world, center, size * 0.5, None, -SPAWN_MARGIN,
        |block| !(matches!(block.kind, ae::BlockKind::OneWay) && block.aabb.top() < center.y))
}

pub fn spawn_near_body(
    world: &ae::World,
    reference: ae::Aabb,
    frame: ae::AccelerationFrame,
    shape: ae::BodySpawnShape,
    occupied: &[ae::Aabb],
) -> Option<ae::Vec2> {
    let project = |half: ae::Vec2| ae::Vec2::new(
        frame.side.abs().dot(half),
        frame.down.abs().dot(half),
    );
    let reference_half = project(reference.half_size());
    let body_half = project(shape.body_half);
    let align = reference_half - body_half;
    let candidates = [0.0, 32.0, 64.0, 128.0].into_iter().flat_map(|clearance| {
        let apart = reference_half + body_half + ae::Vec2::splat(SPAWN_MARGIN + clearance);
        [
        ae::Vec2::new(apart.x, align.y),
        ae::Vec2::new(-apart.x, align.y),
        ae::Vec2::new(apart.x, 0.0),
        ae::Vec2::new(-apart.x, 0.0),
        ae::Vec2::new(apart.x, -align.y),
        ae::Vec2::new(-apart.x, -align.y),
        ae::Vec2::new(align.x, -apart.y),
        ae::Vec2::new(-align.x, -apart.y),
        ae::Vec2::new(0.0, -apart.y),
        ae::Vec2::new(align.x, apart.y),
        ae::Vec2::new(-align.x, apart.y),
        ae::Vec2::new(0.0, apart.y),
        ae::Vec2::new(apart.x, -apart.y),
        ae::Vec2::new(-apart.x, -apart.y),
        ae::Vec2::new(apart.x, apart.y),
        ae::Vec2::new(-apart.x, apart.y),
        ]
    });
    candidates.map(|offset| reference.center() + frame.to_world(offset))
        .find(|at| {
            let body = ae::Aabb::new(*at, shape.body_half);
            !reference.strict_intersects(body)
                && !occupied.iter().any(|other| other.strict_intersects(body))
                && body_clear(world, *at, shape.terrain_half, shape.line_depth)
        })
}

/// Clamp an arrival to the room and find the nearest clear point on the search grid.
/// Search above and beside a blocked point.
pub fn validated_spawn(world: &ae::World, desired: ae::Vec2, body_size: ae::Vec2) -> Option<ae::Vec2> {
    let half = body_size * 0.5;
    let margin = half + ae::Vec2::splat(SPAWN_MARGIN);
    if !desired.is_finite() || !margin.cmple(world.size - margin).all() {
        return None;
    }
    let base = clamp_spawn_to_room(world, desired, half);
    if body_clear(world, base, half, None) {
        return Some(base);
    }

    const STEP: f32 = 8.0;
    let mut nearest: Option<(ae::Vec2, f32)> = None;
    for radius in 1..=96 {
        let reach = radius as f32 * STEP;
        // Clamping can add a closer boundary point in the next shell.
        let searched_reach = reach - STEP;
        if nearest.is_some_and(|(_, distance)| searched_reach * searched_reach > distance) {
            break;
        }
        // Each shell adds only its top and sides. A small vertical repair must
        // be considered before a distant horizontal gap.
        for y_step in (0..=radius).rev() {
            let first_x = if y_step == radius { 0 } else { radius };
            for x_step in first_x..=radius {
                let dx = x_step as f32 * STEP;
                for dx in [-dx, dx].into_iter().take(if x_step == 0 { 1 } else { 2 }) {
                    let candidate = clamp_spawn_to_room(world,
                        base + ae::Vec2::new(dx, -(y_step as f32) * STEP), half);
                    let distance = (candidate - base).length_squared();
                    if nearest.is_none_or(|(_, best)| distance < best)
                        && body_clear(world, candidate, half, None) {
                        nearest = Some((candidate, distance));
                    }
                }
            }
        }
    }
    nearest.map(|(point, _)| point)
}

fn clamp_spawn_to_room(world: &ae::World, pos: ae::Vec2, half: ae::Vec2) -> ae::Vec2 {
    ae::Vec2::new(
        pos.x
            .clamp(half.x + SPAWN_MARGIN, world.size.x - half.x - SPAWN_MARGIN),
        pos.y
            .clamp(half.y + SPAWN_MARGIN, world.size.y - half.y - SPAWN_MARGIN),
    )
}

/// How far past the side exit `near` a body's `center` is.
fn past_a_side(near: &LoadingZone, center: ae::Vec2) -> f32 {
    if near.aabb.center().x > center.x { near.aabb.left() - center.x } else { center.x - near.aabb.right() }.max(0.0)
}

/// The arrival `at` in a room `width` wide of a body that something carried
/// on while the room was prepared: as far past the side that it comes in by
/// as `center` is now past the exit `near` that it left by.
pub fn arrival_carried_on(near: &LoadingZone, width: f32, at: ae::Vec2, center: ae::Vec2) -> ae::Vec2 {
    let past = past_a_side(near, center);
    ae::Vec2::new(if at.x < width * 0.5 { past } else { width - past }, at.y)
}

/// Whether a body at `center` stands clear in `world`, when it may stand
/// across a side of the room: a part of it is still in the room next door.
fn fits_across_a_side(world: &ae::World, center: ae::Vec2, half: ae::Vec2) -> bool {
    clear_within(world, center, half, None, half.x + SPAWN_MARGIN)
}

/// Whether an edge arrival `at` in a room `width` wide is through a side exit
/// that the scene goes on through.
pub fn arrives_where_the_scene_goes_on(width: f32, zones: &[LoadingZone], at: ae::Vec2) -> bool {
    zones.iter().any(|zone| match zone.continuing_side(width) {
        Some(RoomSide::Left) => at.x <= EDGE_ARRIVAL_INSET,
        Some(RoomSide::Right) => at.x >= width - EDGE_ARRIVAL_INSET,
        None => false,
    })
}

/// The arrival `at` of a body that crosses where the scene goes on: `at`
/// itself, across a side of the room, when a [`LoadingZonePresentation::Continuous`]
/// exit stands at that side and the body is clear there.
///
/// [`LoadingZonePresentation::Continuous`]: super::LoadingZonePresentation::Continuous
pub fn arrival_across_a_side(world: &ae::World, zones: &[LoadingZone], at: ae::Vec2, body_size: ae::Vec2) -> Option<ae::Vec2> {
    let half = body_size * 0.5;
    let width = world.size.x;
    let side = if at.x < half.x + SPAWN_MARGIN {
        RoomSide::Left
    } else if at.x > width - half.x - SPAWN_MARGIN {
        RoomSide::Right
    } else {
        return None;
    };
    (zones.iter().any(|zone| zone.continuing_side(width) == Some(side)) && fits_across_a_side(world, at, half)).then_some(at)
}

fn body_clear(world: &ae::World, center: ae::Vec2, half: ae::Vec2, line_depth: Option<i8>) -> bool {
    clear_within(world, center, half, line_depth, -SPAWN_MARGIN)
}

/// How far a door can lie below the floor in front of it (px): a doorway that
/// the art draws a little low, or a kerb in front of it.
const DOOR_SILL: f32 = 16.0;

/// Where a body of `size` stands when it walks through a door that puts its
/// centre at `center`: there ([`body_walks_in`]), or on the floor that its feet
/// are in, when that floor is no more than [`DOOR_SILL`] higher.
pub fn walk_in_place(world: &ae::World, center: ae::Vec2, size: ae::Vec2) -> Option<ae::Vec2> {
    if body_walks_in(world, center, size) {
        return Some(center);
    }
    let body = ae::Aabb::new(center, size * 0.5);
    let floor = world
        .blocks
        .iter()
        .filter(|block| ae::collision_semantics::is_support_surface(block.kind) && body.strict_intersects(block.aabb))
        .map(|block| block.aabb.top())
        .filter(|top| *top >= body.bottom() - DOOR_SILL)
        .min_by(f32::total_cmp)?;
    let lifted = center + ae::Vec2::Y * (floor - body.bottom());
    body_walks_in(world, lifted, size).then_some(lifted)
}

/// Whether a body is clear of terrain, and no more than `outside` past the
/// edges of the room.
fn clear_within(world: &ae::World, center: ae::Vec2, half: ae::Vec2, line_depth: Option<i8>, outside: f32) -> bool {
    clear_where(world, center, half, line_depth, outside, |_| true)
}

/// [`clear_within`], with only the blocks that `counts` accepts.
fn clear_where(
    world: &ae::World,
    center: ae::Vec2,
    half: ae::Vec2,
    line_depth: Option<i8>,
    outside: f32,
    counts: impl Fn(&ae::Block) -> bool,
) -> bool {
    let body = ae::Aabb::new(center, (half - ae::Vec2::splat(RESTING_SLACK)).max(ae::Vec2::ZERO));
    if !ae::classify_safety_from_kinematics(
        center, ae::Vec2::ZERO, body, world, outside,
        |block| counts(block) && (ae::collision_semantics::is_support_surface(block.kind)
            || matches!(block.kind, ae::BlockKind::Hazard | ae::BlockKind::Rebound { .. })),
    ).is_safe() || ae::solid_lines::put_out_of_solid_lines(world, body).is_some() {
        return false;
    }
    !world.chains.near(body).into_iter().any(|chain| {
        chain.kind != ae::world::SurfaceKind::Solid && (0..chain.segment_count()).any(|index| {
            if line_depth.is_some_and(|depth| chain.segment_depth(index) != depth) {
                return false;
            }
            let (a, b) = chain.segment(index);
            if a == b {
                return false;
            }
            ae::cast::ray_aabb(a, b - a, body)
                .zip(ae::cast::ray_aabb(b, a - b, body))
                .is_some_and(|((enter, _), (back, _))| enter + back < 1.0)
        })
    })
}

#[cfg(test)]
mod spawn_tests {
    //! Spawn placement safety: clamping into the room and the spiral search that nudges a
    //! player out of a solid.
    use super::*;

    /// Two gates, one on the other, fill a side exit in either order.
    #[test]
    fn two_gates_that_together_fill_an_exit_close_it_in_either_order() {
        let gate = |top: f32, bottom: f32| ae::Aabb { min: ae::Vec2::new(0.0, top), max: ae::Vec2::new(16.0, bottom) };
        let (opening, low, high) = (gate(100.0, 200.0), gate(150.0, 200.0), gate(100.0, 150.0));
        assert_eq!(open_beside_gates(opening, &[low]).map(|open| open.bottom()), Some(150.0), "the run above the low gate");
        assert_eq!(open_beside_gates(opening, &[low, high]), None);
        assert_eq!(open_beside_gates(opening, &[high, low]), None);
    }

    fn world_with(blocks: Vec<ae::Block>) -> ae::World {
        ae::World::new(
            "test",
            ae::Vec2::new(400.0, 400.0),
            ae::Vec2::new(50.0, 50.0),
            blocks,
        )
    }

    fn solid_filter(b: &ae::Block) -> bool {
        matches!(b.kind, ae::BlockKind::Solid)
    }

    /// An open side above an edge exit's doorway is its seam, up to the
    /// terrain over it; a body that leaves high through it comes in as high
    /// above the far doorway.
    #[test]
    fn an_open_side_above_an_edge_exit_is_crossed_at_its_height() {
        let world = world_with(vec![
            ae::Block::solid("floor", ae::Vec2::new(0.0, 300.0), ae::Vec2::new(400.0, 400.0)),
            ae::Block::solid("overhang", ae::Vec2::new(300.0, 0.0), ae::Vec2::new(400.0, 80.0)),
        ]);
        let exit = LoadingZone {
            presentation: Default::default(),
            id: "east".into(),
            name: "east".into(),
            activation: LoadingZoneActivation::EdgeExit,
            aabb: ae::Aabb::new(ae::Vec2::new(392.0, 252.0), ae::Vec2::new(8.0, 48.0)),
        };
        let seam = edge_seam(&exit, std::slice::from_ref(&exit), &world).expect("the side is open above the doorway");
        assert_eq!(seam.bottom(), exit.aabb.bottom(), "the seam runs up from the doorway");
        assert!((seam.top() - 80.0).abs() <= 8.0, "the seam runs up to the overhang: {seam:?}");
        let body = ae::Aabb::new(ae::Vec2::new(390.0, 150.0 - PLAYER_HALF_H), ae::Vec2::new(PLAYER_HALF_W, PLAYER_HALF_H));
        let at = edge_crossing_arrival(&world, std::slice::from_ref(&exit), &exit, &exit, body).expect("the body fits as high on the far side");
        assert!((at.y + PLAYER_HALF_H - 150.0).abs() < 0.01, "feet at the crossing's height: {at:?}");
        // A top exit: the open run either side of it along the top edge.
        let up = LoadingZone {
            aabb: ae::Aabb::new(ae::Vec2::new(150.0, 4.0), ae::Vec2::new(40.0, 4.0)),
            ..exit.clone()
        };
        let world_up = world_with(vec![
            ae::Block::solid("floor", ae::Vec2::new(0.0, 300.0), ae::Vec2::new(400.0, 400.0)),
            ae::Block::solid("roof", ae::Vec2::new(260.0, 0.0), ae::Vec2::new(400.0, 40.0)),
        ]);
        let run = edge_seam(&up, std::slice::from_ref(&up), &world_up).expect("the top is open beside the doorway");
        assert!(run.left() <= 16.0 && (run.right() - 260.0).abs() <= 8.0, "the run spans the open top: {run:?}");
        let rising = ae::Aabb::new(ae::Vec2::new(60.0, 20.0), ae::Vec2::new(PLAYER_HALF_W, PLAYER_HALF_H));
        let at = edge_crossing_arrival(&world_up, std::slice::from_ref(&up), &up, &up, rising).expect("it fits");
        assert!((at.x - 60.0).abs() < 0.01, "as far beside the far doorway as the near one: {at:?}");
        let door = LoadingZone { activation: LoadingZoneActivation::Door, ..exit.clone() };
        assert!(edge_seam(&door, std::slice::from_ref(&door), &world).is_none(), "a door has no seam");
    }

    /// Where the scene goes on through a side, a body leaves when its center
    /// passes that side, and arrives as far past the other room's side: its
    /// feet and its place in the world do not jump, and it does not go back.
    #[test]
    fn a_body_keeps_its_place_where_the_scene_goes_on() {
        let world = world_with(vec![ae::Block::solid("floor", ae::Vec2::new(0.0, 300.0), ae::Vec2::new(400.0, 100.0))]);
        let exit = |name: &str, x| LoadingZone {
            presentation: crate::rooms::LoadingZonePresentation::Continuous,
            id: name.into(),
            name: name.into(),
            activation: LoadingZoneActivation::EdgeExit,
            aabb: ae::Aabb::new(ae::Vec2::new(x, 252.0), ae::Vec2::new(8.0, 48.0)),
        };
        let (west, east) = (exit("west", 8.0), exit("east", 392.0));
        let half = ae::Vec2::new(PLAYER_HALF_W, PLAYER_HALF_H);
        let standing = |x| ae::Aabb::new(ae::Vec2::new(x, 300.0 - PLAYER_HALF_H), half);
        let still = ae::Vec2::ZERO;
        assert!(!east.entered_by(400.0, standing(399.0), still), "its center is still in the room");
        assert!(east.entered_by(400.0, standing(405.0), still));
        let zones = [west.clone(), east.clone()];
        let at = edge_crossing_arrival(&world, &zones, &east, &west, standing(405.0)).unwrap();
        assert_eq!(at, ae::Vec2::new(5.0, 300.0 - PLAYER_HALF_H));
        assert_eq!(arrival_across_a_side(&world, &zones, at, half * 2.0), Some(at));
        assert!(!west.entered_by(400.0, standing(at.x), still), "it does not go back");
        let back = edge_crossing_arrival(&world, &zones, &west, &east, standing(-5.0)).unwrap();
        assert_eq!(back, ae::Vec2::new(395.0, 300.0 - PLAYER_HALF_H));
        assert_eq!(arrival_across_a_side(&world, &[], at, half * 2.0), None, "only such an exit lets a body stand across the side");
    }

    #[test]
    fn the_path_sets_the_crossing_height_and_a_second_path_stops_the_seam() {
        let world = world_with(vec![
            ae::Block::solid("shelf", ae::Vec2::new(0.0, 160.0), ae::Vec2::new(128.0, 32.0)),
            ae::Block::solid("floor", ae::Vec2::new(0.0, 320.0), ae::Vec2::new(400.0, 80.0)),
        ]);
        let exit = |name: &str, x, y, half| LoadingZone {
            presentation: Default::default(),
            id: name.into(),
            name: name.into(),
            activation: LoadingZoneActivation::EdgeExit,
            aabb: ae::Aabb::new(ae::Vec2::new(x, y), ae::Vec2::new(8.0, half)),
        };
        let near = exit("east", 392.0, 152.0, 48.0);
        let far = [exit("west", 8.0, 280.0, 40.0), exit("ridge", 8.0, 112.0, 48.0)];
        let cross = |height| edge_crossing_arrival(&world, &far, &near, &far[0],
            ae::Aabb::new(ae::Vec2::new(390.0, 200.0 - height - 14.0), ae::Vec2::new(10.0, 14.0)));
        for height in [0.0, 32.0, 96.0] {
            assert_eq!(cross(height).unwrap().y + 14.0, 320.0 - height);
        }
        assert!(cross(180.0).is_none());
    }

    #[test]
    fn door_arrival_sits_just_below_the_zone() {
        let zone = ae::Aabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(20.0, 40.0));
        let pos = door_arrival(zone);
        assert_eq!(pos.x, zone.center().x);
        assert_eq!(pos.y, zone.bottom() - PLAYER_HALF_H - SPAWN_MARGIN);
        assert!(pos.y < zone.bottom(), "arrival is above the doorway sill");
    }

    #[test]
    fn clamp_keeps_spawn_inside_the_room_margins() {
        let world = world_with(Vec::new());
        let half = ae::Vec2::new(14.0, 23.0);
        let clamped = clamp_spawn_to_room(&world, ae::Vec2::new(-100.0, 1000.0), half);
        assert!(clamped.x >= half.x + SPAWN_MARGIN);
        assert!(clamped.y >= half.y + SPAWN_MARGIN);
        assert!(clamped.x <= world.size.x - half.x - SPAWN_MARGIN);
        assert!(clamped.y <= world.size.y - half.y - SPAWN_MARGIN);
    }

    #[test]
    fn a_room_without_clear_space_refuses_the_arrival() {
        let world = world_with(vec![ae::Block::solid("wall", ae::Vec2::ZERO, ae::Vec2::splat(400.0))]);
        assert_eq!(validated_spawn(&world, world.spawn, ae::Vec2::splat(32.0)), None);
        assert_eq!(validated_spawn(&world, world.spawn, world.size), None);
    }

    /// A shelf at the height of the head does not close a door. A wall does,
    /// and so does a platform at the feet.
    #[test]
    fn a_body_walks_in_under_a_shelf() {
        let (center, size) = (ae::Vec2::new(200.0, 200.0), ae::Vec2::new(22.0, 78.0));
        let at = |block| body_walks_in(&world_with(vec![block]), center, size);
        let (corner, extent) = (ae::Vec2::new(190.0, 175.0), ae::Vec2::new(80.0, 16.0));
        assert!(at(ae::Block::one_way("shelf", corner, extent)));
        assert!(!body_fits(&world_with(vec![ae::Block::one_way("shelf", corner, extent)]), center, size));
        assert!(!at(ae::Block::solid("wall", corner, extent)));
        assert!(!at(ae::Block::one_way("step", ae::Vec2::new(190.0, 230.0), extent)));
    }

    /// A door drawn some pixels low puts the body on the floor in front of it.
    /// A floor higher than a sill is a wall.
    #[test]
    fn a_body_that_walks_in_stands_on_the_floor_at_the_door() {
        let size = ae::Vec2::new(22.0, 78.0);
        let floor = |top: f32| world_with(vec![ae::Block::solid("floor", ae::Vec2::new(0.0, top), ae::Vec2::new(400.0, 60.0))]);
        let center = ae::Vec2::new(200.0, 200.0);
        assert_eq!(walk_in_place(&floor(239.0), center, size), Some(center));
        assert_eq!(walk_in_place(&floor(230.0), center, size), Some(ae::Vec2::new(200.0, 191.0)));
        assert_eq!(walk_in_place(&floor(210.0), center, size), None);
    }

    #[test]
    fn validated_spawn_in_open_room_keeps_a_valid_point() {
        let world = world_with(Vec::new());
        let desired = ae::Vec2::new(200.0, 200.0);
        let got = validated_spawn(&world, desired, ae::Vec2::new(28.0, 46.0));
        assert_eq!(
            got, Some(desired),
            "an already-clear in-bounds spawn is unchanged"
        );
    }

    #[test]
    fn a_clamped_boundary_point_can_be_closer_than_the_first_clear_shell() {
        let world = world_with(vec![
            ae::Block::solid("floor", ae::Vec2::new(5.5, 98.0), ae::Vec2::new(394.5, 302.0)),
            ae::Block::solid("upper_wall", ae::Vec2::new(8.0, 0.0), ae::Vec2::new(392.0, 93.0)),
        ]);
        let size = ae::Vec2::splat(2.0);
        let desired = ae::Vec2::new(14.0, 100.0);
        let diagonal = desired + ae::Vec2::new(-8.0, -8.0);
        let boundary = ae::Vec2::new(4.0, 100.0);
        assert!(body_clear(&world, diagonal, size * 0.5, None));
        assert!(body_clear(&world, boundary, size * 0.5, None));
        assert!(boundary.distance_squared(desired) < diagonal.distance_squared(desired));
        assert_eq!(validated_spawn(&world, desired, size), Some(boundary));
    }

    #[test]
    fn a_floor_overlap_is_repaired_above_the_same_spawn_column() {
        let world = world_with(vec![ae::Block::solid("floor",
            ae::Vec2::new(100.0, 300.0), ae::Vec2::new(300.0, 100.0))]);
        let size = ae::Vec2::new(28.0, 46.0);
        let desired = ae::Vec2::new(160.0, 282.0);
        assert!(!body_clear(&world, desired, size * 0.5, None));
        let repaired = validated_spawn(&world, desired, size).unwrap();
        assert!(body_clear(&world, repaired, size * 0.5, None));
        assert_eq!(repaired.x, desired.x,
            "a nearby point above the floor is closer than its distant edge");
        assert!(repaired.y < desired.y);
    }

    #[test]
    fn validated_spawn_pushes_the_player_out_of_a_solid() {
        // Solid covering (100,100)..(200,200); desired is dead center.
        let block = ae::Block::solid(
            "wall",
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(100.0, 100.0),
        );
        let world = world_with(vec![block]);
        let player_size = ae::Vec2::new(28.0, 46.0);
        let half = player_size * 0.5;
        let got = validated_spawn(&world, ae::Vec2::new(150.0, 150.0), player_size).unwrap();
        let body = ae::Aabb::new(got, half);
        assert!(
            !world.body_overlaps_any(body, solid_filter),
            "validated spawn must not embed the player in a solid (got {got:?})",
        );
    }

    fn shape(size: ae::Vec2) -> ae::BodySpawnShape {
        ae::MotionModelSpec::AxisSwept(Default::default())
            .spawn_shape(size, ae::Vec2::Y)
    }

    #[test]
    fn a_nearby_body_avoids_existing_bodies_independent_of_their_order() {
        let world = world_with(Vec::new());
        let reference = ae::Aabb::new(ae::Vec2::splat(200.0), ae::Vec2::new(14.0, 23.0));
        let shape = shape(ae::Vec2::new(28.0, 46.0));
        let frame = ae::AccelerationFrame::new(ae::Vec2::Y);
        let first = spawn_near_body(&world, reference, frame, shape, &[]).unwrap();
        let occupied = ae::Aabb::new(first, shape.body_half);
        let far = ae::Aabb::new(ae::Vec2::splat(50.0), shape.body_half);
        let second = spawn_near_body(&world, reference, frame, shape, &[occupied, far]).unwrap();
        assert_ne!(first, second);
        let body = ae::Aabb::new(second, shape.body_half);
        assert!(!reference.strict_intersects(body));
        assert!(!occupied.strict_intersects(body));
        assert_eq!(Some(second), spawn_near_body(&world, reference, frame, shape, &[far, occupied]));
    }

    #[test]
    fn a_nearby_body_fits_beside_a_wall_and_avoids_hazards() {
        for block in [
            ae::Block::solid("wall", ae::Vec2::new(164.0, 0.0), ae::Vec2::new(100.0, 400.0)),
            ae::Block::hazard("hazard", ae::Vec2::new(164.0, 0.0), ae::Vec2::new(100.0, 400.0)),
        ] {
            let obstacle = block.aabb;
            let world = world_with(vec![block]);
            let reference = ae::Aabb::new(ae::Vec2::new(150.0, 200.0), ae::Vec2::new(14.0, 23.0));
            let shape = shape(ae::Vec2::new(28.0, 46.0));
            let at = spawn_near_body(&world, reference, ae::AccelerationFrame::new(ae::Vec2::Y), shape, &[]).unwrap();
            assert!(at.x < reference.center().x);
            assert!(!ae::Aabb::new(at, shape.terrain_half).strict_intersects(obstacle));
        }
    }

    #[test]
    fn a_nearby_spawn_can_clear_a_region_around_its_reference() {
        let denied = ae::Block::solid("denied-exit", ae::Vec2::splat(150.0), ae::Vec2::splat(100.0));
        let world = world_with(vec![denied.clone()]);
        let reference = ae::Aabb::new(ae::Vec2::splat(200.0), ae::Vec2::new(14.0, 23.0));
        let shape = shape(ae::Vec2::new(28.0, 46.0));
        let at = spawn_near_body(&world, reference, ae::AccelerationFrame::new(ae::Vec2::Y), shape, &[])
            .expect("space is clear beyond the denied region");
        assert!(!ae::Aabb::new(at, shape.body_half).strict_intersects(denied.aabb));
    }

    #[test]
    fn a_blocked_or_undersized_room_refuses_a_nearby_spawn() {
        let reference = ae::Aabb::new(ae::Vec2::splat(200.0), ae::Vec2::new(14.0, 23.0));
        let shape = shape(ae::Vec2::new(28.0, 46.0));
        let frame = ae::AccelerationFrame::new(ae::Vec2::Y);
        assert!(spawn_near_body(&world_with(Vec::new()), reference, frame, shape, &[]).is_some());
        let full = world_with(vec![ae::Block::solid("full", ae::Vec2::ZERO, ae::Vec2::splat(400.0))]);
        assert!(spawn_near_body(&full, reference, frame, shape, &[]).is_none());
        let tiny = ae::World::new("tiny", ae::Vec2::splat(20.0), ae::Vec2::splat(10.0), Vec::new());
        assert!(spawn_near_body(&tiny, reference, frame, shape, &[]).is_none());
    }

    #[test]
    fn nearby_spawns_clear_lines_and_turned_solids() {
        let reference = ae::Aabb::new(ae::Vec2::splat(200.0), ae::Vec2::new(14.0, 23.0));
        let shape = shape(ae::Vec2::new(28.0, 46.0));
        let frame = ae::AccelerationFrame::new(ae::Vec2::Y);
        let first = spawn_near_body(&world_with(Vec::new()), reference, frame, shape, &[]).unwrap();
        let line = ae::SurfaceChain::open("line", vec![first - ae::Vec2::Y * 100.0, first + ae::Vec2::Y * 100.0]);
        let solid = ae::SurfaceChain::solid("diamond", vec![
            first - ae::Vec2::Y * 30.0,
            first + ae::Vec2::X * 30.0,
            first + ae::Vec2::Y * 30.0,
            first - ae::Vec2::X * 30.0,
        ]);
        for chain in [line, solid] {
            let world = world_with(Vec::new()).with_chains(vec![chain]);
            let at = spawn_near_body(&world, reference, frame, shape, &[]).unwrap();
            assert_ne!(at, first);
            let body = ae::Aabb::new(at, shape.terrain_half);
            assert!(body.max.x <= first.x || body.min.x >= first.x);
            assert!(ae::solid_lines::put_out_of_solid_lines(&world, body).is_none());
        }
    }

    #[test]
    fn a_surface_riders_contact_circle_also_needs_clearance() {
        let world = world_with(vec![
            ae::Block::solid("left", ae::Vec2::ZERO, ae::Vec2::new(180.0, 400.0)),
            ae::Block::solid("right", ae::Vec2::new(220.0, 0.0), ae::Vec2::new(180.0, 400.0)),
        ]);
        let reference = ae::Aabb::new(ae::Vec2::splat(200.0), ae::Vec2::new(10.0, 30.0));
        let size = ae::Vec2::new(20.0, 60.0);
        let frame = ae::AccelerationFrame::new(ae::Vec2::Y);
        assert!(spawn_near_body(&world, reference, frame, shape(size), &[]).is_some());
        let rider = ae::MotionModelSpec::SurfaceMomentum(Default::default()).spawn_shape(size, ae::Vec2::Y);
        assert!(spawn_near_body(&world, reference, frame, rider, &[]).is_none());
    }

    #[test]
    fn nearby_placement_follows_the_reference_frame() {
        let world = world_with(Vec::new());
        let center = ae::Vec2::splat(200.0);
        let rotate = |p: ae::Vec2| center + ae::Vec2::new(-(p - center).y, (p - center).x);
        let reference = ae::Aabb::new(ae::Vec2::new(180.0, 230.0), ae::Vec2::new(12.0, 30.0));
        let original = shape(ae::Vec2::new(28.0, 46.0));
        let first = spawn_near_body(&world, reference, ae::AccelerationFrame::new(ae::Vec2::Y), original, &[]).unwrap();
        let rotated = ae::BodySpawnShape {
            body_half: ae::Vec2::new(original.body_half.y, original.body_half.x),
            terrain_half: ae::Vec2::new(original.terrain_half.y, original.terrain_half.x),
            line_depth: original.line_depth,
        };
        let reference = ae::Aabb::new(rotate(reference.center()), ae::Vec2::new(30.0, 12.0));
        let at = spawn_near_body(&world, reference, ae::AccelerationFrame::new(-ae::Vec2::X), rotated, &[]).unwrap();
        assert_eq!(at, rotate(first));
        let at = spawn_near_body(&world, reference, ae::AccelerationFrame::new(ae::Vec2::ONE), rotated, &[]).unwrap();
        assert!(!reference.strict_intersects(ae::Aabb::new(at, rotated.body_half)));
    }

    #[test]
    fn block_kind_label_is_nonempty() {
        assert!(!block_kind_label(ae::BlockKind::Solid).is_empty());
    }
}
