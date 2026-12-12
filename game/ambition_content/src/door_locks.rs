//! Ambition's door locks (the pack's `data/door_locks.ron`), registered into
//! the App's [`DoorLockRegistry`] by the loading zone each one holds.

use ambition_platformer2d::world::rooms::{DoorLockRegistry, DoorLockRows, DOOR_LOCKS_SCHEMA};
use bevy::prelude::App;

/// The door locks a pack states.
pub(crate) fn lowered_door_locks(pack: &ambition_content_pack::PreparedContentPack) -> DoorLockRows {
    ambition_content_pack::lowered_rules::<DoorLockRows>(pack, DOOR_LOCKS_SCHEMA).cloned().unwrap_or_default()
}

/// Register every door lock the selected pack states.
pub(super) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    let rows = lowered_door_locks(&pack);
    // A refusal is a content bug: another provider's lock holds the zone.
    // Logged, not panicked: a door without its lock still runs.
    if let Err(problem) = app.world_mut().get_resource_or_init::<DoorLockRegistry>().state(crate::AMBITION_CONTENT_PROVIDER, &rows) {
        bevy::log::error!("Ambition's door locks were refused: {problem}");
    }
}
