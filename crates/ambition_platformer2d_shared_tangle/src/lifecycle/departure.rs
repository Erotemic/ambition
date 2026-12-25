//! A level's request to leave its room for the next one.
//!
//! The component and its vocabulary live here, beside `spawn_mode_owner`, so
//! every mode owner is born able to leave. The runtime's
//! `room_departure::drive_departures` carries a departure out.

use bevy::prelude::*;

/// Where a departure goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// The active room's authored `next_room`, or this room again when it
    /// names none.
    NextRoom,
    /// An authored room, by id.
    Room(String),
    /// This room, from its start.
    Replay,
}

/// How long a departure keeps asking before it gives up to a replay.
///
/// The lifecycle commit waits for the frame to be confirmed and the room
/// transaction to load, so a departure spans frames. Three seconds is long
/// past any honest wait and short enough that a broken target is noticed.
pub const DEPARTURE_GIVE_UP_S: f32 = 3.0;

/// A level's request to leave its room. Every mode owner carries one (see
/// `spawn_mode_owner`); the runtime's `drive_departures` carries it out. It is
/// rollback state: whether a level has asked to leave, and for how long,
/// decides what the simulation writes.
///
/// A departure moves one body. Asked with [`Departure::leave`], it is the
/// primary player's, from the primary player's live room. Asked with
/// [`Departure::leave_with`], it is the named body's, from that body's own
/// live room, so a level that one room ends (a room root carries its own
/// departure) leaves from that room with whoever finished it.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Departure {
    pub state: DepartureState,
    /// The body the trip moves; `None` is the primary player.
    pub body: Option<crate::sim_id::SimId>,
}

/// Where a [`Departure`] is in its trip. The engine's driver advances it; a
/// game asks through [`Departure::leave`] and may read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DepartureState {
    #[default]
    Staying,
    /// Asked; resolved by the engine's driver on its next pass.
    Requested(Destination),
    /// On the way to `target`, asking for `asked` seconds.
    Leaving { target: String, asked: f32 },
    /// Replaying this room, asking for `asked` seconds. A replay request can be
    /// REFUSED (the lifecycle slot is earliest-sticky and another operation may
    /// hold it), so the intent stays here, re-asked every tick, until a replay
    /// is admitted.
    Replaying { asked: f32 },
    /// The trip just ended, and how. The driver sets it on the pass the trip
    /// ends and puts the departure back to `Staying` on its next pass, so a
    /// game reads it once, on whichever side of the driver it runs, and owes
    /// it nothing.
    Ended(TripEnd),
}

/// How a [`Departure`]'s trip ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TripEnd {
    /// The body is in the room the trip went to.
    Arrived,
    /// A replay of `room`, the room the trip left, was admitted.
    Replayed { room: Option<crate::lifecycle::LiveRoomInstance> },
    /// Nothing happened: no room took the body and no replay was admitted
    /// in time, or the body is gone.
    Stayed,
}

impl Departure {
    /// Leave for `to`. Asking again while already leaving changes nothing: the
    /// first destination stands until the trip ends.
    pub fn leave(&mut self, to: Destination) {
        if !self.is_leaving() {
            self.state = DepartureState::Requested(to);
            self.body = None;
        }
    }

    /// Leave for `to` with `body`, from `body`'s own live room. As
    /// [`Self::leave`], the first ask of a trip stands.
    pub fn leave_with(&mut self, to: Destination, body: crate::sim_id::SimId) {
        if !self.is_leaving() {
            self.state = DepartureState::Requested(to);
            self.body = Some(body);
        }
    }

    /// Whether a departure has been asked for and has not yet ended.
    pub fn is_leaving(&self) -> bool {
        !matches!(self.state, DepartureState::Staying | DepartureState::Ended(_))
    }

    /// How the trip ended, on the one pass that reports it.
    pub fn ended(&self) -> Option<TripEnd> {
        match self.state {
            DepartureState::Ended(end) => Some(end),
            _ => None,
        }
    }

    /// The room this departure is travelling to, once resolved.
    pub fn target(&self) -> Option<&str> {
        match &self.state {
            DepartureState::Leaving { target, .. } => Some(target),
            _ => None,
        }
    }

    /// A value-complete checksum of the departure, for its rollback probe.
    pub fn checksum(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = ambition_platformer2d_core::snapshot::PortableHasher::new();
        match &self.state {
            DepartureState::Staying => 0u8.hash(&mut hasher),
            DepartureState::Requested(to) => {
                1u8.hash(&mut hasher);
                format!("{to:?}").hash(&mut hasher);
            }
            DepartureState::Leaving { target, asked } => {
                2u8.hash(&mut hasher);
                target.hash(&mut hasher);
                asked.to_bits().hash(&mut hasher);
            }
            DepartureState::Replaying { asked } => {
                3u8.hash(&mut hasher);
                asked.to_bits().hash(&mut hasher);
            }
            DepartureState::Ended(end) => {
                4u8.hash(&mut hasher);
                match end {
                    TripEnd::Arrived => 0u8.hash(&mut hasher),
                    TripEnd::Replayed { room } => {
                        1u8.hash(&mut hasher);
                        room.map(|room| room.ordinal()).hash(&mut hasher);
                    }
                    TripEnd::Stayed => 2u8.hash(&mut hasher),
                }
            }
        }
        self.body.as_ref().map(|body| body.as_str()).hash(&mut hasher);
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_ask_does_not_redirect_a_departure_already_asked_for() {
        let mut departure = Departure::default();
        assert!(!departure.is_leaving());
        departure.leave(Destination::NextRoom);
        departure.leave(Destination::Room("elsewhere".into()));
        assert_eq!(
            departure.state,
            DepartureState::Requested(Destination::NextRoom),
            "the first destination stands until the trip ends"
        );
        assert!(departure.is_leaving());
    }

    #[test]
    fn the_checksum_sees_how_long_a_departure_has_asked() {
        let at = |asked: f32| Departure {
            state: DepartureState::Leaving {
                target: "next".into(),
                asked,
            },
            body: None,
        };
        assert_ne!(at(0.5).checksum(), at(0.6).checksum());
        assert_ne!(Departure::default().checksum(), at(0.0).checksum());
    }
}
