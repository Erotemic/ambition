//! Session construction, admitted lifecycle operations, restoration, and retirement.

pub mod checkpoint;
#[cfg(test)]
mod data;
/// The death interlude and the roster question that decides a level reset
/// (ADR 0033).
pub mod death;
/// The DURABLE save horizon: occurrence whereabouts, custody and runtime-minted
/// descriptions on disk, and the load that resumes from them.
pub mod durable_horizon;
pub mod fact_horizon;
/// A second seat joins the session (Q153 default).
pub mod join;
pub mod leave;
pub mod participants;
pub mod party_travel;
pub mod lifecycle_commit;
pub mod room_preparation;
pub mod reset;
pub mod setup;


pub mod rooms;
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct GameplaySessionDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for GameplaySessionDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// `PendingLifecycleCommit` keeps the EARLIEST intent, so a retired
    /// session's residue would refuse the next session's first one. The
    /// restored-save latch is per session: the next one restores into its
    /// fresh world. `PendingAuthoredCheckpoint` waits for play, so a quit in
    /// the talk that asked would move the next session's checkpoint to its
    /// spawn point.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<lifecycle_commit::PendingLifecycleCommit>()
            .reset_with_each_session::<rooms::TravelOutcomes>()
            .reset_with_each_session::<checkpoint::PendingAuthoredCheckpoint>()
            .reset_with_each_session::<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>();
    }
}
#[cfg(test)]
mod item_schedule_tests;

pub mod match_activation;
mod match_lifecycle;
pub use match_lifecycle::MatchLifecyclePlugin;

pub mod initial_body;
