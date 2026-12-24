//! The points of a tick that another domain can order against.

use bevy::prelude::SystemSet;

/// What the actor kernel has done to the bodies when the set is over. A domain
/// that lives on top of the kernel orders against these facts and not against
/// the system that makes one true.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyStep {
    /// Each errand visit that arrived this tick is settled.
    VisitsSettled,
    /// Each traveler has the next leg of its journey.
    JourneysDriven,
    /// Each body that leaves has gone to its zone.
    BodiesLeave,
    /// Each stimulus of this tick (a blow, a challenge) has its grudge.
    HarmTaken,
    /// Each ally that saw the harm has joined the fight.
    AlliesRally,
    /// A resident says an idle line.
    IdleBarks,
}
