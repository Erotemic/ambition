//! Fire on the current body appearance.

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, PresentationOf, RoomFreeze, SessionScopedEntity, SessionSpawnScope,
    SpawnSessionScopedExt,
};
use ambition_sprite_fx::{place_anchored_quad, sprite_frame_basis};
use ambition_sprite_sheet::character::rigged::{
    ComposedBodyDemand, ComposedBodyDemandSet, FrameInSprite,
};
use ambition_vfx::ignition::{FlameDirection, FlamePalette, IgnitionLook, IgnitionSources};
use bevy::{
    image::TextureAtlasLayout,
    prelude::*,
    reflect::TypePath,
    render::{RenderApp, render_resource::AsBindGroup},
    shader::ShaderRef,
    sprite::Anchor,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use super::actors::rigged::RiggedPresentedBy;
use super::planar_mesh::{PlanarUnitQuad, PreparedPlanarMesh, install_planar_mesh_2d};

const BODY_RIM_DEPTH: f32 = 0.7;
const _: () = assert!(BODY_RIM_DEPTH < super::hit_flash::FLASH_OVERLAY_Z_BIAS);

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    ambition_sprite_fx::install_mesh_fragment_shader(app);
    bevy::asset::embedded_asset!(app, "ignition.wgsl");
    app.init_resource::<PlanarUnitQuad>()
        .add_plugins(Material2dPlugin::<IgnitionMaterial>::default());
    install_planar_mesh_2d::<IgnitionMaterial>(app);
    #[cfg(feature = "card_view")]
    super::card_view::install_card_mesh_material::<IgnitionMaterial>(app);

    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    app.add_systems(
        Update,
        declare_ignition_demand
            .after(super::BossOverlaySet)
            .in_set(ComposedBodyDemandSet)
            .in_set(Platformer2dSimulationPhase::PresentationVisualSync)
            .run_if(
                any_with_component::<IgnitionSources>
                    .or_else(any_with_component::<IgnitionOverlay>),
            ),
    );
    app.add_systems(
        Update,
        sync_ignition
            .after(super::BossOverlaySet)
            .after(super::ActorOverlaySet)
            .after(super::actors::animate_props)
            .after(super::actors::rigged::RiggedDriveSet)
            .in_set(super::BodyOwnedDrawableSync)
            .in_set(Platformer2dSimulationPhase::PresentationVisualSync)
            .run_if(
                any_with_component::<IgnitionSources>
                    .or_else(any_with_component::<IgnitionOverlay>),
            ),
    );
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
struct IgnitionMaterial {
    #[uniform(0)]
    uv_rect: Vec4,
    #[uniform(1)]
    bounds: Vec4,
    #[uniform(2)]
    frame: Vec4,
    #[uniform(3)]
    flow: Vec4,
    #[uniform(4)]
    edge: Vec4,
    #[uniform(5)]
    middle: Vec4,
    #[uniform(6)]
    core: Vec4,
    #[texture(7)]
    #[sampler(8)]
    image: Handle<Image>,
}

impl Material2d for IgnitionMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/ignition.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl super::card_view::CardMaterialSource for IgnitionMaterial {}

#[derive(Component)]
struct IgnitionOverlay {
    time: f32,
    intensity: f32,
    palette: FlamePalette,
    look: IgnitionLook,
}

impl IgnitionOverlay {
    fn new(look: IgnitionLook, seed: f32) -> Self {
        Self {
            time: seed,
            intensity: 0.0,
            palette: look.palette,
            look,
        }
    }

    fn advance(&mut self, desired: Option<(IgnitionLook, f32)>, dt: f32) {
        let intensity = desired.map_or(0.0, |(look, intensity)| {
            self.look = look;
            intensity
        });
        let duration = if intensity > self.intensity {
            self.look.rise_s
        } else {
            self.look.fade_s
        };
        self.intensity = if duration == 0.0 {
            intensity
        } else {
            let step = dt / duration;
            self.intensity + (intensity - self.intensity).clamp(-step, step)
        };
        let mix_palette = |from: [f32; 3], to: [f32; 3]| {
            let step = 1.1 * dt;
            std::array::from_fn(|i| from[i] + (to[i] - from[i]).clamp(-step, step))
        };
        self.palette = FlamePalette {
            edge: mix_palette(self.palette.edge, self.look.palette.edge),
            middle: mix_palette(self.palette.middle, self.look.palette.middle),
            core: mix_palette(self.palette.core, self.look.palette.core),
        };
        self.time = (self.time + dt * self.look.flow_speed).rem_euclid(3600.0);
    }
}

#[derive(bevy::ecs::query::QueryData)]
struct EmitterBody {
    transform: &'static Transform,
    sprite: &'static Sprite,
    anchor: Option<&'static Anchor>,
    visibility: Option<&'static Visibility>,
    owner: Option<&'static SessionScopedEntity>,
    room: Option<&'static InRoomInstance>,
    composed: Option<&'static FrameInSprite>,
}

fn declare_ignition_demand(
    sources: Query<(Entity, &IgnitionSources), With<RiggedPresentedBy>>,
    fading: Query<(&PresentationOf, &IgnitionOverlay)>,
    rigged: Query<(), With<RiggedPresentedBy>>,
    mut demand: ResMut<ComposedBodyDemand>,
) {
    for (body, sources) in &sources {
        if sources.winner().is_some() {
            demand.declare(body);
        }
    }
    for (body, overlay) in &fading {
        if overlay.intensity > 0.001 && rigged.contains(body.0) {
            demand.declare(body.0);
        }
    }
}

fn sample_sprite(
    body: &EmitterBodyItem<'_, '_>,
    flames: &IgnitionOverlay,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
) -> Option<(Transform, IgnitionMaterial)> {
    let sprite = body.sprite;
    let opacity = sprite.color.alpha();
    if body.visibility == Some(&Visibility::Hidden)
        || opacity <= 0.0
        || sprite.image == ambition_sprite_sheet::character::NO_BAKED_IMAGE
    {
        return None;
    }
    let basis = sprite_frame_basis(sprite, layouts, images)?;
    let physical = basis.size * body.transform.scale.truncate().abs();
    if !physical.is_finite() || physical.min_element() <= 0.0001 {
        return None;
    }
    let aspect = physical.x / physical.y;
    let down = match flames.look.direction {
        FlameDirection::GravityUp | FlameDirection::BodyUp => Vec2::Y,
        FlameDirection::WorldUp => {
            let local_down = (body.transform.rotation.inverse() * Vec3::NEG_Y).truncate();
            (local_down * body.transform.scale.truncate().signum() * Vec2::new(1.0, -1.0))
                .normalize_or_zero()
        }
    };
    let right = Vec2::new(down.y, -down.x);
    let visible_height = body
        .composed
        .map_or(1.0, |region| region.max.y - region.min.y);
    let reach = flames.look.reach * flames.intensity * visible_height;
    let square_to_sprite = Vec2::new(1.0 / aspect, 1.0);
    let displaced = (-down + right * flames.look.lean) * reach * square_to_sprite;
    let margin = right.abs() * (0.092 * square_to_sprite);
    let lo = displaced.min(Vec2::ZERO) - margin;
    let hi = Vec2::ONE + displaced.max(Vec2::ZERO) + margin;
    let span = hi - lo;
    let sprite_anchor = body.anchor.map_or(Vec2::ZERO, |anchor| anchor.0);
    let center = ((lo + hi) * 0.5 - Vec2::splat(0.5)) * Vec2::new(1.0, -1.0);
    let mut transform = place_anchored_quad(
        body.transform,
        (sprite_anchor - center) / span,
        basis.size * span,
    );
    transform.translation.z += BODY_RIM_DEPTH;

    let palette = flames.palette;
    Some((
        transform,
        IgnitionMaterial {
            uv_rect: basis.uv_rect,
            bounds: Vec4::new(lo.x, lo.y, span.x, span.y),
            frame: Vec4::new(
                aspect,
                opacity,
                sprite.flip_x as u8 as f32,
                sprite.flip_y as u8 as f32,
            ),
            flow: Vec4::new(down.x, down.y, reach, flames.time),
            edge: Vec3::from_array(palette.edge).extend(flames.look.lean),
            middle: Vec3::from_array(palette.middle)
                .extend(flames.look.rim_strength * flames.intensity.min(1.0)),
            core: Vec3::from_array(palette.core)
                .extend(flames.look.body_glow * flames.intensity.min(1.0)),
            image: sprite.image.clone(),
        },
    ))
}

fn sync_ignition(
    mut commands: Commands,
    candidates: Query<(Entity, &IgnitionSources)>,
    bodies: Query<EmitterBody, Without<IgnitionOverlay>>,
    mut overlays: Query<(
        Entity,
        &PresentationOf,
        &PreparedPlanarMesh<IgnitionMaterial>,
        &mut IgnitionOverlay,
        &mut Transform,
        &mut Visibility,
    )>,
    clock: ambition_time::PresentationTime,
    pace: RoomFreeze,
    layouts: Res<Assets<TextureAtlasLayout>>,
    images: Res<Assets<Image>>,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<IgnitionMaterial>>,
    mut drawn: Local<bevy::platform::collections::HashSet<Entity>>,
) {
    drawn.clear();
    let room_scale = pace.for_bodies();
    let dt = clock.scaled_dt();
    for (entity, owner, draw, mut flames, mut transform, mut visibility) in &mut overlays {
        let Ok(body) = bodies.get(owner.0) else {
            materials.remove(draw.material.id());
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert(owner.0);
        let desired = candidates
            .get(owner.0)
            .ok()
            .and_then(|(_, sources)| sources.winner())
            .map(|(_, intent)| (intent.look, intent.intensity));
        flames.advance(desired, dt * room_scale(owner.0));
        if desired.is_none() && flames.intensity < 0.001 {
            materials.remove(draw.material.id());
            commands.entity(entity).despawn();
            continue;
        }
        let sample = (flames.intensity > 0.001)
            .then(|| sample_sprite(&body, &flames, &layouts, &images))
            .flatten();
        if let Some((placed, material)) = sample {
            transform.set_if_neq(placed);
            visibility.set_if_neq(Visibility::Inherited);
            if materials.get(&draw.material) != Some(&material) {
                if let Some(mut current) = materials.get_mut(&draw.material) {
                    *current = material;
                }
            }
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    for (entity, sources) in &candidates {
        if drawn.contains(&entity) {
            continue;
        }
        let (Ok(body), Some((_, intent))) = (bodies.get(entity), sources.winner()) else {
            continue;
        };
        let seed = (entity.index().index().wrapping_mul(0x9e3779b9) >> 16) as f32 / 521.0;
        let mut flames = IgnitionOverlay::new(intent.look, seed);
        flames.advance(
            Some((intent.look, intent.intensity)),
            dt * room_scale(entity),
        );
        let Some((transform, material)) = sample_sprite(&body, &flames, &layouts, &images) else {
            continue;
        };
        let scope = SessionSpawnScope::new(body.owner.map(|owner| owner.0))
            .in_room(body.room.map(|room| room.0));
        let drawable = (
            quad.prepare(materials.add(material)),
            transform,
            Visibility::Inherited,
            flames,
            PresentationOf(entity),
            super::RoomVisual,
            Name::new("Ignition"),
        );
        #[cfg(feature = "portal_render")]
        let drawable = (
            drawable,
            ambition_portal2d_presentation::PortalDrawnWith(entity),
        );
        commands.spawn_session_scoped(scope, drawable);
    }
}
