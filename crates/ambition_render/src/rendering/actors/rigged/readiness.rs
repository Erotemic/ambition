//! GPU completion for the source and finish passes of cached body images.

use super::ImpostorUnpremultiply;
use bevy::camera::CameraOutputMode;
use bevy::core_pipeline::core_2d::{Opaque2d, Transparent2d};
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::PipelineCache;
use bevy::render::render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::renderer::render_system;
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::sprite_render::SpecializedMaterial2dPipelineCache;
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};

#[derive(Resource, Default)]
pub(super) struct GpuImpostors;

/// The source revision submitted with this camera. Pending images leave it empty.
#[derive(Component, Clone, Copy, Default, ExtractComponent, Debug, PartialEq, Eq)]
pub(super) struct SourceDraw(pub Option<u64>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FinishRevision {
    pub source: Entity,
    pub source_revision: u64,
    pub revision: u64,
}

#[derive(Component, Clone, Copy, Default, ExtractComponent, Debug, PartialEq, Eq)]
pub(super) struct FinishDraw(pub Option<FinishRevision>);

#[derive(Component, Clone, ExtractComponent, Debug)]
pub(super) struct PassReady {
    source: Entity,
    drawn: Arc<DrawnRevisions>,
}

#[derive(Debug, Default)]
struct DrawnRevisions {
    source: AtomicU64,
    finish: AtomicU64,
}

impl PassReady {
    pub(super) fn new(source: Entity) -> Self {
        Self { source, drawn: Arc::default() }
    }
    pub(super) fn is_ready(&self, revision: u64) -> bool {
        revision != 0 && self.drawn.source.load(Ordering::Acquire) >= revision
    }
    pub(super) fn acknowledge(&self, revision: u64) {
        self.drawn.source.fetch_max(revision, Ordering::Release);
    }
    pub(super) fn is_finish_ready(&self, revision: u64) -> bool {
        self.drawn.finish.load(Ordering::Acquire) >= revision
    }
    pub(super) fn acknowledge_finish(&self, revision: u64) {
        self.drawn.finish.fetch_max(revision, Ordering::Release);
    }
}

#[derive(Resource, Default)]
struct SubmittedPasses(Vec<(PassReady, FinishRevision)>);

pub(super) fn install(app: &mut App) {
    app.init_resource::<GpuImpostors>().add_plugins((
        ExtractComponentPlugin::<PassReady>::default(), ExtractComponentPlugin::<SourceDraw>::default(),
        ExtractComponentPlugin::<FinishDraw>::default(),
    ));
    app.sub_app_mut(RenderApp).init_resource::<SubmittedPasses>().add_systems(Render, (
        prepare_passes
            .in_set(RenderSystems::Render)
            .before(render_system),
        acknowledge_passes.after(RenderSystems::Render),
    ));
}

fn prepare_passes(
    quads: Query<(&MainEntity, &PassReady)>,
    source_views: Query<(&MainEntity, &ExtractedView, &ViewTarget, &SourceDraw), With<ExtractedCamera>>,
    mut finish_views: Query<(&MainEntity, &ExtractedView, &ViewTarget, &FinishDraw, &mut ExtractedCamera)>,
    sources: Res<ViewSortedRenderPhases<Transparent2d>>,
    finishes: Res<ViewBinnedRenderPhases<Opaque2d>>,
    specialized: Res<SpecializedMaterial2dPipelineCache<ImpostorUnpremultiply>>,
    pipelines: Res<PipelineCache>,
    mut submitted: ResMut<SubmittedPasses>,
) {
    submitted.0.clear();
    for (view, extracted, target, request, mut camera) in &mut finish_views {
        let Some(finish) = request.0 else { continue };
        let Some((quad, ready)) = quads.iter().find(|(_, ready)| ready.source == finish.source) else {
            camera.output_mode = CameraOutputMode::Skip;
            continue;
        };
        let source_ready = ready.is_ready(finish.source_revision) || source_views.iter().any(|(view, source, target, draw)|
            view.id() == finish.source && target.out_texture().is_some() && draw.0 == Some(finish.source_revision)
                && sources.get(&source.retained_view_entity).is_some_and(|phase|
                    phase.items.values().all(|item| pipelines.get_render_pipeline(item.pipeline).is_some())));
        let queued = finishes.get(&extracted.retained_view_entity).is_some_and(|phase| !phase.is_empty());
        let finish_ready = target.out_texture().is_some() && queued && specialized.get(view).and_then(|cache| cache.get(quad))
            .is_some_and(|pipeline| pipelines.get_render_pipeline(*pipeline).is_some());
        if source_ready && finish_ready {
            submitted.0.push((ready.clone(), finish));
        } else {
            // Keep the last complete output until both passes can draw.
            camera.output_mode = CameraOutputMode::Skip;
        }
    }
}

fn acknowledge_passes(mut submitted: ResMut<SubmittedPasses>) {
    for (ready, finish) in submitted.0.drain(..) {
        ready.acknowledge(finish.source_revision);
        ready.acknowledge_finish(finish.revision);
    }
}
