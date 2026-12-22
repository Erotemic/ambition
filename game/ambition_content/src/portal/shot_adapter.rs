//! Ambition world-seam adapter for the in-flight portal shot.
//!
//! Portal core's [`step_portal_shot`] is a pure helper over the reusable
//! [`SolidWorldQuery`](ambition_platformer2d_core::cast::SolidWorldQuery)
//! seam (+ world bounds): it decides whether a shot travels, places a portal, or
//! fizzles, without ever reading the concrete `RoomGeometry`. This adapter owns
//! the concrete world: it reads the `RoomGeometry` of each shot's own live
//! room (`LiveRoomOf`), calls the helper per shot, moves or retires the shot,
//! and plays the sounds. Which portals open is the portal owner's
//! ([`open_gun_portals`]). Moving the `RoomGeometry` read here keeps portal
//! core's projectile step content-free.

use bevy::prelude::*;

use ambition_platformer2d_core::RoomGeometry;
use ambition_platformer2d::platformer::lifecycle::SessionCommands;
use ambition_portal2d::{
    open_gun_portals, step_portal_shot, GunPlacement, GunPortalOutcome, PlacedPortal, PortalShot,
    PortalShotStep, PortalShotWorld,
};

/// Step portal shots against their live room geometry, and hand the
/// placements they decide to the portal owner ([`open_gun_portals`], which
/// keeps the gun's rules: one portal of a channel per room, the newest shot
/// winning, no overlap). A shot without a live room does not move. Fizzles,
/// refusals, closures and openings play their sounds here.
pub fn portal_projectile_step(
    time: Res<ambition_time::WorldTime>,
    world: ambition_platformer2d::platformer::lifecycle::LiveRoomOf<RoomGeometry>,
    mut commands: SessionCommands,
    mut projectiles: Query<(Entity, &mut PortalShot)>,
    portals: Query<(Entity, &PlacedPortal)>,
    mut sfx: ambition_sfx::SfxWriter,
    live: ambition_portal2d::PortalRooms,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    // The session that owns each portal a shot opens. A shot is an entity of
    // a session, so with no session there is no shot to step.
    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    // Every placement this tick, decided before any of them is applied.
    let mut placements: Vec<GunPlacement> = Vec::new();
    for (proj_entity, mut proj) in &mut projectiles {
        if !live.allows(proj_entity) {
            commands.entity(proj_entity).despawn();
            continue;
        }
        let Some(geometry) = world.of(proj_entity) else {
            continue;
        };
        let seam = PortalShotWorld {
            solids: &geometry.0,
            size: geometry.0.size,
        };
        match step_portal_shot(&proj, &seam, dt) {
            PortalShotStep::Travel {
                pos,
                traveled_delta,
            } => {
                proj.pos = pos;
                proj.traveled += traveled_delta;
            }
            PortalShotStep::Place {
                channel,
                pos,
                normal,
                hit,
            } => {
                placements.push(GunPlacement {
                    channel,
                    pos,
                    normal,
                    hit,
                    traveled: proj.traveled,
                    half_length: ambition_portal2d::PORTAL_OPENING_HALF,
                    room: world.room_of(proj_entity),
                });
                // The shot is spent whether or not its placement wins the channel.
                commands.entity(proj_entity).despawn();
            }
            PortalShotStep::Fizzle { pos } => {
                sfx.write(ambition_sfx::SfxMessage::Play {
                    id: ambition_sfx::ids::PORTAL_INVALID,
                    emitter: (pos).into(),
                });
                commands.entity(proj_entity).despawn();
            }
        }
    }

    for outcome in open_gun_portals(&mut commands, scope, placements, &portals, &live) {
        sound_portal_outcome(&mut sfx, outcome);
    }
}

/// Play what became of one end that a shot or a cut asked for.
pub(super) fn sound_portal_outcome(sfx: &mut ambition_sfx::SfxWriter, outcome: GunPortalOutcome) {
    let mut play = |id, at: Vec2| {
        sfx.write(ambition_sfx::SfxMessage::Play { id, emitter: at.into() });
    };
    match outcome {
        GunPortalOutcome::Refused { hit } => play(ambition_sfx::ids::PORTAL_INVALID, hit),
        GunPortalOutcome::Opened { hit, replaced } => {
            for _ in 0..replaced {
                play(ambition_sfx::ids::PORTAL_CLOSE, hit);
            }
            play(ambition_sfx::ids::PORTAL_ATTACH, hit);
        }
    }
}
