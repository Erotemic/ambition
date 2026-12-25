//! Flat rings that open on a floor, and the splinters of a kick off the air:
//! [`VfxMessage::GroundRings`](ambition_vfx::vfx::VfxMessage::GroundRings) and
//! [`VfxMessage::KickFlash`](ambition_vfx::vfx::VfxMessage::KickFlash).

use super::*;
use ambition_vfx::vfx::RingShape;

/// How flat a ring on the floor is drawn: its height for its width.
const RING_TILT: f32 = 0.26;
/// How long after one ring the next one opens, as a part of a ring's time.
const RING_GAP: f32 = 0.24;
/// How long a splinter is lit, in seconds.
const SPLINTER_SECONDS: f32 = 0.11;
/// The angle of each splinter from straight up, in radians, and its length as
/// a part of the flash's reach. Uneven, so it reads as a crack and not a fan.
const SPLINTERS: [(f32, f32); 7] = [
    (-1.28, 0.62), (-0.80, 0.94), (-0.42, 0.66), (-0.06, 1.0), (0.34, 0.74), (0.86, 0.90), (1.24, 0.56),
];

/// One ring or one splinter.
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct LightPiece {
    shape: LightShape,
    pos: ae::Vec2,
    /// Negative while it waits for its turn.
    age: f32,
    duration: f32,
    rgba: [f32; 4],
}

enum LightShape {
    /// Flat on a floor that is under it, away from `up`.
    Ring { outline: RingShape, width: f32, up: ae::Vec2 },
    /// Along `toward`, `length` long.
    Splinter { toward: ae::Vec2, length: f32 },
}

fn spawn_piece(commands: &mut Commands, scope: SessionSpawnScope, world: &ae::World, piece: LightPiece) {
    commands.spawn_session_scoped(
        scope,
        (
            PreparedSpriteFrame::colored(Color::NONE, BVec2::ONE).with_plane(),
            Transform::from_translation(world_to_bevy(world, piece.pos, WORLD_Z_FX)),
            piece,
        ),
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_ground_rings(
    commands: &mut Commands,
    scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
    up: ae::Vec2,
    outline: RingShape,
    width: f32,
    count: u32,
    seconds: f32,
    rgba: [f32; 4],
) {
    let Some(scope) = scope.filter(|_| seconds > 0.0) else {
        return;
    };
    for ring in 0..count {
        // Each ring stops short of the one before it, so they stay apart.
        let width = width * (1.0 - 0.16 * ring as f32).max(0.3);
        let age = -(ring as f32) * RING_GAP * seconds;
        spawn_piece(commands, scope, world, LightPiece { shape: LightShape::Ring { outline, width, up }, pos, age, duration: seconds, rgba });
    }
}

pub(super) fn spawn_kick_flash(
    commands: &mut Commands,
    scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
    up: ae::Vec2,
    reach: f32,
    rgba: [f32; 4],
    // Turns the splinters a little, so two kicks are not one picture.
    salt: usize,
) {
    let Some(scope) = scope else {
        return;
    };
    for (index, (angle, length)) in SPLINTERS.into_iter().enumerate() {
        let angle = angle + ((index * 37 + salt * 11) as f32).sin() * 0.12;
        let toward = up * angle.cos() + up.perp() * angle.sin();
        let duration = SPLINTER_SECONDS * (0.8 + 0.4 * length);
        let shape = LightShape::Splinter { toward, length: reach * length };
        spawn_piece(commands, scope, world, LightPiece { shape, pos, age: 0.0, duration, rgba });
    }
}

pub fn update_light_pieces(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    particle_art: particle_art::DrawnParticles,
    mut query: Query<(Entity, &mut LightPiece, &mut Transform, WorldSpriteRaster)>,
) {
    let drawn_art = particle_art.look();
    let dt = time.delta_secs();
    for (entity, mut piece, mut transform, mut art) in &mut query {
        piece.age += dt;
        if piece.age >= piece.duration {
            commands.entity(entity).despawn();
            continue;
        }
        if piece.age < 0.0 {
            continue;
        }
        let t = piece.age / piece.duration;
        // Opens fast and slows, as what a kick throws does.
        let opened = 1.0 - (1.0 - t).powi(3);
        let [r, g, b, a] = piece.rgba;
        let (centre, size, turn, alpha) = match piece.shape {
            LightShape::Ring { width, up, .. } => {
                let width = width * (0.22 + 0.78 * opened);
                (piece.pos, BVec2::new(width, width * RING_TILT), screen_angle(up.perp()), a * (1.0 - t).powf(0.8))
            }
            LightShape::Splinter { toward, length } => {
                // Its near end leaves the feet as it goes, and it thins out.
                let near = length * 0.65 * t * t;
                let far = length * (0.45 + 0.75 * opened);
                let size = BVec2::new((far - near).max(1.0), length * 0.20 * (1.0 - 0.8 * t));
                (piece.pos + toward * ((near + far) * 0.5), size, screen_angle(toward), a * (1.0 - t * t))
            }
        };
        if let Some(world) = world.of(entity) {
            transform.translation = world_to_bevy(&world.0, centre, WORLD_Z_FX);
        }
        transform.rotation = bevy::math::Quat::from_rotation_z(turn);
        let color = rgba(r, g, b, alpha);
        match (&piece.shape, drawn_art) {
            (LightShape::Ring { outline, .. }, Some((drawn, _))) => drawn.draw_ring(&mut art, *outline, size, color),
            (LightShape::Splinter { .. }, Some((drawn, _))) => {
                drawn.draw(&mut art, particle_art::SPLINTER, size, particle_art::lit(color));
            }
            // A line that widens on the floor.
            (LightShape::Ring { .. }, None) => art.set_size_and_color(BVec2::new(size.x, 2.0), color),
            (LightShape::Splinter { .. }, None) => art.set_size_and_color(BVec2::new(size.x, size.y * 0.35), color),
        }
    }
}
