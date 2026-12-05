//! Draw the scene through a portal that has native mesh geometry.

mod readiness;

use std::collections::{HashMap, HashSet};

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_portal2d_presentation::{PortalSpatialSource, PortalViewRig, carry_through_pairs};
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
    CAMERA_DISTANCE, CardViewSettings, card_camera_projection, world_mesh::CardWorldMeshSet,
};
use crate::rendering::camera::coverage::{OutputFootprint, footprint};

#[derive(Component)]
pub(super) struct SpatialPortalCamera;

struct Capture {
    camera: Entity,
    image: Handle<Image>,
    size: UVec2,
    window: Entity,
    layer: usize,
    projection: OrthographicProjection,
    pose: Transform,
    factor: f32,
}

#[derive(Resource, Default)]
pub(in crate::rendering) struct SpatialPortalCaptures {
    by_rig: HashMap<Entity, Capture>,
    ready: readiness::ReadyImages,
}

impl SpatialPortalCaptures {
    pub(super) fn has_rig(&self, rig: Entity) -> bool {
        self.by_rig.contains_key(&rig)
    }

    pub(super) fn image_for(&self, window: Entity) -> Option<&Handle<Image>> {
        let capture = self
            .by_rig
            .values()
            .find(|capture| capture.window == window)?;
        self.ready
            .contains(capture.image.id())
            .then_some(&capture.image)
    }

    pub(super) fn routes(&self) -> impl Iterator<Item = (Entity, usize)> + '_ {
        self.by_rig
            .iter()
            .map(|(&rig, capture)| (rig, capture.layer))
    }

    pub(in crate::rendering) fn footprints(&self) -> impl Iterator<Item = OutputFootprint> + '_ {
        self.by_rig.values().filter_map(|capture| {
            footprint(
                capture.projection.clone(),
                capture.size,
                capture.factor,
                capture.pose,
            )
        })
    }
}

pub(super) fn install(app: &mut App) {
    let captures = SpatialPortalCaptures::default();
    readiness::install(app, captures.ready.clone());
    app.insert_resource(captures).add_systems(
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
            if !camera.is_active || !rooms.contains(&rig.room()) {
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
            admitted.insert(entity);
            let projection = OrthographicProjection {
                scale: chart.scale,
                viewport_origin: chart.viewport_origin,
                scaling_mode: chart.scaling_mode,
                ..card_camera_projection()
            };
            let pose = pose.with_translation(pose.translation + Vec3::Z * CAMERA_DISTANCE);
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
                projection: projection.clone(),
                pose,
                factor,
            });
            if capture.size != size {
                capture.image = new_capture_image(&mut images, size);
                capture.size = size;
            }
            capture.pose = pose;
            capture.projection = projection.clone();
            capture.window = window;
            capture.layer = layer;
            capture.factor = factor;
            commands.entity(capture.camera).insert((
                RenderTarget::Image(ImageRenderTarget {
                    handle: capture.image.clone(),
                    scale_factor: factor,
                }),
                Projection::Orthographic(projection),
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
