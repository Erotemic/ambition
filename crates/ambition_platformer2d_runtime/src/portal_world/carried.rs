//! Crushing C5 (crushing-and-obstruction-response.md): a moving host is the
//! driver of what it pushes through its portal.
//!
//! A body straddling a portal has a part behind the portal's plane, and that
//! part is at the partner. When the portal's host moves by `delta`, the body
//! moves by `-delta` relative to the mouth, so the part through the pair
//! moves by the pair's map of `-delta` at the exit, against the solids there.
//! This publishes each such part before platforms advance, so a host's
//! proposal (C3) is admitted against them, and the host, its aperture and the
//! part through it commit together: the aperture follows the host's accepted
//! move (`refresh_hosted_portal_frames` reads the host's recorded delta).
//!
//! Pairwise, like C3: only the host of the portal the body straddles drives
//! it, and the exit's own host moving is not read here.

use bevy::prelude::*;

use ambition_platformer2d_core::{self as ae, Aabb, AabbExt, BodyKinematics, Vec2};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms, RoomInstanceRoot};
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_platformer2d_world::platforms::obstruction::{full_solids, one_way_supports, CarriedObstruction, CarriedObstructions};
use ambition_portal2d::{find_portal, PlacedPortal, PortalHost, PortalTransit, PortalTuning};

/// The part a numerically exact clip leaves on the plane is not in contact
/// with the exit's own wall: the mapped part is inset by this much.
const CLIP_INSET: f32 = 0.05;

/// Publish, for each body in a portal on a moving face, the part of it the
/// face would push through the pair.
///
/// Only a face host that may stall reads these (the platform advance admits
/// an unstoppable host's move unread), so the demand is selected first: each
/// room's stallable hosts. Each room's portals, and each host's exit solids,
/// are gathered once and shared by its bodies; only the body's part is its own.
#[allow(clippy::too_many_arguments)]
pub(super) fn publish_carried_obstructions(
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    live: LiveRooms,
    tuning: Option<Res<PortalTuning>>,
    policy: Option<Res<ae::crush::CrushPolicy>>,
    rooms: Query<(&LiveRoomInstance, &MovingPlatformSet), With<RoomInstanceRoot>>,
    bodies: Query<(Entity, &BodyKinematics, &PortalTransit), Without<ae::BodyInStorage>>,
    portals: Query<(Entity, &PlacedPortal)>,
    mut carried: ResMut<CarriedObstructions>,
) {
    if !carried.0.is_empty() {
        carried.0.clear();
    }
    let default_policy = ae::crush::CrushPolicy::default();
    let policy = policy.as_deref().unwrap_or(&default_policy);
    // The demand: hosts that may stall, by room.
    let stallable: Vec<(LiveRoomInstance, ae::GeoId)> = rooms.iter()
        .flat_map(|(room, platforms)| platforms.0.iter()
            .filter(|platform| platform.stall_allowance(policy).is_some())
            .map(move |platform| (*room, platform.as_collision_block().id)))
        .collect();
    if stallable.is_empty() {
        return;
    }
    let convention = tuning.as_deref().map(|t| t.convention.map_convention()).unwrap_or_default();
    let mut bodies: Vec<_> = bodies.iter().collect();
    // Identity order, so the published list is the same on every peer.
    bodies.sort_by_key(|(entity, ..)| *entity);
    // Shared within the phase: each room's portals, each host's exit solids.
    let mut room_portals: Vec<(Option<LiveRoomInstance>, Vec<&PlacedPortal>)> = Vec::new();
    let mut host_solids: Vec<(Option<LiveRoomInstance>, ae::GeoId, Vec<ae::Aabb>, Vec<ae::Aabb>)> = Vec::new();
    for (entity, body, transit) in bodies {
        let room = live.of(entity);
        let slot = match room_portals.iter().position(|(held, _)| *held == room) {
            Some(slot) => slot,
            None => {
                let in_room = portals.iter().filter(|(portal, _)| live.of(*portal) == room).map(|(_, portal)| portal).collect();
                room_portals.push((room, in_room));
                room_portals.len() - 1
            }
        };
        let in_room = &room_portals[slot].1;
        let Some(mouth) = find_portal(in_room.iter().copied(), transit.straddling) else { continue };
        let PortalHost::Face { face, .. } = &mouth.host else { continue };
        // An unstamped body (one live room) reads its host in any room.
        if !stallable.iter().any(|(held, geo)| room.is_none_or(|room| *held == room) && *geo == face.geo) {
            continue;
        }
        let Some(exit) = find_portal(in_room.iter().copied(), transit.straddling.partner()) else { continue };
        let Ok(map) = ae::frame::Sim2::through(&mouth.aperture(), &exit.aperture(), convention) else { continue };
        // The body's material, not its box: a turned body's box has empty
        // corners that would stall the host on nothing (portal R4).
        let Some(material) = material_corners(*body) else { continue };
        let Some(behind) = clip_behind(&material, mouth.pos, mouth.normal) else { continue };
        let (Ok(x), Ok(y)) = (map.vector(Vec2::X), map.vector(Vec2::Y)) else { continue };
        let Some(part): Option<Vec<Vec2>> = behind.iter().map(|p| map.point(*p).ok()).collect() else { continue };
        let Some(bounds) = ae::geometry::point_bounds(part.iter().copied()).ok().flatten() else { continue };
        let inset = Aabb::new(bounds.center(), (bounds.half_size() - Vec2::splat(CLIP_INSET)).max(Vec2::ZERO));
        // An exact box under the map keeps the inset box it always used; any
        // other part is inset only off the plane it was clipped at.
        let (mapped, part) = if fills(&part, bounds) {
            (inset, vec![inset.min, Vec2::new(inset.max.x, inset.min.y), inset.max, Vec2::new(inset.min.x, inset.max.y)])
        } else {
            let Some(behind) = clip_behind(&material, mouth.pos - mouth.normal * CLIP_INSET, mouth.normal) else { continue };
            let Some(part): Option<Vec<Vec2>> = behind.iter().map(|p| map.point(*p).ok()).collect() else { continue };
            let Some(bounds) = ae::geometry::point_bounds(part.iter().copied()).ok().flatten() else { continue };
            (bounds, part)
        };
        let solids = match host_solids.iter().position(|(held, geo, ..)| *held == room && *geo == face.geo) {
            Some(slot) => slot,
            None => {
                let Some(solids) = collision.room(room.map(InRoomInstance).as_ref()).and_then(|room| room.solids()) else { continue };
                host_solids.push((room, face.geo.clone(), full_solids(&solids, Some(&face.geo)), one_way_supports(&solids, Some(&face.geo))));
                host_solids.len() - 1
            }
        };
        let (_, _, solids, one_ways) = &host_solids[solids];
        // Which of these stop the part depends on the push, known only when
        // the host proposes its move.
        carried.0.push(CarriedObstruction {
            platform: face.geo.clone(), body: entity, map: [x, y], mapped, part,
            solids: solids.clone(), one_ways: one_ways.clone(),
            gravity_dir: Vec2::Y,
        });
    }
}

/// The corners of `body`'s physical material: its canonical box through its
/// material map, in order.
fn material_corners(body: BodyKinematics) -> Option<[Vec2; 4]> {
    let map = body.material_map().ok()?;
    let half = body.canonical_size * 0.5;
    let corner = |x: f32, y: f32| map.point(Vec2::new(x, y)).ok().filter(|p| p.is_finite());
    Some([corner(-half.x, -half.y)?, corner(half.x, -half.y)?, corner(half.x, half.y)?, corner(-half.x, half.y)?])
}

/// Whether the polygon `part` is its own `bounds`: an exact box.
fn fills(part: &[Vec2], bounds: Aabb) -> bool {
    let area = part.iter().zip(part.iter().cycle().skip(1)).map(|(a, b)| a.perp_dot(*b)).sum::<f32>().abs() * 0.5;
    let full = (bounds.max - bounds.min).x * (bounds.max - bounds.min).y;
    (area - full).abs() <= 1.0e-4 * full.max(1.0)
}

/// The polygon of `corners` behind the plane through `origin` with `normal`
/// (the side the normal points away from), `None` when nothing of it is.
fn clip_behind(corners: &[Vec2], origin: Vec2, normal: Vec2) -> Option<Vec<Vec2>> {
    let mut out = Vec::with_capacity(6);
    ae::polygon::clip_half_plane(corners, |p| -(p - origin).dot(normal), &mut out);
    (out.len() >= 3).then_some(out)
}
