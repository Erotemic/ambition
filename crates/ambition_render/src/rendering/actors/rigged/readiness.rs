//! GPU completion for the source and finish passes of cached body images.

use super::ImpostorUnpremultiply;
use bevy::core_pipeline::core_2d::{Opaque2d, Transparent2d};
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::PipelineCache;
use bevy::render::render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases};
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
    source_ready: Arc<AtomicU64>,
    finish_ready: Arc<AtomicU64>,
}

impl PassReady {
    pub(super) fn new(source: Entity) -> Self {
        Self { source, source_ready: Arc::default(), finish_ready: Arc::default() }
    }
    pub(super) fn is_ready(&self, revision: u64) -> bool {
        revision != 0 && self.source_ready.load(Ordering::Acquire) >= revision
    }
    pub(super) fn acknowledge(&self, revision: u64) {
        self.source_ready.fetch_max(revision, Ordering::Release);
    }
    pub(super) fn is_finish_ready(&self, revision: u64) -> bool {
        self.finish_ready.load(Ordering::Acquire) >= revision
    }
    pub(super) fn acknowledge_finish(&self, revision: u64) {
        self.finish_ready.fetch_max(revision, Ordering::Release);
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<GpuImpostors>().add_plugins((
        ExtractComponentPlugin::<PassReady>::default(), ExtractComponentPlugin::<SourceDraw>::default(),
        ExtractComponentPlugin::<FinishDraw>::default(),
    ));
    app.sub_app_mut(RenderApp).add_systems(Render, finish_ready_passes.after(RenderSystems::Render));
}

fn finish_ready_passes(
    quads: Query<(&MainEntity, &PassReady)>,
    views: Query<
        (&MainEntity, &ExtractedView, &ViewTarget, Option<&SourceDraw>, Option<&FinishDraw>),
        With<ExtractedCamera>,
    >,
    sources: Res<ViewSortedRenderPhases<Transparent2d>>,
    finishes: Res<ViewBinnedRenderPhases<Opaque2d>>,
    specialized: Res<SpecializedMaterial2dPipelineCache<ImpostorUnpremultiply>>,
    pipelines: Res<PipelineCache>,
) {
    for (quad, ready) in &quads {
        let Some((view, finish_view, _, _, Some(FinishDraw(Some(finish))))) = views.iter()
            .find(|(_, _, target, _, finish)| target.out_texture().is_some()
                && finish.and_then(|draw| draw.0).is_some_and(|draw| draw.source == ready.source))
        else { continue };
        let queued = finishes.get(&finish_view.retained_view_entity).is_some_and(|phase| !phase.is_empty());
        let drawn = queued && specialized.get(view).and_then(|cache| cache.get(quad))
            .is_some_and(|pipeline| pipelines.get_render_pipeline(*pipeline).is_some());
        if !drawn { continue; }
        if !ready.is_ready(finish.source_revision) {
            let source_drawn = views.iter().any(|(view, source, target, draw, _)| view.id() == ready.source
                && target.out_texture().is_some()
                && draw.and_then(|draw| draw.0) == Some(finish.source_revision)
                && sources.get(&source.retained_view_entity).is_some_and(|phase|
                    phase.items.values().all(|item| pipelines.get_render_pipeline(item.pipeline).is_some())));
            if !source_drawn { continue; }
            ready.acknowledge(finish.source_revision);
        }
        ready.acknowledge_finish(finish.revision);
    }
}
