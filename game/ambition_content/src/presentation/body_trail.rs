//! A body's trail: what a body leaves in the world as its hands move.
//!
//! A body with a [`HandTrail`] leaves particles along the path of each hand
//! while the hand moves fast (a punch, a swing), more of them the faster it
//! moves. They stay where they were left, drift a little, and die. One
//! world-space quad, sized to them each frame, draws them all
//! (`shaders/body_trail.wgsl`) in the trail's [`TrailLook`]. The void's quads
//! lose rank as they move.
//!
//! The hands are read from the body's posed hand parts (the reader of held
//! items does the same), so a trail follows the art. A body not drawn from
//! parts leaves none. Presentation only: no sim state is read or written.

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, PresentationOf, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::actors::rigged::{
    ask_for_parts, forget_parts, PartSetDraws, PartSetRequest,
};
use ambition_render::rendering::planar_mesh::{
    install_planar_material, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_render::rendering::{ActorOverlaySet, BodyOwnedDrawableSync, RoomVisual};
use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d},
};

/// The most particles one trail draws; the oldest go first.
pub(crate) const MAX_PARTICLES: usize = 24;
/// A hand slower than this (world px a second) leaves nothing.
const EMIT_SPEED: f32 = 160.0;
/// One particle each this many world px along a hand's path.
const SPACING: f32 = 17.0;
/// The most particles one hand leaves in one frame.
const PER_FRAME: usize = 3;
/// A hand that moves further than this in one frame was placed, not moved
/// (a respawn, a portal): it leaves nothing.
const JUMP: f32 = 160.0;
/// How long a particle lives, seconds: the least and the most.
const LIFE: (f32, f32) = (0.25, 0.48);
/// How the trail's quad sits against the body: just behind it.
const BEHIND: f32 = -0.3;

/// The readers of the hand parts, and the tracks each reads.
const HAND_READERS: [(&str, &[&str]); 2] = [
    ("body_trail:near_hand", &["near_hand", "front_hand"]),
    ("body_trail:far_hand", &["far_hand", "back_hand"]),
];

/// How a trail is drawn. Each look is one arm of `body_trail.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrailLook {
    /// Black quads with white edges that lose rank and are gone.
    Void = 0,
    Red = 1,
}

/// On a body: leave a trail of `look` behind its hands. `half_size` is a
/// particle's half size at its largest, in world px.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct HandTrail {
    pub look: TrailLook,
    pub half_size: f32,
}

#[derive(Clone, Copy, Debug)]
struct Particle {
    at: Vec2,
    velocity: Vec2,
    age: f32,
    life: f32,
    seed: f32,
    half_size: f32,
    look: TrailLook,
}

/// The particles of a body's trail, which outlive its [`HandTrail`] until
/// the last is gone.
#[derive(Component, Default)]
struct TrailState {
    hands: [Option<Vec2>; 2],
    distance: [f32; 2],
    particles: Vec<Particle>,
    clock: f32,
    z: f32,
    draw: Option<Entity>,
}

#[derive(ShaderType, Clone, Debug, PartialEq)]
struct TrailUniform {
    control: Vec4,
    area: Vec4,
    particles: [Vec4; MAX_PARTICLES],
    ages: [Vec4; MAX_PARTICLES],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, PartialEq)]
struct TrailMaterial {
    #[uniform(0)]
    trail: TrailUniform,
}

impl Material2d for TrailMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/body_trail.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for TrailMaterial {}

/// The quad that draws a body's trail.
#[derive(Component)]
struct TrailDraw;

pub(super) fn install(app: &mut App) {
    if !app
        .world()
        .contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    super::void_quads::install_library(app);
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/body_trail.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none()
        || !app.world().contains_resource::<Assets<Mesh>>()
    {
        return;
    }
    install_planar_material::<TrailMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<TrailMaterial>(app);
    let in_use = bevy_system_sleep::any::<Or<(With<HandTrail>, With<TrailState>)>>();
    bevy_system_sleep::sleep_until(app, &[], in_use, |app| {
        app.add_systems(
            Update,
            (ask_for_hands, leave_trails, draw_trails)
                .chain()
                .in_set(ActorOverlaySet)
                .in_set(BodyOwnedDrawableSync),
        );
    });
}

/// Ask each body with a trail for its hand parts; forget the ask when the
/// trail is taken off.
fn ask_for_hands(
    mut commands: Commands,
    bodies: Query<(Entity, Option<&PartSetRequest>), With<HandTrail>>,
    mut removed: RemovedComponents<HandTrail>,
) {
    for (body, asked) in &bodies {
        if asked.is_none_or(|asked| asked.tracks_of(HAND_READERS[0].0).is_none()) {
            for (reader, tracks) in HAND_READERS {
                ask_for_parts(&mut commands, body, reader, tracks);
            }
        }
    }
    for body in removed.read() {
        // A body that is gone has no ask to forget.
        if commands.get_entity(body).is_ok() {
            for (reader, _) in HAND_READERS {
                forget_parts(&mut commands, body, reader);
            }
        }
    }
}

fn hash(x: f32) -> f32 {
    ((x * 12.9898).sin() * 43758.547).fract().abs()
}

/// Age the particles, and leave new ones along each fast hand's path.
#[allow(clippy::type_complexity)]
fn leave_trails(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    mut bodies: Query<
        (
            Entity,
            Option<&HandTrail>,
            Option<&PartSetDraws>,
            &GlobalTransform,
            Option<&mut TrailState>,
        ),
        Or<(With<HandTrail>, With<TrailState>)>,
    >,
) {
    let dt = time.wall_dt().clamp(0.0, 0.1);
    for (body, trail, draws, placed, state) in &mut bodies {
        let Some(mut state) = state else {
            commands.entity(body).try_insert(TrailState::default());
            continue;
        };
        state.clock = (state.clock + dt) % 10_000.0;
        state.z = placed.translation().z;
        for particle in &mut state.particles {
            particle.age += dt;
            particle.at += particle.velocity * dt;
            particle.velocity *= (1.0 - 3.0 * dt).max(0.0);
        }
        state.particles.retain(|particle| particle.age < particle.life);
        let hands = HAND_READERS.map(|(reader, _)| {
            let draws = draws?;
            let part = draws.parts(reader).last()?;
            let world = draws.place.to_matrix() * part.local.to_matrix();
            Some(world.transform_point3(Vec3::ZERO).truncate())
        });
        if let Some(trail) = trail.filter(|_| dt > 0.0) {
            let clock = state.clock;
            for (index, now) in hands.iter().enumerate() {
                let (Some(now), Some(then)) = (*now, state.hands[index]) else {
                    state.distance[index] = 0.0;
                    continue;
                };
                let path = now - then;
                let distance = path.length();
                if distance / dt < EMIT_SPEED || distance > JUMP {
                    state.distance[index] = 0.0;
                    continue;
                }
                let first = SPACING - state.distance[index];
                let total = state.distance[index] + distance;
                let count = (total / SPACING) as usize;
                state.distance[index] = total % SPACING;
                let along = path / distance;
                for step in count.saturating_sub(PER_FRAME)..count {
                    let part = ((first + step as f32 * SPACING) / distance).min(1.0);
                    let seed = hash(clock * 7.31 + index as f32 * 3.7 + step as f32 * 0.913);
                    let across = Vec2::new(-along.y, along.x) * (hash(seed * 5.1) - 0.5) * 50.0;
                    state.particles.push(Particle {
                        at: then + path * part,
                        // A little back along the path, a little up, a little
                        // aside: left behind, not thrown.
                        velocity: -along * 40.0 + Vec2::new(0.0, 35.0) + across,
                        age: dt * (1.0 - part),
                        life: LIFE.0 + (LIFE.1 - LIFE.0) * hash(seed * 9.7),
                        seed,
                        half_size: trail.half_size,
                        look: trail.look,
                    });
                }
            }
            let extra = state.particles.len().saturating_sub(MAX_PARTICLES);
            state.particles.drain(..extra);
        } else if trail.is_none() {
            state.distance = [0.0; 2];
        }
        state.hands = hands;
        if trail.is_none() && state.particles.is_empty() {
            if let Some(draw) = state.draw {
                commands.entity(draw).try_despawn();
            }
            commands.entity(body).try_remove::<TrailState>();
        }
    }
}

/// Size each trail's quad to its particles and hand them to its material.
#[allow(clippy::type_complexity)]
fn draw_trails(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<TrailMaterial>>,
    mut bodies: Query<(
        Entity,
        &mut TrailState,
        Option<&SessionScopedEntity>,
        Option<&InRoomInstance>,
    )>,
    mut draws: Query<
        (&mut Transform, &mut Visibility, &PreparedPlanarMesh<TrailMaterial>),
        With<TrailDraw>,
    >,
) {
    for (body, mut state, session, room) in &mut bodies {
        let live = state.particles.len();
        let draw = state.draw.and_then(|draw| draws.get_mut(draw).ok());
        if live == 0 {
            if let Some((_, mut visibility, _)) = draw {
                visibility.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        let half_size = state.particles.iter().map(|particle| particle.half_size).fold(0.0, f32::max);
        let pad = Vec2::splat(half_size * 1.6 + 8.0);
        let (low, high) = state.particles.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(low, high), particle| (low.min(particle.at), high.max(particle.at)),
        );
        let (low, high) = (low - pad, high + pad);
        let size = high - low;
        let mut uniform = TrailUniform {
            control: Vec4::new(live as f32, 0.0, 0.0, 0.0),
            area: size.extend(0.0).extend(0.0),
            particles: [Vec4::ZERO; MAX_PARTICLES],
            ages: [Vec4::ZERO; MAX_PARTICLES],
        };
        for (slot, particle) in state.particles.iter().enumerate() {
            // From the quad's top left, y down, in world px.
            uniform.particles[slot] = Vec4::new(
                particle.at.x - low.x,
                high.y - particle.at.y,
                (particle.age / particle.life).clamp(0.0, 1.0),
                particle.seed,
            );
            uniform.ages[slot] = Vec4::new(particle.age, particle.half_size, particle.look as u8 as f32, 0.0);
        }
        let place = Transform::from_translation(((low + high) * 0.5).extend(state.z + BEHIND))
            .with_scale(size.extend(1.0));
        match draw {
            Some((mut transform, mut visibility, prepared)) => {
                transform.set_if_neq(place);
                visibility.set_if_neq(Visibility::Visible);
                if let Some(mut material) = materials.get_mut(&prepared.material) {
                    material.trail = uniform;
                }
            }
            None => {
                let material = materials.add(TrailMaterial { trail: uniform });
                let draw = commands
                    .spawn_session_scoped(
                        super::overlay_scope_of(session, room),
                        (
                            Name::new("Body trail"),
                            TrailDraw,
                            RoomVisual,
                            PresentationOf(body),
                            quad.prepare(material),
                            place,
                            Visibility::Visible,
                        ),
                    )
                    .id();
                state.draw = Some(draw);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_is_in_the_unit_interval() {
        for k in 0..200 {
            let seed = hash(k as f32 * 0.37);
            assert!((0.0..1.0).contains(&seed), "{seed}");
        }
    }
}
