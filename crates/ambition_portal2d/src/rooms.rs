//! Which live room a portal is in, and the portals of each live room (OW1).
//!
//! A portal pair is two portals in ONE live room. A body meets only the
//! portals of its own live room: transit, carving and the free-body teleport
//! group the placed portals by room before they pair them, so a portal in one
//! room is not a partner of a portal in another, and a body in one room does
//! not cross a portal of another room at the same coordinates.
//!
//! The room of a portal or a body is `LiveRooms::of`: its `InRoomInstance`
//! stamp, else the sole live room. With one live room every portal and every
//! body is in it, so the groups are the old single list.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};

use crate::types::{PlacedPortal, PortalHostDepths};

/// Resolve room identity and the room's declared portal capability.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PortalRooms<'w, 's> {
    live: LiveRooms<'w, 's>,
    rules: ambition_platformer2d_world::governing_rules::RulesOf<'w, 's,
        ambition_platformer2d_shared_tangle::capability::UsedCapabilities>,
    stated: ambition_platformer2d_world::governing_rules::RulesOf<'w, 's, ambition_platformer2d_world::portal_rules::PortalRules>,
}

impl PortalRooms<'_, '_> {
    pub fn of(&self, entity: Entity) -> Option<LiveRoomInstance> { self.live.of(entity) }
    pub fn stamped(&self, entity: Entity) -> Option<LiveRoomInstance> { self.live.stamped(entity) }
    /// The sole live room, and `None` when there are none or several.
    pub fn sole(&self) -> Option<LiveRoomInstance> { self.live.sole() }

    /// The tuning in `room`: what its game states (`portal_rules`), over that
    /// of the process.
    pub fn tuning_in(&self, room: PortalRoom, process: &crate::PortalTuning) -> crate::PortalTuning {
        let mut tuning = *process;
        if let Some(stated) = self.stated.in_live_room(room) {
            let ambition_platformer2d_world::portal_rules::PortalRules { min_exit_speed, teleport_cooldown_s, emission_time_s } = *stated;
            tuning.min_exit_speed = min_exit_speed.unwrap_or(tuning.min_exit_speed);
            tuning.teleport_cooldown_s = teleport_cooldown_s.unwrap_or(tuning.teleport_cooldown_s);
            tuning.emission_time_s = emission_time_s.unwrap_or(tuning.emission_time_s);
        }
        tuning
    }

    pub fn allows(&self, entity: Entity) -> bool {
        self.allows_room(self.of(entity))
    }

    pub fn allows_room(&self, room: PortalRoom) -> bool {
        self.rules.in_live_room(room).is_none_or(|used|
            used.uses(ambition_platformer2d_shared_tangle::capability::Capability::Portals))
    }
}

/// The live room of a portal or a body. `None` is no live room that can be
/// told: with two live rooms, an unstamped entity. Such portals pair only with
/// each other, and such bodies meet only them.
pub type PortalRoom = Option<LiveRoomInstance>;

/// The placed portals of each live room, each room's list in
/// [`crate::stable_portal_order`].
#[derive(Debug, Default, Clone)]
pub struct PortalsByRoom(Vec<(PortalRoom, Vec<PlacedPortal>)>);

impl PortalsByRoom {
    /// Group `portals` by the room `live` gives each of them.
    pub fn collect<'a>(portals: impl IntoIterator<Item = (Entity, &'a PlacedPortal)>, live: &PortalRooms) -> Self {
        let mut rooms: Vec<(PortalRoom, Vec<PlacedPortal>)> = Vec::new();
        for (entity, portal) in portals {
            if !live.allows(entity) { continue; }
            let room = live.of(entity);
            match rooms.iter_mut().find(|(seen, _)| *seen == room) {
                Some((_, list)) => list.push(portal.clone()),
                None => rooms.push((room, vec![portal.clone()])),
            }
        }
        // Sort here: downstream loops take the first match, and `Query` order
        // is archetype order, which a rollback resimulation may not reproduce.
        rooms.sort_by_key(|(room, _)| *room);
        for (_, list) in &mut rooms {
            list.sort_by(crate::stable_portal_order);
        }
        Self(rooms)
    }

    /// The portals of `room`, empty when it has none.
    pub fn in_room(&self, room: PortalRoom) -> &[PlacedPortal] {
        self.0
            .iter()
            .find(|(seen, _)| *seen == room)
            .map_or(&[], |(_, list)| list.as_slice())
    }

    /// Each room and its portals, in room order.
    pub fn rooms(&self) -> impl Iterator<Item = (PortalRoom, &[PlacedPortal])> {
        self.0.iter().map(|(room, list)| (*room, list.as_slice()))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Take each room of `previous` that `keep` names and this table does
    /// not hold: the rooms a publication did not cover.
    pub fn keep_from(&mut self, previous: &Self, keep: impl Fn(PortalRoom) -> bool) {
        for (room, list) in &previous.0 {
            if keep(*room) && !self.0.iter().any(|(seen, _)| seen == room) {
                self.0.push((*room, list.clone()));
            }
        }
        self.0.sort_by_key(|(room, _)| *room);
    }
}

/// The measured host depth of each portal, by live room: two rooms can each
/// hold a portal of one channel. Written by the host adapter, read by transit
/// and the carve. A room with no entry reads an empty table, which is
/// "unmeasured" for every channel.
#[derive(Resource, Clone, Debug, Default)]
pub struct PortalHostDepthsByRoom(pub Vec<(PortalRoom, PortalHostDepths)>);

impl PortalHostDepthsByRoom {
    /// The depth table of `room`.
    pub fn in_room(&self, room: PortalRoom) -> &PortalHostDepths {
        static UNMEASURED: PortalHostDepths = PortalHostDepths(Vec::new());
        self.0
            .iter()
            .find(|(seen, _)| *seen == room)
            .map_or(&UNMEASURED, |(_, depths)| depths)
    }

    /// Record `depth` for `channel` in `room`.
    pub fn push(&mut self, room: PortalRoom, channel: crate::PortalChannel, depth: f32) {
        match self.0.iter_mut().find(|(seen, _)| *seen == room) {
            Some((_, depths)) => depths.0.push((channel, depth)),
            None => self.0.push((room, PortalHostDepths(vec![(channel, depth)]))),
        }
    }
}

#[cfg(test)]
mod tests;
