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

/// `custody.deliver <occurrence> <carrier> <anchor>`: authored content sends
/// a carried object to a placed anchor, so a story names what goes where in
/// its own data.
pub fn deliver_descriptor() -> ambition_platformer2d_shared_tangle::authored_logic::CommandDescriptor {
    use ambition_platformer2d_shared_tangle::authored_logic::{CommandDescriptor, CommandId, ParamKind, ParamSpec};
    const PARAMS: &[ParamSpec] = &[
        ParamSpec { name: "occurrence", kind: ParamKind::Reference, summary: "the carried object (`placement:<id>`)" },
        ParamSpec { name: "carrier", kind: ParamKind::Name, summary: "the character whose body must hold it, in the caller's room" },
        ParamSpec { name: "anchor", kind: ParamKind::Name, summary: "the placed anchor it goes to, in whichever room places it" },
    ];
    CommandDescriptor {
        id: CommandId::new(crate::conditions::DOMAIN, "deliver"),
        summary: "send an object that a body of the carrier holds in the caller's room to a placed anchor",
        params: PARAMS,
    }
}

/// `custody.deliver`: see [`deliver_descriptor`]. It refuses, and changes
/// nothing, unless a body of `carrier` holds the object in the caller's room.
/// A story that writes a flag for the delivery writes it after this command:
/// a refused command fails the scene, so the flag is not written.
pub fn deliver(
    world: &mut World,
    args: &[ambition_platformer2d_shared_tangle::authored_logic::AuthoredArg],
    context: &ambition_platformer2d_shared_tangle::authored_logic::CommandContext,
) -> ambition_platformer2d_shared_tangle::authored_logic::CommandOutcome {
    use ambition_platformer2d_shared_tangle::authored_logic::CommandOutcome;
    use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;

    let (Some(occurrence), Some(carrier), Some(anchor)) = (args[0].as_reference(), args[1].as_name(), args[2].as_name()) else {
        return CommandOutcome::refused("`custody.deliver` takes an occurrence, a carrier and an anchor");
    };
    let Some(room) = context.room else {
        return CommandOutcome::refused("a delivery is asked from a live room");
    };
    let mut state: bevy::ecs::system::SystemState<(
        ambition_platformer2d_world::rooms::LiveRoomSpecs,
        Res<AuthoredOccurrences>,
        Query<&ambition_characters::actor::CharacterForm, Without<crate::GroundItem>>,
        Query<(Entity, &SimId, &ItemCustody), With<crate::GroundItem>>,
    )> = bevy::ecs::system::SystemState::new(world);
    let Ok((specs, ledger, cast, items)) = state.get(world) else {
        return CommandOutcome::refused("a delivery needs the live rooms and the occurrence ledger");
    };
    let Some(room_id) = specs.rooms().anchor_room(anchor).map(str::to_owned) else {
        return CommandOutcome::refused(format!("no room places the anchor `{anchor}`"));
    };
    let Some(destination) = specs.rooms().definition_by_id(&room_id) else {
        return CommandOutcome::refused(format!("the anchor `{anchor}` names no authored room"));
    };
    let Some(mark) = destination.spec().debug_labels.iter().find(|mark| mark.name == anchor) else {
        return CommandOutcome::refused(format!("the room `{room_id}` places no anchor `{anchor}`"));
    };
    let at = mark.payload.position;
    let Some((object, holder)) = items.iter().find_map(|(entity, id, custody)| match *custody {
        ItemCustody::Held { holder } if id == occurrence && specs.live().of(holder) == Some(room) => Some((entity, holder)),
        _ => None,
    }) else {
        return CommandOutcome::refused(format!("no body in this room holds `{occurrence}`"));
    };
    if cast.get(holder).map_or(true, |form| form.id() != carrier) {
        return CommandOutcome::refused(format!("`{occurrence}` is not in the hands of `{carrier}`"));
    }
    // An object the ledger already placed in another room has left this one.
    let here = specs.definition_in(room).map(|definition| specs.rooms().spec(definition).id.clone());
    match ledger.whereabouts(occurrence) {
        None | Some(OccurrenceWhereabouts::InCustody) => {}
        Some(OccurrenceWhereabouts::Placed { room: placed, .. }) if Some(placed.as_str()) == here.as_deref() => {}
        _ => return CommandOutcome::refused(format!("`{occurrence}` has already left this room")),
    }
    match deliver_held_object(world, object, &room_id, at) {
        Ok(_) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(format!("`{occurrence}` cannot go to `{anchor}`: {}", why.reason())),
    }
}
