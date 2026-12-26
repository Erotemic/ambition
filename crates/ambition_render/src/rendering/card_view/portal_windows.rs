//! Draw the card view through a portal.

pub(super) mod clipping;
mod projection;
mod readiness;

use bevy::platform::collections::{HashMap, HashSet};

use ambition_portal2d_presentation::{PortalCarrySet, PortalClipMaterial, PortalViewRig};
use ambition_sim_view::PresentsView;
use bevy::asset::AssetEventSystems;
use bevy::camera::{
    CameraUpdateSystems, RenderTarget, visibility::RenderLayers,
};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::view::{Msaa, NoIndirectDrawing};
use bevy::transform::TransformSystems;

use super::{
    CardProjection, CardViewCamera, CardViewSettings, card_camera_projection, world_mesh::CardWorldMeshSet,
};
use crate::rendering::camera::coverage::{OutputFootprint, projected_footprint};
use projection::PortalProjection;

#[derive(Component)]
pub struct SpatialPortalCamera;

struct Capture {
    camera: Entity,
    image: Handle<Image>,
    size: UVec2,
    window: Entity,
    layer: usize,
    clip: Option<Vec4>,
    projection: PortalProjection,
    pose: Transform,
    perspective: bool,
    factor: f32,
    shared: bool,
}

#[derive(Resource, Default)]
pub(in crate::rendering) struct SpatialPortalCaptures {
    by_rig: HashMap<Entity, Capture>,
}

impl SpatialPortalCaptures {
    pub(super) fn image_for(&self, window: Entity) -> Option<&Handle<Image>> {
        self.by_rig
            .values()
            .find(|capture| capture.window == window)
            .map(|capture| &capture.image)
    }

    pub(super) fn routes(&self) -> impl Iterator<Item = (Entity, usize, Option<Vec4>)> + '_ {
        self.by_rig.iter().map(|(&rig, capture)| (rig, capture.layer, capture.clip))
    }

    pub(in crate::rendering) fn footprints(&self) -> impl Iterator<Item = OutputFootprint> + '_ {
        self.by_rig.values().filter_map(Capture::footprint)
    }

    /// The pose, the projection kind (true for perspective) and the
    /// footprint of the capture of each rig.
    pub(super) fn sights(&self) -> impl Iterator<Item = (Entity, Transform, bool, Option<OutputFootprint>)> + '_ {
        self.by_rig.iter().map(|(&rig, capture)| {
            (rig, capture.pose, capture.perspective, capture.footprint())
        })
    }
}

impl Capture {
    fn footprint(&self) -> Option<OutputFootprint> {
        let mut projection = self.projection.clone();
        projected_footprint(&mut projection, self.size, self.factor, self.pose)
    }
}

pub(super) fn install(app: &mut App) {
    clipping::register_material::<StandardMaterial>(app);
    readiness::install(app);
    app.init_resource::<SpatialPortalCaptures>().add_systems(
        PostUpdate,
        sync_captures
            .run_if(resource_exists::<Assets<Image>>)
            .run_if(resource_exists::<Assets<PortalClipMaterial>>)
            .in_set(crate::rendering::camera::coverage::OutputCameraRouting)
            .after(PortalCarrySet)
            .before(CardWorldMeshSet)
            .before(CameraUpdateSystems)
            .before(TransformSystems::Propagate)
            .before(AssetEventSystems),
    );
}

fn sync_captures(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    card_cameras: Query<(&PresentsView, &Transform), With<CardViewCamera>>,
    mut rigs: Query<(
        Entity,
        &mut PortalViewRig,
        &mut Camera,
        &mut RenderTarget,
        &Projection,
        &Transform,
        Option<&bevy::camera::CompositingSpace>,
    )>,
    mut captures: ResMut<SpatialPortalCaptures>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PortalClipMaterial>>,
) {
    let mut admitted = HashSet::new();
    let wants_card_outputs = super::wants_card_outputs(Some(&settings), !views.is_empty());
    for (entity, mut rig, mut camera, mut target, projection, pose, space) in &mut rigs {
        if !camera.is_active {
            continue;
        }
        let (RenderTarget::Image(target), Projection::Orthographic(chart)) =
            (&mut *target, projection)
        else {
            continue;
        };
        let observer_camera = if wants_card_outputs {
            match rig.observer() {
                Some(observer) => card_cameras.iter().find(|(view, _)| view.0 == observer),
                None => card_cameras.single().ok(),
            }
        } else {
            None
        };
        let replaces_plane = settings.mode.replaces_plane() && observer_camera.is_some();
        rig.set_spatial_output(replaces_plane, target, &mut images, &mut materials);
        let Some((_, observer)) = observer_camera else { continue };
        let Some(image) = images.get(&target.handle) else { continue };
        let size = image.size();
        let ortho = OrthographicProjection {
            scale: chart.scale,
            viewport_origin: chart.viewport_origin,
            scaling_mode: chart.scaling_mode,
            ..card_camera_projection()
        };
        let (projection, pose, clip) = match settings.projection {
            CardProjection::Orthographic => {
                let ray = rig.map_view_direction(observer.rotation * Vec3::Z).normalize_or(Vec3::Z);
                let (projection, camera) = PortalProjection::along(ortho, pose, ray);
                let exit = rig.exit_plane();
                (projection, camera, (exit.zw().dot(ray.truncate()) != 0.0).then_some(exit))
            }
            CardProjection::Perspective => {
                let eye = rig.map_view_eye(observer.translation);
                let (projection, camera) = PortalProjection::through_eye(ortho, pose, eye);
                (projection, camera, Some(rig.exit_plane()))
            }
        };
        admitted.insert(entity);
        let factor = target.scale_factor;
        let window = rig.window();
        let layer = rig.parallax_layer();
        // The comparison view uses both images at once. In gameplay the
        // spatial camera writes to the rig's image and the plane pass stops.
        let output = if replaces_plane {
            camera.is_active = false;
            target.handle.clone()
        } else if let Some(capture) = captures.by_rig.get(&entity).filter(|capture| !capture.shared && capture.size == size) {
            capture.image.clone()
        } else {
            let comparison = image.clone();
            images.add(comparison)
        };
        let capture = captures.by_rig.entry(entity).or_insert_with(|| Capture {
            camera: commands
                .spawn((
                    SpatialPortalCamera,
                    Camera3d::default(),
                    Tonemapping::None,
                    Msaa::Off,
                    NoIndirectDrawing,
                    bevy::light::cluster::ClusterConfig::Single,
                    Name::new("Spatial portal camera"),
                    Camera {
                        order: camera.order,
                        clear_color: camera.clear_color,
                        ..default()
                    },
                    space
                        .copied()
                        .unwrap_or(crate::rendering::WORLD_COMPOSITING),
                ))
                .id(),
            image: output.clone(),
            size,
            window,
            layer,
            clip,
            projection: projection.clone(),
            pose,
            perspective: settings.projection == CardProjection::Perspective,
            factor,
            shared: replaces_plane,
        });
        capture.image = output;
        capture.shared = replaces_plane;
        capture.size = size;
        capture.pose = pose;
        capture.perspective = settings.projection == CardProjection::Perspective;
        capture.projection = projection.clone();
        capture.window = window;
        capture.layer = layer;
        capture.clip = clip;
        capture.factor = factor;
        commands.entity(capture.camera).insert((
            RenderTarget::Image(bevy::camera::ImageRenderTarget {
                handle: capture.image.clone(),
                scale_factor: factor,
            }),
            projection.into_camera(),
            pose,
            RenderLayers::from_layers(&[layer]),
        ));
    }
    captures.by_rig.retain(|rig, capture| {
        let keep = admitted.contains(rig);
        if !keep {
            commands.entity(capture.camera).try_despawn();
        }
        keep
    });
}
