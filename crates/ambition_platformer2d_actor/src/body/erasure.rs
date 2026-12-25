//! Erasure: a body removed from the world, which is neither a defeat nor a
//! death, and its restoration (story mechanics SM7,
//! `docs/planning/game/story-mechanics.md`).
//!
//! `actor.erase` takes a live body out of the world at once and, for an
//! authored placement, writes its erasure flag (`erased_<placement>`). A
//! resident whose room is not live is erased by its character's name. Room
//! construction does not build an erased placement under any respawn policy,
//! so a rest, a room replay or a reload does not bring it back. Only an
//! authored restore does: `actor.restore` clears one placement's flag and
//! `world.restore_erased` clears them all; the placement is built again the
//! next time its room is. A body that is not a placement (a summon) leaves
//! no record: there is nothing to restore it to.

use bevy::prelude::*;

use ambition_persistence::save_data::{erased_flag, ERASED_PREFIX};
use ambition_platformer2d_shared_tangle::lifecycle::{hold_flag_write, HeldSaveWrites, LiveRoomInstance, SaveBit};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec,
    PublishCommand,
};

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Name,
    summary: "the character, or bound body, to erase",
};
const PLACEMENT: ParamSpec = ParamSpec {
    name: "placement",
    kind: ParamKind::Name,
    summary: "the authored placement id",
};

/// Write one erasure flag from `room`, or say that no save layer is there.
/// Where rooms rewind alone it is held until no rewind can take the act back.
fn write_erased(world: &mut World, room: Option<LiveRoomInstance>, flag: String, on: bool) -> Result<(), CommandOutcome> {
    if !world.contains_resource::<ambition_persistence::save::AmbitionGameSave>() {
        return Err(CommandOutcome::refused("no save layer is installed"));
    }
    if !hold_flag_write(world, room, &flag, on) {
        world.resource_mut::<ambition_persistence::save::AmbitionGameSave>().data_mut().set_flag(flag, on);
    }
    Ok(())
}

/// The erasure flags as the acts so far left them: the save's, and over them
/// the writes that are still held.
fn is_erased(world: &World, flag: &str) -> bool {
    let held = world
        .get_resource::<HeldSaveWrites>()
        .and_then(|held| held.latest(&SaveBit::Flag(flag.to_owned())));
    held.unwrap_or_else(|| {
        world.get_resource::<ambition_persistence::save::AmbitionGameSave>().is_some_and(|save| save.data().flag(flag))
    })
}

fn erase(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let id = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => {
            // A resident whose room is not live is erased where it is.
            let dormant = args[0].as_name().and_then(|name| super::journey::canonical_occurrence(world, name).ok());
            let Some((id, placement)) = dormant.and_then(|id| id.placement_key().map(|key| (id, key))) else {
                return CommandOutcome::refused(why);
            };
            if let Err(refused) = write_erased(world, context.room, erased_flag(&placement), true) {
                return refused;
            }
            super::journey::end_journey_of(world, &id);
            return CommandOutcome::Done;
        }
    };
    let body = {
        let mut bodies = world.query::<(Entity, &ambition_platformer2d_shared_tangle::sim_id::SimId)>();
        bodies.iter(world).find(|(_, carried)| **carried == id).map(|(body, _)| body)
    };
    let Some(body) = body else {
        return CommandOutcome::refused("the body is not live");
    };
    if let Some(placement) = id.placement_key() {
        // With no save layer the body still goes; nothing records it.
        let _ = write_erased(world, context.room, erased_flag(&placement), true);
    }
    super::journey::end_journey_of(world, &id);
    world.despawn(body);
    CommandOutcome::Done
}

/// `world.erase PLACEMENT`: erase any authored placement by its id, a prop
/// or a pickup as well as a body. Its live object, if its room is live, is
/// removed now; the room is built without it until it is restored.
fn erase_placement(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(placement) = args[0].as_name() else {
        return CommandOutcome::refused("`world.erase` takes a placement id");
    };
    if let Err(refused) = write_erased(world, context.room, erased_flag(placement), true) {
        return refused;
    }
    let live: Vec<(Entity, ambition_platformer2d_shared_tangle::sim_id::SimId)> = {
        let mut objects = world.query::<(Entity, &ambition_platformer2d_shared_tangle::sim_id::SimId)>();
        objects
            .iter(world)
            .filter(|(_, id)| id.placement_key().as_deref() == Some(placement))
            .map(|(entity, id)| (entity, id.clone()))
            .collect()
    };
    for (entity, id) in live {
        super::journey::end_journey_of(world, &id);
        world.despawn(entity);
    }
    CommandOutcome::Done
}

fn restore(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(placement) = args[0].as_name() else {
        return CommandOutcome::refused("`actor.restore` takes a placement id");
    };
    let flag = erased_flag(placement);
    if world.contains_resource::<ambition_persistence::save::AmbitionGameSave>() && !is_erased(world, &flag) {
        return CommandOutcome::refused(format!("`{placement}` is not erased"));
    }
    match write_erased(world, context.room, flag, false) {
        Ok(()) => CommandOutcome::Done,
        Err(refused) => refused,
    }
}

fn restore_all(world: &mut World, _: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else {
        return CommandOutcome::refused("no save layer is installed");
    };
    let mut erased: std::collections::BTreeSet<String> = save
        .data()
        .flags()
        .iter()
        .filter(|flag| flag.on && flag.id.starts_with(ERASED_PREFIX))
        .map(|flag| flag.id.clone())
        .collect();
    if let Some(held) = world.get_resource::<HeldSaveWrites>() {
        erased.extend(held.held_flags().filter(|id| id.starts_with(ERASED_PREFIX)).map(str::to_owned));
    }
    for flag in erased {
        if let Err(refused) = write_erased(world, context.room, flag, false) {
            return refused;
        }
    }
    CommandOutcome::Done
}

/// Publish `actor.erase`, `actor.restore` and `world.restore_erased`.
pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "erase"),
            summary: "remove a body from the world; a placement stays erased until restored",
            params: &[WHO],
        },
        erase,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "restore"),
            summary: "restore an erased placement; it is built again with its room",
            params: &[PLACEMENT],
        },
        restore,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("world", "erase"),
            summary: "erase an authored placement by id (a prop, a pickup or a body); it stays erased until restored",
            params: &[PLACEMENT],
        },
        erase_placement,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("world", "restore_erased"),
            summary: "restore every erased placement",
            params: &[],
        },
        restore_all,
    );
}
