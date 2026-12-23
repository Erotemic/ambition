//! The end of a show: what a boss that retreats leaves on its stage.
//!
//! The conductor of a boss runs for the boss alone. When the boss retreats
//! ([`BossBehaviorProfile::retreat_scene`](crate::BossBehaviorProfile::retreat_scene)),
//! nothing conducts the body it stood on or the minions it called, and each of
//! them would hold the last frame it was asked for. So the show ends for them
//! too: the minions leave, and the mount draws itself again. A mount with
//! [`mount_talks`](crate::BossBehaviorProfile::mount_talks) is then a person
//! to talk to with the ordinary Interact.
//!
//! It is the same for a stage that is built after its boss retreated.

use ambition_combat::components::ActorInteraction;
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

/// End the show of `boss`, which stands on its mount still. `mount_talks` is
/// the Yarn node of the mount's conversation.
pub(crate) fn end_show(world: &mut World, boss: Entity, mount_talks: Option<&str>) {
    if let Some(boss_id) = world.get::<SimId>(boss).cloned() {
        let mut minions: Vec<Entity> = world
            .query::<(Entity, &SpawnOrigin)>()
            .iter(world)
            .filter(|(_, origin)| matches!(origin, SpawnOrigin::Dynamic { parent, .. } if *parent == boss_id))
            .map(|(minion, _)| minion)
            .collect();
        minions.sort();
        for minion in minions {
            world.entity_mut(minion).despawn();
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
