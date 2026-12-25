//! Host-published boundary between confirmed and speculative simulation frames.
//!
//! Irreversible observers such as persistence, audio, and presentation effects
//! use [`ConfirmedFrameBoundary`] to avoid committing speculative results. Low
//! crates can depend on this timeline fact without naming a rollback backend.
//! When the resource is absent, there is no rollback host and frames are treated
//! as confirmed.

use bevy_ecs::resource::Resource;

/// The host's view of the rollback timeline.
///
/// Published once per simulated frame by the rollback bridge, from the GGRS
/// session's own frame counters. See the module docs for why the absent case
/// means "confirm everything".
#[derive(Resource, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ConfirmedFrameBoundary {
    /// The frame the simulation just advanced. May be a prediction.
    pub current: i32,
    /// The newest frame that can never be simulated again. `-1` before any
    /// frame has been confirmed, matching GGRS's own convention.
    pub confirmed: i32,
    /// Bumped whenever the host installs a different session. Pending work
    /// stamped with an older generation belongs to a timeline that no longer
    /// exists and must be discarded rather than released.
    pub session: u64,
}

impl ConfirmedFrameBoundary {
    /// True when `frame` can never be simulated again.
    pub const fn is_confirmed(&self, frame: i32) -> bool {
        frame <= self.confirmed
    }

    /// True when the live world state itself is confirmed — nothing is
    /// currently predicted, so reading the world is reading settled truth.
    ///
    /// This is the condition persistence needs: a save file written while
    /// `current` is ahead of `confirmed` records a guess.
    pub const fn fully_confirmed(&self) -> bool {
        self.confirmed >= self.current
    }
}

/// Ordering boundary: [`ConfirmedFrameBoundary`] holds THIS pass's frame.
///
/// ⛔⛤ **A READER AND THE PUBLISHER HAD NO EDGE, AND CONFLICTING RESOURCE
/// ACCESS IS NOT AN ORDER — FOUND BY REVIEW 2026-09-21.** The GGRS bridge
/// publishes `current` / `confirmed` in a system ordered only
/// `.before(CoreSimulation)`;
/// `reconcile_authored_verdicts_with_the_timeline` read them ordered only
/// `.before(GameplaySimulationRoot)`. `CoreSimulation` is NESTED in
/// `GameplaySimulationRoot`, so the reader's edge does not reach the writer
/// and Bevy was free to run them either way — it serialises them because they
/// touch one resource, which decides nothing about which goes first.
///
/// Reading it early is not a missing update, it is the PREVIOUS pass's frame:
/// the reconciliation clears the batch belonging to frame N while the
/// simulation is about to record frame N+1, so every frame's verdicts were
/// deleted one pass after they were recorded and a 256-entry history ring
/// could never hold more than the current frame.
///
/// ⚠ **AN EMPTY SET IN A COMPOSITION WITH NO ROLLBACK HOST, DELIBERATELY** —
/// the same shape as `BodyCustodySettled`. `.after(ConfirmedFrameBoundaryPublished)`
/// is then a no-op rather than a missing dependency, which is what lets a
/// fixed-tick game order against a fact only a rollback backend produces.
/// ⛔ It lives here, beside the resource, because the reader is in the runtime
/// and the writer is in the GGRS bridge: a set either of them owned would make
/// the other depend on a backend it must not name.
#[derive(bevy_ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConfirmedFrameBoundaryPublished;

/// Run condition: the world holds no predicted state right now.
///
/// Absent resource → no rollback host → always true. Use for irreversible
/// host-side writes (disk, network) that must never record speculation.
pub fn world_state_is_confirmed(
    boundary: Option<bevy_ecs::system::Res<ConfirmedFrameBoundary>>,
) -> bool {
    boundary.is_none_or(|boundary| boundary.fully_confirmed())
}

/// Each room's own confirmed frame, on a host whose rooms rewind alone
/// (ISL-3b/CW4).
///
/// [`ConfirmedFrameBoundary`] is the least confirmed frame of every guest, so
/// a late guest in one room holds back an operation from another room that
/// its inputs can never rewind. A room's own frame is final once no input
/// that can still arrive can make the host replay that room: every guest
/// seat that drove a body there at a tick not yet confirmed has confirmed
/// it. A seat that has left the room still holds back the room's prefix it
/// drove. Published beside the boundary, for the rooms the host knows; a
/// room it does not name falls back to the boundary ([`Self::is_confirmed_in`]).
/// Absent with one rollback authority, where the boundary is the answer.
#[derive(Resource, Clone, Debug, Default, Eq, PartialEq)]
pub struct RoomConfirmations {
    /// The frame the boundary was published for.
    pub current: i32,
    /// `(room ordinal, confirmed frame)`, sorted by room.
    rooms: Vec<(u32, i32)>,
}

impl RoomConfirmations {
    pub fn new(current: i32, mut rooms: Vec<(u32, i32)>) -> Self {
        rooms.sort_unstable();
        rooms.dedup_by_key(|(room, _)| *room);
        Self { current, rooms }
    }

    /// The confirmed frame of `room`, when the host names it.
    pub fn confirmed_in(&self, room: u32) -> Option<i32> {
        self.rooms.binary_search_by_key(&room, |(at, _)| *at).ok().map(|at| self.rooms[at].1)
    }

    /// True when `frame` of `room` can never be simulated again: by the
    /// room's own frame where the host names it, else by `boundary`. A table
    /// published for another frame than the boundary is stale and is not
    /// read. With neither, there is no rollback host, and every frame is
    /// final.
    pub fn is_confirmed_in(
        scoped: Option<&Self>,
        boundary: Option<&ConfirmedFrameBoundary>,
        room: u32,
        frame: i32,
    ) -> bool {
        let scoped = scoped.filter(|scoped| boundary.is_none_or(|boundary| boundary.current == scoped.current));
        match scoped.and_then(|scoped| scoped.confirmed_in(room)) {
            Some(confirmed) => frame <= confirmed,
            None => boundary.is_none_or(|boundary| boundary.is_confirmed(frame)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A named room answers by its own frame; a room the host does not name
    /// answers by the boundary, so an unknown scope is never more final than
    /// the whole world.
    #[test]
    fn a_named_room_answers_by_its_own_frame_and_an_unnamed_one_by_the_boundary() {
        let boundary = ConfirmedFrameBoundary { current: 20, confirmed: 10, session: 0 };
        let rooms = RoomConfirmations::new(20, vec![(2, 19), (1, 12)]);
        assert!(RoomConfirmations::is_confirmed_in(Some(&rooms), Some(&boundary), 2, 19));
        assert!(!RoomConfirmations::is_confirmed_in(Some(&rooms), Some(&boundary), 1, 13));
        assert!(!RoomConfirmations::is_confirmed_in(Some(&rooms), Some(&boundary), 3, 11), "an unnamed room was more final than the boundary");
        assert!(RoomConfirmations::is_confirmed_in(None, None, 3, 99), "no rollback host confirms everything");
        let stale = RoomConfirmations::new(19, vec![(2, 18)]);
        assert!(!RoomConfirmations::is_confirmed_in(Some(&stale), Some(&boundary), 2, 18), "a stale table was read");
    }

    #[test]
    fn a_frame_at_or_below_the_line_is_confirmed() {
        let boundary = ConfirmedFrameBoundary {
            current: 9,
            confirmed: 5,
            session: 0,
        };
        assert!(boundary.is_confirmed(4));
        assert!(
            boundary.is_confirmed(5),
            "the boundary frame itself is settled"
        );
        assert!(!boundary.is_confirmed(6));
        assert!(!boundary.is_confirmed(9), "the live frame is still a guess");
    }

    /// GGRS reports -1 before anything is confirmed. Frame 0 must not slip
    /// through on an off-by-one.
    #[test]
    fn nothing_is_confirmed_before_the_first_confirmation() {
        let boundary = ConfirmedFrameBoundary {
            current: 0,
            confirmed: -1,
            session: 0,
        };
        assert!(!boundary.is_confirmed(0));
        assert!(!boundary.fully_confirmed());
    }

    #[test]
    fn the_world_is_confirmed_only_when_nothing_is_predicted() {
        let caught_up = ConfirmedFrameBoundary {
            current: 7,
            confirmed: 7,
            session: 0,
        };
        assert!(caught_up.fully_confirmed());

        let predicting = ConfirmedFrameBoundary {
            current: 8,
            confirmed: 7,
            session: 0,
        };
        assert!(!predicting.fully_confirmed());
    }

    /// The whole point of the absent case: a fixed-tick game must be
    /// unaffected by this type existing.
    #[test]
    fn no_rollback_host_confirms_everything() {
        assert!(world_state_is_confirmed(None));
    }
}
