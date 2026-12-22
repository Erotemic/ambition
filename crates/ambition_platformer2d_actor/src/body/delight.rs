//! A character's moment of delight: a small confetti burst over one body
//! (story mechanics SM19, `docs/planning/game/story-mechanics.md`). It marks
//! one character's own joy (a beautiful proof, a model locomotive), not a
//! victory, a level-up or a quest completion, so nothing fires it by itself:
//! a scene or a script does, with `actor.delight WHO`.

use bevy::prelude::*;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec,
    PublishCommand,
};

/// The authored effect row the burst draws (`generic_action_fx`).
pub const DELIGHT_FX: &str = "confetti_burst";

fn delight(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let id = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let found = {
        let mut bodies = world.query::<(
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            &ae::BodyKinematics,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        )>();
        bodies
            .iter(world)
            .find(|(carried, ..)| **carried == id)
            .map(|(_, kinematics, room)| (kinematics.pos, kinematics.canonical_size, room.map(|at| at.0)))
    };
    let Some((pos, size, room)) = found else {
        return CommandOutcome::refused("the body is not live");
    };
    // Over the head: the burst is the character's, not the room's.
    let over = pos + ae::Vec2::new(0.0, -size.y * 0.6);
    world.write_message(ambition_vfx::vfx::VfxInRoom {
        room,
        vfx: ambition_vfx::vfx::VfxMessage::Effect {
            pos: over,
            fx: ambition_vfx::fx::FxId::new(DELIGHT_FX),
            scale: 0.6,
            pose: ambition_vfx::vfx::FxPose::UPRIGHT,
        },
    });
    CommandOutcome::Done
}

/// Publish `actor.delight`.
pub(crate) fn publish(app: &mut App) {
    const WHO: ParamSpec = ParamSpec {
        name: "who",
        kind: ParamKind::Name,
        summary: "the character, or bound body, whose delight it is",
    };
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "delight"),
            summary: "a small confetti burst over one character: its own moment of delight",
            params: &[WHO],
        },
        delight,
    );
}
