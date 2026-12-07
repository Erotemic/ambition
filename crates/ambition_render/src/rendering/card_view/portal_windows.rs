//! Draw the card view through a portal.

pub(super) mod clipping;
mod projection;
mod readiness;

use std::collections::{HashMap, HashSet};

use ambition_portal2d_presentation::{PortalCarrySet, PortalViewRig};
use ambition_sim_view::PresentsView;
use bevy::asset::AssetEventSystems;
use bevy::camera::{
    CameraUpdateSystems, ImageRenderTarget, RenderTarget, visibility::RenderLayers,
};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::{Msaa, NoIndirectDrawing};
use bevy::transform::TransformSystems;

use super::{
    CardProjection, CardViewCamera, CardViewSettings, card_camera_projection, world_mesh::CardWorldMeshSet,
};
use crate::rendering::camera::coverage::{OutputFootprint, projected_footprint};
use projection::PortalProjection;

#[derive(Component)]
pub(super) struct SpatialPortalCamera;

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
    pub(super) fn sights(&self) -> impl Iterator<Item = (Entity, Transform, bool, OutputFootprint)> + '_ {
        self.by_rig.iter().filter_map(|(&rig, capture)| {
            Some((rig, capture.pose, capture.perspective, capture.footprint()?))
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
    rigs: Query<(
        Entity,
        &PortalViewRig,
        &Camera,
        &RenderTarget,
        &Projection,
        &Transform,
        Option<&bevy::camera::CompositingSpace>,
    )>,
    mut captures: ResMut<SpatialPortalCaptures>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut admitted = HashSet::new();
    if super::wants_card_outputs(Some(&settings), !views.is_empty()) {
        for (entity, rig, camera, target, projection, pose, space) in &rigs {
            if !camera.is_active {
                continue;
            }
            let (RenderTarget::Image(target), Projection::Orthographic(chart)) =
                (target, projection)
            else {
                continue;
            };
            let Some(size) = images.get(&target.handle).map(Image::size) else {
                continue;
            };
            let ortho = OrthographicProjection {
                scale: chart.scale,
                viewport_origin: chart.viewport_origin,
                scaling_mode: chart.scaling_mode,
                ..card_camera_projection()
            };
            let observer_camera = match rig.observer() {
                Some(observer) => card_cameras.iter().find(|(view, _)| view.0 == observer),
                None => card_cameras.single().ok(),
            };
            let Some((_, observer)) = observer_camera else { continue };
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
            let capture = captures.by_rig.entry(entity).or_insert_with(|| Capture {
                camera: commands
                    .spawn((
                        SpatialPortalCamera,
                        Camera3d::default(),
                        Tonemapping::None,
                        Msaa::Off,
                        NoIndirectDrawing,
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
                image: new_capture_image(&mut images, size),
                size,
                window,
                layer,
                clip,
                projection: projection.clone(),
                pose,
                perspective: settings.projection == CardProjection::Perspective,
                factor,
            });
            if capture.size != size {
                capture.image = new_capture_image(&mut images, size);
                capture.size = size;
            }
            capture.pose = pose;
            capture.perspective = settings.projection == CardProjection::Perspective;
            capture.projection = projection.clone();
            capture.window = window;
            capture.layer = layer;
            capture.clip = clip;
            capture.factor = factor;
            commands.entity(capture.camera).insert((
                RenderTarget::Image(ImageRenderTarget {
                    handle: capture.image.clone(),
                    scale_factor: factor,
                }),
                projection.into_camera(),
                pose,
                RenderLayers::from_layers(&[layer]),
            ));
        }
    }
    captures.by_rig.retain(|rig, capture| {
        let keep = admitted.contains(rig);
        if !keep {
            commands.entity(capture.camera).try_despawn();
        }
        keep
    });
}

fn new_capture_image(images: &mut Assets<Image>, size: UVec2) -> Handle<Image> {
    let mut image = Image::new_uninit(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    images.add(image)
}
