//! Draws a cue: the layers of its authored look ([`ambition_vfx::cue`]).

use std::f32::consts::TAU;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_FX};
use ambition_platformer2d_shared_tangle::lifecycle::{SessionSpawnScope, SpawnSessionScopedExt};
use ambition_vfx::cue::{look_of, CueAt, LookLayer, ParticleLooks, Throw};
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;

use super::{light, particle_drag, particle_gravity, rgba, ParticleVisual, BURST_LIFETIME_SPREAD, BURST_MIN_LIFETIME};
use crate::rendering::sprite_frame::PreparedSpriteFrame;

/// Draw every layer of the look that `at.cue` has under `game`'s table.
pub(super) fn spawn_cue(
    commands: &mut Commands,
    scope: Option<SessionSpawnScope>,
    world: &ae::World,
    at: &CueAt,
    game: Option<&ParticleLooks>,
    // Turns the particles, so two cues from one place are not one picture.
    salt: usize,
) {
    for layer in look_of(game, at.cue) {
        match *layer {
            LookLayer::Particles { .. } => spawn_particles(commands, scope, world, at, layer, salt),
            LookLayer::Rings { count, width, seconds, color } => {
                light::spawn_ground_rings(commands, scope, world, at.pos, at.up, at.ring, width * at.size, count, seconds, color)
            }
            LookLayer::Flash { reach, color } => light::spawn_kick_flash(commands, scope, world, at.pos, at.up, reach * at.size, color, salt),
        }
    }
}

/// A number in `0..1` for the particle `n`. Neighbours are far apart, so the
/// particles of one look do not line up in arcs. `step` is irrational.
fn scatter(n: usize, step: f32) -> f32 {
    ((n % 4096) as f32 * step + 0.31).fract()
}

fn spawn_particles(commands: &mut Commands, scope: Option<SessionSpawnScope>, world: &ae::World, at: &CueAt, layer: &LookLayer, salt: usize) {
    let (Some(scope), &LookLayer::Particles { kind, count, speed, color, throw, size, life, fall, weakest }) = (scope, layer) else {
        return;
    };
    let force = weakest + (1.0 - weakest) * at.strength.clamp(0.0, 1.0);
    let count = ((count as f32 * force).round() as usize).max(1);
    for index in 0..count {
        let n = index + salt * 3;
        let part = (index as f32 + 0.5) / count as f32;
        let wobble = ((n * 37 + 17) as f32).sin();
        let radius = (1.6 + 2.9 * scatter(n, 0.754_877_7).powi(2)) * size;
        let lifetime = (BURST_MIN_LIFETIME + BURST_LIFETIME_SPREAD * scatter(n, 0.569_840_3)) * life;
        let pace = speed * force * (0.20 + 0.80 * scatter(n, 0.618_034));
        let around = TAU * (part + salt as f32 * 0.618) + wobble * 0.22;
        let cone = |centre: f32, spread: f32| centre + spread * (2.0 * part - 1.0) + wobble * spread / count as f32;
        let up = at.up.y.atan2(at.up.x);
        let (angle, mut pos) = match throw {
            Throw::All => (around, at.pos),
            // It reaches the place as it goes out.
            Throw::Inward => (around, at.pos - ae::Vec2::new(around.cos(), around.sin()) * pace * lifetime),
            Throw::Up(spread) => (cone(up, spread), at.pos),
            Throw::Along(spread) => {
                let centre = if at.toward == ae::Vec2::ZERO { up } else { at.toward.y.atan2(at.toward.x) };
                (cone(centre, spread), at.pos)
            }
            Throw::Ground => {
                let lift = 0.10 + 0.10 * wobble.abs();
                // A quarter turn to each side of up, less the lift.
                (up + if index % 2 == 0 { lift - TAU * 0.25 } else { TAU * 0.25 - lift }, at.pos)
            }
        };
        if matches!(throw, Throw::Ground) {
            // It rests on the floor, not half in it.
            pos += at.up * (radius * 0.5);
            // It comes from under the whole body, so a giant does not hide it.
            let along = at.up.perp();
            let side = (ae::Vec2::new(angle.cos(), angle.sin()).dot(along)).signum();
            pos += along * (side * at.size * 0.3 * scatter(n, 0.414_213_6));
        }
        commands.spawn_session_scoped(
            scope,
            (
                PreparedSpriteFrame::colored(rgba(color[0], color[1], color[2], color[3]), BVec2::splat(radius)).with_plane(),
                Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                ParticleVisual {
                    kind,
                    pos,
                    vel: ae::Vec2::new(angle.cos(), angle.sin()) * pace,
                    age: 0.0,
                    lifetime,
                    radius,
                    rgba: color,
                    // Dust along the floor does not sink into it. What falls,
                    // falls to that floor; a particle falls only along world y.
                    gravity: -at.up.y * fall.unwrap_or(if matches!(throw, Throw::Ground | Throw::Inward) { 0.0 } else { particle_gravity(kind) }),
                    drag: if matches!(throw, Throw::Inward) { 0.0 } else { particle_drag(kind) },
                },
            ),
        );
    }
}
