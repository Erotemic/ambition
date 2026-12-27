//! A breakable's part of its room's collision overlay.

use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::feature_overlay::RoomOverlays;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use bevy::prelude::{Query, With};

use crate::BreakableFeature;

/// Each standing breakable's solid or one-way block, and no rebound for a
/// broken one. It runs in `schedule::OverlaySlot`, after the host has cleared
/// the overlay and added the rebound surfaces, so the blocks go in front of
/// those surfaces, in query order: the order the host's own pass gave them.
pub fn contribute_breakable_blocks(
    mut overlays: RoomOverlays,
    // ⛔⛔ `FeatureId` IS IN THIS QUERY BECAUSE A NAME IS NOT AN IDENTITY. The
    // published block used to carry `GeoId::anon()` and put the breakable's
    // DISPLAY name in `Block.name`, and `FeatureName` is the human-facing
    // name for debug overlays and inspectors. The durable id is on the same
    // entity (`spawn_breakable_into` inserts `FeatureId::new(authored.id)`).
    breakables: Query<
        (&FeatureId, &FeatureName, &CenteredAabb, &BreakableFeature, Option<&InRoomInstance>),
        With<FeatureSimEntity>,
    >,
) {
    let mut placed: std::collections::HashMap<Option<InRoomInstance>, usize> = Default::default();
    for (id, name, aabb, feature, room) in &breakables {
        if feature.broken() {
            // A broken breakable is gone: its rebound goes with its solid.
            if let Some(mut overlay) = overlays.for_room(room) {
                let gone = ae::GeoSource::Placement(ae::PlacementId::new(id.as_str()));
                overlay.blocks.retain(|block| !(block.kind == ae::BlockKind::PogoOrb && block.id.source == gone));
            }
            continue;
        }
        if feature.state().pogo_refresh {
            continue;
        }
        let kind = match feature.state().collision {
            ambition_interaction::BreakableCollision::None => continue,
            // A barrier, not a hard blink wall: no blink upgrade passes an
            // unbroken crate (Q102).
            ambition_interaction::BreakableCollision::Solid => ae::BlockKind::Barrier,
            ambition_interaction::BreakableCollision::OneWayUp => ae::BlockKind::OneWay,
        };
        let Some(mut overlay) = overlays.for_room(room) else {
            continue;
        };
        let at = placed.entry(room.copied()).or_default();
        overlay.blocks.insert(*at, ae::Block {
            // ⭐ The OWNING OCCURRENCE, which is what the projectile contact
            // protocol asks a contributed object collider to carry: "tile
            // terrain uses a stable collider/geometry identity; a contributed
            // object collider additionally identifies its owning occurrence."
            id: ae::GeoId::placement(ae::PlacementId::new(id.as_str()), 0),
            name: format!("ecs-breakable {}", name.0.as_str()),
            aabb: aabb.aabb(),
            kind,
            velocity: ae::Vec2::ZERO,
            drag: ae::Vec2::ZERO,
            art_color: None,
        });
        *at += 1;
    }
}
