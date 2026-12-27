//! Hold the last picture of a view while the world under it changes.
//!
//! A room change with no cut ([`RoomTransitionStyle::hold`]) shows the old
//! room's last frame until the new one is drawn, and then mixes from one to
//! the other. The picture stays on the GPU: the frame that a camera draws when
//! a hold begins is copied to a texture of that camera. The HUD has a camera of
//! its own, so it stays live.
//!
//! [`RoomTransitionStyle::hold`]: crate::rendering::room_transition_cover::RoomTransitionStyle::hold

use bevy::platform::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bevy::core_pipeline::{schedule::Core2d, FullscreenShader};
use bevy::prelude::*;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin,
};
use bevy::render::render_resource::{
    binding_types::{sampler, texture_2d, uniform_buffer},
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BufferId,
    CachedPipelineState, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, FragmentState,
    Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor,
    Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, Texture, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewId, VertexState,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;

use ambition_sim_view::{LocalView, PresentsView, ViewsOnHand};

use crate::rendering::room_transition_cover::RoomTransitionCover;
use crate::rendering::GameplayOutputCamera;
use crate::screen_pass::{chain_the_stages, view_in_target, ScreenPassStage};

const SHADER: &str = "embedded://ambition_render/shaders/held_frame.wgsl";

/// On an output camera: show the picture that it had when `serial` was new,
/// over its present one.
#[derive(Component, Clone, Copy, Debug, PartialEq, ExtractComponent, ShaderType)]
pub struct HeldFrame {
    /// Its view in the target (`view_in_target`).
    pub view: Vec4,
    /// How much of the held picture shows, from 0 to 1.
    pub alpha: f32,
    /// A new number copies the picture again.
    pub serial: u32,
    // A uniform's size is a multiple of 16 bytes on WebGL.
    spare: Vec2,
}

impl HeldFrame {
    pub fn new(serial: u32, alpha: f32, camera: &Camera) -> Self {
        Self { view: view_in_target(camera), alpha, serial, spare: Vec2::ZERO }
    }
}

/// Whether the device can hold a frame: the pipeline is compiled for each
/// format that the cameras use. False with no renderer.
#[derive(Resource, Clone, Default)]
pub struct HeldFrameReady(Arc<AtomicBool>);

impl HeldFrameReady {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// The view whose picture a cover holds. The owner of the cover puts it on
/// the cover; a cover with no view holds nothing.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldsView(pub Entity);

pub struct HeldFramePlugin;

impl Plugin for HeldFramePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/held_frame.wgsl");
        let ready = HeldFrameReady::default();
        app.insert_resource(ready.clone())
            .add_plugins((ExtractComponentPlugin::<HeldFrame>::default(), UniformComponentPlugin::<HeldFrame>::default()))
            .add_systems(PostUpdate, hold_the_frames.after(bevy::camera::CameraUpdateSystems));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        chain_the_stages(render_app);
        render_app
            .insert_resource(ready)
            .init_resource::<HeldPictures>()
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare_holds.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(Core2d, draw_hold.in_set(ScreenPassStage::Hold));
        #[cfg(feature = "card_view")]
        render_app.add_systems(bevy::core_pipeline::schedule::Core3d, draw_hold.in_set(ScreenPassStage::Hold));
    }
}

/// Give each output camera of a held view its hold, and take it back when
/// the cover is gone. Another player's view gets nothing.
fn hold_the_frames(
    mut commands: Commands,
    covers: Query<(&RoomTransitionCover, &HoldsView)>,
    views: Query<Entity, With<LocalView>>,
    mut cameras: Query<(Entity, &Camera, Option<&PresentsView>, Option<&mut HeldFrame>), GameplayOutputCamera>,
) {
    if covers.is_empty() && cameras.iter().all(|(.., hold)| hold.is_none()) {
        return;
    }
    let bound = ViewsOnHand::survey(views.iter());
    for (entity, camera, link, hold) in &mut cameras {
        let wanted = bound.presented_by(link.copied()).and_then(|view| {
            covers.iter().filter(|(cover, held)| held.0 == view && cover.holds() && cover.coverage() > 0.0)
                .max_by_key(|(cover, _)| cover.sequence)
                .map(|(cover, _)| HeldFrame::new(cover.sequence as u32, cover.coverage(), camera))
        });
        match (wanted, hold) {
            (Some(wanted), Some(mut hold)) => {
                hold.set_if_neq(wanted);
            }
            (Some(wanted), None) => {
                commands.entity(entity).insert(wanted);
            }
            (None, Some(_)) => {
                commands.entity(entity).remove::<HeldFrame>();
            }
            (None, None) => {}
        }
    }
}

#[derive(Resource)]
struct HoldPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    shader: Handle<Shader>,
    vertex: VertexState,
    formats: HashMap<TextureFormat, CachedRenderPipelineId>,
}

fn init_pipeline(
    mut commands: Commands,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    commands.insert_resource(HoldPipeline {
        layout: BindGroupLayoutDescriptor::new(
            SHADER,
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (picture(), sampler(SamplerBindingType::Filtering), uniform_buffer::<HeldFrame>(true), picture()),
            ),
        ),
        sampler: device.create_sampler(&SamplerDescriptor::default()),
        shader: assets.load(SHADER),
        vertex: fullscreen.to_vertex_state(),
        formats: HashMap::new(),
    });
}

/// The held picture of each camera, by its render entity.
#[derive(Resource, Default)]
struct HeldPictures(HashMap<Entity, HeldPicture>);

struct HeldPicture {
    serial: u32,
    texture: Texture,
    view: TextureView,
    /// The picture is in the texture.
    copied: bool,
    buffer: Option<BufferId>,
    bindings: Vec<(TextureViewId, BindGroup)>,
}

fn prepare_holds(
    mut pipeline: ResMut<HoldPipeline>,
    mut pictures: ResMut<HeldPictures>,
    ready: Res<HeldFrameReady>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    uniforms: Res<ComponentUniforms<HeldFrame>>,
    targets: Query<&ViewTarget>,
    cameras: Query<(Entity, &ViewTarget, &HeldFrame)>,
) {
    // Compile before the first hold: a hold must show on its first frame.
    for target in &targets {
        let format = target.main_texture_format();
        if !pipeline.formats.contains_key(&format) {
            let id = cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(SHADER.into()),
                layout: vec![pipeline.layout.clone()],
                vertex: pipeline.vertex.clone(),
                fragment: Some(FragmentState {
                    shader: pipeline.shader.clone(),
                    targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                    ..default()
                }),
                ..default()
            });
            pipeline.formats.insert(format, id);
        }
    }
    let compiled = !pipeline.formats.is_empty()
        && pipeline.formats.values().all(|id| matches!(cache.get_render_pipeline_state(*id), CachedPipelineState::Ok(_)));
    ready.0.store(compiled, Ordering::Relaxed);

    pictures.0.retain(|camera, _| cameras.contains(*camera));
    let (Some(buffer), Some(binding)) = (uniforms.uniforms().buffer(), uniforms.uniforms().binding()) else {
        return;
    };
    for (camera, target, hold) in &cameras {
        let (size, format) = (target.main_texture().size(), target.main_texture_format());
        let fits = |held: &HeldPicture| held.texture.size() == size && held.texture.format() == format;
        if !pictures.0.get(&camera).is_some_and(fits) {
            let texture = new_picture(&device, size, format);
            let view = texture.create_view(&Default::default());
            pictures.0.insert(camera, HeldPicture {
                serial: hold.serial, texture, view, copied: false, buffer: None, bindings: Vec::new(),
            });
        }
        let held = pictures.0.get_mut(&camera).expect("it was put there");
        if held.serial != hold.serial {
            held.serial = hold.serial;
            held.copied = false;
        }
        let views = [target.main_texture_view(), target.main_texture_other_view()];
        let bound = held.buffer == Some(buffer.id())
            && views.iter().all(|view| held.bindings.iter().any(|(id, _)| *id == view.id()));
        if !bound {
            held.buffer = Some(buffer.id());
            held.bindings = views.iter().map(|view| (view.id(), device.create_bind_group(
                SHADER,
                &cache.get_bind_group_layout(&pipeline.layout),
                &BindGroupEntries::sequential((*view, &pipeline.sampler, binding.clone(), &held.view)),
            ))).collect();
        }
    }
}

fn new_picture(device: &RenderDevice, size: Extent3d, format: TextureFormat) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("held frame"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn draw_hold(
    view: ViewQuery<(Entity, &ViewTarget, &HeldFrame, &DynamicUniformIndex<HeldFrame>)>,
    pipeline: Res<HoldPipeline>,
    mut pictures: ResMut<HeldPictures>,
    cache: Res<PipelineCache>,
    mut context: RenderContext,
) {
    let (camera, target, _, uniform) = view.into_inner();
    let Some(held) = pictures.0.get_mut(&camera) else {
        return;
    };
    if !held.copied {
        held.copied = true;
        // The picture is what is on the screen now: there is nothing to draw.
        context.command_encoder().copy_texture_to_texture(
            target.main_texture().as_image_copy(),
            held.texture.as_image_copy(),
            held.texture.size(),
        );
        return;
    }
    let Some(pipeline) = pipeline.formats.get(&target.main_texture_format()).and_then(|id| cache.get_render_pipeline(*id)) else {
        return;
    };
    let source = target.main_texture_view().id();
    let Some((_, binding)) = held.bindings.iter().find(|(id, _)| *id == source) else {
        return;
    };
    let write = target.post_process_write();
    let mut pass = context.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some(SHADER),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: write.destination, depth_slice: None, resolve_target: None, ops: Operations::default(),
        })],
        ..default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, binding, &[uniform.index()]);
    pass.draw(0..3, 0..1);
}
