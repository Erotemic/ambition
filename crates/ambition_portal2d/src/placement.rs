//! Portal-aware geometry and the surface-fit / aperture-crossing decision logic.
//!
//! Plain solid raycasts live in `ambition_platformer2d_core::cast`; this
//! module keeps only the portal-specific traversal, the fit check, and the pure
//! `transit_step` decision machine shared by all body transit.

use bevy::prelude::*;

use crate::pieces::{self as pp, MapConvention, PortalFrame};
use ambition_platformer2d_core as ae;

use super::color::PortalChannel;
use super::transit::PortalTransit;
use super::tuning::PortalTuning;
use super::types::{find_portal, PlacedPortal};

/// Fit the whole opening on the exposed face that the ray hit. Use the
/// nearest center on that face. Do not cross a gap or turn a corner.
pub fn seat_on_surface<W: ae::cast::SolidWorldQuery + ?Sized>(
    world: &W,
    hit: ae::cast::SurfaceHit,
    half: f32,
) -> Option<Vec2> {
    if let Some((a, b)) = hit.segment {
        return seat_on_segment(hit.point, a, b, half);
    }

    // Along the normal, the face is at zero and open space is positive.
    // Along the wall, use increasing world coordinates for either side.
    let n = usize::from(hit.normal.y != 0.0);
    let t = 1 - n;
    let at = hit.point[t];
    let mut faces = Vec::new();
    let mut low = f32::NEG_INFINITY;
    let mut high = f32::INFINITY;
    world.for_each_solid_aabb(true, &mut |block| {
        let a = (block.min[n] - hit.point[n]) * hit.normal[n];
        let b = (block.max[n] - hit.point[n]) * hit.normal[n];
        let (left, right) = (block.min[t], block.max[t]);
        // Allow for rounding when the ray point converts from f64 to f32.
        const EPS: f32 = 0.001;
        if a.max(b).abs() <= EPS {
            faces.push((left, right));
        } else if a.min(b) <= EPS && a.max(b) > EPS {
            // A floor or a ledge can hide part of the wall.
            if right <= at {
                low = low.max(right);
            } else if left >= at {
                high = high.min(left);
            } else {
                // The ray started inside another solid.
                low = f32::INFINITY;
            }
        }
    });

    // Adjacent tiles form one wall. Merge only as far as the first gap
    // after the hit, independent of the order of the blocks in the map.
    faces.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let (mut start, mut end) = (-f32::INFINITY, -f32::INFINITY);
    for (left, right) in faces {
        if left > end {
            if left > at {
                break;
            }
            start = left;
        }
        end = end.max(right);
    }
    if end < at {
        return None;
    }
    let (first, last) = (start.max(low) + half, end.min(high) - half);
    if first > last {
        return None;
    }
    let mut center = hit.point;
    center[t] = at.clamp(first, last);
    Some(center)
}

/// Where an opening of `half` centred near `hit` sits on the segment `a..b`:
/// `hit`, slid along the segment until the opening is on it, or `None` when
/// the segment is shorter than the opening.
fn seat_on_segment(hit: Vec2, a: Vec2, b: Vec2, half: f32) -> Option<Vec2> {
    let len = (b - a).length();
    if len < half * 2.0 {
        return None;
    }
    let t = (b - a) / len;
    let along = (hit - a).dot(t).clamp(half, len - half);
    Some(a + t * along)
}

/// Cast through placed portals. A refusal publishes no partial ray.
#[allow(clippy::too_many_arguments)]
pub fn raycast_through_portals(
    world: &ae::World,
    portals: &[PlacedPortal],
    origin: Vec2,
    dir: Vec2,
    max_dist: f32,
    include_one_way: bool,
    budget: ae::cast::RayBudget,
) -> Result<Option<(Vec2, Vec2)>, ae::frame::thread::Refusal> {
    let mut ordered = portals.iter().collect::<Vec<_>>();
    ordered.sort_by(|a, b| crate::stable_portal_order(a, b));
    let links = ordered.into_iter().enumerate().filter_map(|(key, enter)| {
        if !enter.is_open() { return None; }
        let exit = find_portal(portals, enter.channel.partner())?;
        Some(ae::frame::thread::PortalLink::new(enter.aperture(),exit.aperture(),key as u32,enter.convention))
    }).collect::<Vec<_>>();
    ae::cast::trace_through_apertures(
        world, &links, ae::cast::PortalRay { origin, direction: dir, reach: max_dist, width: 0.0 },
        include_one_way, budget,
    ).map(|trace| trace.hit)
}

/// Portal-aware raycast using the editable portal recursion budget.
pub fn raycast_through_portals_tuned(
    world: &ae::World,
    portals: &[PlacedPortal],
    origin: Vec2,
    dir: Vec2,
    max_dist: f32,
    include_one_way: bool,
    tuning: &PortalTuning,
) -> Result<Option<(Vec2, Vec2)>, ae::frame::thread::Refusal> {
    raycast_through_portals(
        world,
        portals,
        origin,
        dir,
        max_dist,
        include_one_way,
        ae::cast::RayBudget {
            max_hops: tuning.raycast_recursion_depth,
            max_scale_exponent: tuning.geometry.budget().max_scale_exponent,
            max_pieces: tuning.geometry.budget().max_pieces,
        },
    )
}

/// Does an accepted portal map turn a held SIDE stick around: does it send
/// `side`, the world direction of the body's side axis in its resolved
/// control frame, to the opposite side? Only then does a held side stick
/// continue by warping through the map (`PortalInputWarp`). A turn to the
/// body's own up or down is not side travel, which the walker cannot command,
/// so it relies on the emergence guard alone.
///
/// ⛔ The control frame, never world X: under a gravity turned a quarter, a
/// body's side is world Y, and a world-X test reads its turn-around as a turn
/// to vertical and its quarter turn as a flip.
pub fn held_side_travel_flips(map: Mat2, side: Vec2) -> bool {
    let side = side.normalize_or_zero();
    let mapped = (map * side).normalize_or_zero();
    mapped.dot(side) < -0.5 && mapped.perp_dot(side).abs() < 0.5
}

/// Measure the body's width along the authored opening.
pub fn portal_fits(size: Vec2, portal: &PlacedPortal) -> bool {
    let normal = portal.normal.as_dvec2().normalize();
    let along = bevy::math::DVec2::new(-normal.y, normal.x);
    let cross = f64::from(size.x) * along.x.abs() + f64::from(size.y) * along.y.abs();
    cross <= f64::from(portal.aperture().half_length) * 2.0
}

/// Project the canonical box onto the opening's tangent.
fn material_fits(body: ae::BodyKinematics, portal: &PlacedPortal) -> Result<bool, ae::frame::NumericFault> {
    let normal = portal.normal.as_dvec2().normalize();
    let tangent = bevy::math::DVec2::new(-normal.y, normal.x);
    Ok(body.projected_half_extent(tangent)? <= f64::from(portal.aperture().half_length))
}

/// Margin (px) added to a portal's thin face so a body resting on the surface
/// begins transit on contact. The carve opens only after transit begins.
pub(crate) const TRANSIT_BEGIN_MARGIN: f32 = 6.0;

/// How much solid host material is directly behind `frame`'s face along
/// `-normal`, probed at the aperture center. Consecutive solid intervals that
/// start at the face (within [`pp::SURFACE_GRACE`], for grid-snap error) are
/// merged; adjacent tiles extend the material and a gap ends it.
///
/// The host measures this each frame and publishes it through
/// [`PortalHostDepths`](crate::types::PortalHostDepths). The transit rescue,
/// the carve, and the view-window depth use it, so a thin wall's aperture
/// volume ends where the wall ends.
pub fn measure_host_depth(occluders: &[ae::Aabb], frame: &PortalFrame, probe_depth: f32) -> f32 {
    host_material_depth(occluders, frame, probe_depth).unwrap_or(probe_depth)
}

/// [`measure_host_depth`], `None` when no solid starts at the face: what is
/// behind the face is not known from these occluders (a portal on a line, or
/// one placed in the open).
pub fn host_material_depth(occluders: &[ae::Aabb], frame: &PortalFrame, probe_depth: f32) -> Option<f32> {
    let dir = -frame.normal;
    let mut intervals: Vec<(f32, f32)> = occluders
        .iter()
        .filter_map(|a| ae::geometry::aabb_line_interval(frame.origin, dir, *a))
        .map(|interval| (interval.enter, interval.exit))
        .filter(|(near, far)| *far > 0.0 && *near < probe_depth)
        .collect();
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut depth: f32 = 0.0;
    let mut found = false;
    for (near, far) in intervals {
        let reach = if found {
            depth + 0.5
        } else {
            pp::SURFACE_GRACE
        };
        if near <= reach {
            depth = depth.max(far);
            found = true;
        } else {
            break;
        }
    }
    found.then(|| depth.min(probe_depth))
}

/// The capture region for a portal: the thin face grown by
/// [`TRANSIT_BEGIN_MARGIN`], turned to the face.
pub(crate) fn capture_face(portal: &PlacedPortal) -> ae::frame::FaceRect {
    ae::frame::FaceRect {
        center: portal.pos,
        normal: portal.normal.normalize_or_zero(),
        half_along: portal.aperture().half_length + TRANSIT_BEGIN_MARGIN,
        half_out: portal.opening_half_thickness() + TRANSIT_BEGIN_MARGIN,
    }
}

/// Sized for terminal fall: sim steps are clamped to 1/30 s, and
/// `MAX_FALL_SPEED` (1900 px/s) is about 63 px per step. A faster body may see
/// the carve closed for one frame; the rescue in `transit_step` still
/// recovers the crossing. Opening early is harmless: the approach carve needs
/// the body to move into a placed, paired portal.
pub(crate) const APPROACH_CARVE_REACH: f32 = 96.0;

/// The capture box extended [`APPROACH_CARVE_REACH`] px outward along the
/// portal normal: where an inbound body must already see the surface open.
/// Geometric only, so frame time does not affect it; the caller adds a
/// "moving into the portal" velocity check.
pub(crate) fn approach_face(portal: &PlacedPortal) -> ae::frame::FaceRect {
    let capture = capture_face(portal);
    ae::frame::FaceRect {
        center: capture.center + capture.normal * (APPROACH_CARVE_REACH * 0.5),
        half_out: capture.half_out + APPROACH_CARVE_REACH * 0.5,
        ..capture
    }
}

/// One step of the transit machine for any body. Pure: from the body geometry,
/// transit and cooldown state, and the portals, it returns the action the
/// caller applies. Every body uses this one path.
#[derive(Clone, Debug)]
pub enum TransitStep {
    /// Not touching a portal (or latched) — do nothing.
    Idle,
    /// Begin transit into this portal: insert [`PortalTransit`], play ENTER sfx.
    Begin {
        channel: PortalChannel,
        portal_pos: Vec2,
    },
    /// Leave the current body unchanged when the map cannot be represented.
    Refused {
        channel: Option<PortalChannel>,
        reason: ae::frame::thread::RefusalReason,
    },
    /// The body fully cleared the plane — remove [`PortalTransit`].
    Clear,
    /// Mid-transit, nothing to apply this frame.
    Continue,
}

/// The admitted geometric map and velocity samples for one root crossing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalTransfer {
    pub map: ae::frame::Sim2,
    pub enter: ae::frame::PortalAperture,
    pub exit: ae::frame::PortalAperture,
    pub entry_channel: PortalChannel,
    pub exit_channel: PortalChannel,
    pub crossing_time: f64,
    pub crossing_point: Vec2,
    pub entry_pos: Vec2,
    pub entry_vel: Vec2,
    /// Velocity after the surface-relative map, before exit-speed assistance.
    pub mapped_vel: Vec2,
    pub exit_pos: Vec2,
    pub exit_vel: Vec2,
    /// Where the body's last straight leg of the tick begins, in the final
    /// chart, and when: the last crossing point carried by that crossing's
    /// map. From it the body travels straight to `exit_pos`. One crossing
    /// gives `map(crossing_point)` at `crossing_time`; a chain, its last hop's.
    pub arrival_point: Vec2,
    pub arrival_time: f64,
}

impl PortalTransfer {
    /// Keep controller motion separate from motion supplied by the world.
    pub fn carried_run(self, source_side: Vec2, destination_side: Vec2, previous: f32) -> Result<f32, ae::frame::NumericFault> {
        self.root().carried_run(source_side, destination_side, previous)
    }

    /// The root transfer this is, in the engine's terms.
    pub fn root(self) -> ae::frame::RootTransfer {
        ae::frame::RootTransfer { map: self.map, entry_vel: self.entry_vel, exit_pos: self.exit_pos,
            mapped_vel: self.mapped_vel, exit_vel: self.exit_vel }
    }

    /// The transfer of a body of `material` at `center` moving at `velocity`
    /// per second of its own `clock`.
    pub fn new(
        center: Vec2,
        velocity: Vec2,
        material: ae::frame::BodyMaterial,
        enter: &PlacedPortal,
        exit: &PlacedPortal,
        tuning: &PortalTuning,
        clock: ae::frame::thread::ClockRate,
    ) -> Result<Self, ae::frame::NumericFault> {
        Self::from_apertures(center, velocity, material, enter.channel, exit.channel,
            enter.aperture(), exit.aperture(), enter.convention, tuning, clock)
    }

    /// The transfer through `entry` to `leaving` at one instant
    /// ([`ae::frame::RootTransfer::through`]).
    #[allow(clippy::too_many_arguments)]
    fn from_apertures(
        center: Vec2, velocity: Vec2, material: ae::frame::BodyMaterial,
        entry_channel: PortalChannel, exit_channel: PortalChannel,
        entry: ae::frame::PortalAperture, leaving: ae::frame::PortalAperture, convention: MapConvention,
        tuning: &PortalTuning, clock: ae::frame::thread::ClockRate,
    ) -> Result<Self, ae::frame::NumericFault> {
        let ae::frame::RootTransfer { map, exit_pos, mapped_vel, exit_vel, .. } = ae::frame::RootTransfer::through(
            &entry, &leaving, convention, center, velocity, material, tuning.min_exit_speed, clock)?;
        Ok(Self {
            map, enter: entry, exit: leaving,
            entry_channel, exit_channel,
            crossing_time: 1.0, crossing_point: center,
            entry_pos: center, entry_vel: velocity, mapped_vel, exit_pos, exit_vel,
            arrival_point: exit_pos, arrival_time: 1.0,
        })
    }
}

/// The first admitted root crossing and the sampled partner pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalCrossing {
    pub root: ae::frame::RootCrossing,
    pub exit: ae::frame::PortalAperture,
    /// Each aperture's published travel this tick, which the motion after
    /// the crossing is continued against.
    pub entry_step: ae::frame::ApertureStep,
    pub exit_step: ae::frame::ApertureStep,
    pub entry_channel: PortalChannel,
    pub exit_channel: PortalChannel,
    /// The map convention of the connection crossed.
    pub convention: MapConvention,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrossingRefusal {
    pub channel: PortalChannel,
    pub reason: ae::frame::thread::RefusalReason,
}

impl PortalTransfer {
    /// Sample one root transfer at its accepted crossing time.
    pub fn at_crossing(crossing: PortalCrossing, center: Vec2, velocity: Vec2,
        material: ae::frame::BodyMaterial, tuning: &PortalTuning, clock: ae::frame::thread::ClockRate,
    ) -> Result<Self, ae::frame::NumericFault> {
        let mut transfer=Self::from_apertures(crossing.root.point,velocity,material,
            crossing.entry_channel,crossing.exit_channel,crossing.root.aperture,crossing.exit,crossing.convention,tuning,clock)?;
        transfer.crossing_time=crossing.root.world_time;
        transfer.crossing_point=crossing.root.point;
        transfer.entry_pos=center;
        transfer.exit_pos=transfer.map.point(center)?;
        transfer.arrival_point=transfer.map.point(crossing.root.point)?;
        transfer.arrival_time=crossing.root.world_time;
        Ok(transfer)
    }
}

/// Compute the transit step for a body. See [`TransitStep`]. `cooldown_pair`
/// is the body's post-jump latch, scoped to the pair it just crossed
/// ([`super::types::PortalTransitCooldown`]). Transit keeps the straddle; it
/// moves no root (the body's motion owner crosses, portal M2).
pub fn transit_step(
    body: ae::BodyKinematics,
    transit: Option<PortalTransit>,
    cooldown_pair: Option<PortalChannel>,
    portals: &[PlacedPortal],) -> TransitStep {
    transit_step_with_record(body, None, transit, cooldown_pair, portals)
}

/// The first crossing of an axis-aligned body over a complete world tick.
pub fn first_portal_crossing(
    from: Vec2, to: Vec2, size: Vec2, portals: &[PlacedPortal],
    backside: Option<crate::PortalBackside>,
) -> Result<Option<f64>, CrossingRefusal> {
    let domain = ae::CombatVolume::aabb(ae::Aabb::new(from, size * 0.5));
    let cast = ae::frame::material_cast::MaterialCast::new(
        ae::frame::thread::MaterialPrimitive::world(&domain),
        from,
        to - from,
        0.0..1.0,
    );
    first_portal_crossing_through(&cast, portals, backside, 1.0).map(|hit| hit.map(|hit| hit.root.toi))
}

/// Follow the recorded host motion and return the pair at the crossing time.
/// A refusal prevents the source operation from committing its candidate.
pub fn first_portal_crossing_through(
    cast: &ae::frame::material_cast::MaterialCast<'_>, portals: &[PlacedPortal],
    backside: Option<crate::PortalBackside>, until: f64,
) -> Result<Option<PortalCrossing>, CrossingRefusal> {
    let usable = crate::transit::usable_portals(portals, backside);
    let mut ordered = usable.iter().collect::<Vec<_>>();
    ordered.sort_by(|a, b| crate::stable_portal_order(a, b));
    let mut first: Option<PortalCrossing> = None;
    for enter in ordered {
        let Some(exit) = find_portal(usable.iter(), enter.channel.partner()) else { continue; };
        let refusal = |reason| CrossingRefusal { channel: enter.channel, reason };
        let Some(root) = cast.crossing(enter.step, enter.aperture(), until).map_err(refusal)? else { continue; };
        if first.is_some_and(|hit| hit.root.toi <= root.toi) { continue; }
        let exit_pose = exit.step.sample(exit.aperture(), root.world_time)
            .map_err(|reason| refusal(ae::frame::thread::RefusalReason::Numeric(reason)))?;
        first = Some(PortalCrossing {
            root, exit: exit_pose, entry_channel: enter.channel, exit_channel: exit.channel,
            entry_step: enter.step, exit_step: exit.step, convention: enter.convention,
        });
    }
    Ok(first)
}

/// Compute transit from overlap. An overlap can begin or clear a straddle;
/// the record says only which pairs the body's step admitted.
#[allow(clippy::too_many_arguments)]
pub fn transit_step_with_record(
    kinematics: ae::BodyKinematics,
    sweep: Option<ae::SweepSample>,
    transit: Option<PortalTransit>,
    cooldown_pair: Option<PortalChannel>,
    portals: &[PlacedPortal],) -> TransitStep {
    let center = kinematics.pos;
    let vel = kinematics.vel;
    let sweep = sweep.filter(|sample| sample.ending_at(center).is_some());
    // The links the motion kernel accepted this travel under. A step it
    // refused and took again with portals closed must not cross here what
    // the kernel refused: closed is no portal, straddled is only the pair
    // the body is already in.
    let narrowed: Vec<PlacedPortal>;
    let portals = match sweep.map(|sample| sample.restriction) {
        Some(ae::PortalRestriction::Closed) => &[][..],
        Some(ae::PortalRestriction::Straddled) => {
            narrowed = portals
                .iter()
                .filter(|portal| {
                    transit.is_some_and(|t| portal.channel == t.straddling || portal.channel == t.straddling.partner())
                })
                .cloned()
                .collect();
            &narrowed[..]
        }
        Some(ae::PortalRestriction::Open) | None => portals,
    };
    let body = kinematics.aabb();
    // Resolve `(straddled, its linked exit)` for a color — both must be placed.
    let pair_for = |c: PortalChannel| -> Option<(PlacedPortal, PlacedPortal)> {
        Some((find_portal(portals, c)?, find_portal(portals, c.partner())?))
    };
    match transit {
        None => {
            // Begin into the first portal (across all pairs) the body enters.
            // The cooldown blocks only the pair just crossed.
            for enter in portals {
                if cooldown_pair.is_some_and(|c| c == enter.channel || c == enter.channel.partner())
                {
                    continue;
                }
                // Need the partner placed, or there's no exit to transit to.
                if find_portal(portals, enter.channel.partner()).is_none() {
                    continue;
                }
                let fits = match material_fits(kinematics, enter) {
                    Ok(fits) => fits,
                    Err(reason) => return TransitStep::Refused { channel: Some(enter.channel), reason: ae::frame::thread::RefusalReason::Numeric(reason) },
                };
                if !fits { continue; }
                let frame = enter.frame();
                // Begin when the leading face reaches the opening from the
                // front: the centroid must be on the room side of the plane
                // (within `TRANSIT_BEGIN_MARGIN`). Otherwise a body behind a
                // thin wall could reach the capture box through it. And in
                // line with the opening, as for its hole (`body_opens`): a body
                // beside it, past an end, is not going through.
                let capture = capture_face(enter);
                let front = pp::front_distance(center, &frame);
                let entering = front > 0.0 || enter.relative_velocity(center, vel).dot(enter.normal) < 0.0;
                if front >= -TRANSIT_BEGIN_MARGIN
                    && entering
                    && crate::snag::in_line_with(crate::snag::Outline::of(kinematics), &enter.aperture())
                    && capture.strict_intersects(body)
                {
                    return TransitStep::Begin {
                        channel: enter.channel,
                        portal_pos: enter.pos,
                    };
                }
            }
            TransitStep::Idle
        }
        Some(t) => {
            // The straddled portal or its partner was removed → end transit.
            let Some((enter, _exit)) = pair_for(t.straddling) else {
                return TransitStep::Clear;
            };
            // Stay engaged so the carve stays open while the body sinks and
            // crosses. The cooldown latch (set on transfer) stops re-entry.
            let still_engaged = if t.crossed {
                pp::straddles(body, &enter.aperture())
            } else {
                capture_face(&enter).strict_intersects(body)
            };
            if still_engaged {
                TransitStep::Continue
            } else {
                TransitStep::Clear
            }
        }
    }
}

#[cfg(test)]
mod tests;
