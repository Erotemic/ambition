//! Data-driven sandbox room-set and loading-zone graph.
//!
//! Rooms are runtime graph nodes built from LDtk-authored runtime data. This module owns
//! transition graph assembly and arrival validation, while LDtk owns sandbox world authoring.

#![allow(unused_imports)]
use ambition_platformer2d_core as ae;

// `RoomTransitionApplication::apply` is the live commit and says the same things in the same
// order. It surfaced while unifying room RESIDENCY: it carried its own `With<RoomScopedEntity>`
// roster parameter, so it was a second place the "a carried object is not a resident" rule
// would have had to be applied, and a dead one. A fork you cannot reach is still a fork that
// lies about how many commits this engine has.
mod reconstitution;
pub mod exit;
pub mod gate_network;
pub mod passage;
pub mod residency;
mod systems;
mod travel;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod party_tests;
#[cfg(test)]
mod zone_wall_tests;

// ⛔ NO GLOB FORWARD OF `ambition_platformer2d_world::rooms`. Callers name that
// crate: a forward here would let this crate's own coupling census count the
// world crate as monolith coupling, which is what it did until 2026-08-26.
// What this module re-exports below is what it OWNS.
pub use travel::{
    admit_room_travel, settle_travel_outcomes, RoomTravelRequested, TravelOutcome, TravelOutcomes, TravelRefusal,
    TravelTicket, TRAVEL_RECEIPTS_KEPT, TRAVEL_RECEIPT_TICKS, TRAVEL_WAIT_TICKS,
};
pub use reconstitution::retire_the_previous_attempt;
pub use residency::{room_transfer_plan, RoomTransferPlan, rooms_released_by_transfer, claims_on, live_room_claims, live_room_claims_in, RoomClaim};
pub use systems::{
    contribute_loading_zone_walls, contribute_party_exit_barriers, party_exit_walls, detect_room_transition_system, tick_door_lock_phases_system, tick_portal_phases_system,
};

#[cfg(test)]
mod rooms_unit_tests {
    use super::*;
    use ambition_platformer2d_world::rooms::*;

    fn zone(activation: LoadingZoneActivation) -> LoadingZone {
        LoadingZone { presentation: Default::default(),
            id: "z".into(),
            name: "Zone".into(),
            activation,
            aabb: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(16.0, 16.0)),
        }
    }

    #[test]
    fn loading_zone_readiness_follows_the_interact_binding_rule() {
        // EdgeExit / Walk fire on contact; a Door requires Interact, so
        // a plain step (or single-press Up) onto a door does NOT trigger.
        assert!(zone(LoadingZoneActivation::EdgeExit).is_ready(false));
        assert!(zone(LoadingZoneActivation::Walk).is_ready(false));
        assert!(!zone(LoadingZoneActivation::Door).is_ready(false));
        assert!(zone(LoadingZoneActivation::Door).is_ready(true));
    }
}
