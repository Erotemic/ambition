//! Canonical live session-world surface.
//!
//! One exact [`SessionRoot`] entity owns the live world components for a
//! gameplay activation. Consumers read and mutate those components directly
//! through [`SessionWorldRef`] and [`SessionWorldMut`]. At frontend routes the
//! root does not exist, so gameplay-world access is structurally unavailable.
//! No process-resident projection or synchronization bridge exists.

pub use ambition_platformer2d_shared_tangle::{
    lifecycle::{
        AuthoredOccurrences, CustodyBaseline, DurableRestoreSet, OccurrenceBaseline,
        OccurrenceWhereabouts, SaveRestored,
    },
    construction::SpawnOrigin,
};
pub use ambition_persistence::quest::QuestAdvanceRequested;
pub use ambition_game_shell::{
    FrontendOwnedEntity, FrontendPresentationKind, shell_action_edges,
    ActiveGameplaySession, MinimalShellPlugins, ShellCommand, ShellExperienceId,
    ShellHostConfiguration, ShellHostSpec, ShellLauncherCommand, ShellRouteCatalog,
    ShellRouteSpec, ShellRouter, shell_scope_is_on_screen_or_routing,
};
pub use ambition_game_shell::{ShellLauncherPresentation, ShellLauncherState};
#[cfg(feature = "basic_shell_presentation")]
pub use ambition_game_shell::{BasicShellUiRoot, ShellPauseMenuPlugin};
pub use ambition_load::{AmbitionLoadPlugin, LoadCoordinator};
pub use ambition_platformer2d_construction::mechanics::SessionMechanics;
pub use ambition_platformer2d_shared_tangle::{binding::BindingLedger, construction::RootScope};

/// ⭐ THE DURABLE STATE A SESSION RESUMES FROM is a SESSION concept, not a
/// crate-shaped `persistence::` path. The sim harness can boot a session with a
/// save file already loaded — the shape the shipped binary has, where
/// `load_save_at_startup` puts the bytes in the world before anything is built —
/// and it should be able to say so without naming an implementation crate. This
/// is the SDK gap `sim-harness-names-only-the-public-sdk` predicts by name.
///
/// ⛔ GATED, because `ambition_persistence` is an OPTIONAL capability of this
/// facade and an ungated `pub use` of an optional crate is a compile error for
/// any game that did not ask for it. `minimal_game` is the fixture that says so.
pub use ambition_persistence::save::AmbitionGameSave;
pub use ambition_persistence::save_data::AmbitionGameSaveData;
pub use ambition_platformer2d_runtime::{
    ContentDiagnostic, ContentEpoch, ContentFingerprint, ContentFingerprintSchemaVersion,
    PeerContentIdentity, PlatformerSessionCatalogs, PlatformerSessionWorld, PreparedContent, PreparedContentIdentity, PreparedPlatformerSource,
    SnapshotSchemaFingerprint,
};
/// A level that is done leaves for its next room: ask the mode owner's
/// [`Departure`]; the engine's [`DepartureSet`] carries it out, and
/// [`DepartureOutcomeSet`] reports how the trip ended ([`Departure::ended`]).
pub use ambition_platformer2d_runtime::room_departure::{DepartureOutcomeSet, DepartureSet};
pub use ambition_platformer2d_shared_tangle::lifecycle::{
    Arrival, Departure, DepartureState, Destination, ModeVisit, TripEnd,
};
pub use ambition_platformer2d_shared_tangle::lifecycle::{
    insert_session_world_component, session_world_component, session_world_component_mut,
    session_world_entity, session_world_exists, settle_until_controlled_subject,
    settle_until_session_world, SessionRoot, SessionWorldMut, SessionWorldRef,
    SESSION_SETTLE_FRAMES,
};
/// The live room's own root: its geometry and identity, beside the session
/// root rather than on it (OW1 cut 3).
pub use ambition_platformer2d_shared_tangle::lifecycle::{
    insert_live_room_component, sole_live_room_component, sole_live_room_component_mut,
    activation_room_root, object_scope_room, sole_live_room_entity, spawn_live_room,
    InRoomInstance, LiveRoomInstance, LiveRoomOf, LiveRooms, RoomFreeze, RoomInstanceRoot, SoleLiveRoom,
};
/// Entities and visuals that leave with a session.
pub use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, PlayerVisual, PresentationOf, RoomVisual, SessionCommands, SessionScopeActivated,
    SessionScopeId, SessionScopeSet, SessionScopedEntity, SessionSpawnScope, SpawnSessionScopedExt, SpawnedThisAttempt,
};
/// The primary seat's live room: what one developer control serves while two
/// rooms are live, and the music's tie-break (Q150).
pub use ambition_platformer2d_shared_tangle::body::PrimaryLiveRoom;

/// The initial body and its authored resource and ability inputs.
pub use ambition_platformer2d_session::initial_body::{
    HomeBodyResources, InitialBodyPolicy, StartingCharacter,
};
pub use ambition_platformer2d_actor::avatar::HomeBodyAbilities;

/// Session lifecycle operations and their domain installers.
pub use ambition_platformer2d_session::{initial_body, checkpoint, death, durable_horizon, join, leave, participants, party_travel, lifecycle_commit, match_activation, reset, rooms, setup, MatchLifecyclePlugin};
