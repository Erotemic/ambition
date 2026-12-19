//! Register domain state for rollback.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
const OWNER: &str = env!("CARGO_PKG_NAME");
pub fn register_rollback_state<R: RollbackRegistrar>(registrar: &mut R) {
    registrar.rollback_component_clone::<crate::BreakableFeature>(OWNER, "feature.breakable");
    registrar.declare_rollback_derived_component::<ambition_combat::components::VolumesPublishedByOwner>(
        OWNER,
        "derived.volumes_published_by_owner",
        "required by the breakable feature, so it is present exactly when that row is",
    );
    registrar.declare_rollback_derived_component::<ambition_combat::components::StruckByShots>(
        OWNER,
        "derived.struck_by_shots",
        "derived from the breakable's state each tick, before the projectile step reads it",
    );
    registrar.rollback_component_clone_probed::<crate::StandTimer>(
        OWNER,
        "feature.stand_timer",
        |timer| timer.0.to_bits() as u64,
    );
}
