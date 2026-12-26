//! The end of a show: what a boss that retreats leaves on its stage.
//!
//! The conductor of a boss runs for the boss alone. When the boss retreats
//! ([`BossBehaviorProfile::retreat_scene`](crate::BossBehaviorProfile::retreat_scene)),
//! nothing conducts the body it stood on or the minions it called, and each of
//! them would hold the last frame it was asked for. So the show ends for them
//! too: the minions are at peace, each in the pose it held, until the retreat
//! scene sends them on, and the mount draws itself again. A mount with
//! [`mount_talks`](crate::BossBehaviorProfile::mount_talks) is then a person
//! to talk to with the ordinary Interact.
//!
//! It is the same for a stage that is built after its boss retreated.

use ambition_combat::components::ActorInteraction;
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

/// A minion whose boss is beaten: nothing hurts it and it hurts nobody. Its
/// drawing stays on the frame that it held until the scene poses it
/// (`actor.pose`, then `actor.release`).
fn end_performance(world: &mut World, minion: Entity) {
    let mut commands = world.commands();
    ambition_characters::control::release_hold_as(
        &mut commands,
        minion,
        ambition_platformer2d_core::applications::ApplicationKey::native(crate::extension::PERFORMER),
    );
    world.flush();
    let mut body = world.entity_mut(minion);
    body.remove::<crate::extension::Performing>();
    if let Some(mut health) = body.get_mut::<ambition_characters::actor::BodyHealth>() {
        health.health.invulnerable.set(ambition_characters::actor::Invulnerability::SCRIPTED, true);
    }
    if let Some(mut pinned) = body.get_mut::<ambition_sprite_sheet::character::PinnedRow>().filter(|pinned| pinned.is_pinned()) {
        let last = pinned.clone();
        let rows: Vec<&str> = last.rows.iter().map(String::as_str).collect();
        pinned.pin_as(ambition_sprite_sheet::character::rest_row::HELD_ROW_WRITER, &rows, last.elapsed, last.looping);
    }
    body.insert((
        ambition_characters::actor::ActorFaction::Npc,
        ambition_combat::components::ActorDisposition::Peaceful,
        ambition_combat::actor_tuning::ContactThreatWithdrawn(true),
    ));
}

/// End the show of `boss`, which stands on its mount still. `mount_talks` is
/// the Yarn node of the mount's conversation.
pub(crate) fn end_show(world: &mut World, boss: Entity, mount_talks: Option<&str>) {
    if let Some(boss_id) = world.get::<SimId>(boss).cloned() {
        let room = world.get::<InRoomInstance>(boss).copied();
        let mut minions: Vec<Entity> = world
            .query::<(Entity, &SpawnOrigin, Option<&InRoomInstance>)>()
            .iter(world)
            .filter(|(_, origin, at)| crate::conduct::called_by((&boss_id, room.as_ref()), (origin, *at)))
            .map(|(minion, ..)| minion)
            .collect();
        minions.sort();
        for minion in minions {
            end_performance(world, minion);
        }
    }
    let Some(mount) = world.get::<ambition_mount::RidingOn>(boss).map(|riding| riding.mount) else {
        return;
    };
    let Ok(mut mount) = world.get_entity_mut(mount) else {
        return;
    };
    if let Some(mut row) = mount.get_mut::<ambition_sprite_sheet::character::PinnedRow>() {
        row.clear();
    }
    let (Some(node), Some(id), Some(kin)) = (
        mount_talks,
        mount.get::<ambition_combat::FeatureId>().map(|id| id.as_str().to_owned()),
        mount.get::<ambition_platformer2d_core::BodyKinematics>(),
    ) else {
        return;
    };
    let interactable = ambition_interaction::Interactable::new(
        id,
        "Talk",
        kin.aabb(),
        ambition_interaction::InteractionKind::Npc {
            character_id: None,
            dialogue_id: Some(node.to_owned()),
            patrol_radius: 0.0,
            patrol_path_id: None,
            brain_override: None,
        },
    );
    mount.insert(ActorInteraction { interactable });
}
