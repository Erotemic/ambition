//! Rollback declarations for derived world state.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

pub(crate) fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    registrar.rollback_resource_clone_checksum::<crate::room_writes::EncounterClearsInRooms>(
        OWNER,
        "resource.encounter_clears_in_rooms",
        "the wave encounters rooms cleared within the rewind horizon, with the switches each greened and what they were, which a room rewind puts back (ISL-2d)",
        crate::room_writes::EncounterClearsInRooms::checksum,
    );
}
