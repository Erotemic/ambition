//! Send an object out of a hand to a place in another room: the hand empties,
//! the occurrence ledger places it there, and it stands there at once when
//! that room is live, or is built there when the room is built next. A story
//! asks for it ("the brute ships the case to the siding"); the custody,
//! ledger, pose admission and residency it changes are this domain's.

use bevy::prelude::*;

use ambition_platformer2d_core::{BodyKinematics, SweepSample};
use ambition_platformer2d_shared_tangle::lifecycle::{AuthoredOccurrences, InRoomInstance, LiveRoomInstance};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::{ErrandPickupOnly, ItemCustody, SettledItem};

/// Why [`deliver_held_object`] changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryRefusal {
    /// The object is in no hand, or has no identity the ledger keeps.
    NotHeld,
    /// No room of that id is authored.
    NoSuchRoom,
    /// More than one live instance of the room could receive it.
    SeveralLiveInstances,
    /// The live room cannot admit the object's body at the place.
    NotAdmitted,
    /// The ledger refused the placement.
    LedgerRefused,
}

impl DeliveryRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::NotHeld => "the object is in no hand",
            Self::NoSuchRoom => "no such room",
            Self::SeveralLiveInstances => "several live instances of the room could receive it",
            Self::NotAdmitted => "the room cannot admit it there",
            Self::LedgerRefused => "the ledger could not place it there",
        }
    }
}

/// Send the object in a hand to `at` in room `room_id`. Returns the live
/// instance it now stands in, or `None` when that room is not live and the
/// object will be built there with it (the object leaves the world now).
pub fn deliver_held_object(world: &mut World, object: Entity, room_id: &str, at: Vec2) -> Result<Option<LiveRoomInstance>, DeliveryRefusal> {
    let Some(ItemCustody::Held { holder }) = world.get::<ItemCustody>(object).copied() else {
        return Err(DeliveryRefusal::NotHeld);
    };
    let id = world.get::<SimId>(object).cloned().ok_or(DeliveryRefusal::NotHeld)?;
    let body = *world.get::<BodyKinematics>(object).ok_or(DeliveryRefusal::NotHeld)?;
    let mut state: bevy::ecs::system::SystemState<(
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    )> = bevy::ecs::system::SystemState::new(world);
    let (target, pose) = {
        let Ok((specs, geometry)) = state.get(world) else { return Err(DeliveryRefusal::NoSuchRoom); };
        let destination = specs.rooms().definition_by_id(room_id).ok_or(DeliveryRefusal::NoSuchRoom)?;
        let live: Vec<_> = specs.live_rooms().filter(|(_, definition)| **definition == destination).map(|(room, _)| room).collect();
        if live.len() > 1 {
            return Err(DeliveryRefusal::SeveralLiveInstances);
        }
        match live.first() {
            Some(&target) => {
                let desired = BodyKinematics { pos: at, vel: Vec2::ZERO, ..body };
                let admission = geometry.as_deref().and_then(|geometry| geometry.motion_for(object, Some(target)));
                let pose = ambition_platformer2d_core::movement::prepare_body_materialization(desired, at, admission, [])
                    .map_err(|_| DeliveryRefusal::NotAdmitted)?;
                (Some(target), Some(pose))
            }
            None => (None, None),
        }
    };
    {
        let mut ledger = world.resource_mut::<AuthoredOccurrences>();
        let mut placed = ledger.with_custody_held(&[id.clone()].into_iter().collect());
        if !placed.republish_placements(room_id, [(id, at)].into_iter().collect()).is_empty() {
            return Err(DeliveryRefusal::LedgerRefused);
        }
        *ledger = placed;
    }
    crate::empty_hand_in_world(world, holder);
    match (target, pose) {
        (Some(target), Some(pose)) => {
            let mut entity = world.entity_mut(object);
            let mut kin = entity.get_mut::<BodyKinematics>().expect("read above");
            pose.commit(&mut kin, None);
            let sample = SweepSample::at_tick_end(*kin, kin.vel);
            *entity.get_mut::<ItemCustody>().expect("read above") = ItemCustody::InWorld;
            entity.insert((InRoomInstance(target), sample)).remove::<(ErrandPickupOnly, SettledItem)>();
        }
        _ => {
            world.despawn(object);
        }
    }
    Ok(target)
}
