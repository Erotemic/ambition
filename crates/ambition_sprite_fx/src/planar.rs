//! Prepared planar surfaces and their plane-camera draw bindings.

use std::hash::Hash;
use std::marker::PhantomData;

use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::app::AppLabel;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::sprite_render::{Material2d, Material2dPlugin, MeshMaterial2d};

/// Marks a surface that supplies its geometry before a renderer binds it.
#[derive(Component, Default)]
pub struct PlanarMeshSource;

/// The geometry and material selected for one planar surface.
/// A surface has one selected material. Remove the old typed component
/// when a change selects a different material type.
#[derive(Component)]
#[require(PlanarMeshSource, Transform, Visibility)]
pub struct PreparedPlanarMesh<M: Asset> {
    pub mesh: Handle<Mesh>,
    pub material: Handle<M>,
}

#[derive(Resource)]
struct Installed<M: Material2d>(PhantomData<M>);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlanarMesh2d {
    Retire,
    Bind,
}

/// Register the systems of a material, which sleep while no material of type `M`
/// exists. Bevy starts some twenty systems a frame for each material type.
pub fn sleep_until_painted<M: Asset>(app: &mut App, register: impl FnOnce(&mut App)) {
    bevy_system_sleep::sleep_until(app, &[RenderApp.intern()], any_asset::<M>, register);
}

pub fn any_asset<A: Asset>(world: &World) -> bool {
    world.get_resource::<Assets<A>>().is_some_and(|assets| !assets.is_empty())
}

/// Install the 2D pipeline and the 2D bindings for one material type.
pub fn install_planar_material<M: Material2d>(app: &mut App)
where
    M::Data: PartialEq + Eq + Hash + Clone,
{
    sleep_until_painted::<M>(app, |app| {
        app.add_plugins(Material2dPlugin::<M>::default());
        install_planar_mesh_2d::<M>(app);
    });
}

/// Install the 2D bindings for one material type.
pub fn install_planar_mesh_2d<M: Material2d>(app: &mut App) {
    if app.world().contains_resource::<Installed<M>>() {
        return;
    }
    app.insert_resource(Installed(PhantomData::<M>))
        .configure_sets(
            PostUpdate,
            (PlanarMesh2d::Retire, PlanarMesh2d::Bind)
                .chain()
                .after(bevy::camera::CameraUpdateSystems)
                .before(VisibilitySystems::CalculateBounds),
        )
        .add_systems(
            PostUpdate,
            (
                retire_bindings::<M>.in_set(PlanarMesh2d::Retire),
                bind_meshes::<M>.in_set(PlanarMesh2d::Bind),
            ),
        );
}

fn retire_bindings<M: Material2d>(
    mut commands: Commands,
    mut removed: RemovedComponents<PreparedPlanarMesh<M>>,
    replaced: Query<(), With<MeshMaterial2d<M>>>,
    live: Query<(), With<PreparedPlanarMesh<M>>>,
) {
    // Remove the old bindings before a change of material type can bind again.
    for entity in removed.read() {
        if replaced.contains(entity) && !live.contains(entity) {
            commands
                .entity(entity)
                .try_remove::<(Mesh2d, MeshMaterial2d<M>)>();
        }
    }
}

fn bind_meshes<M: Material2d>(
    mut commands: Commands,
    cameras: Query<(&Camera, Option<&RenderLayers>), With<Camera2d>>,
    sources: Query<(
        Entity,
        &PreparedPlanarMesh<M>,
        Option<&RenderLayers>,
        Option<&Mesh2d>,
        Option<&MeshMaterial2d<M>>,
    )>,
) {
    if sources.is_empty() {
        return;
    }
    let masks: Vec<_> = cameras
        .iter()
        .filter(|(camera, _)| camera.is_active)
        .map(|(_, layers)| layers.unwrap_or_default())
        .collect();
    for (entity, source, layers, mesh, material) in &sources {
        let wanted = masks
            .iter()
            .any(|mask| mask.intersects(layers.unwrap_or_default()));
        if wanted {
            if mesh.is_none_or(|mesh| mesh.0 != source.mesh)
                || material.is_none_or(|material| material.0 != source.material)
            {
                commands.entity(entity).try_insert((
                    Mesh2d(source.mesh.clone()),
                    MeshMaterial2d(source.material.clone()),
                ));
            }
        } else if mesh.is_some() || material.is_some() {
            commands
                .entity(entity)
                .try_remove::<(Mesh2d, MeshMaterial2d<M>)>();
        }
    }
}
