//! Create and retire rescue platforms under authored room policy.
//!
//! This runtime adapter combines room policy, boss activity, body contacts,
//! and world geometry. A room with no bosses keeps its rescue policy active.
//! A room with bosses stops rescue when all of them are dead.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_platformer2d_world::platforms::MovingPlatformState;
use bevy::prelude::*;

/// A falling body is caught when its feet come within this of the room's
/// bottom: high enough that the bottom's exit (a strip along the edge) is
/// never reached first.
const RESCUE_LINE_PX: f32 = 64.0;
/// The rescue platform size.
const FERRY_SIZE: ae::Vec2 = ae::Vec2::new(120.0, 22.0);
/// How fast it rises, and where to: a little under the room's middle.
const FERRY_RISE_SPEED: f32 = 300.0;
const FERRY_RISE_TO: f32 = 0.56;
/// Horizontal speed after the platform has risen.
const FERRY_DRIFT: f32 = -85.0;
/// Prefix for rescue platform identities.
const FERRY_ID_PREFIX: &str = "fall_rescue";

/// Catch every falling driven body in a room that catches falls, and take away
/// the ferries whose rescue is over.
///
/// Before the platforms advance, so a ferry spawned under a body this tick
/// rises under it with the rest of the room's platforms.
#[allow(clippy::type_complexity)]
pub(crate) fn rescue_falling_bodies(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    mut rooms: Query<
        (Entity, &mut MovingPlatformSet, &ae::RoomGeometry),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    specs: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    mut bodies: Query<
        (
            Entity,
            &mut ae::BodyKinematics,
            &ae::BodyGroundState,
            Option<&mut ae::SweepSample>,
        ),
        With<ambition_characters::control::DrivingParticipant>,
    >,
    bosses: Query<
        (Entity, &ambition_characters::actor::BodyHealth),
        With<ambition_combat::components::BossPhase>,
    >,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let tick = tick.map_or(0, |tick| tick.0);
    for (root, mut platforms, geometry) in &mut rooms {
        if platforms.0.iter().any(|p| p.is_ferry() && p.is_spent()) {
            platforms.0.retain(|p| !(p.is_ferry() && p.is_spent()));
        }
        let Some(carrier) = specs
            .definition_of(root)
            .and_then(|definition| specs.rooms().spec(definition).metadata.fall_rescue.clone())
        else {
            continue;
        };
        let room = specs.live().of(root);
        // The fight is over once every boss in the room is dead.
        let mut in_room = bosses.iter().filter(|(boss, _)| specs.live().of(*boss) == room).peekable();
        if in_room.peek().is_some() && in_room.all(|(_, health)| !health.alive()) {
            continue;
        }
        let size = geometry.0.size;
        for (body, mut kin, ground, sweep) in &mut bodies {
            if specs.live().of(body) != room || ground.on_ground || kin.vel.y <= 0.0 {
                continue;
            }
            let feet = kin.pos.y + kin.size().y * 0.5;
            if feet < size.y - RESCUE_LINE_PX {
                continue;
            }
            let half = FERRY_SIZE * 0.5;
            // One carrier a fall: a body already over a ferry is being caught.
            let caught = platforms.0.iter().any(|p| {
                p.is_ferry()
                    && (p.pos.x - kin.pos.x).abs() < half.x + kin.size().x * 0.5
                    && p.pos.y - half.y >= feet - 8.0
            });
            if caught {
                continue;
            }
            let x = kin.pos.x.clamp(half.x, (size.x - half.x).max(half.x));
            let ferry = MovingPlatformState::ferry(
                format!("{FERRY_ID_PREFIX}:{tick}:{}", platforms.0.len()),
                "Rescue carrier",
                ae::Vec2::new(x, feet + half.y + 1.0),
                FERRY_SIZE,
                size.y * FERRY_RISE_TO,
                FERRY_RISE_SPEED,
                FERRY_DRIFT,
                -FERRY_SIZE.x,
            )
            .with_visual(carrier.clone())
            // Bodies land on the platform from above.
            .one_way();
            // Caught: the fall stops on the carrier's back.
            let (pos, vel) = (kin.pos, ae::Vec2::new(kin.vel.x * 0.5, 0.0));
            let desired = ae::BodyKinematics { pos, vel, ..*kin };
            if poses.constrain(body, &mut kin, sweep.map(|sweep| sweep.into_inner()), desired).is_err() { continue; }
            platforms.0.push(ferry);
        }
    }
}
