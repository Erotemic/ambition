//! Where a named place of a room is.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::RoomSpec;

/// The place `name` in `room`: the room itself when it is the room's name,
/// else the first authored thing of the room with that name, in a fixed order
/// of kinds (signs, placements, props, doors).
pub fn place_named(room: &RoomSpec, name: &str, here: ae::Vec2) -> Option<ae::Vec2> {
    // A follow's place is a body, not a place of the room: any point of the
    // room is on the way (`body/follow.rs`).
    if super::follow::followed(name).is_some() {
        return Some(here);
    }
    if let Some(anchor) = name.strip_prefix('@') {
        return room.debug_labels.iter().find(|label| label.name == anchor).map(|label| label.payload.position);
    }
    // `room:place` is a place of that room only.
    let name = match name.split_once(':') {
        Some((in_room, place)) if in_room == room.id => place,
        Some(_) => return None,
        None => name,
    };
    if room.id == name {
        return Some(here);
    }
    let center = |aabb: &ae::Aabb| (aabb.min + aabb.max) * 0.5;
    room.debug_labels
        .iter()
        .find(|label| label.name == name)
        .map(|label| label.payload.position)
        .or_else(|| {
            room.placements
                .iter()
                .find(|record| record.id.as_str() == name || record.name == name)
                .map(|record| center(&record.aabb))
        })
        .or_else(|| room.props.iter().find(|prop| prop.name == name).map(|prop| prop.pos))
        .or_else(|| room.loading_zones.iter().find(|zone| zone.id == name).map(|zone| center(&zone.aabb)))
}
