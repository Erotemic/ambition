//! Draw and launch data for generic debris.

use ambition_platformer2d_core as ae;
use ambition_vfx::vfx::PhysicsDebrisCue;
use bevy::prelude::*;

pub struct DebrisChip {
    pub size: Vec2,
    pub velocity: Vec2,
    pub spin: f32,
    pub lifetime: f32,
}

impl DebrisRecipe {
    pub fn chip(&self, index: usize, count: usize, pos: Vec2, down: Vec2, lifetime_limit: f32) -> DebrisChip {
        let angle = seeded_angle(index, count, pos);
        let speed = self.min_speed + (self.max_speed - self.min_speed) * index as f32 / count.max(1) as f32;
        let sideways = Vec2::new(down.y, -down.x);
        let velocity = sideways * (angle.cos() * speed) - down * (angle.sin() * speed + self.y_boost);
        let wobble = ((index as f32 * 1.37 + pos.x * 0.017 + pos.y * 0.011).sin() * 0.5 + 0.5)
            .clamp(0.0, 1.0);
        DebrisChip {
            size: self.size * Vec2::new(0.75 + 0.50 * wobble, 1.15 - 0.30 * wobble),
            velocity,
            spin: if index % 2 == 0 { -self.spin } else { self.spin },
            lifetime: self.lifetime.min(lifetime_limit.max(0.1)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DebrisRecipe {
    pub count: usize,
    size: Vec2,
    min_speed: f32,
    max_speed: f32,
    y_boost: f32,
    spin: f32,
    lifetime: f32,
    pub color: Color,
}

pub fn debris_recipe(cue: PhysicsDebrisCue) -> DebrisRecipe {
    match cue {
        PhysicsDebrisCue::Impact => DebrisRecipe {
            count: 4,
            size: Vec2::new(4.0, 4.0),
            min_speed: 75.0,
            max_speed: 170.0,
            y_boost: 70.0,
            spin: 6.0,
            lifetime: 0.55,
            color: Color::srgba(1.0, 0.38, 0.30, 0.86),
        },
        PhysicsDebrisCue::Breakable => DebrisRecipe {
            count: 9,
            size: Vec2::new(8.0, 6.0),
            min_speed: 120.0,
            max_speed: 280.0,
            y_boost: 135.0,
            spin: 9.0,
            lifetime: 1.15,
            color: Color::srgba(0.68, 0.46, 0.27, 0.92),
        },
        PhysicsDebrisCue::BossRagdoll => DebrisRecipe {
            count: 16,
            size: Vec2::new(12.0, 9.0),
            min_speed: 130.0,
            max_speed: 340.0,
            y_boost: 180.0,
            spin: 10.0,
            lifetime: 5.8,
            color: Color::srgba(0.78, 0.25, 0.95, 0.94),
        },
    }
}

fn seeded_angle(index: usize, count: usize, pos: ae::Vec2) -> f32 {
    let phase = (pos.x * 0.013 + pos.y * 0.021).sin() * 0.45;
    let base = std::f32::consts::TAU * (index as f32 + 0.35) / count.max(1) as f32;
    base + phase
}
