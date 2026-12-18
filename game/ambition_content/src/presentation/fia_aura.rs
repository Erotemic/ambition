//! Fia's second aura, over the field authored in her sheets (which is whole
//! with every shader off). Black quads with glowing white edges rise off
//! her; each is the unit square under `R diag(s1, s2) R`, and as it rises
//! its rank falls, to a glowing line and then a point, and it is gone into
//! the null space. On the void forms they stream off her whole silhouette
//! through a thin white-edged flame. On the touched look the void is in her
//! hands only, as in the Art Dimension pages: the quads are born at her
//! hands, and broken white rings turn about each fist. The room beyond is
//! untouched.
//!
//! The aura is read from her current body image and, for the hands, from
//! her posed hand parts, so it follows every pose, facing and portal. It
//! eases in and out on the presentation clock, and is gone while she
//! transforms (the transformation row draws its own shroud).

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::planar_mesh::{
    install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_render::rendering::actors::rigged::{
    ask_for_parts, forget_parts, PartSetDraws, PartSetRequest,
};
use super::body_trail::{HandTrail, TrailLook};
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
/// The aura is drawn twice: behind her body, and (a sparse part of it, and
/// the near halves of the rings about her fists) in front of it.
const BEHIND: f32 = -0.25;
const IN_FRONT: f32 = 0.7;
/// How far the envelope's quad reaches past her body's on each side.
const QUAD_REACH: f32 = 0.3;
/// One band, the unit of the aura's sizes and speeds, in parts of her
/// frame's height.
const BAND: f32 = 0.05;
/// The trail her hands leave while the void is on her: small quads.
const VOID_TRAIL: HandTrail = HandTrail { look: TrailLook::Void, half_size: 4.0 };
/// The readers of her hand parts, and the tracks each reads.
const HAND_READERS: [(&str, &[&str]); 2] = [
    ("fia_aura:near_hand", &["near_hand", "front_hand"]),
    ("fia_aura:far_hand", &["far_hand", "back_hand"]),
];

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
    /// Her hands on this quad (mesh uv, y down): xy near, zw far; below 0
    /// for a hand that is not drawn.
    #[uniform(6)]
    hands: Vec4,
    /// x = 1 when the quads stream off her whole silhouette (the void
    /// forms), 0 when they come from her hands (the touched look).
    #[uniform(7)]
    style: Vec4,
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
    /// The look's own level, not eased: which style of aura it has.
    target: f32,
}

#[derive(Component, Debug)]
#[relationship_target(relationship = EnvelopeOverlay, linked_spawn)]
struct EnvelopeSource(Vec<Entity>);

#[derive(Component, Debug)]
#[relationship(relationship_target = EnvelopeSource)]
struct EnvelopeOverlay {
    #[relationship]
    source: Entity,
    /// The overlay in front of her body, else the one behind.
    front: bool,
}

pub(super) fn install(app: &mut App) {
    if !app
        .world()
        .contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    super::void_quads::install_library(app);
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
        (Entity, &CharacterAnimator, Option<&mut FiaEnvelope>, Option<&PartSetRequest>),
        Or<(With<FeatureVisual>, With<PlayerVisual>)>,
    >,
) {
    let dt = time.wall_dt().clamp(0.0, 0.1);
    for (body, animator, state, asked) in &mut bodies {
        let target = aura_level(animator);
        let mut next = match state.as_deref() {
            Some(state) => *state,
            None if target > 0.0 => FiaEnvelope { level: 0.0, seconds: 0.0, target },
            None => continue,
        };
        next.level += (target - next.level).clamp(-dt / FADE_SECONDS, dt / FADE_SECONDS);
        next.seconds = (next.seconds + dt) % 1000.0;
        if target > 0.0 {
            next.target = target;
        }
        if target <= 0.0 && next.level <= 0.0 {
            commands.entity(body).try_remove::<(FiaEnvelope, HandTrail)>();
            for (reader, _) in HAND_READERS {
                forget_parts(&mut commands, body, reader);
            }
            continue;
        }
        // Her hands, read from her posed parts each frame.
        if asked.is_none_or(|asked| asked.tracks_of(HAND_READERS[0].0).is_none()) {
            for (reader, tracks) in HAND_READERS {
                ask_for_parts(&mut commands, body, reader, tracks);
            }
        }
        match state {
            Some(mut state) => *state = next,
            None => {
                // Her fists leave the void behind them in the world.
                commands.entity(body).try_insert((next, VOID_TRAIL));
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
        for front in [false, true] {
            let material = materials.add(FiaEnvelopeMaterial {
                uv_rect: Vec4::ZERO,
                control: Vec4::ZERO,
                frame_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
                geometry: Vec4::ZERO,
                image: Handle::default(),
                hands: Vec4::splat(-1.0),
                style: Vec4::ZERO,
            });
            commands.spawn_session_scoped(
                super::overlay_scope_of(session, room),
                (
                    Name::new(if front { "Fia Void aura (front)" } else { "Fia Void aura (behind)" }),
                    RoomVisual,
                    quad.prepare(material),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    BodySurfaceOverlay::for_body(source),
                    EnvelopeOverlay { source, front },
                ),
            );
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_overlays(
    mut commands: Commands,
    images: BodyImageReader,
    states: Query<(&FiaEnvelope, Option<&PartSetDraws>)>,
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
        let Ok((state, draws)) = states.get(overlay.source) else {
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
            // How far it has eased in: the touched look's aura is smaller,
            // not fainter.
            (state.level / state.target.max(0.01)).clamp(0.0, 1.0),
            image.opacity,
        );
        material.geometry = Vec4::new(
            frame_pixels.x.max(1.0),
            frame_pixels.y.max(1.0),
            QUAD_REACH,
            frame_pixels.y * band_at(state.level),
        );
        let mut place = image.overlay_transform(if overlay.front { IN_FRONT } else { BEHIND });
        material.image = image.image;
        place.scale.x *= 1.0 + 2.0 * QUAD_REACH;
        place.scale.y *= 1.0 + 2.0 * QUAD_REACH;
        // Her hands on this quad, from her posed parts.
        let to_quad = place.compute_affine().inverse();
        let hand = |reader: &str| {
            let draws = draws?;
            let part = draws.parts(reader).last()?;
            let world = draws.place.to_matrix() * part.local.to_matrix();
            let local = to_quad.transform_point3(world.transform_point3(Vec3::ZERO));
            Some(Vec2::new(local.x + 0.5, 0.5 - local.y))
        };
        let near = hand(HAND_READERS[0].0).unwrap_or(Vec2::splat(-1.0));
        let far = hand(HAND_READERS[1].0).unwrap_or(Vec2::splat(-1.0));
        material.hands = Vec4::new(near.x, near.y, far.x, far.y);
        // The touched look's void is in her hands; with no hands to read it
        // streaks off her whole outline.
        let whole = state.target >= 1.0 || (near.x < 0.0 && far.x < 0.0);
        material.style = Vec4::new(f32::from(u8::from(whole)), f32::from(u8::from(overlay.front)), 0.0, 0.0);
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
        // A quad flies at most 3 bands a second for 2.3 seconds (7 bands),
        // and must stay inside the overlay's quad.
        assert!(descent * 7.0 < QUAD_REACH * 1.5, "{descent}");
    }
}
