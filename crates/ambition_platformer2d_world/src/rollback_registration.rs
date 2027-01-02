//! Rollback declarations for derived world state.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    crate::rooms::register_rollback_state(registrar);
    registrar.rollback_component_canonical::<crate::cabins::InCabin>(OWNER, "body.in_cabin");
    // A shrine's box is authored and never written; the anchor is what makes a
    // rewind rebuild the entity that carries its identity.
    registrar.rollback_component_clone_probed::<crate::rest_points::AlternatePrompt>(
        OWNER, "feature.station_prompt", ambition_platformer2d_core::snapshot::PortableHasher::of,
    );
    registrar.require_rollback::<crate::rest_points::HealShrine>(OWNER, "entity:heal_shrine");
    registrar
        .declare_rollback_derived_resource::<crate::gated_lock_walls::GatedLockWallCache>(
        OWNER,
        "derived.gated_lock_wall_cache",
        "authored gated walls for the active room; recomputed from the room set and LDtk project",
    );
    registrar
        .declare_rollback_derived_resource::<crate::gated_lock_walls::GatedLockWallVerdicts>(
            OWNER,
            "derived.gated_lock_wall_verdicts",
            "why each authored gated wall stands; rebuilt from the walls' verdicts every gate tick",
        );
    registrar.rollback_resource_clone_checksum::<crate::platforms::timetable::TrainsSeen>(
        OWNER,
        "world.trains_seen",
        "where each timetabled car was when a room last showed it, Debug-text FNV",
        crate::platforms::timetable::TrainsSeen::probe,
    );
    registrar.declare_rollback_derived_resource::<crate::platforms::obstruction::CarriedObstructions>(
        OWNER,
        "derived.carried_obstructions",
        "the parts of bodies moving portal hosts push through their pairs; cleared and republished every tick before platforms advance (crushing C5)",
    );
    registrar.declare_rollback_derived_resource::<
        crate::authored_room_commands::AuthoredRoomCommands,
    >(
        OWNER,
        "derived.authored_room_commands",
        "each live room's prepared `while_live` line; recomputed from the room set and the command catalog",
    );
}
