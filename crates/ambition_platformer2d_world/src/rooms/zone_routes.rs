//! Live zone routes: a zone whose far side is the state of a mechanism, not
//! its room's authored exit. A lift's doors open at the floor where its cabin
//! stands, and stay shut while it moves.
//!
//! The owner of a mechanism states the routes of the zones it owns on each
//! simulation step, from its own rollback-registered state, before the
//! crossing detector reads them (`ZoneRouteSet::State`). A stated route takes
//! the place of the zone's authored exit. A room definition stays a function
//! of its address: the route is never written into it.
//!
//! [`ZoneRoute::Closed`] refuses the crossing. The detector tells the owner of
//! a press on a closed door ([`ZoneRouteRefused`]) and spends the press, so
//! one press has one answer (a lift is called, or says it is moving).

use std::collections::BTreeMap;

use bevy_ecs::prelude::{Entity, Message, Resource, SystemSet};

/// Where a zone leads now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneRoute {
    /// Through to the zone `zone` of the room at `room` (an id or an address).
    To { room: String, zone: String },
    /// Shut: no crossing.
    Closed,
}

/// The live routes of each owner, keyed by `(room id or address, zone id)`.
///
/// Derived state: each owner states its routes again on every step from its
/// own registered state, so a rewind restates them.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ZoneRoutes {
    routes: BTreeMap<(String, String), (&'static str, ZoneRoute)>,
}

impl ZoneRoutes {
    /// No routes: a composition with no owner of a mechanism's zones.
    pub const NONE: Self = Self { routes: BTreeMap::new() };

    /// Replace every route of `owner` with `routes`.
    pub fn restate(&mut self, owner: &'static str, routes: impl IntoIterator<Item = ((String, String), ZoneRoute)>) {
        self.routes.retain(|_, (by, _)| *by != owner);
        for (key, route) in routes {
            if let Some((by, _)) = self.routes.get(&key) {
                debug_assert_eq!(*by, owner, "two owners state a route for {key:?}");
            }
            self.routes.insert(key, (owner, route));
        }
    }

    /// The live route of the zone `zone` of the room `room`, if an owner
    /// states one.
    pub fn route(&self, room: &str, zone: &str) -> Option<&ZoneRoute> {
        self.routes.get(&(room.to_string(), zone.to_string())).map(|(_, route)| route)
    }

    /// Whether an owner states the zone shut now.
    pub fn is_closed(&self, room: &str, zone: &str) -> bool {
        matches!(self.route(room, zone), Some(ZoneRoute::Closed))
    }
}

/// No routes, for a reader whose composition has no [`ZoneRoutes`].
pub static NO_ZONE_ROUTES: ZoneRoutes = ZoneRoutes::NONE;

/// A body pressed to go through a door whose live route is closed. The press
/// is spent; the zone's owner answers it.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct ZoneRouteRefused {
    /// The room (id or address) and the zone.
    pub room: String,
    pub zone: String,
    pub body: Entity,
}

/// Where owners state their routes: each step, before the crossing detector.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ZoneRouteSet {
    State,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_restates_only_its_own_routes() {
        let mut routes = ZoneRoutes::default();
        let key = |zone: &str| ("room".to_string(), zone.to_string());
        routes.restate("lift", [(key("doors"), ZoneRoute::Closed)]);
        routes.restate("gate", [(key("ring"), ZoneRoute::To { room: "far".into(), zone: "ring".into() })]);
        assert!(routes.is_closed("room", "doors"));
        routes.restate("lift", [(key("doors"), ZoneRoute::To { room: "hall".into(), zone: "lift".into() })]);
        assert!(!routes.is_closed("room", "doors"));
        assert!(routes.route("room", "ring").is_some(), "another owner's route stays");
        routes.restate("lift", []);
        assert_eq!(routes.route("room", "doors"), None, "an owner that states nothing leaves the authored exit");
    }
}
