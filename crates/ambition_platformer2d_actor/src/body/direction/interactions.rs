//! Commands that address one body in the caller's live room.
use super::{BRAIN, CHARACTER, Who, cast_of};
use crate::body::{BrainCommand, ChallengeRequested, PetRequested, ReleaseProvocation};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind,
    ParamSpec, PublishCommand,
};
use ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId;
use bevy::prelude::{App, World};

pub(super) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "challenge"),
            summary: "ask the named body to fight the caller",
            params: &[CHARACTER],
        },
        challenge,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "pet"),
            summary: "pet the named body with the body of the caller",
            params: &[CHARACTER],
        },
        pet,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "use_brain"),
            summary: "assign a brain preset to one body",
            params: &[CHARACTER, BRAIN],
        },
        use_brain,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "restore_brain"),
            summary: "end provocation and restore the normal brain",
            params: &[CHARACTER],
        },
        restore_brain,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "transform"),
            summary: "change the form of one body",
            params: &[
                CHARACTER,
                ParamSpec {
                    name: "form",
                    kind: ParamKind::Name,
                    summary: "the character id of the new form",
                },
            ],
        },
        transform,
    );
}

fn subject(
    world: &mut World,
    arg: &AuthoredArg,
    context: &CommandContext,
) -> Result<LiveBodyId, String> {
    let who = Who::of(arg).ok_or("expected a character or bound body")?;
    match cast_of(world, who, context.room)?.as_slice() {
        [(_, id, room)] => Ok(LiveBodyId::new(id.clone(), *room)),
        _ => Err(format!("expected one body for {who}")),
    }
}
fn send<M: bevy::prelude::Message>(world: &mut World, message: M) -> CommandOutcome {
    if world.write_message(message).is_some() {
        CommandOutcome::Done
    } else {
        CommandOutcome::refused("this composition has no handler for this request")
    }
}
fn challenge(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let target = match subject(world, &args[0], context) {
        Ok(id) => id,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    send(
        world,
        ChallengeRequested {
            target,
            challenger: context.caller.clone(),
        },
    )
}
fn pet(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let target = match subject(world, &args[0], context) {
        Ok(id) => id,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    let Some(petter) = context.caller.clone() else {
        return CommandOutcome::refused("a pet needs a caller");
    };
    send(
        world,
        PetRequested {
            petter,
            petted: target,
        },
    )
}
fn use_brain(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let target = match subject(world, &args[0], context) {
        Ok(id) => id,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    let Some(name) = args[1].as_name() else {
        return CommandOutcome::refused("expected a name");
    };
    send(
        world,
        BrainCommand::use_preset(
            target,
            ambition_characters::actor::character_catalog::BrainPresetId::new(name),
        ),
    )
}
fn restore_brain(
    world: &mut World,
    args: &[AuthoredArg],
    context: &CommandContext,
) -> CommandOutcome {
    let target = match subject(world, &args[0], context) {
        Ok(id) => id,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    send(world, ReleaseProvocation::new(target))
}
fn transform(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let target = match subject(world, &args[0], context) {
        Ok(id) => id,
        Err(reason) => return CommandOutcome::refused(reason),
    };
    let Some(name) = args[1].as_name() else {
        return CommandOutcome::refused("expected a name");
    };
    send(
        world,
        ambition_combat::wear::WearRequested {
            body: target,
            character: ambition_entity_catalog::CharacterId::new(name),
        },
    )
}
