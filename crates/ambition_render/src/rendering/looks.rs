//! Draw the looks that a game states as rows
//! ([`ambition_platformer2d_world::looks`]).
//!
//! A look replaces the picture of a body or a prop: a quad over it draws the
//! current image through the look, and the picture under it is almost clear.
//! It is not fully clear, so the opacity that the body has for other reasons
//! can still be read from it.

use ambition_characters::actor::{CharacterForm, WornSkin};
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, PlayerVisual, RoomVisual, SessionScopedEntity, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_platformer2d_world::looks::{look_of_cast, Look, LookEffect, Looks, MAX_EFFECTS, SHADER_PRELUDE};
use ambition_platformer2d_world::scoped_rules::DeclaredRules;
use ambition_projectiles::ProjectileVisualId;
use ambition_sim_view::{BodyStatusFacts, FeatureViewIndex};
use ambition_sprite_sheet::character::rigged::{ComposedBodyDemand, ComposedBodyDemandSet};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::Shader;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dKey};

use super::body_image::{BodyImageReader, BodySurfaceOverlay, WithBodyImageSource};
use super::projectile_visuals::ProjectileVisual;
use super::planar_mesh::{install_planar_material, PlanarUnitQuad, PreparedPlanarMesh};
use super::world::PropTile;
use super::{ActorOverlaySet, BodyOwnedDrawableSync, CharacterAnimation, FeatureVisual, PropVisual, SpriteVisualSync, WorldSpriteRaster};

/// What is left of the picture under a look.
const RESIDUAL: f32 = 1.0 / 256.0;
const DEPTH: f32 = 0.4;

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct LookUniform {
    image_rect: Vec4,
    picture_rect: Vec4,
    now: Vec4,
    body: Vec4,
    grow: Vec4,
    effects: [Vec4; MAX_EFFECTS],
    colors: [Vec4; MAX_EFFECTS],
    params: [Vec4; 2],
}

/// One material for each look: the fragment shader comes from its key.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
#[bind_group_data(LookShader)]
pub struct LookMaterial {
    #[uniform(0)]
    row: LookUniform,
    #[texture(1)]
    #[sampler(2)]
    image: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    picture: Option<Handle<Image>>,
    shader: Handle<Shader>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LookShader(Handle<Shader>);

impl From<&LookMaterial> for LookShader {
    fn from(material: &LookMaterial) -> Self {
        Self(material.shader.clone())
    }
}

impl Material2d for LookMaterial {
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader = key.bind_group_data.0;
        }
        Ok(())
    }
}

#[cfg(feature = "card_view")]
impl super::card_view::CardMaterialSource for LookMaterial {
    fn card_fragment(data: &LookShader) -> Option<Handle<Shader>> {
        Some(data.0.clone())
    }
}

/// The shader of each look, made from the author's text once.
#[derive(Resource, Default)]
struct LookShaderTexts(HashMap<Option<std::sync::Arc<str>>, Handle<Shader>>);

impl LookShaderTexts {
    fn of(&mut self, look: &Look, shaders: &mut Assets<Shader>) -> Handle<Shader> {
        self.0.entry(look.shader.clone()).or_insert_with(|| {
            let text = look.shader.as_deref().unwrap_or(include_str!("looks/mix.wgsl"));
            let whole = format!("{SHADER_PRELUDE}{text}\n{}", include_str!("looks/draw.wgsl"));
            shaders.add(Shader::from_wgsl(whole, format!("look {}", look.row.shader.as_deref().unwrap_or("mix"))))
        }).clone()
    }
}

/// The second picture of each look that has one, by its path.
#[derive(Resource, Default)]
struct LookPictures(HashMap<String, Handle<Image>>);

impl LookPictures {
    fn of(&self, look: &Look) -> Option<Handle<Image>> {
        self.0.get(look.row.picture.as_ref()?).cloned()
    }

    /// Whether the look can be drawn now. It asks for the picture that it needs.
    fn ready(&mut self, look: &Look, assets: &AssetServer, images: &Assets<Image>) -> bool {
        let Some(path) = &look.row.picture else { return true };
        let picture = self.0.entry(path.clone()).or_insert_with(|| assets.load(path.clone()));
        images.contains(&*picture)
    }
}

/// A picture that has a look, or had one until it is gone.
#[derive(Component, Debug)]
struct Worn {
    look: Look,
    amount: f32,
    time: f32,
    /// The alpha of the picture without the look, and what this wrote.
    alpha: f32,
    written: f32,
}

#[derive(Component, Debug)]
#[relationship_target(relationship = LookQuad, linked_spawn)]
struct WornQuad(Entity);

#[derive(Component, Debug)]
#[relationship(relationship_target = WornQuad)]
struct LookQuad(Entity);

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    install_planar_material::<LookMaterial>(app);
    #[cfg(feature = "card_view")]
    super::card_view::install_card_mesh_material::<LookMaterial>(app);
    app.init_resource::<LookShaderTexts>().init_resource::<LookPictures>();
    app.add_systems(
        Update,
        wear.after(CharacterAnimation).after(super::actors::animate_props).after(super::projectile_visuals::sync_projectile_visuals).in_set(ComposedBodyDemandSet).in_set(SpriteVisualSync)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync),
    );
    bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<With<Worn>>(), |app| {
        app.add_systems(Update, (attach, draw).chain().in_set(ActorOverlaySet).in_set(BodyOwnedDrawableSync));
    });
}

type Pictures<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static FeatureVisual>, Has<PlayerVisual>, Option<&'static PropVisual>, Option<&'static ProjectileVisualId>, Option<&'static mut Worn>, WorldSpriteRaster),
    (WithBodyImageSource, Without<PropTile>, Or<(With<FeatureVisual>, With<PlayerVisual>, With<PropVisual>, With<ProjectileVisual>)>),
>;

/// Give each picture the look that it has now, and hide what is under it.
#[allow(clippy::too_many_arguments)]
fn wear(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    rules: RulesOf<Looks>,
    declared: Option<Res<DeclaredRules<Looks>>>,
    rooms: LiveRooms,
    features: Option<Res<FeatureViewIndex>>,
    statuses: BodyStatusFacts,
    characters: Query<(&CharacterForm, Option<&WornSkin>)>,
    mut demand: ResMut<ComposedBodyDemand>,
    mut pictures: Pictures,
    mut engine: Local<Looks>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
    (mut second, assets, images): (ResMut<LookPictures>, Res<AssetServer>, Res<Assets<Image>>),
) {
    let plain = quality.is_some_and(|quality| !quality.budget.shaders.allow_expensive_materials);
    let engine = &mut *engine;
    let dt = time.wall_dt().clamp(0.0, 0.1);
    for (entity, feature, player, prop, shot, worn, mut raster) in &mut pictures {
        let room = rooms.of(entity);
        let looks = rules.in_live_room(room).unwrap_or(engine);
        let wanted = if let Some(prop) = prop {
            looks.of_prop(&prop.kind)
        } else if let Some(shot) = shot {
            // A shot keeps its look in the room of another game, as it keeps its art.
            looks.of_projectile(shot.as_str())
                .or_else(|| declared.as_ref()?.declared().find_map(|looks| looks.of_projectile(shot.as_str())))
        } else {
            let body = if player { Some(entity) } else {
                feature.and_then(|feature| features.as_ref()?.source_in(&feature.id, room))
            };
            body.and_then(|body| {
                let form = characters.get(body).ok();
                let holds = |kind: &str| statuses.holds(body, kind);
                let skin = form.and_then(|(_, skin)| skin).and_then(|skin| looks.of_body(Some(skin.id()), holds));
                let cast = |id: &str| declared.as_ref().and_then(|declared| look_of_cast(declared, id));
                skin.or_else(|| looks.of_body(form.map(|(form, _)| form.id()), holds))
                    .or_else(|| form.and_then(|(form, skin)| skin.and_then(|skin| cast(skin.id())).or_else(|| cast(form.id()))))
            })
        };
        let wanted = wanted.map(|look| drawn(look, plain)).filter(|look| second.ready(look, &assets, &images));
        let Some(mut worn) = worn else {
            if let Some(look) = wanted {
                commands.entity(entity).try_insert(Worn { look, amount: 0.0, time: 0.0, alpha: 1.0, written: f32::NAN });
            }
            continue;
        };
        let is_wanted = wanted.is_some();
        if let Some(look) = wanted.filter(|look| worn.look != *look) { worn.look = look; }
        let step = if worn.look.row.fade_s > 0.0 { dt / worn.look.row.fade_s } else { 1.0 };
        worn.amount = (worn.amount + if is_wanted { step } else { -step }).clamp(0.0, 1.0);
        worn.time = (worn.time + dt) % 3600.0;
        let gone = !is_wanted && worn.amount <= 0.0;
        // The animators write the colour again each frame, and a prop that
        // does not move keeps what was written here.
        let (before, mut alpha, mut written) = (worn.written, worn.alpha, worn.written);
        let told = std::cell::Cell::new((alpha, written));
        raster.tint(|color| {
            let now = color.alpha();
            let own = if now == before { alpha } else { now };
            let left = if gone { own } else { own * RESIDUAL };
            told.set((own, left));
            color.with_alpha(left)
        });
        (alpha, written) = told.get();
        (worn.alpha, worn.written) = (alpha, written);
        if gone {
            commands.entity(entity).try_remove::<(Worn, WornQuad)>();
        } else if prop.is_none() && shot.is_none() {
            // A body of parts is one image under a look.
            demand.declare(entity);
        }
    }
}

/// A look as this machine draws it.
fn drawn(look: &Look, plain: bool) -> Look {
    let costly = look.shader.is_some() || look.row.mix.iter().any(|effect| matches!(effect, LookEffect::Glow { .. }));
    match look.row.plain.filter(|_| plain && costly) {
        Some(color) => {
            let mut look = look.clone();
            look.shader = None;
            (look.row.shader, look.row.picture, look.row.mix, look.row.reach) = (None, None, vec![LookEffect::Tint(color)], 0.0);
            // The colours of the shader would be drawn in place of the tint.
            look.row.colors.clear();
            look
        }
        None => look.clone(),
    }
}

fn attach(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut texts: ResMut<LookShaderTexts>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<LookMaterial>>,
    second: Res<LookPictures>,
    sources: Query<(Entity, &Worn, Option<&SessionScopedEntity>, Option<&InRoomInstance>), Without<WornQuad>>,
) {
    for (source, worn, session, room) in &sources {
        let shader = texts.of(&worn.look, &mut shaders);
        let material = materials.add(LookMaterial { row: LookUniform::default(), image: Handle::default(), picture: second.of(&worn.look), shader });
        let scope = SessionSpawnScope::new(session.map(|owner| owner.0)).in_room(room.map(|room| room.0));
        commands.spawn_session_scoped(scope, (
            Name::new("Look"), RoomVisual, quad.prepare(material), Transform::IDENTITY, Visibility::Hidden,
            BodySurfaceOverlay::for_body(source), LookQuad(source),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    images: BodyImageReader,
    rooms: LiveRooms,
    worn: Query<&Worn>,
    mut quads: Query<(Entity, &LookQuad, &mut Transform, &mut Visibility, &PreparedPlanarMesh<LookMaterial>), With<BodySurfaceOverlay>>,
    mut texts: ResMut<LookShaderTexts>,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<LookMaterial>>,
    second: Res<LookPictures>,
) {
    for (entity, quad, mut transform, mut visibility, mesh) in &mut quads {
        let source = quad.0;
        let Some(worn) = worn.get(source).ok().filter(|_| rooms.of(entity) == rooms.of(source)) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        let Some(image) = images.get(source) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (look, row) = (&worn.look, &worn.look.row);
        let content = image.content_rect();
        let grow = (image.size + 2.0 * look.reach()) / image.size.max(Vec2::splat(1e-3));
        let still = look.shader.is_none() && !row.mix.iter().any(|effect| matches!(effect,
            LookEffect::Wave { .. } | LookEffect::Flash { .. }) || matches!(effect, LookEffect::Glow { pulse_hz, .. } if *pulse_hz > 0.0));
        let mut uniform = LookUniform {
            image_rect: image.region.uv_rect(),
            picture_rect: content,
            now: Vec4::new(if still { 0.0 } else { worn.time }, f32::from(image.flip_bits()), worn.amount, (image.opacity / RESIDUAL).clamp(0.0, 1.0)),
            body: (image.size * (content.zw() - content.xy())).extend(seed(source)).extend(row.mix.len() as f32),
            grow: grow.extend(0.0).extend(0.0),
            ..default()
        };
        for (slot, effect) in row.mix.iter().take(MAX_EFFECTS).enumerate() {
            let (numbers, ink) = effect.encoded();
            uniform.effects[slot] = Vec4::from_array(numbers);
            uniform.colors[slot] = linear(ink);
        }
        for (slot, ink) in row.colors.iter().take(MAX_EFFECTS).enumerate() {
            uniform.colors[slot] = linear(ink.0);
        }
        for (slot, number) in row.params.iter().take(8).enumerate() {
            uniform.params[slot / 4][slot % 4] = *number;
        }
        let mut place = image.overlay_transform(DEPTH);
        place.scale.x *= grow.x;
        place.scale.y *= grow.y;
        transform.set_if_neq(place);
        let next = LookMaterial { row: uniform, image: image.image, picture: second.of(look), shader: texts.of(look, &mut shaders) };
        if materials.get(&mesh.material).is_some_and(|now| *now != next) {
            if let Some(mut material) = materials.get_mut(&mesh.material) { *material = next; }
        }
        visibility.set_if_neq(Visibility::Visible);
    }
}

fn linear([r, g, b, a]: [f32; 4]) -> Vec4 {
    LinearRgba::from(Color::srgba(r, g, b, a)).to_vec4()
}

/// So that two bodies side by side do not move as one.
fn seed(entity: Entity) -> f32 {
    (entity.index().index() as f32 * 0.618_034).fract()
}
