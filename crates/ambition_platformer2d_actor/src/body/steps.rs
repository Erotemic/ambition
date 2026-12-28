//! The points of a tick that another domain can order against.

use bevy::prelude::SystemSet;

/// What the actor kernel has done to the bodies when the set is over. A domain
/// that lives on top of the kernel orders against these facts and not against
/// the system that makes one true.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyStep {
    /// Each errand visit that arrived this tick is settled.
    VisitsSettled,
    /// Each body has the offer of the nearest free seat.
    SeatsOffered,
    /// Each press on a seat is answered, and each body on one has its new time there.
    SeatsTaken,
    /// Each traveler has the next leg of its journey.
    JourneysDriven,
    /// Each body that leaves has gone to its zone.
    BodiesLeave,
    /// Each stimulus of this tick (a blow, a challenge) has its grudge.
    HarmTaken,
    /// Each ally that saw the harm has joined the fight.
    AlliesRally,
    /// Each seat, bed and task said what it makes of its body: its stance, and
    /// who holds its voice.
    RestStated,
    /// Each body turned to the one it attends to. A kind of talk claims its
    /// bodies before this.
    Attention,
    /// A resident says an idle line.
    IdleBarks,
}
