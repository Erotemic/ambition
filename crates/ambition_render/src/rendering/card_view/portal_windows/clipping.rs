//! Clip the scene draw at the exit plane of a spatial capture.

use std::collections::{HashMap, HashSet};

use bevy::asset::AssetId;
use bevy::camera::{
    primitives::{Aabb, MeshAabb},
    visibility::{NoFrustumCulling, RenderLayers},
};
use bevy::ecs::{component::ComponentId, system::SystemParam};
use bevy::pbr::Material;
use bevy::prelude::*;

use super::super::{
    CardScope, RetainedEntities,
    paint_order::CardPaintDepth,
    spatial_portals::{bind_mesh, clip_mesh, mesh_local_plane, supports_clipping},
};
use crate::rendering::parallax::PortalCaptureParallaxLayerVisual;

#[derive(Component)]
pub(in crate::rendering::card_view) struct PortalCaptureCut;

#[derive(Resource, Default)]
struct Materials(Vec<ComponentId>);

pub(in crate::rendering::card_view) fn register_material<M: Material>(app: &mut App) {
    let world = app.world_mut();
    let material = world.register_component::<MeshMaterial3d<M>>();
    let mut materials = world.get_resource_or_init::<Materials>();
    if !materials.0.contains(&material) {
        materials.0.push(material);
    }
}

type CutKey = (Entity, usize);

#[derive(SystemParam)]
pub(in crate::rendering::card_view) struct PortalMeshClips<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: Option<ResMut<'w, Assets<Mesh>>>,
    materials: Option<Res<'w, Materials>>,
    draws: Query<
        'w,
        's,
        (
            &'static Mesh3d,
            &'static GlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
    backdrops: Query<'w, 's, (), With<PortalCaptureParallaxLayerVisual>>,
    by_source: Local<'s, RetainedEntities<CutKey>>,
    drawn: Local<'s, HashSet<CutKey>>,
    bounds: Local<'s, HashMap<AssetId<Mesh>, Option<Aabb>>>,
}

impl PortalMeshClips<'_, '_> {
    pub(in crate::rendering::card_view) fn begin(&mut self) {
        self.drawn.clear();
        self.bounds.clear();
    }

    /// Return true if the capture can draw the original mesh.
    pub(in crate::rendering::card_view) fn admit(
        &mut self,
        card: Entity,
        source: Entity,
        layer: usize,
        plane: Vec4,
    ) -> bool {
        // The backdrop fills the picture at the capture's mapped anchor.
        if self.backdrops.contains(source) {
            return true;
        }
        let (Some(meshes), Some(materials), Ok((mesh, place, visible))) =
            (&mut self.meshes, &self.materials, self.draws.get(card))
        else {
            return true;
        };
        if !visible.get() {
            return false;
        }
        let Some(mesh_asset) = meshes.get(&mesh.0) else {
            return true;
        };
        let Some(bounds) = *self
            .bounds
            .entry(mesh.0.id())
            .or_insert_with(|| mesh_asset.compute_aabb())
        else {
            return true;
        };
        let (lo, hi) = distances(bounds, place, plane);
        if lo >= 0.0 {
            return true;
        }
        if hi <= 0.0 {
            return false;
        }
        if !supports_clipping(mesh_asset) {
            return true;
        }
        let Some(clipped) = clip_mesh(mesh_asset, place, &[plane], false) else {
            return false;
        };

        let key = (card, layer);
        let existing = self.by_source.get(&key).and_then(|&id| {
            let (mesh, ..) = self.draws.get(id).ok()?;
            Some((id, mesh.0.clone()))
        });
        let piece = if let Some((id, mesh)) = existing {
            let handle = bind_mesh(meshes, &mut Some(mesh.clone()), &mesh, Some(clipped));
            let mut entity = self.commands.entity(id);
            entity.insert(*place);
            if handle != mesh {
                entity.insert(Mesh3d(handle));
            }
            id
        } else {
            let id = self
                .commands
                .spawn((
                    PortalCaptureCut,
                    CardScope::Source(source),
                    Mesh3d(meshes.add(clipped)),
                    *place,
                    InheritedVisibility::VISIBLE,
                    RenderLayers::from_layers(&[layer]),
                    NoFrustumCulling,
                    Name::new("Portal exit clip"),
                ))
                .id();
            self.by_source.insert(key, id);
            id
        };
        let material_components = materials.0.clone();
        self.commands
            .entity(card)
            .clone_with_opt_in(piece, move |builder| {
                builder.without_required_components(|builder| {
                    builder
                        .allow::<CardPaintDepth>()
                        .allow_by_ids(material_components);
                });
            });
        self.drawn.insert(key);
        false
    }

    pub(in crate::rendering::card_view) fn finish(&mut self) {
        self.by_source
            .reconcile(&mut self.commands, |key| self.drawn.contains(key));
    }
}

fn distances(bounds: Aabb, place: &GlobalTransform, plane: Vec4) -> (f64, f64) {
    let local = mesh_local_plane(place, plane);
    let normal = local.truncate();
    let distance = normal.dot(Vec3::from(bounds.center).as_dvec3()) + local.w;
    let radius = normal.abs().dot(Vec3::from(bounds.half_extents).as_dvec3());
    (distance - radius, distance + radius)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn the_crossing_draw_keeps_its_material_and_only_draws_in_its_capture() {
        let mut app = App::new();
        register_material::<StandardMaterial>(&mut app);
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        let world = app.world_mut();
        let original = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(2.0, 2.0, 2.0));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let source = world.spawn_empty().id();
        let card = world
            .spawn((
                CardScope::Source(source),
                Mesh3d(original.clone()),
                MeshMaterial3d(material.clone()),
                GlobalTransform::IDENTITY,
                InheritedVisibility::VISIBLE,
                CardPaintDepth(6.0),
                RenderLayers::layer(3),
            ))
            .id();
        let hidden = world
            .spawn((
                Mesh3d(original.clone()),
                GlobalTransform::IDENTITY,
                InheritedVisibility::HIDDEN,
            ))
            .id();

        app.add_systems(Update, move |mut clips: PortalMeshClips| {
            clips.begin();
            assert!(clips.admit(card, source, 510, Vec4::new(-2.0, 0.0, 1.0, 0.0)));
            assert!(!clips.admit(card, source, 511, Vec4::new(2.0, 0.0, 1.0, 0.0)));
            assert!(!clips.admit(card, source, 512, Vec4::new(0.0, 0.0, 1.0, 0.0)));
            assert!(!clips.admit(hidden, source, 512, Vec4::new(0.0, 0.0, 1.0, 0.0)));
            clips.finish();
        });
        app.update();

        let world = app.world_mut();
        let (cut, cut_material, paint, scope, layers) = world
            .query_filtered::<(
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
                &CardPaintDepth,
                &CardScope,
                &RenderLayers,
            ), With<PortalCaptureCut>>()
            .single(world)
            .unwrap();
        assert_eq!(cut_material.0, material);
        assert_eq!(*paint, CardPaintDepth(6.0));
        assert!(matches!(scope, CardScope::Source(entity) if *entity == source));
        assert_eq!(layers, &RenderLayers::from_layers(&[512]));
        assert_eq!(world.get::<Mesh3d>(card).unwrap().0, original);
        assert_eq!(
            world.get::<RenderLayers>(card).unwrap(),
            &RenderLayers::layer(3)
        );

        let meshes = world.resource::<Assets<Mesh>>();
        let Some(VertexAttributeValues::Float32x3(points)) = meshes
            .get(&cut.0)
            .unwrap()
            .attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("the cut has mesh positions");
        };
        assert!(points.iter().all(|point| point[0] >= 0.0));
        assert!(points.iter().any(|point| point[0] == 0.0));
        assert!(points.iter().any(|point| point[0] == 1.0));
    }
}
