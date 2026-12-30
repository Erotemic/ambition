//! `actor.open_chest`: a resident opens a chest for its own errand.

use ambition_authored_logic::{CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec, PublishCommand};
use ambition_platformer2d_actor::body::direction::{bound_body, individual};
use bevy::prelude::*;

pub struct ChestCommandsPlugin;

impl Plugin for ChestCommandsPlugin {
    fn build(&self, app: &mut App) {
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new("actor", "open_chest"),
                summary: "this resident opens the closed chest it stands at and records `flag`; the reward does not go to the players",
                params: &[
                    ParamSpec { name: "who", kind: ParamKind::Individual, summary: "the resident" },
                    ParamSpec { name: "flag", kind: ParamKind::Name, summary: "the fact that says the resident has the reward" },
                ],
            },
            |world, args, context| {
                let Some(flag) = args[1].as_name().map(str::to_owned) else {
                    return CommandOutcome::refused("`flag` must be a name");
                };
                let id = match individual(world, &args[0], context.room) {
                    Ok(id) => id,
                    Err(why) => return CommandOutcome::refused(why),
                };
                let Ok((body, _)) = bound_body(world, &id, context.room) else {
                    return CommandOutcome::refused("the resident is not here");
                };
                match world.run_system_cached_with(ambition_platformer2d_items::chests::open_chest_for_resident, body) {
                    Ok(true) => {
                        let tick = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0);
                        let written = context.room.zip(tick).map(|(room, tick)| {
                            ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick }
                        });
                        world.write_message(ambition_combat::events::SetFlagsRequested {
                            changes: vec![(flag, true)], reply: None, written,
                        });
                        CommandOutcome::Done
                    }
                    Ok(false) => CommandOutcome::refused("no closed chest is in reach"),
                    Err(error) => CommandOutcome::refused(format!("the chest did not open: {error}")),
                }
            },
        );
    }
}
