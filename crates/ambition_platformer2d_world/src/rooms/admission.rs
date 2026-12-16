//! Whether a body may cross a loading zone now: the one question a player's
//! press, a party's vote and an NPC's errand each ask before a crossing.

use bevy_ecs::prelude::Res;

use super::{DoorLockKind, DoorLockPhases, DoorLockRegistry, GatePortalPhases, GatePortalRegistry};

/// The gate portals and the door locks, read together. An app without either
/// has none of them, and lets every body through.
#[derive(bevy_ecs::system::SystemParam)]
pub struct CrossingAdmission<'w> {
    portals: Option<Res<'w, GatePortalRegistry>>,
    portal_phases: Option<Res<'w, GatePortalPhases>>,
    locks: Option<Res<'w, DoorLockRegistry>>,
    lock_phases: Option<Res<'w, DoorLockPhases>>,
    /// God mode's "open locked doors" power.
    powers: Option<Res<'w, ambition_platformer2d_core::DeveloperPowers>>,
}

impl CrossingAdmission<'_> {
    /// Whether a body may cross `zone_id` now: a portal must be on, and a
    /// lock open (or bypassed).
    pub fn lets_through(&self, zone_id: &str) -> bool {
        self.portal_lets_through(zone_id) && !self.is_locked(zone_id)
    }

    /// Whether `zone_id` is a gate portal.
    pub fn is_portal(&self, zone_id: &str) -> bool {
        self.portals.as_deref().is_some_and(|portals| portals.is_portal(zone_id))
    }

    /// Whether `zone_id` has a lock that is not open now (and is not
    /// bypassed): the crossing is refused with a rattle, not in silence.
    pub fn is_locked(&self, zone_id: &str) -> bool {
        let Some(locks) = self.locks.as_deref() else { return false };
        let none = DoorLockPhases::default();
        let bypass = self.powers.as_deref().is_some_and(|powers| powers.open_locked_doors);
        !locks.lets_through(self.lock_phases.as_deref().unwrap_or(&none), bypass, zone_id)
    }

    /// The lock that refuses `zone_id` now, if one does: what the press on
    /// it is offered as ("Unlock" for a key lock, "Locked" for bars).
    pub fn refusing_lock(&self, zone_id: &str) -> Option<&DoorLockKind> {
        self.is_locked(zone_id).then(|| self.locks.as_deref()?.lock(zone_id)).flatten()
    }

    fn portal_lets_through(&self, zone_id: &str) -> bool {
        let Some(portals) = self.portals.as_deref() else { return true };
        let none = GatePortalPhases::default();
        portals.lets_through(self.portal_phases.as_deref().unwrap_or(&none), zone_id)
    }
}
