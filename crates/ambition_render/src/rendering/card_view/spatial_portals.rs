//! Native mesh parts from the portal carry partition.

use bevy::platform::collections::{HashMap, HashSet};

use ambition_platformer2d_core::{config::bevy_size_to_world, polygon::clip_half_plane};
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_portal2d_presentation::{
    PortalCarrySet, PortalSpatialCarries, PortalSpatialSource, PortalWorldFrame,
};
use bevy::camera::{primitives::MeshAabb, visibility::RenderLayers};
use bevy::math::{DVec3, DVec4};
use bevy::mesh::{
    PrimitiveTopology, VertexAttributeValues, morph::MorphWeights, skinning::SkinnedMesh,
};
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::{CardScope, world_mesh::CardWorldMeshSet};

pub(super) fn install(app: &mut App) {
    app.init_resource::<PortalSpatialCarries>().add_systems(
        PostUpdate,
        prepare_sources
            .run_if(resource_exists::<Assets<Mesh>>)
            .run_if(resource_exists::<Assets<StandardMaterial>>)
            .after(crate::rendering::view_isolation::isolate_live_rooms)
            .before(PortalCarrySet),
    );
    app.add_systems(
        PostUpdate,
        draw_meshes
            .run_if(resource_exists::<Assets<Mesh>>)
            .in_set(CardWorldMeshSet)
            .after(PortalCarrySet),
    );
}

type Sources = (
    With<InRoomInstance>,
    Without<CardScope>,
    Without<Sprite>,
    Without<Mesh2d>,
    Without<SkinnedMesh>,
    Without<MorphWeights>,
);

fn prepare_sources(
    mut commands: Commands,
    settings: Res<super::CardViewSettings>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    transforms: TransformHelper,
    mut sources: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            Option<&mut PortalSpatialSource>,
        ),
        Sources,
    >,
    marked: Query<Entity, With<PortalSpatialSource>>,
) {
    let active = super::wants_card_outputs(Some(&settings), !views.is_empty());
    for (entity, mesh, material, current) in &mut sources {
        let spatial = active
            .then(|| meshes.get(&mesh.0))
            .flatten()
            .filter(|mesh| supports_clipping(mesh))
            .filter(|_| {
                materials.get(&material.0).is_some_and(|material| {
                    matches!(material.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_))
                })
            })
            .and_then(|mesh| {
                Some(PortalSpatialSource {
                    bounds: mesh.compute_aabb()?,
                    pose: transforms.compute_global_transform(entity).ok()?,
                })
            });
        match (current, spatial) {
            (Some(mut current), Some(next)) => {
                current.set_if_neq(next);
            }
            (None, Some(next)) => {
                commands.entity(entity).try_insert(next);
            }
            (Some(_), None) => {
                commands.entity(entity).try_remove::<PortalSpatialSource>();
            }
            (None, None) => {}
        }
    }
    for entity in &marked {
        if !sources.contains(entity) {
            commands.entity(entity).try_remove::<PortalSpatialSource>();
        }
    }
}

#[derive(Component)]
struct SpatialCard {
    clipped: Option<Handle<Mesh>>,
}

type DrawKey = (Entity, usize);

#[allow(clippy::too_many_arguments)]
fn draw_meshes(
    mut commands: Commands,
    settings: Res<super::CardViewSettings>,
    views: Query<(), With<ambition_sim_view::LocalView>>,
    carries: Res<PortalSpatialCarries>,
    sources: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &GlobalTransform,
            &InheritedVisibility,
        ),
        (Sources, With<PortalSpatialSource>),
    >,
    mut draws: Query<
        (
            &mut SpatialCard,
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut GlobalTransform,
        ),
        With<CardScope>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut retained: Local<HashMap<DrawKey, Entity>>,
    mut shown: Local<HashSet<DrawKey>>,
) {
    shown.clear();
    if super::wants_card_outputs(Some(&settings), !views.is_empty()) {
        let cuts: HashMap<_, _> = carries
            .0
            .iter()
            .flat_map(|family| family.members.iter().map(move |entity| (*entity, family)))
            .collect();
        for (source, mesh, material, pose, visibility) in &sources {
            if !visibility.get() {
                continue;
            }
            let family = cuts.get(&source);
            let count = family.map_or(1, |family| family.pieces.len());
            for index in 0..count {
                let key = (source, index);
                let (place, clipped) = if let Some(family) = family {
                    let piece = &family.pieces[index];
                    let Some(place) = transfer_pose(family.frame, piece.map, pose) else {
                        continue;
                    };
                    let mirrored = piece.map.reflected();
                    let clipped = meshes
                        .get(&mesh.0)
                        .and_then(|mesh| clip_mesh(mesh, &place, &piece.planes, mirrored));
                    let Some(clipped) = clipped else {
                        continue;
                    };
                    (place, Some(clipped))
                } else {
                    (*pose, None)
                };
                shown.insert(key);
                let current = retained
                    .get(&key)
                    .and_then(|entity| draws.get_mut(*entity).ok());
                if let Some((mut draw, mut bound_mesh, mut bound_material, mut bound_pose)) =
                    current
                {
                    let handle = bind_mesh(&mut meshes, &mut draw.clipped, &mesh.0, clipped);
                    bound_mesh.set_if_neq(Mesh3d(handle));
                    bound_material.set_if_neq(material.clone());
                    bound_pose.set_if_neq(place);
                } else {
                    let mut clipped_handle = None;
                    let handle = bind_mesh(&mut meshes, &mut clipped_handle, &mesh.0, clipped);
                    let entity = commands
                        .spawn((
                            SpatialCard {
                                clipped: clipped_handle,
                            },
                            CardScope::Source(source),
                            Mesh3d(handle),
                            material.clone(),
                            place,
                            InheritedVisibility::VISIBLE,
                            RenderLayers::none(),
                            Name::new("Spatial card mesh"),
                        ))
                        .id();
                    retained.insert(key, entity);
                }
            }
        }
    }
    retained.retain(|key, entity| {
        let keep = shown.contains(key);
        if !keep {
            commands.entity(*entity).try_despawn();
        }
        keep
    });
}

pub(super) fn bind_mesh(
    meshes: &mut Assets<Mesh>,
    held: &mut Option<Handle<Mesh>>,
    original: &Handle<Mesh>,
    clipped: Option<Mesh>,
) -> Handle<Mesh> {
    let Some(clipped) = clipped else {
        *held = None;
        return original.clone();
    };
    if let Some(handle) = held.as_ref().filter(|handle| meshes.contains(handle.id())) {
        let _ = meshes.insert(handle.id(), clipped);
        return handle.clone();
    }
    let handle = meshes.add(clipped);
    *held = Some(handle.clone());
    handle
}

fn transfer_pose(
    frame: PortalWorldFrame,
    map: ambition_platformer2d_core::frame::Sim2,
    pose: &GlobalTransform,
) -> Option<GlobalTransform> {
    if map == ambition_platformer2d_core::frame::Sim2::IDENTITY {
        return Some(*pose);
    }
    let center = pose.translation();
    let target = map
        .point(bevy_size_to_world(frame.size, center.truncate()))
        .ok()?;
    let scale = map.scale();
    let render_direction = |dir| {
        let mapped = map.direction(dir) * scale;
        Vec3::new(mapped.x, -mapped.y, 0.0)
    };
    let transfer = Mat3::from_cols(
        render_direction(Vec2::X),
        render_direction(Vec2::NEG_Y),
        Vec3::Z * scale,
    );
    let affine = pose.affine();
    let origin = frame.to_render(target, center.z * scale);
    let matrix = Mat4::from_cols(
        (transfer * Vec3::from(affine.matrix3.x_axis)).extend(0.0),
        (transfer * Vec3::from(affine.matrix3.y_axis)).extend(0.0),
        (transfer * Vec3::from(affine.matrix3.z_axis)).extend(0.0),
        origin.extend(1.0),
    );
    matrix.is_finite().then(|| GlobalTransform::from(matrix))
}

pub(super) fn supports_clipping(mesh: &Mesh) -> bool {
    mesh.primitive_topology() == PrimitiveTopology::TriangleList
        && mesh.try_attributes().is_ok_and(|mut attributes| {
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                return false;
            };
            !positions.is_empty()
                && attributes.all(|(_, values)| {
                    values.len() == positions.len()
                        && matches!(
                            values,
                            VertexAttributeValues::Float32(_)
                                | VertexAttributeValues::Float32x2(_)
                                | VertexAttributeValues::Float32x3(_)
                                | VertexAttributeValues::Float32x4(_)
                        )
                })
        })
}

#[derive(Clone, Copy)]
struct Sample {
    triangle: [usize; 3],
    weights: DVec3,
}

impl Sample {
    fn scalar(&self, field: impl Fn(usize) -> f32) -> f32 {
        let [a, b, c] = self.triangle.map(field).map(f64::from);
        self.weights.dot(DVec3::new(a, b, c)) as f32
    }

    fn vector<const N: usize>(&self, field: &[[f32; N]]) -> [f32; N] {
        std::array::from_fn(|axis| self.scalar(|index| field[index][axis]))
    }
}

pub(super) fn clip_mesh(
    source: &Mesh,
    place: &GlobalTransform,
    planes: &[Vec4],
    mirrored: bool,
) -> Option<Mesh> {
    let VertexAttributeValues::Float32x3(points) = source.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let planes: Vec<_> = planes
        .iter()
        .map(|&plane| mesh_local_plane(place, plane))
        .collect();

    let mut poly = Vec::new();
    let mut next = Vec::new();
    let mut samples = Vec::new();
    // Clip the triangle weights. Use the same weights for each vertex attribute.
    let indices: Vec<_> = source.indices().map_or_else(
        || (0..points.len()).collect(),
        |indices| indices.iter().collect(),
    );
    for indices in indices.chunks_exact(3) {
        let triangle = [indices[0], indices[1], indices[2]];
        let [Some(a), Some(b), Some(c)] =
            triangle.map(|index| points.get(index).map(|p| p.map(f64::from)))
        else {
            continue;
        };
        poly.clear();
        poly.extend([DVec3::X, DVec3::Y, DVec3::Z]);
        for plane in &planes {
            let sides = DVec3::new(
                plane.dot(DVec4::new(a[0], a[1], a[2], 1.0)),
                plane.dot(DVec4::new(b[0], b[1], b[2], 1.0)),
                plane.dot(DVec4::new(c[0], c[1], c[2], 1.0)),
            );
            clip_half_plane(&poly, |weights| sides.dot(weights), &mut next);
            std::mem::swap(&mut poly, &mut next);
            if poly.len() < 3 {
                break;
            }
        }
        let Some((anchor, rest)) = poly.split_first() else {
            continue;
        };
        for edge in rest.windows(2) {
            let [b, c] = if mirrored {
                [edge[1], edge[0]]
            } else {
                [edge[0], edge[1]]
            };
            samples.extend([*anchor, b, c].map(|weights| Sample { triangle, weights }));
        }
    }
    if samples.is_empty() {
        return None;
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    for (attribute, field) in source.attributes() {
        let field = match field {
            VertexAttributeValues::Float32(values) => VertexAttributeValues::Float32(
                samples
                    .iter()
                    .map(|sample| sample.scalar(|i| values[i]))
                    .collect(),
            ),
            VertexAttributeValues::Float32x2(values) => VertexAttributeValues::Float32x2(
                samples.iter().map(|sample| sample.vector(values)).collect(),
            ),
            VertexAttributeValues::Float32x3(values) => VertexAttributeValues::Float32x3(
                samples.iter().map(|sample| sample.vector(values)).collect(),
            ),
            VertexAttributeValues::Float32x4(values) => VertexAttributeValues::Float32x4(
                samples.iter().map(|sample| sample.vector(values)).collect(),
            ),
            _ => return None,
        };
        mesh.insert_attribute(attribute.clone(), field);
    }
    Some(mesh)
}

pub(super) fn mesh_local_plane(place: &GlobalTransform, plane: Vec4) -> DVec4 {
    let affine = place.affine();
    let normal = DVec3::new(plane.z.into(), plane.w.into(), 0.0);
    let origin = DVec3::new(plane.x.into(), plane.y.into(), 0.0);
    let offset = normal.dot(Vec3::from(affine.translation).as_dvec3() - origin);
    let local = affine.matrix3.transpose() * Vec3::new(plane.z, plane.w, 0.0);
    DVec4::new(local.x.into(), local.y.into(), local.z.into(), offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::{RoomGeometry, World as Room};
    use ambition_platformer2d_shared_tangle::lifecycle::{
        LiveRoomInstance, insert_live_room_component,
    };
    use ambition_portal2d_presentation::{
        CarryQuadPool, PlacedPortal, PortalCarryAtlas, PortalChannel, PortalChannelColor,
        PortalClipMaterial,
    };
    use bevy::camera::visibility::VisibilitySystems;
    use bevy::transform::{TransformPlugin, TransformSystems};

    #[test]
    fn a_spatial_mesh_keeps_its_depth_and_material_through_a_scaled_portal() {
        let mut app = App::new();
        let frame = PortalWorldFrame {
            size: Vec2::new(1000.0, 600.0),
        };
        insert_live_room_component(
            app.world_mut(),
            RoomGeometry(Room::new(
                "spatial portal fixture",
                frame.size,
                frame.size * 0.5,
                Vec::new(),
            )),
        );
        app.add_plugins(TransformPlugin)
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<PortalClipMaterial>>()
            .init_resource::<PortalCarryAtlas>()
            .init_resource::<CarryQuadPool>()
            .insert_resource(super::super::CardViewSettings::for_game(
                super::super::CardViewMode::SideOn,
            ))
            .configure_sets(
                PostUpdate,
                CardWorldMeshSet
                    .after(TransformSystems::Propagate)
                    .after(VisibilitySystems::VisibilityPropagate),
            )
            .add_systems(
                PostUpdate,
                ambition_portal2d_presentation::carry_through_pairs
                    .in_set(PortalCarrySet)
                    .before(TransformSystems::Propagate),
            );
        install(&mut app);

        let world = app.world_mut();
        world.spawn(ambition_sim_view::LocalView);
        let channel = PortalChannel::Authored(PortalChannelColor::Purple);
        for (channel, position, normal, half_length) in [
            (channel, Vec2::new(500.0, 300.0), Vec2::NEG_X, 100.0),
            (channel.partner(), Vec2::new(800.0, 300.0), Vec2::X, 50.0),
        ] {
            // The pair's connection reflects (stated: an authored pair
            // rotates by default).
            world.spawn(PlacedPortal {
                convention: ambition_platformer2d_core::frame::MapConvention::Reflection,
                ..PlacedPortal::fixed(channel, position, normal, half_length).unwrap()
            });
        }
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(40.0, 26.0, 18.0));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                unlit: true,
                ..default()
            });
        let source = world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                InRoomInstance(LiveRoomInstance::ACTIVATION),
                Transform::from_translation(frame.to_render(Vec2::new(498.0, 300.0), 2.0)),
                Visibility::Visible,
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        app.update();

        let world = app.world_mut();
        assert!(world.get::<PortalSpatialSource>(source).is_some());
        let families = world.resource::<PortalSpatialCarries>();
        let [family] = families.0.as_slice() else {
            panic!("one mesh family");
        };
        assert_eq!(family.members, [source]);
        assert!(
            family
                .pieces
                .iter()
                .any(|piece| piece.map.reflected() && piece.map.scale() == 0.5)
        );
        let atlas = &world.resource::<PortalCarryAtlas>().load;
        assert_eq!(
            (atlas.families, atlas.texture_bytes, atlas.material_proxies),
            (1, 0, 0)
        );
        let mut query = world.query_filtered::<(
            &Mesh3d, &MeshMaterial3d<StandardMaterial>, &GlobalTransform,
        ), With<SpatialCard>>();
        let mut bounds = query
            .iter(world)
            .map(|(draw, bound, at)| {
                assert_eq!(bound.0, material);
                assert_ne!(draw.0, mesh);
                let assets = world.resource::<Assets<Mesh>>();
                let clipped = assets.get(&draw.0).unwrap();
                let VertexAttributeValues::Float32x3(vertices) =
                    clipped.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
                else {
                    panic!("mesh positions");
                };
                let VertexAttributeValues::Float32x3(normals) =
                    clipped.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap()
                else {
                    panic!("mesh normals");
                };
                let points: Vec<_> = vertices
                    .iter()
                    .map(|p| at.transform_point(Vec3::from_array(*p)))
                    .collect();
                let normal_transform = at.affine().matrix3.inverse().transpose();
                for (triangle, normals) in points.chunks_exact(3).zip(normals.chunks_exact(3)) {
                    let cross = (triangle[1] - triangle[0]).cross(triangle[2] - triangle[0]);
                    let normal = normal_transform * Vec3::from_array(normals[0]);
                    assert!(cross.length_squared() < 1e-8 || cross.dot(normal) > 0.0);
                }
                let min_z = points.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
                let max_z = points.iter().map(|p| p.z).fold(f32::NEG_INFINITY, f32::max);
                let min_x = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                let max_x = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                (at.translation().x, min_x, max_x, max_z - min_z)
            })
            .collect::<Vec<_>>();
        bounds.sort_by(|a, b| a.0.total_cmp(&b.0));
        let [entry, exit] = bounds.as_slice() else {
            panic!("entry and exit meshes");
        };
        assert!(entry.2 <= 0.001 && entry.1 < -10.0);
        assert!(exit.1 >= 299.999 && exit.2 > 305.0);
        assert!((entry.3 - 18.0).abs() < 0.001 && (exit.3 - 9.0).abs() < 0.001);

        world
            .entity_mut(source)
            .insert(Transform::from_xyz(-100.0, 0.0, 2.0));
        app.update();
        let world = app.world_mut();
        assert!(world.resource::<PortalSpatialCarries>().0.is_empty());
        let (remaining, bound, _) = query.single(world).unwrap();
        assert_eq!(remaining.0, mesh);
        assert_eq!(bound.0, material);
    }
}
