//! Requests to move a body to a room: to its spawn point, or to one of its
//! zones.

use bevy::prelude::*;

use ambition_platformer2d_core::{
    replay_messages::ReplayMessageReader, BodyKinematics, ConfirmedFrameBoundary,
};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveBodies, LiveBodyId};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;

use crate::lifecycle_commit::{LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent};

/// Request travel for the specified body. A host submits this with a host intent writer.
#[derive(Clone, Message)]
pub struct RoomTravelRequested {
    pub body: LiveBodyId,
    pub destination: String,
    /// The zone of the destination where the body arrives, as if it came in
    /// through that zone. `None` arrives at the room's spawn point.
    pub arrive_through: Option<String>,
}

/// Send a valid request to the room transition loader.
pub fn admit_room_travel(
    mut requests: ReplayMessageReader<RoomTravelRequested>,
    identities: LiveBodies,
    rooms: LiveRoomSpecs,
    bodies: Query<
        Option<&ambition_characters::control::DrivingParticipant>,
        (
            With<BodyKinematics>,
            Without<ambition_combat::death_rules::OutOfPlay>,
            Without<super::passage::ZonePassage>,
        ),
    >,
    boundary: Option<Res<ConfirmedFrameBoundary>>,
    mut pending: ResMut<PendingLifecycleCommit>,
) {
    for request in requests.read() {
        if pending.peek().is_some() || request.body.room.is_none() {
            continue;
        }
        let Some(entity) = identities.entity_of(&request.body) else {
            continue;
        };
        let Ok(driver) = bodies.get(entity) else {
            continue;
        };
        if rooms.spec_of(entity).is_none() {
            continue;
        }
        // Resolved by address: a room a source resolves is a destination too.
        let Ok(destination) = rooms.rooms().resolve(&request.destination) else {
            continue;
        };
        let mut intent = RoomTransitionIntent::to_room_spawn(
            request.body.clone(),
            driver.map(|driver| driver.0),
            destination.spec(),
        );
        if let Some(zone) = &request.arrive_through {
            // A zone the room does not have refuses the request.
            let Some(at) = destination.arrival_at(zone) else {
                continue;
            };
            intent.initiator.arrival = crate::lifecycle_commit::RoomArrival::At(at);
        }
        let _ = pending.record(
            boundary.as_ref().map_or(0, |boundary| boundary.current),
            LifecycleIntent::Transition(intent),
        );
    }
}
