//! Draw each body and vessel as a separate assembly.

use std::cmp::Reverse;

use ambition_platformer2d_shared_tangle::camera_layers::RIGGED_IMPOSTOR_LAYER;
use ambition_platformer2d_shared_tangle::lifecycle::PresentationOf;
#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::{PortalCarryOrder, PORTAL_EXIT_COPY_Z};
#[cfg(feature = "portal_render")]
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sim_view::OrderBlock;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::core_2d::Transparent2d;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::relationship::Relationship;
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::math::FloatOrd;
use bevy::prelude::{
    App, ChildOf, Entity, GlobalTransform, Has, IntoScheduleConfigs, Or, Query, Res, ResMut, Resource, With,
};
use bevy::render::render_phase::{sort_phase_system, ViewSortedRenderPhases};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use super::actors::rigged::{LimbTwin, RiggedPartSlot, RiggedPresentationOf};
use super::actors::rigged::plane_raster::PlaneRasterOf;
use super::moving_platforms::{SeatedInVessel, VesselPanel, FRONT_LAYER_Z};
use super::planar_mesh::{clear_mesh_depths, MeshPaint2d, TransparentMeshDepths2d};
use super::posed_hand::HeldArtOf;
use super::worn_gear_visuals::WornGearVisual;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum VesselSlot {
    Rear,
    Rider(Reverse<usize>),
    Near,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct VesselDrawOrder {
    assembly: usize,
    has_room_peer: bool,
    slot: VesselSlot,
}

#[cfg(feature = "card_view")]
impl VesselDrawOrder {
    pub(super) fn key(
        order: Option<Self>,
        assembly_depth: f32,
        original_depth: f32,
    ) -> (FloatOrd, Option<Self>, FloatOrd) {
        let scene_depth = if order.is_some() { assembly_depth } else { original_depth };
        (FloatOrd(scene_depth), order, FloatOrd(original_depth))
    }
}

#[derive(Resource, Default)]
pub(super) struct WorldDrawOrders {
    vessels: EntityHashMap<VesselDrawOrder>,
    bodies: EntityHashMap<BodyDrawOrder>,
    exits: EntityHashMap<PortalExitOrder>,
    ties: EntityHashMap<DrawTie>,
}

/// A draw's fixed rank among the draws at its exact depth: the occurrence it
/// belongs to, then its ordinal inside that occurrence (the pieces of one
/// break, by piece).
///
/// The 2D sort ends every key with this, then with the draw's entity. Without
/// a final tie, draws at one depth keep the order they were queued in, which
/// changes from frame to frame, and overlapping ones swap on screen (the
/// pieces of a broken urn; two portals back to back).
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::rendering) struct DrawTie {
    pub(in crate::rendering) occurrence: u64,
    pub(in crate::rendering) ordinal: u32,
}

type PlanePaintOrder = (FloatOrd, Option<VesselDrawOrder>, Option<OrderBlock>, FloatOrd);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PortalExitOrder {
    paint: PlanePaintOrder,
    identity: Option<u64>,
    source: Entity,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct BodyDrawOrder {
    depth: FloatOrd,
    block: OrderBlock,
}

impl WorldDrawOrders {
    pub(super) fn get(&self, entity: Entity) -> Option<VesselDrawOrder> {
        self.vessels.get(&entity).copied()
    }

    fn copy_body_order(&mut self, entity: Entity, root: Entity) {
        if let Some(&order) = self.bodies.get(&root) {
            self.bodies.insert(entity, order);
        }
    }

    fn copy_order(&mut self, draw: Entity, source: Entity) {
        self.copy_body_order(draw, source);
        if let Some(order) = self.get(source) {
            self.vessels.insert(draw, order);
        }
    }

    fn plane_key(
        &self,
        entity: Entity,
        depth: FloatOrd,
    ) -> PlanePaintOrder {
        let vessel = self.get(entity).filter(|order| order.has_room_peer);
        let body = self.bodies.get(&entity).filter(|_| vessel.is_none());
        let scene_depth = if vessel.is_some() {
            FloatOrd(FRONT_LAYER_Z)
        } else {
            body.map_or(depth, |body| body.depth)
        };
        (scene_depth, vessel, body.map(|body| body.block), depth)
    }

    /// The [`DrawTie`] of a draw, which the card view's sort also ends with.
    #[cfg_attr(not(feature = "card_view"), allow(dead_code))]
    pub(super) fn tie(&self, entity: Entity) -> Option<DrawTie> {
        self.ties.get(&entity).copied()
    }

    #[cfg(feature = "portal_render")]
    pub(super) fn portal_exit(&self, piece: Entity) -> Option<PortalExitOrder> {
        self.exits.get(&piece).copied()
    }

    pub(super) fn plane_paint_key(
        &self,
        entity: Entity,
        depth: FloatOrd,
    ) -> (PlanePaintOrder, Option<PortalExitOrder>) {
        #[cfg(feature = "portal_render")]
        if let Some(exit) = self.portal_exit(entity) {
            let band = FloatOrd(PORTAL_EXIT_COPY_Z);
            return ((band, None, None, band), Some(exit));
        }
        (self.plane_key(entity, depth), None)
    }

    /// The whole 2D sort key of a draw: its paint order, then its
    /// [`DrawTie`], then its entity, so no two draws compare equal.
    fn world_key(
        &self,
        entity: Entity,
        depth: FloatOrd,
    ) -> ((PlanePaintOrder, Option<PortalExitOrder>), Option<DrawTie>, Entity) {
        (self.plane_paint_key(entity, depth), self.ties.get(&entity).copied(), entity)
    }
}

/// The tie of a portal's line of light: its channel, then the side it faces,
/// so the lines of two portals back to back keep one order.
#[cfg(feature = "portal_render")]
fn portal_line_tie(channel: ambition_portal2d_presentation::PortalChannel, normal: bevy::math::Vec2) -> DrawTie {
    let turn = normal.y.atan2(normal.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    DrawTie {
        occurrence: ambition_platformer2d_core::sim_random::sim_salt_for_name(&format!("{channel:?}")),
        ordinal: (turn * 4096.0) as u32,
    }
}

pub(super) fn install(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        let removed = render.remove_systems_in_set(
            Render,
            sort_phase_system::<Transparent2d>,
            ScheduleCleanupPolicy::RemoveSystemsOnly,
        );
        assert_eq!(removed.ok(), Some(1), "expected one Transparent2d sorter");
        render
            .init_resource::<WorldDrawOrders>()
            .init_resource::<TransparentMeshDepths2d>()
            .configure_sets(Render, (MeshPaint2d::Clear, MeshPaint2d::Collect).chain().in_set(RenderSystems::PhaseSort))
            .add_systems(ExtractSchedule, extract_world_orders)
            .add_systems(Render, clear_mesh_depths.in_set(MeshPaint2d::Clear))
            .add_systems(Render, sort_world_2d.in_set(RenderSystems::PhaseSort).after(MeshPaint2d::Collect));
    }
}

type Attachment = Or<(With<HeldArtOf>, With<WornGearVisual>, With<PresentationOf>)>;

pub(super) fn extract_world_orders(
    #[cfg(feature = "card_view")]
    card_settings: Extract<Option<Res<super::card_view::CardViewSettings>>>,
    panels: Extract<Query<(Entity, &VesselPanel)>>,
    riders: Extract<Query<(Entity, &SeatedInVessel)>>,
    twins: Extract<Query<(Entity, &LimbTwin)>>,
    rig_owners: Extract<Query<&RiggedPresentationOf>>,
    parts: Extract<Query<(Entity, &ChildOf, &RenderLayers), With<RiggedPartSlot>>>,
    bodies: Extract<Query<(Entity, &GlobalTransform, &OrderBlock)>>,
    attachments: Extract<Query<
        (
            Entity, Option<&HeldArtOf>, Option<&WornGearVisual>, Option<&PresentationOf>,
            Has<super::BodySurfaceOverlay>,
        ),
        Attachment,
    >>,
    #[cfg(feature = "portal_render")] pieces: Extract<Query<(Entity, &PortalCarryOrder)>>,
    #[cfg(feature = "portal_render")] exit_sources: Extract<Query<(&GlobalTransform, Option<&SimId>)>>,
    plane_rasters: Extract<Query<(Entity, &PlaneRasterOf)>>,
    ties: Extract<Query<(Entity, &DrawTie)>>,
    #[cfg(feature = "portal_render")] glows: Extract<Query<(Entity, &ambition_portal2d_presentation::PortalGlow)>>,
    #[cfg(feature = "portal_render")] lines: Extract<Query<(Entity, &ambition_portal2d_presentation::PortalLightLine)>>,
    mut orders: ResMut<WorldDrawOrders>,
) {
    #[cfg(feature = "card_view")]
    let card_orders = card_settings.as_ref().is_some_and(|settings| {
        settings.mode != super::card_view::CardViewMode::Plane
    });
    #[cfg(not(feature = "card_view"))]
    let card_orders = false;
    orders.vessels.clear();
    orders.bodies.clear();
    orders.exits.clear();
    orders.ties.clear();
    orders.ties.extend(ties.iter().map(|(entity, &tie)| (entity, tie)));
    #[cfg(feature = "portal_render")]
    {
        orders.ties.extend(glows.iter().map(|(entity, glow)| (entity, portal_line_tie(glow.channel, glow.normal))));
        orders.ties.extend(lines.iter().map(|(entity, line)| (entity, portal_line_tie(line.channel, line.normal))));
    }
    for (entity, place, &block) in &bodies {
        orders.bodies.insert(entity, BodyDrawOrder { depth: FloatOrd(place.translation().z), block });
    }
    let mut vessels: Vec<_> = panels.iter()
        .filter_map(|(_, panel)| panel.near.then_some(&panel.vessel))
        .collect();
    vessels.sort_unstable();
    vessels.dedup();
    let assembly = |vessel| {
        let index = vessels.binary_search(&vessel).ok()?;
        let room = vessels[index].room;
        let has_room_peer = index.checked_sub(1).is_some_and(|before| vessels[before].room == room)
            || vessels.get(index + 1).is_some_and(|after| after.room == room);
        (card_orders || has_room_peer).then_some((index, has_room_peer))
    };
    for (entity, panel) in &panels {
        if let Some((assembly, has_room_peer)) = assembly(&panel.vessel) {
            let slot = if panel.near { VesselSlot::Near } else { VesselSlot::Rear };
            orders.vessels.insert(entity, VesselDrawOrder { assembly, has_room_peer, slot });
        }
    }
    #[cfg(feature = "portal_render")]
    let has_pieces = !pieces.is_empty();
    #[cfg(not(feature = "portal_render"))]
    let has_pieces = false;
    if orders.vessels.is_empty() && orders.bodies.is_empty() && !has_pieces {
        return;
    }
    for (entity, rider) in &riders {
        if let Some((assembly, has_room_peer)) = assembly(&rider.vessel) {
            let slot = VesselSlot::Rider(Reverse(rider.slot));
            orders.vessels.insert(entity, VesselDrawOrder { assembly, has_room_peer, slot });
        }
    }
    for (entity, twin) in &twins {
        if let Some(order) = orders.get(twin.of) {
            orders.vessels.insert(entity, order);
        }
    }
    let atlas_layers = RenderLayers::layer(RIGGED_IMPOSTOR_LAYER);
    for (entity, parent, layers) in &parts {
        if layers.intersects(&atlas_layers) {
            continue;
        }
        if let Ok(root) = rig_owners.get(parent.parent()) {
            orders.copy_order(entity, root.0);
        }
    }
    for (entity, held, gear, subject, surface) in &attachments {
        let root = held.map(|held| held.0)
            .or_else(|| gear.map(|gear| gear.order.root))
            .or_else(|| subject.map(|subject| subject.0));
        if let Some(root) = root {
            if held.is_some() || gear.is_some() || surface {
                orders.copy_body_order(entity, root);
            }
            if let Some(order) = orders.get(root).filter(|_| riders.contains(root)) {
                orders.vessels.insert(entity, order);
            }
        }
    }
    #[cfg(feature = "portal_render")]
    for (entity, piece) in &pieces {
        // The local piece replaces its source. The exit piece draws at the exit.
        if let PortalCarryOrder::Entry(source) = *piece {
            orders.copy_order(entity, source);
        }
    }
    // A raster can replace a draw that gets its order from another source.
    for (draw, source) in &plane_rasters {
        orders.copy_order(draw, source.get());
    }
    #[cfg(feature = "portal_render")]
    for (draw, piece) in &pieces {
        let PortalCarryOrder::Exit(source) = *piece else { continue; };
        let Ok((place, identity)) = exit_sources.get(source) else { continue; };
        let paint = orders.plane_key(source, FloatOrd(place.translation().z));
        let identity = identity.map(|id| ambition_platformer2d_core::sim_random::sim_salt_for_name(id.as_str()));
        orders.exits.insert(draw, PortalExitOrder { paint, identity, source });
    }
}

fn sort_world_2d(
    orders: Res<WorldDrawOrders>,
    mesh_depths: Res<TransparentMeshDepths2d>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
) {
    for phase in phases.values_mut() {
        // Bevy retains mesh sort keys when only the transform changes.
        if !mesh_depths.0.is_empty() {
            for item in phase.items.values_mut() {
                if let Some(&depth) = mesh_depths.0.get(&item.entity.1) {
                    item.sort_key = FloatOrd(depth);
                }
            }
        }
        // Every key is total (`WorldDrawOrders::world_key`): see `DrawTie`.
        // The 3D card view orders by camera distance and does not meet the tie.
        phase.items.sort_by_cached_key(|_, item| orders.world_key(item.entity.1.id(), item.sort_key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "portal_render")]
    #[test]
    fn a_prepared_plane_draw_keeps_the_order_of_the_picture_it_replaces() {
        use ambition_portal2d_presentation::{PlacedPortal, PortalChannel, PortalChannelColor};
        use bevy::ecs::relationship::RelationshipTarget;
        use bevy::prelude::{Color, Transform, Vec2};
        use bevy::render::MainWorld;
        use bevy::transform::TransformPlugin;

        use crate::rendering::actors::rigged::plane_raster::{self, PlaneRaster};
        use crate::rendering::{BodySurfaceOverlay, PreparedSpriteFrame};

        let mut app = App::new();
        app.add_plugins(TransformPlugin);
        plane_raster::install(&mut app);
        let world = app.world_mut();
        world.spawn(PlacedPortal::fixed(
            PortalChannel::Authored(PortalChannelColor::Purple), Vec2::ZERO, Vec2::X, 32.0,
        ).unwrap());
        let frame = || PreparedSpriteFrame::colored(Color::WHITE, Vec2::splat(8.0));
        let block = |body| OrderBlock { body: Some(body), seat: 0 };
        let back = world.spawn((frame(), block(17), Transform::from_xyz(0.0, 0.0, 15.0))).id();
        let flash = world.spawn((frame(), BodySurfaceOverlay::for_body(back), Transform::from_xyz(0.0, 0.0, 16.5))).id();
        let front = world.spawn((frame().with_plane(), block(33), Transform::from_xyz(0.0, 0.0, 15.0))).id();
        app.update();
        let world = app.world_mut();
        let [back_draw, flash_draw] = [back, flash].map(|source| {
            *world.get::<PlaneRaster>(source).unwrap().collection()
        });

        let mut main = MainWorld::default();
        std::mem::swap(&mut *main, world);
        let mut render = App::new();
        render.insert_resource(main).init_resource::<WorldDrawOrders>();
        render.add_systems(ExtractSchedule, extract_world_orders);
        render.world_mut().run_schedule(ExtractSchedule);
        let orders = render.world().resource::<WorldDrawOrders>();
        let source_key = |source, depth| orders.plane_key(source, FloatOrd(depth));
        assert!(source_key(back_draw, 15.0) == source_key(back, 15.0));
        assert!(source_key(flash_draw, 16.5) == source_key(flash, 16.5));
        assert!(source_key(back_draw, 15.0) < source_key(flash_draw, 16.5));
        assert!(source_key(flash_draw, 16.5) < source_key(front, 15.0));
    }

    /// The gap is the queue: draws whose keys tie kept the order Bevy queued
    /// them in, and that changes between frames (the broken urn's pieces, two
    /// portals back to back, swapping on screen). Every queue order must sort
    /// to one order.
    #[test]
    fn draws_at_one_depth_sort_to_one_order_whatever_order_they_are_queued_in() {
        let mut world = bevy::prelude::World::new();
        let [plain, other, second_piece, first_piece, foreign_piece] =
            std::array::from_fn(|_| world.spawn_empty().id());
        let mut orders = WorldDrawOrders::default();
        orders.ties.insert(second_piece, DrawTie { occurrence: 7, ordinal: 1 });
        orders.ties.insert(first_piece, DrawTie { occurrence: 7, ordinal: 0 });
        orders.ties.insert(foreign_piece, DrawTie { occurrence: 3, ordinal: 5 });
        let depth = FloatOrd(10.55);
        let sorted = |mut queue: [Entity; 5]| {
            queue.sort_by_key(|&entity| orders.world_key(entity, depth));
            queue
        };
        let order = sorted([plain, other, second_piece, first_piece, foreign_piece]);
        assert_eq!(order, sorted([foreign_piece, first_piece, second_piece, other, plain]));
        assert_eq!(order, sorted([second_piece, plain, foreign_piece, other, first_piece]));
        let at = |entity| order.iter().position(|drawn| *drawn == entity).unwrap();
        assert!(at(first_piece) < at(second_piece), "the pieces of one break keep their ordinal order");
        // A deeper draw is still under, whatever its tie.
        let mut queue = [first_piece, plain];
        queue.sort_by_key(|&entity| orders.world_key(entity, if entity == plain { FloatOrd(10.0) } else { depth }));
        assert_eq!(queue, [plain, first_piece]);
    }

    #[cfg(feature = "portal_render")]
    #[test]
    fn the_lines_of_two_portals_back_to_back_have_different_ties() {
        use ambition_portal2d_presentation::{PortalChannel, PortalChannelColor};
        use bevy::math::Vec2;
        let up = portal_line_tie(PortalChannel::Authored(PortalChannelColor::Purple), Vec2::Y);
        let down = portal_line_tie(PortalChannel::Authored(PortalChannelColor::Purple.partner()), Vec2::NEG_Y);
        assert_ne!(up, down);
        assert_ne!(up, portal_line_tie(PortalChannel::Authored(PortalChannelColor::Purple), Vec2::NEG_Y));
    }

    #[test]
    fn overlapping_bodies_keep_their_parts_and_flash_in_order() {
        let mut world = bevy::prelude::World::new();
        let [other_body, other_part, first_flash, first_part, first_body, scenery] =
            std::array::from_fn(|_| world.spawn_empty().id());
        let mut orders = WorldDrawOrders::default();
        let first = BodyDrawOrder { depth: FloatOrd(15.0), block: OrderBlock { body: Some(17), seat: 0 } };
        let other = BodyDrawOrder { depth: FloatOrd(15.0), block: OrderBlock { body: Some(33), seat: 0 } };
        orders.bodies.insert(first_body, first);
        orders.bodies.insert(other_body, other);
        orders.copy_body_order(first_part, first_body);
        orders.copy_body_order(first_flash, first_body);
        orders.copy_body_order(other_part, other_body);
        let mut fragments = [
            (first_flash, 16.5), (other_body, 15.0), (other_part, 15.001),
            (first_part, 15.001), (first_body, 15.0), (scenery, 15.9),
        ];
        fragments.sort_by_key(|&(entity, z)| orders.plane_key(entity, FloatOrd(z)));
        assert_eq!(fragments.map(|(entity, _)| entity),
            [first_body, first_part, first_flash, other_body, other_part, scenery]);
    }
}
