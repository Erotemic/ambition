//! Removal volumes (story mechanics SM7): a stationary Void that consumes
//! what enters it. A `DamageVolume` whose id or name starts with [`REMOVAL_PREFIX`]
//! removes every body that no participant drives and every loose item
//! (thrown or dropped) whose box overlaps it, in its own room. A removed
//! placement is recorded as erased (`erased_<id>`), so it stays gone until
//! `actor.restore`; a body or item that no placement made is simply gone.
//! A player is never removed: the volume's own damage, if it states any,
//! is what it does to a player.

use bevy::prelude::*;

use ambition_characters::control::DrivingParticipant;
use ambition_combat::hazard_runtime::HazardFeature;
use ambition_platformer2d_core::{self as ae, AabbExt};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// The id or name prefix that makes a `DamageVolume` a removal volume.
pub const REMOVAL_PREFIX: &str = "removal_";

/// A body that a removal volume can take.
type Removable = (
    Entity,
    &'static ae::BodyKinematics,
    Option<&'static SimId>,
    Option<&'static ambition_held_items::ItemCustody>,
    Option<&'static ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
);

/// Each tick: remove what overlaps a removal volume.
pub fn consume_in_removal_volumes(
    world: &mut World,
    hazards: &mut QueryState<(Entity, &'static HazardFeature)>,
    bodies: &mut QueryState<Removable, Without<DrivingParticipant>>,
) {
    let volumes: Vec<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, ae::Aabb)> = {
        hazards
            .iter(world)
            .filter(|(_, feature)| feature.hazard.id.starts_with(REMOVAL_PREFIX) || feature.hazard.name.starts_with(REMOVAL_PREFIX))
            .map(|(entity, feature)| {
                let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(entity).map(|at| at.0);
                (room, feature.hazard.aabb())
            })
            .collect()
    };
    if volumes.is_empty() {
        return;
    }
    let mut removed: Vec<(Entity, Option<SimId>, Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>)> = {
        bodies
            .iter(world)
            .filter(|(_, _, _, custody, _)| !matches!(custody, Some(ambition_held_items::ItemCustody::Held { .. })))
            .filter(|(_, kinematics, _, _, room)| {
                let room = room.map(|at| at.0);
                volumes.iter().any(|(at, volume)| *at == room && kinematics.aabb().strict_intersects(*volume))
            })
            .map(|(entity, _, id, _, room)| (entity, id.cloned(), room.map(|at| at.0)))
            .collect()
    };
    // In a stable order, so every peer removes the same bodies the same way.
    removed.sort_by_key(|(entity, ..)| *entity);
    for (entity, id, room) in removed {
        if let Some(placement) = id.as_ref().and_then(SimId::placement_key) {
            let flag = ambition_persistence::save_data::erased_flag(&placement);
            if !ambition_platformer2d_shared_tangle::lifecycle::hold_flag_write(world, room, &flag, true) {
                if let Some(mut save) = world.get_resource_mut::<ambition_persistence::save::AmbitionGameSave>() {
                    save.data_mut().set_flag(flag, true);
                }
            }
        }
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
}
