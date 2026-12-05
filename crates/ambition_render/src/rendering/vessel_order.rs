//! Draw each body and vessel as a separate assembly.

use std::cmp::Reverse;

use ambition_platformer2d_shared_tangle::camera_layers::RIGGED_IMPOSTOR_LAYER;
use ambition_platformer2d_shared_tangle::lifecycle::PresentationOf;
#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::PortalCarryOrder;
use ambition_sim_view::OrderBlock;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::core_2d::Transparent2d;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::schedule::ScheduleCleanupPolicy;
use bevy::math::FloatOrd;
use bevy::prelude::{
    App, ChildOf, Entity, GlobalTransform, Has, IntoScheduleConfigs, Or, Query, Res, ResMut, Resource, With,
};
use bevy::render::render_phase::{sort_phase_system, ViewSortedRenderPhases};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use super::actors::rigged::{LimbTwin, RiggedPartSlot, RiggedPresentationOf};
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

    fn plane_key(
        &self,
        entity: Entity,
        depth: FloatOrd,
    ) -> (FloatOrd, Option<VesselDrawOrder>, Option<OrderBlock>, FloatOrd) {
        let vessel = self.get(entity).filter(|order| order.has_room_peer);
        let body = self.bodies.get(&entity).filter(|_| vessel.is_none());
        let scene_depth = if vessel.is_some() {
            FloatOrd(FRONT_LAYER_Z)
        } else {
            body.map_or(depth, |body| body.depth)
        };
        (scene_depth, vessel, body.map(|body| body.block), depth)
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
            Has<super::hit_flash::HitFlashOverlay>, Has<super::ignition::IgnitionOverlay>,
        ),
        Attachment,
    >>,
    #[cfg(feature = "portal_render")] pieces: Extract<Query<(Entity, &PortalCarryOrder)>>,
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
    if orders.vessels.is_empty() && orders.bodies.is_empty() {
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
            orders.copy_body_order(entity, root.0);
            if let Some(order) = orders.get(root.0) {
                orders.vessels.insert(entity, order);
            }
        }
    }
    for (entity, held, gear, subject, flash, ignition) in &attachments {
        let root = held.map(|held| held.0)
            .or_else(|| gear.map(|gear| gear.order.root))
            .or_else(|| subject.map(|subject| subject.0));
        if let Some(root) = root {
            if held.is_some() || gear.is_some() || flash || ignition {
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
            orders.copy_body_order(entity, source);
            if let Some(order) = orders.get(source) {
                orders.vessels.insert(entity, order);
            }
        }
    }
}

fn sort_world_2d(
    orders: Res<WorldDrawOrders>,
    mesh_depths: Res<TransparentMeshDepths2d>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
) {
    let has_peers = orders.vessels.values().any(|order| order.has_room_peer);
    for phase in phases.values_mut() {
        // Bevy retains mesh sort keys when only the transform changes.
        if !mesh_depths.0.is_empty() {
            for item in phase.items.values_mut() {
                if let Some(&depth) = mesh_depths.0.get(&item.entity.1) {
                    item.sort_key = FloatOrd(depth);
                }
            }
        }
        if !has_peers && orders.bodies.is_empty() {
            phase.sort();
        } else {
            // Each assembly has one scene position. Use the draw depth inside it.
            phase.items.sort_by_cached_key(|_, item| {
                orders.plane_key(item.entity.1.id(), item.sort_key)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
