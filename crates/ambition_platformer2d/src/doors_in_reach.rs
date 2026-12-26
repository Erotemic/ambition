//! Which doors of a wide room a player goes to, and which they only pass.
//! What a room behind a door needs is prepared for the first kind only.

/// A room longer than this has doors that a player only passes (px).
const WIDE_ROOM: f32 = 7680.0;
/// In a wide room, a door this near a player can be the one they take (px):
/// four seconds of a walk.
const DOOR_APPROACH: f32 = 1280.0;
/// A player faster than this goes past the doors of a wide room (px/s). A walk
/// and a run are slower; a train, a mount at speed and a flight are faster.
const PASSING_SPEED: f32 = 450.0;

/// Whether the room is so long that a player only passes most of its doors.
pub(crate) fn is_wide(room: &crate::world::rooms::LiveRoomDefinition) -> bool {
    room.spec().world.size.max_element() > WIDE_ROOM
}

/// How fast a body goes past the things of its room (px/s): its own speed, or
/// what its last step moved it, whichever is more. A passenger who stands in a
/// train has no velocity of their own; the train's carry is in the step.
pub(crate) fn speed_through_the_room(body: &crate::actor::BodyKinematics, step: Option<&crate::engine_core::SweepSample>) -> f32 {
    let moved = step.map_or(0.0, |step| (step.curr - step.prev).length());
    body.vel.length().max(moved * crate::runtime::SIM_TICK_HZ as f32)
}

/// Whether a player may be on the way to the door from `source` to `target`:
/// always in a room of ordinary length, where each door is near. In a wide room
/// a player must be near the door and not go past it at speed. The room behind
/// a door that a player only passes costs 10 ms and more, and all of its art.
/// A door taken at speed uses the ordinary covered transition.
///
/// `players` are the position and the speed ([`speed_through_the_room`]) of
/// each body that a player drives in `source`.
pub(crate) fn door_is_approached(
    source: &crate::world::rooms::LiveRoomDefinition,
    target: &str,
    players: &[(crate::engine_core::Vec2, f32)],
) -> bool {
    if players.is_empty() || !is_wide(source) {
        return true;
    }
    source.exits().iter().filter(|exit| exit.to_room == target).any(|exit| {
        source.spec().loading_zones.iter().filter(|zone| zone.id == exit.zone).any(|zone| {
            players.iter().any(|(at, speed)| {
                *speed <= PASSING_SPEED && zone.aabb.closest_point(*at).distance(*at) <= DOOR_APPROACH
            })
        })
    })
}
