//! Plan each nested window in the chart of its parent capture.

use std::collections::{HashMap, VecDeque};

use ambition_portal2d::pieces::{
    map_aabb, map_through, portal_map_vec, scale_through, MapConvention, PortalFrame,
};

use super::geometry::{CaptureCameraFrame, ConeRender};
use super::*;

pub(super) const ROOT_CAMERA_ORDER: isize = -8;
const MAX_NESTED_DEPTH: usize = 8;

#[derive(Clone)]
pub(super) struct Seed {
    polygon: Vec<Vec2>,
    capture: CaptureCameraFrame,
    view: Option<CaptureCameraFrame>,
    exit: PortalFrame,
}

impl Seed {
    pub(super) fn from_render(
        depth: u32,
        render: &ConeRender,
        view: Option<CaptureCameraFrame>,
        exit: PortalAperture,
    ) -> Option<Self> {
        (depth > 0).then(|| Self {
            polygon: render.mapped_source_vertices.clone(),
            capture: render.capture,
            view,
            exit: exit.frame,
        })
    }
}

/// A capture for a portal inside another capture.
#[derive(Component, Clone, PartialEq, Eq, Hash)]
pub struct NestedPortalCapture {
    root: Entity,
    path: Vec<PortalChannel>,
}

pub(super) struct Sight<'a> {
    interval: (f32, f32),
    exit: PortalFrame,
    pub(super) occluders: &'a [ae::Aabb],
}

impl Sight<'_> {
    pub(super) fn fraction(
        &self,
        eye: Vec2,
        aperture: &PortalAperture,
        quality: PortalApertureLosQuality,
    ) -> f32 {
        let entry = aperture.frame;
        if (eye - entry.origin).dot(entry.normal) <= 0.0 {
            return 0.0;
        }
        let (first, last) = self.interval;
        let center = (first + last) * 0.5;
        let samples: &[f32] = match quality {
            PortalApertureLosQuality::Low => &[center],
            PortalApertureLosQuality::Medium => &[first, center, last],
        };
        let origin_side = (eye - self.exit.origin).dot(self.exit.normal);
        let clear = samples
            .iter()
            .filter(|&&offset| {
                let face = entry.origin + entry.tangent() * offset;
                let lift = geometry::APERTURE_LOS_SURFACE_LIFT.min((face - self.exit.origin).dot(self.exit.normal).max(0.0));
                let target = face + entry.normal * lift;
                let target_side = (target - self.exit.origin).dot(self.exit.normal);
                if target_side <= 0.0 {
                    return false;
                }
                // Rays start at the exit when the transported eye is behind it.
                let start = if origin_side < 0.0 {
                    eye.lerp(target, -origin_side / (target_side - origin_side))
                } else {
                    eye
                };
                geometry::aperture_los_ray_to(start, target, self.occluders)
                    .hit
                    .is_none()
            })
            .count();
        clear as f32 / samples.len() as f32
    }
}

struct Domain<'a> {
    polygon: &'a [Vec2],
    winding: f32,
}

impl<'a> Domain<'a> {
    fn new(polygon: &'a [Vec2]) -> Option<Self> {
        let origin = *polygon.first()?;
        let area = polygon[1..]
            .windows(2)
            .map(|edge| (edge[0] - origin).perp_dot(edge[1] - origin))
            .sum::<f32>();
        (area.abs() > f32::EPSILON).then_some(Self {
            polygon,
            winding: area.signum(),
        })
    }

    fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let points = self.polygon.iter().copied();
        points.clone().zip(points.cycle().skip(1))
    }

    fn restrict_mouth(&self, aperture: &PortalAperture) -> Option<(f32, f32)> {
        let (mut lo, mut hi) = (-aperture.half_length, aperture.half_length);
        let direction = aperture.frame.tangent();
        for (a, b) in self.edges() {
            let edge = (b - a) * self.winding;
            let origin_side = edge.perp_dot(aperture.frame.origin - a);
            let rate = edge.perp_dot(direction);
            if rate > 0.0 {
                lo = lo.max(-origin_side / rate);
            } else if rate < 0.0 {
                hi = hi.min(-origin_side / rate);
            } else if origin_side < 0.0 {
                return None;
            }
        }
        (lo < hi).then_some((lo, hi))
    }

    fn clip(&self, mut polygon: Vec<Vec2>) -> Vec<Vec2> {
        let mut kept = Vec::new();
        for (a, b) in self.edges() {
            ae::polygon::clip_half_plane(
                &polygon,
                |p| self.winding * (b - a).perp_dot(p - a),
                &mut kept,
            );
            std::mem::swap(&mut polygon, &mut kept);
            if polygon.len() < 3 {
                break;
            }
        }
        polygon
    }
}

fn transport(
    viewer: &PortalViewer,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: MapConvention,
) -> PortalViewer {
    let size = map_aabb(
        ae::Aabb::new(viewer.eye, viewer.half_size),
        &enter.frame,
        &exit.frame,
        convention,
    )
    .half_size()
        * scale_through(enter, exit);
    PortalViewer {
        present: viewer.present,
        observer: viewer.observer,
        room: viewer.room,
        eye: map_through(viewer.eye, enter, exit, convention),
        forward: portal_map_vec(
            viewer.forward,
            enter.frame.normal,
            exit.frame.normal,
            convention,
        ),
        half_size: size,
        ..default()
    }
}

struct View<'a> {
    key: NestedPortalCapture,
    layer: usize,
    viewer: PortalViewer,
    occluders: &'a [ae::Aabb],
    placement: crate::PortalPlacement,
    seed: Seed,
    view_map: Affine3A,
    target_size: UVec2,
}

pub(crate) fn sync(
    mut commands: Commands,
    view_cones: PortalViewCones,
    quality: Res<PortalCaptureQualityBudget>,
    viewers: Option<Res<PortalViewers>>,
    frames: crate::PortalFrames,
    portals: Query<(Entity, &PlacedPortal)>,
    time: Option<Res<crate::PortalPresentedTime>>,
    rigs: Query<(
        Entity,
        &PortalViewRig,
        &Camera,
        &RenderTarget,
        Option<&NestedPortalCapture>,
    )>,
    mut assets: ConeRigAssets,
) {
    let config = view_cones.config();
    let budget = effective_portal_capture_budget(&config, &quality);
    let max_depth = (budget.recursion_depth as usize).min(MAX_NESTED_DEPTH);
    let roots = rigs
        .iter()
        .filter(|(_, _, camera, _, path)| path.is_none() && camera.is_active);
    let mut remaining = budget
        .max_active_captures
        .saturating_sub(roots.clone().count() as u32);
    let mut retained: HashMap<_, _> = rigs
        .iter()
        .filter_map(|(entity, rig, _, target, path)| Some((path?, (entity, rig, target))))
        .collect();
    if let Some(viewers) = viewers.as_ref().filter(|_| max_depth > 0 && remaining > 0) {
        let presented = crate::presented_portals(portals.iter(), time.as_deref());
        let by_room =
            frames.portals_by_room(presented.iter().map(|(entity, portal)| (*entity, portal)));
        let mut pending: Vec<_> = roots
            .filter_map(|(entity, rig, ..)| {
                let viewer = viewers.iter().find(|viewer| {
                    viewer.observer == rig.observer()
                        && frames
                            .in_room(viewer.room)
                            .is_some_and(|placement| placement.room == rig.room())
                })?;
                let placement = frames.in_room(viewer.room)?;
                let all = by_room.in_room(Some(placement.room));
                let entry = find_portal(all, rig.channel())?;
                let (enter, convention) = (entry.aperture(), entry.convention);
                let exit = find_portal(all, rig.channel().partner())?.aperture();
                let seed = rig.nested_seed.as_ref()?;
                let view = View {
                    key: NestedPortalCapture {
                        root: entity,
                        path: Vec::new(),
                    },
                    layer: rig.parallax_layer(),
                    viewer: transport(viewer, &enter, &exit, convention),
                    occluders: &viewer.occluders,
                    placement,
                    seed: seed.clone(),
                    view_map: rig.view_map,
                    target_size: rig.target_size,
                };
                Some((viewer.eye.distance_squared(enter.frame.origin), view))
            })
            .collect();
        pending.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.key.root.cmp(&b.1.key.root)));
        let mut queue: VecDeque<_> = pending.into_iter().map(|(_, view)| view).collect();
        let used: HashSet<_> = rigs.iter().map(|(_, rig, ..)| rig.backdrop_slot).collect();
        let mut slots = (0..).filter(|slot| !used.contains(slot));
        while let Some(parent) = queue.pop_front() {
            if remaining == 0 {
                break;
            }
            let Some(domain) = Domain::new(&parent.seed.polygon) else {
                continue;
            };
            let room = parent.placement.room;
            let config = view_cones.config_in(room);
            let all = by_room.in_room(Some(room));
            let mut candidates: Vec<_> = all.iter().collect();
            candidates.sort_unstable_by(|a, b| {
                parent
                    .viewer
                    .eye
                    .distance_squared(a.pos)
                    .total_cmp(&parent.viewer.eye.distance_squared(b.pos))
                    .then(
                        portal_channel_render_slot(a.channel)
                            .cmp(&portal_channel_render_slot(b.channel)),
                    )
            });
            for portal in candidates {
                let Some(partner) = find_portal(all, portal.channel.partner()) else {
                    continue;
                };
                let enter = portal.aperture();
                let exit = partner.aperture();
                // The map of this pair's connection.
                let convention = portal.convention;
                let Some(interval) = domain.restrict_mouth(&enter) else {
                    continue;
                };
                let sight = Sight {
                    interval,
                    exit: parent.seed.exit,
                    occluders: parent.occluders,
                };
                let frame = parent.placement.frame;
                let plan = geometry::compute_cone_in_view(
                    portal,
                    &partner,
                    &config,
                    Some(&parent.viewer),
                    frame.size,
                    convention,
                    Some(&sight),
                );
                if plan.target <= 0.0
                    || (parent.viewer.eye - enter.frame.origin).dot(enter.frame.normal) <= 0.0
                {
                    continue;
                }
                let cone = blend_cones(
                    &plan.min,
                    &plan.wedge,
                    smooth01(plan.target),
                    &enter,
                    &exit,
                    convention,
                );
                let (z, dominant) =
                    mesh::pane_z(&config, Some(&parent.viewer), portal, &partner, None);
                let mapped_capture =
                    mapped_camera_frame(Some(parent.seed.capture), &enter, &exit, convention)
                        .unwrap();
                let mapped_view = mapped_camera_frame(parent.seed.view, &enter, &exit, convention);
                let polygon = domain.clip(cone.entry_quad.to_vec());
                let Some(mut render) = geometry::project_window_polygon(
                    polygon,
                    &enter,
                    &exit,
                    &frame,
                    z,
                    Some(mapped_capture),
                    convention,
                ) else {
                    continue;
                };
                // Each mapped capture texel covers one texel of the parent target.
                let full = parent.target_size;
                let mut key = parent.key.clone();
                key.path.push(portal.channel);
                let held = retained.remove(&key);
                let previous = held.map_or(UVec2::ZERO, |(_, rig, _)| rig.target_size);
                let size = render.crop_capture(full, previous);
                let view_map = render_view_map(&frame, &enter, &exit, convention) * parent.view_map;
                let slot =
                    held.map_or_else(|| slots.next().unwrap(), |(_, rig, _)| rig.backdrop_slot);
                let layer = PrivateCameraLayer::PortalBackdrop.at(slot);
                let (mesh, material, window, camera) = match held {
                    Some((camera, rig, _)) => {
                        // The card view disables the source camera for one frame.
                        commands.entity(camera).entry::<Camera>().and_modify(|mut source| {
                            source.is_active = true;
                        });
                        if let Some(mut mesh) = assets.meshes.get_mut(&rig.mesh) {
                            apply_mesh(&mut mesh, &render);
                        }
                        (rig.mesh.clone(), rig.material.clone(), rig.cone, camera)
                    }
                    None => {
                        let mesh = assets.meshes.add(make_mesh(&render));
                        let material = assets.materials.reserve_handle();
                        let window = commands
                            .spawn((
                                PreparedPlanarMesh {
                                    mesh: mesh.clone(),
                                    material: material.clone(),
                                },
                                PortalConeMesh,
                                parent.placement.stamp(),
                                Visibility::Inherited,
                                bevy::camera::visibility::NoFrustumCulling,
                                Name::new("Nested portal window"),
                            ))
                            .id();
                        let camera = commands
                            .spawn((
                                Camera2d,
                                Msaa::Off,
                                key.clone(),
                                Name::new("Nested portal capture"),
                                Camera {
                                    order: ROOT_CAMERA_ORDER - key.path.len() as isize,
                                    clear_color: ClearColorConfig::Custom(CAPTURE_CLEAR),
                                    ..default()
                                },
                            ))
                            .id();
                        (mesh, material, window, camera)
                    }
                };
                let target = held.and_then(|(_, _, target)| match target {
                    RenderTarget::Image(target) if size == previous => Some(target.handle.clone()),
                    _ => None,
                });
                let image = target.unwrap_or_else(|| capture_image(&mut assets.images, size));
                let draw = PortalClipMaterial::window(
                    config.tint,
                    image.clone(),
                    render
                        .capture
                        .visible_half(exit.frame.origin, exit.frame.normal),
                );
                if assets.materials.get(&material) != Some(&draw) {
                    assets.materials.insert(material.id(), draw).ok();
                }
                commands.entity(window).insert((
                    Transform::from_translation(render.centroid),
                    RenderLayers::from_layers(&[parent.layer]),
                ));
                commands.entity(camera).insert((
                    RenderTarget::Image(ImageRenderTarget::from(image)),
                    Projection::Orthographic(OrthographicProjection {
                        scaling_mode: ScalingMode::Fixed {
                            width: render.capture.size.x,
                            height: render.capture.size.y,
                        },
                        ..OrthographicProjection::default_2d()
                    }),
                    Transform::from_translation(frame.to_render(render.capture.center, 0.0))
                        .with_rotation(render.capture.render_rotation()),
                    capture_render_layers(layer, frames.band(room)),
                    PortalViewRig {
                        room,
                        observer: parent.viewer.observer,
                        drawn_for: None,
                        channel: portal.channel,
                        view_map,
                        exit_plane: crate::clip_plane_render(
                            &frame,
                            exit.frame.origin,
                            exit.frame.normal,
                        ),
                        nested_seed: None,
                        backdrop_slot: slot,
                        parallax_anchor: frame
                            .to_render(mapped_view.unwrap_or(mapped_capture).center, 0.0)
                            .truncate(),
                        parallax_view: mapped_view,
                        rebuild: RebuildKey {
                            world_size: frame.size,
                            tex: full,
                        },
                        blend: plan.target,
                        shown: WindowShape::SHUT,
                        target_size: size,
                        spatial_output: None,
                        mesh,
                        material,
                        cone: window,
                        captured: Some(render.capture),
                        pane_dominant: dominant,
                        drawn: true,
                        idle_secs: 0.0,
                    },
                ));
                if key.path.len() < max_depth {
                    queue.push_back(View {
                        key,
                        layer,
                        viewer: transport(&parent.viewer, &enter, &exit, convention),
                        occluders: parent.occluders,
                        placement: parent.placement,
                        view_map,
                        target_size: size,
                        seed: Seed {
                            polygon: render.mapped_source_vertices,
                            capture: render.capture,
                            view: mapped_view,
                            exit: exit.frame,
                        },
                    });
                }
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
    }
    for (_, (entity, rig, _)) in retained {
        retire_rig(&mut commands, entity, rig);
    }
}

#[cfg(test)]
mod tests;
