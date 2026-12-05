//! Publish the capture after its draw passes can fill the image.

use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use bevy::asset::AssetId;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::pbr::{PendingMeshMaterialQueues, RenderMeshInstances, Transmissive3d};
use bevy::prelude::*;
use bevy::render::camera::SortedCameras;
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{
    BinnedPhaseItem, BinnedRenderPhase, ViewBinnedRenderPhases, ViewSortedRenderPhases,
};
use bevy::render::render_resource::{CachedRenderPipelineId, PipelineCache};
use bevy::render::renderer::render_system;
use bevy::render::sync_world::{MainEntity, MainEntityHashMap};
use bevy::render::view::{ExtractedView, RenderVisibleEntities, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use super::SpatialPortalCamera;

#[derive(Clone, Default, Resource)]
pub(super) struct ReadyImages(Arc<RwLock<HashSet<AssetId<Image>>>>);

impl ReadyImages {
    pub(super) fn contains(&self, image: AssetId<Image>) -> bool {
        self.0.read().unwrap().contains(&image)
    }
}

#[derive(Default, Resource)]
struct Targets {
    by_camera: MainEntityHashMap<AssetId<Image>>,
    rendered: Vec<AssetId<Image>>,
}

pub(super) fn install(app: &mut App, ready: ReadyImages) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(ready)
            .init_resource::<Targets>()
            .add_systems(ExtractSchedule, extract)
            .add_systems(
                Render,
                (
                    defer_first_capture.before(render_system),
                    publish.after(render_system),
                )
                    .in_set(RenderSystems::Render),
            );
    }
}

fn extract(
    rigs: Extract<Query<(Entity, &RenderTarget), With<SpatialPortalCamera>>>,
    mut targets: ResMut<Targets>,
) {
    targets.by_camera.clear();
    targets
        .by_camera
        .extend(rigs.iter().filter_map(|(camera, target)| {
            let RenderTarget::Image(target) = target else {
                return None;
            };
            Some((camera.into(), target.handle.id()))
        }));
}

#[allow(clippy::too_many_arguments)]
fn defer_first_capture(
    mut cameras: ResMut<SortedCameras>,
    views: Query<(
        &MainEntity,
        &ExtractedView,
        &RenderVisibleEntities,
        Option<&ViewTarget>,
    )>,
    mut targets: ResMut<Targets>,
    ready: Res<ReadyImages>,
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
    masked: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    transparent: Res<ViewSortedRenderPhases<Transparent3d>>,
    transmissive: Option<Res<ViewSortedRenderPhases<Transmissive3d>>>,
    pending: Res<PendingMeshMaterialQueues>,
    instances: Res<RenderMeshInstances>,
    meshes: Res<RenderAssets<RenderMesh>>,
    mut pipelines: ResMut<PipelineCache>,
) {
    let Targets {
        by_camera,
        rendered,
    } = &mut *targets;
    if by_camera.is_empty() {
        return;
    }
    let ready = ready.0.read().unwrap();
    cameras.0.retain(|camera| {
        let Ok((main, view, visible, target)) = views.get(camera.entity) else {
            return true;
        };
        let Some(&image) = by_camera.get(main) else {
            return true;
        };
        if ready.contains(&image) {
            return true;
        }
        let key = &view.retained_view_entity;
        let materials_pending = pending
            .0
            .get(key)
            .map_or(0, |queue| queue.current_frame.len());
        let meshes_pending = visible.get::<Mesh3d>().is_some_and(|visible| {
            visible.iter_visible().any(|(_, entity)| {
                instances
                    .mesh_asset_id(*entity)
                    .is_none_or(|mesh| meshes.get(mesh).is_none())
            })
        });
        if target.is_none() || materials_pending > 0 || meshes_pending {
            bevy::log::trace!(
                target: "ambition_portal::spatial_capture",
                ?main, ?image, target_ready = target.is_some(), materials_pending, meshes_pending,
                "wait for the capture assets"
            );
            return false;
        }

        let mut draw_ready = |id| {
            if pipelines.get_render_pipeline(id).is_none() {
                pipelines.block_on_render_pipeline(id);
            }
            pipelines.get_render_pipeline(id).is_some()
        };
        let prepared = opaque
            .get(key)
            .is_some_and(|phase| bins_ready(phase, |batch| batch.pipeline, &mut draw_ready))
            && masked
                .get(key)
                .is_some_and(|phase| bins_ready(phase, |batch| batch.pipeline, &mut draw_ready))
            && transparent
                .get(key)
                .is_some_and(|phase| phase.items.values().all(|draw| draw_ready(draw.pipeline)))
            && transmissive
                .as_deref()
                .and_then(|phases| phases.get(key))
                .is_none_or(|phase| phase.items.values().all(|draw| draw_ready(draw.pipeline)));
        if prepared {
            rendered.push(image);
        }
        bevy::log::trace!(
            target: "ambition_portal::spatial_capture",
            ?main, ?image, prepared,
            "check the capture pipelines"
        );
        prepared
    });
}

fn bins_ready<Item: BinnedPhaseItem>(
    phase: &BinnedRenderPhase<Item>,
    pipeline: impl Fn(&Item::BatchSetKey) -> CachedRenderPipelineId,
    mut draw_ready: impl FnMut(CachedRenderPipelineId) -> bool,
) -> bool {
    phase
        .multidrawable_meshes
        .keys()
        .chain(phase.batchable_meshes.keys().map(|(batch, _)| batch))
        .chain(phase.unbatchable_meshes.keys().map(|(batch, _)| batch))
        .chain(phase.non_mesh_items.keys().map(|(batch, _)| batch))
        .all(|batch| draw_ready(pipeline(batch)))
}

fn publish(mut targets: ResMut<Targets>, ready: Res<ReadyImages>) {
    let Targets {
        by_camera,
        rendered,
    } = &mut *targets;
    let mut ready = ready.0.write().unwrap();
    ready.retain(|image| by_camera.values().any(|target| target == image));
    ready.extend(rendered.drain(..));
}
