//! Adhesive-crawler movement policy for floors, walls, and ceilings.
//!
//! [`super::step_motion`] drives this [`super::MotionModel`] with authored
//! [`CrawlerParams`] and private [`CrawlerState`]. While attached, support is the
//! clung surface and is independent of gravity. While detached, the body falls
//! along the resolved [`MotionFrame`](crate::MotionFrame) acceleration and
//! reattaches to the surface it lands on.
//!
//! The body lies ALONG what it clings to: its length (`size.x`) runs on the
//! surface's tangent and its thickness (`size.y`) across the normal, on a wall as
//! on a floor. That is the box the sprite draws rotated, the footprint publishes
//! and the chain road seats; a box that stayed level on a wall held the slug's
//! centre half a LENGTH off it, and the slug hung in the air beside the wall.

use serde::{Deserialize, Serialize};

use crate::body_clusters::BodyClustersMut;
use crate::collision_semantics::{
    Axis, AxisConstraintConflict, Contact, ContactKind, ContactSource,
};
use crate::geometry::AabbExt;
use crate::world::{Block, World};
use crate::{Aabb, MotionFrame, Vec2};

/// Convert between material facing and direction along the oriented surface.
pub(super) fn route_facing(material: crate::frame::BodyMaterial, facing: f32) -> f32 {
    if material.reflected() { -facing } else { facing }
}

/// Authored parameters of the adhesive-crawler policy. Like every policy
/// parameter type, this contains no live-environment fields: detached-fall
/// acceleration comes from the per-tick frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrawlerParams {
    /// Tangential crawl speed along the clung surface (px/s).
    pub crawl_speed: f32,
    /// Detached-fall terminal speed along the frame's down axis (px/s).
    pub max_fall_speed: f32,
}

impl Default for CrawlerParams {
    fn default() -> Self {
        Self {
            crawl_speed: 40.0,
            max_fall_speed: super::MAX_FALL_SPEED,
        }
    }
}

/// What the crawler is glued to.
///
/// The two variants mirror the world's two surface representations: cardinal
/// AABB block faces (probe-based crawl, corner transit via probes) and
/// [`SurfaceChain`](crate::world::SurfaceChain) polylines — arbitrary-angle
/// surfaces whose crawl follows the chain's own local frame, so corner transit
/// is the GEOMETRY (`frame_at` walks the polyline), never a world-axis case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CrawlAttachment {
    /// Clung to a block face whose outward unit normal is `normal`.
    Block { normal: Vec2 },
    /// Clung to `World::chains[chain]` at arc length `s` (rideable side).
    Chain { chain: u32, s: f32 },
}

/// Crawler-private persistent state: the attachment. `None` = detached and
/// falling. Nothing outside the kernel may author this except through the
/// typed [`AdhesiveCrawlerMotion::detach`] operation. The kernel publishes
/// the support normal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CrawlerState {
    attachment: Option<CrawlAttachment>,
}

impl CrawlerState {
    pub const DETACHED: Self = Self { attachment: None };

    /// Clung to a block face with outward normal `normal`.
    pub fn attached(normal: Vec2) -> Self {
        Self {
            attachment: Some(CrawlAttachment::Block { normal }),
        }
    }

    /// Clung to a surface chain at arc length `s`.
    pub fn attached_to_chain(chain: u32, s: f32) -> Self {
        Self {
            attachment: Some(CrawlAttachment::Chain { chain, s }),
        }
    }

    pub const fn attachment(self) -> Option<CrawlAttachment> {
        self.attachment
    }

    /// The clung surface's outward normal, resolved against the live world
    /// (a chain attachment's normal is the geometry's frame at `s`).
    pub fn attached_normal(self, world: &World) -> Option<Vec2> {
        match self.attachment? {
            CrawlAttachment::Block { normal } => Some(normal),
            CrawlAttachment::Chain { chain, s } => world
                .chains
                .get(chain as usize)
                .map(|surface| surface.frame_at(s).normal),
        }
    }

    pub const fn is_attached(self) -> bool {
        self.attachment.is_some()
    }
}

/// The adhesive-crawler policy's model-owned data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdhesiveCrawlerMotion {
    pub params: CrawlerParams,
    pub state: CrawlerState,
    pub(crate) held_velocity_timer: f32,
}

impl AdhesiveCrawlerMotion {
    /// A fresh crawler begins DETACHED on the unchanged pose; it may acquire a
    /// support only through its normal same-tick contact rule (no
    /// nearest-surface snapping during policy initialization).
    pub fn new(params: CrawlerParams) -> Self {
        Self {
            params,
            state: CrawlerState::DETACHED,
            held_velocity_timer: 0.0,
        }
    }

    pub fn hold_velocity(&mut self, seconds: f32) {
        self.held_velocity_timer = seconds.max(0.0);
    }

    /// Release the current attachment. Gravity moves the body on the next step.
    pub fn detach(&mut self) {
        self.state = CrawlerState::DETACHED;
    }

    /// The DOWN of the body: the direction its thickness (`size.y`) is turned
    /// to. An attached body lies along its surface, so its DOWN is into that
    /// surface. A detached body falls in the frame's box.
    pub fn body_down(&self, world: &World, frame: MotionFrame) -> Vec2 {
        self.state
            .attached_normal(world)
            .map_or(frame.down(), |normal| -normal)
    }
}

impl Default for AdhesiveCrawlerMotion {
    fn default() -> Self {
        Self::new(CrawlerParams::default())
    }
}

/// Predicate matching any tile a crawler can CLING TO — both solid blocks and
/// one-way platforms count, mirroring what the axis sweep treats as "ground"
/// for grounded bodies.
fn cling_pred(b: &Block) -> bool {
    crate::collision_semantics::is_support_surface(b.kind)
}

/// Predicate matching tiles a crawler treats as "walls in the way" — strictly
/// solid, NOT one-way. A one-way platform sitting in the crawl path along a
/// wall must not register as a concave corner since the crawler would never
/// collide with its side anyway.
fn wall_pred(b: &Block) -> bool {
    crate::collision_semantics::is_full_collision_surface(b.kind)
}

/// One crawler tick. Kernel-private: reached only through
/// [`super::step_motion`]'s dispatch.
///
/// While attached it pushes one [`ContactKind::Attachment`] contact per tick —
/// the crawler's semantic support fact — so the kernel result derives the
/// published normal from the SAME contact vocabulary every policy speaks.
#[allow(clippy::too_many_arguments)]
pub(super) fn step_crawler(
    motion: &mut AdhesiveCrawlerMotion,
    world: &World,
    clusters: &mut BodyClustersMut<'_>,
    frame: MotionFrame,
    facing_intent: f32,
    crawl_axis: f32,
    holds_floor_edge: bool,
    dt: f32,
    contacts: &mut Vec<Contact>,
    conflicts: &mut Vec<AxisConstraintConflict>,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    refusal: &mut Option<crate::frame::thread::Refusal>,
) {
    if facing_intent.abs() > 0.001 {
        clusters.kinematics.facing = facing_intent.signum();
    }
    // The crawler advances only while its driver commands motion on its side
    // axis, as every other motion model does. The pace is the policy's
    // (`crawl_speed`); the command says whether to go. A driver that commands
    // nothing (a `stand_still` brain) keeps the crawler where it clings.
    let crawling = crawl_axis.abs() > 0.001;
    let direction = if crawling { crawl_axis.signum() } else { 0.0 };
    let holding_velocity = motion.held_velocity_timer > 0.0;
    motion.held_velocity_timer = (motion.held_velocity_timer - dt).max(0.0);
    // A floor lunge sweeps into walls, with no turn onto them.
    if holding_velocity && motion.state.attached_normal(world)
        .is_some_and(|normal| normal.dot(frame.down()) < -0.5)
    {
        fall_step(motion, world, clusters, frame, dt, holds_floor_edge, contacts, conflicts, admission, refusal);
        publish_attachment_contact(motion, world, clusters, contacts);
        return;
    }

    let attachment = match motion.state.attachment() {
        None => {
            fall_step(motion, world, clusters, frame, dt, false, contacts, conflicts, admission, refusal);
            publish_attachment_contact(motion, world, clusters, contacts);
            return;
        }
        Some(attachment) => attachment,
    };
    let normal = match attachment {
        CrawlAttachment::Chain { chain, s } => {
            crawl_chain(
                motion, world, clusters, frame, direction, holds_floor_edge,
                dt, contacts, conflicts, chain, s, admission, refusal,
            );
            return;
        }
        CrawlAttachment::Block { normal } => normal,
    };

    // Emergent riding for a crawler: it is GLUED to its surface (it crawls
    // floors, walls, ceilings), so a MOVING surface carries it by the FULL
    // velocity — both axes, not just the gravity-perpendicular component a
    // gravity-resting body gets. Probe toward the surface it's clinging to.
    let half = clusters.kinematics.size() * 0.5;
    let (body_long, body_thick) = (half.x, half.y);
    {
        let toward_surface = -normal;
        let probe = Aabb::new(
            clusters.kinematics.pos + toward_surface * 2.0,
            surface_probe_half(Vec2::new(-normal.y, normal.x), normal, body_long, body_thick),
        );
        if let Some(block) = world.first_overlapping_block(probe, cling_pred) {
            // Its share of the tick: a crossing cuts the tick into parts.
            let [start, end] = crate::frame::thread::step_window(admission);
            clusters.kinematics.pos += block.velocity * (end - start) as f32;
        }
    }
    if !crawling {
        // Still: it stays while the surface is under it, and falls when the
        // surface has gone, as a crawling body does.
        let support = body_thick.min(body_long);
        let reach = body_thick + body_long + 4.0;
        if let Some(surface) = surface_toward(world, clusters.kinematics.pos, normal, support, reach) {
            clusters.kinematics.pos = seated_on(surface, clusters.kinematics.pos, normal, body_thick);
            clusters.kinematics.vel = Vec2::ZERO;
            finish_attached(clusters);
        } else {
            motion.detach();
            fall_step(motion, world, clusters, frame, dt, false, contacts, conflicts, admission, refusal);
        }
        publish_attachment_contact(motion, world, clusters, contacts);
        return;
    }

    let n = normal;
    let speed = motion.params.crawl_speed;
    let step_len = speed * dt;
    let tangent = Vec2::new(-n.y, n.x) * direction;
    if holds_floor_edge && n.dot(frame.down()) < -0.5 {
        let held = super::collision::floor_held_step(
            world, clusters.kinematics.aabb(), frame.down(), tangent, step_len,
            crate::collision_semantics::ContactBands::of(clusters.kinematics.material),
        );
        if held != step_len {
            clusters.kinematics.pos += tangent * held;
            clusters.kinematics.vel = Vec2::ZERO;
            finish_attached(clusters);
            publish_attachment_contact(motion, world, clusters, contacts);
            return;
        }
    }
    // How far any search for a surface marches: the far side of the body and a
    // little more, so a crawl stays attached down a step.
    let reach = body_thick + body_long + 4.0;

    // Concave corner: a wall dead ahead becomes the new floor. The body turns up
    // it with its trailing end on the old surface: seated against the wall, its
    // centre half a LENGTH off the old surface instead of half a thickness. That
    // is the shortest move a rigid 90° turn into a corner has, (long − thick)·√2.
    if wall_ahead(
        world,
        clusters.kinematics.pos,
        tangent,
        body_long,
        body_thick,
        step_len,
    ) {
        if let Some(wall) = surface_toward(world, clusters.kinematics.pos, -tangent, body_thick, reach) {
            let trailing_on_old_surface = clusters.kinematics.pos + n * (body_long - body_thick);
            clusters.kinematics.pos = seated_on(wall, trailing_on_old_surface, -tangent, body_thick);
            clusters.kinematics.vel = Vec2::ZERO;
            motion.state = CrawlerState::attached(-tangent);
            finish_attached(clusters);
            publish_attachment_contact(motion, world, clusters, contacts);
            return;
        }
    }

    // Ordinary crawl along the tangent. Supported while the surface lies under
    // the middle of the body, within a thickness either side of its centre —
    // and never past its ends, for a body thicker than it is long.
    let support = body_thick.min(body_long);
    let original_pos = clusters.kinematics.pos;
    clusters.kinematics.pos += tangent * step_len;
    clusters.kinematics.vel = tangent * speed;
    if let Some(surface) = surface_toward(world, clusters.kinematics.pos, n, support, reach) {
        clusters.kinematics.pos = seated_on(surface, clusters.kinematics.pos, n, body_thick);
        finish_attached(clusters);
        publish_attachment_contact(motion, world, clusters, contacts);
        return;
    }

    // Convex corner: the centre has crawled a thickness past the edge, so the
    // body turns about its centre onto the face below the edge — the old tangent
    // is the new outward normal. Lying along the old surface and hanging down the
    // new face, the body touches the corner in both placements: the turn moves it
    // no further than this tick's step.
    //
    // The face touches the probe at the corner, so the search reaches one pixel
    // past the body.
    let past_edge = clusters.kinematics.pos;
    if let Some(face) = surface_toward(world, past_edge, tangent, support + 1.0, reach) {
        clusters.kinematics.pos = seated_on(face, past_edge, tangent, body_thick);
        clusters.kinematics.vel = Vec2::ZERO;
        motion.state = CrawlerState::attached(tangent);
        finish_attached(clusters);
        publish_attachment_contact(motion, world, clusters, contacts);
        return;
    }

    // Reverse-side reattach (the surface curled back under the body).
    if let Some(back) = surface_toward(world, original_pos, -tangent, body_thick, reach) {
        clusters.kinematics.pos = seated_on(back, original_pos, -tangent, body_thick);
        clusters.kinematics.vel = Vec2::ZERO;
        motion.state = CrawlerState::attached(-tangent);
        finish_attached(clusters);
        publish_attachment_contact(motion, world, clusters, contacts);
        return;
    }

    // Nothing to cling to: detach and free-fall under the live frame.
    clusters.kinematics.pos = original_pos;
    motion.detach();
    fall_step(motion, world, clusters, frame, dt, false, contacts, conflicts, admission, refusal);
    publish_attachment_contact(motion, world, clusters, contacts);
}

fn finish_attached(clusters: &mut BodyClustersMut<'_>) {
    clusters.ground.on_ground = true;
}

/// One attached-to-chain crawl tick: advance the arc-length cursor by the
/// crawl speed, seat the body one half-thickness off the chain's local frame,
/// and publish the Attachment contact from that frame. Corner/junction transit
/// IS the polyline walk — `frame_at` blends across segments of ANY angle, so
/// attached crawling is covariant by construction. An open chain's end
/// detaches the crawler (it falls under the live frame); a closed chain wraps.
#[allow(clippy::too_many_arguments)]
fn crawl_chain(
    motion: &mut AdhesiveCrawlerMotion,
    world: &World,
    clusters: &mut BodyClustersMut<'_>,
    frame: MotionFrame,
    direction: f32,
    holds_floor_edge: bool,
    dt: f32,
    contacts: &mut Vec<Contact>,
    conflicts: &mut Vec<AxisConstraintConflict>,
    chain: u32,
    s: f32,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    refusal: &mut Option<crate::frame::thread::Refusal>,
) {
    let Some((chain, s)) = same_chain(world, clusters.kinematics, chain, s) else {
        // The clung geometry is gone (room swap without a transit): fall.
        motion.detach();
        fall_step(motion, world, clusters, frame, dt, false, contacts, conflicts, admission, refusal);
        return;
    };
    let surface = &world.chains[chain as usize];
    let speed = motion.params.crawl_speed * direction;
    let mut next_s = s + speed * dt;
    let total = surface.total_length();
    if !surface.closed && !(0.0..=total).contains(&next_s) {
        if holds_floor_edge && surface.frame_at(s).normal.dot(frame.down()) < -0.5 {
            next_s = next_s.clamp(0.0, total);
        } else {
            motion.detach();
            fall_step(motion, world, clusters, frame, dt, false, contacts, conflicts, admission, refusal);
            return;
        }
    }
    let f = surface.frame_at(next_s);
    let body_thick = clusters.kinematics.size().y * 0.5;
    clusters.kinematics.pos = f.point + f.normal * body_thick;
    clusters.kinematics.vel = f.tangent * (if dt > 0.0 { (next_s - s) / dt } else { 0.0 });
    motion.state = CrawlerState::attached_to_chain(
        chain,
        if surface.closed {
            next_s.rem_euclid(total)
        } else {
            next_s
        },
    );
    finish_attached(clusters);
    contacts.push(Contact { met: None,
        kind: ContactKind::Attachment,
        point: f.point,
        normal: f.normal,
        toi: 0.0,
        surface_velocity: surface.velocity,
        // A crawler ATTACHES; it does not arrive. Its closing speed along the
        // surface it is already stuck to is what it is.
        impact_speed: crate::collision_semantics::closing_speed(clusters.kinematics.vel, f.normal),
        involuntary: false,
        source: crate::collision_semantics::ContactSource::Chain {
            chain,
            segment: f.segment as u32,
        },
    });
}

/// The chain a crawler is on, and its place there, in the list of chains as it
/// is now. A hidden line or a portal's cut changes the list, and an index kept
/// from the last tick then names another chain, or a piece that ends before
/// the body. The body stands where its chain is, so the chain it stands on is
/// the one. `None` when no chain is under it.
fn same_chain(world: &World, body: &crate::BodyKinematics, chain: u32, s: f32) -> Option<(u32, f32)> {
    let thick = body.size().y * 0.5;
    let gap = |surface: &crate::SurfaceChain, s: f32| {
        let at = surface.frame_at(s);
        (at.point + at.normal * thick).distance(body.pos)
    };
    let reach = |surface: &crate::SurfaceChain| thick + surface.velocity.length();
    if let Some(surface) = world.chains.get(chain as usize) {
        // The points of a chain that turns or changes shape travel by more
        // than its velocity, so distance does not tell that one apart.
        if surface.turn != 0.0 || surface.deforms() || gap(surface, s) <= reach(surface) {
            return Some((chain, s));
        }
    }
    world.chains.iter().enumerate()
        .filter(|(_, surface)| surface.points.len() >= 2)
        .map(|(index, surface)| (index, surface, surface.project(body.pos).0))
        .map(|(index, surface, s)| (gap(surface, s), reach(surface), index as u32, s))
        .filter(|(gap, reach, ..)| gap <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, _, index, s)| (index, s))
}

/// While falling, the first chain whose rideable side the body's underside
/// touches captures the crawler (adhesion): projection within one
/// half-thickness (+slop) on the `+normal` side. The slop is the body's
/// adhesion reach, so it is the canonical 2 px at the body's `scale`.
fn chain_capture(
    world: &World,
    pos: Vec2,
    vel: Vec2,
    body_thick: f32,
    scale: f32,
) -> Option<(u32, f32)> {
    const CAPTURE_SLOP: f32 = 2.0;
    let slop = CAPTURE_SLOP * scale;
    for (index, surface) in world.chains.iter().enumerate() {
        if surface.points.len() < 2 {
            continue;
        }
        let (s, signed) = surface.project(pos);
        // A crawler that moves away from a chain must stay detached.
        if signed >= 0.0 && signed <= body_thick + slop
            && (vel - surface.velocity).dot(surface.frame_at(s).normal) <= 0.0
        {
            return Some((index as u32, s));
        }
    }
    None
}

/// Push the tick's [`ContactKind::Attachment`] contact while attached — the
/// crawler's semantic support fact. The clung block supplies the source kind
/// and its frame motion; if the probe unexpectedly finds nothing the contact
/// still records the attachment (static, unknown-solid), never silence.
/// Publish the Attachment contact for a crawler stuck to a BLOCK.
///
/// ⭐⭐ THE INVARIANT THIS HALF-IMPLEMENTS, stated because reconstructing it costs
/// twenty minutes: **every exit of `step_crawler` publishes exactly ONE
/// `ContactKind::Attachment`, and it does so by TWO mechanisms.** Five paths call
/// this function; the sixth returns from `crawl_chain`, which pushes its own
/// contact inline. ⇒ a new exit must publish exactly once — and a `step_crawler`
/// that wrapped its body to publish "on every path" would DOUBLE-publish the
/// chain one.
///
/// ⚠ THE TWO ARE NOT A DUPLICATION AND SHOULD NOT BE MERGED. The chain path HAS
/// the geometry (`f.point`, `f.normal` come from the polyline frame) and the
/// surface it is riding; this path must PROBE the world for the block it is clung
/// to, and falls back to zero velocity and an anonymous `GeoId` when nothing
/// answers. Different information, therefore different construction.
/// ⭐ What they DO share is the rule that matters, and they already share it in
/// one place: `impact_speed` is `collision_semantics::closing_speed(vel, normal)`
/// on both roads, because a crawler ATTACHES rather than arrives.
fn publish_attachment_contact(
    motion: &AdhesiveCrawlerMotion,
    world: &World,
    clusters: &BodyClustersMut<'_>,
    contacts: &mut Vec<Contact>,
) {
    let Some(normal) = motion.state.attached_normal(world) else {
        return;
    };
    let half = clusters.kinematics.size() * 0.5;
    let body_thick = half.y;
    let probe = Aabb::new(
        clusters.kinematics.pos - normal * 2.0,
        surface_probe_half(Vec2::new(-normal.y, normal.x), normal, half.x, half.y),
    );
    let clung = world.first_overlapping_block(probe, cling_pred);
    contacts.push(Contact { met: None,
        kind: ContactKind::Attachment,
        point: clusters.kinematics.pos - normal * body_thick,
        normal,
        toi: 0.0,
        surface_velocity: clung.map_or(Vec2::ZERO, |b| b.velocity),
        // Already clung: the crawler is not arriving at this surface.
        impact_speed: crate::collision_semantics::closing_speed(clusters.kinematics.vel, normal),
        involuntary: false,
        source: ContactSource::Block {
            kind: clung.map_or(crate::world::BlockKind::Solid, |b| b.kind),
            id: clung.map_or(crate::geo_id::GeoId::anon(), |b| b.id.clone()),
        },
    });
}

/// Sweep a fall or a floor lunge. The crawler attaches when it finds support.
fn fall_step(
    motion: &mut AdhesiveCrawlerMotion,
    world: &World,
    clusters: &mut BodyClustersMut<'_>,
    frame: MotionFrame,
    dt: f32,
    holds_floor_edge: bool,
    contacts: &mut Vec<Contact>,
    conflicts: &mut Vec<AxisConstraintConflict>,
    mut admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    refusal: &mut Option<crate::frame::thread::Refusal>,
) {
    let sliding = motion.state.is_attached();
    motion.detach();
    clusters.ground.on_ground = false;
    let g = frame.down();

    // Terminal velocity is an equilibrium gravity accelerates up to, never a
    // brake on an over-cap fling (same rule as the axis spine).
    let fall_before = clusters.kinematics.vel.dot(g).max(0.0);
    let cap = motion.params.max_fall_speed.max(fall_before);
    clusters.kinematics.vel += frame.acceleration() * dt;
    let along = clusters.kinematics.vel.dot(g);
    if along > cap {
        clusters.kinematics.vel -= (along - cap) * g;
    }

    // Sweep the frame's SIDE-role world axis first, then its gravity-role
    // axis — the same role classification the shared collision doctrine uses
    // (dominant component decides; an oblique frame sweeps both axes with the
    // full per-axis velocity, classified frame-relatively inside the sweep).
    let gravity_axis = crate::collision_semantics::gravity_axis(g);
    let side_axis = gravity_axis.perpendicular();
    let mut sweep = |clusters: &mut BodyClustersMut<'_>, axis: Axis| {
        let prev_feet_coord = clusters.kinematics.aabb().feet_coord(g);
        let unit = match axis {
            Axis::X => Vec2::X,
            Axis::Y => Vec2::Y,
        };
        let speed = clusters.kinematics.vel.dot(unit);
        let delta = speed * dt;
        let delta_along = if axis == side_axis && holds_floor_edge {
            let stop = super::collision::floor_held_step(
                world, clusters.kinematics.aabb(), g, unit, delta,
                crate::collision_semantics::ContactBands::of(clusters.kinematics.material),
            );
            if stop != delta {
                clusters.kinematics.vel -= unit * speed;
            }
            stop
        } else {
            delta
        };
        // Same seam as the axis spine: a crush is REPORTED and left to the
        // body's owner to interpret.
        conflicts.extend(super::collision::sweep_player_axis_clusters(
            world,
            clusters.kinematics,
            clusters.ground,
            clusters.wall,
            clusters.body_mode,
            clusters.env_contact,
            axis,
            delta_along,
            prev_feet_coord,
            false,
            g,
            contacts,
            &mut admission,
            refusal,
            clusters.carrier,
        ));
    };
    sweep(clusters, side_axis);
    clusters.ground.on_ground = false;
    sweep(clusters, gravity_axis);

    if let Some(chain) = contacts.iter().rev().find_map(|contact| {
        match contact.source { ContactSource::Chain { chain, .. } if contact.kind == ContactKind::Support => Some(chain), _ => None }
    }) {
        let surface = &world.chains[chain as usize];
        let (s, _) = surface.project(clusters.kinematics.pos);
        let pose = surface.frame_at(s);
        clusters.kinematics.pos = pose.point + pose.normal * (clusters.kinematics.canonical_size.y * 0.5 * clusters.kinematics.material.scale() as f32);
        motion.state = CrawlerState::attached_to_chain(chain, s);
        clusters.kinematics.vel = if sliding {
            pose.tangent * clusters.kinematics.vel.dot(pose.tangent)
        } else {
            Vec2::ZERO
        };
        clusters.ground.on_ground = true;
        return;
    }

    // Adhesion: a chain surface the body's underside touches captures the
    // crawler mid-fall — arbitrary-angle attachment through the same geometry
    // the momentum policy rides.
    let body_thick = clusters.kinematics.size().y * 0.5;
    if let Some((chain, s)) = chain_capture(
        world,
        clusters.kinematics.pos,
        clusters.kinematics.vel,
        body_thick,
        clusters.kinematics.material.scale(),
    ) {
        motion.state = CrawlerState::attached_to_chain(chain, s);
        let tangent = world.chains[chain as usize].frame_at(s).tangent;
        clusters.kinematics.vel = if sliding {
            tangent * clusters.kinematics.vel.dot(tangent)
        } else {
            Vec2::ZERO
        };
        clusters.ground.on_ground = true;
        return;
    }

    if clusters.ground.on_ground {
        let landed = contacts
            .iter()
            .rev()
            .find(|contact| contact.kind == ContactKind::Support)
            .map(|contact| contact.normal)
            .unwrap_or_else(|| -g.normalize_or(Vec2::new(0.0, 1.0)));
        motion.state = CrawlerState::attached(landed);
        if sliding {
            clusters.kinematics.vel -= landed * clusters.kinematics.vel.dot(landed);
        } else {
            clusters.kinematics.vel = Vec2::ZERO;
        }
    }
}

/// World-AABB half-extent BOUNDING a box authored in a surface-local basis
/// (`along` on the tangent axis, `across` on the normal axis). Exact for
/// cardinal bases (90° swaps components); a conservative bound for oblique
/// ones — the crawler's probes are covariant constructions, never world-axis
/// cases.
fn surface_probe_half(tangent: Vec2, normal: Vec2, along: f32, across: f32) -> Vec2 {
    Vec2::new(
        (tangent.x * along).abs() + (normal.x * across).abs(),
        (tangent.y * along).abs() + (normal.y * across).abs(),
    )
}

/// Is there a wall within the NEXT CRAWL STEP of the body's leading edge?
fn wall_ahead(
    world: &World,
    pos: Vec2,
    tangent: Vec2,
    body_long: f32,
    body_thick: f32,
    reach: f32,
) -> bool {
    let reach = reach.max(1.0);
    let probe_center = pos + tangent * (body_long + reach * 0.5);
    let normal = Vec2::new(-tangent.y, tangent.x);
    let half = surface_probe_half(tangent, normal, reach * 0.5, body_thick * 0.7);
    let probe = Aabb::new(probe_center, half);
    world.body_overlaps_any(probe, wall_pred)
}

/// The cling block a probe marched from `pos` toward the surface opposite
/// `normal` meets first, within `reach`, whose `normal`-side face lies at or
/// beneath `pos`. The probe spans `along` either side of `pos` along that
/// surface; `None` when no surface is that close.
///
/// ⛔ BENEATH. A block the probe meets beside the body (the wall it is crawling
/// toward) is no surface to seat on: seated on that wall's far face, the body
/// left the room through the ceiling.
///
/// The march only has to FIND the surface — the seat then comes from the block's own face
/// ([`seated_on`]), so it is exact regardless of how coarsely the probe stepped. Deriving the
/// seat from the march distance instead is what produced a permanent 30 Hz shimmer in every
/// crawl: the seat was `body_thick - (d - 0.5)` off the probe, and settling required `d ==
/// body_thick + 0.5` — a half-integer the integer march can never take.
fn surface_toward(world: &World, pos: Vec2, normal: Vec2, along: f32, reach: f32) -> Option<Aabb> {
    let down = -normal;
    let tangent = Vec2::new(-normal.y, normal.x);
    let half = surface_probe_half(tangent, normal, along, 0.75);
    let beneath = |block: &Block| face_of(block.aabb, normal).dot(normal) <= pos.dot(normal) + 0.01;
    (0..=reach as i32).find_map(|i| {
        world
            .first_overlapping_block(Aabb::new(pos + down * i as f32, half), |block| cling_pred(block) && beneath(block))
            .map(|block| block.aabb)
    })
}

/// A point of `surface`'s face on its `normal` side (a cardinal normal).
fn face_of(surface: Aabb, normal: Vec2) -> Vec2 {
    Vec2::new(
        if normal.x >= 0.0 { surface.max.x } else { surface.min.x },
        if normal.y >= 0.0 { surface.max.y } else { surface.min.y },
    )
}

/// The pose seated exactly `body_thick` off `surface`'s `normal`-side face,
/// leaving the TANGENTIAL coordinate alone — seating is a statement about the
/// distance to the surface, and must never undo the crawl's own progress along
/// it.
///
/// Cardinal normals only, which is the block-attachment vocabulary: arbitrary
/// angles are the [`CrawlAttachment::Chain`] case and seat from the polyline's
/// own frame instead.
fn seated_on(surface: Aabb, pos: Vec2, normal: Vec2, body_thick: f32) -> Vec2 {
    let face = face_of(surface, normal);
    // `normal.abs()` is a basis selector for a cardinal normal: 1 on the axis
    // being seated, 0 on the axis being preserved.
    let seated_axis = normal.abs();
    pos * (Vec2::ONE - seated_axis) + (face + normal * body_thick) * seated_axis
}

impl CrawlerParams {
    /// Convert body quantities to world units. Time and ratios stay unchanged.
    pub fn for_material(mut self, material: crate::frame::BodyMaterial) -> Result<Self, crate::frame::NumericFault> {
        let scale = material.scale();
        self.crawl_speed = crate::frame::scale_quantity(self.crawl_speed, scale)?;
        self.max_fall_speed = crate::frame::scale_bound(self.max_fall_speed, scale)?;

        Ok(self)
    }
}
