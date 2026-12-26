//! Which doors of a wide room a player goes to, and which they only pass.
//! What a room behind a door needs is prepared for the first kind only.

use bevy::prelude::{Entity, Query, With};

use crate::actor::BodyKinematics;
use crate::engine_core::{SweepSample, Vec2};
use crate::world::rooms::LiveRoomDefinition;

/// A room longer than this has doors that a player only passes (px).
const WIDE_ROOM: f32 = 7680.0;
/// In a wide room, a door this near a player can be the one they take (px):
/// four seconds of a walk.
const DOOR_APPROACH: f32 = 1280.0;
/// A player faster than this goes past the doors of a wide room (px/s). A walk
/// and a run are slower; a train, a mount at speed and a flight are faster.
const PASSING_SPEED: f32 = 450.0;

/// Whether the room is so long that a player only passes most of its doors.
pub(crate) fn is_wide(room: &LiveRoomDefinition) -> bool {
    room.spec().world.size.max_element() > WIDE_ROOM
}

/// How long before an open boundary the room past it is prepared (s).
const BOUNDARY_LEAD_S: f32 = 3.0;
/// Half the width of what goes at a boundary: Scout's ship, near enough (px).
const GOER_HALF: f32 = 64.0;

/// A body that a player drives, as the doors of its room see it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Goer {
    pub(crate) at: Vec2,
    /// [`velocity_through_the_room`].
    pub(crate) velocity: Vec2,
    /// It flies, or what it rides does.
    pub(crate) flies: bool,
}

/// The bodies that players drive.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Goers<'w, 's> {
    drivers: Query<'w, 's, (Entity, &'static BodyKinematics, Option<&'static SweepSample>), With<crate::characters::control::DrivingParticipant>>,
    flights: Query<'w, 's, &'static crate::actor::BodyFlightState>,
    rides: ambition_mount::ActiveRides<'w, 's>,
}

impl Goers<'_, '_> {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Entity, Goer)> + '_ {
        self.drivers.iter().map(|(body, kinematics, step)| {
            let flies = [Some(body), self.rides.mount_of(body)].into_iter().flatten()
                .any(|flier| self.flights.get(flier).is_ok_and(|flight| flight.fly_enabled));
            (body, Goer { at: kinematics.pos, velocity: velocity_through_the_room(kinematics, step), flies })
        })
    }
}

/// How a body goes past the things of its room (px/s): its own velocity, or
/// what its last step moved it, whichever is longer. A passenger who stands in a
/// train has no velocity of their own; the train's carry is in the step.
pub(crate) fn velocity_through_the_room(body: &BodyKinematics, step: Option<&SweepSample>) -> Vec2 {
    let moved = step.map_or(Vec2::ZERO, |step| step.curr - step.prev) * crate::runtime::SIM_TICK_HZ as f32;
    if moved.length_squared() > body.vel.length_squared() { moved } else { body.vel }
}

/// Whether a player goes at an open boundary of `source` to `target`: the sky
/// over the ground, space over a sky, or the ground under one. It is asked for
/// where the body goes, and not for how near it is, because a ship passes the
/// reach of a door in a second. A way up is only for a body that flies, which
/// is the rule of the crossing; without it each jump would prepare a sky.
pub(crate) fn goes_at_a_boundary(source: &LiveRoomDefinition, target: &str, players: &[Goer]) -> bool {
    use crate::world::rooms::LoadingZonePresentation::Boundary;
    source.exits().iter().filter(|exit| exit.to_room == target).any(|exit| {
        source.spec().loading_zones.iter()
            .filter(|zone| zone.id == exit.zone && zone.presentation == Boundary)
            .any(|zone| players.iter().any(|goer| {
                let way = goer.velocity * BOUNDARY_LEAD_S;
                (goer.flies || zone.aabb.min.y > 0.0)
                    && crate::engine_core::cast::aabb_path_contacts(goer.at + way, Vec2::splat(GOER_HALF), way, zone.aabb)
            }))
    })
}

/// Whether a player may be on the way to the door from `source` to `target`:
/// always in a room of ordinary length, where each door is near. In a wide room
/// a player must be near the door and not go past it at speed, or go at an open
/// boundary. The room behind
/// a door that a player only passes costs 10 ms and more, and all of its art.
/// A door taken at speed uses the ordinary covered transition.
///
/// `players` are the bodies that a player drives in `source`.
pub(crate) fn door_is_approached(source: &LiveRoomDefinition, target: &str, players: &[Goer]) -> bool {
    if players.is_empty() || !is_wide(source) || goes_at_a_boundary(source, target, players) {
        return true;
    }
    source.exits().iter().filter(|exit| exit.to_room == target).any(|exit| {
        source.spec().loading_zones.iter().filter(|zone| zone.id == exit.zone).any(|zone| {
            players.iter().any(|goer| {
                goer.velocity.length() <= PASSING_SPEED && zone.aabb.closest_point(goer.at).distance(goer.at) <= DOOR_APPROACH
            })
        })
    })
}
