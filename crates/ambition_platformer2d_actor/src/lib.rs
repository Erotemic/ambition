//! The body, control, and action kernel.
//!
//! Domain owners supply construction, sessions, items, and world policy.
//! This crate executes accepted control on live bodies. Runtime composes
//! domain schedules and rollback declarations.

// External API surface — bins, tests, and Android/wasm entry points reach
// into these modules. Everything else stays `pub(crate)` so the compiler
// can tell us what's actually depended on from outside.
/// Body integration and capabilities for controlled bodies.
pub mod avatar;
pub mod brain_tick;
#[cfg(feature = "causal")]
pub mod causal;
#[cfg(test)]
mod character_roster;
/// The local control seam: device frame -> slot -> the body carrying that slot's
/// player brain. See `control/mod.rs`.
pub mod control;

pub mod abilities;
pub mod body_custody;
pub mod body_mode;
#[cfg(test)]
mod character_integration_tests;
pub mod character_projection;
#[cfg(test)]
pub mod enemy_projectile;
/// The `ParticipantId` ↔ `PlayerSlot` correspondence, in one place, so the
/// eventual split of "a person" from "a seat" is localized.
pub mod participant_seat;

pub mod body;

#[cfg(test)]
mod clock_discipline_tests;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct ActorDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for ActorDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// Possession holds the bodies of one session, which the next one never
    /// has; and a new session's lives start from the book, not from the last
    /// session's ledger.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<control::possession::PossessionState>()
            .reset_with_each_session::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
            .reset_with_each_session::<body::life::LifeLedger>()
            .reset_with_each_session::<body::witnesses::ResidentWitnesses>()
            .reset_with_each_session::<body::journey::Journeys>()
            .reset_with_each_session::<body::condition::OccurrenceConditions>();
    }
}
