//! Cut-rope boss victory NPC — spawns the Smirking Behemoth's defeated-form
//! NPC the player talks to after winning.

use super::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

/// Spawn the post-Smirking-Behemoth NPC after the boss encounter has fully resolved.
///
/// The NPC is runtime-spawned rather than LDtk-authored so the room layout stays stable and the
/// entity can feel like it crawled out of the dead boss body. It is still a normal peaceful NPC
/// actor with a Yarn dialogue id, so interaction, sprite fallback, pogo/damage volumes, and reset
/// behavior use the existing ECS actor path.
///
/// Per live cut-rope room: the NPC crawls out of that room's behemoth and is
/// stamped into that room.
///
/// The NPC takes the session of the system, as each other room occupant does.
/// Until 2026-10-04 it was a plain `spawn` with the room stamps put on by
/// hand, so no session owned it: it was in the world at the title after its
/// session ended, and the next session had the same entity. Held by
/// `shell_host_lifecycle::the_victory_npc_of_a_cleared_boss_ends_with_its_session`.
pub fn spawn_cut_rope_victory_npc(
    mut commands: ambition_platformer2d::platformer::lifecycle::SessionCommands,
    rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    tuning: Res<crate::tuning::AmbitionTuning>,
    mut released: ReplayMessageReader<ambition_boss_encounter::PayloadReleased>,
    existing: Query<(Entity, &FeatureId), With<SmirkingBehemothVictoryNpc>>,
    bosses: Query<(Entity, &FeatureId, &CenteredAabb, BossClusterRef), With<FeatureSimEntity>>,
    // Reused across frames; see the drain below for why it is a `Local` and not
    // a fresh `Vec`.
    mut released_hosts: bevy::prelude::Local<Vec<Entity>>,
) {
    // Drain the release signal every frame (host = the dying behemoth). R5: the
    // swallowed victory NPC is freed via the generic `ReleaseOnDeath` capability
    // the instant the behemoth dies; the save-cleared poll below re-spawns it on
    // a later room re-entry. Both paths are guarded by "NPC not already present".
    // ⛔ THE DRAIN IS DELIBERATE AND STAYS ABOVE THE ROOM CHECK — a reader that
    // keeps its cursor would hand this system a backlog on the frame the player
    // walks in. ⭐ But the BUFFER need not be fresh: collecting into a new `Vec`
    // here allocated every frame in every room in the game to answer one
    // `contains` that only matters inside the cut-rope room. A `Local` clears
    // and refills, so the allocation happens once and its capacity is reused.
    released_hosts.clear();
    released_hosts.extend(released.read().map(|m| m.host));
    // After the drain: with no session there is no room to spawn into, and
    // the release signal of this frame is still read.
    if commands.spawn_scope().is_none() {
        return;
    }
    let arenas: Vec<_> = rooms
        .live_rooms()
        .filter(|(_, definition)| rooms.rooms().spec(*definition).id == CUT_ROPE_ROOM_ID)
        .map(|(room, definition)| (room, rooms.rooms().spec(definition).clone()))
        .collect();
    for (room, spec) in arenas {
        let in_room = |entity: Entity| rooms.live().of(entity) == Some(room);
        if existing
            .iter()
            .any(|(npc, id)| in_room(npc) && id.as_str() == CUT_ROPE_VICTORY_NPC_ID)
        {
            continue;
        }
        let Some((boss_entity, _boss_id, boss_aabb, boss_feature)) =
            bosses.iter().find(|(boss, id, _, feature)| {
                in_room(*boss)
                    && (id.as_str() == CUT_ROPE_BOSS_ID
                        || is_cut_rope_boss(feature.as_boss_ref().config.behavior.id.as_str()))
            })
        else {
            continue;
        };
        let boss = boss_feature.as_boss_ref();
        // R3/R4: the boss death is resolved entity-side; R4 keys the persisted
        // "cleared" record by PLACEMENT (`config.id`). Spawn the victory NPC when
        // EITHER the behemoth just released its payload this frame (fresh kill) OR
        // the placement reads cleared in the save (room re-entry).
        // ⭐ THE SHARED PREDICATE, not a second copy of its body. This site used to
        // inline the same `matches!` on `save.data().boss(&config.id)`, which is
        // exactly what `boss_is_cleared` exists to prevent — `save_sync.rs` says so
        // where it calls it: *"shared predicate (`boss_is_cleared`) with the per-tick
        // encounter driver so they can't drift."* A third reading that agreed by
        // copy-paste is the drift that has not happened yet.
        let boss_persisted_cleared = ambition_boss_encounter::boss_is_cleared(&save, &boss.config);
        let released_now = released_hosts.contains(&boss_entity);
        if !boss_persisted_cleared && !released_now {
            continue;
        }
        let boss_bottom_y = boss_aabb.center.y + boss_aabb.half_size.y;
        let npc = &tuning.0.cut_rope_victory;
        let spawn_pos = ae::Vec2::new(boss.kin.pos.x, boss_bottom_y - npc.height * 0.5);
        let npc = npc.clone();
        commands.queue(move |world: &mut World| {
            if let Err(error) = construct_victory_npc(world, room, &spec, &npc, spawn_pos) {
                bevy::log::error!("the cut-rope victory NPC was not built: {error}");
            }
        });
    }
}

/// Build the victory NPC into `room` through construction: an interactable
/// NPC placement staged by this content (the row an authored NPC is), then
/// the facts that make it the behemoth's celebrant.
fn construct_victory_npc(
    world: &mut World,
    room: ambition_platformer2d::platformer::lifecycle::LiveRoomInstance,
    spec: &ambition_platformer2d::world::rooms::RoomSpec,
    npc: &ambition_content_schemas::rules::VictoryNpc,
    pos: ae::Vec2,
) -> Result<(), String> {
    use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec, PlacementSchema};
    use ambition_platformer2d::construction::{ActorConstructionParams, ActorConstructionRequest};
    use ambition_platformer2d_world::placements::PlacementRecord;
    let size = ae::Vec2::new(npc.width, npc.height);
    let mut record = PlacementRecord::new(
        CUT_ROPE_VICTORY_NPC_ID,
        PlacementSchema::Interactable(InteractableSpec::new(
            "Talk",
            InteractionKindSpec::Npc {
                character_id: None,
                dialogue_id: Some(npc.dialogue.clone()),
                patrol_radius: 0.0,
                patrol_path_id: None,
                brain_override: None,
            },
        )),
        ae::Aabb::new(pos, size * 0.5),
    );
    record.name = npc.name.clone();
    let lower = world
        .get_resource::<ambition_platformer2d::construction::placements::PlacementLoweringRegistry>()
        .ok_or("the composition lowers no placements")?
        .try_interpreter_for(&record, "cut-rope victory")
        .map_err(|error| error.to_string())?;
    let rows = vec![ActorConstructionRequest {
        sim_id: ambition_platformer2d_shared_tangle::sim_id::SimId::placement(CUT_ROPE_VICTORY_NPC_ID),
        origin: ambition_platformer2d_shared_tangle::construction::SpawnOrigin::ProviderStaged {
            provider: "cut-rope-victory".to_owned(),
            room: spec.id.clone(),
            instance: CUT_ROPE_VICTORY_NPC_ID.to_owned(),
        },
        parameters: ActorConstructionParams::Placement { record, paths: Vec::new(), lower },
        relations: Vec::new(),
    }];
    ambition_platformer2d::construction::runtime::construct_staged_in_room(world, room, spec, rows, |_, root| {
        // It stands where it crawled out, facing the player's side, and swings
        // nothing: its repertoire is empty, and saying so is the honest answer
        // rather than a default kit.
        root.insert((
            Name::new("Post-boss NPC: Smirking Behemoth victory"),
            SmirkingBehemothVictoryNpc,
            PostBossNpc,
            ambition_characters::brain::Brain::stand_still(),
            ambition_characters::brain::ActionSet::peaceful(),
            ambition_characters::brain::action_set::IdentityKit::default(),
        ));
        root.entity_scope().queue_component_mut::<ae::BodyKinematics>(|kin| kin.facing = -1.0);
    })
    .map(|_| ())
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmirkingBehemothVictoryNpc;
