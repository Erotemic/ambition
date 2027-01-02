//! Lifecycle vocabulary for reusable platformer entities.
//!
//! Scope markers define teardown boundaries (room, mode, round, session);
//! residency describes which room currently owns an entity;
//! [`AuthoredOccurrences`] records durable whereabouts needed for reconstruction.
//! New spawn sites should prefer the scoped spawn helpers over inserting marker
//! components directly. Entities with no scope marker survive all scope sweeps.

mod cleanup;
mod continuity;
mod custody_horizon;
mod departure;
mod durable_horizon;
pub mod horizon;
mod markers;
mod mode_visit;
mod reset_slots;
mod room_instance;
mod object_occurrence;
mod object_refs;
mod authored_objects;
pub use authored_objects::{AuthoredObjectIndex, AuthoredLookupError};
mod object_scope;
pub use object_scope::{owned_object_state_id, ObjectScopeOwner, object_scope_room, room_scope_members, include_owned_object_state};
pub use object_refs::{LiveObjects, ObjectIndex, ObjectLookupError, object_reference, resolve_object};
mod menu_pause;
pub use menu_pause::{IslandMenuPause, LocalMenuPauseVotes, MenuPauseHold, MenuPauseRoster, MenuPauseRosterPublished, NetworkMenuPause};
mod mint_recipes;
mod participant_leave;
pub use participant_leave::{LeavingBodies, ParticipantLeavePrepare, StagedLeaveEffect, prepare_participant_leave};
pub use mint_recipes::{MintedItemBaseline, MintedItemDescription, RetainedMintRecipes};
mod restore_pin;
pub use restore_pin::{CheckpointDomainPin, DomainRestoreInputs, PinnedDomainInputs, RestorePin, RestoreUnderPin};
mod room_pace;
mod scene_hold;
pub use scene_hold::{scene_hold_probe, SceneHold};
mod scene_presentation;
pub use scene_presentation::{SceneCamera, SceneLine, ScenePresentation};
mod room_retirement;
pub use room_retirement::{RetiringResidents, RoomRetirement};
pub use room_pace::{
    AdmittedRoomPaces, RoomFreeze, RoomHolds, RoomPace, RoomPaceTarget, admit_room_pace, effective_room_pace, effective_room_pace_target,
    rooms_keep_their_own_clocks,
};
mod held_save_writes;
pub use held_save_writes::{hold_flag_write, HeldSaveView, HeldSaveWrites, SaveBit, SaveChange, SaveWriteHold};
mod room_writes;
pub use room_writes::{
    ROOM_REWIND_HORIZON_TICKS, RoomWrite, RoomWriteRetractors, SavedRoomStores, SavedStore, register_room_store,
    register_room_write_log, restore_room_stores, save_room_stores, register_room_write_retractor,
    retract_room_writes, take_beyond_the_horizon, take_rewound, take_rewound_superseded,
};
mod round;
mod session;
mod session_messages;
mod session_mirror;
pub use session_mirror::{
    declare_session, SessionDeclarations, retirement_ends_the_live_session, the_live_session_retired,
};

pub use cleanup::despawn_scoped_entity;
pub use continuity::{
    AuthoredOccurrences, AwayFromAuthoredRoom, CustodyRestoredOnLoad, KeepsItsWhereabouts, OccurrenceBaseline,
    OccurrenceDisposition,
    OccurrenceWhereabouts, RoomOccurrenceOutlook, capture_occurrence_baseline,
    compact_ended_mints_at_checkpoint, project_custody_onto_authored_occurrences,
    restore_occurrence_baseline,
};
pub use custody_horizon::{CustodyBaseline, capture_custody_baseline, live_custody_rows};
pub use departure::{DEPARTURE_GIVE_UP_S, Departure, DepartureState, Destination, TripEnd};
pub use durable_horizon::{DurableHorizonSet, DurableRestoreSet, SaveRestored};
pub use horizon::{
    CheckpointCapture, CheckpointCommitted, CheckpointEstablish, CheckpointEstablishRequested,
    CheckpointDomainApply, CheckpointRestore, CheckpointRestoreInputs, FreshRunRestore,
    LifecycleCheckpointHorizonPlugin, OccurrenceLedgerCapture, ResetToCheckpoint, RetainedPoseCapture,
    adopt_pinned_lifecycle_baselines,
};
pub use markers::{
    BodyCustodySettled, CustodyDurability, CustodyProjectedByOwner, FeatureSimEntity, InCustodyOf, LoadingZoneVisual,
    ModeScopedEntity,
    PlayerVisual, PosedBody, PresentationOf, RetiredByOwner, RoomResident, RoomRetired, RoomScopedEntity, RoomVisual,
    WorldSprite, custody_closure,
};
pub use mode_visit::{Arrival, ModeVisit};
pub use object_occurrence::{BrokenCommitted, CollectedCommitted, TakenCommitted, DefeatCommitted, ObjectOccurrence, ObjectPublished, PreparedObjectOccurrences, ensure_object_occurrence};
pub(crate) use object_occurrence::ObjectOccurrenceSequence;
pub use reset_slots::{ContentDialogueFollowupSet, ContentRoomReplayResetSet, ContentRoomResetSet};
pub use room_instance::{
    LiveRoomRules,
    ExecutionScope, ExecutionScopes, InRoomInstance, LiveBodies,
    LiveBodyId, LiveRoomInstance,
    LiveRoomOf, LiveRooms, RoomInstanceRoot, SoleLiveRoom, TransactionRooms, activation_room_root,
    insert_live_room_component, live_room_of, live_room_root, live_room_root_for, sole_live_room_component,
    sole_live_room_component_mut, sole_live_room_entity, spawn_live_room,
};
pub use round::{
    ActiveRoundScope, RoundScopeId, RoundScopePlugin,
    RoundScopeSet, RoundScopedEntity, RoundSpawnScope,
    despawn_departed_round_entities,
};
pub use session::{
    ActiveSessionScope, CandidateSessionRoot, InitialGameplayReadiness, LiveSessionScope,
    SESSION_SETTLE_FRAMES, SessionCommands, SessionGatedSimulation, SessionRoot, SessionRootQuery,
    SessionScopeActivated, SessionScopeId, SessionScopePlugin, SessionScopeRetired,
    SessionScopeSet, SessionScopedEntity, SessionSpawnScope, SessionSpawnVisibility,
    SessionWorldMut, SessionWorldRef, SpawnSessionScopedExt, despawn_retired_session_entities, insert_session_world_component, live_session_scope,
    require_on_session_root,
    session_root_for_scope, session_root_owned_by, session_world_component, session_world_component_mut,
    session_world_component_mut_at,
    session_world_entity,
    session_world_exists, settle_until_controlled_subject, settle_until_session_world,
    simulation_authorized,
};
pub use session_messages::{
    SessionMessageChannels, clear_channels_for_a_rewind, clear_message_at_session_activation,
    register_room_replay_message,
    keep_message_across_session_activation,
};

mod session_time;
pub use session_time::{GameplayElapsedAdvanced, SessionElapsedPlugin};

mod attempt;
pub use attempt::SpawnedThisAttempt;

pub use room_writes::{
    SimulationIsland, SimulationIslands, WorldCommitAuthority, simulation_island, shares_simulation_island, DirectCrossingCuts, RoomReplay, RoomReplayRefusals, begin_room_replay, end_room_replay, with_room_replay, register_room_replay_refusal, room_replay_refusal, RoomReplayViews, register_room_replay_view, present_room_replay_views,
};
