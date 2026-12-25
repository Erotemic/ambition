//! The versus match, prepared: a roster of participants, the stage rules,
//! and the immutable plan a kernel activates without a lookup.
//!
//! Three ways to stage a cast project into one character demand
//! ([`staging`]). [`prepared::prepare_match`] answers every fallible question
//! (who is seated, what they wear, who drives them, what they may do) before
//! a body exists. [`seating`] is the rollback-safe receipt of the live match.
//! The actor kernel (`character_runtime::match_activation`) spawns the
//! bodies, binds their control, and runs the opening.
//!
//! Split from the actor kernel's `character_runtime` (D33: character
//! preparation versus actor simulation).

pub mod lifetime;
/// The `match_rules` schema: the rules of a game's matches as pack data.
#[cfg(feature = "content_pack")]
pub mod match_rules;
pub mod prepared;

#[cfg(test)]
mod prepared_policy_tests;
pub mod seating;
pub mod settlement;
mod snapshot_impls;
pub mod staging;
pub mod tally;

pub use prepared::{
    effective_abilities, prepare_match, publish_seat_terms, seat_placement, ControlAuthority,
    MatchPreparationProblems,
    MatchRules, OpeningPhase, PreparedMatch, PreparedSeat, OPENING_BEATS,
};
pub use seating::{
    match_participants, publish_match_random_context, ActiveMatch, MatchInstance, MatchScoped,
    MatchSeat,
};
pub use staging::{
    ControllerBinding, DirectStartupSpec, MatchItemSpawns, MatchParticipant,
    MatchParticipantRoster, NormalizedEffort, RoomStagingPlan, RosterProblem, RosterSeating,
    StagesCharacters,
};

pub use settlement::{the_live_match_is_settled, StocksMatchSettled, SuddenDeathEntered};
pub use tally::{MatchTally, SeatTally};
pub use lifetime::{stamp_match_object, sweep_objects_from_ended_matches};

pub mod live_match_clock;
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct MatchDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for MatchDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// Each is stamped with a match whose peer projection is the
    /// session-relative ordinal, so a stale stamp would read as the next
    /// session's first match (`match_lifecycle::reset_match_with_each_session`).
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<StocksMatchSettled>()
            .reset_with_each_session::<SuddenDeathEntered>()
            .reset_with_each_session::<MatchTally>()
            .reset_with_each_session::<live_match_clock::LiveMatchTicks>()
            .reset_with_each_session::<seating::SessionMatchOrdinal>();
    }
}
