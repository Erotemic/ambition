//! Shared planar mesh preparation and 2D draw bindings.

use bevy::camera::primitives::{Aabb, MeshAabb};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::sync_world::MainEntityHashMap;
use bevy::render::{Render, RenderApp};
use bevy::sprite_render::{
    AlphaMode2d, Material2d, PreparedMaterial2d, RenderMaterial2dInstances, RenderMesh2dInstances,
};

pub use ambition_sprite_fx::planar::{any_asset, sleep_until_painted, PlanarMeshSource, PreparedPlanarMesh};
use ambition_sprite_fx::planar::PlanarMesh2d;

#[derive(Resource)]
struct PaintOrderInstalled<M: Material2d>(std::marker::PhantomData<M>);

/// One unit quad that planar effects can share.
#[derive(Resource)]
pub struct PlanarUnitQuad {
    mesh: Handle<Mesh>,
    bounds: Aabb,
}

impl FromWorld for PlanarUnitQuad {
    fn from_world(world: &mut World) -> Self {
        let mesh = Mesh::from(Rectangle::default());
        let bounds = mesh.compute_aabb().expect("a unit quad has bounds");
        Self { mesh: world.resource_mut::<Assets<Mesh>>().add(mesh), bounds }
    }
}

impl PlanarUnitQuad {
    /// Supply the bounds before a camera binds the mesh.
    pub fn prepare<M: Asset>(&self, material: Handle<M>) -> (PreparedPlanarMesh<M>, Aabb) {
        (PreparedPlanarMesh { mesh: self.mesh.clone(), material }, self.bounds)
    }

    /// The quad itself, for a draw that binds a `Mesh2d` directly.
    pub fn mesh(&self) -> &Handle<Mesh> {
        &self.mesh
    }
}

#[derive(Resource, Default)]
pub(super) struct TransparentMeshDepths2d(pub MainEntityHashMap<f32>);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum MeshPaint2d {
    Clear,
    Collect,
}

pub(super) fn clear_mesh_depths(mut depths: ResMut<TransparentMeshDepths2d>) {
    depths.0.clear();
}

fn collect_mesh_depths<M: Material2d>(
    depths: Option<ResMut<TransparentMeshDepths2d>>,
    meshes: Option<Res<RenderMesh2dInstances>>,
    instances: Option<Res<RenderMaterial2dInstances<M>>>,
    materials: Option<Res<RenderAssets<PreparedMaterial2d<M>>>>,
) {
    let (Some(mut depths), Some(meshes), Some(instances), Some(materials)) = (depths, meshes, instances, materials) else {
        return;
    };
    for (entity, id) in instances.iter() {
        let Some(material) = materials.get(*id).filter(|material| material.properties.alpha_mode == AlphaMode2d::Blend) else {
            continue;
        };
        if let Some(mesh) = meshes.get(entity) {
            depths.0.insert(*entity, mesh.transforms.world_from_local.translation.z + material.properties.depth_bias);
        }
    }
}

/// Install the 2D pipeline of a material and its planes, which sleep while no
/// material of the type exists.
pub fn install_planar_material<M: Material2d>(app: &mut App)
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    sleep_until_painted::<M>(app, |app| {
        app.add_plugins(bevy::sprite_render::Material2dPlugin::<M>::default());
        install_planar_mesh_2d::<M>(app);
    });
}

/// Install the plane bindings and include their transparent paint keys, and
/// make the shared [`PlanarUnitQuad`] the planes are drawn on.
pub fn install_planar_mesh_2d<M: Material2d>(app: &mut App) {
    // The quad is made now and not with the first plane: Bevy does not try
    // again to draw a quad whose mesh came late.
    if app.world().contains_resource::<Assets<Mesh>>() {
        app.init_resource::<PlanarUnitQuad>();
    }
    ambition_sprite_fx::planar::install_planar_mesh_2d::<M>(app);
    if app.world().contains_resource::<PaintOrderInstalled<M>>() {
        return;
    }
    app.insert_resource(PaintOrderInstalled(std::marker::PhantomData::<M>))
        .configure_sets(
            PostUpdate,
            PlanarMesh2d::Bind.after(super::view_isolation::isolate_live_rooms),
        );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(Render, collect_mesh_depths::<M>.in_set(MeshPaint2d::Collect));
    }
}
