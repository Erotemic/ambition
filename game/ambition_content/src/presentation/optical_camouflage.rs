//! A translucent body with moving prismatic facets. Eve is the first user.
//! The effect uses the body's current picture, including its hood and pose.
//! The Hall selects an art-only look; it does not change the character kit.

use ambition_characters::actor::WornSkin;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::{
    CharacterAnimation, ActorOverlaySet, BodyImageReader,
    BodyOwnedDrawableSync, BodySurfaceOverlay, FeatureVisual, PlayerVisual,
    RoomVisual, SpriteVisualSync, WorldSpriteRaster,
};
use ambition_render::rendering::planar_mesh::{
    install_planar_material, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_sim_view::{ActorAnimIndex, ActorRenderIndex};
use ambition_sprite_sheet::character::{
    rigged::{ComposedBodyDemand, ComposedBodyDemandSet}, CharacterAnimator,
};
use bevy::{
    prelude::*, reflect::TypePath, render::render_resource::AsBindGroup,
    shader::ShaderRef, sprite_render::{AlphaMode2d, Material2d},
};

const EVE_LOOK: &str = "npc_eve_camouflage";
const FADE_SECONDS: f32 = 0.38;
/// A hiding that is part of a move is short, so it comes and goes faster.
const MOVE_FADE_SECONDS: f32 = 0.12;
const BODY_RESIDUAL: f32 = 0.085;
const OVERLAY_DEPTH: f32 = 0.8;

/// The current visual strength of an actor's concealment. The value is not a
/// combat flag or an AI perception rule.
#[derive(Component, Debug, Clone, Copy)]
struct OpticalCamouflage {
    amount: f32,
    phase: f32,
    /// It came with a move, so it goes as fast.
    quick: bool,
}

fn residual(amount: f32) -> f32 {
    1.0 - (1.0 - BODY_RESIDUAL) * amount.clamp(0.0, 1.0)
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
struct OpticalCamouflageMaterial {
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

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for OpticalCamouflageMaterial {}

impl Material2d for OpticalCamouflageMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/optical_camouflage.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component, Debug)]
#[relationship_target(relationship = CamouflageOverlay, linked_spawn)]
struct CamouflageSource(Entity);

#[derive(Component, Debug)]
#[relationship(relationship_target = CamouflageSource)]
struct CamouflageOverlay {
    #[relationship]
    source: Entity,
}

pub(super) fn install(app: &mut App) {
    if app.world().get_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>().is_none() {
        return;
    }
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/optical_camouflage.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    install_planar_material::<OpticalCamouflageMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<OpticalCamouflageMaterial>(app);

    // Tint after the animators publish the frame. The rig driver reads this
    // tint and draws the composed body with one opacity, not one per part.
    app.add_systems(Update, advance_camouflage
        .after(CharacterAnimation)
        .in_set(ComposedBodyDemandSet)
        .in_set(SpriteVisualSync));
    bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<With<OpticalCamouflage>>(), |app| {
        app.add_systems(Update, (attach_overlays, sync_overlays).chain()
            .in_set(ActorOverlaySet)
            .in_set(BodyOwnedDrawableSync));
    });
}

fn advance_camouflage(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    actors: Option<Res<ActorRenderIndex>>,
    anims: Option<Res<ActorAnimIndex>>,
    rooms: LiveRooms,
    mut demand: ResMut<ComposedBodyDemand>,
    // A body that holds the engine's status `ambition.concealed`: the look
    // follows the state, so it cannot stay on after it.
    statuses: Query<&ambition_combat::extension::status::BodyStatuses>,
    mut bodies: Query<(
        Entity, Option<&FeatureVisual>, Has<PlayerVisual>, Option<&WornSkin>,
        Option<&mut OpticalCamouflage>, WorldSpriteRaster,
    ), With<CharacterAnimator>>,
) {
    let dt = time.wall_dt().clamp(0.0, 0.10);
    for (entity, visual, player, skin, state, mut raster) in &mut bodies {
        let body = match visual {
            Some(visual) if !player => anims.as_ref().and_then(|index| index.source_in(&visual.id, rooms.of(entity))),
            _ => Some(entity),
        };
        let hides = body.and_then(|body| statuses.get(body).ok())
            .is_some_and(|held| held.holds(ambition_combat::extension::status::CONCEALED));
        let wanted = hides || if player {
            skin.is_some_and(|skin| skin.id() == EVE_LOOK)
        } else {
            let Some(visual) = visual else { continue };
            let room = rooms.of(entity);
            // No animator publication this frame: do not multiply an old tint.
            if anims.as_ref().and_then(|index| index.get_in(&visual.id, room)).is_none() {
                continue;
            }
            actors.as_ref().and_then(|index| index.get_in(&visual.id, room))
                .and_then(|actor| actor.sprite_character_id.as_deref()) == Some(EVE_LOOK)
        };
        let mut next = match state.as_deref() {
            Some(state) => *state,
            None if wanted => OpticalCamouflage { amount: 0.0, phase: 0.0, quick: false },
            None => continue,
        };
        next.quick = hides || (next.quick && !wanted);
        let fade = dt / if next.quick { MOVE_FADE_SECONDS } else { FADE_SECONDS };
        next.amount = (next.amount + if wanted { fade } else { -fade }).clamp(0.0, 1.0);
        next.phase = (next.phase + dt) % 1000.0;
        if !wanted && next.amount <= 0.0 {
            commands.entity(entity).try_remove::<OpticalCamouflage>();
            continue;
        }
        if let Some(mut state) = state {
            *state = next;
        } else {
            commands.entity(entity).try_insert(next);
        }
        // Ask for the same one-image realization as a hit flash or a portal.
        // Baked art already has one image. No new animation or art key is used.
        demand.declare(entity);
        raster.tint(|color| color.with_alpha(color.alpha() * residual(next.amount)));
    }
}

fn attach_overlays(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<OpticalCamouflageMaterial>>,
    sources: Query<(Entity, Option<&SessionScopedEntity>, Option<&InRoomInstance>),
        (With<OpticalCamouflage>, Without<CamouflageSource>)>,
) {
    for (source, session, room) in &sources {
        let material = materials.add(OpticalCamouflageMaterial {
            uv_rect: Vec4::ZERO,
            control: Vec4::ZERO,
            frame_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
            geometry: Vec4::ZERO,
            image: Handle::default(),
        });
        commands.spawn_session_scoped(super::overlay_scope_of(session, room), (
            Name::new("Optical camouflage"), RoomVisual,
            quad.prepare(material), Transform::IDENTITY, Visibility::Hidden,
            BodySurfaceOverlay::for_body(source), CamouflageOverlay { source },
        ));
    }
}

fn sync_overlays(
    mut commands: Commands,
    images: BodyImageReader,
    states: Query<&OpticalCamouflage>,
    rooms: LiveRooms,
    mut overlays: Query<(Entity, &CamouflageOverlay,
        &mut Transform, &mut Visibility, &PreparedPlanarMesh<OpticalCamouflageMaterial>),
        With<BodySurfaceOverlay>>,
    mut materials: ResMut<Assets<OpticalCamouflageMaterial>>,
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
        let Some(mut material) = materials.get_mut(&draw.material) else { continue };
        // The source alpha contains our attenuation and any other body fade.
        // The glints inherit the latter but not our own attenuation twice.
        let opacity = (image.opacity / residual(state.amount)).clamp(0.0, 1.0);
        let region = image.region.uv_rect();
        let frame = image.content_rect();
        let frame_pixels = image.region.rect.size() * Vec2::new(frame.z - frame.x, frame.w - frame.y);
        material.uv_rect = region;
        material.frame_rect = frame;
        material.control = Vec4::new(state.phase, image.flip_bits() as f32, state.amount, opacity);
        material.geometry = Vec4::new(frame_pixels.x.max(1.0), frame_pixels.y.max(1.0), 0.0, 0.0);
        transform.set_if_neq(image.overlay_transform(OVERLAY_DEPTH));
        material.image = image.image;
        visibility.set_if_neq(Visibility::Visible);
    }
}
