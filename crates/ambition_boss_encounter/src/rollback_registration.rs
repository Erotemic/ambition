//! Rollback declaration owned by `ambition_boss_encounter`.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{    registrar.declare_rollback_derived_component::<crate::attack_geometry::BossAnimationFrameSample>(
        OWNER,
        "derived.boss_animation_frame_sample",
        "republished every tick by drive_boss_animators from the rewound BossAnimFrame cursor",
    );

    registrar.rollback_component_cursor::<crate::BossEncounter>(OWNER, "boss.encounter");
    registrar.rollback_component_cursor::<crate::clusters::ConductedSequence>(OWNER, "boss.conducted_sequence");
    // The side a conducted boss faces: its module chose it on an earlier
    // tick, and the integration applies it, so it is state a rewind restores.
    registrar.rollback_component_clone_checksum::<crate::conduct::ConductedFacing>(
        OWNER,
        "boss.conducted_facing",
        "the side a conducted boss faces while its module holds its pose",
        |facing| facing.0.to_bits() as u64,
    );
    // The points of the frame a conducted boss drew: recorded on a tick and
    // read by the next tick's trigger, so a rewind restores them.
    registrar.rollback_component_clone_checksum::<crate::conduct::DrawnPoints>(
        OWNER,
        "boss.drawn_points",
        "the named points of the frame a conducted boss drew, read by its next trigger",
        crate::conduct::DrawnPoints::checksum,
    );
    registrar.rollback_component_clone::<crate::BossConfig>(OWNER, "boss.config");
    // A minion that performs until its boss calls it into the fight.
    registrar.rollback_component_clone_checksum::<crate::extension::Performing>(
        OWNER,
        "boss.performing",
        "the tick a boss's minion began to perform, out of the fight",
        |performing| performing.since,
    );
    // A mount's walk that its rider's script asked for: the walk's
    // `CommandedMove` rewinds, and so must the mark that ends it with the ride.
    registrar.rollback_component_clone::<crate::conduct::ScriptedMountWalk>(OWNER, "boss.scripted_mount_walk");
    registrar.rollback_component_clone_checksum::<crate::conduct::LimbSurfaceContact>(
        OWNER,
        "boss.limb_surface_contact",
        "the solid contact point in world coordinates from the last limb pose",
        |contact| (u64::from(contact.0.x.to_bits()) << 32) | u64::from(contact.0.y.to_bits()),
    );
    // The box a limb carries for its conductor names the box's entity.
    registrar
        .rollback_component_cursor::<crate::conduct::LimbStrikeBox>(OWNER, "boss.limb_strike_box")
        .rollback_map_entities::<crate::conduct::LimbStrikeBox>(OWNER, "map.boss.limb_strike_box");
    // The defeats since the last checkpoint: the defeat edge writes it on a
    // tick, so a rewind across that tick takes it back with the save row.
    registrar.rollback_resource_clone_checksum::<ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>(
        OWNER,
        "boss.defeats_since_checkpoint",
        "the boss placements cleared since the last checkpoint and who won each, which a replay of their room retracts",
        ambition_combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint::checksum,
    );
    registrar.clear_message_on_rollback::<ambition_combat::defeats_since_checkpoint::BossDefeatRetracted>(
        OWNER,
        "message.boss_defeat_retracted",
    );
    registrar.rollback_component_clone::<crate::BossOverrides>(OWNER, "boss.overrides");
    registrar.rollback_component_clone::<crate::EncounterDef>(OWNER, "encounter.definition");
    registrar.rollback_component_cursor::<ambition_sprite_sheet::boss::BossAnimFrame>(
        OWNER,
        "component.boss_anim_frame",
    );
    registrar.declare_rollback_derived_component::<crate::EncounterProgress>(
        OWNER,
        "derived.encounter_progress",
        "recomputed from lifecycle and participant health every tick",
    );
    // The script's transients. Both are attached by an encounter effect
    // mid-fight, so they are in no boot world, and the coverage census (which
    // sweeps the initial world) cannot see them. Each one steers a body.
    //
    // `CommandedMove` is body-generic, so `ambition_characters` registers it.
    // A hazard is spawned mid-match by `EncounterEffect::DropHazard`, so it
    // needs a rollback anchor as well as the codecs; without the anchor the
    // registrations below are inert on it. The anchor puts the entity in the
    // envelope; the clone covers its bytes.
    registrar
        .require_rollback::<crate::encounter_script::FallingHazard>(OWNER, "entity:falling_hazard");
    // This one names an entity, so the clone is not enough: a resimulation
    // rebuilds entities, and a raw id would point at whatever is in that slot.
    // `vel_y` and `dropping` are the fall itself.
    registrar.rollback_component_clone_entity_ref::<crate::encounter_script::FallingHazard>(
        OWNER,
        "encounter.falling_hazard",
        |hazard| hazard.target,
    );
    registrar.rollback_map_entities::<crate::encounter_script::FallingHazard>(
        OWNER,
        "map.falling_hazard",
    );

    // The latch and its message must both be registered.
    // `release_payloads_on_death` emits `PayloadReleased` and then removes this
    // marker, so the marker's absence stops a second emission. The message is
    // cleared on rollback so a resimulation can emit it again, which needs the
    // marker restored too. Otherwise a rewind across the kill frame loses the
    // release.
    registrar.rollback_component_clone::<crate::ReleaseOnDeath>(OWNER, "encounter.release_on_death");
    registrar.clear_message_on_rollback::<crate::PayloadReleased>(
        OWNER,
        "message.payload_released",
    );
    // Phase transition is a same-frame simulation handshake. A stale reader
    // cursor would replay presentation/gameplay feedback from an abandoned branch.
    registrar.clear_message_on_rollback::<crate::BossPhaseChanged>(
        OWNER,
        "message.boss_phase_changed",
    );
}
