//! Shared secondary-physics settings resource.
//!
//! The Avian adapter is `ambition_platformer2d_physics_debris`; this tiny
//! resource lives below render/app so presentation systems can receive the same
//! settings value without depending on actor machinery.

use bevy::prelude::Resource;

/// Runtime switch/tuning for secondary physics. It intentionally does not
/// affect the custom platformer controller.
#[derive(Resource, Clone, Copy, Debug)]
pub struct PhysicsSandboxSettings {
    pub debris_enabled: bool,
    /// The fracture renderer owns debris admission in this app.
    pub swept_presentation: bool,
    /// Permit an installed Avian backend to move eligible fragments.
    pub rigid_debris: bool,
    pub static_room_colliders: bool,
    pub default_lifetime: f32,
}

impl Default for PhysicsSandboxSettings {
    fn default() -> Self {
        Self {
            debris_enabled: true,
            swept_presentation: false,
            rigid_debris: false,
            static_room_colliders: true,
            default_lifetime: 4.2,
        }
    }
}
