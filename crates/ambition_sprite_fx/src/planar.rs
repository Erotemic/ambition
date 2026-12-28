//! Prepared planar surfaces and their plane-camera draw bindings.

use std::hash::Hash;
use std::marker::PhantomData;

use bevy::camera::visibility::{RenderLayers, VisibilitySystems};
use bevy::app::AppLabel;
use bevy::asset::AssetEventSystems;
use bevy::diagnostic::FrameCount;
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

/// A material need not be `Clone`: a view's copy of a surface has its handle.
impl<M: Asset> Clone for PreparedPlanarMesh<M> {
    fn clone(&self) -> Self {
        Self { mesh: self.mesh.clone(), material: self.material.clone() }
    }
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
    install_planar_material_with::<M>(app, install_planar_mesh_2d::<M>);
}

/// Register a material with the 2D half of its surfaces: its 2D pipeline, and
/// what `bindings` adds. All of it sleeps while no material of type `M` exists.
/// The 2D half also sleeps while no 2D camera shows such a surface, as when
/// cards show the world: Bevy prepares each change of a material for its 2D
/// pipeline, drawn or not.
pub fn install_planar_material_with<M: Material2d>(app: &mut App, bindings: impl FnOnce(&mut App))
where
    M::Data: PartialEq + Eq + Hash + Clone,
{
    sleep_until_painted::<M>(app, |app| {
        // The plugin registers the asset type too, and its copy of the systems
        // that free and announce the materials sleeps with the 2D half. This
        // copy does not: other renderers use the materials.
        app.init_asset::<M>();
        bevy_system_sleep::sleep_until(app, &[RenderApp.intern()], shown_in_2d::<M>(), |app| {
            app.add_plugins(Material2dPlugin::<M>::default())
                .add_systems(PostUpdate, upload_again::<M>.before(AssetEventSystems));
            bindings(app);
        });
    });
}

/// Whether a 2D camera shows a surface of material `M`, or the surface is still
/// bound for one.
fn shown_in_2d<M: Material2d>() -> impl FnMut(&World) -> bool + Send + Sync + 'static {
    let mut bound = bevy_system_sleep::any::<With<MeshMaterial2d<M>>>();
    let mut cameras: Option<QueryState<(&Camera, Option<&RenderLayers>), With<Camera2d>>> = None;
    let mut surfaces: Option<QueryState<Option<&RenderLayers>, With<PreparedPlanarMesh<M>>>> = None;
    move |world| {
        if !any_asset::<M>(world) {
            return false;
        }
        if bound(world) {
            return true;
        }
        if cameras.is_none() {
            cameras = world.try_query_filtered();
        }
        if surfaces.is_none() {
            surfaces = world.try_query_filtered();
        }
        let (Some(cameras), Some(surfaces)) = (&mut cameras, &mut surfaces) else { return false };
        cameras.iter(world).filter(|(camera, _)| camera.is_active).any(|(_, mask)| {
            let mask = mask.unwrap_or_default();
            surfaces.iter(world).any(|layers| mask.intersects(layers.unwrap_or_default()))
        })
    }
}

/// Say that each material changed, in the first frame that this runs after it
/// slept. The renderer did not read what changed in the meantime.
fn upload_again<M: Asset>(mut materials: ResMut<Assets<M>>, frame: Option<Res<FrameCount>>, mut last: Local<Option<u32>>) {
    let Some(frame) = frame else { return };
    let slept = last.replace(frame.0).is_none_or(|last| frame.0.wrapping_sub(last) > 1);
    if slept {
        let ids: Vec<_> = materials.ids().collect();
        for id in ids {
            if let Some(mut material) = materials.get_mut(id) {
                let _: &mut M = &mut material;
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component)]
    struct Paint;

    #[test]
    fn the_materials_are_announced_again_after_a_sleep() {
        #[derive(Asset, TypePath)]
        struct Ink;
        #[derive(Resource, Default)]
        struct Announced(usize);

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Ink>()
            .init_resource::<Announced>();
        bevy_system_sleep::sleep_until(&mut app, &[], bevy_system_sleep::any::<With<Paint>>(), |app| {
            app.add_systems(PostUpdate, upload_again::<Ink>.before(AssetEventSystems));
        });
        app.add_systems(PostUpdate, (|mut read: MessageReader<AssetEvent<Ink>>, mut announced: ResMut<Announced>| {
            announced.0 += read.read().filter(|event| matches!(event, AssetEvent::Modified { .. })).count();
        }).after(AssetEventSystems));
        let _ink = app.world_mut().resource_mut::<Assets<Ink>>().add(Ink);
        for _ in 0..20 {
            app.update();
        }
        let asleep = app.world().resource::<Announced>().0;
        app.world_mut().spawn(Paint);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Announced>().0, asleep + 1, "once for each wake");
    }
}
