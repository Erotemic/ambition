//! Commands run after the death phase. Carry the decision on the body until the next tick.
use super::{cast_of, Who, CHARACTER};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, PublishCommand,
};
use ambition_combat::death_rules::{ActorDiedMessage, DeathCause, OutOfPlay};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    lifecycle::{LiveRooms, RoomFreeze},
    markers::PlayerEntity,
};
use bevy::prelude::*;

#[derive(Component, Debug, Clone, Copy)]
pub struct RequestedDefeat;
ae::snapshot_marker!(RequestedDefeat);

pub(super) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "defeat"),
            summary: "defeat the named body without a hit",
            params: &[CHARACTER],
        },
        defeat,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("world", "defeat_players"),
            summary: "defeat each participant in the asking room",
            params: &[],
        },
        defeat_players,
    );
}

fn defeat(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(who) = Who::of(&args[0]) else {
        return CommandOutcome::refused("expected a body");
    };
    match cast_of(world, who, context.room) {
        Err(problem) => CommandOutcome::refused(problem),
        Ok(cast) => {
            for (body, _, _) in cast {
                world.entity_mut(body).insert(RequestedDefeat);
            }
            CommandOutcome::Done
        }
    }
}

fn players(
    rooms: LiveRooms,
    bodies: Query<
        Entity,
        (
            With<ambition_characters::control::DrivingParticipant>,
            Without<OutOfPlay>,
        ),
    >,
) -> Vec<(
    Entity,
    Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
)> {
    bodies.iter().map(|body| (body, rooms.of(body))).collect()
}

fn defeat_players(
    world: &mut World,
    _: &[AuthoredArg],
    context: &CommandContext,
) -> CommandOutcome {
    let Ok(bodies) = world.run_system_cached(players) else {
        return CommandOutcome::refused("no live rooms");
    };
    for (body, room) in bodies {
        if context.room.is_none() || room == context.room {
            world.entity_mut(body).insert(RequestedDefeat);
        }
    }
    CommandOutcome::Done
}

pub fn apply_requested_defeats(
    mut commands: Commands,
    victims: Query<
        (
            Entity,
            Has<PlayerEntity>,
            Has<OutOfPlay>,
            Option<&ae::BodyKinematics>,
        ),
        With<RequestedDefeat>,
    >,
    freeze: RoomFreeze,
    mut ordinary: crate::body::UnstruckDefeats,
    mut deaths: ResMut<Messages<ActorDiedMessage>>,
) {
    for (victim, player, out, kin) in &victims {
        if freeze.scale_of(victim) <= 0.0 {
            continue;
        }
        commands.entity(victim).remove::<RequestedDefeat>();
        if out {
            continue;
        }
        if player {
            if let Some(kin) = kin.filter(|_| {
                !deaths
                    .iter_current_update_messages()
                    .any(|death| death.victim == victim)
            }) {
                deaths.write(ActorDiedMessage {
                    victim,
                    pos: kin.pos,
                    cause: DeathCause {
                        source: ambition_combat::HitSource::LeftTheWorld,
                        attacker: None,
                    },
                });
            }
        } else {
            ordinary.defeat(victim);
        }
    }
}
