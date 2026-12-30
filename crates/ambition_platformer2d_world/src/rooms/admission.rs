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
    /// God mode's "Bypass Door Locks" power.
    powers: Option<Res<'w, ambition_platformer2d_core::DeveloperPowers>>,
}

/// The route and its physical admission for a walking actor.
#[derive(bevy_ecs::system::SystemParam)]
pub struct JourneyRouting<'w> {
    pub admission: CrossingAdmission<'w>,
    network: Option<Res<'w, super::GateNetworkState>>,
    catalog: Option<Res<'w, super::GateNetworkCatalog>>,
}

impl JourneyRouting<'_> {
    pub fn waiting_for_ring(&self, room: &str, via: Option<&str>, destination: &str) -> bool {
        via.is_some_and(|zone| {
            self.catalog
                .as_ref()
                .and_then(|c| c.ring(zone))
                .is_some_and(|ring| ring.room == room)
                && !(self.admission.lets_through(zone) && self.link_matches(zone, destination))
        })
    }

    /// The zone where a body with its feet at `feet` leaves `from` on the way to
    /// `destination`. Walk to the departure ring first: the final link can still
    /// be shut. When more than one exit leads to the next room, the body takes
    /// the nearest one, and after `setbacks` failed legs the next one.
    pub fn next_exit(
        &self,
        rooms: &super::RoomSet,
        from: &super::LiveRoomDefinition,
        destination: &str,
        via: Option<&str>,
        feet: ambition_platformer2d_core::Vec2,
        setbacks: u8,
        trip: Option<&str>,
    ) -> Option<String> {
        let target = match via {
            Some(zone) => {
                let ring = self.catalog.as_ref()?.ring(zone)?;
                if ring.room == from.id() {
                    return Some(zone.to_owned());
                }
                ring.room.as_str()
            }
            None => destination,
        };
        let route = rooms.walking_route(
            from.catalog_index()?,
            rooms.room_index_by_id(target)?,
            &self.admission,
            // Plan the same road with a guest. Admission at the door
            // still requires the guest to unlock it.
            trip,
        )?;
        let first = route.first()?;
        if first.dial.is_some() || first.zone.starts_with(super::BYWAY_ZONE_PREFIX) {
            return Some(first.zone.clone());
        }
        let mut ways: Vec<(f32, &str)> = from
            .exits()
            .iter()
            .filter(|exit| rooms.room_index_by_id(&exit.to_room) == Some(first.to))
            .filter(|exit| !exit.zone.starts_with(super::BYWAY_ZONE_PREFIX))
            // A shut exit is on the route only when there is no open one.
            .filter(|exit| exit.zone == first.zone || self.admission.lets_through(&exit.zone))
            .filter_map(|exit| {
                let zone = from.spec().loading_zones.iter().find(|zone| zone.id == exit.zone)?;
                let nearest = feet.clamp(zone.aabb.min, zone.aabb.max);
                Some((feet.distance_squared(nearest), exit.zone.as_str()))
            })
            .collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        let zone = match ways.len() {
            0 => first.zone.as_str(),
            count => ways[usize::from(setbacks) % count].1,
        };
        Some(zone.to_owned())
    }

    /// Check the far room again at departure. A redial can change it during the walk.
    pub fn link_matches(&self, zone: &str, destination: &str) -> bool {
        self.network
            .as_ref()
            .and_then(|state| state.route_from(zone))
            .is_some_and(|link| link.far_room == destination)
    }

    pub fn crossing(
        &self,
        rooms: &super::RoomSet,
        from: &super::LiveRoomDefinition,
        zone: &str,
    ) -> Option<super::RoomTransition> {
        match self
            .network
            .as_ref()
            .and_then(|state| state.route_from(zone))
        {
            Some(link) => rooms.transition_into(from, zone, link.far_room, link.far),
            None => rooms.transition_through(from, zone),
        }
    }
}

impl CrossingAdmission<'_> {
    /// Whether a body may cross `zone_id` now: a portal must be on, and a
    /// lock open (or bypassed).
    pub fn lets_through(&self, zone_id: &str) -> bool {
        self.admits_trip(zone_id, None)
    }

    /// A trip's own access does not change the lock for other travelers.
    pub fn admits_trip(&self, zone_id: &str, unaccompanied: Option<&str>) -> bool {
        if !self.portal_lets_through(zone_id) { return false; }
        if !self.is_locked(zone_id) { return true; }
        matches!((unaccompanied, self.locks.as_ref().and_then(|locks| locks.lock(zone_id))),
            (Some(trip), Some(DoorLockKind::Key { also, .. })) if also.iter().any(|name| name == trip))
    }

    /// Whether `zone_id` is a gate portal.
    pub fn is_portal(&self, zone_id: &str) -> bool {
        self.portals
            .as_deref()
            .is_some_and(|portals| portals.is_portal(zone_id))
    }

    /// Whether `zone_id` has a lock that is not open now (and is not
    /// bypassed): the crossing is refused with a rattle, not in silence.
    pub fn is_locked(&self, zone_id: &str) -> bool {
        let Some(locks) = self.locks.as_deref() else {
            return false;
        };
        let none = DoorLockPhases::default();
        let bypass = self
            .powers
            .as_deref()
            .is_some_and(|powers| powers.open_locked_doors);
        !locks.lets_through(
            self.lock_phases.as_deref().unwrap_or(&none),
            bypass,
            zone_id,
        )
    }

    /// The lock that refuses `zone_id` now, if one does: what the press on
    /// it is offered as ("Unlock" for a key lock, "Locked" for bars).
    pub fn refusing_lock(&self, zone_id: &str) -> Option<&DoorLockKind> {
        self.is_locked(zone_id)
            .then(|| self.locks.as_deref()?.lock(zone_id))
            .flatten()
    }

    fn portal_lets_through(&self, zone_id: &str) -> bool {
        let Some(portals) = self.portals.as_deref() else {
            return true;
        };
        let none = GatePortalPhases::default();
        portals.lets_through(self.portal_phases.as_deref().unwrap_or(&none), zone_id)
    }
}
