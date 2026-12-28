use crate::Vec2;
use crate::collision_semantics::{
    Axis, AxisConstraintConflict, AxisRole, Contact, ContactKind, axis_role,
    is_contact_range_snap, is_full_collision_surface, surface_supports_body_at_rest,
};
use crate::geometry::{Aabb, AabbExt};
use crate::world::{BlockKind, World};

pub(crate) fn apply_side_contact(
    wall: &mut crate::body_clusters::BodyWallState,
    world_normal: Vec2,
    gravity_dir: Vec2,
) {
    let frame = crate::AccelerationFrame::new(gravity_dir);
    let local_side_normal = world_normal.dot(frame.side);
    if local_side_normal.abs() >= 0.5 {
        wall.on_wall = true;
        wall.wall_normal_x = local_side_normal.signum();
    }
}

/// A submerged body has no block contacts, including hazards.
fn block_passable_while_submerged(body_mode: &crate::body_clusters::BodyModeState) -> bool {
    matches!(
        body_mode.body_mode,
        crate::player_state::BodyMode::Submerged
    )
}

/// Movement and repair use one passability policy. A climb permits only
/// blocks in the active climbable region. It does not permit hazards.
#[derive(Clone, Copy)]
pub(super) struct BodyCollisionPolicy<'a> {
    body_mode: &'a crate::body_clusters::BodyModeState,
    env_contact: &'a crate::body_clusters::BodyEnvironmentContact,
    /// The lines this body carries are not obstacles to it.
    carrier: Option<u64>,
}

impl BodyCollisionPolicy<'_> {
    /// Whether `block` is not there, for this body, this step.
    fn passes_through(&self, block: &crate::world::Block) -> bool {
        block_passable_while_submerged(self.body_mode)
            || block_passable_during_climb_clusters(self.body_mode, self.env_contact, block)
    }
}

fn block_passable_during_climb_clusters(
    body_mode: &crate::body_clusters::BodyModeState,
    env_contact: &crate::body_clusters::BodyEnvironmentContact,
    block: &crate::world::Block,
) -> bool {
    if !matches!(body_mode.body_mode, crate::player_state::BodyMode::Climbing) {
        return false;
    }
    let Some(contact) = env_contact.climbable else {
        return false;
    };
    if matches!(block.kind, BlockKind::Hazard) {
        return false;
    }
    contact.region_aabb.strict_intersects(block.aabb)
}

fn axis_vec(axis: Axis, along: f32) -> Vec2 {
    match axis {
        Axis::X => Vec2::new(along, 0.0),
        Axis::Y => Vec2::new(0.0, along),
    }
}

fn axis_component(v: Vec2, axis: Axis) -> f32 {
    match axis {
        Axis::X => v.x,
        Axis::Y => v.y,
    }
}

fn zero_axis_vel(kinematics: &mut crate::body_clusters::BodyKinematics, axis: Axis) {
    match axis {
        Axis::X => kinematics.vel.x = 0.0,
        Axis::Y => kinematics.vel.y = 0.0,
    }
}

/// Sweep and repair canonical material. Conflicting correction bounds report
/// a crush without choosing an occupied position.
#[allow(clippy::too_many_arguments)]
pub(super) fn sweep_player_axis_clusters(
    world: &World,
    kinematics: &mut crate::body_clusters::BodyKinematics,
    ground: &mut crate::body_clusters::BodyGroundState,
    wall: &mut crate::body_clusters::BodyWallState,
    body_mode: &crate::body_clusters::BodyModeState,
    env_contact: &crate::body_clusters::BodyEnvironmentContact,
    axis: Axis,
    delta_along: f32,
    prev_feet_coord: f32,
    drop_through: bool,
    gravity_dir: Vec2,
    contacts: &mut Vec<Contact>,
    admission: &mut Option<crate::frame::thread::MotionAdmission<'_>>,
    refusal: &mut Option<crate::frame::thread::Refusal>,
    carrier: Option<u64>,
) -> Option<AxisConstraintConflict> {
    let delta = axis_vec(axis, delta_along);
    if refusal.is_none() && moves_in_the_open(world, kinematics, delta, *admission) {
        if delta_along != 0.0 {
            kinematics.pos += delta;
        }
        return None;
    }
    let policy = BodyCollisionPolicy {
        body_mode,
        env_contact,
        carrier,
    };
    // Correct gravity penetration before transverse motion. Keep the imposed
    // velocity and contact state until the movement sweep resolves them.
    if axis_role(axis, gravity_dir) == AxisRole::Side {
        let conflict = resolve_material_axis_repair(world, kinematics, ground, wall, policy,
            crate::collision_semantics::gravity_axis(gravity_dir), prev_feet_coord,
            drop_through, gravity_dir, contacts, *admission, refusal, RepairStage::BeforeSweep);
        if conflict.is_some() || refusal.is_some() { return conflict; }
    }
    // A still body needs no sweep only while nothing that could reach it
    // moves: a moving obstacle can cross a thin body inside one tick and
    // leave no overlap at the endpoint for repair to see (M3).
    if delta_along == 0.0 && !geometry_moves_near(world, kinematics.aabb(), carrier, *admission) {
        return resolve_material_axis_repair(
            world,
            kinematics,
            ground,
            wall,
            policy,
            axis,
            prev_feet_coord,
            drop_through,
            gravity_dir,
            contacts,
            *admission,
            refusal,
            RepairStage::AfterSweep,
        );
    }

    let grounded = ground.on_ground.then(|| {
        let body = kinematics.aabb();
        // A landing rounds the center away from the support. In an exact
        // fit, the head can graze the roof by one float step of the center.
        let center = kinematics.pos.dot(gravity_dir);
        let head = center.next_up() - body.gravity_half(gravity_dir);
        (head, body.feet_coord(gravity_dir))
    });
    let query = (|| {
        use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
        let numeric = |fault| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(fault) };
        let domain = kinematics.canonical_material().map_err(numeric)?;
        let [start, end] = crate::frame::thread::step_window(*admission);
        let cast = MaterialCast::new(MaterialPrimitive {
            domain: &domain, to_world: kinematics.material_map().map_err(numeric)?,
        }, kinematics.pos, delta, start..end).carried_by(policy.carrier);
        *admission = cast.motion_admission(*admission)?;
        let cells = cast.cells(*admission)?;
        let links = *admission;
        let result = world.first_material_contact(&cells, |collider, part, hit| {
            let normal = hit.map.direction(hit.normal);
            // The material point's own travel in the obstacle's chart: through
            // a portal, its exit's drift and turn move it too, in the same
            // per-tick unit as `delta` (M3). Without a portal it is the map.
            let travelled = match links.filter(|_| !hit.path.is_empty()) {
                Some(links) => links.carry_displacement(&hit.path, hit.point, delta, hit.world_time)?,
                None => hit.map.vector(delta).map_err(numeric)?,
            };
            let relative = travelled - collider.displacement_at(hit.world_point, hit.world_time);
            if relative.dot(normal) >= -1.0e-7 { return Ok(false); }
            let gravity_pass = axis_role(axis, gravity_dir) == AxisRole::Gravity;
            Ok(match collider {
                crate::world::MaterialCollider::Block(block) => {
                    if policy.passes_through(block) { false }
                    else { match block.kind {
                        // Crossed from above only: feet that began inside the
                        // platform (a climber passing up through it) fall
                        // through it, as `one_way_landing_from_previous_feet`.
                        BlockKind::OneWay => gravity_pass && !drop_through && normal.dot(-gravity_dir) > 0.5
                            && prev_feet_coord <= block.aabb.head_coord(gravity_dir)
                                + crate::collision_semantics::ContactBands::of(kinematics.material).crossing
                                + (-block.velocity.dot(gravity_dir)).max(0.0),
                        BlockKind::BonkOnly => normal.dot(gravity_dir) > 0.5,
                        // A SEAM IS NOT A WALL. A body that walks up a line
                        // onto a block is put on the line, which can leave its
                        // feet a fraction below the block's top where the two
                        // meet (0.32 px measured at a 28° slope); the side of
                        // the block then stopped it at the top of the slope.
                        // A face whose top is no more than the edge slop above
                        // a grounded body's feet is walked onto, and the
                        // gravity repair stands the body on the top.
                        // A seam joins two surfaces: geometry, not a body
                        // band, so it does not convert with the body.
                        kind => is_full_collision_surface(kind) && (gravity_pass || grounded.is_none_or(|(head, feet)| {
                            let seam = block.aabb.head_coord(gravity_dir) >= feet - crate::collision_semantics::EDGE_OVERLAP_SLOP;
                            let graze = hit.path.is_empty() && block.velocity == Vec2::ZERO
                                && block.aabb.feet_coord(gravity_dir) <= head;
                            !seam && !graze
                        })),
                    } }
                }
                crate::world::MaterialCollider::Chain { chain, segment, .. } => {
                    if chain.kind == crate::world::SurfaceKind::Solid && chain.closed { true }
                    else if !gravity_pass || drop_through { false }
                    else {
                        let face = chain.normal_at_time(segment, hit.world_time).map_err(numeric)?;
                        if !crate::walkable_lines::supports_walker(face, hit, gravity_dir) { false }
                        else if hit.toi != 0.0 { true }
                        else {
                            let (a, _) = chain.segment_at_time(segment, hit.world_time).map_err(numeric)?;
                            cells.in_front_of(part, 0.0, a, face.as_dvec2())?
                        }
                    }
                }

                // An end of the opening the body goes through (portal P3):
                // past it the plane is the host.
                crate::world::MaterialCollider::Rim(_) => true,
            })
        });
        result
    })();
    let hit = match query {
        Ok(hit) => hit,
        Err(reason) => { *refusal = Some(reason); return None; }
    };
    if let Some(hit) = hit {
        if let (crate::world::MaterialCollider::Rim(rim), Some(admission)) = (hit.collider, *admission) {
            if let Some(aligned) = guide_at_rim(world, *kinematics, policy, delta, admission, rim, &hit.contact) {
                kinematics.pos = aligned;
                return None;
            }
        }
        let contact = hit.contact;
        let step = delta.as_dvec2() * contact.toi;
        let normal = contact.normal;
        let position = kinematics.pos.as_dvec2() + step;
        kinematics.pos = position.as_vec2();
        for component in 0..2 {
            if f64::from(normal[component]) * (f64::from(kinematics.pos[component]) - position[component]) < 0.0 {
                kinematics.pos[component] = if normal[component] > 0.0 {
                    kinematics.pos[component].next_up()
                } else { kinematics.pos[component].next_down() };
            }
        }
        let surface_velocity = match hit.collider.step_in_root(&contact, *admission) {
            Ok(step) => step,
            Err(reason) => { *refusal = Some(reason); return None; }
        };
        let remaining_surface = surface_velocity * (1.0 - contact.toi) as f32;
        let carry = normal * remaining_surface.dot(normal).max(0.0);
        kinematics.pos += axis_vec(axis, axis_component(carry, axis));
        let impact = crate::collision_semantics::closing_speed(kinematics.vel, normal);
        zero_axis_vel(kinematics, axis);
        let kind = if crate::walkable_lines::walkable_face(normal, gravity_dir) {
            ground.on_ground = true;
            ContactKind::Support
        } else if normal.dot(gravity_dir) > 0.5 {
            ground.head_contact = true;
            ContactKind::Head
        } else {
            apply_side_contact(wall, normal, gravity_dir);
            ContactKind::Side
        };
        contacts.push(Contact { kind, point: contact.point, normal, toi: contact.toi as f32,
            surface_velocity, impact_speed: impact, involuntary: false, source: hit.collider.source(),
            met: met_through(hit.collider, &contact) });
    } else {
        kinematics.pos += delta;
    }
    resolve_material_axis_repair(world, kinematics, ground, wall, policy, axis,
        prev_feet_coord, drop_through, gravity_dir, contacts, *admission, refusal, RepairStage::AfterSweep)
}

/// Whether nothing of the room is near the path of a body that moves by
/// `delta`: the sweep and its repairs would meet nothing. `false` where they
/// would have more to say than that: a portal, a scaled or a paired body, or
/// numbers near the limits of the chart.
fn moves_in_the_open(
    world: &World,
    kinematics: &crate::BodyKinematics,
    delta: Vec2,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> bool {
    /// Farther than each contact band reaches past the material.
    const CLEARANCE: Vec2 = Vec2::splat(4.0);
    /// The chart resolves a feature of one pixel well inside this.
    const FAR: f32 = 65_536.0;
    let plain = admission.is_none_or(|admission| admission.links.is_empty() && admission.budget.max_pieces > 0)
        && kinematics.material.is_unit_scale()
        && matches!(kinematics.material.profile(), crate::frame::EnvironmentalProfile::Rectangle)
        && kinematics.canonical_size.is_finite()
        && kinematics.canonical_size.min_element() >= 1.0;
    if !plain {
        return false;
    }
    let body = kinematics.aabb();
    let path = Aabb {
        min: body.min.min(body.min + delta) - CLEARANCE,
        max: body.max.max(body.max + delta) + CLEARANCE,
    };
    // A number that is not finite fails here as well.
    path.min.min_element() > -FAR && path.max.max_element() < FAR
        && path.min.is_finite() && path.max.is_finite()
        && !world.blocks.any_swept_near(path)
        && !world.chains.any_swept_near(path)
}

/// At an approaching rim contact, make the smallest clear move along the opening.
fn guide_at_rim(
    world: &World,
    mut body: crate::BodyKinematics,
    policy: BodyCollisionPolicy<'_>,
    delta: Vec2,
    admission: crate::frame::thread::MotionAdmission<'_>,
    rim: crate::frame::material_cast::RimObstacle,
    contact: &crate::frame::material_cast::MaterialCastHit,
) -> Option<Vec2> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, RimResponse}};
    use crate::world::MaterialCollider;
    if !contact.path.is_empty() {
        return None;
    }
    let link = admission.links.iter().find(|link| link.key == rim.link && link.rim == RimResponse::GuideInward)?;
    let opening = link.snapshot_at(contact.world_time).ok()?.enter;
    let frame = opening.frame;
    let normal = frame.normal;
    let tangent = frame.tangent();
    let [start, end] = admission.span.window;
    let rim_step = MaterialCollider::Rim(rim).displacement_at(contact.world_point, contact.world_time);
    let relative = delta - rim_step * (end - start) as f32;
    if relative.dot(normal) >= -1.0e-6 {
        return None;
    }
    body.pos += delta * contact.toi as f32;
    let radius = body.projected_half_extent(tangent.as_dvec2()).ok()? as f32;
    let free = opening.half_length - radius;
    let center = (body.pos - frame.origin).dot(tangent);
    if free < 0.0 || center.abs() >= opening.half_length + radius {
        return None;
    }
    // The body must fit after its position is rounded, and a position far from
    // the origin of the room has a coarse step.
    let grain = 2.0 * f32::EPSILON * body.pos.abs().max(frame.origin.abs()).max_element();
    let inset = (free - grain).max(0.0);
    let correction = tangent * (center.clamp(-inset, inset) - center);
    if correction == Vec2::ZERO {
        return None;
    }
    let domain = body.canonical_material().ok()?;
    let time = contact.world_time;
    let cells = MaterialCast::new(MaterialPrimitive {
        domain: &domain, to_world: body.material_map().ok()?,
    }, body.pos, correction, time..time).carried_by(policy.carrier).cells(None).ok()?;
    let blocked = world.first_material_contact(&cells, |collider, _, hit| {
        Ok(correction.dot(hit.normal) < -1.0e-6 && match collider {
            MaterialCollider::Block(block) => is_full_collision_surface(block.kind) && !policy.passes_through(block),
            MaterialCollider::Chain { chain, .. } => chain.closed && chain.kind == crate::world::SurfaceKind::Solid,
            MaterialCollider::Rim(_) => false,
        })
    }).ok()?.is_some();
    (!blocked).then_some(body.pos + correction)
}

#[derive(Clone, Copy)]
enum RepairStage { BeforeSweep, AfterSweep }

/// A contact met through a portal, in the chart it was met in (M1c): the
/// physical point, the normal carried out of the root chart by the path's
/// map, and the surface's own motion there. `None` for a contact met in the
/// body's own chart, whose root facts are already where the surface is.
pub(super) fn met_through(collider: crate::world::MaterialCollider<'_>, hit: &crate::frame::material_cast::MaterialCastHit)
    -> Option<crate::collision_semantics::MetThrough> {
    let link = *hit.path.first()?;
    Some(crate::collision_semantics::MetThrough {
        link,
        hops: u8::try_from(hit.path.len()).unwrap_or(u8::MAX),
        point: hit.world_point,
        normal: hit.map.direction(hit.normal),
        surface_velocity: collider.displacement_at(hit.world_point, hit.world_time),
    })
}

pub(super) struct GroundedAdvance {
    pub start: Vec2,
    pub end: Vec2,
    pub travel: crate::LinearTravel,
    pub material: crate::frame::BodyMaterial,
    pub turn: Option<crate::SourceTurn>,
    pub supports: [Option<Contact>; 2],
    pub obstruction: Option<Contact>,
}

pub(super) fn admit_grounded_path(
    world: &World, body: &crate::BodyKinematics, down: Vec2,
    path: super::grounded_path::GroundedPath<'_>, carrier: Option<u64>,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<GroundedAdvance, crate::frame::thread::Refusal> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    use crate::world::MaterialCollider;
    let numeric = |reason| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(reason) };
    let domain = body.canonical_material().map_err(numeric)?;
    let polygon = domain.polygon().expect("a canonical box has a polygon");
    let [start, end] = crate::frame::thread::step_window(admission);
    let span = end - start;
    let cast = MaterialCast::new(MaterialPrimitive { domain: &domain,
        to_world: body.material_map().map_err(numeric)? }, body.pos, path.delta, start..end).carried_by(carrier);
    let admission = cast.motion_admission(admission)?;
    let cells = cast.prefix(path.until)?.cells(admission)?;
    let hit = world.first_material_contact(&cells, |collider, part, hit| {
        let normal = hit.map.direction(hit.normal);
        let travel = if let Some(links) = admission.filter(|_| !hit.path.is_empty() && span > 0.0) {
            links.carry_displacement(&hit.path, hit.point, path.delta / span as f32, hit.world_time)? * span as f32
        } else {
            hit.map.vector(path.delta).map_err(numeric)?
        };
        let relative = travel - collider.displacement_at(hit.world_point, hit.world_time) * span as f32;
        if relative.dot(normal) >= -1.0e-6 {
            return Ok(false);
        }
        if collider.clears_material_contact(part, &polygon, hit, span).map_err(numeric)? {
            return Ok(false);
        }
        Ok(match collider {
            MaterialCollider::Block(block) => match block.kind {
                // Its top, and not the contact: where the body is through it
                // already, the contact is on the body.
                BlockKind::OneWay => hit.normal.dot(-down) > 0.5
                    && cells.in_front_of(part, 0.0, block.face_at(normal, start), normal.as_dvec2())?,
                BlockKind::BonkOnly => hit.normal.dot(down) > 0.5,
                kind => is_full_collision_surface(kind),
            },
            MaterialCollider::Chain { chain, segment, .. } => {
                if chain.closed && chain.kind == crate::world::SurfaceKind::Solid { true }
                else {
                    let face = chain.normal_at_time(segment, hit.world_time).map_err(numeric)?;
                    let (a, _) = chain.segment_at_time(segment, start).map_err(numeric)?;
                    relative.dot(face) < -1.0e-6
                        && crate::walkable_lines::supports_walker(face, hit, down)
                        && cells.in_front_of(part, 0.0, a,
                            chain.normal_at_time(segment, start).map_err(numeric)?.as_dvec2())?
                }
            }
            MaterialCollider::Rim(_) => true,
        })
    })?;
    let until = hit.as_ref().map_or(path.until, |hit| hit.contact.toi);
    let end = (body.pos.as_dvec2() + path.delta.as_dvec2() * until).as_vec2();
    let obstruction = if let Some(hit) = hit {
        let contact = hit.contact;
        Some(Contact {
            kind: if contact.normal.dot(down) > 0.5 { ContactKind::Head } else { ContactKind::Side },
            point: contact.point, normal: contact.normal, toi: until as f32,
            surface_velocity: hit.collider.step_in_root(&contact, admission)?,
            impact_speed: crate::collision_semantics::closing_speed(body.vel, contact.normal),
            involuntary: false, source: hit.collider.source(), met: met_through(hit.collider, &contact),
        })
    } else { None };
    Ok(GroundedAdvance { start: body.pos, end, travel: crate::LinearTravel::Prefix { delta: path.delta, until },
        material: body.material, turn: None, supports: [Some(path.support(end)), None], obstruction })
}

#[allow(clippy::too_many_arguments)]
fn material_axis_hits<'w>(
    world: &'w World, kinematics: &crate::BodyKinematics, policy: BodyCollisionPolicy<'_>,
    axis: Axis, prev_feet_coord: f32, drop_through: bool, gravity_dir: Vec2,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<Vec<(crate::world::MaterialCollider<'w>, crate::frame::material_cast::PolygonAxisContact)>, crate::frame::thread::Refusal> {
    use crate::frame::{material_cast::MaterialCast, thread::{MaterialPrimitive, Refusal, RefusalReason}};
    let numeric = |fault| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(fault) };
    let domain = kinematics.canonical_material().map_err(numeric)?;
    // At the operation's end: the tick's, or its crossing's (portal M2).
    let [_, end] = crate::frame::thread::step_window(admission);
    let cells = MaterialCast::new(MaterialPrimitive { domain: &domain,
        to_world: kinematics.material_map().map_err(numeric)? }, kinematics.pos,
        Vec2::ZERO, end..end).carried_by(policy.carrier).cells(admission)?;
    let hits = world.material_axis_contacts(&cells, axis_vec(axis, 1.0))?;
    let role = axis_role(axis, gravity_dir);
    let mut accepted = Vec::new();
    for (collider, hit) in hits {
        let normal = hit.contact.normal;
        let support = normal.dot(-gravity_dir) > 0.5;
        let eligible = match collider {
            crate::world::MaterialCollider::Block(block) => !policy.passes_through(block) && match block.kind {
                BlockKind::OneWay => role == AxisRole::Gravity && !drop_through && support
                    && prev_feet_coord <= hit.contact.point.dot(gravity_dir) + crate::collision_semantics::ContactBands::of(kinematics.material).crossing,
                BlockKind::BonkOnly => false,
                kind => is_full_collision_surface(kind),
            },
            crate::world::MaterialCollider::Chain { chain, segment, .. } => {
                if chain.closed && chain.kind == crate::world::SurfaceKind::Solid { true }
                else {
                    let face = match chain.normal_at_time(segment, end) {
                        Ok(face) => face,
                        Err(fault) => return Err(numeric(fault)),
                    };
                    // A static sample cannot board an open one-way line.
                    // Its crossing or walking policy admits new support.
                    hit.displacement == 0.0 && role == AxisRole::Gravity && !drop_through
                        && crate::walkable_lines::supports_walker(face, &hit.contact, gravity_dir)
                }
            }
            // The axis visit reads room geometry only; the sweep meets rims.
            crate::world::MaterialCollider::Rim(_) => false,
        };
        let gravity_contact = hit.minimum_normal.dot(gravity_dir).abs()
            >= hit.minimum_normal.dot(gravity_dir.perp()).abs();
        if !eligible || (role == AxisRole::Gravity) != gravity_contact { continue; }
        let delta = axis_vec(axis, hit.displacement as f32);
        if !is_contact_range_snap(delta, kinematics.aabb()) { continue; }
        accepted.push((collider, hit));
    }
    Ok(accepted)
}

/// The conflict a one-sided repair would make: the body moved to `claim`'s
/// bound overlaps a claimant pushing it back (past numeric touch).
/// `None` when the move is free or there is no claim.
#[allow(clippy::too_many_arguments)]
fn opposed_after_repair(
    world: &World, kinematics: &crate::BodyKinematics, policy: BodyCollisionPolicy<'_>,
    axis: Axis, prev_feet_coord: f32, drop_through: bool, gravity_dir: Vec2,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    hits: &[(crate::world::MaterialCollider<'_>, crate::frame::material_cast::PolygonAxisContact)],
    claim: Option<(f64, usize)>,
) -> Result<Option<AxisConstraintConflict>, crate::frame::thread::Refusal> {
    let Some((bound, at)) = claim else { return Ok(None) };
    let centre = f64::from(axis_component(kinematics.pos, axis));
    let push = bound - centre;
    let mut moved = *kinematics;
    match axis { Axis::X => moved.pos.x = bound as f32, Axis::Y => moved.pos.y = bound as f32 }
    // A numeric touch is no claim; an overlap of a hundredth of a pixel is.
    let slop = 0.01;
    let back = material_axis_hits(world, &moved, policy, axis, prev_feet_coord, drop_through, gravity_dir, admission)?;
    let Some((other, hit)) = back.into_iter()
        .filter(|(_, hit)| hit.displacement * push < 0.0 && hit.displacement.abs() > slop)
        .max_by(|(_, x), (_, y)| x.displacement.abs().total_cmp(&y.displacement.abs())) else { return Ok(None) };
    let opposed = bound + hit.displacement;
    let (first, first_hit) = &hits[at];
    // A one-way support yields when the game says so (the crush policy's
    // `one_way_yields`, set on the world): it lets go of a body it pinches,
    // which then falls through it. Otherwise the pinch is reported, as any
    // other is, for the body's crush response.
    let one_way = |collider: &crate::world::MaterialCollider<'_>| matches!(collider,
        crate::world::MaterialCollider::Block(block) if block.kind == BlockKind::OneWay);
    if world.one_way_yields && (one_way(first) || one_way(&other)) { return Ok(None); }
    let motion = |collider: &crate::world::MaterialCollider<'_>, contact| collider.step_in_root(contact, admission)
        .map(|step| axis_component(step, axis));
    let first_motion = motion(first, &first_hit.contact)?;
    let other_motion = motion(&other, &hit.contact)?;
    // `min_center` is the claim pushing toward +axis.
    Ok(Some(if push > 0.0 {
        AxisConstraintConflict { axis, min_center: bound as f32, max_center: opposed as f32,
            min_source: first.source(), max_source: other.source(), min_motion: first_motion, max_motion: other_motion }
    } else {
        AxisConstraintConflict { axis, min_center: opposed as f32, max_center: bound as f32,
            min_source: other.source(), max_source: first.source(), min_motion: other_motion, max_motion: first_motion }
    }))
}

/// Sample support with the same geometry and policy as material repair.
pub(super) fn material_support_at_rest(
    world: &World, clusters: &crate::body_clusters::BodyClustersMut<'_>, gravity_dir: Vec2,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> Result<bool, crate::frame::thread::Refusal> {
    if let crate::frame::EnvironmentalProfile::Paired(profile) = clusters.kinematics.material.profile() {
        let pose = super::paired_support::propose(world, clusters.kinematics, profile,
            super::paired_support::FootQuery::standing(clusters.kinematics, gravity_dir))
            .map_err(|fault| crate::frame::thread::Refusal { path: vec![], link: None,
                reason: crate::frame::thread::RefusalReason::Numeric(fault) })?;
        return Ok(!matches!(pose.support, super::paired_support::PairSupport::Unsupported));
    }
    if crate::walkable_lines::stood_on_material_line(world, clusters.kinematics, gravity_dir, admission)?.is_some() {
        return Ok(true);
    }
    let policy = BodyCollisionPolicy { body_mode: clusters.body_mode, env_contact: clusters.env_contact, carrier: clusters.carrier };
    // Feet that rest ON a floor do not overlap it, and the hits are overlaps:
    // the body is asked CONTACT_SLOP further along gravity, the band the
    // resting-support rule allows (`surface_supports_body_at_rest`). Asked
    // where it stands, every body placed on its floor read airborne and
    // "landed" on its first tick, with a landing sound.
    let mut probe = *clusters.kinematics;
    probe.pos += gravity_dir.normalize_or_zero() * crate::collision_semantics::ContactBands::of(clusters.kinematics.material).contact;
    let hits = material_axis_hits(world, &probe, policy,
        crate::collision_semantics::gravity_axis(gravity_dir), clusters.kinematics.aabb().feet_coord(gravity_dir),
        false, gravity_dir, admission)?;
    Ok(hits.iter().any(|(_, hit)| crate::walkable_lines::walkable_face(hit.contact.normal, gravity_dir)))
}

/// Could relative motion this tick bring geometry to `body`, though the body
/// itself does not move along the axis? A moving block or line whose swept
/// bounds reach it (its own carrier excepted, as in the sweep), or a moving
/// portal on its admission.
fn geometry_moves_near(
    world: &World, body: crate::Aabb, carrier: Option<u64>,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
) -> bool {
    admission.is_some_and(|admission| admission.links.iter().any(|link| link.moves()))
        || world.blocks.moving_near(body, |_| true)
        || world.chains.moving_near(body, |chain| !(chain.carrier.is_some() && chain.carrier == carrier))
}

/// Repair and support use the same material cells as continuous contact.
#[allow(clippy::too_many_arguments)]
fn resolve_material_axis_repair(
    world: &World,
    kinematics: &mut crate::BodyKinematics,
    ground: &mut crate::body_clusters::BodyGroundState,
    wall: &mut crate::body_clusters::BodyWallState,
    policy: BodyCollisionPolicy<'_>,
    axis: Axis,
    prev_feet_coord: f32,
    drop_through: bool,
    gravity_dir: Vec2,
    contacts: &mut Vec<Contact>,
    admission: Option<crate::frame::thread::MotionAdmission<'_>>,
    refusal: &mut Option<crate::frame::thread::Refusal>,
    stage: RepairStage,
) -> Option<AxisConstraintConflict> {
    let mut hits = match material_axis_hits(world, kinematics, policy, axis, prev_feet_coord,
        drop_through, gravity_dir, admission) {
        Ok(hits) => hits,
        Err(reason) => { *refusal = Some(reason); return None; }
    };
    hits.sort_by(|(a, x), (b, y)| x.displacement.total_cmp(&y.displacement)
        .then(a.cmp_identity(*b)).then(x.contact.path.cmp(&y.contact.path)));
    let centre = axis_component(kinematics.pos, axis);
    let mut lower: Option<(f64, usize)> = None;
    let mut upper: Option<(f64, usize)> = None;
    for (index, (_, hit)) in hits.iter().enumerate() {
        let bound = f64::from(centre) + hit.displacement;
        if hit.displacement > 0.0 && lower.as_ref().is_none_or(|(old, _)| bound > *old) {
            lower = Some((bound, index));
        }
        if hit.displacement < 0.0 && upper.as_ref().is_none_or(|(old, _)| bound < *old) {
            upper = Some((bound, index));
        }
    }
    let conflict = match (&lower, &upper) {
        (Some((min, min_at)), Some((max, max_at))) if min > max => {
            // Each claimant's motion this step, in the root chart: what C1
            // reads the driver from.
            let motion = |at: usize| {
                let (collider, hit) = &hits[at];
                collider.step_in_root(&hit.contact, admission).map(|step| axis_component(step, axis))
            };
            let (min_motion, max_motion) = match (motion(*min_at), motion(*max_at)) {
                (Ok(min), Ok(max)) => (min, max),
                (Err(reason), _) | (_, Err(reason)) => { *refusal = Some(reason); return None; }
            };
            Some(AxisConstraintConflict {
                axis, min_center: *min as f32, max_center: *max as f32,
                min_source: hits[*min_at].0.source(), max_source: hits[*max_at].0.source(),
                min_motion, max_motion,
            })
        }
        _ => None,
    };
    // A claim from one side alone moves the body; a move that lands it in a
    // claimant on the other side is the same empty interval met one side at
    // a time (a press over a body on a floor pushed it into the floor, and the
    // next repair pushed it back under the press, and neither saw a pinch:
    // crushing C4). It is reported, and the body is not moved.
    let conflict = match conflict {
        Some(conflict) => Some(conflict),
        None => match opposed_after_repair(world, kinematics, policy, axis, prev_feet_coord, drop_through,
            gravity_dir, admission, &hits, lower.as_ref().or(upper.as_ref()).copied()) {
            Ok(conflict) => conflict,
            Err(reason) => { *refusal = Some(reason); return None; }
        },
    };
    if conflict.is_none() {
        if let Some((bound, _)) = lower.as_ref().or(upper.as_ref()) {
            let sign = (*bound - f64::from(centre)).signum();
            let mut coordinate = *bound as f32;
            if sign * (f64::from(coordinate) - *bound) < 0.0 {
                coordinate = if sign > 0.0 { coordinate.next_up() } else { coordinate.next_down() };
            }
            match axis { Axis::X => kinematics.pos.x = coordinate, Axis::Y => kinematics.pos.y = coordinate }
        }
    }
    if matches!(stage, RepairStage::BeforeSweep) { return conflict; }
    for (collider, hit) in hits {
        let normal = hit.contact.normal;
        let kind = if crate::walkable_lines::walkable_face(normal, gravity_dir) {
            ground.on_ground = true;
            ContactKind::Support
        } else if normal.dot(gravity_dir) > 0.5 {
            ground.head_contact = true;
            ContactKind::Head
        } else {
            apply_side_contact(wall, normal, gravity_dir);
            ContactKind::Side
        };
        let surface_velocity = match collider.step_in_root(&hit.contact, admission) {
            Ok(velocity) => velocity,
            Err(reason) => { *refusal = Some(reason); return None; }
        };
        let impact_speed = crate::collision_semantics::closing_speed(kinematics.vel, normal);
        zero_axis_vel(kinematics, axis);
        contacts.push(Contact { kind, point: hit.contact.point, normal, toi: 0.0,
            surface_velocity, impact_speed, involuntary: false, source: collider.source(),
            met: met_through(collider, &hit.contact) });
    }
    conflict
}

/// AABB-only variant of [`standing_on_one_way`]. Cluster-aware
/// callers pass the oriented body AABB directly. Gravity-relative: the body
/// rests on the one-way's anti-gravity support face, so drop-through detection
/// flips with gravity like the landing sweep already does. A walkable line
/// (`walkable_lines`) is one-way too, so standing on one counts.
pub fn standing_on_one_way_aabb(world: &World, body: Aabb, gravity_dir: Vec2, bands: crate::collision_semantics::ContactBands) -> bool {
    world.blocks.in_region(crate::collision_semantics::support_region(body, gravity_dir, bands.contact)).any(|block| {
        matches!(block.kind, BlockKind::OneWay)
            && surface_supports_body_at_rest(block.kind, body, block.aabb, gravity_dir, false, bands)
    }) || crate::walkable_lines::standing_on_line(world, body, gravity_dir, bands).is_some_and(|line| {
        let chain = &world.chains[line.chain];
        !chain.closed || chain.kind != crate::world::SurfaceKind::Solid
    })
}

/// A solid floor between the feet and a platform takes priority.
pub(super) fn approaching_one_way(
    world: &World,
    body: &crate::BodyKinematics,
    down: Vec2,
    reach: f32,
) -> bool {
    use crate::world::{MaterialCollider, SurfaceKind};
    if reach <= 0.0 {
        return false;
    }
    let Ok(Some(hit)) = world.material_support(*body, down, reach, 1.0, None) else {
        return false;
    };
    match hit.collider {
        MaterialCollider::Block(block) => block.kind == BlockKind::OneWay,
        MaterialCollider::Chain { chain, .. } => !chain.closed || chain.kind != SurfaceKind::Solid,
        MaterialCollider::Rim(_) => false,
    }
}

pub(super) fn standing_on_one_way(world: &World, body: &crate::BodyKinematics, down: Vec2) -> bool {
    let crate::frame::EnvironmentalProfile::Paired(profile) = body.material.profile() else {
        return standing_on_one_way_aabb(world, body.aabb(), down, crate::collision_semantics::ContactBands::of(body.material));
    };
    let Ok(pose) = super::paired_support::propose(world, body, profile,
        super::paired_support::FootQuery::standing(body, down)) else { return false; };
    pose.support.contacts().into_iter().flatten().flatten().any(|contact| {
        use crate::collision_semantics::ContactSource;
        match contact.source {
            ContactSource::Block { kind, .. } => kind == BlockKind::OneWay,
            ContactSource::Chain { chain, .. } => {
                let surface = &world.chains[chain as usize];
                !surface.closed || surface.kind != crate::world::SurfaceKind::Solid
            }
            _ => false,
        }
    })
}

/// IS THIS BODY STANDING ON THE BRINK — supported where it is, but not if it
/// leaned `margin` of its own half-width further along `facing`?
///
/// ⭐ A FACT, NOT A RULE. Collision is untouched: this asks the SAME
/// `surface_supports_body_at_rest` question the landing sweep asks, at a probe
/// shifted toward the edge the body is facing. Control and animation read the
/// answer; nothing here moves a body or refuses it a step.
///
/// `margin <= 0.0` can never teeter, which is what every body did before this
/// existed.
pub fn teetering_at_edge(
    world: &World,
    body: Aabb,
    frame: crate::MotionFrame,
    facing: f32,
    margin: f32,
    bands: crate::collision_semantics::ContactBands,
) -> bool {
    if margin <= 0.0 || facing == 0.0 {
        return false;
    }
    let gravity_dir = frame.down();
    let supported = |at: Aabb| {
        crate::collision_semantics::supporting_block(world, at, gravity_dir, false, bands).is_some()
    };
    if !supported(body) {
        return false;
    }
    // ⛔⛔ WHAT MATTERS IS WHERE THE PROBE'S TRAILING EDGE SITS, because
    // support is decided by `perpendicular_overlap` — ANY lateral overlap
    // counts. Measured: a body hanging 14px past a platform with 15px of
    // half-width is still fully supported, so a probe that still touches the
    // platform anywhere reports "supported" however far its far side reaches.
    //
    // ⭐ So the question is asked as "is the outermost `margin` of my own
    // footprint over air" — the leading foot. A first attempt leaned the whole
    // body by `half_width * margin` and found no edge anywhere, because that
    // shift was too small to lift the probe's trailing edge clear.
    //
    // ⚠ AND A WHOLE-BODY SHIFT BY THE SAME `cut` IS EQUIVALENT, which a poison
    // proved: both put the trailing edge at `min + cut`, and the far side never
    // matters. The foot is written this way because it says what it means.
    let outward = frame.side() * facing.signum();
    let width = (body.max - body.min).dot(outward).abs();
    let cut = width * (1.0 - margin.clamp(0.0, 1.0));
    let toward = outward * cut;
    let foot = Aabb {
        min: body.min + toward.max(Vec2::ZERO),
        max: body.max + toward.min(Vec2::ZERO),
    };
    !supported(foot)
}

/// HOW FAR ALONG THE FLOOR A BODY MAY STEP AND KEEP ITS MIDDLE OVER IT: the
/// side step `delta` (along `side`), cut short where the floor under the
/// body's middle ends. A grounded attack that stops at a ledge
/// (`InputState::holds_floor_edge`) is held here.
///
/// Its middle, not its box: support is any overlap
/// (`surface_supports_body_at_rest`), so the box would hang almost wholly
/// off. A platform fighter stops with the bottom of its body's middle on the
/// lip.
///
/// A body whose middle is already over no floor (on a slope this cannot see,
/// or teetering past the lip) is not held: the cut only ever refuses to carry
/// a supported middle off.
pub fn floor_held_step(world: &World, body: Aabb, down: Vec2, axis: Vec2, delta: f32, bands: crate::collision_semantics::ContactBands) -> f32 {
    if delta == 0.0 {
        return 0.0;
    }
    let centre = body.center();
    // A sliver one pixel across the body's middle, as tall as the body.
    let across = axis.abs();
    let half = (body.max - body.min).abs() * 0.5 * (Vec2::ONE - across) + across * 0.5;
    let sliver = |shift: f32| {
        let at = centre + axis * shift;
        Aabb { min: at - half, max: at + half }
    };
    let supported = |shift: f32| {
        let probe = sliver(shift);
        crate::collision_semantics::supporting_block(world, probe, down, false, bands).is_some()
            || crate::walkable_lines::standing_on_line(world, probe, down, bands).is_some()
    };
    if !supported(0.0) || supported(delta) {
        return delta;
    }
    // The last supported shift, to a tenth of a pixel.
    let (mut good, mut bad) = (0.0_f32, delta);
    while (bad - good).abs() > 0.1 {
        let mid = (good + bad) * 0.5;
        if supported(mid) { good = mid } else { bad = mid }
    }
    good
}

/// Tile-set-only hazard touch test. Cluster-aware callers
/// pass `BodyKinematics::aabb()` directly without building an
/// `ae::Player`.
///
/// ⚠ ENDPOINT ONLY. A body fast enough to cross a thin hazard between two
/// samples is not detected here. Callers that have the tick's canonical
/// `SweepSample` must use [`hazard_contact_on_path`]; this remains the honest
/// answer for a body that has no sample.
pub fn touching_hazard_aabb(world: &World, aabb: crate::Aabb) -> bool {
    world
        .blocks
        .near(aabb)
        .into_iter()
        .any(|b| matches!(b.kind, BlockKind::Hazard) && aabb.strict_intersects(b.aabb))
}

/// Did the body CONTACT a hazard anywhere along the segment it actually
/// travelled this tick?
///
/// `center`/`half` describe the body at the segment's END and `delta` is the
/// segment (`SweepSample::delta()`), so the path tested is `curr - delta ->
/// curr` — the simulation phase's own record. It is deliberately NOT
/// reconstructed from `vel * dt`: velocity at phase entry does not describe a
/// step a collision resolve shortened, and a second motion model that disagrees
/// with the kernel's is how a hazard fires on a frame the body never entered.
///
/// ⚠ THIS FUNCTION ALONE IS NOT AT PARITY WITH THE DISCRETE TEST, and must not
/// be used as if it were. It queries the hazard's INTERIOR, so a body overlapping
/// a hazard by less than [`HAZARD_SURFACE_EPSILON`] is not a hit here. Parity is
/// a property of the PAIR — `kernel::touching_hazard` runs the endpoint arm,
/// which is exactly `strict_intersects` against the real AABB, and only then
/// this one — so every hit the discrete test would find is still a hit, and what
/// this adds is genuine tunnels rather than surface contact.
pub fn hazard_contact_on_path(world: &World, center: Vec2, half: Vec2, delta: Vec2) -> bool {
    world.body_sweep_candidates(crate::Aabb::new(center - delta, half), delta).into_iter().any(|b| {
        matches!(b.kind, BlockKind::Hazard)
            && interior_of(b.aabb)
                .is_some_and(|inside| crate::cast::aabb_path_contacts(center, half, delta, inside))
    })
}

/// How far a swept query is pulled inside a hazard's faces before it counts.
///
/// ⛔⛔ WITHOUT THIS, WALKING UP TO A GAP KILLS YOU. `aabb_path_contacts` is a
/// CONTACT test — `sweep_hit` reports boxes that touch — while the discrete
/// `strict_intersects` it claims parity with reports only boxes that OVERLAP.
/// The two agree everywhere except on a shared face, and an authored hazard gap
/// shares its top face with the floor either side of it by construction.
///
/// Measured 2026-09-02 in `blink_run`: a body walking the start floor at
/// `feet y = 128.0` against a hazard whose top face is also `y = 128.0` reported
/// a swept hit the instant its leading edge passed `x = 288.0` — endpoint AABB
/// `max = (288.87, 128.0)` versus hazard `min = (288.0, 128.0)`. It never
/// penetrated anything; it walked along a surface. `reject_grazing_contact`
/// inside `sweep_hit` does not cover a coplanar slide.
///
/// ⛔ THREE DIFFERENT QUESTIONS OWN THREE DIFFERENT CASES. Do not add a fourth
/// epsilon; work out which of these a new case belongs to.
///
/// - the DISCRETE arm (`touching_hazard_aabb`) owns the ENDPOINT, and carries no
///   epsilon at all — it is `strict_intersects` against the hazard's real AABB.
///   A body that ends the tick even `1e-4` inside a hazard is caught there, so
///   this inset cannot let a real penetration through the back door;
/// - `reject_grazing_contact` (inside `sweep_hit`) owns motion PARALLEL to the
///   face it contacts — a slide that never approaches the surface;
/// - this epsilon owns contact at ZERO penetration, where the approach IS
///   head-on on the other axis, so grazing rejection correctly does not apply.
///
/// ⇒ what the inset can miss is exactly one thing: a body that dips no more than
/// `1e-3` into a hazard MID-tick and is back out by the tick's end. At a
/// thousandth of a pixel that is not a traversal, and the endpoint arm still
/// answers for where the body actually finished.
const HAZARD_SURFACE_EPSILON: f32 = 1.0e-3;

/// A hazard's INTERIOR — the volume a body has to be inside to have gone
/// through it, rather than along it. `None` for a hazard thinner than the
/// epsilon, which has no interior to tunnel.
fn interior_of(hazard: Aabb) -> Option<Aabb> {
    let inset = Vec2::splat(HAZARD_SURFACE_EPSILON);
    let inside = Aabb {
        min: hazard.min + inset,
        max: hazard.max - inset,
    };
    (inside.min.x < inside.max.x && inside.min.y < inside.max.y).then_some(inside)
}

/// Use the occupied torso and its accepted motion for a profile with feet.
pub(super) fn profiled_hazard_contact(
    world: &World, body: &crate::BodyKinematics, sample: Option<&crate::SweepSample>,
) -> bool {
    use crate::frame::material_cast::InitialOverlap;
    let Ok(domain) = body.canonical_material() else { return false; };
    let Ok(map) = body.material_map() else { return false; };
    let polygon = domain.polygon().expect("the material is a polygon");
    let world_poly: Vec<_> = polygon.iter().filter_map(|p| map.point(*p).ok()).collect();
    if world_poly.len() != polygon.len() {
        return false;
    }
    let torso = crate::CombatVolume::convex(world_poly);
    if world.blocks.near(torso.bounds()).into_iter().any(|b|
        b.kind == BlockKind::Hazard && torso.intersects_aabb(b.aabb)) {
        return true;
    }
    let Some(sample) = sample else { return false; };
    let Ok(cast) = sample.material_cast(&domain) else { return false; };
    let Ok(cells) = cast.with_initial_overlap(InitialOverlap::Report).cells(None) else { return false; };
    let touched = cells.bounded_parts().any(|(part, bounds)| bounds.is_some_and(|bounds|
        world.blocks.swept_near(bounds).any(|block| {
            if block.kind != BlockKind::Hazard { return false; }
            let Some(a) = interior_of(block.aabb) else { return false; };
            let polygon = [a.min, Vec2::new(a.max.x, a.min.y), a.max, Vec2::new(a.min.x, a.max.y)];
            cells.against(part, &polygon, block.velocity).is_ok_and(|hit| hit.is_some())
        })));
    touched
}

/// Rebound impulse lookup for a body AABB.
pub fn touching_rebound_aabb(world: &World, aabb: crate::Aabb) -> Option<Vec2> {
    world.blocks.near(aabb).into_iter().find_map(|b| match b.kind {
        BlockKind::Rebound { impulse } if aabb.strict_intersects(b.aabb) => Some(impulse),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::aabb_from_min_size;

    #[test]
    fn a_guided_rim_aligns_a_fitting_body_when_the_path_is_clear() {
        use crate::frame::{MapConvention, PortalAperture, PortalFrame, thread::{MotionAdmission, PieceBudget, PortalLink, RimResponse}};
        let opening = |at| PortalAperture { frame: PortalFrame::fixed(at, -Vec2::Y), half_length: 12.0 };
        let room = |blocks| World::new("rim", Vec2::splat(400.0), Vec2::ZERO, blocks);
        let move_at = |at: Vec2, policy, width: f32, world: World| {
            let links = [PortalLink { rim: policy, ..PortalLink::new(
                opening(at), opening(at + Vec2::new(200.0, 0.0)), 0, MapConvention::Rotation
            ) }];
            let mut admission = Some(MotionAdmission { span: Default::default(), links: &links,
                first: None, budget: PieceBudget::COMPOSED });
            let mut body = crate::BodyKinematics {
                pos: at + Vec2::new(10.0, -10.0), canonical_size: Vec2::new(width, 8.0),
                vel: Vec2::new(0.0, 200.0), ..Default::default()
            };
            let mut refusal = None;
            sweep_player_axis_clusters(&world, &mut body, &mut Default::default(),
                &mut Default::default(), &Default::default(), &Default::default(), Axis::Y,
                20.0, at.y - 6.0, false, Vec2::Y, &mut Vec::new(), &mut admission, &mut refusal, None);
            assert!(refusal.is_none(), "{refusal:?}");
            body
        };
        let move_body = |policy, width, world| move_at(Vec2::ZERO, policy, width, world);
        let body = move_body(RimResponse::GuideInward, 8.0, room(vec![]));
        assert!(body.pos.x <= 8.0 && body.pos.x > 7.9 && body.vel.y > 0.0, "{body:?}");

        let wall = crate::Block::solid("wall", Vec2::new(0.0, -10.0), Vec2::new(5.0, 8.0));
        for body in [
            move_body(RimResponse::Solid, 8.0, room(vec![])),
            move_body(RimResponse::GuideInward, 28.0, room(vec![])),
            move_body(RimResponse::GuideInward, 8.0, room(vec![wall])),
        ] {
            assert_eq!(body.pos.x, 10.0);
            assert_eq!(body.vel.y, 0.0);
        }

        // Far from the origin of the room a position has a coarse step. The
        // body must be inside the opening after the rounding too.
        for step in 0..200 {
            let at = Vec2::new(620.0 + step as f32 * 0.137, 712.87);
            let width = 5.0 + step as f32 * 0.0731;
            let body = move_at(at, RimResponse::GuideInward, width, room(vec![]));
            let reach = f64::from(body.pos.x) - f64::from(at.x) + f64::from(width) * 0.5;
            assert!(reach <= 12.0 && body.vel.y > 0.0, "{at:?}, width {width}: {reach}");
        }
    }

    #[test]
    fn a_still_terrain_read_tracks_new_movers() {
        let wall = crate::Block::solid("wall", Vec2::new(100.0, 0.0), Vec2::splat(10.0));
        let mut world = World::new("wall", Vec2::splat(300.0), Vec2::ZERO, vec![wall.clone()]);
        let body = Aabb::new(Vec2::splat(5.0), Vec2::splat(4.0));
        let mut observed = world.clone();
        observed.blocks.record_reads();
        assert!(!geometry_moves_near(&observed, body, None, None));
        let proof = observed.blocks.identity();

        let mut moving = wall;
        moving.velocity = Vec2::new(110.0, 0.0);
        world.blocks.add(moving);
        assert!(!proof.matches(&world.blocks));
        assert!(geometry_moves_near(&world, body, None, None));

        world.blocks.hide(1);
        assert!(!geometry_moves_near(&world, body, None, None));
        world.blocks[0].velocity = Vec2::new(110.0, 0.0);
        assert!(geometry_moves_near(&world, body, None, None));
    }

    #[test]
    fn indexed_hazard_and_rebound_contacts_match_a_visible_ordered_scan() {
        let blocks = (0..100).map(|i| {
            let min = Vec2::new((i % 10) as f32 * 64.0 - 320.0, (i / 10) as f32 * 64.0 - 320.0);
            match i % 3 {
                0 => crate::Block::hazard("hazard", min, Vec2::splat(24.0)),
                1 => crate::Block::rebound("rebound", min, Vec2::splat(24.0), Vec2::new(i as f32, -100.0)),
                _ => crate::Block::solid("solid", min, Vec2::splat(24.0)),
            }
        }).collect();
        let mut world = World::new("indexed contacts", Vec2::splat(4096.0), Vec2::ZERO, blocks);
        world.blocks.near(crate::layered::UNBOUNDED);
        world.blocks.hide(0);
        world.blocks.hide(8);
        world.blocks.add(crate::Block::hazard("thin hazard", Vec2::ZERO, Vec2::new(0.01, 32.0)));
        for impulse in [Vec2::X, Vec2::Y] {
            world.blocks.add(crate::Block::rebound("overlapping rebound", Vec2::ZERO, Vec2::splat(32.0), impulse));
        }
        for i in 0..200 {
            let center = Vec2::new((i % 20) as f32 * 32.0 - 320.0, (i / 20) as f32 * 64.0 - 320.0);
            let half = Vec2::splat(if i % 2 == 0 { 1.0 } else { 16.0 });
            let body = crate::Aabb::new(center, half);
            let hazard = world.blocks.iter().any(|b| matches!(b.kind, BlockKind::Hazard) && body.strict_intersects(b.aabb));
            let rebound = world.blocks.iter().find_map(|b| match b.kind {
                BlockKind::Rebound { impulse } if body.strict_intersects(b.aabb) => Some(impulse),
                _ => None,
            });
            assert_eq!(touching_hazard_aabb(&world, body), hazard);
            assert_eq!(touching_rebound_aabb(&world, body), rebound);
            for delta in [Vec2::ZERO, Vec2::X * 1024.0, Vec2::Y * -1024.0, Vec2::splat(1024.0)] {
                let swept = world.blocks.iter().any(|b| matches!(b.kind, BlockKind::Hazard)
                    && interior_of(b.aabb).is_some_and(|inside| crate::cast::aabb_path_contacts(center, half, delta, inside)));
                assert_eq!(hazard_contact_on_path(&world, center, half, delta), swept, "center={center:?}, delta={delta:?}");
            }
        }
    }

    #[test]
    fn contact_positions_keep_canonical_material_outside_each_face() {
        let block = Aabb::new(Vec2::splat(300.0), Vec2::splat(40.0));
        for normal in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            for down in [Vec2::X, Vec2::Y, Vec2::new(0.6, 0.8)] {
                for scale in [0.5, 1.0, 2.0] {
                    for parity in [-1.0, 1.0] {
                        let mut body = crate::BodyKinematics {
                            canonical_size: Vec2::new(30.0, 48.0_f32.next_up()),
                            material: crate::frame::BodyMaterial::new(scale,
                                bevy_math::Mat2::from_cols(Vec2::X, Vec2::Y * parity)).unwrap(),
                            ..Default::default()
                        };
                        let half = body.projected_half_extent(normal.as_dvec2()).unwrap();
                        body.pos = block.center() + normal * (40.0 + half as f32);
                        let world = World::new("rounding", Vec2::splat(1000.0), Vec2::ZERO,
                            vec![crate::Block::solid("face", block.min, block.max - block.min)]);
                        let axis = if normal.x != 0.0 { Axis::X } else { Axis::Y };
                        let mut refusal = None;
                        let feet = body.aabb().feet_coord(down);
                        sweep_player_axis_clusters(&world, &mut body, &mut Default::default(),
                            &mut Default::default(), &Default::default(), &Default::default(), axis,
                            0.0, feet, false, down, &mut Vec::new(), &mut None, &mut refusal, None);
                        assert!(refusal.is_none(), "{refusal:?}");
                        let result = body.pos;
                        let face = normal.as_dvec2().dot(block.center().as_dvec2()) + 40.0;
                        let edge = normal.as_dvec2().dot(result.as_dvec2()) - half;
                        assert!(edge >= face, "normal={normal}, down={down}, scale={scale}: {edge} < {face}");
                        let axis = if normal.x != 0.0 { Axis::X } else { Axis::Y };
                        let coordinate = axis_component(result, axis);
                        let inward = if axis_component(normal, axis) > 0.0 { coordinate.next_down() } else { coordinate.next_up() };
                        let inward_edge = f64::from(axis_component(normal, axis)) * f64::from(inward) - half;
                        assert!(inward_edge < face, "the adjacent inward position must penetrate");
                    }
                }
            }
        }
    }

    fn body(center: Vec2, half: Vec2) -> Aabb {
        Aabb::new(center, half)
    }

    #[test]
    fn support_faces_are_gravity_relative_for_full_solids() {
        let floor = aabb_from_min_size(Vec2::new(0.0, 100.0), Vec2::new(100.0, 20.0));
        let b = body(Vec2::new(40.0, 80.0), Vec2::new(10.0, 20.0));
        assert!(surface_supports_body_at_rest(
            BlockKind::Solid,
            b,
            floor,
            Vec2::new(0.0, 1.0),
            false, crate::collision_semantics::ContactBands::CANONICAL,
        ));

        let wall = aabb_from_min_size(Vec2::new(100.0, 0.0), Vec2::new(20.0, 100.0));
        let sideways = body(Vec2::new(80.0, 40.0), Vec2::new(20.0, 10.0));
        assert!(surface_supports_body_at_rest(
            BlockKind::BlinkWall {
                tier: crate::world::BlinkWallTier::Soft
            },
            sideways,
            wall,
            Vec2::new(1.0, 0.0),
            false, crate::collision_semantics::ContactBands::CANONICAL,
        ));
    }

    #[test]
    fn one_way_support_faces_are_gravity_relative() {
        let platform = aabb_from_min_size(Vec2::new(100.0, 0.0), Vec2::new(20.0, 100.0));
        let b = body(Vec2::new(80.0, 40.0), Vec2::new(20.0, 10.0));
        assert!(surface_supports_body_at_rest(
            BlockKind::OneWay,
            b,
            platform,
            Vec2::new(1.0, 0.0),
            false, crate::collision_semantics::ContactBands::CANONICAL,
        ));
        assert!(!surface_supports_body_at_rest(
            BlockKind::OneWay,
            b,
            platform,
            Vec2::new(1.0, 0.0),
            true, crate::collision_semantics::ContactBands::CANONICAL,
        ));
    }
}
