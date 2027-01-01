//! Authored room data and live world geometry.
//!
//! This crate owns the room graph, authored placement records, room metadata,
//! moving-platform simulation, and the composited [`collision`] world every sweep and
//! raycast reads. Backend adapters such as LDtk convert into these types;
//! simulation crates interpret them through explicit lowering seams.

pub mod cabins;
pub mod collision;
pub mod creation;
pub mod debug_label;
pub mod light_source;
pub mod sound_source;
pub mod geometry_observers;
pub mod navigation;
pub mod object_templates;
pub mod placements;
pub mod platforms;
pub mod rest_points;
pub mod ron_room;
pub mod rooms;
mod snapshot_impls;
pub mod world_manifest;

pub use debug_label::{DebugLabel, DebugLabelKind};

/// Domain prelude for authored room data, including the geometry vocabulary
/// needed to describe room solids.
pub mod prelude {
    pub use crate::rooms::{RoomMetadata, RoomSpec};
    pub use ambition_platformer2d_core::{Block, RoomGeometry, Vec2};

    /// Authored world IR, renamed to avoid colliding with `bevy::prelude::World`.
    pub use ambition_platformer2d_core::World as AuthoredWorld;
}

// The world-IR dependency-purity ratchet moved to the workspace-policy package
// (repository structure, not a crate-local behavioral invariant):
// `engine.world-ir-dependency-allowlist` in
// `tests/ambition_workspace_policy/policies/engine.toml`.

pub mod authored_room_commands;

pub mod gated_lock_walls;
pub mod mechanism_doors;

mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct WorldDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for WorldDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
        rooms::register_gate_portal_rollback_state(registrar);
        rooms::register_gate_network_rollback_state(registrar);
        rooms::register_door_lock_rollback_state(registrar);
    }
    /// A gate portal of a session that followed another was `On` from tick 0
    /// while a fresh host's was `Opening` until tick 40: the phases start
    /// where a fresh host's do.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<rooms::GatePortalPhases>()
            .reset_with_each_session::<platforms::timetable::TrainsSeen>()
            .reset_with_each_session::<rooms::GateNetworkState>()
            .reset_with_each_session::<rooms::DoorLockPhases>();
    }
}

pub mod area_cards;
pub mod scoped_rules;
pub mod governing_rules;
pub mod game_look;
pub mod panels;
pub mod portal_rules;
pub mod looks;
pub mod ui_theme;
