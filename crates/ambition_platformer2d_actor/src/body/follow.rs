//! A companion that follows another body: the player-led companion of the
//! story mechanics plan (SM4, `docs/planning/game/story-mechanics.md`).
//!
//! A follow is a [`Journey`] whose place is a body, not a named place
//! (`follow:<sim id>`). The journey machinery does the rest: in another room
//! the follower takes the route of rooms to the leader's room, through edges
//! and doors; offscreen it travels dormant; in the leader's room it walks to
//! within [`FOLLOW_KEEP`] of the leader. A follow never arrives, so the
//! journey stays under way until `actor.stop_following` ends it. Its brain
//! keeps its own fight: a provoked follower fights, and follows again after.
//! The leader is any body, the player included (`player`).

use bevy::prelude::*;

use ambition_authored_logic::{AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec, PublishCommand};
use ambition_platformer2d_shared_tangle::{
    lifecycle::LiveBodyId,
    sim_id::SimId,
};

use super::journey::Journey;

/// The prefix of a journey place that names a leader.
pub const FOLLOW_PLACE: &str = "follow:";

/// How near the leader a follower stops, world units.
pub const FOLLOW_KEEP: f32 = 96.0;

/// A follower further than this from its leader goes at the leader's top speed
/// until it is near again.
pub const FOLLOW_CATCH_UP: f32 = 1.5 * FOLLOW_KEEP;

/// How far the leader moves before the follower takes a new walk to it.
pub const FOLLOW_RETARGET: f32 = 48.0;

/// The journey place that follows `leader`.
pub fn follow_place(leader: &SimId) -> String {
    format!("{FOLLOW_PLACE}{}", leader.as_str())
}

/// The leader a journey place follows, if it follows one.
pub fn followed(place: &str) -> Option<&str> {
    place.strip_prefix(FOLLOW_PLACE)
}

const FOLLOWER: ParamSpec = ParamSpec {
    name: "follower",
    kind: ParamKind::Individual,
    summary: "the character, or bound body, that follows",
};
const LEADER: ParamSpec = ParamSpec {
    name: "leader",
    kind: ParamKind::Individual,
    summary: "the character or bound body to follow, or `player` for the primary player's body",
};
const BRAIN: ParamSpec = ParamSpec {
    name: "brain",
    kind: ParamKind::Name,
    summary: "the brain preset the follower walks with",
};

/// The body the primary participant drives.
fn primary_player(world: &mut World) -> Option<SimId> {
    let mut drivers = world.query::<(&SimId, &ambition_characters::control::DrivingParticipant)>();
    let found = drivers
        .iter(world)
        .find(|(_, driver)| driver.0 == ambition_characters::control::PlayerSlot::PRIMARY)
        .map(|(id, _)| id.clone());
    found
}

fn follow(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(brain) = args[2].as_name() else {
        return CommandOutcome::refused("`actor.follow` takes a follower, a leader and a brain preset");
    };
    let leader = match args[1].as_name() {
        Some("player") => match primary_player(world) {
            Some(id) => id,
            None => return CommandOutcome::refused("no participant drives a body"),
        },
        _ => match super::direction::individual(world, &args[1], context.room) {
            Ok(id) => id,
            Err(why) => return CommandOutcome::refused(why),
        },
    };
    let follower = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    if follower == leader {
        return CommandOutcome::refused("a body cannot follow itself");
    }
    let (Some(follower_body), Some(leader_room)) = (body_of(world, &follower), room_of(world, &leader)) else {
        return CommandOutcome::refused("the follower and the leader must both be live");
    };
    let live_room = world
        .get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(follower_body)
        .map(|at| at.0);
    let journey = Journey::to(leader_room, follow_place(&leader), brain);
    super::direction::direct_journey(world, follower_body, LiveBodyId::new(follower, live_room), journey);
    CommandOutcome::Done
}

fn stop_following(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let follower = match super::direction::individual(world, &args[0], context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let following = body_of(world, &follower)
        .and_then(|body| world.get::<Journey>(body))
        .is_some_and(|journey| followed(&journey.place).is_some());
    if !following {
        return CommandOutcome::refused("the body follows no one");
    }
    super::journey::end_journey_of(world, &follower);
    CommandOutcome::Done
}

/// The live body that is `id`.
fn body_of(world: &mut World, id: &SimId) -> Option<Entity> {
    let mut bodies = world.query::<(Entity, &SimId)>();
    let found = bodies.iter(world).find(|(_, carried)| *carried == id).map(|(body, _)| body);
    found
}

/// The id of the live room that the body `id` is in.
fn room_of(world: &mut World, id: &SimId) -> Option<String> {
    let body = body_of(world, id)?;
    let mut state = bevy::ecs::system::SystemState::<ambition_platformer2d_world::rooms::LiveRoomSpecs>::new(world);
    let specs = state.get(world).ok()?;
    let room = specs.live().of(body)?;
    Some(specs.definition_in(room)?.id().to_owned())
}

/// Publish `actor.follow` and `actor.stop_following`.
pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "follow"),
            summary: "follow another body (or the player) through rooms, edges and doors until told to stop",
            params: &[FOLLOWER, LEADER, BRAIN],
        },
        follow,
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("actor", "stop_following"),
            summary: "end a body's follow; it stays where it is",
            params: &[FOLLOWER],
        },
        stop_following,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follow_place_names_its_leader() {
        let leader = SimId::placement("npc_bob");
        let place = follow_place(&leader);
        assert_eq!(followed(&place), Some(leader.as_str()));
        assert_eq!(followed("bob_cell_cot"), None);
    }
}
