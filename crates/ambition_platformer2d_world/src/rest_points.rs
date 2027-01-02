//! Placed rest points: where a body may stop to heal and save.
//!
//! The world owns what is placed. What a rest does (the heal, the checkpoint,
//! the revival) belongs to the capability a game installs for it.

use ambition_platformer2d_core::Vec2;
use bevy_ecs::prelude::{Component, Entity, Query};
use ambition_platformer2d_core::{AabbExt, BodyKinematics};

/// The prompt and the checkpoint use the same station.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Stations<'w, 's> {
    shrines: Query<'w, 's, (Entity, &'static HealShrine)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms<'w, 's>,
}

impl Stations<'_, '_> {
    pub fn at(&self, subject: Entity, body: &BodyKinematics) -> Option<Entity> {
        let room = self.rooms.of(subject);
        let bounds = body.aabb();
        self.shrines.iter()
            .filter(|(entity, shrine)| self.rooms.of(*entity) == room
                && bounds.strict_intersects(ambition_platformer2d_core::Aabb::new(shrine.pos, shrine.half_extent)))
            .min_by(|a, b| a.1.pos.distance_squared(body.pos).total_cmp(&b.1.pos.distance_squared(body.pos))
                .then(a.1.pos.x.total_cmp(&b.1.pos.x)).then(a.1.pos.y.total_cmp(&b.1.pos.y)))
            .map(|(entity, _)| entity)
    }
}

/// A station can offer a second use while a condition holds.
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, Hash)]
pub struct AlternatePrompt {
    pub when: crate::placements::PresenceCondition,
    pub text: String,
}

/// A heal/save shrine placed in a room: its interaction box. Authored as a
/// [`ShrineSpec`](crate::rooms::ShrineSpec) and built with its room.
#[derive(Component, Clone, Copy, Debug)]
pub struct HealShrine {
    pub pos: Vec2,
    pub half_extent: Vec2,
}
