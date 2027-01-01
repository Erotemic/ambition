use bevy::platform::collections::{HashMap, HashSet};

use ambition_platformer2d_core::config::{WORLD_Z_BLOCK, WORLD_Z_DUMMY};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRooms, PresentationOf};
#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::{PortalCarryOrder, PortalConeMesh, PortalGlow};
use bevy::app::AppLabel;
use bevy::asset::AssetEventSystems;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::ecs::system::{SystemParam, SystemParamItem};
use bevy::mesh::{MeshTag, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::erased_render_asset::prepare_erased_assets;
use bevy::render::render_asset::prepare_assets;
use bevy::render::render_resource::{
    AsBindGroup, AsBindGroupError, BindGroupLayout, BindGroupLayoutEntry, BlendState, RenderPipelineDescriptor,
    SpecializedMeshPipelineError, UnpreparedBindGroup,
};
use bevy::render::renderer::RenderDevice;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp};
#[cfg(not(target_os = "android"))]
use bevy::render::{
    render_phase::ViewSortedRenderPhases, render_resource::PipelineCache,
    renderer::render_system, RenderSystems,
};
#[cfg(not(target_os = "android"))]
use bevy::{core_pipeline::core_3d::Transparent3d, pbr::RenderMaterialInstances};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, ColorMaterial, Material2d};
use bevy::transform::TransformSystems;

use super::{EARTH_BEHIND_SKIN, FLASH_STEP, FlatCardMaterial, TERRAIN_DEPTH, sprite_material};
use super::{CardBodyRepresentation, CardDepth, CardRootDepths, CardScope, CardViewSettings, RetainedEntities};
#[cfg(feature = "portal_render")]
use super::{platform_card_depth, HeldArtOf, MovingPlatformVisual, PlatformLooks, WornGearVisual};
use super::paint_order::CardPaintDepth;
#[cfg(not(target_os = "android"))]
use crate::folded_mesh::AddedLightMaterial;
#[cfg(not(target_os = "android"))]
use crate::rendering::hit_flash::{finish_flash_pipelines, FlashIsDrawn, HitFlashMaterial};
use crate::rendering::body_image::BodyPartSurface;
use crate::rendering::planar_mesh::{any_asset, sleep_until_painted, PreparedPlanarMesh};
use crate::rendering::chain_skin::ChainEarth;
use crate::rendering::painted_tiles::PaintedMesh;
use crate::rendering::terrain_skin::TerrainSkinMesh;
use crate::rendering::world::RoomGrid;

#[derive(Component)]
pub(super) struct CardWorldMesh;

#[derive(SystemSet, Debug, Clone, Eq, PartialEq, Hash)]
pub(super) struct CardWorldMeshSet;

/// The systems that put the skins on cards. One condition stands before all.
#[derive(SystemSet, Debug, Clone, Eq, PartialEq, Hash)]
struct CardSkinSet;

#[derive(SystemSet, Debug, Clone, Eq, PartialEq, Hash)]
struct CardTextureBindings;

pub(super) fn install(app: &mut App) {
    app.configure_sets(
        PostUpdate,
        CardWorldMeshSet
            .after(super::super::far_art::FarArtSet)
            .after(TransformSystems::Propagate)
            .after(VisibilitySystems::VisibilityPropagate)
            .before(AssetEventSystems)
            .before(VisibilitySystems::CheckVisibility),
    );
    install_card_skin_condition(app);
    app.add_systems(
        PostUpdate,
        realize_color_meshes
            .in_set(CardSkinSet)
            .in_set(CardWorldMeshSet),
    );
    if app.get_sub_app(RenderApp).is_some() {
        prepare_card_material_after_image::<StandardMaterial>(app);
        install_card_mesh_material::<ambition_sprite_fx::SpriteFxMaterial>(app);
        install_card_mesh_material::<crate::rendering::darkness::DarknessMaterial>(app);
        install_card_mesh_material::<crate::bubble_shield_fx::BubbleShieldFxMaterial>(app);
        install_card_mesh_material::<crate::gate_portal_fx::GatePortalFxMaterial>(app);
        install_card_mesh_material::<crate::rendering::daylight::DaylightMaterial>(app);
        install_card_mesh_material::<crate::rendering::daylight::LampGlowMaterial>(app);
        #[cfg(not(target_os = "android"))]
        {
            install_card_mesh_material::<AddedLightMaterial>(app);
            install_card_mesh_material::<crate::rendering::actor_glow::ActorGlowMaterial>(app);
            install_card_mesh_material::<HitFlashMaterial>(app);
            install_card_mesh_material::<crate::rendering::rain::on_bodies::RainOnBodyMaterial>(app);
            if let Some(render) = app.get_sub_app_mut(RenderApp) {
                render.init_resource::<FlashIsDrawn>().add_systems(
                    Render,
                    finish_card_flash_pipelines.in_set(RenderSystems::Render).before(render_system),
                );
            }
        }
        #[cfg(feature = "portal_render")]
        {
            install_card_mesh_material::<ambition_portal2d_presentation::PortalGlowMaterial>(app);
            install_card_mesh_material::<ambition_portal2d_presentation::PortalClipMaterial>(app);
        }
    }
}

#[cfg(not(target_os = "android"))]
fn finish_card_flash_pipelines(
    drawn: Res<FlashIsDrawn>,
    instances: Res<RenderMaterialInstances>,
    phases: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut pipelines: ResMut<PipelineCache>,
) {
    if drawn.0 {
        let flash = std::any::TypeId::of::<CardMaterial<HitFlashMaterial>>();
        finish_flash_pipelines(&phases, &mut pipelines, |entity| {
            instances.instances.get(&entity).is_some_and(|instance| instance.asset_id.type_id() == flash)
        });
    }
}

/// A planar material with a fragment shader for the card output.
pub trait CardMaterialSource: Material2d + PartialEq {
    /// Select the card render pass for this surface.
    fn card_alpha_mode(&self) -> AlphaMode {
        match self.alpha_mode() {
            AlphaMode2d::Opaque => AlphaMode::Opaque,
            AlphaMode2d::Mask(cutoff) => AlphaMode::Mask(cutoff),
            AlphaMode2d::Blend => AlphaMode::Blend,
        }
    }

    /// A fragment shader that the material chooses for each of its looks.
    fn card_fragment(_data: &Self::Data) -> Option<Handle<bevy::shader::Shader>> {
        None
    }

    /// A blend state other than the material's alpha mode.
    fn card_blend() -> Option<BlendState> {
        None
    }

    /// Check whether this material needs a card for the current subject.
    /// A material such as a terrain skin can have no body as its subject.
    fn draws_on_card(&self, _body: Option<CardBodyRepresentation>, _part: Option<usize>) -> bool {
        true
    }

    /// Keep the source's paint order across bodies. Use this for light that
    /// can reach other bodies and has its own place in the room's draw order.
    fn paints_in_scene_order(&self) -> bool {
        false
    }

    /// Bind the capture that draws native 3D meshes.
    #[cfg(feature = "portal_render")]
    fn with_spatial_window(&self, _image: &Handle<Image>) -> Option<Self> {
        None
    }
}

impl CardMaterialSource for ambition_sprite_fx::SpriteFxMaterial {}
impl CardMaterialSource for crate::rendering::darkness::DarknessMaterial {}
impl CardMaterialSource for crate::bubble_shield_fx::BubbleShieldFxMaterial {}
impl CardMaterialSource for crate::gate_portal_fx::GatePortalFxMaterial {}
#[cfg(not(target_os = "android"))]
impl CardMaterialSource for AddedLightMaterial {
    fn card_blend() -> Option<BlendState> {
        Some(Self::BLEND)
    }
}
#[cfg(feature = "portal_render")]
impl CardMaterialSource for ambition_portal2d_presentation::PortalGlowMaterial {}
#[cfg(feature = "portal_render")]
impl CardMaterialSource for ambition_portal2d_presentation::PortalClipMaterial {
    fn card_alpha_mode(&self) -> AlphaMode {
        // A window and its exit pieces share one plane and use paint order.
        AlphaMode::Blend
    }

    fn with_spatial_window(&self, image: &Handle<Image>) -> Option<Self> {
        Some(self.clone().with_spatial_capture(image.clone()))
    }
}

/// A game's material can come to an app that has no card view.
fn install_card_skin_condition(app: &mut App) {
    struct CardSkinCondition;
    impl Plugin for CardSkinCondition {
        fn build(&self, app: &mut App) {
            app.configure_sets(PostUpdate, CardSkinSet.run_if(cards_are_visible_or_were));
        }
    }
    if !app.is_plugin_added::<CardSkinCondition>() {
        app.add_plugins(CardSkinCondition);
    }
}

/// Draw a planar material with the same bindings in the card view. Its fragment
/// shader must accept the 3D vertex output when `AMBITION_CARD_MESH` is set.
pub fn install_card_mesh_material<M: CardMaterialSource>(app: &mut App)
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    install_card_skin_condition(app);
    let in_use = |world: &World| any_asset::<M>(world) || any_asset::<CardMaterial<M>>(world);
    bevy_system_sleep::sleep_until(app, &[RenderApp.intern()], in_use, |app| {
        #[cfg(feature = "portal_render")]
        super::portal_windows::clipping::register_material::<CardMaterial<M>>(app);
        app.add_plugins(MaterialPlugin::<CardMaterial<M>>::default())
            .add_systems(
                PostUpdate,
                realize_shaded_meshes::<M>
                    .in_set(CardWorldMeshSet)
                    .in_set(CardSkinSet),
            );
        prepare_card_material_after_image::<CardMaterial<M>>(app);
        crate::runtime_census::count_uploads::<CardMaterial<M>>(app);
        crate::runtime_census::measure_card_area::<CardMaterial<M>>(app);
    });
}

/// Install a material of the cards themselves, which sleeps while none exists.
pub(super) fn install_card_material<M: Material>(app: &mut App)
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    sleep_until_painted::<M>(app, |app| {
        #[cfg(feature = "portal_render")]
        super::portal_windows::clipping::register_material::<M>(app);
        app.add_plugins(MaterialPlugin::<M>::default());
        prepare_card_material_after_image::<M>(app);
        crate::runtime_census::count_uploads::<M>(app);
        crate::runtime_census::measure_card_area::<M>(app);
    });
}

fn prepare_card_material_after_image<M: Material>(app: &mut App)
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        // Order the two Bevy systems through an empty set. A capture image and
        // its material can arrive in the same frame.
        render.configure_sets(
            Render,
            CardTextureBindings
                .after(prepare_assets::<GpuImage>)
                .before(prepare_erased_assets::<MeshMaterial3d<M>>),
        );
    }
}

fn cards_are_visible_or_were(
    settings: Option<Res<CardViewSettings>>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    mut previous: Local<bool>,
) -> bool {
    let active = super::wants_card_outputs(settings.as_deref(), !views.is_empty());
    active | std::mem::replace(&mut *previous, active)
}

// The 2D and 3D material plugins each initialize their own asset storage.
#[derive(Asset, TypePath, Clone)]
pub(super) struct CardMaterial<M: Material2d>(#[dependency] pub(super) M);

impl<M: Material2d> AsBindGroup for CardMaterial<M> {
    type Data = M::Data;
    type Param = M::Param;

    fn label() -> &'static str {
        M::label()
    }

    fn bind_group_data(&self) -> Self::Data {
        self.0.bind_group_data()
    }

    fn unprepared_bind_group(
        &self,
        layout: &BindGroupLayout,
        device: &RenderDevice,
        param: &mut SystemParamItem<'_, '_, Self::Param>,
        _force_no_bindless: bool,
    ) -> Result<UnpreparedBindGroup, AsBindGroupError> {
        self.0.unprepared_bind_group(layout, device, param, true)
    }

    fn bind_group_layout_entries(
        device: &RenderDevice,
        _force_no_bindless: bool,
    ) -> Vec<BindGroupLayoutEntry> {
        M::bind_group_layout_entries(device, true)
    }
}

impl<M: CardMaterialSource> Material for CardMaterial<M> {
    fn vertex_shader() -> ShaderRef {
        M::vertex_shader()
    }

    fn fragment_shader() -> ShaderRef {
        M::fragment_shader()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.0.card_alpha_mode()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.label = Some(std::any::type_name::<M>().into());
        descriptor.vertex.shader_defs.push("AMBITION_CARD_MESH".into());
        if let Some(fragment) = &mut descriptor.fragment {
            if let Some(shader) = M::card_fragment(&key.bind_group_data) {
                fragment.shader = shader;
            }
            fragment.shader_defs.push("AMBITION_CARD_MESH".into());
            if let Some(blend) = M::card_blend() {
                for target in fragment.targets.iter_mut().flatten() {
                    target.blend = Some(blend);
                }
            }
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(SystemParam)]
struct MeshProducts<'w, 's, M: Material> {
    commands: Commands<'w, 's>,
    retained: Local<'s, RetainedEntities<Entity>>,
    meshes: Query<
        'w,
        's,
        (
            &'static mut Mesh3d,
            &'static mut MeshMaterial3d<M>,
            &'static mut Transform,
            &'static mut GlobalTransform,
            &'static mut CardPaintDepth,
            &'static mut MeshTag,
        ),
        With<CardWorldMesh>,
    >,
}

impl<M: Material> MeshProducts<'_, '_, M> {
    fn show(
        &mut self,
        source: Entity,
        mesh: &Handle<Mesh>,
        material: &Handle<M>,
        transform: &GlobalTransform,
        skip_culling: bool,
        depth: CardDepth,
        tag: MeshTag,
    ) {
        // Keep the affine transform of a rotated part under a scaled parent.
        let mut matrix = transform.to_matrix();
        matrix.w_axis.z = depth.plane;
        let global = GlobalTransform::from(matrix);
        if let Some(&entity) = self.retained.get(&source) {
            if let Ok((mut drawn_mesh, mut drawn_material, mut transform, mut drawn_global, mut order, mut drawn_tag)) = self.meshes.get_mut(entity) {
                if drawn_mesh.0 != *mesh {
                    drawn_mesh.0 = mesh.clone();
                }
                if drawn_material.0 != *material {
                    drawn_material.0 = material.clone();
                }
                if *drawn_global != global {
                    transform.set_if_neq(global.compute_transform());
                    *drawn_global = global;
                }
                order.set_if_neq(depth.paint);
                drawn_tag.set_if_neq(tag);
                return;
            }
        }
        let mut entity = self
            .commands
            .spawn((
                CardWorldMesh,
                CardScope::Source(source),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                global.compute_transform(),
                global,
                depth.paint,
                tag,
                InheritedVisibility::VISIBLE,
                RenderLayers::none(),
                Name::new("Card world mesh"),
            ));
        if skip_culling {
            entity.insert(NoFrustumCulling);
        }
        self.retained.insert(source, entity.id());
    }
}

fn realize_color_meshes(
    sources: Query<
        (
            Entity,
            Ref<PreparedPlanarMesh<ColorMaterial>>,
            Ref<Transform>,
            Ref<GlobalTransform>,
            Ref<InheritedVisibility>,
            Has<ChainEarth>,
            Has<TerrainSkinMesh>,
            Has<PaintedMesh>,
            Has<NoFrustumCulling>,
            Has<RoomGrid>,
        ),
        Without<CardWorldMesh>,
    >,
    colors: Option<Res<Assets<ColorMaterial>>>,
    materials: Option<ResMut<Assets<FlatCardMaterial>>>,
    mut by_material: Local<HashMap<AssetId<ColorMaterial>, Handle<FlatCardMaterial>>>,
    mut used: Local<HashSet<AssetId<ColorMaterial>>>,
    mut products: MeshProducts<FlatCardMaterial>,
    settings: Option<Res<CardViewSettings>>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    rooms: LiveRooms,
    (depths, areas): (Res<CardRootDepths>, Option<Res<super::painted_area::PaintedAreas>>),
    backdrops: Query<(&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance, &crate::rendering::parallax::PresentedRoomParallax)>,
) {
    if !super::wants_card_outputs(settings.as_deref(), !views.is_empty()) {
        by_material.clear();
        return;
    }
    let (Some(colors), Some(mut materials)) = (colors, materials) else {
        return;
    };
    products.retained.reconcile(&mut products.commands, |entity| {
        sources.get(*entity).is_ok_and(|(_, draw, _, _, visible, ..)| {
            visible.get() && colors.contains(draw.material.id())
        })
    });
    used.clear();
    for (source, draw, local, global, visible, earth, terrain, painted, skip_culling, room_grid) in &sources {
        let Some(color) = colors.get(&draw.material).filter(|_| visible.get()) else {
            continue;
        };
        let id = draw.material.id();
        let first = used.insert(id);
        // The depth of the ground is fixed: its card stays as it is until its
        // source changes. The first card of a material looks at the material.
        let ground = terrain || (painted && local.translation.z < WORLD_Z_DUMMY) || (earth && local.translation.z < WORLD_Z_BLOCK);
        let still = !(draw.is_changed() || local.is_changed() || global.is_changed() || visible.is_changed());
        if ground && still && !first && products.retained.get(&source).is_some() {
            continue;
        }
        // A solid skin of the terrain paints at its physical depth, so the
        // opaque pass can draw it: it hides the scene behind the ground from
        // the GPU.
        let solid = terrain && color.color.alpha() >= 1.0
            && color.texture.as_ref().is_some_and(|skin| areas.as_ref().is_some_and(|areas| areas.is_solid_dressing(skin)));
        let alpha_mode = match color.alpha_mode {
            _ if solid => AlphaMode::Opaque,
            AlphaMode2d::Opaque => AlphaMode::Opaque,
            AlphaMode2d::Mask(cutoff) => AlphaMode::Mask(cutoff),
            AlphaMode2d::Blend => AlphaMode::Blend,
        };
        let make = || FlatCardMaterial {
            uv_transform: color.uv_transform,
            alpha_mode,
            ..sprite_material(color.texture.clone(), color.color)
        };
        let card = by_material.entry(id).or_insert_with(|| materials.add(make()));
        if first
            && materials.get(&*card).is_some_and(|material| {
                material.base_color != color.color
                    || material.base_color_texture != color.texture
                    || material.uv_transform != color.uv_transform
                    || material.alpha_mode != alpha_mode
            })
        {
            if let Some(mut material) = materials.get_mut(&*card) {
                *material = make();
            }
        }
        let depth = if room_grid {
            // The grid fills a room when it has no backdrop: behind every
            // card of the room's backdrop.
            let room = rooms.of(source);
            let backdrop = backdrops.iter().find(|(stamp, _)| Some(stamp.0) == room)
                .and_then(|(_, presented)| presented.deepest_placement());
            CardDepth::on_plane(-backdrop.map_or(2000.0, |depth| (depth + 50.0).max(2000.0)))
        } else if terrain {
            CardDepth::on_plane(TERRAIN_DEPTH + local.translation.z)
        } else if ground && !painted {
            CardDepth::on_plane(TERRAIN_DEPTH - EARTH_BEHIND_SKIN)
        } else {
            depths.scenery(global.translation().z, rooms.of(source))
        };
        products.show(source, &draw.mesh, card, &global, skip_culling, depth, MeshTag::default());
    }
    by_material.retain(|id, _| used.contains(id));
}

#[cfg(feature = "portal_render")]
#[derive(SystemParam)]
struct PortalMeshPlacement<'w, 's> {
    pieces: Query<'w, 's, &'static PortalCarryOrder>,
    openings: Query<'w, 's, (), Or<(With<PortalGlow>, With<PortalConeMesh>)>>,
    sources: Query<'w, 's, (
        Option<&'static MovingPlatformVisual>,
        Option<&'static HeldArtOf>,
        Option<&'static WornGearVisual>,
        Option<&'static PresentationOf>,
    )>,
    looks: Option<Res<'w, PlatformLooks>>,
}

#[cfg(feature = "portal_render")]
impl PortalMeshPlacement<'_, '_> {
    fn entry_depth(&self, source: Entity, source_z: f32, depths: &CardRootDepths) -> Option<CardDepth> {
        if let Some(body) = depths.roots.get(&source) {
            return Some(body.depth);
        }
        let (platform, held, gear, subject) = self.sources.get(source).ok()?;
        if let Some(platform) = platform {
            return Some(platform_card_depth(platform, self.looks.as_deref(), source_z));
        }
        held.and_then(|item| depths.held_depth(item.0, source_z))
            .or_else(|| gear.and_then(|gear| depths.gear_depth(gear.order, gear.layer)))
            .or_else(|| depths.effect_depth(subject, source_z))
    }
}

fn realize_shaded_meshes<M: CardMaterialSource>(
    sources: Query<
        (
            Entity,
            &PreparedPlanarMesh<M>,
            &Transform,
            &GlobalTransform,
            &InheritedVisibility,
            Has<TerrainSkinMesh>,
            Has<NoFrustumCulling>,
            Option<&PresentationOf>,
            Option<&BodyPartSurface>,
            Option<&MeshTag>,
        ),
        Without<CardWorldMesh>,
    >,
    source_materials: Option<Res<Assets<M>>>,
    mut card_materials: ResMut<Assets<CardMaterial<M>>>,
    mut by_material: Local<HashMap<AssetId<M>, Handle<CardMaterial<M>>>>,
    mut used: Local<HashSet<AssetId<M>>>,
    mut products: MeshProducts<CardMaterial<M>>,
    settings: Option<Res<CardViewSettings>>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    rooms: LiveRooms,
    depths: Res<CardRootDepths>,
    #[cfg(feature = "portal_render")] portal: PortalMeshPlacement,
    #[cfg(feature = "portal_render")] captures: Option<Res<super::portal_windows::SpatialPortalCaptures>>,
) {
    if !super::wants_card_outputs(settings.as_deref(), !views.is_empty()) {
        by_material.clear();
        return;
    }
    let Some(source_materials) = source_materials else {
        return;
    };
    let in_view = |material: &Handle<M>, subject: Option<&PresentationOf>, part: Option<&BodyPartSurface>| {
        source_materials.get(material)
            .filter(|draw| draw.draws_on_card(depths.representation_of(subject), part.map(|part| part.0)))
    };
    products
        .retained
        .reconcile(&mut products.commands, |entity| {
            sources
                .get(*entity)
                .is_ok_and(|(_, draw, _, _, visible, _, _, subject, part, _)| {
                    visible.get() && in_view(&draw.material, subject, part).is_some()
                })
        });
    used.clear();
    for (source, prepared, local, global, visible, terrain, skip_culling, subject, part, tag) in &sources {
        if !visible.get() {
            continue;
        }
        let Some(draw) = in_view(&prepared.material, subject, part) else {
            continue;
        };
        #[cfg(feature = "portal_render")]
        let spatial = portal.openings.contains(source)
            .then(|| captures.as_deref()?.image_for(source))
            .flatten()
            .and_then(|image| draw.with_spatial_window(image));
        #[cfg(feature = "portal_render")]
        let draw = spatial.as_ref().unwrap_or(draw);
        let id = prepared.material.id();
        let card = by_material
            .entry(id)
            .or_insert_with(|| card_materials.add(CardMaterial(draw.clone())));
        if used.insert(id)
            && card_materials
                .get(&*card)
                .is_some_and(|current| current.0 != *draw)
        {
            if let Some(mut current) = card_materials.get_mut(&*card) {
                current.0 = draw.clone();
            }
        }
        let z = global.translation().z;
        let body_depth = if let Some(part) = part {
            subject.and_then(|subject| {
                let body = depths.roots.get(&subject.0)?;
                let offset = body.part_offset(Some(part.0))?;
                Some(body.at_offset(offset + FLASH_STEP))
            })
        } else {
            depths.effect_depth(subject, z)
        };
        #[cfg(feature = "portal_render")]
        let piece = portal.pieces.get(source).ok().copied();
        #[cfg(feature = "portal_render")]
        let body_depth = match piece {
            Some(PortalCarryOrder::Entry(root)) => portal.entry_depth(root, z, &depths),
            Some(PortalCarryOrder::Exit(_)) => None,
            None => body_depth,
        };
        let room = rooms.of(source);
        let mut depth = if terrain {
            CardDepth::on_plane(TERRAIN_DEPTH + local.translation.z)
        } else {
            body_depth.unwrap_or_else(|| depths.scenery(z, room))
        };
        #[cfg(feature = "portal_render")]
        if matches!(piece, Some(PortalCarryOrder::Exit(_))) || portal.openings.contains(source) {
            // Use the window plane for the rim and emerging parts.
            depth = depth.on_play_plane();
        }
        if draw.paints_in_scene_order() {
            if let Some(paint) = depths.scene_paint_depth(z, room) {
                depth.paint = paint;
            }
        }
        products.show(source, &prepared.mesh, card, global, skip_culling, depth, tag.cloned().unwrap_or_default());
    }
    // A source material can show again after a gap, as a flash does.
    by_material.retain(|id, _| source_materials.contains(*id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sim_view::LocalView;
    use crate::rendering::hit_flash::{HitFlashMaterial, FLASH_OVERLAY_Z_BIAS};
    use super::super::{CardBodyDepth, CardViewMode};

    #[test]
    fn terrain_cards_draw_untextured_earth_and_keep_skin_layer_order() {
        use ambition_platformer2d_core as ae;
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<ColorMaterial>>()
            .init_resource::<Assets<FlatCardMaterial>>()
            .init_resource::<CardRootDepths>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, (
                crate::rendering::chain_skin::build_chain_earth_meshes, realize_color_meshes,
            ).chain());
        let world = app.world_mut();
        world.spawn(LocalView);
        let ground = ae::World::new("hill", ae::Vec2::new(80.0, 48.0), ae::Vec2::ZERO, Vec::new());
        let hill = ChainEarth::under(&ground, &[ae::Vec2::new(0.0, 20.0), ae::Vec2::new(80.0, 28.0)], None);
        let earth_z = WORLD_Z_BLOCK - 0.5;
        let earth = world.spawn((
            hill.clone(), Transform::from_xyz(0.0, 0.0, earth_z),
            GlobalTransform::from_translation(Vec3::Z * earth_z), InheritedVisibility::VISIBLE,
        )).id();
        let near_z = ae::config::WORLD_Z_PLAYER + 0.3;
        let near_track = world.spawn((
            hill, Transform::from_xyz(0.0, 0.0, near_z),
            GlobalTransform::from_translation(Vec3::Z * near_z), InheritedVisibility::VISIBLE,
        )).id();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Rectangle::new(32.0, 16.0));
        let skin = world.resource_mut::<Assets<ColorMaterial>>().add(ColorMaterial {
            texture: Some(Handle::default()),
            ..default()
        });
        let terrain = |z: f32| (
            PreparedPlanarMesh { mesh: mesh.clone(), material: skin.clone() },
            Transform::from_xyz(0.0, 0.0, z),
            GlobalTransform::from_translation(Vec3::new(40.0, -12.0, 7.0 + z)),
            TerrainSkinMesh {
                theme: ambition_sprite_sheet::game_assets::ParallaxTheme::new("cave"),
                centre: Vec2::ZERO,
            },
        );
        let trim = world.spawn((terrain(0.03), InheritedVisibility::VISIBLE)).id();
        let fill = world.spawn((terrain(0.005), InheritedVisibility::VISIBLE)).id();
        world.spawn((terrain(0.01), InheritedVisibility::HIDDEN));

        let shown = |world: &mut World| {
            world.query_filtered::<(&CardScope, &Mesh3d, &Transform), With<CardWorldMesh>>()
                .iter(world)
                .filter_map(|(scope, mesh, place)| match scope {
                    CardScope::Source(source) => Some((*source, (mesh.0.clone(), place.translation))),
                    CardScope::Backdrop(_) => None,
                })
                .collect::<HashMap<_, _>>()
        };
        app.update();
        let drawn = shown(app.world_mut());
        assert_eq!(drawn.len(), 4);
        let earth_mesh = &app.world().get::<PreparedPlanarMesh<ColorMaterial>>(earth).unwrap().mesh;
        assert_eq!(&drawn[&earth].0, earth_mesh);
        assert_eq!(drawn[&earth].1, Vec3::Z * (TERRAIN_DEPTH - EARTH_BEHIND_SKIN));
        assert_eq!(drawn[&fill], (mesh.clone(), Vec3::new(40.0, -12.0, TERRAIN_DEPTH + 0.005)));
        assert_eq!(drawn[&trim], (mesh, Vec3::new(40.0, -12.0, TERRAIN_DEPTH + 0.03)));
        assert!(drawn[&near_track].1.z > 0.0);

        app.world_mut().despawn(trim);
        app.update();
        assert!(!shown(app.world_mut()).contains_key(&trim));
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn a_folded_light_retains_its_card_when_the_source_strength_changes() {
        let mut app = App::new();
        app.init_resource::<Assets<AddedLightMaterial>>()
            .init_resource::<Assets<CardMaterial<AddedLightMaterial>>>()
            .init_resource::<CardRootDepths>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, realize_shaded_meshes::<AddedLightMaterial>);
        let world = app.world_mut();
        world.spawn(LocalView);
        let source_material = world.resource_mut::<Assets<AddedLightMaterial>>()
            .add(AddedLightMaterial { strength: Vec4::ONE });
        let source = world.spawn((
            PreparedPlanarMesh { mesh: Handle::default(), material: source_material.clone() },
            Transform::default(),
            NoFrustumCulling,
            InheritedVisibility::VISIBLE,
        )).id();
        let card = |world: &mut World| {
            let (entity, material, scope) = world
                .query_filtered::<(Entity, &MeshMaterial3d<CardMaterial<AddedLightMaterial>>, &CardScope), With<CardWorldMesh>>()
                .single(world).unwrap();
            assert!(matches!(scope, CardScope::Source(root) if *root == source));
            (entity, material.0.clone())
        };
        app.update();
        let (entity, material) = card(app.world_mut());
        let strength = Vec4::new(0.4, 0.9, 0.7, 0.6);
        app.world_mut().resource_mut::<Assets<AddedLightMaterial>>()
            .get_mut(&source_material).unwrap().strength = strength;
        app.update();
        assert_eq!(card(app.world_mut()), (entity, material.clone()));
        assert_eq!(app.world().resource::<Assets<CardMaterial<AddedLightMaterial>>>()
            .get(&material).unwrap().0.strength, strength);
    }

    #[cfg(feature = "portal_render")]
    #[test]
    fn a_portal_window_keeps_its_card_when_the_capture_image_changes() {
        use ambition_portal2d_presentation::{PortalClipMaterial, PORTAL_WINDOW_Z};

        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<PortalClipMaterial>>()
            .init_resource::<Assets<CardMaterial<PortalClipMaterial>>>()
            .init_resource::<CardRootDepths>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, realize_shaded_meshes::<PortalClipMaterial>);
        let world = app.world_mut();
        world.spawn(LocalView);
        let material = world.resource_mut::<Assets<PortalClipMaterial>>().add(
            PortalClipMaterial::window(Color::WHITE, Handle::default(), Vec3::ZERO),
        );
        let source = world.spawn((
            PortalConeMesh,
            PreparedPlanarMesh { mesh: Handle::default(), material: material.clone() },
            GlobalTransform::from_translation(Vec3::new(20.0, 10.0, PORTAL_WINDOW_Z)),
            InheritedVisibility::VISIBLE,
        )).id();
        let card = |world: &mut World| {
            let (entity, material, place, paint) = world.query_filtered::<(
                Entity, &MeshMaterial3d<CardMaterial<PortalClipMaterial>>, &Transform, &CardPaintDepth,
            ), With<CardWorldMesh>>().single(world).unwrap();
            assert_eq!(place.translation.z, super::super::PLAY_PLANE_Z);
            assert!(paint.0 > 0.0);
            (entity, material.0.clone())
        };
        app.update();
        let product = card(app.world_mut());

        let world = app.world_mut();
        let image = world.resource_mut::<Assets<Image>>().add(Image::default());
        let picture = PortalClipMaterial::window(Color::srgb(0.8, 0.9, 1.0), image, Vec3::new(1.0, 0.0, -0.4));
        world.resource_mut::<Assets<PortalClipMaterial>>().insert(material.id(), picture.clone()).unwrap();
        app.update();
        assert_eq!(card(app.world_mut()), product);
        let adapted = app.world().resource::<Assets<CardMaterial<PortalClipMaterial>>>().get(&product.1).unwrap();
        assert_eq!(adapted.0, picture);
        assert_eq!(adapted.alpha_mode(), AlphaMode::Blend);
        assert_eq!(picture.alpha_mode(), AlphaMode2d::Opaque);

        app.world_mut().despawn(source);
        app.update();
        assert!(app.world().get::<CardWorldMesh>(product.0).is_none());
    }

    #[cfg(feature = "portal_render")]
    #[test]
    fn a_portal_entry_piece_keeps_its_source_plane_and_paint_key() {
        use ambition_portal2d_presentation::{PORTAL_EXIT_COPY_Z, PortalClipMaterial};

        let mut app = App::new();
        app.init_resource::<Assets<PortalClipMaterial>>()
            .init_resource::<Assets<CardMaterial<PortalClipMaterial>>>()
            .init_resource::<CardRootDepths>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, realize_shaded_meshes::<PortalClipMaterial>);
        let world = app.world_mut();
        world.spawn(LocalView);
        let root = world.spawn_empty().id();
        let depths = &mut *world.resource_mut::<CardRootDepths>();
        depths.fronts.insert(None, 7.5);
        depths.roots.insert(root, CardBodyDepth {
            depth: CardDepth::new(0.0, 2.5),
            source_z: 20.0,
            order_scale: 1.0,
            front_part: 0.0,
            representation: CardBodyRepresentation::Sprite,
        });
        let material = world.resource_mut::<Assets<PortalClipMaterial>>().add(
            PortalClipMaterial::new(Vec4::new(0.0, 0.0, 1.0, 1.0), Vec4::ZERO, Vec4::ONE, Handle::default())
        );
        let piece = world.spawn((
            PortalCarryOrder::Entry(root),
            PreparedPlanarMesh { mesh: Handle::default(), material },
            GlobalTransform::from_translation(Vec3::new(42.0, 13.0, 20.0)),
            InheritedVisibility::VISIBLE,
        )).id();
        let card = |world: &mut World| {
            let (card, place, paint) = world.query_filtered::<(Entity, &Transform, &CardPaintDepth), With<CardWorldMesh>>()
                .single(world)
                .expect("the piece has one card");
            (card, place.translation, paint.0)
        };

        app.update();
        let (entry_card, entry_place, entry_paint) = card(app.world_mut());
        assert_eq!(entry_place, Vec3::new(42.0, 13.0, 0.0));
        assert_eq!(entry_paint, 2.5);

        let item = app.world_mut().spawn(super::super::HeldArtOf(root)).id();
        let item_z = 20.0 + 3.0 * super::super::SLOT_STEP_2D;
        app.world_mut().entity_mut(piece).insert((
            PortalCarryOrder::Entry(item),
            GlobalTransform::from_translation(Vec3::new(42.0, 13.0, item_z)),
        ));
        app.update();
        let (item_card, item_place, item_paint) = card(app.world_mut());
        assert_eq!(entry_card, item_card);
        assert_eq!(item_place, entry_place);
        assert!((item_paint - (2.5 + 3.0 * super::super::CARD_PART_STEP)).abs() < 0.001);

        let rail = app.world_mut().spawn(MovingPlatformVisual {
            room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION,
            index: 0,
            sheet: Some("cart".into()),
            front: true,
            gear: None,
        }).id();
        app.world_mut().entity_mut(piece).insert((
            PortalCarryOrder::Entry(rail),
            GlobalTransform::from_translation(Vec3::new(42.0, 13.0, 14.5)),
        ));
        app.update();
        let (rail_card, rail_place, rail_paint) = card(app.world_mut());
        assert_eq!(rail_card, entry_card);
        assert_eq!(rail_place, Vec3::new(42.0, 13.0, super::super::PLAY_PLANE_Z));
        assert_eq!(rail_paint, -super::super::NEAR_PANEL_GAP);

        app.world_mut().entity_mut(piece).insert((
            PortalCarryOrder::Exit(root),
            GlobalTransform::from_translation(Vec3::new(-36.0, 13.0, PORTAL_EXIT_COPY_Z)),
        ));
        app.update();
        let (exit_card, exit_place, exit_paint) = card(app.world_mut());
        assert_eq!(entry_card, exit_card);
        let exit = app.world().resource::<CardRootDepths>().scenery(PORTAL_EXIT_COPY_Z, None);
        assert_eq!(exit_place, Vec3::new(-36.0, 13.0, super::super::PLAY_PLANE_Z));
        assert_eq!(exit_paint, exit.paint.0);
    }

    #[test]
    fn a_flash_uses_the_current_body_representation_until_the_cue_ends() {
        let mut app = App::new();
        app.init_resource::<Assets<HitFlashMaterial>>()
            .init_resource::<Assets<CardMaterial<HitFlashMaterial>>>()
            .init_resource::<CardRootDepths>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, realize_shaded_meshes::<HitFlashMaterial>);
        let world = app.world_mut();
        world.spawn(LocalView);
        let material = world.resource_mut::<Assets<HitFlashMaterial>>().add(HitFlashMaterial {
            uv_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
            control: Vec4::new(0.8, 0.0, 0.7, 1.0),
            color_texture: Handle::default(),
            tint: Vec4::ONE,
        });
        let mut sources = Vec::new();
        let mut rig = None;
        for (index, representation) in [
            CardBodyRepresentation::Sprite,
            CardBodyRepresentation::RiggedFrame,
            CardBodyRepresentation::RiggedParts,
        ].into_iter().enumerate() {
            let actor = world.spawn_empty().id();
            if representation == CardBodyRepresentation::RiggedParts {
                rig = Some(actor);
            }
            world.resource_mut::<CardRootDepths>().roots.insert(actor, CardBodyDepth {
                depth: CardDepth::new(0.0, (index as f32 + 1.0) * 2.5),
                source_z: 20.0,
                order_scale: 1.0,
                front_part: 0.0,
                representation,
            });
            sources.push(world.spawn((
                PresentationOf(actor),
                PreparedPlanarMesh { mesh: Handle::default(), material: material.clone() },
                GlobalTransform::from_translation(Vec3::Z * (20.0 + FLASH_OVERLAY_Z_BIAS)),
                InheritedVisibility::VISIBLE,
            )).id());
        }
        let part_place = GlobalTransform::from(Transform::from_xyz(1.0, 2.0, 20.0)
            .with_scale(Vec3::new(3.0, 2.0, 1.0)))
            .mul_transform(Transform::from_rotation(Quat::from_rotation_z(0.4)));
        let part = world.spawn((
            PresentationOf(rig.unwrap()),
            BodyPartSurface(1),
            PreparedPlanarMesh { mesh: Handle::default(), material: material.clone() },
            part_place,
            InheritedVisibility::VISIBLE,
        )).id();
        let flash_cards = |world: &mut World| {
            world.query_filtered::<(&CardScope, &GlobalTransform, &CardPaintDepth), With<CardWorldMesh>>()
                .iter(world)
                .filter_map(|(scope, place, paint)| match scope {
                    CardScope::Source(source) => Some((*source, paint.0, *place)),
                    CardScope::Backdrop(_) => None,
                })
                .collect::<Vec<_>>()
        };
        app.update();
        let mut shown = flash_cards(app.world_mut());
        shown.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(shown.len(), 3);
        assert_eq!([shown[0].0, shown[1].0], sources[..2]);
        assert_eq!(shown[2].0, part);
        assert!((2.5..5.0).contains(&shown[0].1) && shown[0].1 > 2.5);
        assert!((5.0..7.5).contains(&shown[1].1) && shown[1].1 > 5.0);
        assert_eq!(shown[2].1, 7.5 + (super::super::CARD_PART_STEP + FLASH_STEP));
        assert_eq!(shown[2].2.affine().matrix3, part_place.affine().matrix3);
        assert!(shown.iter().all(|(_, _, place)| place.translation().z == 0.0));

        app.world_mut().resource_mut::<Assets<HitFlashMaterial>>().get_mut(&material).unwrap().control.x = 0.0;
        app.update();
        assert!(flash_cards(app.world_mut()).is_empty());
    }
}
