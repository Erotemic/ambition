//! Paint order for sprite cards in a 3D view.

#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::PORTAL_EXIT_COPY_Z;
use bevy::core_pipeline::core_3d::{Transparent3d, TransparentSortingInfo3d};
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::math::FloatOrd;
use bevy::prelude::{
    App, Component, Entity, IntoScheduleConfigs, Query, Res, ResMut, Resource, With,
};
use bevy::render::render_phase::{sort_phase_system, ViewSortedRenderPhases};
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use super::{scenery_paint_depth, CardScope, CardViewCamera, CAMERA_DISTANCE, CARD_BODY_STEP};
use crate::rendering::moving_platforms::FRONT_LAYER_Z;
use crate::rendering::vessel_order::{extract_world_orders, DrawTie, PortalExitOrder, VesselDrawOrder, WorldDrawOrders};

#[derive(Resource, Default)]
struct CardPaintOrder {
    depths: EntityHashMap<f32>,
    views: EntityHashSet,
    vessels: EntityHashMap<VesselDrawOrder>,
    exits: EntityHashMap<PortalExitOrder>,
    /// Each source-scoped card's source and the source's [`DrawTie`]: the
    /// end of the 2D sort key, so draws at one depth keep the plane's order.
    ties: EntityHashMap<(Option<DrawTie>, Entity)>,
}

impl CardPaintOrder {
    fn key(
        &self,
        card: Entity,
        vessel_depth: f32,
        distance: f32,
    ) -> ((FloatOrd, Option<VesselDrawOrder>, FloatOrd), Option<PortalExitOrder>) {
        let vessel = self.vessels.get(&card).copied();
        (VesselDrawOrder::key(vessel, vessel_depth, distance), self.exits.get(&card).copied())
    }

    /// [`Self::key`], then the source's tie and the source: a total order,
    /// the plane's among draws at one depth (`WorldDrawOrders::world_key`).
    #[allow(clippy::type_complexity)]
    fn total_key(
        &self,
        card: Entity,
        vessel_depth: f32,
        distance: f32,
    ) -> (((FloatOrd, Option<VesselDrawOrder>, FloatOrd), Option<PortalExitOrder>), Option<DrawTie>, Entity) {
        let (tie, source) = self.ties.get(&card).copied().unwrap_or((None, card));
        (self.key(card, vessel_depth, distance), tie, source)
    }
}

/// Order a transparent card in the scene.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(in crate::rendering) struct CardPaintDepth(pub(in crate::rendering) f32);

pub(super) fn install(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        let removed = render.remove_systems_in_set(
            Render,
            sort_phase_system::<Transparent3d>,
            ScheduleCleanupPolicy::RemoveSystemsOnly,
        );
        assert_eq!(removed.ok(), Some(1), "expected one Transparent3d sorter");
        render
            .init_resource::<CardPaintOrder>()
            .add_systems(ExtractSchedule, extract_cards.after(extract_world_orders))
            .add_systems(Render, sort_by_card_depth.in_set(RenderSystems::PhaseSort));
    }
}

#[cfg(not(feature = "portal_render"))]
type PaintCameras = With<CardViewCamera>;
#[cfg(feature = "portal_render")]
type PaintCameras = bevy::prelude::Or<(With<CardViewCamera>, With<super::portal_windows::SpatialPortalCamera>)>;

fn extract_cards(
    cameras: Extract<Query<Entity, PaintCameras>>,
    cards: Extract<Query<(Entity, &CardPaintDepth, Option<&CardScope>)>>,
    scoped: Extract<Query<(Entity, &CardScope)>>,
    vessel_orders: Option<Res<WorldDrawOrders>>,
    mut order: ResMut<CardPaintOrder>,
) {
    order.views.clear();
    order.views.extend(cameras.iter());
    order.depths.clear();
    order.vessels.clear();
    order.exits.clear();
    order.ties.clear();
    if !order.views.is_empty() {
        for (card, scope) in &scoped {
            if let CardScope::Source(source) = *scope {
                let tie = vessel_orders.as_deref().and_then(|orders| orders.tie(source));
                order.ties.insert(card, (tie, source));
            }
        }
        for (card, depth, scope) in &cards {
            order.depths.insert(card, depth.0);
            let (Some(CardScope::Source(source)), Some(orders)) = (scope, vessel_orders.as_deref()) else {
                continue;
            };
            #[cfg(feature = "portal_render")]
            if let Some(exit) = orders.portal_exit(*source) {
                order.depths.insert(card, scenery_paint_depth(PORTAL_EXIT_COPY_Z, CARD_BODY_STEP));
                order.exits.insert(card, exit);
                continue;
            }
            if let Some(vessel) = orders.get(*source) {
                order.vessels.insert(card, vessel);
            }
        }
    }
}

/// Compare sprite planes at a shared point. A tilted view can otherwise
/// sort parts out of paint order because their mesh centers differ in X or Y.
fn sort_by_card_depth(
    order: Res<CardPaintOrder>,
    views: Query<&ExtractedView>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
) {
    for view in &views {
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        if order.views.contains(&view.retained_view_entity.main_entity.id()) {
            let camera = view.world_from_view;
            let back = *camera.back();
            let center = (camera.translation() - back * CAMERA_DISTANCE).with_z(0.0);
            for item in phase.items.values_mut() {
                // The phase keeps the mesh center between frames. Write only
                // the sort key. The camera distance can hide small depth gaps.
                item.distance = match item.sorting_info {
                    TransparentSortingInfo3d::Sorted { mesh_center, depth_bias } => {
                        let entity = item.entity.1.id();
                        if let Some(depth) = order.depths.get(&entity) {
                            depth * back.z + depth_bias
                        } else {
                            (mesh_center - center).dot(back) + depth_bias
                        }
                    }
                    TransparentSortingInfo3d::AlwaysOnTop => f32::NEG_INFINITY,
                }
            }
            // ⛔ Every key is total, as the plane's is: draws at one depth
            // (two portals back to back, the pieces of a break) otherwise
            // keep the order they were queued in, which differs from the
            // plane's and changes from frame to frame.
            let vessel_depth = scenery_paint_depth(FRONT_LAYER_Z, CARD_BODY_STEP) * back.z;
            phase.items.sort_by_cached_key(|_, item| {
                order.total_key(item.entity.1.id(), vessel_depth, item.distance)
            });
            continue;
        } else {
            phase.recalculate_sort_keys(view);
        }
        phase.sort();
    }
}

#[cfg(all(test, feature = "portal_render"))]
mod tests {
    use super::*;
    use ambition_portal2d_presentation::{PortalCarryOrder, PORTAL_EXIT_COPY_TOP, PORTAL_EXIT_COPY_Z, PORTAL_FRAME_Z};
    use ambition_sim_view::OrderBlock;
    use bevy::prelude::GlobalTransform;
    use bevy::render::MainWorld;

    #[test]
    fn portal_exits_keep_the_source_order_in_both_views() {
        let mut main = MainWorld::default();
        let block = |body| OrderBlock { body: Some(body), seat: 0, ..Default::default() };
        let pose = |z| GlobalTransform::from_xyz(0.0, 0.0, z);
        let front = main.spawn((block(33), pose(20.0))).id();
        let rear = main.spawn((block(17), pose(20.0))).id();
        let overlay = main.spawn((crate::rendering::BodySurfaceOverlay::for_body(rear), pose(23.0))).id();

        let mut exit = |source, z| main.spawn((PortalCarryOrder::Exit(source), pose(z))).id();
        let front_exit = exit(front, PORTAL_EXIT_COPY_Z + 0.02);
        let overlay_exit = exit(overlay, PORTAL_EXIT_COPY_Z + 0.04);
        let rear_exit = exit(rear, PORTAL_EXIT_COPY_Z + 0.08);
        let frame = main.spawn(pose(PORTAL_FRAME_Z)).id();
        let above = main.spawn(pose(PORTAL_EXIT_COPY_TOP)).id();

        main.spawn(CardViewCamera);
        let original_order = [frame, front_exit, overlay_exit, rear_exit, above];
        let card_draws = original_order.map(|piece| {
            let z = main.get::<GlobalTransform>(piece).unwrap().translation().z;
            main.spawn((
                CardScope::Source(piece),
                CardPaintDepth(scenery_paint_depth(z, CARD_BODY_STEP)),
            )).id()
        });
        let depths = original_order.map(|piece| main.get::<GlobalTransform>(piece).unwrap().translation().z);

        let mut render = App::new();
        render.insert_resource(main)
            .init_resource::<WorldDrawOrders>()
            .init_resource::<CardPaintOrder>()
            .add_systems(ExtractSchedule, (extract_world_orders, extract_cards).chain());
        render.world_mut().run_schedule(ExtractSchedule);

        let expected = [0, 3, 2, 1, 4];
        let world = render.world();
        let plane = world.resource::<WorldDrawOrders>();
        let mut plane_order = [0, 1, 2, 3, 4];
        plane_order.sort_by_key(|&i| plane.plane_paint_key(original_order[i], FloatOrd(depths[i])));
        assert_eq!(plane_order, expected);

        let card = world.resource::<CardPaintOrder>();
        let mut card_order = [0, 1, 2, 3, 4];
        let view_back_z = 0.8;
        let vessel_depth = scenery_paint_depth(FRONT_LAYER_Z, CARD_BODY_STEP) * view_back_z;
        card_order.sort_by_key(|&i| {
            let draw = card_draws[i];
            card.key(draw, vessel_depth, card.depths[&draw] * view_back_z)
        });
        assert_eq!(card_order, expected);
    }
}

#[cfg(test)]
mod tie_tests {
    use super::*;
    use bevy::render::MainWorld;

    /// ⛔ Cards at one depth sort as their sources do in the plane: by the
    /// source's tie, then the source, whatever order they were queued in.
    /// Without it two portals back to back drew in the plane's order in 2D
    /// and the other way round in the card view (portal_chain_lab, 2026-12-05).
    #[test]
    fn cards_at_one_depth_keep_their_sources_plane_order() {
        let mut main = MainWorld::default();
        let late = main.spawn(DrawTie { occurrence: 9, ordinal: 2 }).id();
        let early = main.spawn(DrawTie { occurrence: 9, ordinal: 1 }).id();
        let plain = main.spawn_empty().id();
        main.spawn(CardViewCamera);
        let card = |main: &mut MainWorld, source| main.spawn((CardScope::Source(source), CardPaintDepth(4.0))).id();
        let (late_card, plain_card, early_card) = (card(&mut main, late), card(&mut main, plain), card(&mut main, early));

        let mut render = App::new();
        render.insert_resource(main)
            .init_resource::<WorldDrawOrders>()
            .init_resource::<CardPaintOrder>()
            .add_systems(ExtractSchedule, (extract_world_orders, extract_cards).chain());
        render.world_mut().run_schedule(ExtractSchedule);
        let order = render.world().resource::<CardPaintOrder>();
        let world = render.world().resource::<WorldDrawOrders>();
        for queued in [[late_card, plain_card, early_card], [early_card, late_card, plain_card]] {
            let mut cards = queued;
            cards.sort_by_key(|&card| order.total_key(card, 0.0, 3.2));
            let mut sources = [late, plain, early];
            sources.sort_by_key(|&source| (world.tie(source), source));
            let drawn = cards.map(|card| order.ties[&card].1);
            assert_eq!(drawn, sources, "queued {queued:?}");
        }
    }
}
