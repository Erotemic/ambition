//! Doors a script made (`create_mechanism`): each one an object of its own
//! live room.
//!
//! An authored lock wall is room DATA, shared by every live instance of its
//! room, so it cannot be one copy's door. A mechanism door is an occurrence
//! instead: its box and whether it is open live on its own entity, in the
//! live room it was made in. It uses the gate road an authored wall does: a
//! shut door is a solid in its own room's `gate_solids`, rebuilt each tick,
//! and open is the absence of that solid.

use bevy_ecs::prelude::*;

use ambition_platformer2d_core::snapshot::{put_bool, put_str, put_vec2, Reader, SnapshotState};
use ambition_platformer2d_shared_tangle::feature_overlay::RoomOverlays;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;

/// The block-name prefix a shut mechanism door contributes under.
pub const MECHANISM_DOOR_BLOCK_PREFIX: &str = "mechanism_door:";

/// A scripted door: a wall at `min`/`size` in its own live room while it is
/// shut. `id` is its construction identity, which a switch of the same
/// mechanism names to open or shut it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct MechanismDoor {
    pub id: String,
    pub min: ambition_platformer2d_core::Vec2,
    pub size: ambition_platformer2d_core::Vec2,
    pub open: bool,
}

impl MechanismDoor {
    /// Open a shut door, shut an open one.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// The wall a shut door stands as.
    pub fn aabb(&self) -> ambition_platformer2d_core::Aabb {
        let half = self.size * 0.5;
        ambition_platformer2d_core::Aabb::new(self.min + half, half)
    }
}

/// How a request shuts a door (W4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorClose {
    /// The wall stands at once, over whatever is in its space.
    Immediate,
    /// The wall stands only where no body occupies its space; otherwise the
    /// door stays open and the request is refused.
    IfClear,
}

/// What a request to open or shut a door did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorOutcome {
    Opened,
    Shut,
    /// The door already stood as asked; nothing changed.
    Unchanged,
    /// Refused, the door left open: this body's material is in its space, or
    /// its material could not be said (unknown coverage is not clear).
    Occupied(Entity),
}

/// Open the door `id` of live room `room` if it is shut, or shut it if it is
/// open, by `close`. `None`: the room has no such door.
///
/// The decision is made here, against the room's bodies as they stand at
/// this call, and the state changes in the same call. The wall itself stands
/// from the next overlay contribution, which runs before any body steps
/// ([`contribute_mechanism_doors`]). Opening needs no clearance.
pub fn toggle_door(
    world: &mut World,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    id: &str,
    close: DoorClose,
) -> Option<DoorOutcome> {
    let mut doors = world.query::<(Entity, &MechanismDoor, Option<&InRoomInstance>)>();
    let (entity, open) = doors
        .iter(world)
        .find(|(_, door, at)| door.id == id && at.map(|at| at.0) == room)
        .map(|(entity, door, _)| (entity, door.open))?;
    set_door(world, entity, !open, close)
}

/// Stand door `entity` as asked: `open`, or shut by `close`. `None`: the
/// entity is no door. The one door operation a switch's toggle
/// ([`toggle_door`]) and a script's request share: a door already as asked
/// is `Unchanged`, so asking twice to shut never opens it.
pub fn set_door(world: &mut World, entity: Entity, open: bool, close: DoorClose) -> Option<DoorOutcome> {
    let door = world.get::<MechanismDoor>(entity)?.clone();
    if door.open == open {
        return Some(DoorOutcome::Unchanged);
    }
    if !open && close == DoorClose::IfClear {
        if let Some(body) = occupant(world, entity, door.aabb()) {
            return Some(DoorOutcome::Occupied(body));
        }
    }
    world.get_mut::<MechanismDoor>(entity)?.open = open;
    Some(if open { DoorOutcome::Opened } else { DoorOutcome::Shut })
}

/// A body of the live room `of` is in (a door, or a caller standing for its
/// room) whose material is in `space`, strictly
/// (a body flush against it is clear). Rooms are read by one rule for `of`
/// and the bodies (`LiveRooms::of`: a stamp, else the sole live room).
///
/// The population is the one a moving solid meets (crushing's): every body
/// of the room in a playable plane and not in storage, items on the ground
/// included, but not a body that passes solids or a projectile. Each body is
/// asked by its admitted parts when an opening cuts it (so a part carried
/// through a portal counts where it is) and by its step box otherwise. A body
/// whose parts are refused is an occupant: unknown coverage is not clearance.
pub fn occupant(world: &mut World, of: Entity, space: ambition_platformer2d_core::Aabb) -> Option<Entity> {
    use ambition_platformer2d_core::{self as ae, AabbExt as _};
    let mut state = bevy_ecs::system::SystemState::<(
        ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
        Query<
            (Entity, &ae::BodyKinematics, Option<&ae::DepthPlane>),
            (
                Without<ae::BodyInStorage>,
                Without<ambition_platformer2d_shared_tangle::body::PassesSolids>,
                Without<ambition_platformer2d_shared_tangle::projectile::ProjectileGameplay>,
            ),
        >,
        Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    )>::new(world);
    let (live, bodies, geometry) = state.get(world).ok()?;
    let room = live.of(of);
    bodies
        .iter()
        .filter(|(entity, _, depth)| live.of(*entity) == room && depth.is_none_or(|depth| depth.is_playable()))
        .find(|(entity, body, _)| {
            let cut = geometry
                .as_deref()
                .and_then(|geometry| geometry.motion_for(*entity, room))
                .filter(|admission| !admission.links.is_empty())
                .map(|admission| body.occupied(admission));
            match cut {
                None | Some(Ok(None)) => body.aabb().strict_intersects(space),
                Some(Ok(Some(parts))) => parts.iter().any(|part| part.strictly_overlaps(space)),
                Some(Err(_)) => true,
            }
        })
        .map(|(entity, ..)| entity)
}

impl SnapshotState for MechanismDoor {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, &self.id);
        put_vec2(out, self.min);
        put_vec2(out, self.size);
        put_bool(out, self.open);
    }

    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            id: reader.str()?.to_owned(),
            min: reader.vec2()?,
            size: reader.vec2()?,
            open: reader.bool()?,
        })
    }
}

/// Each shut door stands in the overlay of its own live room, and in no
/// other: a second copy of the room keeps its own doors.
pub fn contribute_mechanism_doors(doors: Query<(&MechanismDoor, Option<&InRoomInstance>)>, mut overlays: RoomOverlays) {
    for (door, room) in &doors {
        if door.open {
            continue;
        }
        let Some(mut overlay) = overlays.for_room(room) else {
            continue;
        };
        overlay.gate_solids.push(ambition_platformer2d_core::Block::solid(
            format!("{MECHANISM_DOOR_BLOCK_PREFIX}{}", door.id),
            door.min,
            door.size,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_round_trips_through_its_snapshot() {
        let door = MechanismDoor {
            id: "caller:3".into(),
            min: ambition_platformer2d_core::Vec2::new(10.0, -4.0),
            size: ambition_platformer2d_core::Vec2::new(16.0, 64.0),
            open: true,
        };
        let bytes = ambition_platformer2d_core::snapshot::encode_state(&door);
        assert_eq!(ambition_platformer2d_core::snapshot::decode_state::<MechanismDoor>(&bytes), Some(door));
    }
}
