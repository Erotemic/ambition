//! Headless and visible sessions release the same local story requests.
use ambition_authored_logic::{
    AskedLine, AuthoredAsk, CommandCatalog, RoleBindings, RunAuthoredCommand,
};
use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{InRoomInstance, LiveRoomInstance},
    sim_id::SimId,
};
use bevy::prelude::*;

/// The menu and simulation must resolve the same seat in a shared room.
pub fn initiator(world: &mut World) -> (RoleBindings, Option<LiveRoomInstance>) {
    let mut query = world.query::<(&DrivingParticipant, &SimId, Option<&InRoomInstance>)>();
    let Some((_, id, room)) = query
        .iter(world)
        .find(|(who, ..)| who.0 == PlayerSlot::PRIMARY)
    else {
        return (RoleBindings::default(), None);
    };
    let room = room.map(|room| room.0);
    (
        RoleBindings::default()
            .in_room(room)
            .bind("initiator", id.clone()),
        room,
    )
}

pub(crate) fn apply(
    world: &mut World,
    asked: &mut bevy::ecs::system::SystemState<
        ambition_platformer2d_core::replay_messages::ReplayMessageReader<AskedLine>,
    >,
) {
    let Ok(mut reader) = asked.get_mut(world) else {
        return;
    };
    let lines: Vec<_> = reader.read().map(|line| line.0.clone()).collect();
    if lines.is_empty() {
        return;
    }
    let (roles, room) = initiator(world);
    if world
        .get_resource::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>()
        .is_some_and(|replay| !replay.allows(room))
    {
        return;
    }
    for line in lines {
        let command = world
            .resource::<CommandCatalog>()
            .prepare_line(&line)
            .map_err(|error| error.to_string())
            .and_then(|command| command.bound(&roles));
        match command {
            Ok(command) => {
                world.write_message(
                    RunAuthoredCommand::prepared(&command, AuthoredAsk::new("developer", line))
                        .in_room(room),
                );
            }
            Err(reason) => warn!("Cannot run {line}: {reason}"),
        }
    }
}
