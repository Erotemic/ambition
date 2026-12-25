//! Surface-follower solver: momentum locomotion over [`SurfaceChain`]s.
//!
//! The ONE new mover. A surface-momentum body is a circle proxy that is
//! either ballistic (`Airborne`) or attached to a surface (`Riding { on, s,
//! v_t }`). While riding, integration is 1-D along the chain's arc
//! length — position is slaved to `s`, velocity is the scalar `v_t` along
//! the tangent — which is what makes ramps, valleys, and loops deterministic
//! and headless-testable. The body's `kin.size` AABB stays authoritative for
//! everything else (hurtboxes, triggers, portals, camera); the circle exists
//! only for surface contact, because a circle rolls cleanly through chain
//! joints and yields an unambiguous tangent frame.
//!
//! Physics rules (v1, deliberately small — the feel pass tunes numbers, the
//! STRUCTURE is the deliverable):
//! - Gravity projects onto the tangent (`g·t̂ * slope_factor`) — slopes accelerate downhill, decelerate uphill. Input accelerates along the tangent up to `top_speed`; slope may exceed it.
//! - Stick rules. On a straight run: shed the surface when gravity does not meaningfully press the body on (`L = g·(-n̂) < press threshold`) AND `|v_t| < min_stick_speed` — walls and ceilings hold only a fast body. At a CONVEX joint (surface bends away from the rideable side, `cross(t_i, t_j) > 0`): launch when the centripetal demand `v_t²·θ / r_smooth` exceeds what the pressing load can supply (`stick_factor · max(L, 0)`). Concave joints (loop interiors) always follow — the surface can push.
//! - No pushout: all airborne motion is swept to TOI; landing snaps only by the contact-range discipline; nothing teleports. A deflected body SLIDES its remaining tick along the surviving velocity (bounded sub-sweeps) — dropping the remainder froze bodies against non-attachable contacts while velocity kept integrating.
//! - Chains are one-sided: a body approaching from the back side passes through. A solid [`Block`](crate:world:Block) IS a surface too — its exterior boundary is a closed rectangular chain ([`Block:boundary_chain`](crate:world:Block:boundary_chain)), so the ONE riding model covers authored chains and ordinary room geometry alike: a momentum body lands on, runs along, and jumps from block floors with the same stick/joint rules. Block corners are convex joints whose entered face carries no pressing load, so walking off an edge launches (correct) and a body can never wrap around a block by accident.
//! - Landing is load-bearing: an airborne body ATTACHES only to a surface gravity presses it onto (`g·(-n̂) > 0` — floors and up-slopes in the local gravity frame). Walls and ceilings hit from the air deflect (the into-surface velocity dies, flight continues) — wall/ceiling riding is reached by CONTINUITY (riding through a loop or an authored curve), never by bonking into a corridor roof. Frame-agnostic by construction. One-ways/hazards/pogo/rebound blocks are gameplay-layer concerns, not follower collision (same split as the kinematic sweep).
//!
//! Everything here is vector math — no cardinal-axis assumptions — so the C4
//! rotation rig holds by construction (see tests).

use parry2d::{
    math::{Pose, Vector},
    query::{self, ShapeCastOptions},
    shape::{Ball, Segment},
};

use crate::collision_semantics::{is_full_collision_surface, Contact, ContactSource};
use crate::frame::{
    material_cast::MaterialCast,
    thread::{MaterialPrimitive, MotionAdmission},
};
use crate::world::{MaterialCollider, SurfaceChain, SurfaceFrame, SurfacePort, World};
use crate::{MotionFrame, Vec2};

/// The radius that puts the ride circle's foot at the body's foot.
pub(super) fn body_radius(size: Vec2) -> f32 {
    size.y * 0.5
}

/// Motion-feel parameters for a surface-momentum body. RON-authorable on the
/// archetype row (the gameplay layer hydrates these; the kernel just consumes).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct MomentumParams {
    /// Input acceleration along the tangent while riding (px/s²).
    pub ground_accel: f32,
    /// Deceleration when input opposes the current `v_t` (px/s²).
    pub brake: f32,
    /// Hands-off tangent friction while riding (px/s²).
    pub friction: f32,
    /// Multiplier on the gravity-tangent projection (1.0 = physical).
    pub slope_factor: f32,
    /// Input-driven speed cap along the tangent (slopes may exceed it).
    pub top_speed: f32,
    /// Airborne input acceleration along the gravity-side axis (px/s²).
    pub air_accel: f32,
    /// Jump launch speed along the surface normal (px/s).
    pub jump_speed: f32,
    /// How much of the pressing load convex joints can spend as centripetal
    /// hold (1.0 = physical; >1 is sticky, <1 is slippery).
    pub stick_factor: f32,
    /// Below this speed, surfaces gravity does not press the body onto
    /// (walls, ceilings) shed it.
    pub min_stick_speed: f32,
}

impl Default for MomentumParams {
    fn default() -> Self {
        Self {
            ground_accel: 700.0,
            brake: 1800.0,
            friction: 400.0,
            slope_factor: 1.0,
            top_speed: 900.0,
            air_accel: 500.0,
            jump_speed: 640.0,
            stick_factor: 1.5,
            min_stick_speed: 240.0,
        }
    }
}

/// Which world surface a riding body is attached to. An authored chain and a
/// solid block's exterior boundary are the SAME thing to the solver — a
/// polyline with one-sided outward normals — so `Riding` names either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceRef {
    /// `world.chains[i]`.
    Chain(usize),
    /// The exterior boundary of `world.blocks[i]`
    /// ([`crate::world::Block::boundary_chain`]).
    Block(usize),
}

/// The half-edge (route occurrence + travel direction) by which a rider last
/// left an authored [`crate::world::SurfaceJunction`].
///
/// A junction whose ports are coincident occurrences of one point (a loop
/// mouth) offers the SAME half-edge set on every visit. Without memory, a
/// held steering bias re-selects the lap-opening half-edge on every pass and
/// the rider orbits forever. Remembering the last departure lets the solver
/// refuse to re-offer, to a biased rider, the exact half-edge it most
/// recently left this junction by — "don't take the same door you just came
/// through" — while the authored default continuation is never suppressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteDeparture {
    /// Index of the authored chain that owns the departed half-edge.
    pub chain: usize,
    /// The junction-port vertex the half-edge leaves from.
    pub vertex: usize,
    /// `+1` = increasing arc length, `-1` = decreasing.
    pub direction: i8,
}

/// Segments in another non-zero depth lane that overlapped the body when it
/// became airborne. Airborne collision is otherwise lane-blind, but these spans
/// stay suppressed until the body separates from them so launch cannot
/// immediately snag geometry it was already intersecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcclusionSpan {
    /// Index of the occluded chain in `world.chains`.
    pub chain: usize,
    /// First segment of the coincident run (inclusive).
    pub first_segment: usize,
    /// Last segment of the coincident run (inclusive).
    pub last_segment: usize,
}

/// Collection order is deterministic (chain index, then segment index), so an overflow drops
/// the same spans on every replay.
pub const MAX_OCCLUSION_SPANS: usize = 4;

/// The set of [`OcclusionSpan`]s an airborne body is suppressing, packed
/// front-to-back. Empty while riding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DepthOcclusions {
    spans: [Option<OcclusionSpan>; MAX_OCCLUSION_SPANS],
}

impl DepthOcclusions {
    /// Record a span; silently drops overflow beyond [`MAX_OCCLUSION_SPANS`].
    pub fn push(&mut self, span: OcclusionSpan) {
        if let Some(slot) = self.spans.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(span);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = OcclusionSpan> + '_ {
        self.spans.iter().flatten().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(Option::is_none)
    }

    fn occludes(&self, chain: usize, segment: usize) -> bool {
        self.iter().any(|span| {
            span.chain == chain && (span.first_segment..=span.last_segment).contains(&segment)
        })
    }

    /// Drop every span the predicate rejects, keeping the pack order.
    fn retain(&mut self, mut keep: impl FnMut(OcclusionSpan) -> bool) {
        let mut packed = Self::default();
        for span in self.iter() {
            if keep(span) {
                packed.push(span);
            }
        }
        *self = packed;
    }
}

/// Where the body is relative to the world's surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceMotion {
    Airborne,
    /// Attached to the surface `on` at arc length `s`, moving at scalar
    /// speed `v_t` along the tangent (signed: + = increasing arc length).
    Riding {
        on: SurfaceRef,
        s: f32,
        v_t: f32,
    },
}

/// The surface-momentum body: a circle proxy + the motion state.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceBody {
    /// Circle center (world).
    pub pos: Vec2,
    /// World velocity. Authoritative while `Airborne`; DERIVED (published for
    /// observers) while `Riding`.
    pub vel: Vec2,
    pub radius: f32,
    /// Simulated-depth lane of the segment last ridden.
    ///
    /// While riding it tracks the surface; while airborne it is retained as a
    /// PREFERENCE, not a filter: airborne collision is lane-blind (see
    /// [`OcclusionSpan`]), and the lane only breaks landing ties — when two
    /// surfaces are reached as the same contact, the layer the body last rode
    /// wins over the base plane, which wins over a foreign lane. Route
    /// traversal changes lanes while riding, and ordinary solid blocks remain
    /// depth-agnostic.
    pub depth_lane: i8,
    pub motion: SurfaceMotion,
    /// See [`RouteDeparture`]: the junction half-edge most recently taken,
    /// consulted to keep a held steering bias from re-opening the same lap.
    pub route_memory: Option<RouteDeparture>,
    /// See [`OcclusionSpan`]: foreign-lane track this flight launched
    /// coincident with, non-collidable until the body separates from it.
    pub occlusions: DepthOcclusions,
}

impl SurfaceBody {
    #[allow(dead_code, reason = "fixture constructor for kernel-private tests")]
    pub fn new(pos: Vec2, radius: f32) -> Self {
        Self {
            pos,
            vel: Vec2::ZERO,
            radius,
            depth_lane: 0,
            motion: SurfaceMotion::Airborne,
            route_memory: None,
            occlusions: DepthOcclusions::default(),
        }
    }

    pub fn riding(&self) -> bool {
        matches!(self.motion, SurfaceMotion::Riding { .. })
    }
}

/// Per-tick controller intent (the body enforces — two-port discipline).
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceInputs {
    /// Controller intent in the body's current acceleration-relative frame:
    /// `+x` is local side/right and `+y` is local down/toward-feet.
    ///
    /// The solver receives this artifact unchanged from the common kernel
    /// boundary and uses the supplied [`MotionFrame`] for every world-space
    /// interpretation. No movement policy is allowed to reinterpret raw screen
    /// input or construct a private control frame.
    pub local_axes: crate::reference_frame::LocalAxes,
    pub jump_pressed: bool,
}

/// One frame of surface-momentum physics in the body's current acceleration
/// frame. The exact same [`MotionFrame`] is supplied to every movement policy;
/// this solver never reconstructs a private gravity/reference frame.
pub(crate) fn step_surface_body(
    body: &mut SurfaceBody,
    world: &World,
    params: &MomentumParams,
    frame: MotionFrame,
    inputs: SurfaceInputs,
    dt: f32,
    mut contacts: Option<&mut Vec<Contact>>,
    portals: Option<MotionAdmission<'_>>,
) {
    if dt <= 0.0 {
        return;
    }
    match body.motion {
        SurfaceMotion::Riding { on, s, v_t } => {
            step_riding(
                body,
                world,
                params,
                frame,
                inputs,
                dt,
                on,
                s,
                v_t,
                contacts.as_deref_mut(),
                portals,
            );
        }
        SurfaceMotion::Airborne => {
            step_airborne(
                body,
                world,
                params,
                frame,
                inputs,
                dt,
                contacts.as_deref_mut(),
                portals,
            );
        }
    }
}

/// Materialize the chain a [`SurfaceRef`] names. `None` when the referenced
/// surface no longer exists (room rebuilt under the rider — go airborne).
fn resolve_surface(world: &World, on: SurfaceRef) -> Option<std::borrow::Cow<'_, SurfaceChain>> {
    match on {
        SurfaceRef::Chain(i) => world.chains.get(i).map(std::borrow::Cow::Borrowed),
        SurfaceRef::Block(i) => {
            let block = world.blocks.get(i)?;
            // One-way platforms are rideable: the airborne sweep only lands on
            // their head face, and once attached the boundary chain rides like
            // any block (walking off an edge sheds at the corner as usual).
            let rideable = is_full_collision_surface(block.kind)
                || matches!(block.kind, crate::world::BlockKind::OneWay);
            if !rideable {
                return None;
            }
            Some(std::borrow::Cow::Owned(block.boundary_chain()))
        }
    }
}

/// The identity of the surface under a ride: the `GeoId` of a block, the name
/// of a chain. Zero for a body in the air and for a surface with no identity
/// (fixture geometry), whose index is then taken as it is.
pub(crate) fn surface_key(world: &World, motion: SurfaceMotion) -> u64 {
    let SurfaceMotion::Riding { on, .. } = motion else {
        return 0;
    };
    match on {
        SurfaceRef::Chain(i) => world.chains.get(i).map_or(0, chain_key),
        SurfaceRef::Block(i) => world.blocks.get(i).map_or(0, block_key),
    }
}

fn block_key(block: &crate::world::Block) -> u64 {
    if block.id.source == crate::GeoSource::Anon {
        return 0;
    }
    key_of(&block.id)
}

fn chain_key(chain: &SurfaceChain) -> u64 {
    if chain.name.is_empty() {
        return 0;
    }
    key_of(&chain.name)
}

fn key_of(identity: &impl std::hash::Hash) -> u64 {
    let mut hasher = ambition_snapshot::hash::PortableHasher::new();
    identity.hash(&mut hasher);
    std::hash::Hasher::finish(&hasher)
}

/// Find again the surface a rider is on, before anything reads its index.
///
/// A broken monitor, a portal's cut or an overlay's block changes the list of
/// surfaces, and an index kept from the last tick then names another one. The
/// position of a rider follows its surface, so the wrong one carried the body
/// across the act. The ride goes on where the same surface is under the body
/// now; with none there, the body is in the air.
pub(crate) fn follow_ground(world: &World, ride: &mut super::SurfaceMomentumMotion, pos: Vec2, size: Vec2) {
    let SurfaceMotion::Riding { on, s, v_t } = ride.state else {
        return;
    };
    if ride.ground == 0 || surface_key(world, ride.state) == ride.ground {
        return;
    }
    let radius = body_radius(size);
    let candidates: Vec<SurfaceRef> = match on {
        SurfaceRef::Chain(_) => world.chains.iter().enumerate()
            .filter(|(_, chain)| chain_key(chain) == ride.ground)
            .map(|(i, _)| SurfaceRef::Chain(i)).collect(),
        SurfaceRef::Block(_) => world.blocks.iter().enumerate()
            .filter(|(_, block)| block_key(block) == ride.ground)
            .map(|(i, _)| SurfaceRef::Block(i)).collect(),
    };
    // The surface can have moved since the body was put on it, and a cut
    // leaves pieces with the name of the whole: the nearest is the one.
    let found = candidates.into_iter().filter_map(|on| {
        let surface = resolve_surface(world, on)?;
        let surface = surface.as_ref();
        let gap = |s: f32| {
            let face = surface.frame_at(s);
            (face.point + face.normal * radius).distance(pos)
        };
        let reach = radius + surface.velocity.length();
        let s = if gap(s) <= reach { s } else { surface.project(pos).0 };
        (gap(s) <= reach).then(|| (gap(s), on, s))
    }).min_by(|a, b| a.0.total_cmp(&b.0));
    // A junction is named by the old index too.
    ride.route_memory = None;
    ride.state = found.map_or(SurfaceMotion::Airborne, |(_, on, s)| SurfaceMotion::Riding { on, s, v_t });
}

/// The contact source a ride on `on` reports (chains carry their segment;
/// blocks carry their kind, matching the kinematic sweep's vocabulary).
fn ride_contact_source(world: &World, on: SurfaceRef, segment: usize) -> ContactSource {
    match on {
        SurfaceRef::Chain(i) => ContactSource::Chain {
            chain: i as u32,
            segment: segment as u32,
        },
        SurfaceRef::Block(i) => ContactSource::Block {
            kind: world.blocks[i].kind,
            id: world.blocks[i].id.clone(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn step_riding(
    body: &mut SurfaceBody,
    world: &World,
    params: &MomentumParams,
    motion_frame: MotionFrame,
    inputs: SurfaceInputs,
    dt: f32,
    on: SurfaceRef,
    s: f32,
    mut v_t: f32,
    mut contacts: Option<&mut Vec<Contact>>,
    portals: Option<MotionAdmission<'_>>,
) {
    let gravity = motion_frame.acceleration();
    let run = inputs.local_axes.x.clamp(-1.0, 1.0);
    let (on, s) =
        match choose_route_branch_at_rest(world, on, s, v_t, motion_frame, inputs.local_axes.vec())
        {
            Some((rest_on, rest_s, taken)) => {
                // A route chosen from rest is a departure like any other: record
                // it so a held bias cannot re-open the same lap at the far
                // occurrence of this junction.
                body.route_memory = Some(taken);
                (rest_on, rest_s)
            }
            None => (on, s),
        };
    let Some(chain) = resolve_surface(world, on) else {
        body.motion = SurfaceMotion::Airborne;
        return;
    };
    let chain = chain.as_ref();
    // Arc length alone is ambiguous exactly at a polyline joint: `frame_at`
    // resolves the segment before the join, even when the segment after it is
    // the only load-bearing branch. At speed that ambiguity is resolved by
    // travel direction. At rest, resolve it by controller intent and finally by
    // gravity support. Otherwise a body stopped on a ramp/loop vertex can be
    // classified against a wall-like segment, shed to Airborne, and lose jump,
    // crouch, and walking while appearing to stand on the edge.
    let stabilized_s = stabilize_joint_rest(chain, s, v_t, run, gravity);
    let frame = chain.frame_at(stabilized_s);
    body.depth_lane = chain.segment_depth(frame.segment);
    if stabilized_s != s {
        // Riding position is slaved to the selected surface frame. Move around
        // the tiny joint ambiguity before a jump or zero-distance step consumes
        // it; the displacement is one representable arc nudge, not a pushout.
        body.pos = frame.point + frame.normal * body.radius;
    }
    let s = stabilized_s;

    // Jump: leave along the outward normal (+n̂ points off the surface,
    // toward the body side), keeping the tangent momentum.
    if inputs.jump_pressed {
        body.vel = v_t * frame.tangent + params.jump_speed * frame.normal;
        body.occlusions =
            collect_occlusions(world, body.pos, body.radius, body.depth_lane, body.vel, dt);
        body.motion = SurfaceMotion::Airborne;
        // One airborne substep so the jump moves this frame.
        step_airborne(
            body,
            world,
            params,
            motion_frame,
            SurfaceInputs::default(),
            dt,
            contacts,
            portals,
        );
        return;
    }

    // 1) Tangent dynamics: input (capped), slope (uncapped), friction.
    if run.abs() > 0.1 {
        let opposing = run.signum() != v_t.signum() && v_t.abs() > 1.0;
        let accel = if opposing {
            params.brake
        } else {
            params.ground_accel
        };
        let before = v_t;
        v_t += run * accel * dt;
        // Input never pushes past top_speed; slope-earned speed is preserved.
        let cap = params.top_speed.max(before.abs());
        v_t = v_t.clamp(-cap, cap);
    } else {
        v_t = approach(v_t, 0.0, params.friction * dt);
    }
    // Slope force evaluated at the MIDPOINT of the step's arc — cancels the
    // first-order energy drift a start-of-step evaluation pumps into every
    // joint crossing (downhill accel applied across the flat, etc).
    let mid = chain.frame_at(s + v_t * dt * 0.5);
    let slope_accel = gravity.dot(mid.tangent) * params.slope_factor;
    v_t += slope_accel * dt;

    // A portal can remove the support under the circle. Probe from the
    // surface seat so lift from body righting does not affect the result.
    let seat = frame.point + frame.normal * body.radius;
    let support_is_open =
        portal_travel_is_clear(world, seat, body.radius, -frame.normal, dt, motion_frame.down(), portals);
    let press = gravity.dot(-frame.normal); // >0: gravity pushes body onto surface
    let press_threshold = 0.25 * gravity.length();
    if support_is_open || (press < press_threshold && v_t.abs() < params.min_stick_speed) {
        shed(body, world, chain, frame.tangent, v_t, dt);
        step_airborne(
            body,
            world,
            params,
            motion_frame,
            SurfaceInputs::default(),
            dt,
            contacts,
            portals,
        );
        return;
    }

    // 2b) OBSTRUCTION. A rider knows the chain under it and nothing else, so a
    // solid block standing in its path was invisible: a momentum character ran
    // straight through the wall of any room built out of blocks and off the edge
    // of the world. (Found by putting Sanic in the versus arena — he
    // left it.) The airborne arm has always swept solids; this is the same sweep
    // on the riding arm.
    //
    // The ridden surface cannot report itself: travel is tangential, so
    // `delta · n == 0` and the "moving away from / along the face" filter drops
    // it. What survives is genuine geometry ahead.
    //
    // A CHAIN is an authored route, so the blocks it was DRAWN OVER are not
    // obstructions — treating them as such pins a rider mid-course, which is
    // what the Sanic speedway oracles fail on. But a block the chain was NOT
    // drawn over is an ordinary wall, and a room that mixes a guide chain with
    // block walls is a perfectly plausible LDtk composition (L5).
    //
    // So the discriminator is COINCIDENCE, not surface type: a hit whose contact
    // point lies on the ridden chain is the same surface the chain represents,
    // and anything else is genuinely in the way. Riding a block needs no such
    // test — its own faces are already filtered out by "moving away from / along
    // the face".
    let mut travel = v_t * dt;
    let mut obstruction: Option<CircleHit> = None;
    if travel.abs() > 1.0e-6 {
        let delta = frame.tangent * travel;
        let foreign_chain = match on {
            SurfaceRef::Chain(ridden) => first_foreign_chain_hit(
                world,
                body.pos,
                body.radius,
                body.depth_lane,
                delta,
                ridden,
            ),
            _ => None,
        };
        let block = first_block_hit(world, body.pos, body.radius, delta, motion_frame.down());
        let nearest = match (foreign_chain, block) {
            (Some(c), Some(b)) => Some(if b.toi < c.toi { b } else { c }),
            (c, b) => c.or(b),
        };
        if let Some(hit) = nearest.filter(|_| {
            !portal_travel_is_clear(world, body.pos, body.radius, delta, dt, motion_frame.down(), portals)
        }) {
            let coincident = matches!(on, SurfaceRef::Chain(_))
                && hit_lies_on_chain(
                    chain,
                    body.pos + delta * hit.toi,
                    hit.contact_normal,
                    body.radius,
                );
            if hit.toi < 1.0 && !coincident {
                travel *= hit.toi;
                obstruction = Some(hit);
            }
        }
    }

    // 3) Advance along the arc, applying the joint rule at every crossed join.
    match advance_riding(
        world,
        on,
        stabilized_s,
        travel,
        v_t,
        motion_frame,
        params,
        body.radius,
        inputs.local_axes.vec(),
        &mut body.route_memory,
    ) {
        RideOutcome::Riding {
            on: new_on,
            s: new_s,
            v_t: new_v_t,
        } => {
            let Some(final_chain) = resolve_surface(world, new_on) else {
                body.motion = SurfaceMotion::Airborne;
                return;
            };
            let final_chain = final_chain.as_ref();
            let f = final_chain.frame_at(new_s);
            // A body that ran into something keeps NONE of the speed it was
            // carrying into it. Letting the tangent survive parks the rider
            // against the wall re-colliding every tick at full speed, which
            // reads as a body vibrating in place — and any residual re-enters
            // the sweep next tick and clamps to zero travel anyway.
            let new_v_t = if obstruction.is_some() { 0.0 } else { new_v_t };
            body.pos = f.point + f.normal * body.radius;
            body.vel = new_v_t * f.tangent + per_frame_to_per_sec(final_chain.velocity, dt);
            body.depth_lane = final_chain.segment_depth(f.segment);
            body.motion = SurfaceMotion::Riding {
                on: new_on,
                s: new_s,
                v_t: new_v_t,
            };
            if let (Some(hit), Some(sink)) = (&obstruction, contacts.as_deref_mut()) {
                sink.push(Contact { met: None,
                    kind: crate::collision_semantics::classify_contact_normal(
                        hit.contact_normal,
                        motion_frame.down(),
                    ),
                    point: body.pos - hit.contact_normal * body.radius,
                    normal: hit.contact_normal,
                    toi: hit.toi,
                    surface_velocity: hit.surface_velocity,
                    impact_speed: crate::collision_semantics::closing_speed(
                        body.vel,
                        hit.contact_normal,
                    ),
                    involuntary: false,
                    source: hit.source.clone(),
                });
            }
            if let Some(sink) = contacts.as_deref_mut() {
                sink.push(Contact { met: None,
                    kind: crate::collision_semantics::ContactKind::Support,
                    point: f.point,
                    normal: f.normal,
                    toi: 0.0,
                    surface_velocity: final_chain.velocity,
                    impact_speed: crate::collision_semantics::closing_speed(body.vel, f.normal),
                    involuntary: false,
                    source: ride_contact_source(world, new_on, f.segment),
                });
            }
        }
        RideOutcome::Launch {
            on: launch_on,
            frame,
            v_t: launch_v_t,
            consumed,
        } => {
            let Some(launch_chain) = resolve_surface(world, launch_on) else {
                body.motion = SurfaceMotion::Airborne;
                return;
            };
            let launch_chain = launch_chain.as_ref();
            body.pos = frame.point + frame.normal * body.radius;
            body.depth_lane = launch_chain.segment_depth(frame.segment);
            shed(body, world, launch_chain, frame.tangent, launch_v_t, dt);
            // Finish the tick ballistically, exactly like the jump branch.
            // Dropping the unspent time here parked a launched body AT the
            // joint while its speed stayed intact; the next tick re-attached
            // it at the same arc and launched again — an every-tick
            // attach/shed limit cycle with the position pinned to the pixel.
            let dt_left = dt * (1.0 - consumed).clamp(0.0, 1.0);
            if dt_left > 0.0 {
                step_airborne(
                    body,
                    world,
                    params,
                    motion_frame,
                    SurfaceInputs::default(),
                    dt_left,
                    contacts,
                    portals,
                );
            }
        }
    }
}

/// Where a ball moving by `delta` first meets the world: a chain's riding
/// side or a solid block, by the same sweep a surface rider flies with.
///
/// For things that are not riders but should land where a rider lands (a
/// scattered ring, a thrown prop): swept against boxes alone they fell
/// through every hill, loop and slope a level drew with chains.
pub fn sweep_ball(world: &World, center: Vec2, radius: f32, delta: Vec2, down: Vec2) -> Option<BallHit> {
    first_circle_hit(world, center, radius, 0, delta, &DepthOcclusions::default(), down).map(ball_hit)
}

/// Sweep a ball against room blocks and chains in its lane.
pub fn sweep_ball_in_lane(
    world: &World, center: Vec2, radius: f32, delta: Vec2, down: Vec2, lane: i8,
) -> Option<BallHit> {
    let chain = first_chain_hit(world, center, radius, lane, delta, |chain, segment| {
        let depth = world.chains[chain].segment_depth(segment);
        depth == 0 || depth == lane
    });
    choose_circle_hit(chain, first_block_hit(world, center, radius, delta, down), delta).map(ball_hit)
}

fn ball_hit(hit: CircleHit) -> BallHit {
    BallHit { toi: hit.toi, normal: hit.contact_normal, surface_delta: hit.surface_velocity }
}

/// The first contact of a ball sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BallHit {
    pub toi: f32,
    pub normal: Vec2,
    /// Displacement of the surface in one simulation step.
    pub surface_delta: Vec2,
}

/// Does the ground a rider walks on stop being walkable within `distance` of
/// arc ahead, toward local side `facing` (`+1` = the frame's side axis)?
///
/// "Stops being walkable" is what a walker would meet there: the open end of
/// its chain (a pit lip), a surface that turns steeply DOWN (the corner of a
/// block's top face), or one that turns steeply UP (a wall, or a loop it could
/// not climb). The ride itself is surface-relative, so this is asked along the
/// surface too, and a hill is ground all the way over.
///
/// A body that is not riding has no ground to run out of: `false`.
pub fn ground_ends_ahead(
    world: &World,
    motion: &SurfaceMotion,
    frame: MotionFrame,
    facing: f32,
    distance: f32,
) -> bool {
    /// Steeper than this (about 50 degrees) is not walking ground.
    const STEEP: f32 = 0.75;
    const SAMPLES: usize = 4;
    let SurfaceMotion::Riding { on, s, .. } = *motion else {
        return false;
    };
    let Some(chain) = resolve_surface(world, on) else {
        return false;
    };
    let chain = chain.as_ref();
    let total = chain.total_length();
    if total <= 0.0 {
        return false;
    }
    // Which way along the arc "ahead" is: the tangent here, oriented to the
    // body's facing in its own frame.
    let here = chain.frame_at(s).tangent;
    let along = if here.dot(frame.side()) * facing.signum() >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let down = frame.down();
    (1..=SAMPLES).any(|i| {
        let probe = s + along * distance * i as f32 / SAMPLES as f32;
        if !chain.closed && !(0.0..=total).contains(&probe) {
            return true;
        }
        let heading = chain.frame_at(probe).tangent * along;
        heading.dot(down).abs() > STEEP
    })
}

/// Resolve an explicitly authored route junction while stationary.
///
/// Arc-length state still identifies which occurrence the rider reached, so a
/// neutral stick preserves that route. A meaningful 2-D direction may select a
/// different coincident occurrence and outgoing half-edge before acceleration
/// is applied. This is what makes "hold up into the loop / hold down onto the
/// lower ramp" work even from a dead stop at the switch.
fn choose_route_branch_at_rest(
    world: &World,
    on: SurfaceRef,
    s: f32,
    v_t: f32,
    frame: MotionFrame,
    local_axis: Vec2,
) -> Option<(SurfaceRef, f32, RouteDeparture)> {
    let SurfaceRef::Chain(chain_index) = on else {
        return None;
    };
    if v_t.abs() > 1.0e-3
        || local_axis.length_squared() <= ROUTE_BIAS_DEADZONE * ROUTE_BIAS_DEADZONE
    {
        return None;
    }
    let chain = world.chains.get(chain_index)?;
    let total = chain.total_length();
    let s = if chain.closed {
        s.rem_euclid(total)
    } else {
        s.clamp(0.0, total)
    };
    let desired = frame.to_world(local_axis).normalize_or_zero();
    let mut current_vertex = None;
    let mut ports = None;
    for vertex in 0..chain.points.len() {
        let vertex_s = chain.arc_at_vertex(vertex);
        if (s - vertex_s).abs() <= joint_nudge(vertex_s) * 2.0 {
            if let Some(found) = route_junction_ports(world, chain_index, vertex) {
                current_vertex = Some(vertex);
                ports = Some(found);
                break;
            }
        }
    }
    let current_vertex = current_vertex?;
    let ports = ports?;
    let mut best: Option<(f32, RouteBranch)> = None;
    for port in ports {
        for mut branch in outgoing_route_branches(world, port) {
            branch.is_default = port.chain == chain_index && port.vertex == current_vertex;
            let score = branch.heading.dot(desired);
            let replace = match best {
                None => true,
                Some((best_score, best_branch)) => {
                    score > best_score + ROUTE_SWITCH_MARGIN
                        || ((score - best_score).abs() <= ROUTE_SWITCH_MARGIN
                            && branch.is_default
                            && !best_branch.is_default)
                }
            };
            if replace {
                best = Some((score, branch));
            }
        }
    }
    let (_, branch) = best?;
    let target = resolve_surface(world, branch.on)?;
    let target = target.as_ref();
    let vertex_s = target.arc_at_vertex(branch.vertex);
    let nudge = joint_nudge(vertex_s);
    let selected = vertex_s + branch.direction * nudge;
    let selected = if target.closed {
        selected.rem_euclid(target.total_length())
    } else {
        selected.clamp(0.0, target.total_length())
    };
    let SurfaceRef::Chain(branch_chain) = branch.on else {
        return None;
    };
    let taken = RouteDeparture {
        chain: branch_chain,
        vertex: branch.vertex,
        direction: if branch.direction >= 0.0 { 1 } else { -1 },
    };
    Some((branch.on, selected, taken))
}

/// Resolve the branch ambiguity of a stationary body exactly on an interior
/// surface joint.
///
/// Moving bodies stay on the joint so [`advance_riding`] owns the crossing and
/// convex/concave launch rule. At rest, choose the adjacent branch with stronger
/// gravity support, then use run intent as the tie-breaker. Open endpoints remain
/// governed by the normal launch rule.
fn stabilize_joint_rest(chain: &SurfaceChain, s: f32, v_t: f32, run: f32, gravity: Vec2) -> f32 {
    let count = chain.segment_count();
    if count < 2 {
        return s;
    }
    let total = chain.total_length();
    let s = if chain.closed {
        s.rem_euclid(total)
    } else {
        s.clamp(0.0, total)
    };

    // Moving crossings belong to `advance_riding`; only zero-speed joints are ambiguous here.
    const SPEED_EPS: f32 = 1.0e-3;
    if v_t.abs() > SPEED_EPS {
        return s;
    }

    let choose_direction = |prev: usize, next: usize| -> f32 {
        const INPUT_EPS: f32 = 0.1;
        const PRESS_EPS: f32 = 1.0e-3;
        let prev_press = gravity.dot(-chain.normal(prev));
        let next_press = gravity.dot(-chain.normal(next));
        if next_press > prev_press + PRESS_EPS {
            return 1.0;
        }
        if prev_press > next_press + PRESS_EPS {
            return -1.0;
        }
        if run.abs() > INPUT_EPS {
            return run.signum();
        }
        // Ties preserve the historical/pre-join branch. This keeps a body at a
        // symmetric valley deterministic until input supplies a side.
        -1.0
    };

    let nudge_onto = |joint_s: f32, direction: f32| -> f32 {
        let nudge = joint_nudge(joint_s.max(0.0));
        if chain.closed {
            (joint_s + direction * nudge).rem_euclid(total)
        } else {
            (joint_s + direction * nudge).clamp(0.0, total)
        }
    };

    let mut joint_s = 0.0;
    for next in 1..count {
        joint_s += chain.segment_length(next - 1);
        let tolerance = joint_nudge(joint_s) * 2.0;
        if (s - joint_s).abs() <= tolerance {
            return nudge_onto(joint_s, choose_direction(next - 1, next));
        }
    }

    if chain.closed {
        let tolerance = joint_nudge(total) * 2.0;
        if s <= tolerance || total - s <= tolerance {
            let direction = choose_direction(count - 1, 0);
            return nudge_onto(0.0, direction);
        }
    }

    s
}

/// Is `s` clamped to an OPEN chain's endpoint with the body's tangential velocity
/// pointing off it?
///
/// `SurfaceChain::project` clamps arc length into `[0, total_length]`, so a body
/// that is physically past the end still projects TO the end. Landing there
/// re-attaches it at the last vertex, the ride step launches it off the same
/// vertex next tick, and the pair form a two-frame limit cycle: the body hovers
/// at the lip with its position frozen. Closed chains (and every block boundary)
/// have no ends and are never affected.
fn leaving_an_open_end(chain: &SurfaceChain, s: f32, v_t: f32) -> bool {
    if chain.closed {
        return false;
    }
    // `project_to_segment` deliberately nudges a shared endpoint onto the exact
    // segment reported by the sweep. The endpoint guard must use at least that
    // same scale or an outward-moving body can reattach one nudge before the
    // end and hover at the lip forever.
    let total = chain.total_length();
    let end_eps = joint_nudge(total) * 2.0;
    // A body landing exactly on an endpoint with v_t pointing INWARD (or at rest)
    // is a legitimate landing at the tip of a ramp, and must still attach.
    (s <= end_eps && v_t < 0.0) || (s >= total - end_eps && v_t > 0.0)
}

/// Leave the surface with the tangent momentum (plus the chain's own motion),
/// recording the foreign-lane track this launch is coincident with so the
/// flight passes it instead of snagging it (see [`OcclusionSpan`]).
fn shed(
    body: &mut SurfaceBody,
    world: &World,
    chain: &SurfaceChain,
    tangent: Vec2,
    v_t: f32,
    dt: f32,
) {
    body.vel = v_t * tangent + per_frame_to_per_sec(chain.velocity, dt);
    body.occlusions =
        collect_occlusions(world, body.pos, body.radius, body.depth_lane, body.vel, dt);
    body.motion = SurfaceMotion::Airborne;
}

/// `SurfaceChain::velocity` is a per-frame delta (Block semantics); observers
/// and launches want px/s.
fn per_frame_to_per_sec(per_frame: Vec2, dt: f32) -> Vec2 {
    if dt > 0.0 {
        per_frame / dt
    } else {
        Vec2::ZERO
    }
}

enum RideOutcome {
    Riding {
        on: SurfaceRef,
        s: f32,
        v_t: f32,
    },
    /// Exact departure frame from the branch being LEFT. Recomputing
    /// `frame_at(s)` at a joint is ambiguous and can substitute the entered
    /// wall tangent for the floor tangent, turning "walk off" into "drop down
    /// the wall" or another reattachment loop.
    Launch {
        on: SurfaceRef,
        frame: SurfaceFrame,
        v_t: f32,
        /// Fraction of this tick's arc distance already walked before the
        /// launch. The caller finishes the remaining `dt * (1 - consumed)`
        /// ballistically so a launch never freezes the frame's motion.
        consumed: f32,
    },
}

fn departure_frame(chain: &SurfaceChain, s: f32, segment: usize) -> SurfaceFrame {
    let point = chain.frame_at(s).point;
    let tangent = chain.tangent(segment);
    SurfaceFrame {
        point,
        tangent,
        normal: Vec2::new(tangent.y, -tangent.x),
        segment,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResolvedPort {
    chain: usize,
    vertex: usize,
}

fn resolve_port(owner_chain: usize, port: SurfacePort) -> ResolvedPort {
    match port {
        SurfacePort::Local(vertex) => ResolvedPort {
            chain: owner_chain,
            vertex,
        },
        SurfacePort::Chain { chain, vertex } => ResolvedPort { chain, vertex },
    }
}

/// Find the authored route switch that contains this exact chain/vertex
/// occurrence. Junction declarations live on a chain so the world schema stays
/// compact, but their ports may reference other authored chains.
fn route_junction_ports(
    world: &World,
    current_chain: usize,
    current_vertex: usize,
) -> Option<Vec<ResolvedPort>> {
    let needle = ResolvedPort {
        chain: current_chain,
        vertex: current_vertex,
    };
    for (owner_index, owner) in world.chains.iter().enumerate() {
        for junction in &owner.junctions {
            let ports: Vec<_> = junction
                .ports
                .iter()
                .copied()
                .map(|port| resolve_port(owner_index, port))
                .filter(|port| {
                    world
                        .chains
                        .get(port.chain)
                        .is_some_and(|chain| port.vertex < chain.points.len())
                })
                .collect();
            if ports.contains(&needle) {
                return Some(ports);
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug)]
struct RouteBranch {
    on: SurfaceRef,
    vertex: usize,
    direction: f32,
    tangent: Vec2,
    /// Coarse direction of the route after the junction, sampled far enough
    /// beyond the common tangent to distinguish an up-ramp from a down-ramp.
    heading: Vec2,
    is_default: bool,
}

const ROUTE_LOOKAHEAD: f32 = 128.0;
const ROUTE_SWITCH_MARGIN: f32 = 0.07;
const ROUTE_BIAS_DEADZONE: f32 = 0.25;

/// Spatial slop within which two swept surfaces count as the SAME contact
/// (coincident authored geometry differs by floating-point only).
const SURFACE_TIE_SLOP: f32 = 0.5;

/// Return the player's deliberate route-selection direction.
///
/// Locomotion and route choice are different controls. Left/Right drive signed
/// speed along the current surface; only Up/Down in the acceleration frame may
/// override an authored continuation. Projecting against the incoming tangent
/// is incorrect on a slope: plain Left then acquires a fake downward component
/// and can route a reverse runner into another loop lap.
fn route_bias_direction(frame: MotionFrame, local_axis: Vec2) -> Option<Vec2> {
    let amount = local_axis.y;
    let down = frame.down();
    if amount.abs() <= ROUTE_BIAS_DEADZONE {
        None
    } else {
        Some(down * amount.signum())
    }
}

fn route_branch_heading(chain: &SurfaceChain, vertex: usize, direction: f32) -> Vec2 {
    let origin = chain.points[vertex % chain.points.len()];
    let total = chain.total_length();
    let start = chain.arc_at_vertex(vertex);
    let target_s = if chain.closed {
        (start + direction * ROUTE_LOOKAHEAD).rem_euclid(total)
    } else {
        (start + direction * ROUTE_LOOKAHEAD).clamp(0.0, total)
    };
    let delta = chain.frame_at(target_s).point - origin;
    if delta.length_squared() > 1.0e-6 {
        delta.normalize()
    } else if direction > 0.0 {
        chain.tangent(vertex % chain.segment_count())
    } else {
        -chain.tangent((vertex + chain.segment_count() - 1) % chain.segment_count())
    }
}

fn outgoing_route_branches(world: &World, port: ResolvedPort) -> Vec<RouteBranch> {
    let Some(chain) = world.chains.get(port.chain) else {
        return Vec::new();
    };
    let count = chain.segment_count();
    let mut out = Vec::with_capacity(2);
    if chain.closed || port.vertex < count {
        let segment = port.vertex % count;
        out.push(RouteBranch {
            on: SurfaceRef::Chain(port.chain),
            vertex: port.vertex,
            direction: 1.0,
            tangent: chain.tangent(segment),
            heading: route_branch_heading(chain, port.vertex, 1.0),
            is_default: false,
        });
    }
    if chain.closed || port.vertex > 0 {
        let segment = (port.vertex + count - 1) % count;
        out.push(RouteBranch {
            on: SurfaceRef::Chain(port.chain),
            vertex: port.vertex,
            direction: -1.0,
            tangent: -chain.tangent(segment),
            heading: route_branch_heading(chain, port.vertex, -1.0),
            is_default: false,
        });
    }
    out
}

/// Select an authored route switch at a coincident-vertex junction.
///
/// The chain's ordinary continuation wins unless acceleration-frame Up/Down
/// clearly prefers another branch. Branch preference uses a short route
/// LOOKAHEAD rather than only the immediate tangent: two paths can be
/// tangent-continuous at the switch while one rises and the other falls a few
/// pixels later. Left/Right never changes topology; it remains locomotion.
///
/// Two structural exclusions keep a switch a ROUTE choice rather than a
/// teleport-turn or an orbit:
/// - A branch whose tangent opposes the incoming travel direction is a
///   direction reversal, not a route. Reversing remains ordinary
///   braking/input behavior on a later tick, never a switch side effect —
///   this also covers the immediate U-turn over the segment just traversed.
/// - A biased rider is never offered the half-edge it most recently LEFT this
///   junction by (`last_departure`). At a loop mouth the lap-opening
///   half-edge is exactly the one the rider departed on, so a held Up biases
///   toward the rising lap on every pass and orbits forever without this.
///   The authored default continuation is never suppressed.
fn choose_route_branch(
    world: &World,
    on: SurfaceRef,
    current_vertex: usize,
    incoming_segment: usize,
    travel_sign: f32,
    frame: MotionFrame,
    local_axis: Vec2,
    last_departure: Option<RouteDeparture>,
) -> Option<RouteBranch> {
    let SurfaceRef::Chain(current_chain) = on else {
        return None;
    };
    let current_surface = world.chains.get(current_chain)?;
    let ports = route_junction_ports(world, current_chain, current_vertex)?;
    let incoming = travel_sign * current_surface.tangent(incoming_segment);
    let mut candidates = Vec::new();
    for port in ports {
        for mut branch in outgoing_route_branches(world, port) {
            if branch.tangent.dot(incoming) < -1.0e-3 {
                continue; // a reversal is not a route (see the doc above)
            }
            branch.is_default = port.chain == current_chain
                && port.vertex == current_vertex
                && branch.direction.signum() == travel_sign.signum();
            candidates.push(branch);
        }
    }
    let default = candidates
        .iter()
        .copied()
        .find(|branch| branch.is_default)
        .or_else(|| {
            candidates
                .iter()
                .copied()
                .max_by(|a, b| a.tangent.dot(incoming).total_cmp(&b.tangent.dot(incoming)))
        })?;

    // Forward/back locomotion is NOT route bias. Route choice is authored in
    // the acceleration frame: Up/Down may select a branch, while Left/Right
    // only drive along the current route. This stays true on diagonal ramps and
    // under rotated gravity; projecting relative to the incoming tangent made
    // plain Left look like Down on an upslope and caused reverse loop re-entry.
    let Some(desired) = route_bias_direction(frame, local_axis) else {
        return Some(default);
    };
    let departed = |branch: &RouteBranch| {
        last_departure.is_some_and(|last| {
            matches!(branch.on, SurfaceRef::Chain(chain) if chain == last.chain)
                && branch.vertex == last.vertex
                && branch.direction.signum() == f32::from(last.direction).signum()
        })
    };
    let branch_bias = |branch: RouteBranch| branch.heading.dot(desired);
    let default_score = branch_bias(default);
    let (best_score, best) = candidates
        .iter()
        .copied()
        .filter(|branch| branch.is_default || !departed(branch))
        .map(|branch| (branch_bias(branch), branch))
        .max_by(|(a, _), (b, _)| a.total_cmp(b))?;

    if best.is_default || best_score > default_score + ROUTE_SWITCH_MARGIN {
        Some(best)
    } else {
        Some(default)
    }
}

/// Walk `ds` of arc from `s`, applying the joint rule at every segment join
/// crossed. An authored route switch may move the rider to another chain while
/// preserving signed speed and the unspent distance from this tick.
/// `route_memory` records the junction half-edge actually taken (switch or
/// default), which [`choose_route_branch`] consults on later arrivals.
#[allow(clippy::too_many_arguments)]
fn advance_riding(
    world: &World,
    mut on: SurfaceRef,
    s: f32,
    ds: f32,
    v_t: f32,
    motion_frame: MotionFrame,
    params: &MomentumParams,
    radius: f32,
    local_axis: Vec2,
    route_memory: &mut Option<RouteDeparture>,
) -> RideOutcome {
    let gravity = motion_frame.acceleration();
    let mut current = s;
    let mut remaining = ds;
    let mut routed_v_t = v_t;
    let total_ds = ds.abs();
    // Fraction of this tick's arc already walked when `leftover` remains.
    let consumed_at = |leftover: f32| {
        if total_ds > 1.0e-9 {
            (1.0 - leftover.abs() / total_ds).clamp(0.0, 1.0)
        } else {
            1.0
        }
    };
    let max_hops = world
        .chains
        .iter()
        .map(SurfaceChain::segment_count)
        .sum::<usize>()
        + world.blocks.len() * 4
        + 8;

    for _ in 0..=max_hops {
        let chain = resolve_surface(world, on)
            .expect("advance_riding only follows live surfaces and validated route ports");
        let chain = chain.as_ref();
        let total = chain.total_length();
        if remaining == 0.0 {
            return RideOutcome::Riding {
                on,
                s: current,
                v_t: routed_v_t,
            };
        }
        let frame = chain.frame_at(current);
        let seg_start = arc_at_segment_start(chain, frame.segment);
        let seg_len = chain.segment_length(frame.segment);
        let to_join = if remaining > 0.0 {
            (seg_start + seg_len) - current
        } else {
            seg_start - current
        };
        if remaining.abs() <= to_join.abs() || (to_join.abs() < 1.0e-6 && remaining.abs() < 1.0e-6)
        {
            let landed = current + remaining;
            if !chain.closed && (landed < 0.0 || landed > total) {
                let overshoot = if landed > total {
                    landed - total
                } else {
                    -landed
                };
                return RideOutcome::Launch {
                    on,
                    frame: departure_frame(chain, landed.clamp(0.0, total), frame.segment),
                    v_t: routed_v_t,
                    consumed: consumed_at(overshoot),
                };
            }
            return RideOutcome::Riding {
                on,
                s: landed,
                v_t: routed_v_t,
            };
        }

        let at_join = current + to_join;
        let at_open_end = !chain.closed && (at_join <= 0.0 || at_join >= total);
        remaining -= to_join;
        current = at_join;
        let seg_i = frame.segment;
        let travel_sign = remaining.signum();
        let current_vertex = if travel_sign > 0.0 {
            (seg_i + 1) % chain.points.len()
        } else {
            seg_i
        };
        if let Some(branch) = choose_route_branch(
            world,
            on,
            current_vertex,
            seg_i,
            travel_sign,
            motion_frame,
            local_axis,
            *route_memory,
        ) {
            if let SurfaceRef::Chain(branch_chain) = branch.on {
                *route_memory = Some(RouteDeparture {
                    chain: branch_chain,
                    vertex: branch.vertex,
                    direction: if branch.direction >= 0.0 { 1 } else { -1 },
                });
            }
            if !branch.is_default {
                let Some(target) = resolve_surface(world, branch.on) else {
                    continue;
                };
                let target = target.as_ref();
                let branch_s = target.arc_at_vertex(branch.vertex);
                let nudge = joint_nudge(branch_s);
                current = branch_s + branch.direction * nudge;
                if target.closed {
                    current = current.rem_euclid(target.total_length());
                } else {
                    current = current.clamp(0.0, target.total_length());
                }
                on = branch.on;
                remaining = branch.direction * (remaining.abs() - nudge).max(0.0);
                routed_v_t = branch.direction * routed_v_t.abs();
                continue;
            }
        }
        if at_open_end {
            return RideOutcome::Launch {
                on,
                frame: departure_frame(chain, at_join.clamp(0.0, total), frame.segment),
                v_t: routed_v_t,
                consumed: consumed_at(remaining),
            };
        }
        let entered = if remaining > 0.0 {
            (seg_i + 1) % chain.segment_count()
        } else {
            (seg_i + chain.segment_count() - 1) % chain.segment_count()
        };
        let (auth_a, auth_b) = if remaining > 0.0 {
            (seg_i, entered)
        } else {
            (entered, seg_i)
        };
        let t_a = chain.tangent(auth_a);
        let t_b = chain.tangent(auth_b);
        let cross = t_a.perp_dot(t_b);
        if cross > 1.0e-6 {
            let angle = t_a.dot(t_b).clamp(-1.0, 1.0).acos();
            let n_entered = chain.normal(entered);
            let press = gravity.dot(-n_entered).max(0.0);
            let smoothing = radius.max(1.0);
            let demand = routed_v_t * routed_v_t * angle / smoothing;
            if demand > params.stick_factor * press {
                return RideOutcome::Launch {
                    on,
                    frame: departure_frame(chain, current, frame.segment),
                    v_t: routed_v_t,
                    consumed: consumed_at(remaining),
                };
            }
        }
        let nudge = joint_nudge(current);
        current += remaining.signum() * nudge;
        remaining -= remaining.signum() * nudge;
        if chain.closed {
            current = current.rem_euclid(total);
        }
    }
    RideOutcome::Riding {
        on,
        s: current,
        v_t: routed_v_t,
    }
}

/// A step past a joint that is guaranteed to be representable at `s`.
///
/// `f32` spacing grows with magnitude: at `s = 857` one ULP is 6.1e-5, so an
/// absolute `1e-4` is barely more than one and can round away entirely. Eight ULPs
/// is unambiguous and still far below any geometric scale, with a floor for small
/// `s` where ULPs are tiny.
fn joint_nudge(s: f32) -> f32 {
    (s.abs() * f32::EPSILON * 8.0).max(1.0e-4)
}

/// Arc length at the START of segment `i`.
fn arc_at_segment_start(chain: &SurfaceChain, i: usize) -> f32 {
    (0..i).map(|k| chain.segment_length(k)).sum()
}

fn step_airborne(
    body: &mut SurfaceBody,
    world: &World,
    params: &MomentumParams,
    frame: MotionFrame,
    inputs: SurfaceInputs,
    dt: f32,
    mut contacts: Option<&mut Vec<Contact>>,
    portals: Option<MotionAdmission<'_>>,
) {
    // Ballistic + air control use the same frame the dispatcher supplied.
    let gravity = frame.acceleration();
    body.vel += gravity * dt;
    let run = inputs.local_axes.x.clamp(-1.0, 1.0);
    if run.abs() > 0.1 {
        // Air steering is authored along the body's local side axis.
        let side = frame.side();
        let along = body.vel.dot(side);
        let target = run * params.top_speed;
        // Equilibrium steering: accelerate toward the held direction up to
        // top_speed, never brake speed already beyond it in that direction.
        let new_along = if run > 0.0 {
            approach(along, target.max(along), params.air_accel * dt)
        } else {
            approach(along, target.min(along), params.air_accel * dt)
        };
        body.vel += (new_along - along) * side;
    }

    // Swept flight with bounded deflect-and-slide. A deflected body finishes
    // its tick sliding along the surviving velocity: dropping the remainder
    // at a TOI≈0 contact froze the position while velocity kept integrating —
    // the visible "stuck on an edge, then unstuck at full speed".
    let mut time_left = dt;
    for _ in 0..3 {
        let delta = body.vel * time_left;
        if delta.length_squared() <= 1.0e-12 {
            break;
        }
        let Some(hit) = first_circle_hit(
            world,
            body.pos,
            body.radius,
            body.depth_lane,
            delta,
            &body.occlusions,
            frame.down(),
        ).filter(|_| !portal_travel_is_clear(world, body.pos, body.radius, delta, time_left, frame.down(), portals)) else {
            body.pos += delta;
            break;
        };
        body.pos += delta * hit.toi;
        time_left *= 1.0 - hit.toi;
        // Landing is load-bearing: attach only to a surface FACE gravity
        // presses the body onto (floors/up-slopes in the local gravity
        // frame). Walls and ceilings hit from the air DEFLECT — riding them
        // is reached by continuity, never by bonking. An endpoint CAP is not
        // a rideable face either: its contact normal is radial, so deflecting
        // on it makes the body pivot around a departed corner instead of
        // re-attaching to the face it just launched from.
        let press = gravity.dot(-hit.contact_normal);
        let press_threshold = 0.25 * gravity.length();
        if hit.face && press > 0.0 {
            let (on, hit_segment) = match hit.what {
                CircleHitTarget::Chain { chain, segment } => {
                    (SurfaceRef::Chain(chain), Some(segment))
                }
                CircleHitTarget::Block { block } => (SurfaceRef::Block(block), None),
            };
            let surface =
                resolve_surface(world, on).expect("first_circle_hit only reports live surfaces");
            let surface = surface.as_ref();
            // Preserve the segment reported by the sweep. A global nearest
            // projection is ambiguous at a 2.5D crossover where two route
            // occurrences share the same screen-space point; projecting
            // globally can teleport the rider back to the other visit and
            // make a reverse loop repeat forever.
            let s = hit_segment.map_or_else(
                || surface.project(body.pos).0,
                |segment| project_to_segment(surface, segment, body.pos),
            );
            let f = surface.frame_at(s);
            let rel = body.vel - per_frame_to_per_sec(surface.velocity, dt);
            let v_t = rel.dot(f.tangent);
            if leaving_an_open_end(surface, s, v_t) {
                // The sweep touched only the very end of a chain the body is
                // already leaving. This is not a collision: consume the
                // remaining ballistic displacement instead of re-sweeping into
                // the same lip contact (which would stall the tick there).
                body.pos += body.vel * time_left;
                break;
            }
            // Landing obeys the SAME stick rule as riding: a wall-like face
            // the straight-run rule would shed on contact is not a landing.
            // Attaching there anyway contradicted the shed one tick later and
            // the pair flapped attach/shed at every steep-surface touch.
            if press >= press_threshold || v_t.abs() >= params.min_stick_speed {
                let pre_landing_vel = body.vel;
                body.pos = f.point + f.normal * body.radius;
                body.depth_lane = surface.segment_depth(f.segment);
                body.motion = SurfaceMotion::Riding { on, s, v_t };
                body.vel = v_t * f.tangent + per_frame_to_per_sec(surface.velocity, dt);
                if let Some(sink) = contacts.as_deref_mut() {
                    // Landing (now Riding) is a support contact by construction.
                    sink.push(Contact { met: None,
                        kind: crate::collision_semantics::ContactKind::Support,
                        point: body.pos - hit.contact_normal * body.radius,
                        normal: hit.contact_normal,
                        toi: hit.toi,
                        surface_velocity: hit.surface_velocity,
                        // Read before the ride rewrites `body.vel` from the
                        // surface tangent above.
                        impact_speed: crate::collision_semantics::closing_speed(
                            pre_landing_vel,
                            hit.contact_normal,
                        ),
                        involuntary: false,
                        source: hit.source,
                    });
                }
                break;
            }
        }
        // Deflect on the true contact normal, then slide the remaining time.
        let n = hit.contact_normal;
        let into = body.vel.dot(-n).max(0.0);
        body.vel += into * n;
        if let Some(sink) = contacts.as_deref_mut() {
            // A deflect classifies frame-relatively (this solver has no
            // structural wall pass).
            sink.push(Contact { met: None,
                kind: crate::collision_semantics::classify_contact_normal(n, frame.down()),
                point: body.pos - n * body.radius,
                normal: n,
                toi: hit.toi,
                surface_velocity: hit.surface_velocity,
                // `into` above IS the closing speed — the same projection, read
                // before the deflect cancels it.
                impact_speed: into,
                involuntary: false,
                source: hit.source,
            });
        }
    }
    // Suppression is a flight-scoped artifact: landing re-enters the route
    // network and drops it entirely, while a still-airborne body releases
    // the spans it has separated from — cleared track is solid again.
    match body.motion {
        SurfaceMotion::Riding { .. } => body.occlusions = DepthOcclusions::default(),
        SurfaceMotion::Airborne => release_cleared_occlusions(body, world, dt),
    }
}

/// Check whether the portal admits the circle and leaves the path clear.
fn portal_travel_is_clear(
    world: &World,
    center: Vec2,
    radius: f32,
    delta: Vec2,
    duration: f32,
    down: Vec2,
    portals: Option<MotionAdmission<'_>>,
) -> bool {
    let Some(portals) = portals else { return false };
    let reach = radius + delta.length();
    if !portals.links.iter().any(|link| {
        let aperture = link.enter;
        let arc = if link.enter_step.turn == 0.0 { 0.0 }
            else { 2.0 * aperture.frame.origin.distance(aperture.frame.pivot) };
        let travel = link.enter_step.displacement.length() + arc;
        center.distance(aperture.frame.origin) <= reach + aperture.half_length + travel
    }) {
        return false;
    }
    let shape = crate::CombatVolume::circle(center, radius);
    let [start, end] = portals.span.window;
    let cast = MaterialCast::new(MaterialPrimitive::world(&shape), center, delta, start..end);
    let Ok(cells) = cast.cells(Some(portals)) else { return false };
    if !cells.parts().iter().any(|part| !part.path.is_empty()) {
        return false;
    }
    matches!(world.first_material_contact(&cells, |collider, _, hit| {
        let surface = collider.velocity_in_root(hit, duration, Some(portals))?;
        if (delta / duration - surface).dot(hit.normal) >= 0.0 {
            return Ok(false);
        }
        Ok(match collider {
            MaterialCollider::Block(block) => is_full_collision_surface(block.kind)
                || block.kind == crate::BlockKind::OneWay && hit.normal.dot(down) < -0.7,
            MaterialCollider::Chain { chain, segment, .. } => {
                let normal = chain.normal_at_time(segment, hit.world_time)
                    .map_err(|reason| crate::frame::thread::Refusal {
                        path: hit.path.clone(), link: None,
                        reason: crate::frame::thread::RefusalReason::Numeric(reason),
                    })?;
                hit.map.direction(hit.normal).dot(normal) > 0.5
            }
            // The probe asks what is through the portal, not the opening's
            // ends; the roll's own sweep meets those.
            MaterialCollider::Rim(_) => false,
        })
    }), Ok(None))
}

struct CircleHit {
    toi: f32,
    /// True contact normal at impact: the face's outward normal for face
    /// contacts, radial (center minus endpoint) for endpoint-cap contacts.
    contact_normal: Vec2,
    /// Whether the impact lies on the segment's interior span. Only face
    /// contacts are rideable; caps deflect.
    face: bool,
    surface_velocity: Vec2,
    source: ContactSource,
    what: CircleHitTarget,
}

enum CircleHitTarget {
    Chain { chain: usize, segment: usize },
    Block { block: usize },
}

/// True contact normal and face/cap classification for a circle centered at
/// `center_at_impact` touching segment `(a, b)` with face normal `n`, while
/// moving along `delta`.
///
/// A contact whose impact center projects inside the segment span touches the
/// FACE (normal = the face normal). Beyond either end the circle touches the
/// endpoint CAP: the normal is radial, and the contact is not a rideable
/// surface — a launched body pivots around a cap instead of re-attaching to
/// the face it departed. A contact exactly AT a vertex is classified by
/// motion: entering the span is a landing on the face, leaving it is the
/// departed corner's cap.
fn contact_geometry(
    center_at_impact: Vec2,
    a: Vec2,
    b: Vec2,
    n: Vec2,
    delta: Vec2,
) -> (Vec2, bool) {
    let ab = b - a;
    let len_sq = ab.length_squared();
    let t = if len_sq > 0.0 {
        (center_at_impact - a).dot(ab) / len_sq
    } else {
        0.0
    };
    let along = delta.dot(ab);
    let face = if t > 0.0 && t < 1.0 {
        true
    } else if t <= 0.0 {
        // At the exact vertex, motion decides: entering (or purely radial)
        // contact is a landing on the face; leaving is the departed corner's
        // cap. A strict inequality here classified a dead-vertical drop onto
        // a vertex as a cap and left it hovering on the deflect path.
        t >= -1.0e-6 && along >= 0.0
    } else {
        t <= 1.0 + 1.0e-6 && along <= 0.0
    };
    if face {
        return (n, true);
    }
    let cap = if t < 0.5 { a } else { b };
    let radial = center_at_impact - cap;
    if radial.length_squared() > 1.0e-9 {
        (radial.normalize(), false)
    } else {
        (n, false)
    }
}

fn project_to_segment(chain: &SurfaceChain, segment: usize, point: Vec2) -> f32 {
    let (a, b) = chain.segment(segment);
    let ab = b - a;
    let len_sq = ab.length_squared();
    let t = if len_sq > 0.0 {
        ((point - a).dot(ab) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let start = chain.arc_at_vertex(segment);
    let len = chain.segment_length(segment);
    let raw = start + t * len;
    // Keep `frame_at` on the segment the sweep actually hit even at a shared
    // endpoint. This is a representational nudge, never a spatial pushout.
    if t <= 1.0e-5 {
        raw + joint_nudge(raw)
    } else if t >= 1.0 - 1.0e-5 {
        raw - joint_nudge(raw)
    } else {
        raw
    }
}

/// How far beyond the circle's own radius a surface still counts as
/// "coincident" for occlusion purposes — both when collecting spans at launch
/// and when deciding a flight has separated from one.
const OCCLUSION_CLEAR_SLOP: f32 = 2.0;

/// Is this block hit the SAME SURFACE the ridden chain represents?
///
/// The contact point of a face the chain was drawn over sits on the chain
/// itself; a wall the rider is about to run into does not. One slop value, sized
/// to authoring precision rather than to any solver tolerance — a chain drawn a
/// pixel off the block it traces is still tracing it.
fn hit_lies_on_chain(
    chain: &SurfaceChain,
    center_at_impact: Vec2,
    normal: Vec2,
    radius: f32,
) -> bool {
    /// How far a chain may sit from the geometry it traces and still count as
    /// tracing it.
    const COINCIDENT_SLOP: f32 = 2.0;
    let contact = center_at_impact - normal * radius;
    (0..chain.segment_count()).any(|i| {
        let (a, b) = chain.segment(i);
        point_segment_distance(contact, a, b) <= COINCIDENT_SLOP
    })
}

fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    let t = if len_sq > 0.0 {
        ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

/// Collect the foreign-lane track a body launching at `pos` with velocity
/// `vel` is coincident with (see [`OcclusionSpan`]).
///
/// The coincidence envelope is the circle inflated by ONE launch tick of
/// travel: a shed a few pixels short of the crossover rail would otherwise
/// sweep into it on the very tick it launches. Lane `0` is never collected —
/// the base plane is every layer at once, so a body cannot be "behind" it and
/// suppressing it could drop a flight out of the world.
fn collect_occlusions(
    world: &World,
    pos: Vec2,
    radius: f32,
    launch_lane: i8,
    vel: Vec2,
    dt: f32,
) -> DepthOcclusions {
    let reach = radius + vel.length() * dt + OCCLUSION_CLEAR_SLOP;
    let mut occlusions = DepthOcclusions::default();
    for (ci, chain) in world.chains.iter().enumerate() {
        let mut run: Option<(usize, usize)> = None;
        for i in 0..chain.segment_count() {
            let lane = chain.segment_depth(i);
            let coincident = lane != 0 && lane != launch_lane && {
                let (a, b) = chain.segment(i);
                point_segment_distance(pos, a, b) < reach
            };
            if coincident {
                run = match run {
                    None => Some((i, i)),
                    Some((first, _)) => Some((first, i)),
                };
            } else if let Some((first, last)) = run.take() {
                occlusions.push(OcclusionSpan {
                    chain: ci,
                    first_segment: first,
                    last_segment: last,
                });
            }
        }
        if let Some((first, last)) = run {
            occlusions.push(OcclusionSpan {
                chain: ci,
                first_segment: first,
                last_segment: last,
            });
        }
    }
    occlusions
}

/// Drop every occlusion the flight has separated from. Once the body is clear
/// of a span, that track is ordinary solid again — permanently: suppression
/// exists only to let a launch exit geometry it already shared space with.
/// "Clear" uses the same one-tick-reach envelope as collection, so a span the
/// body is still on a same-tick collision course with is never released
/// mid-approach.
fn release_cleared_occlusions(body: &mut SurfaceBody, world: &World, dt: f32) {
    let (pos, radius) = (body.pos, body.radius);
    let reach = radius + body.vel.length() * dt + OCCLUSION_CLEAR_SLOP;
    body.occlusions.retain(|span| {
        let Some(chain) = world.chains.get(span.chain) else {
            return false;
        };
        let last = span
            .last_segment
            .min(chain.segment_count().saturating_sub(1));
        (span.first_segment..=last).any(|i| {
            let (a, b) = chain.segment(i);
            point_segment_distance(pos, a, b) < reach
        })
    });
}

/// Ignore a numerically immediate, nearly tangent chain contact.
///
/// A circle released from a polygonal track joint is EXACTLY tangent to the departure segment
/// (penetration zero, not merely small) and may overlap the neighboring segment by a few
/// hundredths of a pixel. Parry reports either as a TOI-zero hit.
fn grazing_chain_contact_at_release(
    center: Vec2,
    radius: f32,
    segment_start: Vec2,
    normal: Vec2,
    delta: Vec2,
    toi: f32,
) -> bool {
    const CONTACT_SLOP: f32 = 0.5;
    const TOI_EPSILON: f32 = 1.0e-4;
    const MAX_NORMAL_FRACTION: f32 = 0.12;

    if toi > TOI_EPSILON {
        return false;
    }
    let travel = delta.length();
    if travel <= 1.0e-6 {
        return false;
    }
    let signed_distance = (center - segment_start).dot(normal);
    let penetration = radius - signed_distance;
    let inward_distance = (-delta.dot(normal)).max(0.0);
    // No positive-penetration requirement: the release case IS exact
    // tangency. A separated approach cannot produce a TOI-zero hit, so the
    // upper slop bound alone distinguishes release artifacts from landings.
    penetration <= CONTACT_SLOP && inward_distance <= travel * MAX_NORMAL_FRACTION
}

/// Earliest swept-circle hit against chains (one-sided), solid blocks, and
/// one-way platform head faces.
///
/// The sweep is depth-lane BLIND — the visible track is solid from the air
/// regardless of which lane the flight started on — except for the spans in
/// `occlusions` (foreign-lane track the launch was coincident with, skipped
/// until the flight separates; see [`OcclusionSpan`]).
///
/// A one-way platform participates as EXACTLY its gravity-opposing head face
/// (`down` is the frame's down direction): one-way semantics are the same
/// one-sidedness chains already have, so a rising body passes through from
/// below and a falling body lands on top with no special-case landing rule.
///
/// Ties are not neutral: an authored chain is the ROUTE authority (junction
/// steering only exists there), so when a chain and a block face are the same
/// contact within [`SURFACE_TIE_SLOP`] of travel, the chain wins. Among
/// chains on the same tie, the lane the body last rode beats the base plane,
/// which beats a foreign lane — the specific layer over the generic one.
fn first_circle_hit(
    world: &World,
    center: Vec2,
    radius: f32,
    depth_lane: i8,
    delta: Vec2,
    occlusions: &DepthOcclusions,
    down: Vec2,
) -> Option<CircleHit> {
    if delta.length_squared() <= 1.0e-12 {
        return None;
    }
    let best_chain = first_chain_hit(world, center, radius, depth_lane, delta, |ci, i| {
        !occlusions.occludes(ci, i)
    });
    choose_circle_hit(best_chain, first_block_hit(world, center, radius, delta, down), delta)
}

fn choose_circle_hit(best_chain: Option<CircleHit>, best_block: Option<CircleHit>, delta: Vec2) -> Option<CircleHit> {
    let tie_toi = SURFACE_TIE_SLOP / delta.length().max(1.0e-6);
    match (best_chain, best_block) {
        (Some(chain_hit), Some(block_hit)) => {
            // The block face wins only when it is genuinely earlier — never
            // on the floating-point tie a chain authored over the same
            // geometry produces (a guide chain and its floor block are ONE
            // surface; the routable one is the authority).
            if block_hit.toi < chain_hit.toi - tie_toi {
                Some(block_hit)
            } else {
                Some(chain_hit)
            }
        }
        (chain_hit, block_hit) => chain_hit.or(block_hit),
    }
}

/// The first CHAIN segment this travel runs into: one-sided, landing only
/// when approaching a segment's rideable (+normal) side and moving into it.
/// `consider(chain, segment)` admits the segments to test.
fn first_chain_hit(
    world: &World,
    center: Vec2,
    radius: f32,
    depth_lane: i8,
    delta: Vec2,
    consider: impl Fn(usize, usize) -> bool,
) -> Option<CircleHit> {
    if delta.length_squared() <= 1.0e-12 {
        return None;
    }
    let ball = Ball::new(radius);
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        target_distance: 0.0,
        stop_at_penetration: false,
        compute_impact_geometry_on_penetration: true,
    };
    let pose = Pose::translation(center.x, center.y);
    let vel = Vector::new(delta.x, delta.y);
    let tie_toi = SURFACE_TIE_SLOP / delta.length().max(1.0e-6);
    // Tie preference among coincident chain contacts: last-ridden lane, then
    // the base plane, then any other layer.
    let lane_rank = |lane: i8| -> u8 {
        if lane == depth_lane {
            2
        } else if lane == 0 {
            1
        } else {
            0
        }
    };
    let mut best: Option<(CircleHit, i8)> = None;

    // Include the contact tolerance so casts at the edge keep their tie order.
    let end = center + delta;
    let margin = Vec2::splat(radius + SURFACE_TIE_SLOP);
    let sweep_min = center.min(end) - margin;
    let sweep_max = center.max(end) + margin;
    // Chains: one-sided segments — land only when approaching the rideable
    // (+normal) side and moving into the surface.
    for (ci, chain) in world.chains.iter().enumerate() {
        for (i, (a, b)) in chain.segments().enumerate() {
            if a.min(b).cmpgt(sweep_max).any() || a.max(b).cmplt(sweep_min).any() || !consider(ci, i) {
                continue;
            }
            let n = chain.normal(i);
            if delta.dot(n) >= 0.0 {
                continue; // moving away from / along the surface
            }
            if (center - a).dot(n) < 0.0 {
                continue; // approaching from the back (solid) side
            }
            let seg = Segment::new(Vector::new(a.x, a.y), Vector::new(b.x, b.y));
            let Ok(Some(hit)) = query::cast_shapes(
                &pose,
                vel,
                &ball,
                &Pose::identity(),
                Vector::ZERO,
                &seg,
                options,
            ) else {
                continue;
            };
            let toi = hit.time_of_impact.clamp(0.0, 1.0);
            if grazing_chain_contact_at_release(center, radius, a, n, delta, toi) {
                continue;
            }
            let (contact_normal, face) = contact_geometry(center + delta * toi, a, b, n, delta);
            if delta.dot(contact_normal) >= 0.0 {
                // Separating along the TRUE contact normal: a cap graze parry
                // still reports as touching is not a collision. (The face
                // normal pre-filter cannot see this — at an endpoint cap the
                // radial normal differs from the face normal.)
                continue;
            }
            let lane = chain.segment_depth(i);
            let replace = match &best {
                None => true,
                Some((current, current_lane)) => {
                    toi < current.toi - tie_toi
                        || (toi <= current.toi + tie_toi
                            && lane_rank(lane) > lane_rank(*current_lane))
                }
            };
            if replace {
                best = Some((
                    CircleHit {
                        toi,
                        contact_normal,
                        face,
                        surface_velocity: chain.velocity,
                        source: ContactSource::Chain {
                            chain: ci as u32,
                            segment: i as u32,
                        },
                        what: CircleHitTarget::Chain {
                            chain: ci,
                            segment: i,
                        },
                    },
                    lane,
                ));
            }
        }
    }
    best.map(|(hit, _)| hit)
}

/// The first chain a RIDING body runs into: every chain but the ridden one and
/// the route alternatives linked to it by a junction (a loop and the floor it
/// is attached to), on the base plane or the rider's own depth lane.
///
/// A painted level's walls are chains, split from the floor at the wall's
/// foot. Without this the rider knew only the chain under it, rode to the
/// floor's end at the foot with its body already inside the wall, and the
/// airborne sweep — which skips a face whose plane the centre has crossed —
/// let it through into the rock (the Act 2 cave's back wall).
fn first_foreign_chain_hit(
    world: &World,
    center: Vec2,
    radius: f32,
    depth_lane: i8,
    delta: Vec2,
    ridden: usize,
) -> Option<CircleHit> {
    let linked = |a: usize, b: usize| {
        world.chains[a].junctions.iter().flat_map(|j| j.ports.iter()).any(
            |port| matches!(port, crate::world::SurfacePort::Chain { chain, .. } if *chain == b),
        )
    };
    first_chain_hit(world, center, radius, depth_lane, delta, |ci, i| {
        let lane = world.chains[ci].segment_depth(i);
        ci != ridden
            && (lane == 0 || lane == depth_lane)
            && !linked(ci, ridden)
            && !linked(ridden, ci)
    })
}

/// The first SOLID BLOCK face this travel runs into.
fn first_block_hit(
    world: &World,
    center: Vec2,
    radius: f32,
    delta: Vec2,
    down: Vec2,
) -> Option<CircleHit> {
    if delta.length_squared() <= 1.0e-12 {
        return None;
    }
    let ball = Ball::new(radius);
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        target_distance: 0.0,
        stop_at_penetration: false,
        compute_impact_geometry_on_penetration: true,
    };
    let pose = Pose::translation(center.x, center.y);
    let vel = Vector::new(delta.x, delta.y);
    let mut best_block: Option<CircleHit> = None;

    // Solid blocks: their exterior boundaries are surfaces, swept exactly
    // like chain segments (per-face, one-sided from outside). A convex AABB
    // approached from outside always presents its facing faces, so per-face
    // segment casts cover everything the old whole-cuboid cast did — and
    // every hit is attachable.
    let end = center + delta;
    let margin = Vec2::splat(radius + SURFACE_TIE_SLOP);
    let sweep_min = center.min(end) - margin;
    let sweep_max = center.max(end) + margin;
    for (bi, block) in world.blocks.iter().enumerate() {
        if block.aabb.min.cmpgt(sweep_max).any() || block.aabb.max.cmplt(sweep_min).any() {
            continue;
        }
        let one_way = matches!(block.kind, crate::world::BlockKind::OneWay);
        if !one_way && !is_full_collision_surface(block.kind) {
            continue;
        }
        let boundary = block.boundary_chain();
        for i in 0..boundary.segment_count() {
            let (a, b) = boundary.segment(i);
            let n = boundary.normal(i);
            if one_way && n.dot(down) > -0.7 {
                continue; // a one-way platform IS its head face; the rest is air
            }
            if delta.dot(n) >= 0.0 {
                continue; // moving away from / along the face
            }
            if (center - a).dot(n) < 0.0 {
                continue; // behind the face plane (inside/adjacent) — not approachable
            }
            let seg = Segment::new(Vector::new(a.x, a.y), Vector::new(b.x, b.y));
            let Ok(Some(hit)) = query::cast_shapes(
                &pose,
                vel,
                &ball,
                &Pose::identity(),
                Vector::ZERO,
                &seg,
                options,
            ) else {
                continue;
            };
            let toi = hit.time_of_impact.clamp(0.0, 1.0);
            // Interior faces of flush composite geometry are NOT surfaces: a
            // floor tiled from several blocks buries each block's side walls
            // inside its neighbors. Probe just outside the face at the
            // contact point — buried inside another solid  skip the hit.
            let center_at_impact = center + delta * toi;
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((center_at_impact - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let probe = a + ab * t + n * 0.5;
            let buried = world.blocks.iter().enumerate().any(|(bj, other)| {
                bj != bi
                    && is_full_collision_surface(other.kind)
                    && probe.x >= other.aabb.min.x
                    && probe.x <= other.aabb.max.x
                    && probe.y >= other.aabb.min.y
                    && probe.y <= other.aabb.max.y
            });
            if buried {
                continue;
            }
            if best_block.as_ref().is_none_or(|b| toi < b.toi) {
                let (contact_normal, face) = contact_geometry(center_at_impact, a, b, n, delta);
                if delta.dot(contact_normal) >= 0.0 {
                    continue; // separating cap graze — not a collision
                }
                best_block = Some(CircleHit {
                    toi,
                    contact_normal,
                    face,
                    surface_velocity: block.velocity,
                    source: ContactSource::Block {
                        kind: block.kind,
                        id: block.id.clone(),
                    },
                    what: CircleHitTarget::Block { block: bi },
                });
            }
        }
    }
    best_block
}

fn approach(value: f32, target: f32, delta: f32) -> f32 {
    if value < target {
        (value + delta).min(target)
    } else {
        (value - delta).max(target)
    }
}

/// Apply a world rebound-pad impulse to a surface-momentum body (the
/// gameplay-layer world gate the kernel arm drains, mirroring the axis arm's
/// `touching_rebound_aabb` consumption).
///
/// The pad's dominant axis IN THE LOCAL SURFACE FRAME decides what it is to a
/// RIDING body:
/// - Tangent-dominant (a floor booster): a SPEED BOOSTER — the impulse
///   projects onto the running tangent and replaces `v_t` when that makes the
///   body faster. The ride is not broken.
/// - Normal-dominant (a spring): a LAUNCH — the body goes airborne with the
///   impulse, KEEPING the momentum perpendicular to the impulse axis (a
///   vertical spring never eats your run speed; that is the classic spring).
///
/// An AIRBORNE body takes the impulse along its axis while keeping its
/// perpendicular momentum, so jumping onto a vertical spring also preserves
/// horizontal speed. Application is idempotent while overlapping the pad
/// (the impulse-axis component is SET, never added), so no cooldown state is
/// needed.
pub(crate) fn apply_pad_impulse(world: &World, body: &mut SurfaceBody, impulse: Vec2, dt: f32) {
    if impulse.length_squared() <= 1.0e-6 {
        return;
    }
    let axis = impulse.normalize();
    let keep_perpendicular = |vel: Vec2| vel - vel.dot(axis) * axis;
    match body.motion {
        SurfaceMotion::Riding { on, s, v_t } => {
            let Some(chain) = resolve_surface(world, on) else {
                return;
            };
            let frame = chain.as_ref().frame_at(s);
            let off_surface = impulse.dot(frame.normal);
            let along = impulse.dot(frame.tangent);
            if off_surface > 0.0 && off_surface >= along.abs() {
                // Spring: launch off the surface, exactly like a shed but with
                // the pad's velocity. Coincident foreign-lane track suppresses
                // the same way every launch does.
                body.vel = impulse + keep_perpendicular(body.vel);
                body.occlusions =
                    collect_occlusions(world, body.pos, body.radius, body.depth_lane, body.vel, dt);
                body.motion = SurfaceMotion::Airborne;
            } else if along.abs() > v_t.abs() {
                body.motion = SurfaceMotion::Riding { on, s, v_t: along };
                body.vel = along * frame.tangent;
            }
        }
        SurfaceMotion::Airborne => {
            body.vel = impulse + keep_perpendicular(body.vel);
        }
    }
}

/// An external launch, handed to the model instead of written past it.
///
/// The sibling of [`apply_pad_impulse`], and the difference between them is a
/// RULE rather than a tuning value. A rebound pad's tangent-dominant case only
/// replaces `v_t` *when that makes the body faster* — a booster declines to slow
/// you down, which is what a booster is. A hit must not decline: knockback along
/// the run overrides the run, or being hit while sprinting does nothing.
///
/// Off-surface component  the ride ends and the body leaves with the full world
/// impulse, exactly as a spring or a jump does. Purely tangential  the ride
/// survives and `v_t` is SET from the tangential component, so a hit along the
/// ground shoves the body without peeling it off the floor.
pub(crate) fn apply_external_launch(world: &World, body: &mut SurfaceBody, launch: Vec2, dt: f32) {
    if launch.length_squared() <= 1.0e-6 {
        return;
    }
    match body.motion {
        SurfaceMotion::Riding { on, s, .. } => {
            let Some(chain) = resolve_surface(world, on) else {
                // The surface vanished under the body (a room rebuilt mid-hit).
                // Leaving it riding a chain that no longer exists would strand
                // the launch AND the body, so take the ballistic answer.
                body.vel = launch;
                body.motion = SurfaceMotion::Airborne;
                return;
            };
            let frame = chain.as_ref().frame_at(s);
            if launch.dot(frame.normal) > 0.0 {
                body.vel = launch;
                body.occlusions =
                    collect_occlusions(world, body.pos, body.radius, body.depth_lane, body.vel, dt);
                body.motion = SurfaceMotion::Airborne;
            } else {
                let along = launch.dot(frame.tangent);
                body.motion = SurfaceMotion::Riding { on, s, v_t: along };
                body.vel = along * frame.tangent;
            }
        }
        SurfaceMotion::Airborne => {
            // `vel` is authoritative here, so the launch simply IS the velocity.
            body.vel = launch;
        }
    }
}

#[cfg(test)]
mod tests;

impl MomentumParams {
    /// Convert body quantities to world units. Time and ratios stay unchanged.
    pub fn for_material(mut self, material: crate::frame::BodyMaterial) -> Result<Self, crate::frame::NumericFault> {
        let scale = material.scale();
        self.ground_accel = crate::frame::scale_quantity(self.ground_accel, scale)?;
        self.brake = crate::frame::scale_quantity(self.brake, scale)?;
        self.friction = crate::frame::scale_quantity(self.friction, scale)?;
        self.top_speed = crate::frame::scale_quantity(self.top_speed, scale)?;
        self.air_accel = crate::frame::scale_quantity(self.air_accel, scale)?;
        self.jump_speed = crate::frame::scale_quantity(self.jump_speed, scale)?;
        self.min_stick_speed = crate::frame::scale_quantity(self.min_stick_speed, scale)?;

        Ok(self)
    }
}
