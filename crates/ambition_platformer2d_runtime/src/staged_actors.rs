//! The programmatic spawn road (scenario setup, an RL reset, a dev command):
//! a [`SpawnActorRequest`] is built through the construction executor, in the
//! live room it is for, as the row a stager of that room plans
//! (`staged_actor_requests`). Its body has the identity, provenance,
//! ownership, relations and verification the room's own plan gives, and a
//! staged boss is the character row with the boss facet. There is no
//! out-of-plan spawn.

use ambition_platformer2d_actor_spawn::SpawnActorRequest;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;

/// Install the road into the composition's simulation schedule.
///
/// Intentionally UNGATED by `gameplay_allowed`: programmatic scene setup
/// applies whatever the coarse `GameMode`; the bodies' own systems are
/// gameplay-gated, so an actor placed during a transition waits inert.
pub fn install(app: &mut App, schedule: impl bevy::ecs::schedule::ScheduleLabel) {
    app.add_message::<SpawnActorRequest>();
    app.add_systems(
        schedule,
        construct_spawn_actor_requests
            .run_if(ambition_platformer2d_core::a_message_waits::<SpawnActorRequest>)
            .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Materialize),
    );
}

/// Build this frame's requests as one batch in the primary player's live
/// room (the sole live room when the player is in none). A refused batch
/// builds nothing and is reported.
pub fn construct_spawn_actor_requests(
    world: &mut World,
    reader: &mut SystemState<ambition_platformer2d_core::replay_messages::ReplayMessageReader<SpawnActorRequest>>,
) {
    let Ok(mut pending) = reader.get_mut(world) else {
        return;
    };
    let requests: Vec<SpawnActorRequest> = pending.read().cloned().collect();
    if requests.is_empty() {
        return;
    }
    let Some((room, spec)) = requested_room(world) else {
        bevy::log::error!(
            "{} spawn request(s) name no live room to be built in (no session, or two live \
             rooms and no player in one); nothing was built",
            requests.len()
        );
        return;
    };
    let rows = {
        let cast = world
            .get_resource::<ambition_characters::prepared::ActiveSessionCast>()
            .and_then(|cast| cast.cast());
        let bosses = world
            .get_resource::<ambition_boss_encounter::ActiveSessionBosses>()
            .map(|bosses| &bosses.0)
            .or_else(|| world.get_resource::<ambition_boss_encounter::BossCatalog>());
        ambition_platformer2d_construction::staged_actor_requests(
            &spec.id,
            "programmatic",
            &requests,
            cast,
            bosses.map(|bosses| bosses as &dyn ambition_platformer2d_construction::RoleRowPlanner),
        )
    };
    let built = rows
        .map_err(|error| error.to_string())
        .and_then(|rows| ambition_platformer2d_construction::runtime::construct_staged_in_room(world, room, &spec, rows, |_, _| {}));
    if let Err(error) = built {
        bevy::log::error!(
            "the spawn request(s) {:?} were refused in room `{}`: {error}",
            requests.iter().map(|request| request.id.as_str()).collect::<Vec<_>>(),
            spec.id,
        );
    }
}

/// The live room a programmatic request is for, and its definition.
fn requested_room(
    world: &mut World,
) -> Option<(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, ambition_platformer2d_world::rooms::RoomSpec)> {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    let player = world
        .query_filtered::<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>()
        .iter(world)
        .next();
    let room = player
        .and_then(|player| world.get::<InRoomInstance>(player).map(|at| at.0))
        .or_else(|| {
            ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<LiveRoomInstance>(world).copied()
        })?;
    let definition = ambition_platformer2d_world::rooms::live_room_definition_in(world, Some(room))?;
    let spec = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_world::rooms::RoomSet,
    >(world)?
    .spec(definition)
    .clone();
    Some((room, spec))
}
