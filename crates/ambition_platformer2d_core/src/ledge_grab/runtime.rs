//! Ledge-grab runtime: probing for a grabbable ledge, ticking the active
//! climb/roll/getup clusters, grab classification, and the launch-boost math.

use super::*;
use crate::geometry::{Aabb, AabbExt};

fn launch_away_from_feet(
    frame: crate::MotionFrame,
    tuning: AxisSweptParams,
    platform_side_axis: f32,
    platform_speed: f32,
) -> Vec2 {
    frame.side() * (platform_side_axis * platform_speed)
        - frame.down() * tuning.locomotion.jump_speed
}

fn point_from_frame_coords(frame: crate::AccelerationFrame, side: f32, down: f32) -> Vec2 {
    frame.side * side + frame.down * down
}

fn half_along_axis(half: Vec2, axis: Vec2) -> f32 {
    half.x * axis.x.abs() + half.y * axis.y.abs()
}

/// A ledge hang needs a single frame of reference for the body and its anchor.
pub(crate) fn hang_straddles_an_aperture(
    body: Aabb,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> bool {
    admission.is_some_and(|admission| {
        admission.links.iter().any(|link| {
            let aperture = &link.enter;
            let distance = (body.center() - aperture.frame.origin).dot(aperture.frame.normal);
            distance.abs() < half_along_axis(body.half_size(), aperture.frame.normal)
                && crate::frame::thread::reaches_through(&crate::CombatVolume::Aabb(body), aperture)
        })
    })
}

fn inside_world_bounds(center: Vec2, half: Vec2, world: &World) -> bool {
    center.x - half.x >= 0.0
        && center.y - half.y >= 0.0
        && center.x + half.x <= world.size.x
        && center.y + half.y <= world.size.y
}

/// How much slack the latch-matching below allows between a stored contact and
/// the contact this block WOULD produce. One discrete tick of platform travel
/// plus the probe's own `-1.0`/`-4.0` face offsets already put the two several
/// pixels apart, so the tolerance is the matcher's, not a fudge factor.
const LEDGE_LATCH_TOL: f32 = 8.0;

/// Is `contact` the ledge of THIS block, under this frame?
///
/// Same file, same constants, one place to change.
///
/// The final range test rejects a block that merely shares a lip coordinate
/// with the real one — the climb target must be inboard of THIS block.
pub fn ledge_contact_is_on_block(
    contact: LedgeContact,
    body_size: Vec2,
    block: Aabb,
    gravity_dir: Vec2,
) -> bool {
    if contact.wall_normal_x.abs() < 0.5 {
        return false;
    }
    let frame = crate::AccelerationFrame::new(gravity_dir);
    let half = body_size * 0.5;
    let side_normal = contact.wall_normal_x.signum();
    let block_half = block.half_size();
    let block_center = block.center();
    let block_side = block_center.dot(frame.side);
    let block_down = block_center.dot(frame.down);
    let block_side_half = half_along_axis(block_half, frame.side);
    let block_down_half = half_along_axis(block_half, frame.down);
    let lip_down = block_down - block_down_half;
    let wall_side = block_side + side_normal * block_side_half;

    // The inverses of `hang_center` and `climb_target` in the probe above.
    let expected_anchor_side = wall_side + side_normal * (half.x - super::LEDGE_HANG_OVERLAP);
    let expected_anchor_down = lip_down + half.y - 4.0;
    let expected_climb_side = wall_side - side_normal * (half.x + 4.0);
    let expected_climb_down = lip_down - half.y - 1.0;

    let anchor_side = contact.anchor.dot(frame.side);
    let anchor_down = contact.anchor.dot(frame.down);
    let climb_side = contact.climb_target.dot(frame.side);
    let climb_down = contact.climb_target.dot(frame.down);

    if (anchor_side - expected_anchor_side).abs() > LEDGE_LATCH_TOL
        || (anchor_down - expected_anchor_down).abs() > LEDGE_LATCH_TOL
        || (climb_side - expected_climb_side).abs() > LEDGE_LATCH_TOL
        || (climb_down - expected_climb_down).abs() > LEDGE_LATCH_TOL
    {
        return false;
    }

    climb_side >= block_side - block_side_half - half.x - 12.0
        && climb_side <= block_side + block_side_half + half.x + 12.0
}

/// What a moving solid does to a body hanging on its ledge this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LedgeCarry {
    /// Nothing is carrying this hang — no moving solid owns the latched ledge.
    /// The overwhelmingly common case, including every static ledge.
    Stay,
    /// Ride the solid by this displacement.
    Carry(Vec2),
    /// The carry would push the body into a DIFFERENT solid, so the hang breaks
    /// instead of the body being shoved through a wall (#126).
    KnockOff,
}

/// The one contact rule for a ledge hang on moving geometry, phrased exactly
/// like the grounded ride: *a body attached to a moving solid is carried by that
/// solid's [`crate::world::Block::velocity`].* Static geometry carries `ZERO`, so
/// a hang on an ordinary wall is the degenerate case rather than a separate road.
///
/// Reading `Block::velocity` off the collision world instead removes the parameter, and with it the
/// reason the rule could only run on one body.
///
/// the carrier is excluded from the wall test by IDENTITY, not by kind. The
/// old site passed the *base* world, relying on the platform being composited in
/// separately; that is an accident of composition order, and it would have
/// started knocking every rider off the first time a moving solid was authored
/// into the base. The block we are latched to is the one block that cannot be
/// the wall we are carried into.
pub fn ledge_carry_for_frame(
    world: &World,
    contact: LedgeContact,
    body_aabb: Aabb,
    body_size: Vec2,
    gravity_dir: Vec2,
    max_tilt_deg: f32,
) -> LedgeCarry {
    // Only a MOVING solid can carry anything, and the zero-velocity test is a
    // cheap `Vec2` compare that skips the matcher for every static block — which
    // in a room with no moving platforms is all of them.
    let Some(carrier) = world.blocks.iter().find(|block| {
        block.velocity != Vec2::ZERO
            && ledge_surface_kind(block.kind)
            && (ledge_contact_is_on_block(contact, body_size, block.aabb, gravity_dir)
                // The solid advanced before the body simulation, so a contact
                // stored last tick still describes where it WAS. Matching both
                // poses keeps the hang glued across the advance instead of
                // losing it in the one frame between the two.
                || ledge_contact_is_on_block(
                    contact,
                    body_size,
                    block.aabb.translated(-block.velocity),
                    gravity_dir,
                ))
    }) else {
        return line_ledge_carry(world, contact, body_aabb, body_size, gravity_dir, max_tilt_deg);
    };

    let delta = carrier.velocity;
    let carried = body_aabb.translated(delta);
    // `Solid` only, exactly as before: a one-way is not a wall you can be shoved
    // through, and a `BlinkWall` is what a moving platform itself is composited
    // as — widening this would have one platform knock riders off another.
    let into_wall = world.blocks.iter().any(|block| {
        !std::ptr::eq(block, carrier)
            && matches!(block.kind, BlockKind::Solid)
            && carried.strict_intersects(block.aabb)
    });
    if into_wall {
        LedgeCarry::KnockOff
    } else {
        LedgeCarry::Carry(delta)
    }
}

/// [`ledge_carry_for_frame`] for a hang on the end of a moving one-way line
/// ([`chain_ledges`]): the line carries the body as it carries its lip (its
/// move and its turn), and a lip that tilts past
/// [`super::LEDGE_TILT_LIMIT_DEG`] lets the body fall (a hang on a ledge that
/// is no longer a ledge).
fn line_ledge_carry(
    world: &World,
    contact: LedgeContact,
    body_aabb: Aabb,
    body_size: Vec2,
    gravity_dir: Vec2,
    max_tilt_deg: f32,
) -> LedgeCarry {
    let frame = crate::AccelerationFrame::new(gravity_dir);
    let lip = Ledge::lip_of(contact, body_size * 0.5, frame);
    let side_normal = contact.wall_normal_x.signum();
    let carrier = chain_ledges(world, frame).find(|(ci, end, ledge)| {
        let chain = &world.chains[*ci];
        // The line moved before the bodies: its lip was where that end of the
        // line began the tick, and a stored contact describes where it was.
        let before = if *end == 0 { chain.segment_before(0).0 } else { chain.segment_before(end - 1).1 };
        chain.moves()
            && ledge.side_normal == side_normal
            && (ledge.lip.distance(lip) <= LEDGE_LATCH_TOL || before.distance(lip) <= LEDGE_LATCH_TOL)
    });
    let Some((ci, _, ledge)) = carrier else {
        return LedgeCarry::Stay;
    };
    if !ledge.grabbable(frame, max_tilt_deg) {
        return LedgeCarry::KnockOff;
    }
    let delta = world.chains[ci].carried(lip) - lip;
    let carried = body_aabb.translated(delta);
    let into_wall = world
        .blocks
        .iter()
        .any(|block| matches!(block.kind, BlockKind::Solid) && carried.strict_intersects(block.aabb));
    if into_wall {
        LedgeCarry::KnockOff
    } else {
        LedgeCarry::Carry(delta)
    }
}

/// A LEDGE a body can hang from: the LIP (the end of a standing surface, by
/// a drop), the way that surface goes in from the lip (`inward`, a unit
/// vector along it), and the side face the body hangs on: `side_normal` is
/// `+1` when the face looks toward the body frame's `+side` (the body hangs
/// on that side of the lip).
///
/// ONE RULE FOR EVERY LEDGE. A block's top corner is a ledge whose surface
/// is level ([`Ledge::of_block`]); the end of a one-way line is one whose
/// surface tilts as the line does ([`chain_ledges`]). A ledge whose surface
/// tilts more than [`super::LEDGE_TILT_LIMIT_DEG`] from level is no ledge: a
/// body does not catch it, and a body that hangs on it as it tilts past the
/// limit falls off ([`ledge_carry_for_frame`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub lip: Vec2,
    pub inward: Vec2,
    pub side_normal: f32,
}

impl Ledge {
    /// The top corner of `block` on its `side_normal` face, in `frame`.
    pub fn of_block(block: Aabb, side_normal: f32, frame: crate::AccelerationFrame) -> Self {
        let side = side_normal.signum();
        let block_half = block.half_size();
        let block_center = block.center();
        let wall_side = block_center.dot(frame.side) + side * half_along_axis(block_half, frame.side);
        let lip_down = block_center.dot(frame.down) - half_along_axis(block_half, frame.down);
        Self { lip: point_from_frame_coords(frame, wall_side, lip_down), inward: frame.side * -side, side_normal: side }
    }

    /// How far its surface tilts from level in `frame`, in degrees.
    pub fn tilt_deg(&self, frame: crate::AccelerationFrame) -> f32 {
        self.inward.dot(frame.down).abs().atan2(self.inward.dot(frame.side).abs()).to_degrees()
    }

    /// It is level enough to hang from.
    pub fn grabbable(&self, frame: crate::AccelerationFrame, max_tilt_deg: f32) -> bool {
        self.tilt_deg(frame) <= max_tilt_deg
    }

    /// The height (as a coordinate along `frame.down`) of its surface at
    /// `side` (a coordinate along `frame.side`) on the surface's side of the
    /// lip.
    fn surface_down_at(&self, side: f32, frame: crate::AccelerationFrame) -> f32 {
        let across = self.inward.dot(frame.side);
        let lip_side = self.lip.dot(frame.side);
        let slope = if across.abs() > 1.0e-6 { self.inward.dot(frame.down) / across } else { 0.0 };
        self.lip.dot(frame.down) + slope * (side - lip_side)
    }

    /// Where a body of half size `half` (in its frame) stands on the
    /// surface `offset` in from the lip: its centre, the highest point of the
    /// surface under its feet plus `lift`.
    fn standing_centre(&self, half: Vec2, offset: f32, lift: f32, frame: crate::AccelerationFrame) -> Vec2 {
        let side = self.lip.dot(frame.side) - self.side_normal * offset;
        let feet_down = self
            .surface_down_at(side - half.x, frame)
            .min(self.surface_down_at(side + half.x, frame));
        point_from_frame_coords(frame, side, feet_down - half.y - lift)
    }

    /// Where a body of half size `half` hangs from it: its side against the
    /// face, its head at the lip.
    fn hang_centre(&self, half: Vec2, frame: crate::AccelerationFrame) -> Vec2 {
        point_from_frame_coords(
            frame,
            self.lip.dot(frame.side) + self.side_normal * (half.x - super::LEDGE_HANG_OVERLAP),
            self.lip.dot(frame.down) + half.y - 4.0,
        )
    }

    /// The lip a contact was made on, from where it hangs a body of `half`
    /// (the inverse of [`Self::hang_centre`]).
    #[cfg(test)]
    pub(crate) fn lip_of_for_tests(contact: LedgeContact, half: Vec2, gravity_dir: Vec2) -> Vec2 {
        Self::lip_of(contact, half, crate::AccelerationFrame::new(gravity_dir))
    }

    fn lip_of(contact: LedgeContact, half: Vec2, frame: crate::AccelerationFrame) -> Vec2 {
        let side = contact.wall_normal_x.signum();
        point_from_frame_coords(
            frame,
            contact.anchor.dot(frame.side) - side * (half.x - super::LEDGE_HANG_OVERLAP),
            contact.anchor.dot(frame.down) - half.y + 4.0,
        )
    }
}

/// The ledges at the free ends of the world's one-way lines (its open
/// `Ground` chains), in `frame`: `(chain, the end's point index, ledge)`. An
/// end is a ledge where the line is a floor (its top faces away from the
/// feet) and no other line goes on from it.
pub fn chain_ledges(
    world: &World,
    frame: crate::AccelerationFrame,
) -> impl Iterator<Item = (usize, usize, Ledge)> + '_ {
    chain_ledges_in(world, frame, None)
}

fn chain_ledges_in(
    world: &World,
    frame: crate::AccelerationFrame,
    region: Option<Aabb>,
) -> impl Iterator<Item = (usize, usize, Ledge)> + '_ {
    let up = -frame.down;
    let all = region.is_none().then(|| world.chains.iter().enumerate());
    let nearby = region.map(|region| world.chains.indexed_near(region));
    all.into_iter().flatten().chain(nearby.into_iter().flatten()).flat_map(move |(ci, chain)| {
        let usable = !chain.closed
            && chain.points.len() >= 2
            && chain.junctions.is_empty()
            && chain.depth_lanes.is_empty()
            && matches!(chain.kind, crate::world::SurfaceKind::Ground);
        let last = chain.points.len().saturating_sub(1);
        [(0usize, 1usize), (last, last.saturating_sub(1))]
            .into_iter()
            .filter(move |_| usable)
            .filter_map(move |(end, next)| {
                let (lip, toward) = (chain.points[end], chain.points[next]);
                if region.is_some_and(|region| lip.cmplt(region.min).any() || lip.cmpgt(region.max).any()) {
                    return None;
                }
                let inward = (toward - lip).try_normalize()?;
                // The segment's top faces away from the feet: a floor.
                let (a, b) = if end == 0 { (lip, toward) } else { (toward, lip) };
                let t = b - a;
                let normal = Vec2::new(t.y, -t.x);
                if normal.dot(up) <= 0.0 {
                    return None;
                }
                let across = inward.dot(frame.side);
                if across.abs() < 1.0e-4 {
                    return None;
                }
                // No other line goes on from this end.
                let join = Aabb::new(lip, Vec2::splat(LEDGE_JOIN_TOL));
                let joined = world.chains.near(join).into_iter().any(|other| {
                    !std::ptr::eq(other, chain) && other.points.iter().any(|p| p.distance(lip) <= LEDGE_JOIN_TOL)
                });
                (!joined).then_some((ci, end, Ledge { lip, inward, side_normal: -across.signum() }))
            })
    })
}

/// How near another line's point must be to a line's end for the two to be
/// one surface (the end is not a ledge).
const LEDGE_JOIN_TOL: f32 = 2.0;

/// Probe for a ledge the controlled body can grab: a support surface's lip
/// (a block that is `Solid`, `BlinkWall` or `OneWay`; or the free end of a
/// one-way line, [`chain_ledges`]) whose surface is level within
/// [`super::LEDGE_TILT_LIMIT_DEG`], within a shoulder-height band of the
/// body's head, on the side the body reaches toward. If found, returns the
/// snap anchor and the climb target.
///
/// `wall_normal_x` is historical naming: it is now the side-face normal expressed
/// in the controlled body's local side axis (`+1` = platform on local-left,
/// `-1` = platform on local-right). The public wrapper below keeps the old
/// down-gravity signature for tests and legacy callers.
pub fn probe_ledge_grab_in_frame(
    player_pos: Vec2,
    player_size: Vec2,
    wall_normal_x: f32,
    world: &World,
    gravity_dir: Vec2,
    reach: LedgeReach,
) -> Option<LedgeContact> {
    probe_ledge(player_pos, player_size, wall_normal_x, world, gravity_dir, reach, true)
}

/// [`probe_ledge_grab_in_frame`]; `hangs` says that the body will hang there,
/// so its place under the lip must be clear too.
fn probe_ledge(
    player_pos: Vec2,
    player_size: Vec2,
    wall_normal_x: f32,
    world: &World,
    gravity_dir: Vec2,
    reach: LedgeReach,
    hangs: bool,
) -> Option<LedgeContact> {
    // AMBITION_REVIEW(discrete_ok): CC2 §3.3 ledge audit — this probe fires
    // OFF a resolved wall contact (`wall_normal_x`, a Class-A kernel output;
    // the body is already clung/resting against the wall this frame), not off a
    // path-dependent trigger overlap. There is no endpoint sample a fast body
    // could tunnel: you cannot reach the probe without the swept resolve first
    // planting you on the wall. Swept by construction; nothing to convert.
    if wall_normal_x.abs() < 0.5 {
        return None;
    }
    let side_normal = wall_normal_x.signum();
    let frame = crate::AccelerationFrame::new(gravity_dir);
    let band = Vec2::new(reach.horizontal, (reach.up + reach.down) * 0.5);
    let offset = Vec2::new(-side_normal * player_size.x * 0.5, (reach.down - reach.up - player_size.y) * 0.5);
    let region = Aabb::new(player_pos + frame.to_world(offset), frame.to_world_half(band) + Vec2::ONE);
    // A block's lip is a corner of its bounds in the local frame. Under
    // oblique gravity that corner can lie outside the block's world bounds.
    let cardinal = frame.down.x == 0.0 || frame.down.y == 0.0;
    let all_blocks = (!cardinal).then(|| world.blocks.iter());
    let nearby_blocks = cardinal.then(|| world.blocks.near(region));
    let block_ledges = all_blocks.into_iter().flatten().chain(nearby_blocks.into_iter().flatten())
        .filter(|block| ledge_surface_kind(block.kind))
        .map(|block| (Ledge::of_block(block.aabb, side_normal, frame), Some(block)));
    let line_ledges = chain_ledges_in(world, frame, Some(region))
        .filter(|(_, _, ledge)| ledge.side_normal == side_normal)
        .map(|(_, _, ledge)| (ledge, None));

    let head_down = player_pos.dot(frame.down) - player_size.y * 0.5;
    let mut best: Option<(LedgeContact, f32)> = None;
    for (ledge, block) in block_ledges.chain(line_ledges) {
        let Some(candidate) = ledge_contact_at(player_pos, player_size, ledge, block, world, frame, reach, hangs) else {
            continue;
        };
        let distance = (ledge.lip.dot(frame.down) - head_down).abs();
        if best.is_none_or(|(_, known)| distance < known) {
            best = Some((candidate, distance));
        }
    }
    best.map(|(contact, _)| contact)
}

/// The contact of a body at `player_pos` with `ledge`, if it can grab it:
/// the ledge is level enough, its lip is in the body's reach, the body's
/// reaching side is at its face, and the places the body hangs and stands
/// are clear of every support surface but `block` (the ledge's own).
fn ledge_contact_at(
    player_pos: Vec2,
    player_size: Vec2,
    ledge: Ledge,
    block: Option<&crate::world::Block>,
    world: &World,
    frame: crate::AccelerationFrame,
    reach: LedgeReach,
    hangs: bool,
) -> Option<LedgeContact> {
    let half = player_size * 0.5;
    let player_side = player_pos.dot(frame.side);
    let head_down = player_pos.dot(frame.down) - half.y;
    let lip_down = ledge.lip.dot(frame.down);
    // Window where the lip must sit. Under normal gravity this is the old
    // world-Y top-face / head-Y band.
    if lip_down < head_down - reach.up || lip_down > head_down + reach.down {
        return None;
    }
    // The body's side that reaches toward the face. side_normal = +1 means
    // the face looks toward local-right, so the body reaches with its
    // local-left side.
    let cling_side = player_side - ledge.side_normal * half.x;
    if (ledge.lip.dot(frame.side) - cling_side).abs() > reach.horizontal {
        return None;
    }
    if !ledge.grabbable(frame, reach.max_tilt_deg) {
        return None;
    }
    let half_world = frame.to_world_half(half);
    let others = |b: &crate::world::Block| ledge_clearance_blocker_kind(b.kind) && block.is_none_or(|own| !std::ptr::eq(b, own));
    // The space over the surface (away from the feet) must be clear.
    let probe_center = ledge.standing_centre(half, half.x - 1.0, 1.0, frame);
    if !inside_world_bounds(probe_center, half_world, world) {
        return None;
    }
    if world.body_overlaps_any(Aabb::new(probe_center, half_world - Vec2::new(2.0, 2.0)), others) {
        return None;
    }
    let hang_center = ledge.hang_centre(half, frame);
    if hangs && world.body_overlaps_any(Aabb::new(hang_center, half_world - Vec2::new(2.0, 2.0)), others) {
        return None;
    }
    Some(LedgeContact {
        wall_normal_x: ledge.side_normal,
        anchor: hang_center,
        climb_target: ledge.standing_centre(half, half.x + 4.0, 1.0, frame),
    })
}

/// If the player is currently hanging/climbing, advance that state and return
/// true to indicate that the normal movement integrator should not run this
/// frame. Frame-explicit: the caller supplies the environment-resolved frame.
/// `axis_state` is the axis policy's model-private maneuver state — the hang
/// itself (`ledge_grab`), the wall engagement flags, and the invuln roll
/// timer all live there; the shared clusters keep only contact facts and the
/// re-grab cooldown.
pub fn tick_active_ledge_grab_clusters_in_frame(
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    axis_state: &mut crate::movement::AxisManeuverState,
    input: InputState,
    dt: f32,
    frame: crate::MotionFrame,
    tuning: AxisSweptParams,
    events: &mut crate::movement::FrameEvents,
) -> bool {
    let Some(mut state) = axis_state.ledge_grab else {
        return false;
    };
    if !clusters.abilities.abilities.ledge_grab {
        axis_state.ledge_grab = None;
        return false;
    }

    // The hang's first tick: the catch held, so it is paid for.
    if state.elapsed == 0.0 && dt > 0.0 {
        grant_the_catch(clusters, axis_state, &tuning);
    }
    let settling = tuning.abilities.ledge.settle_time - state.elapsed;
    state.elapsed += dt;
    if !state.climbing {
        state.offset *= if settling > dt { 1.0 - dt / settling } else { 0.0 };
    }
    let facing = clusters.kinematics.material.project_facing(into_platform_axis(state.contact), frame.side());
    if facing != 0.0 {
        clusters.kinematics.facing = facing;
    }

    // ⭐ THE HANG IS ON A CLOCK. Checked BEFORE the getup branch so a body that
    // has already committed to a climb, roll or getup attack finishes it — the
    // limit ends a HANG, and cancelling an animation mid-way would read as the
    // ledge eating an input the player already spent.
    //
    // The body is dropped exactly as `want_drop` drops it, cooldown and all: the
    // genre forces you OFF the ledge, it does not put you on the stage, and a
    // drop that did not arm the re-grab lockout would re-latch on the next frame
    // and the limit would do nothing at all.
    let hang_limit = tuning.abilities.ledge.hang_limit;
    if !state.climbing && hang_limit > 0.0 && state.elapsed >= hang_limit {
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        axis_state.ledge_grab = None;
        let_go_of(clusters, state.contact, tuning.abilities.ledge, frame);
        events.operations.push(MovementOp::LedgeDrop);
        return true;
    }

    if state.climbing {
        state.climb_elapsed += dt;
        let progress = state.getup_progress(&tuning);
        let reach = LedgeReach::of_rules(tuning.abilities.ledge, clusters.kinematics.material);
        clusters.kinematics.pos = getup_position(state, progress, frame.down(), reach);
        clusters.kinematics.vel = Vec2::ZERO;
        clusters.ground.on_ground = false;
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;

        if progress >= 1.0 {
            clusters.kinematics.pos = getup_end_position(state, frame.down(), reach);
            // Carry HORIZONTAL momentum into exit; drop the Y so the
            // player doesn't relaunch off the platform they just stood
            // on. (Ledge-jump path keeps Y because that's a hop.)
            let boost = ledge_boost_for_state_in_frame(state, frame, &tuning);
            clusters.kinematics.vel = boost - frame.down() * boost.dot(frame.down());
            if state.getup_kind == LedgeGetupKind::Vault {
                clusters.kinematics.vel = vault_exit_velocity(state, input, frame, &tuning);
            }
            clusters.ground.on_ground = true;
            axis_state.wall_hold = crate::WallHold::None;
            clusters.wall.on_wall = false;
            axis_state.ledge_grab = None;
            events.operations.push(MovementOp::LedgeClimbFinish);
        } else {
            axis_state.ledge_grab = Some(state);
        }
        return true;
    }

    // Player-frame "descend": "up" = away from the feet (climb up the ledge),
    // "down" = toward the feet (drop). Gravity- + input-mode-relative via the
    // resolved stick `y`.
    let local_stick = input.local_axis();
    let rules = tuning.abilities.ledge;
    let deadzone = rules.getup_deadzone;
    let input_up = local_stick.y < -deadzone;
    let input_down = local_stick.y > deadzone;
    let input_into_platform = local_stick.x * into_platform_axis(state.contact) > deadzone;
    let input_away_from_platform = local_stick.x * away_from_platform_axis(state.contact) > deadzone;
    let climb_unlocked = state.elapsed >= rules.act_delay;
    // A press before the hang answers is kept, not eaten. The jump's own
    // buffer keeps a jump, also one pressed just before the catch.
    if !climb_unlocked {
        if input.shield_held && clusters.abilities.abilities.shield {
            state.queued = Some(LedgeGetupKind::Roll);
        } else if input.attack_pressed {
            state.queued = Some(LedgeGetupKind::Attack);
        }
    }
    let jump = input.jump_pressed() || axis_state.buffer_jump > 0.0;

    let want_roll = climb_unlocked
        && clusters.abilities.abilities.shield
        && (input.shield_held || state.queued == Some(LedgeGetupKind::Roll));
    let want_ledge_release =
        climb_unlocked && !want_roll && jump && input_away_from_platform;
    let want_ledge_jump =
        climb_unlocked && !want_roll && !want_ledge_release && jump;
    let want_getup_attack = climb_unlocked
        && !want_roll
        && !want_ledge_release
        && !want_ledge_jump
        && (input.attack_pressed || state.queued == Some(LedgeGetupKind::Attack));
    let toward = rules.climb_on_toward && state.elapsed >= rules.toward_delay && input_into_platform;
    let want_climb = !want_roll
        && !want_ledge_release
        && !want_ledge_jump
        && !want_getup_attack
        && (climb_unlocked && (input_up || input.interact_pressed)
            || toward
            // A direct mantle climbs with no input, unless the stick asks to drop.
            || (climb_unlocked && rules.mantle && !input_down && !input_away_from_platform));
    let want_drop = !want_roll
        && !want_ledge_jump
        && !want_getup_attack
        && (input_down || (input_away_from_platform && !want_ledge_release));

    if want_roll {
        state.climbing = true;
        state.getup_kind = LedgeGetupKind::Roll;
        state.climb_elapsed = 0.0;
        clusters.kinematics.pos = state.contact.anchor + state.offset;
        clusters.kinematics.vel = Vec2::ZERO;
        clusters.ground.on_ground = false;
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        axis_state.ledge_invuln_timer = rules.roll_protected * rules.getup_protection;
        axis_state.ledge_grab = Some(state);
        events.operations.push(MovementOp::LedgeRoll);
        return true;
    }
    if want_ledge_release {
        let away_x = away_from_platform_axis(state.contact);
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        clusters.ground.on_ground = false;
        axis_state.ledge_grab = None;
        let_go_of(clusters, state.contact, tuning.abilities.ledge, frame);
        axis_state.buffer_jump = 0.0;
        clusters.kinematics.vel =
            launch_away_from_feet(frame, tuning, away_x, tuning.locomotion.wall_jump_x);
        events.operations.push(MovementOp::LedgeJump);
        return true;
    }
    if want_ledge_jump {
        let into_x = into_platform_axis(state.contact);
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        clusters.ground.on_ground = false;
        axis_state.ledge_grab = None;
        let_go_of(clusters, state.contact, tuning.abilities.ledge, frame);
        // This press is spent. Kept, it was a double jump on the next tick.
        axis_state.buffer_jump = 0.0;
        let mut launch =
            launch_away_from_feet(frame, tuning, into_x, tuning.locomotion.jump_speed * rules.jump_into);
        launch += ledge_boost_for_state_in_frame(state, frame, &tuning);
        clusters.kinematics.vel = launch;
        events.operations.push(MovementOp::LedgeJump);
        return true;
    }
    if want_drop && !want_climb && !want_getup_attack {
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        axis_state.ledge_grab = None;
        let_go_of(clusters, state.contact, tuning.abilities.ledge, frame);
        events.operations.push(MovementOp::LedgeDrop);
        return true;
    }
    if want_getup_attack {
        state.climbing = true;
        state.getup_kind = LedgeGetupKind::Attack;
        state.climb_elapsed = 0.0;
        clusters.kinematics.pos = state.contact.anchor + state.offset;
        clusters.kinematics.vel = Vec2::ZERO;
        clusters.ground.on_ground = false;
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        // The swing is covered and the tail is not: see
        // `LEDGE_GETUP_ATTACK_INVULN`.
        axis_state.ledge_invuln_timer = rules.attack_protected * rules.getup_protection;
        axis_state.ledge_grab = Some(state);
        // Combat answers this op with the body's ledge attack
        // (`attack_ledge`). The kernel owns only the lift.
        events.operations.push(MovementOp::LedgeGetupAttack);
        return true;
    }
    if want_climb {
        state.climbing = true;
        state.getup_kind = if toward && rules.vault_reach > 0.0 { LedgeGetupKind::Vault } else { LedgeGetupKind::Climb };
        state.climb_elapsed = 0.0;
        clusters.kinematics.pos = state.contact.anchor + state.offset;
        clusters.kinematics.vel = Vec2::ZERO;
        clusters.ground.on_ground = false;
        axis_state.wall_hold = crate::WallHold::None;
        clusters.wall.on_wall = false;
        axis_state.ledge_grab = Some(state);
        events.operations.push(MovementOp::LedgeClimbStart);
        return true;
    }

    // Default: stay in the hang. Re-pin pos to the anchor and zero vel
    // so gravity / wall-slide doesn't drift the player off the lip.
    clusters.kinematics.pos = state.contact.anchor + state.offset;
    clusters.kinematics.vel = Vec2::ZERO;
    axis_state.wall_hold = crate::WallHold::Clinging;
    clusters.wall.on_wall = true;
    axis_state.ledge_grab = Some(state);
    true
}

/// The speed a vault gives back: the run speed, or more of what the body came
/// with (as the momentum rules cap it), while the stick is held toward the
/// platform; none when it is not.
fn vault_exit_velocity(state: LedgeGrabState, input: InputState, frame: crate::MotionFrame, tuning: &AxisSweptParams) -> Vec2 {
    let into = into_platform_axis(state.contact);
    if input.local_axis().x * into <= tuning.abilities.ledge.grab_intent_deadzone {
        return Vec2::ZERO;
    }
    let run = tuning.locomotion.max_run_speed;
    let momentum = tuning.abilities.ledge_momentum;
    let came_with = (state.momentum_at_grab.dot(frame.side()) * into * momentum.x_gain).min(momentum.x_cap);
    frame.side() * into * run.max(came_with)
}

/// Classify whether the grab geometry also satisfies the original,
/// tighter probe window in the controlled body's local frame. Widened ledge
/// grabs are still valid catches, but they intentionally do not earn
/// ledge-momentum boost rewards.
pub fn classify_ledge_grab_in_frame(
    player_pos: Vec2,
    player_size: Vec2,
    contact: LedgeContact,
    gravity_dir: Vec2,
    reach: LedgeReach,
) -> LedgeGrabQuality {
    let frame = crate::AccelerationFrame::new(gravity_dir);
    let half = player_size * 0.5;
    let player_side = player_pos.dot(frame.side);
    let player_down = player_pos.dot(frame.down);
    let head_down = player_down - half.y;
    let precise_min_down = head_down - reach.precise_up;
    let precise_max_down = head_down + reach.precise_down;

    // Invert the local-frame anchor formula from `probe_ledge_grab_in_frame`:
    // anchor.side = block_wall_side + wall_normal * (half.x - 1)
    // anchor.down = lip_down + half.y - 4
    let anchor_side = contact.anchor.dot(frame.side);
    let anchor_down = contact.anchor.dot(frame.down);
    let block_wall_side = anchor_side - contact.wall_normal_x * (half.x - super::LEDGE_HANG_OVERLAP);
    let lip_down = anchor_down - half.y + 4.0;
    let cling_side = player_side - contact.wall_normal_x * half.x;

    if lip_down >= precise_min_down
        && lip_down <= precise_max_down
        && (block_wall_side - cling_side).abs() <= reach.precise_out
    {
        LedgeGrabQuality::Precise
    } else {
        LedgeGrabQuality::Forgiving
    }
}


/// Pick a side-face normal to probe for a ledge: the active wall-cling normal
/// first (engagement from the axis maneuver state, face from the shared wall
/// contact), else a local side-axis press while airborne.
/// A body lets go of the ledge of `contact`: the release cooldown for every
/// lip, and under a same-ledge lockout that lip is held out of reach of a
/// catch until the body has left it.
fn let_go_of(
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    contact: LedgeContact,
    rules: super::LedgeRules,
    frame: crate::MotionFrame,
) {
    clusters.ledge.release_cooldown = rules.release_cooldown;
    if rules.same_ledge_lockout {
        let half = clusters.kinematics.size() * 0.5;
        clusters.ledge.released_lip =
            Ledge::lip_of(contact, half, crate::AccelerationFrame::new(frame.down()));
        clusters.ledge.released_side = contact.wall_normal_x.signum();
    }
}

/// `contact` is the lip a same-ledge lockout holds out of reach.
fn locked_out(ledge: &crate::body_clusters::BodyLedgeState, contact: LedgeContact, half: Vec2, gravity_dir: Vec2) -> bool {
    ledge.released_side != 0.0
        && contact.wall_normal_x.signum() == ledge.released_side
        && Ledge::lip_of(contact, half, crate::AccelerationFrame::new(gravity_dir)).distance(ledge.released_lip)
            <= LEDGE_LATCH_TOL
}

/// What a catch gives, paid on the hang's first tick: one more catch on the
/// budget, and (as the ruleset says) the body's aerial resources back. A
/// body that lost the edge in combat's same-tick arbitration (Hog, Trump)
/// never hangs a tick and receives neither (ledge-interaction.md §3.4).
fn grant_the_catch(
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    axis_state: &mut crate::movement::AxisManeuverState,
    tuning: &AxisSweptParams,
) {
    let rules = tuning.abilities.ledge;
    axis_state.ledge_grabs = axis_state.ledge_grabs.saturating_add(1);
    if rules.refresh_on_catch {
        crate::body_clusters::refresh_movement_resources_clusters(
            clusters.abilities,
            clusters.dash,
            clusters.jump,
            clusters.dodge,
            tuning.locomotion.air_jumps,
            // Hanging on the lip IS the re-seating: it answers for the
            // recovery outright.
            crate::body_clusters::RecoveryRefresh::Answered,
        );
    } else {
        // A ruleset that refills nothing on a catch still seats the body: a
        // spent recovery is answered, and the body is no longer helpless.
        clusters.jump.post_recovery_helpless = false;
    }
}

/// The body is descending on purpose: its committed platform drop is still
/// in its grace, or the stick is held down past the rules'
/// [`descend_suppress`](super::LedgeRules::descend_suppress) (local frame:
/// `+y` is toward the feet).
fn deliberate_descent(
    axis_state: &crate::movement::AxisManeuverState,
    input: InputState,
    rules: super::LedgeRules,
) -> bool {
    axis_state.drop_through_timer > 0.0
        || rules.descend_suppress.is_some_and(|threshold| input.local_axis().y > threshold)
}

fn requested_wall_normal_clusters(
    wall: &crate::body_clusters::BodyWallState,
    axis_state: &crate::movement::AxisManeuverState,
    ground: &crate::body_clusters::BodyGroundState,
    input: InputState,
    intent_deadzone: f32,
) -> Option<f32> {
    if axis_state.wall_hold.is_held() && wall.wall_normal_x.abs() >= 0.5 {
        return Some(wall.wall_normal_x);
    }
    let local_stick = input.local_axis();
    if !ground.on_ground && local_stick.x.abs() > intent_deadzone {
        return Some(-local_stick.x.signum());
    }
    None
}

/// Compute the momentum-carry boost vector for a getup option.
///
/// Returns a velocity to ADD to the launch / post-transition velocity
/// of an eligible getup (climb / roll / attack / vertical ledge-jump).
/// Returns zero when:
/// - The mechanic is disabled via `tuning.abilities.ledge_momentum.window == 0.0`.
/// - The window has elapsed (so a player who lingered on the ledge
///   doesn't claim a stale boost when they finally act).
/// - The carried component is in a direction that wouldn't count as
///   "moving toward the platform" (backward X) or "rising" (downward Y).
///
/// `elapsed_at_initiation` is the grab-to-action time at the moment
/// the getup was first committed to — for transitions, the state
/// machine ticks `climb_elapsed` after that point, so subtract it
/// from `state.elapsed` at the call site. (See [`ledge_boost_for_state`]
/// which does that subtraction for you.)
pub fn ledge_boost_in_frame(
    momentum_at_grab: Vec2,
    contact: LedgeContact,
    elapsed_at_initiation: f32,
    frame: crate::MotionFrame,
    tuning: &AxisSweptParams,
) -> Vec2 {
    let cfg = tuning.abilities.ledge_momentum;
    if cfg.window <= 0.0 || elapsed_at_initiation > cfg.window {
        return Vec2::ZERO;
    }
    // Linear decay across the window — full boost at t=0, zero at
    // t=window. Easier to reason about while tuning than smoothstep.
    let weight = 1.0 - (elapsed_at_initiation / cfg.window).clamp(0.0, 1.0);
    let m = momentum_at_grab;
    let basis = frame.basis();
    // Only count side-axis momentum that points INTO the platform. Reverse
    // momentum at grab time meant the actor was sliding off the lip — no reward.
    let side_speed = m.dot(basis.side);
    let into = into_platform_axis(contact);
    let forward_into = side_speed * into;
    let carried_side = if forward_into > 0.0 {
        basis.side * (side_speed * cfg.x_gain * weight).clamp(-cfg.x_cap, cfg.x_cap)
    } else {
        Vec2::ZERO
    };
    // Carry only momentum that is away from the feet. Under normal gravity this
    // is the old `m.y < 0` upward check; under flipped/sideways gravity it is the
    // same rule in the controlled body's acceleration frame.
    let carried_away = {
        let along_down = m.dot(basis.down);
        if along_down < 0.0 {
            basis.down * (along_down * cfg.y_gain * weight).clamp(-cfg.y_cap, cfg.y_cap)
        } else {
            Vec2::ZERO
        }
    };
    carried_side + carried_away
}

/// Convenience: compute the boost from a [`LedgeGrabState`]. For
/// transitions that have already started ticking `climb_elapsed`,
/// subtracts that from `elapsed` to recover the grab-to-action time.
pub fn ledge_boost_for_state_in_frame(
    state: LedgeGrabState,
    frame: crate::MotionFrame,
    tuning: &AxisSweptParams,
) -> Vec2 {
    if !state.grab_quality.is_precise() {
        return Vec2::ZERO;
    }
    let elapsed_at_initiation = (state.elapsed - state.climb_elapsed).max(0.0);
    ledge_boost_in_frame(
        state.momentum_at_grab,
        state.contact,
        elapsed_at_initiation,
        frame,
        tuning,
    )
}

pub fn ledge_boost_weight_for_state(state: LedgeGrabState, tuning: &AxisSweptParams) -> f32 {
    if !state.grab_quality.is_precise() {
        return 0.0;
    }
    let cfg = tuning.abilities.ledge_momentum;
    if cfg.window <= 0.0 {
        return 0.0;
    }
    let elapsed_at_initiation = (state.elapsed - state.climb_elapsed).max(0.0);
    (1.0 - (elapsed_at_initiation / cfg.window).clamp(0.0, 1.0)).max(0.0)
}

/// Scale a getup transition duration by the carried-momentum weight.
/// `duration_scale = 1.0 / (1.0 + weight * gain)`. With `gain = 1.0`
/// and full weight, a 0.24-s climb becomes ~0.12 s — exactly the
/// "no stop-and-go" feel a quick getup should have.
pub fn ledge_getup_duration_scale(state: LedgeGrabState, tuning: &AxisSweptParams) -> f32 {
    let weight = ledge_boost_weight_for_state(state, tuning);
    1.0 / (1.0 + weight * tuning.abilities.ledge_momentum.getup_speedup_gain)
}

/// Minimum downward velocity for the no-input falling auto-snap
/// trigger. Kept above gentle drift so a player who is loitering near
/// a ledge with no stick input doesn't get snagged by accident, but
/// low enough that normal falling recovery catches near-miss lips.
pub(super) const FALL_SNAP_MIN_VY: f32 = 45.0;

/// Probe for and start a new ledge grab after normal collision has established
/// this frame's wall/airborne state. Returns true when a new grab latched.
///
/// Two snap paths:
///
/// - Intentional snap: the player is wall-clinging or actively
///   moving toward a wall (local side input non-zero while airborne).
///   `requested_wall_normal` returns the side to probe.
/// - Falling-into-ledge snap: the player is falling fast and a
///   grabbable ledge sits within reach on either side. Mirrors
///   Smash's auto-snap on a descending recovery — you don't have
///   to hold a stick into the wall to catch the lip you're already
///   trying to grab.
///
/// Attempt to latch a ledge grab this frame: requires the
/// `ledge_grab` ability, no current grab, an airborne body, no
/// release cooldown, and either a wall-cling axis press or a fast
/// falling auto-snap into a grabbable lip. On a successful latch,
/// captures the pre-wall momentum + arms the post-grab invuln.
/// Frame-explicit: the caller supplies the environment-resolved frame.
pub fn try_start_ledge_grab_clusters_in_frame(
    world: &World,
    clusters: &mut crate::body_clusters::BodyClustersMut<'_>,
    axis_state: &mut crate::movement::AxisManeuverState,
    input: InputState,
    frame: crate::MotionFrame,
    tuning: &AxisSweptParams,
    events: &mut crate::movement::FrameEvents,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    // Where the body began this tick's travel, when the travel is one
    // straight leg with no portal in it: a fast fall that crossed a lip
    // between samples still catches it (L3).
    swept_from: Option<Vec2>,
) -> bool {
    // A same-ledge lockout lasts until the body lands or leaves the lip's
    // reach (a body whose head is farther from the lip than its whole reach
    // band plus its height can no longer catch it).
    if clusters.ledge.released_side != 0.0 {
        let reach = LedgeReach::of_rules(tuning.abilities.ledge, clusters.kinematics.material);
        let span = reach.up + reach.down + reach.horizontal + clusters.kinematics.size().max_element();
        if clusters.ground.on_ground || clusters.kinematics.pos.distance(clusters.ledge.released_lip) > span {
            clusters.ledge.released_side = 0.0;
        }
    }
    if !clusters.abilities.abilities.ledge_grab
        || axis_state.ledge_grab.is_some()
        || clusters.ground.on_ground
    {
        return false;
    }
    if clusters.ledge.release_cooldown > 0.0 {
        return false;
    }
    // The regrab limit: a body that grabbed this many times since it landed
    // or was hit falls past the edge.
    let rules = tuning.abilities.ledge;
    if rules.grabs_exhausted(axis_state.ledge_grabs) {
        return false;
    }

    // A DELIBERATE DESCENT is no recovery: a committed platform drop, or the
    // stick held down, vetoes BOTH ways to catch (the directed reach and the
    // falling snap), wall contact included. Without it a drop through a
    // one-way beside a lip caught the lip, sometimes again on the way down.
    // Releasing down restores catching once the drop's grace has run out.
    if deliberate_descent(axis_state, input, rules) || input.ledge_catch == super::LedgeCatchGate::Refuse {
        return false;
    }
    let reach = LedgeReach::of_rules(tuning.abilities.ledge, clusters.kinematics.material);
    // In the open air there is no lip, and no support to land on.
    if !anything_in_reach(world, clusters.kinematics, swept_from, reach) {
        return false;
    }
    // A move's snap window: a lip in reach catches at any speed, input or none.
    let snap = input.ledge_catch == super::LedgeCatchGate::Snap;
    // A body whose feet are in resting contact with a support is walking or
    // landing, not recovering: a 2 px drop onto a floor beside a lip at head
    // height (a door that lets out under a ledge), or the tick of lost ground
    // at a seam or a step while the stick is held toward a raised lip, is not
    // a fall to catch. This is the support-departure fact both paths share;
    // a real jump or a walk off an edge clears the support and may catch.
    let landing = || {
        crate::collision_semantics::supporting_block(
            world,
            clusters.kinematics.aabb(),
            frame.down(),
            axis_state.drop_through_timer > 0.0,
            crate::collision_semantics::ContactBands::of(clusters.kinematics.material),
        )
        .is_some()
    };
    let mut contact: Option<LedgeContact> = None;
    let requested =
        requested_wall_normal_clusters(clusters.wall, axis_state, clusters.ground, input, rules.grab_intent_deadzone);
    let mut vault = false;
    if let Some(wall_normal) = requested {
        match vault_in_reach(world, clusters, axis_state, input, frame, tuning, wall_normal, reach) {
            VaultRead::Go(lip) if !landing() => {
                contact = Some(lip);
                vault = true;
            }
            VaultRead::Wait => return false,
            VaultRead::Go(_) | VaultRead::None => {}
        }
    }
    if let (None, Some(wall_normal)) = (contact, requested) {
        if !landing() {
            contact = probe_ledge_grab_in_frame(
                clusters.kinematics.pos,
                clusters.kinematics.size(),
                wall_normal,
                world,
                frame.down(),
                reach,
            )
            .filter(|c| !locked_out(&*clusters.ledge, *c, clusters.kinematics.size() * 0.5, frame.down()));
        }
    }
    if contact.is_none()
        && (snap || (rules.fall_snap && clusters.kinematics.vel.dot(frame.down()) > reach.fall_snap_speed))
        && !landing()
    {
        // Smash-style auto-snap during a falling recovery: try BOTH sides
        // and RANK what they offer, never taking the first side the loop
        // happened to try. A lip in precise reach beats an assisted one,
        // then the shorter snap, then the side facing (a stable tie-break).
        let pos = clusters.kinematics.pos;
        let size = clusters.kinematics.size();
        let facing = clusters.kinematics.facing;
        contact = [-1.0_f32, 1.0_f32]
            .into_iter()
            .filter_map(|trial_normal| {
                probe_ledge_grab_in_frame(pos, size, trial_normal, world, frame.down(), reach)
            })
            .filter(|c| !locked_out(&*clusters.ledge, *c, size * 0.5, frame.down()))
            .min_by(|a, b| {
                let rank = |c: &LedgeContact| {
                    let precise = classify_ledge_grab_in_frame(pos, size, *c, frame.down(), reach).is_precise();
                    // Facing the lip: the body reaches toward the platform.
                    let faces = into_platform_axis(*c) * facing > 0.0;
                    (!precise, c.anchor.distance_squared(pos), !faces)
                };
                let (pa, da, fa) = rank(a);
                let (pb, db, fb) = rank(b);
                pa.cmp(&pb).then(da.total_cmp(&db)).then(fa.cmp(&fb))
            });
    }
    // The hands come to the lip by the body's own motion: let them.
    if let Some(lip) = contact.filter(|_| rules.wait_for_hands && !vault) {
        if hands_still_coming(clusters, axis_state, lip, frame, swept_from) {
            return false;
        }
    }
    // THE SWEEP: a fast fall can carry the head past a lip's whole reach
    // band between two samples (58 units: at 20 fps, a fall of 1,160 u/s),
    // so the lip it crossed is looked for along the leg it travelled, the
    // earliest first. Only a leg along gravity with no portal in reach: a
    // bent, collision-resolved leg is not a straight path, and a portal's
    // leg is not one chart.
    if contact.is_none()
        && (snap || (rules.fall_snap && clusters.kinematics.vel.dot(frame.down()) > reach.fall_snap_speed))
        && admission.is_none_or(|admission| admission.links.is_empty())
        && !landing()
    {
        if let Some(from) = swept_from {
            let to = clusters.kinematics.pos;
            let leg = to - from;
            let along = leg.dot(frame.down());
            let across = leg.dot(frame.side()).abs();
            let band = reach.up + reach.down;
            if along > band * 0.5 && across <= along * 0.25 {
                let size = clusters.kinematics.size();
                let steps = (along / (band * 0.5)).ceil().min(32.0) as usize;
                contact = (1..steps).find_map(|n| {
                    let at = from + leg * (n as f32 / steps as f32);
                    [-1.0_f32, 1.0_f32]
                        .into_iter()
                        .filter_map(|normal| probe_ledge_grab_in_frame(at, size, normal, world, frame.down(), reach))
                        .filter(|c| !locked_out(&*clusters.ledge, *c, size * 0.5, frame.down()))
                        .min_by(|a, b| a.anchor.distance_squared(at).total_cmp(&b.anchor.distance_squared(at)))
                });
            }
        }
    }
    let Some(contact) = contact else {
        return false;
    };
    let body = clusters.kinematics.aabb();
    let at_anchor = body.translated(contact.anchor - body.center());
    if hang_straddles_an_aperture(body, admission) || hang_straddles_an_aperture(at_anchor, admission) {
        return false;
    }

    let grab_quality = classify_ledge_grab_in_frame(
        clusters.kinematics.pos,
        clusters.kinematics.size(),
        contact,
        frame.down(),
        reach,
    );

    let pre_wall_fresh = axis_state.pre_wall_vel_age <= LEDGE_REGRAB_COOLDOWN;
    let momentum_at_grab = if pre_wall_fresh
        && axis_state.pre_wall_vel.length_squared() > clusters.kinematics.vel.length_squared()
    {
        axis_state.pre_wall_vel
    } else {
        clusters.kinematics.vel
    };

    let offset = if vault || rules.settle_time > 0.0 { clusters.kinematics.pos - contact.anchor } else { Vec2::ZERO };
    clusters.kinematics.pos = contact.anchor + offset;
    clusters.kinematics.vel = Vec2::ZERO;
    let facing = clusters.kinematics.material.project_facing(into_platform_axis(contact), frame.side());
    if facing != 0.0 {
        clusters.kinematics.facing = facing;
    }
    axis_state.wall_hold = if vault { crate::WallHold::None } else { crate::WallHold::Clinging };
    // The catch ends a dash. A hang does not count its time down, so it would
    // go on after the ledge jump, with no gravity.
    axis_state.dash_timer = 0.0;
    // And it lets go of a rope, which would pull the body off again after it.
    axis_state.wire = None;
    clusters.wall.on_wall = !vault;
    clusters.wall.wall_normal_x = contact.wall_normal_x;
    axis_state.ledge_grab = Some(LedgeGrabState {
        momentum_at_grab,
        offset,
        climbing: vault,
        getup_kind: if vault { LedgeGetupKind::Vault } else { LedgeGetupKind::Climb },
        ..LedgeGrabState::hanging_with_quality(contact, grab_quality)
    });
    // Smash-Bros style ledge intangibility: a brief invuln window on grab.
    // It is the LEDGE's own timer, joined to the damage rule at
    // `BodyMotionFacts::evading` — which is the pipeline the old comment here
    // meant, and the right place to join it. Sharing the dodge roll's field
    // instead made a body hanging on an edge read as one mid-evade.
    //
    // and it is EARNED, not flat. The window is bought with the time this
    // body spent off a ledge, so a fighter that was knocked away and recovered
    // gets all of it and one that drops and instantly re-catches gets the floor.
    // A flat grant made the edge a free reset you could hold forever.
    // Each regrab before the body lands or is hit earns less of the window.
    //
    // A ruleset whose catch grants nothing (`LedgeRules::catch_protection:
    // None`, an exploration game's) skips both clocks: no latent grant
    // survives into the damage facts. Getup roll and attack keep their own.
    let protection = rules.catch_protection;
    if let Some(protection) = protection {
        let earned = protection.earned(axis_state.time_off_ledge, axis_state.ledge_grabs);
        if axis_state.ledge_invuln_timer < earned {
            axis_state.ledge_invuln_timer = earned;
        }
    }
    // ⭐⭐ AND IT DOES NOT START YET. A sliver of exposure at the catch is what
    // makes contesting a ledge possible at all — without it the edge is an
    // unconditional safe point and the recovery is decided entirely off-stage.
    // See `LEDGE_GRAB_VULNERABLE_TIME`; the earned window above is HELD, not
    // spent, while this runs.
    axis_state.ledge_vulnerable_timer = protection.map_or(0.0, |protection| protection.exposure);
    axis_state.time_off_ledge = 0.0;
    // CATCHING THE LEDGE IS THE RESET, and it happens HERE rather than at each
    // way out of the hang. The genre's rule is that the edge gives you your
    // options back the moment you take it — jumps, dash charges, the air dodge
    // — which is what makes a recovery that reaches the ledge a recovery at
    // all. Two of the five exits refreshed (ledge jump, ledge release) and
    // three did not, so a fighter that caught the lip with an empty budget and
    // DROPPED off it to reposition fell with nothing, having just touched the
    // thing that was supposed to have restored it.
    //
    // ⇒ one site, the hang's first tick (`grant_the_catch`, a tick after this
    // latch so combat's same-tick arbitration can refuse it first). The exits
    // that used to refresh no longer need to: nothing between the grab and the
    // exit can spend any of it.
    // The catch's GRANTS (the count, and the refill of the body's aerial
    // resources) are paid on the hang's first tick (`grant_the_catch`), not
    // here: combat arbitrates a contested edge after this latch, in this same
    // tick, and a body that loses it there must not keep what the edge gave.
    // A vault is a step over a lip, not a catch that is heard.
    events.operations.push(if vault { MovementOp::LedgeClimbStart } else { MovementOp::LedgeGrab });
    true
}

/// What the lip a body reaches toward is to a vault.
enum VaultRead {
    /// No lip to vault, or the rules have no vault.
    None,
    /// The body's own rise still does the work: neither vault nor hang yet.
    Wait,
    Go(LedgeContact),
}

/// The vault ([`super::LedgeRules::vault_reach`]) open to a body that reaches
/// toward `wall_normal`'s wall. A rising body keeps its own arc while that
/// clears the lip, and until it is no faster than the vault starts, so the
/// vault takes it over without a jolt.
fn vault_in_reach(
    world: &World,
    clusters: &crate::body_clusters::BodyClustersMut<'_>,
    axis_state: &crate::movement::AxisManeuverState,
    input: InputState,
    frame: crate::MotionFrame,
    tuning: &AxisSweptParams,
    wall_normal: f32,
    reach: LedgeReach,
) -> VaultRead {
    let rules = tuning.abilities.ledge;
    let body = &*clusters.kinematics;
    let (pos, size, scale) = (body.pos, body.size(), body.material.scale());
    let descend = body.vel.dot(frame.down());
    if rules.vault_reach <= 0.0 || descend > rules.vault_max_fall * scale || clusters.ledge.release_cooldown > 0.0 {
        return VaultRead::None;
    }
    let whole_body = LedgeReach { down: size.y, ..reach };
    let Some(lip) = probe_ledge(pos, size, wall_normal, world, frame.down(), whole_body, false)
        .filter(|lip| !locked_out(&*clusters.ledge, *lip, size * 0.5, frame.down()))
    else {
        return VaultRead::None;
    };
    // How far the feet are below where they will stand.
    let to_rise = (pos - lip.climb_target).dot(frame.down());
    if to_rise <= 0.0 || to_rise > rules.vault_reach * scale {
        return VaultRead::None;
    }
    let rise = -descend;
    let climbs_the_wall = axis_state.wall_hold == crate::WallHold::Climbing;
    if rise > 0.0 && !climbs_the_wall && (clears(rise, to_rise, frame) || rise > 2.0 * to_rise / rules.vault_time.max(1.0e-3)) {
        return VaultRead::Wait;
    }
    // A wall is held with no side input while the body climbs down it.
    if climbs_the_wall && input.local_axis().y > 0.0 {
        return VaultRead::None;
    }
    VaultRead::Go(lip)
}

/// Whether any geometry is where a ledge probe of this tick could look: a
/// superset of every probe's region.
fn anything_in_reach(world: &World, body: &crate::BodyKinematics, swept_from: Option<Vec2>, reach: LedgeReach) -> bool {
    let from = swept_from.unwrap_or(body.pos);
    let around = Vec2::splat(
        2.0 * body.size().max_element() + reach.up + reach.down + reach.horizontal + reach.roll_overshoot + 16.0,
    );
    let area = crate::Aabb { min: body.pos.min(from) - around, max: body.pos.max(from) + around };
    world.blocks.any_swept_near(area) || world.chains.any_swept_near(area)
}

/// A body that rises at `rise` goes `height` higher on its own.
fn clears(rise: f32, height: f32, frame: crate::MotionFrame) -> bool {
    rise * rise >= 2.0 * frame.gravity_acceleration().dot(frame.down()).max(1.0) * height
}

/// The body's motion still brings it nearer to where it would hang from
/// `lip`, by more than this tick's step; or its jump clears the lip.
fn hands_still_coming(
    clusters: &crate::body_clusters::BodyClustersMut<'_>,
    axis_state: &crate::movement::AxisManeuverState,
    lip: LedgeContact,
    frame: crate::MotionFrame,
    swept_from: Option<Vec2>,
) -> bool {
    let body = &*clusters.kinematics;
    let descend = body.vel.dot(frame.down());
    let to_rise = (body.pos - lip.climb_target).dot(frame.down());
    if descend < 0.0 && axis_state.wall_hold != crate::WallHold::Climbing && clears(-descend, to_rise, frame) {
        return true;
    }
    let to_hang = (lip.anchor - body.pos).dot(frame.down());
    let step = swept_from.map_or(0.0, |from| (body.pos - from).dot(frame.down()).abs());
    to_hang * descend > 0.0 && to_hang.abs() > step
}
