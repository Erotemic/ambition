//! Build the bodies requested by encounter waves.


/// Serve the encounter domain's spawn REQUESTS.
///
/// ⭐ THE REQUEST ALREADY EXISTED. `ambition_encounter`'s wave director emits
/// [`ambition_encounter::EncounterEvent::SpawnCommand`] — id, character, kind,
/// pos, size, all primitives — onto the ordinary event bus. What the actor
/// kernel had was not a missing protocol but a SERVER living inside the
/// encounter adapter: the wave driver collected its own `SpawnCommand`s out of a
/// local vector and spawned them itself, so serving and driving were one system.
///
/// This is the server on its own, in the layer that owns body construction.
/// The domain says WHAT it wants spawned; this crate decides HOW a body is
/// assembled — the orchestration/construction line the decomposition doctrine
/// draws.
///
/// ⚠ Ordered `.after(WaveEncounterDriven)`: the request and its service are the
/// same tick, and a reader that ran first would serve last tick's requests.
pub fn serve_encounter_spawn_commands(
    mut commands: ambition_platformer2d_shared_tangle::lifecycle::SessionCommands<'_, '_>,
    mut events: ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_encounter::EncounterEventMsg>,
    // The session's cast, not the App's (`SessionCast`). A shell session that
    // lost its generation is answered with no spawn, as a live room rebuild is.
    cast: ambition_characters::prepared::SessionCast,
    // The room each mob is built in: it starts on the ground there, as a
    // placed enemy does, and construction commits it into that live room.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
) {
    if commands.spawn_scope().is_none() {
        return;
    }
    let Some(prepared) = cast.get() else {
        if !events.is_empty() {
            bevy::log::warn_once!(
                "an encounter asked for a spawn in a session with no prepared cast; \
                 nothing was spawned (the session lost its generation)"
            );
        }
        return;
    };
    // The frame's mobs, by the live room they are asked into.
    let mut batches: std::collections::BTreeMap<
        ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        (ambition_platformer2d_world::rooms::RoomSpec, Vec<ambition_platformer2d_construction::ActorConstructionRequest>),
    > = std::collections::BTreeMap::new();
    for msg in events.read() {
        let ambition_encounter::EncounterEvent::SpawnCommand {
            id,
            character,
            kind,
            pos,
            size,
        } = &msg.event
        else {
            continue;
        };
        let Some((room, spec)) = rooms.as_ref().and_then(|rooms| {
            msg.room
                .and_then(|room| rooms.definition_in(room).map(|definition| (room, rooms.rooms().spec(definition))))
        }) else {
            bevy::log::error!(
                "encounter `{}` asked for mob `{id}` in no live room; a mob is built into the room it is asked into",
                msg.encounter
            );
            continue;
        };
        let pos = ambition_platformer2d_core::Vec2::new(pos[0], pos[1]);
        let size = ambition_platformer2d_core::Vec2::new(size[0], size[1]);
        let flies = character
            .as_deref()
            .and_then(|character| prepared.get(character))
            .and_then(|character| character.locomotion.as_ref())
            .and_then(|locomotion| locomotion.baseline_free_flight)
            .unwrap_or(false);
        let pos = wave_mob_start(spec, &msg.encounter, id, pos, size, flies);
        let batch = batches.entry(room).or_insert_with(|| (spec.clone(), Vec::new()));
        batch.1.push(ambition_platformer2d_construction::ActorConstructionRequest {
            sim_id: ambition_platformer2d_shared_tangle::sim_id::SimId::placement(id),
            origin: ambition_platformer2d_shared_tangle::construction::SpawnOrigin::ProviderStaged {
                provider: format!("encounter:{}", msg.encounter),
                room: spec.id.clone(),
                instance: id.clone(),
            },
            parameters: ambition_platformer2d_construction::ActorConstructionParams::EncounterMob(
                ambition_platformer2d_construction::EncounterMobParams {
                    encounter: msg.encounter.clone(),
                    id: id.clone(),
                    character: character.clone(),
                    brain: ambition_entity_catalog::placements::CharacterBrain::Custom(kind.clone()),
                    pos,
                    size,
                },
            ),
            relations: Vec::new(),
        });
    }
    for (room, (spec, rows)) in batches {
        commands.queue(move |world: &mut bevy::prelude::World| {
            if let Err(error) =
                ambition_platformer2d_construction::runtime::construct_staged_in_room(world, room, &spec, rows, |_, _| {})
            {
                bevy::log::error!("an encounter wave's mobs were not built in room `{}`: {error}", spec.id);
            }
        });
    }
}

/// Where a wave mob starts in `room`: on the ground under its authored box,
/// as a placed enemy does (`RoomSpec::settled_on_ground`), unless it flies.
///
/// ⛔ A box the room cannot settle and that is inside solid ground is an
/// authoring error: the body would start in the floor. It is built where it
/// was authored and reported loudly, so it is found and fixed (Jon,
/// 2026-10-18: "if an enemy spawns in the floor we should flag that"). The
/// content check `wave_spawns_start_clear_of_solid_ground` catches it before
/// it ships.
fn wave_mob_start(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    encounter: &str,
    id: &str,
    pos: ambition_platformer2d_core::Vec2,
    size: ambition_platformer2d_core::Vec2,
    flies: bool,
) -> ambition_platformer2d_core::Vec2 {
    use ambition_platformer2d_core::AabbExt;
    let body = ambition_platformer2d_core::Aabb::new(pos, size * 0.5);
    if !flies {
        if let Some(settled) = room.settled_on_ground(body) {
            return settled.center();
        }
    }
    let inside = room.embeds(body);
    if !inside.is_empty() {
        bevy::log::error!(
            "SPAWNED IN THE FLOOR: wave mob {id} of encounter `{encounter}` in room `{}` starts at {pos:?} \
             (box {size:?}) inside solid ground {inside:?}; move its spawn in the encounter's waves",
            room.id
        );
    }
    pos
}

mod plugin;
pub use plugin::EncounterSpawnServicePlugin;
