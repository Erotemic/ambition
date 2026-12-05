//! Draw the card view through a portal.

pub(super) mod clipping;
mod projection;
mod readiness;

use std::collections::{HashMap, HashSet};

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_portal2d_presentation::{PortalSpatialSource, PortalViewRig, carry_through_pairs};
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
    CardViewCamera, CardViewSettings, card_camera_projection, world_mesh::CardWorldMeshSet,
};
use crate::rendering::camera::coverage::{OutputFootprint, footprint_in_chart};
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
    ray: Vec3,
    factor: f32,
}

#[derive(Resource, Default)]
pub(in crate::rendering) struct SpatialPortalCaptures {
    by_rig: HashMap<Entity, Capture>,
}

impl SpatialPortalCaptures {
    pub(super) fn has_rig(&self, rig: Entity) -> bool {
        self.by_rig.contains_key(&rig)
    }

    pub(super) fn backdrop_offset(&self, rig: Entity, depth: f32) -> Vec3 {
        self.by_rig.get(&rig).map_or(Vec3::ZERO, |capture| {
            (capture.ray.truncate() * (depth / capture.ray.z)).extend(0.0)
        })
    }

    pub(super) fn image_for(&self, window: Entity) -> Option<&Handle<Image>> {
        self.by_rig
            .values()
            .find(|capture| capture.window == window)
            .map(|capture| &capture.image)
    }

    pub(super) fn routes(&self) -> impl Iterator<Item = (Entity, usize, Option<Vec4>)> + '_ {
        self.by_rig
            .iter()
            .map(|(&rig, capture)| (rig, capture.layer, capture.clip))
    }

    pub(in crate::rendering) fn footprints(&self) -> impl Iterator<Item = OutputFootprint> + '_ {
        self.by_rig.values().filter_map(|capture| {
            footprint_in_chart(
                capture.projection.chart.clone(),
                capture.size,
                capture.factor,
                capture.pose,
                capture.projection.chart_from_view(),
            )
        })
    }
}

pub(super) fn install(app: &mut App) {
    clipping::register_material::<StandardMaterial>(app);
    readiness::install(app);
    app.init_resource::<SpatialPortalCaptures>().add_systems(
        PostUpdate,
        sync_captures
            .run_if(resource_exists::<Assets<Image>>)
            .after(carry_through_pairs)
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
    spatial: Query<(&InRoomInstance, &InheritedVisibility), With<PortalSpatialSource>>,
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
        let rooms: HashSet<_> = spatial
            .iter()
            .filter_map(|(room, visible)| visible.get().then_some(room.0))
            .collect();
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
            let ray = observer_camera
                .map(|(_, place)| rig.map_view_direction(place.rotation * Vec3::Z))
                .filter(|ray| ray.is_finite() && ray.z > f32::EPSILON)
                .map_or(Vec3::Z, Vec3::normalize);
            let oblique_depth_one = ray != Vec3::Z && !rig.allows_nested_windows();
            if !oblique_depth_one && !rooms.contains(&rig.room()) {
                continue;
            }
            admitted.insert(entity);
            let (projection, pose) = PortalProjection::along(ortho, pose, ray);
            let factor = target.scale_factor;
            let window = rig.window();
            let layer = rig.parallax_layer();
            let exit = rig.exit_plane();
            // The window already clips rays that stay on one side of the plane.
            let clip = (exit.zw().dot(ray.truncate()) != 0.0).then_some(exit);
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
                ray,
                factor,
            });
            if capture.size != size {
                capture.image = new_capture_image(&mut images, size);
                capture.size = size;
            }
            capture.pose = pose;
            capture.ray = ray;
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
