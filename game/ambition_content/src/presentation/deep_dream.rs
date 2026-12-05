//! Per-sprite deep-dream shader experiment for the Puppy Slug enemy.
//!
//! Ambition-named content: this pass lives in the game's content crate and
//! composes onto the reusable renderer through its public
//! [`ActorOverlaySet`] seam — `ambition_render` names no enemy. The shader is
//! an embedded asset of this crate (the `portal_clip.wgsl` pattern), so the
//! engine's shared asset root carries no Ambition-specific shader either.
//!
//! A body image supplies the art on a separate material quad. The quad can
//! stop drawing while the regular body stays visible.

use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::planar_mesh::{install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh};
use ambition_render::rendering::{
    ActorOverlaySet, BodyImageReader, BodyOwnedDrawableSync, BodySurfaceOverlay,
    FeatureVisual, PlayerVisual, PropVisual, RoomVisual,
};

/// Keep the local material strong enough to read over the original sprite.
const EFFECT_STRENGTH: f32 = 1.0;

/// The skin of the dream: eyes in a lattice, a whorl of ripples round each,
/// dots as scales. It is a picture of the slug's own sprite target
/// (`puppy_slug.py`, `dream_skin`), published beside its sheet.
const DREAM_SKIN_PICTURE: &str = "sprites/puppy_slug_dream_skin.png";

/// The heads of the dream: four heads of the slug with nothing behind them
/// (`puppy_slug.py`, `dream_faces`), published beside its sheet.
const DREAM_FACES_PICTURE: &str = "sprites/puppy_slug_dream_faces.png";

/// How wide one tile of the skin is on a body, in world units. A tile has
/// seven eyes across it, so an eye is about a tenth of this.
const DREAM_SKIN_TILE: f32 = 50.0;

/// How many tiles of the skin cover a body's frame.
fn skin_tiles(render_size: Vec2, frame: Vec4) -> Vec4 {
    let frame_size = (Vec2::new(frame.z, frame.w) - Vec2::new(frame.x, frame.y)).max(Vec2::splat(1e-4));
    let tiles = render_size * frame_size / DREAM_SKIN_TILE;
    Vec4::new(tiles.x, tiles.y, 0.0, 0.0)
}

/// Draw the local overlay clearly in front of the source sprite. This is still
/// below the foreground/player debug layers in normal rooms, but large enough
/// to avoid same-z ordering surprises in the transparent 2D phase. The
/// renderer's hit-flash overlay bias (1.5) deliberately clears this value so
/// the white flash silhouette always draws over the dream material.
const LOCAL_OVERLAY_Z_BIAS: f32 = 0.9;

/// Dev switch for A/B-testing the dream pass against sprite artifacts. Owned
/// by content (the pass it disables is content); registered for the inspector
/// so it stays reachable at runtime like the old `DeveloperTools` flag was.
#[derive(Resource, Reflect, Default, Debug, Clone, Copy)]
#[reflect(Resource)]
pub struct PuppySlugDreamSettings {
    /// Hide the sibling overlay material: the slug is drawn as its authored
    /// art alone.
    pub disabled: bool,
}

/// Register the embedded shader, the material pipeline, the dev toggle, and
/// the attach/sync/cleanup systems on the renderer's public overlay seam.
pub fn install(app: &mut App) {
    // `content_asset!` needs the AssetPlugin's registry; a headless app
    // without an asset/render stack simply doesn't get the dream pass — the
    // same guard `ambition_portal2d_presentation`'s clip material uses. The
    // shader is served wherever there are assets, so an edit is served as saved.
    if app
        .world()
        .get_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
        .is_none()
    {
        return;
    }
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/puppy_slug_deep_dream.wgsl");
    if !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    app.add_plugins(Material2dPlugin::<PuppySlugDeepDreamMaterial>::default());
    app.init_resource::<PlanarUnitQuad>();
    install_planar_mesh_2d::<PuppySlugDeepDreamMaterial>(app);
    #[cfg(feature = "card_view")]
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        ambition_render::rendering::card_view::install_card_mesh_material::<PuppySlugDeepDreamMaterial>(app);
    }
    app.init_resource::<PuppySlugDreamSettings>();
    app.register_type::<PuppySlugDreamSettings>();
    app.add_systems(
        Update,
        (
            attach_puppy_slug_deep_dream_overlays,
            // Only while a slug dreams, or an overlay outlives its slug: a
            // room with no slug runs neither.
            sync_puppy_slug_deep_dream_overlays.run_if(any_with_component::<PuppySlugDeepDreamSource>),
            cleanup_puppy_slug_deep_dream_overlays.run_if(any_with_component::<PuppySlugDeepDreamOverlay>),
        )
            .chain()
            .in_set(ActorOverlaySet)
            .in_set(BodyOwnedDrawableSync),
    );
    app.add_systems(
        Update,
        declare_deep_dream_demand
            .run_if(any_with_component::<PuppySlugDeepDreamSource>)
            .in_set(ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet),
    );
}

/// Request one image for each dreaming body.
fn declare_deep_dream_demand(
    settings: Res<PuppySlugDreamSettings>,
    sources: Query<Entity, With<PuppySlugDeepDreamSource>>,
    demand: Option<ResMut<ambition_sprite_sheet::character::rigged::ComposedBodyDemand>>,
) {
    let Some(mut demand) = demand else {
        return;
    };
    if settings.disabled {
        return;
    }
    for source in &sources {
        demand.declare(source);
    }
}

/// Custom material used by the one-off puppy-slug shader.
///
/// Bindings intentionally stay small and WebGL2-friendly:
///
/// - `uv_rect.xy` / `uv_rect.zw`: current atlas frame, normalized into the
///   loaded spritesheet texture.
/// - `control.x`: elapsed seconds.
/// - `control.y`: the horizontal and vertical flip bits.
/// - `control.z`: effect strength.
/// - `control.w`: deterministic per-entity seed.
/// - `tint.a`: the body's opacity.
/// - `skin`, `skin_tiles`, `faces`: the authored skin of the dream, how many of
///   its tiles cover the frame, and the authored heads of the dream. The pass
///   draws no art of its own.
/// - `frame_rect.xy` / `frame_rect.zw`: the body's frame inside that image
///   (`FrameInSprite`), normalized, unflipped. The pattern is laid over the
///   frame, not over a composited body's whole square cell, where a wide slug
///   is a thin band and the pattern magnified onto it reads as stripes.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct PuppySlugDeepDreamMaterial {
    #[uniform(0)]
    pub uv_rect: Vec4,
    #[uniform(1)]
    pub control: Vec4,
    #[uniform(2)]
    pub tint: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub color_texture: Handle<Image>,
    #[uniform(5)]
    pub frame_rect: Vec4,
    /// The skin of the dream ([`DREAM_SKIN_PICTURE`]). The pass lays it over
    /// the body; it tiles.
    #[texture(6)]
    #[sampler(7)]
    pub skin: Handle<Image>,
    /// `xy`: how many tiles of the skin go across the frame, and down it.
    #[uniform(8)]
    pub skin_tiles: Vec4,
    /// The heads of the dream ([`DREAM_FACES_PICTURE`]): four heads of the
    /// slug, two cells each way. The pass puts them on the body where no head
    /// is. It is sampled with the sampler of `skin`.
    #[texture(9)]
    pub faces: Handle<Image>,
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for PuppySlugDeepDreamMaterial {}

impl Material2d for PuppySlugDeepDreamMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/puppy_slug_deep_dream.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Marker on the normal character-sprite entity that owns the overlay sibling.
#[derive(Component, Debug, Clone, Copy)]
pub struct PuppySlugDeepDreamSource {
    overlay: Entity,
    seed: f32,
}

/// Marker on the sibling mesh that runs the material shader.
#[derive(Component, Debug, Clone, Copy)]
pub struct PuppySlugDeepDreamOverlay {
    source: Entity,
}

/// Attach the deep-dream material sibling to every upgraded Puppy Slug sprite.
///
/// The `Without<PuppySlugDeepDreamSource>` filter keeps this idempotent. The
/// overlay is a sibling, not a child: `sync_puppy_slug_deep_dream_overlays`
/// copies the source transform/anchor into world space each frame.
pub fn attach_puppy_slug_deep_dream_overlays(sprite_content: bevy::prelude::Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<PuppySlugDeepDreamMaterial>>,
    actor_render: Res<ambition_sim_view::ActorRenderIndex>,
    asset_server: Res<AssetServer>,
    rooms: LiveRooms,
    candidates: Query<
        (
            Entity,
            &FeatureVisual,
            Option<&SessionScopedEntity>,
            Option<&InRoomInstance>,
        ),
        (
            Without<PlayerVisual>,
            Without<PropVisual>,
            Without<PuppySlugDeepDreamSource>,
        ),
    >,
) {
    for (source_entity, visual, session_owner, room) in &candidates {
        let Some(actor_seed) = puppy_slug_seed(&visual.id, rooms.of(source_entity), &actor_render) else {
            continue;
        };
        let seed = actor_seed + seed_from_id(&visual.id) * 0.37;
        let material = materials.add(PuppySlugDeepDreamMaterial {
            uv_rect: Vec4::ZERO,
            control: Vec4::ZERO,
            tint: Vec4::ONE,
            color_texture: Handle::default(),
            frame_rect: Vec4::ZERO,
            skin: ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content), &asset_server, "fx-sheet", DREAM_SKIN_PICTURE),
            skin_tiles: Vec4::ZERO,
            faces: ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content), &asset_server, "fx-sheet", DREAM_FACES_PICTURE),
        });
        let session_scope = super::overlay_scope_of(session_owner, room);
        let overlay_entity = commands
            .spawn_session_scoped(
                session_scope,
                (
                    quad.prepare(material),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    BodySurfaceOverlay::for_body(source_entity),
                    PuppySlugDeepDreamOverlay {
                        source: source_entity,
                    },
                    // Room cleanup should remove this sibling alongside the regular
                    // feature visuals. The explicit cleanup system below also handles
                    // encounter-mob despawns before a room unload.
                    RoomVisual,
                    Name::new(format!("Puppy Slug Deep Dream Overlay: {}", visual.id)),
                ),
            )
            .id();
        commands
            .entity(source_entity)
            .insert(PuppySlugDeepDreamSource {
                overlay: overlay_entity,
                seed,
            });
    }
}

/// Update the quad from the body's current image.
pub fn sync_puppy_slug_deep_dream_overlays(
    presentation_time: ambition_time::PresentationTime,
    mut elapsed: Local<f32>,
    settings: Res<PuppySlugDreamSettings>,
    images: BodyImageReader,
    sources: Query<(Entity, &PuppySlugDeepDreamSource)>,
    mut overlays: Query<
        (&mut Transform, &mut Visibility, &PreparedPlanarMesh<PuppySlugDeepDreamMaterial>, &PuppySlugDeepDreamOverlay),
        With<BodySurfaceOverlay>,
    >,
    mut materials: ResMut<Assets<PuppySlugDeepDreamMaterial>>,
) {
    *elapsed += presentation_time.wall_dt();
    for (entity, source) in &sources {
        let Ok((mut transform, mut visibility, draw, overlay)) = overlays.get_mut(source.overlay) else {
            continue;
        };
        if overlay.source != entity {
            continue;
        }
        let image = (!settings.disabled).then(|| images.get(entity)).flatten();
        let Some(image) = image else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        transform.set_if_neq(image.overlay_transform(LOCAL_OVERLAY_Z_BIAS));
        if let Some(mut material) = materials.get_mut(&draw.material) {
            material.uv_rect = image.region.uv_rect();
            material.control = Vec4::new(*elapsed, image.flip_bits() as f32, EFFECT_STRENGTH, source.seed);
            material.tint.w = image.opacity;
            material.frame_rect = image.content_rect();
            material.skin_tiles = skin_tiles(image.size, material.frame_rect);
            material.color_texture = image.image;
        }
    }
}

/// Remove orphaned sibling overlays if their source entity despawns before the
/// room-scoped cleanup runs.
pub fn cleanup_puppy_slug_deep_dream_overlays(
    mut commands: Commands,
    sources: Query<(Entity, &PuppySlugDeepDreamSource)>,
    overlays: Query<(Entity, &PuppySlugDeepDreamOverlay)>,
) {
    for (overlay_entity, overlay) in &overlays {
        if sources.get(overlay.source).is_err() {
            commands.entity(overlay_entity).despawn();
        }
    }
    for (entity, source) in &sources {
        if overlays.get(source.overlay).is_err() {
            commands.entity(entity).remove::<PuppySlugDeepDreamSource>();
        }
    }
}

/// `haystack.to_lowercase().contains(needle)` without the allocation.
///
/// `needle` must already be lowercase ASCII — it is a literal at both call
/// sites, so this is a compile-time-checkable precondition rather than a
/// runtime one, and asserting it would cost more than the comparison.
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let needle = needle.as_bytes();
    let haystack = haystack.as_bytes();
    if needle.is_empty() || haystack.len() < needle.len() {
        return needle.is_empty();
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

fn puppy_slug_seed(
    id: &str,
    room: Option<LiveRoomInstance>,
    actor_render: &ambition_sim_view::ActorRenderIndex,
) -> Option<f32> {
    let actor = actor_render.get_in(id, room)?;
    // Name + dream participation both come from the identity read-model.
    // Peaceful actors carry the peaceful default tuning (dream_seed = None),
    // so reading it directly already excludes them from the dream pass.
    let name = actor.name.as_str();
    let dream_seed = actor.dream_seed;
    // Dream participation is authored data (the archetype's dream_seed) with
    // the name heuristics kept as fallback.
    //
    // ⛔ NOT `name.to_ascii_lowercase()`. This runs for every candidate actor
    // EVERY FRAME — the caller's query is "every `FeatureVisual` that is not a
    // player, not a prop, and not already a dream source" — so lowercasing
    // allocated a fresh `String` per actor per frame purely to discover that
    // the actor is not a puppy slug. ⭐ And it allocated even when
    // `dream_seed.is_some()` already settled the question, because the
    // lowercase ran before the short circuit could.
    let is_slug = dream_seed.is_some()
        || contains_ignore_ascii_case(name, "puppy")
        || contains_ignore_ascii_case(name, "slug");
    if is_slug {
        Some(seed_from_id(name) * 0.63 + dream_seed.unwrap_or(0.0))
    } else {
        None
    }
}

/// The world transform of a unit-quad mesh sibling that covers a sprite drawn
/// at `source` with `anchor` and `render_size`, `z_bias` in front of it. Shared
/// by the content overlays that draw over an actor's sprite.
pub(crate) fn sibling_quad_transform(source: &Transform, anchor: Option<Vec2>, render_size: Vec2, z_bias: f32) -> Transform {
    let mut transform = ambition_sprite_fx::place_anchored_quad(source, anchor.unwrap_or(Vec2::ZERO), render_size);
    transform.translation.z += z_bias;
    transform
}

fn seed_from_id(id: &str) -> f32 {
    let mut hash: u32 = 0x811c9dc5;
    for byte in id.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    (hash & 0x00ff_ffff) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::sibling_quad_transform;
    use bevy::math::{Quat, Vec2, Vec3};
    use bevy::transform::components::Transform;

    #[test]
    fn a_reflected_sprites_overlay_covers_the_scaled_frame() {
        let sprite = Transform::from_xyz(4.0, 9.0, 10.0)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(-0.5, 2.0, 1.0));
        let quad = sibling_quad_transform(
            &sprite,
            Some(Vec2::new(0.25, -0.5)),
            Vec2::new(56.0, 22.0),
            0.9,
        );
        assert!(quad.transform_point(Vec3::new(-0.5, 0.5, 0.0))
            .abs_diff_eq(Vec3::new(-40.0, 30.0, 10.9), 1e-4));
        assert!(quad.transform_point(Vec3::new(0.5, -0.5, 0.0))
            .abs_diff_eq(Vec3::new(4.0, 2.0, 10.9), 1e-4));
    }
}
