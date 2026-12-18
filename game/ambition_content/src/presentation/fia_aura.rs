//! The envelope about Fia's powered looks: a thin, pale band that hugs the
//! picture she is drawn as (her authored field with it), wavers in width and
//! runs upward. Near her it is nearly white; at its outer edge it is a thin
//! grey veil, the room with its colour taken. The room beyond it is
//! untouched.
//!
//! Her own field, its cuts and fragments, is authored in her sprite sheets
//! and is whole with every shader off; the envelope adds to it. It is read
//! from her current body image, so it follows every pose, facing and portal.
//! It eases in and out on the presentation clock, and is gone while she
//! transforms (the transformation row draws its own shroud).

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::planar_mesh::{
    install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_render::rendering::{
    ActorOverlaySet, BodyImageReader, BodyOwnedDrawableSync, BodySurfaceOverlay,
    CharacterAnimation, FeatureVisual, PlayerVisual, RoomVisual, SpriteVisualSync,
};
use ambition_sprite_sheet::character::{
    rigged::{ComposedBodyDemand, ComposedBodyDemandSet},
    CharacterAnim, CharacterAnimator,
};
use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

const FADE_SECONDS: f32 = 0.22;
/// Behind her body, so her own translucent edges lie over the band.
const OVERLAY_DEPTH: f32 = -0.25;
/// How far the envelope's quad reaches past her body's on each side.
const QUAD_REACH: f32 = 0.08;
/// The band's width at full strength, in parts of her frame's height.
const BAND: f32 = 0.028;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
struct FiaEnvelopeMaterial {
    #[uniform(0)]
    uv_rect: Vec4,
    #[uniform(1)]
    control: Vec4,
    #[uniform(2)]
    frame_rect: Vec4,
    #[uniform(3)]
    geometry: Vec4,
    #[texture(4)]
    #[sampler(5)]
    image: Handle<Image>,
}

impl Material2d for FiaEnvelopeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/fia_envelope.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for FiaEnvelopeMaterial {}

/// The envelope's strength on a body now, eased toward its look's level.
#[derive(Component, Debug, Clone, Copy)]
struct FiaEnvelope {
    level: f32,
    seconds: f32,
}

#[derive(Component, Debug)]
#[relationship_target(relationship = EnvelopeOverlay, linked_spawn)]
struct EnvelopeSource(Entity);

#[derive(Component, Debug)]
#[relationship(relationship_target = EnvelopeSource)]
struct EnvelopeOverlay {
    #[relationship]
    source: Entity,
}

pub(super) fn install(app: &mut App) {
    if !app
        .world()
        .contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/fia_envelope.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none()
        || !app.world().contains_resource::<Assets<Mesh>>()
    {
        return;
    }
    app.add_plugins(Material2dPlugin::<FiaEnvelopeMaterial>::default());
    install_planar_mesh_2d::<FiaEnvelopeMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<FiaEnvelopeMaterial>(app);
    // After the animators publish the frame, so the body image is this one.
    app.add_systems(
        Update,
        advance_envelopes
            .after(CharacterAnimation)
            .in_set(ComposedBodyDemandSet)
            .in_set(SpriteVisualSync),
    );
    app.add_systems(
        Update,
        (attach_overlays, sync_overlays)
            .chain()
            .in_set(ActorOverlaySet)
            .in_set(BodyOwnedDrawableSync),
    );
}

/// The envelope's level for the look she is drawn in: faint on the touched
/// look, full on the void forms, and wider on Descent.
fn aura_level(animator: &CharacterAnimator) -> f32 {
    if animator.current == CharacterAnim::Transform {
        return 0.0;
    }
    match animator.spec.target() {
        "fia_partial_void" => 0.55,
        "fia_void" => 1.0,
        "fia_descent_void" => 1.35,
        _ => 0.0,
    }
}

/// The band's width at `level`, in parts of her frame's height.
fn band_at(level: f32) -> f32 {
    BAND * (0.6 + 0.4 * level)
}

#[allow(clippy::type_complexity)]
fn advance_envelopes(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    mut demand: ResMut<ComposedBodyDemand>,
    mut bodies: Query<
        (Entity, &CharacterAnimator, Option<&mut FiaEnvelope>),
        Or<(With<FeatureVisual>, With<PlayerVisual>)>,
    >,
) {
    let dt = time.wall_dt().clamp(0.0, 0.1);
    for (body, animator, state) in &mut bodies {
        let target = aura_level(animator);
        let mut next = match state.as_deref() {
            Some(state) => *state,
            None if target > 0.0 => FiaEnvelope { level: 0.0, seconds: 0.0 },
            None => continue,
        };
        next.level += (target - next.level).clamp(-dt / FADE_SECONDS, dt / FADE_SECONDS);
        next.seconds = (next.seconds + dt) % 1000.0;
        if target <= 0.0 && next.level <= 0.0 {
            commands.entity(body).try_remove::<FiaEnvelope>();
            continue;
        }
        match state {
            Some(mut state) => *state = next,
            None => {
                commands.entity(body).try_insert(next);
            }
        }
        // The band is read from one image of her: ask a part-drawn body for
        // the same composed image a hit flash or a portal uses.
        demand.declare(body);
    }
}

fn attach_overlays(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<FiaEnvelopeMaterial>>,
    sources: Query<
        (Entity, Option<&SessionScopedEntity>, Option<&InRoomInstance>),
        (With<FiaEnvelope>, Without<EnvelopeSource>),
    >,
) {
    for (source, session, room) in &sources {
        let material = materials.add(FiaEnvelopeMaterial {
            uv_rect: Vec4::ZERO,
            control: Vec4::ZERO,
            frame_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
            geometry: Vec4::ZERO,
            image: Handle::default(),
        });
        commands.spawn_session_scoped(
            super::overlay_scope_of(session, room),
            (
                Name::new("Fia Void envelope"),
                RoomVisual,
                quad.prepare(material),
                Transform::IDENTITY,
                Visibility::Hidden,
                BodySurfaceOverlay::for_body(source),
                EnvelopeOverlay { source },
            ),
        );
    }
}

#[allow(clippy::type_complexity)]
fn sync_overlays(
    mut commands: Commands,
    images: BodyImageReader,
    states: Query<&FiaEnvelope>,
    rooms: LiveRooms,
    mut overlays: Query<
        (
            Entity,
            &EnvelopeOverlay,
            &mut Transform,
            &mut Visibility,
            &PreparedPlanarMesh<FiaEnvelopeMaterial>,
        ),
        With<BodySurfaceOverlay>,
    >,
    mut materials: ResMut<Assets<FiaEnvelopeMaterial>>,
) {
    for (entity, overlay, mut transform, mut visibility, draw) in &mut overlays {
        let Ok(state) = states.get(overlay.source) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if rooms.of(entity) != rooms.of(overlay.source) {
            commands.entity(entity).try_despawn();
            continue;
        }
        let Some(image) = images.get(overlay.source) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some(mut material) = materials.get_mut(&draw.material) else {
            continue;
        };
        let frame = image.content_rect();
        let frame_pixels =
            image.region.rect.size() * Vec2::new(frame.z - frame.x, frame.w - frame.y);
        material.uv_rect = image.region.uv_rect();
        material.frame_rect = frame;
        material.control = Vec4::new(
            state.seconds,
            image.flip_bits() as f32,
            state.level.min(1.0),
            image.opacity,
        );
        material.geometry = Vec4::new(
            frame_pixels.x.max(1.0),
            frame_pixels.y.max(1.0),
            QUAD_REACH,
            frame_pixels.y * band_at(state.level),
        );
        let mut place = image.overlay_transform(OVERLAY_DEPTH);
        material.image = image.image;
        place.scale.x *= 1.0 + 2.0 * QUAD_REACH;
        place.scale.y *= 1.0 + 2.0 * QUAD_REACH;
        transform.set_if_neq(place);
        visibility.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_is_thin_and_widens_with_the_look() {
        let (quiet, full, descent) = (band_at(0.55), band_at(1.0), band_at(1.35));
        assert!(quiet < full && full < descent);
        // Thin: a few hundredths of her height, and inside the overlay's quad
        // even at its widest waver (1.15 of the band).
        assert!(descent * 1.15 < QUAD_REACH, "{descent}");
    }
}
