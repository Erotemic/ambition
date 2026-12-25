//! Installation of match construction and lifecycle systems.

use bevy::prelude::*;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;

/// Install match activation, elapsed time, and object retirement.
pub struct MatchLifecyclePlugin;

/// ⛔ The match identity of one session does not reach the next.
///
/// The mirrors below are stamped with a whole match and decide whether they
/// belong to the live one by comparing it, but the PEER projection of that
/// stamp is the session-relative ordinal alone, which restarts at zero every
/// session. A stale `session A / match 0` stamp beside session B's first match
/// would make two peers answer `settled(active)` differently while their
/// checksums agreed. Each returns to its default when a session activates,
/// before any provider builds it, and the mint restarts with it.
///
/// ⛔ `ActiveMatch` is REMOVED, not defaulted: it is a receipt, its peer
/// projection is `(seat count, ordinal)`, and any receipt reads as a live match
/// to `count_the_live_match_ticks`, `spawn_match_items` and settlement. A
/// default would have to invent a seat count. Absence is already a state the
/// rollback layer carries (`rollback_resource_optional_canonical_checksum`).
/// The shell route's own release of it is a different boundary: a gameplay
/// session can change without leaving the route.
pub fn reset_match_with_each_session(app: &mut App) {
    use ambition_platformer2d_shared_tangle::lifecycle::{declare_session, SessionScopeActivated, SessionScopeSet};
    declare_session::<ambition_match::MatchDomain>(app);
    app.add_systems(
        Update,
        crate::match_activation::forget_the_active_match
            .run_if(on_message::<SessionScopeActivated>)
            .in_set(SessionScopeSet::Activate),
    );
}

impl Plugin for MatchLifecyclePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        crate::participants::require_participants_on_session_root(app);
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<crate::party_travel::PartyTravel>(app);
        // A match is one contest across every seat: its clock, stocks and
        // settlement are not any one room's, so no room replays alone while
        // one is prepared or fought (ISL-2d). Versus netplay rewinds the
        // whole world instead.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_replay_refusal(app, "a match", |world| {
            world.contains_resource::<ambition_match::PreparedMatch>()
                || world.contains_resource::<ambition_match::ActiveMatch>()
        });
        app.init_resource::<ambition_match::live_match_clock::LiveMatchTicks>()
            .init_resource::<ambition_match::seating::SessionMatchOrdinal>();
        reset_match_with_each_session(app);
        app.add_systems(
                sim,
                // Before the character projection in the same phase, so a fighter seated this tick
                // wears its moveset and silhouette on the tick it appears rather than the one after
                // — the difference between a fighter that can be hit on frame one and one that is
                // briefly a bare rectangle. PREPARE, then ACTIVATE, chained on one tick. Two
                // systems rather than one because they answer different questions and only one of
                // them may fail: preparation resolves every permanent question against the
                // character authorities, and activation builds the cast from the answer without
                // consulting any authority at all. GGRS said so directly — *"sync-test checksum
                // mismatch at frames [10, 11, 12]"* — which is this repo's own "a derive's MEMO is
                // rollback state" trap: a value that GATES behaviour is not a cache.
                //
                // Activation stays here because building bodies is simulation,
                // and it replays correctly precisely because the plan it reads
                // was decided outside the window and cannot have changed.
                // Each only with its input: a plan to build, a match to release.
                (
                    crate::match_activation::restart_the_active_match
                        .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                        .run_if(resource_exists::<ambition_match::PreparedMatch>)
                        .run_if(resource_exists::<ambition_match::ActiveMatch>),
                    crate::match_activation::activate_the_prepared_match
                        .run_if(resource_exists::<ambition_match::PreparedMatch>),
                    // The ceremony's other end: the tick the hold comes off.
                    // Chained after activation so a match whose ruleset declares
                    // NO countdown still releases on the tick it is built — the
                    // behaviour every match had before ceremonies existed.
                    crate::match_activation::release_the_opening_hold.run_if(resource_exists::<ambition_match::ActiveMatch>),
                )
                    .chain()
                    // Preparation needs an ASSEMBLED content composition, and a
                    // bare engine App legitimately has none. This is a run
                    // condition rather than an `Option<Res<..>>` parameter
                    // deliberately: `engine.character-authority-is-app-local`
                    // forbids making the character authority optional, and it is
                    // right to. "Not part of this composition" and "optional
                    // here" are different claims, and only the first is true.
                    //
                    // it gates on what preparation actually REQUIRES — the
                    // catalog its `Res<CharacterCatalog>` would panic without.
                    // Until AC6 it gated on the enemy archetype roster instead: a
                    // table about hostile bodies, standing in for "content was
                    // assembled" because it happened to be assembled at the same
                    // moment. The proxy went with the ontology; the requirement
                    // was always this one.
                    .run_if(resource_exists::<
                        ambition_characters::actor::character_catalog::CharacterCatalog,
                    >)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::CharacterProjection)
                    .before(ambition_platformer2d_actor::character_projection::project_prepared_character_definitions),
            )
            .add_systems(
                sim,
                // HOW LONG THIS MATCH HAS BEEN FOUGHT, counted once for every
                // consumer. `WorldPrep` because both readers are downstream —
                // the timeout in `Combat` and the item cadence in the item
                // chain — so they see THIS tick's count rather than last
                // tick's, and neither has to state an ordering against the
                // other to agree about the number.
                //
                // ⛔ DELIBERATELY UNGATED on `gameplay_allowed`: the clock's own
                // answer to a stopped world is `sim_dt == 0`, which is the
                // condition itself rather than a schedule-level proxy for it,
                // and a gate here would be a second opinion that could disagree.
                ambition_match::live_match_clock::count_the_live_match_ticks
                    .run_if(resource_exists::<ambition_match::ActiveMatch>)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep),
            )
            .add_systems(
                sim,
                // What a match created ends with it. In `CombatSet::Trigger`,
                // the earliest combat phase, so no fighter can trip a mine that
                // an earlier match left behind.
                ambition_match::sweep_objects_from_ended_matches
                    .in_set(ambition_platformer2d_shared_tangle::schedule::CombatSet::Trigger),
            )
            .add_systems(
                Update,
                (
                    // The same requirement as the activation registration above,
                    // named the same way.
                    crate::match_activation::prepare_the_match
                        .run_if(resource_exists::<ambition_characters::actor::character_catalog::CharacterCatalog>)
                        // A match is prepared from a published roster; with none,
                        // there is nothing to prepare.
                        .run_if(resource_exists::<ambition_match::MatchParticipantRoster>),
                    // The camera's answer for a match with no local participant.
                    // In `Update` beside preparation because it is a projection
                    // FOR presentation, not simulation state.
                    crate::match_activation::declare_the_match_cast_as_the_view.run_if(
                        |active: Option<Res<ambition_match::ActiveMatch>>,
                         framed: Option<Res<ambition_platformer2d_shared_tangle::markers::FramedCast>>| {
                            active.is_some() || framed.is_some_and(|framed| !framed.0.is_empty())
                        },
                    ),
                ),
            );
    }
}

#[cfg(test)]
mod tests {
use ambition_platformer2d_shared_tangle::lifecycle::{SessionScopeActivated, SessionScopeId, SessionScopeRetired};
use bevy::prelude::*;

/// The match resources of a host, with only their session resets installed.
fn match_mirrors() -> App {
    let mut app = App::new();
    app.add_message::<SessionScopeRetired>();
    app.add_message::<SessionScopeActivated>();
    app.init_resource::<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>();
    app.init_resource::<ambition_match::StocksMatchSettled>();
    app.init_resource::<ambition_match::SuddenDeathEntered>();
    app.init_resource::<ambition_match::live_match_clock::LiveMatchTicks>();
    app.init_resource::<ambition_match::seating::SessionMatchOrdinal>();
    super::reset_match_with_each_session(&mut app);
    app
}

/// ⛔⛤ **THE PEER-CHECKSUM FALSE NEGATIVE THIS RESET EXISTS TO MAKE
/// UNSPELLABLE.** Named by the GPT architecture review of 2026-09-16.
///
/// The three match-stamped resources decide whether they belong to the live
/// match by comparing a whole `MatchInstance`, which carries the local
/// `SessionScopeId`. Their PEER projection carries only the session-relative
/// ordinal, which restarts at zero every session. So:
///
/// ```text
/// peer A   ActiveMatch = session B / match 0
///          settled     = session B / match 0, Winner(left)   settled() == true
/// peer B   ActiveMatch = session B / match 0
///          settled     = session A / match 0, Winner(left)   settled() == false
/// ```
///
/// Both stamps project to ordinal 0 and both verdicts are `Winner(left)`, so the
/// checksums AGREE while the mechanics answer differently — two peers running
/// different simulations with nothing to notice it.
///
/// ⭐ THE FIX IS NOT A LONGER CHECKSUM, IT IS AN IMPOSSIBLE ANTECEDENT. A
/// session-A stamp may not be alive when session B's first match activates, and
/// the activation edge is where that is enforced. This arm holds the antecedent
/// shut; the projections stay exactly as narrow as they are.
#[test]
fn a_match_stamp_from_the_previous_session_cannot_reach_the_next_ones_first_match() {
    use ambition_combat::stocks::MatchVerdict;
    use ambition_match::seating::ActiveMatch;

    let mut app = match_mirrors();

    // Session A's FIRST match — ordinal 0, which is the ordinal session B's
    // first match will also carry. That collision is the whole point: a stale
    // stamp from any LATER match of A would be caught by the ordinal alone.
    let session_a_match_0 = ActiveMatch::activated(2, Some(SessionScopeId(1)), Some(900), Some(0));
    app.world_mut()
        .resource_mut::<ambition_match::StocksMatchSettled>()
        .settle(&session_a_match_0, MatchVerdict::Winner("left".to_owned()));
    app.world_mut()
        .resource_mut::<ambition_match::SuddenDeathEntered>()
        .enter(&session_a_match_0);
    app.world_mut()
        .resource_mut::<ambition_match::seating::SessionMatchOrdinal>()
        .take(Some(SessionScopeId(1)));

    // Session B activates.
    app.world_mut()
        .write_message(SessionScopeActivated(SessionScopeId(2)));
    app.update();

    // Session B's first match carries ordinal 0 as well, and its stamp differs
    // from A's only in the LOCAL term — which is exactly the term no peer
    // checksum may read.
    let session_b_match_0 = ActiveMatch::activated(2, Some(SessionScopeId(2)), Some(12), Some(0));
    assert_eq!(
        session_a_match_0.instance().peer_match_digest(),
        session_b_match_0.instance().peer_match_digest(),
        "the premise of this arm is gone: the two stamps no longer project \
         identically, so it can no longer witness the false negative"
    );

    let settled = app.world().resource::<ambition_match::StocksMatchSettled>();
    assert!(
        !settled.settled(&session_b_match_0),
        "session A's verdict survived into session B and answers for a match it \
         never saw"
    );
    assert_eq!(
        *settled,
        ambition_match::StocksMatchSettled::default(),
        "session A's verdict is still latched, so a peer that cleared its own \
         answers `settled(active) == false` where this one answers `true` — and \
         both checksums say ordinal 0, Winner(left)"
    );
    assert_eq!(
        *app.world().resource::<ambition_match::SuddenDeathEntered>(),
        ambition_match::SuddenDeathEntered::default(),
        "session A's sudden-death latch survived into session B"
    );
    assert_eq!(
        app.world()
            .resource::<ambition_match::seating::SessionMatchOrdinal>()
            .parts()
            .1,
        0,
        "the mint still holds session A's count, so session B's first match is \
         not match 0 to this peer and is to the other one"
    );
}

/// A host that ended its last session on `prior_ordinal` with `seats` seats, and
/// is about to enter a new one.
///
/// The ordinal is drawn from the REAL mint rather than handed to the receipt, so
/// the fixture cannot state a count the mint would not have produced.
fn a_host_that_played(prior: SessionScopeId, prior_matches: u64, seats: usize) -> App {
    use ambition_match::seating::{ActiveMatch, SessionMatchOrdinal};

    let mut app = match_mirrors();
    let mut last = 0;
    for _ in 0..prior_matches {
        last = app
            .world_mut()
            .resource_mut::<SessionMatchOrdinal>()
            .take(Some(prior));
    }
    app.insert_resource(ActiveMatch::activated(
        seats,
        Some(prior),
        // A local wall-clock-ish stamp; the two hosts differ here by
        // construction and nothing peer-compared may read it.
        Some(900 + last),
        Some(last),
    ));
    app
}

/// The receipt's peer projection, or `None` where there is no receipt.
fn peer_receipt(app: &App) -> Option<u64> {
    app.world()
        .get_resource::<ambition_match::seating::ActiveMatch>()
        .map(ambition_match::seating::ActiveMatch::peer_stable_checksum)
}

/// ⛔⛤ **THE THREE MIRRORS WERE RESET AND THE AUTHORITY THEY MIRROR WAS NOT.**
///
/// `ActiveMatch` is rollback-registered peer state whose projection is
/// `(seat count, ordinal)` — and a PREVIOUS session wrote both. Two hosts that
/// enter the same new session after different histories therefore began it with
/// different checksummed state, which is precisely what ID-PEER forbids:
///
/// ```text
/// host A   previous session ended on match 0, 2 seats   ⇒ (2, ordinal 0)
/// host B   previous session ended on match 3, 4 seats   ⇒ (4, ordinal 3)
/// ```
///
/// ⚠ AND IT IS NOT ONLY A CHECKSUM. `count_the_live_match_ticks` treats any
/// `ActiveMatch` as a live match, `spawn_match_items` reads it for match identity
/// and random context, and settlement reads it — so before the new session's
/// first match activates, two hosts are running different simulations.
///
/// ⛔ THE SHELL ROUTE DOES NOT COVER IT: Versus and Smash register the receipt
/// for removal when the shell EXPERIENCE exits, and a gameplay `SessionScopeId`
/// can change without leaving that route. Two boundaries, and this is the one
/// that resets the mirrors.
///
/// Named by the GPT architecture review of 2026-09-16.
#[test]
fn two_hosts_with_different_prior_match_histories_enter_a_session_with_the_same_peer_state() {
    use ambition_match::seating::{ActiveMatch, SessionMatchOrdinal};

    let mut host_a = a_host_that_played(SessionScopeId(1), 1, 2);
    let mut host_b = a_host_that_played(SessionScopeId(5), 4, 4);

    // The premise: before activation these two hosts DO disagree. Without it
    // this arm would pass for two hosts that never differed.
    assert_ne!(
        peer_receipt(&host_a),
        peer_receipt(&host_b),
        "the fixture no longer builds two different prior histories, so nothing \
         below is about a host's history reaching the next session"
    );

    // One agreed new session; two different LOCAL ids for it, because a
    // `SessionScopeId` is a per-App activation count.
    host_a
        .world_mut()
        .write_message(SessionScopeActivated(SessionScopeId(7)));
    host_b
        .world_mut()
        .write_message(SessionScopeActivated(SessionScopeId(2)));
    host_a.update();
    host_b.update();

    assert!(
        host_a
            .world()
            .get_resource::<ActiveMatch>()
            .is_none(),
        "host A entered the new session still holding the receipt for a match of \
         its previous one"
    );
    assert!(
        host_b
            .world()
            .get_resource::<ActiveMatch>()
            .is_none(),
        "host B entered the new session still holding the receipt for a match of \
         its previous one"
    );
    assert_eq!(
        peer_receipt(&host_a),
        peer_receipt(&host_b),
        "the new synchronised session starts with different checksummed match \
         state on the two hosts, decided entirely by what each played before"
    );

    // And the first match of the new session is match 0 to BOTH, drawn from each
    // host's own mint rather than asserted of one shared value.
    let a_ordinal = host_a
        .world_mut()
        .resource_mut::<SessionMatchOrdinal>()
        .take(Some(SessionScopeId(7)));
    let b_ordinal = host_b
        .world_mut()
        .resource_mut::<SessionMatchOrdinal>()
        .take(Some(SessionScopeId(2)));
    let a_receipt = ActiveMatch::activated(3, Some(SessionScopeId(7)), Some(4_000), Some(a_ordinal));
    let b_receipt = ActiveMatch::activated(3, Some(SessionScopeId(2)), Some(11), Some(b_ordinal));
    assert_ne!(
        a_receipt, b_receipt,
        "the two receipts no longer differ locally, so their projections agreeing \
         says nothing about what the projection drops"
    );
    assert_eq!(
        a_receipt.peer_stable_checksum(),
        b_receipt.peer_stable_checksum(),
        "the new session's first match projects differently on the two hosts"
    );
}
}
