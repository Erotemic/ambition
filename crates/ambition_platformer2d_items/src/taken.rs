//! Only pickups also send the event that starts an object collection script.
use ambition_combat::components::FeatureId;
use ambition_platformer2d_shared_tangle::lifecycle::{
    object_reference, CollectedCommitted, InRoomInstance, TakenCommitted,
};
use bevy::prelude::*;

pub(super) enum Source {
    Pickup,
    Chest,
}

pub(super) fn record(
    commands: &mut Commands,
    source: Source,
    entity: Entity,
    by: Entity,
    at: ambition_platformer2d_core::Vec2,
) {
    commands.queue(move |world: &mut World| {
        let (Some(object), Some(&InRoomInstance(room))) = (
            object_reference(world, entity),
            world.get::<InRoomInstance>(entity),
        ) else {
            return;
        };
        if let Some(id) = world
            .get::<FeatureId>(entity)
            .filter(|_| world.contains_resource::<Messages<TakenCommitted>>())
        {
            world.write_message(TakenCommitted {
                object,
                room,
                thing: id.as_str().to_owned(),
                at,
                by: Some(by),
            });
        }
        if matches!(source, Source::Pickup)
            && world.contains_resource::<Messages<CollectedCommitted>>()
        {
            let by = object_reference(world, by);
            world.write_message(CollectedCommitted { object, by, room });
        }
    });
}
