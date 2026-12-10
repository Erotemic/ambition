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
//! [`ZoneRoute::Closed`] and [`ZoneRoute::Calls`] refuse the crossing. The detector tells the owner of
//! a press on a closed door ([`ZoneRouteRefused`]) and spends the press, so
//! one press has one answer (a lift is called, or says it is moving).

use std::collections::BTreeMap;

use bevy_ecs::prelude::{Entity, Message, Resource, SystemSet};

/// Where a zone leads now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneRoute {
    /// Through to the zone `zone` of the room at `room` (an id or an address).
    To { room: String, zone: String },
    /// Shut: no crossing, and a press waits for nothing (a lift's doors
    /// while it moves).
    Closed,
    /// Shut: no crossing, and a press calls the zone's mechanism (a landing
    /// the lift is not at). The prompt says so.
    Calls,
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
    ///
    /// A zone has one owner. A route for a zone that another owner states is
    /// refused: that owner's route stays, and the refusal names both owners
    /// and the zone, so the composition that gave a zone two mechanisms is
    /// found and fixed. The other routes are stated.
    pub fn restate(
        &mut self,
        owner: &'static str,
        routes: impl IntoIterator<Item = ((String, String), ZoneRoute)>,
    ) -> Result<(), Vec<ZoneRouteConflict>> {
        self.routes.retain(|_, (by, _)| *by != owner);
        let mut conflicts = Vec::new();
        for (key, route) in routes {
            if let Some((held_by, _)) = self.routes.get(&key) {
                conflicts.push(ZoneRouteConflict { room: key.0, zone: key.1, held_by, refused: owner });
                continue;
            }
            self.routes.insert(key, (owner, route));
        }
        if conflicts.is_empty() { Ok(()) } else { Err(conflicts) }
    }

    /// The live route of the zone `zone` of the room `room`, if an owner
    /// states one.
    pub fn route(&self, room: &str, zone: &str) -> Option<&ZoneRoute> {
        self.routes.get(&(room.to_string(), zone.to_string())).map(|(_, route)| route)
    }

    /// Whether an owner states the zone shut now.
    pub fn is_closed(&self, room: &str, zone: &str) -> bool {
        matches!(self.route(room, zone), Some(ZoneRoute::Closed | ZoneRoute::Calls))
    }
}

/// A route refused because another owner states the zone's route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneRouteConflict {
    pub room: String,
    pub zone: String,
    /// The owner whose route stays.
    pub held_by: &'static str,
    /// The owner whose route was refused.
    pub refused: &'static str,
}

impl std::fmt::Display for ZoneRouteConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "zone `{}` of room `{}` has two mechanisms: `{}` states its route, so `{}`'s route is refused. \
             Give the zone to one owner.",
            self.zone, self.room, self.held_by, self.refused,
        )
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
        routes.restate("lift", [(key("doors"), ZoneRoute::Closed)]).unwrap();
        routes.restate("gate", [(key("ring"), ZoneRoute::To { room: "far".into(), zone: "ring".into() })]).unwrap();
        assert!(routes.is_closed("room", "doors"));
        routes.restate("lift", [(key("doors"), ZoneRoute::To { room: "hall".into(), zone: "lift".into() })]).unwrap();
        assert!(!routes.is_closed("room", "doors"));
        assert!(routes.route("room", "ring").is_some(), "another owner's route stays");
        routes.restate("lift", []).unwrap();
        assert_eq!(routes.route("room", "doors"), None, "an owner that states nothing leaves the authored exit");
    }

    #[test]
    fn a_zone_has_one_owner_and_a_second_is_refused_by_name() {
        let mut routes = ZoneRoutes::default();
        let key = ("room".to_string(), "doors".to_string());
        routes.restate("lift", [(key.clone(), ZoneRoute::Closed)]).unwrap();
        let refused = routes
            .restate("gate", [(key.clone(), ZoneRoute::To { room: "far".into(), zone: "ring".into() })])
            .unwrap_err();
        assert_eq!(refused[0].held_by, "lift");
        assert_eq!(refused[0].refused, "gate");
        assert!(refused[0].to_string().contains("two mechanisms"));
        assert!(routes.is_closed("room", "doors"), "the first owner's route stays");
    }
}
