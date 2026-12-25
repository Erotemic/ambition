//! Placed rest points: where a body may stop to heal and save.
//!
//! The world owns what is placed. What a rest does (the heal, the checkpoint,
//! the revival) belongs to the capability a game installs for it.

use ambition_platformer2d_core::Vec2;
use bevy_ecs::prelude::Component;

/// A heal/save shrine placed in a room: its interaction box. Authored as a
/// [`ShrineSpec`](crate::rooms::ShrineSpec) and built with its room.
#[derive(Component, Clone, Copy, Debug)]
pub struct HealShrine {
    pub pos: Vec2,
    pub half_extent: Vec2,
}
