//! Authored riding (story mechanics SM10, SM21): a scene seats one body on
//! another and takes it off again. `actor.board RIDER MOUNT` seats the rider
//! through the same legality rule an Interact press uses
//! (`ambition_mount::board`): the mount's class must be one the rider may
//! pilot, so a captor that carries a captive is authored as a mount class the
//! captive "pilots". `actor.dismount RIDER` asks the ride's owner to end the
//! ride, as a rider that bails does.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec,
    PublishCommand,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

fn entity_of(world: &mut World, id: &SimId) -> Option<Entity> {
    let mut bodies = world.query::<(Entity, &SimId)>();
    bodies.iter(world).find(|(_, carried)| *carried == id).map(|(entity, _)| entity)
}

fn board(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let rider = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let mount = match super::direction::individual(world, &args[1], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let (Some(rider), Some(mount)) = (entity_of(world, &rider), entity_of(world, &mount)) else {
        return CommandOutcome::refused("a body is not live");
    };
    if ambition_mount::board(world, rider, mount) {
        CommandOutcome::Done
    } else {
        CommandOutcome::refused("the rider may not board that mount now")
    }
}

fn dismount(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let rider = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let Some(rider) = entity_of(world, &rider) else {
        return CommandOutcome::refused("the rider is not live");
    };
    if world.get::<ambition_mount::RidingOn>(rider).is_none() {
        return CommandOutcome::refused("the body rides nothing");
    }
    world.write_message(ambition_mount::DismountRequested {
        rider,
        reason: ambition_mount::DismountReason::RiderBailed,
        answering: None,
    });
    CommandOutcome::Done
}

/// Publish `actor.board` and `actor.dismount`.
pub(crate) fn publish(app: &mut App) {
    const RIDER: ParamSpec = ParamSpec {
        name: "rider",
        kind: ParamKind::Name,
        summary: "the character, or bound body, that rides",
    };
    const MOUNT: ParamSpec = ParamSpec {
        name: "mount",
        kind: ParamKind::Name,
        summary: "the character, or bound body, that carries it",
    };
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "board"),
            summary: "seat one body on another, as an Interact press boards a mount; the mount's class must be one the rider may pilot",
            params: &[RIDER, MOUNT],
        },
        board,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "dismount"),
            summary: "end a body's ride, as a rider that bails does",
            params: &[RIDER],
        },
        dismount,
    );
}
