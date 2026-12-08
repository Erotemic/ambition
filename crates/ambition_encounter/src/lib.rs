//! Generic encounter orchestration: the ONE lifecycle authority, command
//! ingress, objectives, participants, timeline, and wave policy.
//!
//! An encounter is orchestration, not an actor type. Every encounter entity —
//! wave arena, boss wrap, signal-driven puzzle — carries the same generic
//! [`EncounterLifecycle`] driven by [`EncounterCommand`]s and completed/failed
//! by its [`EncounterObjective`] (E8/E9). Host crates adapt it to LDtk, ECS
//! spawning, banners, save/quest plumbing, and renderer/audio side effects.

pub mod authored_commands;
#[cfg(feature = "content_pack")]
pub mod content_schema;
pub mod entity;
pub mod events;
pub mod lifecycle;
pub mod music;
pub mod objective;
pub mod occurrence;
pub mod participants;
pub mod registry;
pub mod rewards;
mod snapshot_impls;
pub mod spec;
pub mod staging;
pub mod timeline;
pub mod waves;

pub use entity::Encounter;
pub use events::{EncounterEvent, EncounterEventMsg, EncounterRelease, EncounterReleaseReason};
pub use lifecycle::{
    reduce_encounter_lifecycles, EncounterCommand, EncounterCommandKind, EncounterLifecycle,
    EncounterLifecycleSet, EncounterPhase,
};
pub use music::{EncounterMusicRequest, MusicClaimTier, MusicOccurrence, MusicRequestCandidate, MusicSource};
pub use objective::{objective_met, EncounterObjective, Objective};
pub use participants::{
    EncounterCleanupPolicy, EncounterParticipant, EncounterParticipants, EncounterRole, Ownership,
    SpawnedCleanup,
};
pub use registry::EncounterRegistryPlugin;
pub use rewards::{
    encounter_chest_feature_id, encounter_id_from_chest_feature_id, encounter_reward_chest_pos,
    encounter_reward_looted_flag,
};
pub use spec::{
    authored_encounter_waves, install_encounter_waves, EncounterMobSpec, EncounterSpec,
    EncounterWaveBook, EncounterWaveSpec, LockWallSpec,
};
pub use staging::{EncounterCameraZoom, EncounterLockWall, EncounterTrack};
pub use timeline::{
    EncounterBeat, EncounterEffect, EncounterGate, EncounterPlace, EncounterScript,
    EncounterScriptError, EncounterTrigger,
};
pub use waves::{
    active_encounter_camera_zoom, encounter_room_zooms, EncounterRun, EncounterWaves, ENCOUNTER_INTER_WAVE_DELAY_SECONDS,
    WAVES_EXHAUSTED_SIGNAL,
};

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct EncounterDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for EncounterDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}
