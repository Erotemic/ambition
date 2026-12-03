//! Room-owned motion for short-lived pieces.

use ambition_platformer2d_shared_tangle::lifecycle::{
    RoomFreeze, register_room_write_retractor,
};
use ambition_time::PresentationTime;
use ambition_platformer2d_core::{AabbExt, sim_random::sim_random};
use ambition_vfx::vfx::{BreakMotion, Fracture, FractureSource, FractureVisual};
use bevy::prelude::*;

/// Motion in room coordinates, with positive Y down.
#[derive(Component)]
pub struct DebrisMotion {
    pub pos: Vec2,
    pub velocity: Vec2,
    pub angle: f32,
    pub angular_speed: f32,
    pub acceleration: Vec2,
    pub remaining: f32,
}

impl DebrisMotion {
    pub fn from_fracture(fracture: &Fracture, key: usize, pos: Vec2) -> Self {
        const JITTER_DOMAIN: u64 = 0x1734_0000_F3A1_0004;
        let bits = sim_random(JITTER_DOMAIN, fracture.launch_seed, key as u64, 0);
        let jitter = ((bits >> 40) as f32) * (1.0 / 16_777_216.0);
        let spin_sign = if bits & 1 == 0 { -1.0 } else { 1.0 };
        let direction = fracture.direction();
        let down = fracture.gravity_dir();
        let strength = match &fracture.source {
            FractureSource::Breakable(source) => source.blow.strength.clamp(0.45, 1.6),
            FractureSource::Prop(_) | FractureSource::Synthetic => 1.0,
        };
        let scatter = (pos - fracture.bounds.center()).normalize_or_zero() * (65.0 + jitter * 55.0);
        let launch = match fracture.motion {
            BreakMotion::Collapse => direction * 65.0,
            _ => direction * (85.0 + strength * 85.0) - down * 115.0,
        };
        Self {
            pos,
            velocity: launch + scatter,
            angle: 0.0,
            angular_speed: spin_sign * fracture.material.spin * (0.5 + jitter * 0.6),
            acceleration: down * 1250.0,
            remaining: 1.15,
        }
    }

    pub fn opacity(&self) -> f32 {
        (self.remaining / 0.28).clamp(0.0, 1.0)
    }

    fn step(&mut self, dt: f32) {
        self.pos += (self.velocity + self.acceleration * (0.5 * dt)) * dt;
        self.velocity += self.acceleration * dt;
        self.angle += self.angular_speed * dt;
        self.remaining -= dt;
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DebrisMotionSet;

/// Install updates and retraction for the cheap motion backend.
pub fn install_debris_motion(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    app.add_systems(
        Update,
        advance
            .in_set(DebrisMotionSet)
            .after(Platformer2dSimulationPhase::CoreSimulation)
            .run_if(any_with_component::<DebrisMotion>),
    );
    register_room_write_retractor(app, "presentation.debris_motion", |world, room, tick| {
        let mut pieces = world.query_filtered::<(Entity, &FractureVisual), With<DebrisMotion>>();
        let removed: Vec<_> = pieces.iter(world)
            .filter(|(_, stamp)| stamp.0.retracted_by(room, tick))
            .map(|(entity, _)| entity)
            .collect();
        for entity in removed {
            world.despawn(entity);
        }
    });
}

fn advance(
    mut commands: Commands,
    clock: PresentationTime,
    pace: RoomFreeze,
    mut pieces: Query<(Entity, &mut DebrisMotion)>,
) {
    let frame_dt = clock.scaled_dt().min(1.0 / 20.0);
    for (entity, mut piece) in &mut pieces {
        piece.step(frame_dt * pace.scale_of(entity));
        if piece.remaining <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
