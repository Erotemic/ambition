//! Ambition's door locks (the pack's `data/door_locks.ron`), registered into
//! the App's [`DoorLockRegistry`](ambition_platformer2d::world::rooms::DoorLockRegistry)
//! by the loading zone each one holds. A content reload restates Ambition's
//! rows (`reload::publish_door_locks`) and no other provider's.

use ambition_platformer2d::world::rooms::{DoorLockRows, DOOR_LOCKS_SCHEMA};
use bevy::prelude::App;

/// The door locks a pack states.
pub(crate) fn lowered_door_locks(pack: &ambition_content_pack::PreparedContentPack) -> DoorLockRows {
    let mut rows = ambition_content_pack::lowered_rules::<DoorLockRows>(pack, DOOR_LOCKS_SCHEMA).cloned().unwrap_or_default();
    if let Some(selection) = crate::worlds::distribution() {
        use ambition_platformer2d::world::rooms::DoorLockKind;
        rows.retain(|zone, _| selection.zones.contains(zone));
        for zone in &selection.closed {
            rows.insert(zone.clone(), DoorLockKind::Bars { until: "demo_full_game".into() });
        }
    }
    rows
}

/// Register every door lock the selected pack states.
pub(super) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    // A refusal is a content bug: another provider's lock holds the zone.
    // Logged, not panicked: a door without its lock still runs.
    crate::reload::publish_door_locks(app.world_mut(), &pack);
}
