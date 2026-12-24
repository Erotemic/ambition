//! The big body under another one, for what is drawn beside the upper one.

use ambition_platformer2d_core::BodyKinematics;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Read which side of a tall mount a body on it is on.
#[derive(SystemParam)]
pub struct TallMounts<'w, 's> {
    riders: Query<'w, 's, &'static ambition_mount::RidingOn>,
    backs: Query<'w, 's, &'static BodyKinematics, With<ambition_mount::BackLedge>>,
    bodies: Query<'w, 's, &'static BodyKinematics>,
}

impl TallMounts<'_, '_> {
    /// `-1.0` or `1.0`: the side of its mount that `rider` is on, when the
    /// mount is so tall that its face can be behind the rider's head. The
    /// mount is the body it rides, or else one whose back it stands on.
    /// `None` for a body on neither, and on a mount of its own size.
    pub fn side_of(&self, rider: Entity) -> Option<f32> {
        let body = self.bodies.get(rider).ok()?;
        let feet = body.pos.y + body.size().y * 0.5;
        let on = |mount: &BodyKinematics| {
            let half = mount.size() * 0.5;
            (body.pos.x - mount.pos.x).abs() <= half.x && feet < mount.pos.y && feet > mount.pos.y - half.y * 2.0
        };
        let ridden = self.riders.get(rider).ok().and_then(|riding| self.bodies.get(riding.mount).ok());
        let mount = ridden.or_else(|| self.backs.iter().find(|mount| on(mount)))?;
        let tall = mount.size().y > body.size().y * 2.0;
        tall.then(|| if body.pos.x < mount.pos.x { -1.0 } else { 1.0 })
    }
}
