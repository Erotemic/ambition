use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
use ambition_sim_view::{LocalView, LocalViewId, PresentsView, ViewsOnHand};
use bevy::camera::{visibility::RenderLayers, CameraProjection, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::prelude::Mat2;
use bevy::prelude::{
    Camera, Camera2d, Component, Entity, Has, OrthographicProjection, Projection,
    Query, Rect, Res, Transform, UVec2, Vec2, Vec3, With,
};
#[cfg(feature = "card_view")]
use bevy::prelude::Mat4;

use super::PresentedViewFrame;
use super::PresentedViewFrames;
#[cfg(feature = "card_view")]
use crate::rendering::card_view::{
    card_camera_transform, CardViewMode, CardViewSettings,
};

/// The plane output that supplies layout data while a card camera draws.
#[derive(Component)]
pub(crate) struct ReplacedPlaneCamera;

/// Select the cameras that draw each prepared view.
#[derive(bevy::prelude::SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::rendering) struct OutputCameraRouting;

pub(in crate::rendering) struct PlayPlane([Vec2; 4]);

impl PlayPlane {
    /// Intersect the four orthographic view rays with the XY plane.
    pub fn intersect(world_from_chart: Affine3A, area: Rect) -> Option<Self> {
        let back = world_from_chart.transform_vector3(Vec3::Z);
        if back.z.abs() < f32::EPSILON {
            return None;
        }
        let corners = [
            area.min,
            area.max,
            Vec2::new(area.min.x, area.max.y),
            Vec2::new(area.max.x, area.min.y),
        ];
        Some(Self(corners.map(|corner| {
            let point = world_from_chart.transform_point3(corner.extend(0.0));
            (point - back * (point.z / back.z)).truncate()
        })))
    }

    pub fn bounds(&self, right: Vec2) -> Rect {
        let [a, b, c, d] = self
            .0
            .map(|point| Vec2::new(point.dot(right), point.dot(right.perp())));
        Rect {
            min: a.min(b).min(c).min(d),
            max: a.max(b).max(c).max(d),
        }
    }

    fn pixels_per_world(&self, size: Vec2) -> Option<Mat2> {
        let [base, _, top, east] = self.0;
        let world_per_pixel = Mat2::from_cols((east - base) / size.x, (top - base) / size.y);
        let determinant = world_per_pixel.determinant();
        (determinant != 0.0 && determinant.is_finite()).then(|| world_per_pixel.inverse())
    }
}

pub(in crate::rendering) struct OutputFootprint {
    plane: PlayPlane,
    pub logical_size: Vec2,
    #[cfg(feature = "card_view")]
    clip_from_world: Mat4,
    #[cfg(feature = "card_view")]
    far_clip_z: f32,
    #[cfg(feature = "portal_render")]
    pixels: UVec2,
}

impl OutputFootprint {
    pub fn bounds(&self, right: Vec2) -> Rect {
        self.plane.bounds(right)
    }

    /// Get the projected center in logical pixels if the bounds are outside
    /// the view. The origin is the center of the viewport, with Y up.
    pub fn offscreen_center(&self, bounds: Rect) -> Option<Vec2> {
        let [base, opposite, ..] = self.plane.0;
        let matrix = self.plane.pixels_per_world(self.logical_size)?;
        let at = matrix * (bounds.center() - (base + opposite) * 0.5);
        let half = bounds.size() * 0.5;
        let span = matrix.x_axis.abs() * half.x + matrix.y_axis.abs() * half.y;
        let outside_screen = (at.abs() - span).cmpgt(self.logical_size * 0.5).any();
        // Check the axes of both rectangles. A tilted view can miss the
        // bounds at a corner even if their screen rectangles overlap.
        let visible = self.plane.bounds(Vec2::X);
        let outside_plane = bounds.min.cmpgt(visible.max).any() || bounds.max.cmplt(visible.min).any();
        (at.is_finite() && (outside_screen || outside_plane)).then_some(at)
    }

    /// Test a flat local rectangle in the output's own projection.
    #[cfg(feature = "card_view")]
    pub fn sees_quad(&self, place: &Transform, bounds: Rect) -> bool {
        let clip_from_local = self.clip_from_world * place.to_matrix();
        let corners = rectangle_corners(bounds).map(|corner| {
            clip_from_local * corner.extend(0.0).extend(1.0)
        });
        let pad = 1.0 + 2.0 / self.logical_size;
        !corners.iter().all(|p| p.w <= 0.0)
            && !corners.iter().all(|p| p.x > p.w * pad.x)
            && !corners.iter().all(|p| p.x < -p.w * pad.x)
            && !corners.iter().all(|p| p.y > p.w * pad.y)
            && !corners.iter().all(|p| p.y < -p.w * pad.y)
    }

    #[cfg(feature = "card_view")]
    pub fn bounds_at_depth(&self, depth: f32) -> Option<Rect> {
        Some(plane_in_frustum(self.clip_from_world, self.far_clip_z, depth)?.bounds(Vec2::X))
    }

    /// Get the pixel density along two axes in the play plane.
    #[cfg(feature = "portal_render")]
    pub fn texels_per_world(&self, right: Vec2) -> Option<Vec2> {
        let pixels_per_world = self.plane.pixels_per_world(self.pixels.as_vec2())?;
        let density = Vec2::new(
            (pixels_per_world * right).length(),
            (pixels_per_world * right.perp()).length(),
        );
        density.is_finite().then_some(density)
    }
}

pub(in crate::rendering) struct GameplayCoverage<'a> {
    pub source: Entity,
    pub observer: Entity,
    pub frame: &'a PresentedViewFrame,
    pub layers: Option<&'a RenderLayers>,
    pub plane: Option<OutputFootprint>,
    pub cards: Option<OutputFootprint>,
}

/// The play plane shown by each gameplay output. The card output uses the
/// same scene mask as its plane source and has its own footprint.
#[derive(SystemParam)]
pub struct GameplayOutputs<'w, 's> {
    frames: Option<Res<'w, PresentedViewFrames>>,
    views: Query<'w, 's, (Entity, &'static LocalViewId), With<LocalView>>,
    cameras: Query<
        'w,
        's,
        (
            Entity,
            &'static Camera,
            &'static RenderTarget,
            &'static Projection,
            &'static Transform,
            Option<&'static PresentsView>,
            Option<&'static RenderLayers>,
            Has<ReplacedPlaneCamera>,
        ),
        (With<MainCamera>, With<Camera2d>),
    >,
    #[cfg(feature = "card_view")]
    cards: Option<Res<'w, CardViewSettings>>,
    /// Each view's own orbit, which its card camera shows.
    #[cfg(feature = "card_view")]
    orbits: Query<'w, 's, &'static crate::rendering::card_view::orbit::CardViewOrbit>,
    #[cfg(all(feature = "card_view", feature = "portal_render"))]
    spatial_portals: Option<Res<'w, crate::rendering::card_view::portal_windows::SpatialPortalCaptures>>,
}

impl GameplayOutputs<'_, '_> {
    pub(in crate::rendering) fn coverage(&self) -> impl Iterator<Item = GameplayCoverage<'_>> {
        let on_hand = ViewsOnHand::survey(self.views.iter().map(|(view, _)| view));
        self.cameras.iter().filter_map(
            move |(source, camera, target, projection, place, link, layers, replaced)| {
                if !(camera.is_active || replaced)
                    || !matches!(target, RenderTarget::Window(_) | RenderTarget::Image(_))
                {
                    return None;
                }
                let observer = on_hand.presented_by(link.copied())?;
                let (_, _view_id) = self.views.get(observer).ok()?;
                let frame = self.frames.as_deref()?.of(observer)?;
                let Projection::Orthographic(projection) = projection else {
                    return None;
                };
                let pixels = camera.physical_viewport_size()?;
                #[cfg(feature = "card_view")]
                let orbit = self.orbits.get(observer).copied().unwrap_or_default();
                let factor = camera.target_scaling_factor()?;
                let plane = || footprint(projection.clone(), pixels, factor, *place);
                #[cfg(not(feature = "card_view"))]
                let (plane, cards) = (plane(), None);
                #[cfg(feature = "card_view")]
                let (plane, cards) = match self.cards.as_deref() {
                    Some(settings) if settings.mode.replaces_plane() => {
                        (None, card_footprint(settings, frame, orbit, pixels, factor))
                    }
                    Some(settings)
                        if settings.mode == CardViewMode::Inset
                            && *_view_id == LocalViewId::FIRST =>
                    {
                        let inset = settings.inset_size(pixels).and_then(|size| {
                            card_footprint(settings, frame, orbit, size, factor)
                        });
                        (plane(), inset)
                    }
                    _ => (plane(), None),
                };
                Some(GameplayCoverage {
                    source,
                    observer,
                    frame,
                    layers,
                    plane,
                    cards,
                })
            },
        )
    }

    /// Get all card footprints when each card view has a measured output.
    #[cfg(feature = "card_view")]
    pub(in crate::rendering) fn card_footprints(&self) -> Option<Vec<OutputFootprint>> {
        let settings = self.cards.as_deref()?;
        let views = self.views.iter().filter(|(_, id)| {
            settings.mode != CardViewMode::Inset || **id == LocalViewId::FIRST
        });
        let mut coverage = self.coverage().filter_map(|output| {
            Some((output.observer, output.cards?))
        }).collect::<Vec<_>>();
        if coverage.is_empty() || views.into_iter().any(|(view, _)| {
            !coverage.iter().any(|(observer, _)| *observer == view)
        }) {
            return None;
        }
        #[cfg(feature = "portal_render")]
        let captures = self.spatial_portals.as_deref().into_iter().flat_map(|captures| captures.footprints());
        #[cfg(not(feature = "portal_render"))]
        let captures = std::iter::empty();
        Some(coverage.drain(..).map(|(_, footprint)| footprint).chain(captures).collect())
    }

    /// The world rectangle covered by all outputs of each observer.
    pub(in crate::rendering) fn view_bounds(&self) -> std::collections::BTreeMap<Entity, (&PresentedViewFrame, Rect)> {
        let mut views = std::collections::BTreeMap::<Entity, (&PresentedViewFrame, Rect)>::new();
        for output in self.coverage() {
            for footprint in output.plane.iter().chain(output.cards.iter()) {
                let bounds = footprint.bounds(Vec2::X);
                views.entry(output.observer)
                    .and_modify(|(_, old)| *old = old.union(bounds))
                    .or_insert((output.frame, bounds));
            }
        }
        views
    }
}

pub(in crate::rendering) fn footprint(
    projection: OrthographicProjection,
    pixels: UVec2,
    scale_factor: f32,
    place: Transform,
) -> Option<OutputFootprint> {
    footprint_in_chart(projection, pixels, scale_factor, place, Affine3A::IDENTITY)
}

pub(in crate::rendering) fn footprint_in_chart(
    mut projection: OrthographicProjection,
    pixels: UVec2,
    scale_factor: f32,
    place: Transform,
    chart_from_view: Affine3A,
) -> Option<OutputFootprint> {
    if pixels.min_element() == 0 || !scale_factor.is_finite() || scale_factor <= 0.0 {
        return None;
    }
    let viewport = pixels.as_vec2() / scale_factor;
    projection.update(viewport.x, viewport.y);
    let view_from_world = Affine3A::from_scale_rotation_translation(
        place.scale, place.rotation, place.translation,
    ).inverse();
    let chart_from_world = chart_from_view * view_from_world;
    let plane = PlayPlane::intersect(chart_from_world.inverse(), projection.area)?;
    Some(OutputFootprint {
        plane,
        logical_size: viewport,
        #[cfg(feature = "card_view")]
        clip_from_world: projection.get_clip_from_view() * Mat4::from(chart_from_world),
        #[cfg(feature = "card_view")]
        far_clip_z: 0.0,
        #[cfg(feature = "portal_render")]
        pixels,
    })
}

#[cfg(feature = "card_view")]
fn rectangle_corners(area: Rect) -> [Vec2; 4] {
    [area.min, area.max, Vec2::new(area.min.x, area.max.y), Vec2::new(area.max.x, area.min.y)]
}

#[cfg(feature = "card_view")]
fn plane_in_frustum(clip_from_world: Mat4, far_clip_z: f32, depth: f32) -> Option<PlayPlane> {
    let world_from_clip = clip_from_world.inverse();
    let mut points = [Vec2::ZERO; 4];
    let screen = Rect::from_corners(-Vec2::ONE, Vec2::ONE);
    for (point, corner) in points.iter_mut().zip(rectangle_corners(screen)) {
        let near = world_from_clip * corner.extend(1.0).extend(1.0);
        let far = world_from_clip * corner.extend(far_clip_z).extend(1.0);
        let hit = near * (far.z - depth * far.w) - far * (near.z - depth * near.w);
        let world = hit.truncate() / hit.w;
        let z = clip_from_world.project_point3(world).z;
        if !world.is_finite() || !(far_clip_z..=1.0).contains(&z) {
            return clipped_plane(world_from_clip, far_clip_z, depth, screen);
        }
        *point = world.truncate();
    }
    Some(PlayPlane(points))
}

/// Get bounds when the plane cuts a side of the frustum near the horizon.
#[cfg(feature = "card_view")]
fn clipped_plane(world_from_clip: Mat4, far_clip_z: f32, depth: f32, screen: Rect) -> Option<PlayPlane> {
    let corners = rectangle_corners(screen);
    let near = corners.map(|corner| world_from_clip.project_point3(corner.extend(1.0)));
    let far = corners.map(|corner| world_from_clip.project_point3(corner.extend(far_clip_z)));
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    let mut include = |a: Vec3, b: Vec3| {
        if depth >= a.z.min(b.z) && depth <= a.z.max(b.z) {
            let (a, b) = if a.z == b.z {
                (a.truncate(), b.truncate())
            } else {
                let at = a.lerp(b, (depth - a.z) / (b.z - a.z)).truncate();
                (at, at)
            };
            min = min.min(a).min(b);
            max = max.max(a).max(b);
        }
    };
    for i in 0..4 {
        include(near[i], far[i]);
    }
    for (a, b) in [(0, 2), (0, 3), (1, 2), (1, 3)] {
        include(near[a], near[b]);
        include(far[a], far[b]);
    }
    min.is_finite().then(|| PlayPlane(rectangle_corners(Rect::from_corners(min, max))))
}

#[cfg(feature = "card_view")]
pub(in crate::rendering) fn projected_footprint(
    projection: &mut dyn CameraProjection,
    pixels: UVec2,
    scale_factor: f32,
    place: Transform,
) -> Option<OutputFootprint> {
    if pixels.min_element() == 0 || !scale_factor.is_finite() || scale_factor <= 0.0 {
        return None;
    }
    let logical_size = pixels.as_vec2() / scale_factor;
    projection.update(logical_size.x, logical_size.y);
    let clip_from_view = projection.get_clip_from_view();
    let far_clip_z = clip_from_view.project_point3(Vec3::NEG_Z * projection.far()).z;
    let clip_from_world = clip_from_view * place.to_matrix().inverse();
    Some(OutputFootprint {
        plane: plane_in_frustum(clip_from_world, far_clip_z, 0.0)?,
        logical_size,
        clip_from_world,
        far_clip_z,
        #[cfg(feature = "portal_render")]
        pixels,
    })
}

#[cfg(feature = "card_view")]
fn card_footprint(
    settings: &CardViewSettings,
    frame: &PresentedViewFrame,
    orbit: crate::rendering::card_view::orbit::CardViewOrbit,
    pixels: UVec2,
    scale_factor: f32,
) -> Option<OutputFootprint> {
    let mut projection = settings.lens(orbit.plane_scale(frame.orthographic_scale));
    projected_footprint(
        &mut *projection,
        pixels,
        scale_factor,
        card_camera_transform(frame, settings, orbit, pixels.y as f32 / scale_factor),
    )
}

#[cfg(all(test, feature = "card_view", feature = "portal_render"))]
mod tests {
    use super::{card_footprint, footprint, projected_footprint, CardViewMode, CardViewSettings, PresentedViewFrame};
    use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
    use bevy::prelude::{OrthographicProjection, Quat, Rect, Transform, UVec2, Vec2, Vec3};

    #[test]
    fn a_body_can_miss_the_corner_of_a_rolled_view() {
        let view = footprint(
            OrthographicProjection::default_2d(),
            UVec2::splat(100),
            1.0,
            Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ).unwrap();
        let body = |x| Rect::from_center_size(Vec2::X * x, Vec2::splat(10.0));
        assert!(view.offscreen_center(body(76.0)).is_some());
        assert!(view.offscreen_center(body(75.0)).is_none());
    }

    #[test]
    fn an_oblique_output_sees_a_quad_at_its_own_depth() {
        let view = footprint(
            OrthographicProjection::default_3d(),
            UVec2::splat(100),
            1.0,
            Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)),
        ).unwrap();
        let bounds = Rect::from_corners(Vec2::ZERO, Vec2::new(20.0, 10.0));
        let outside = Transform::from_xyz(110.0, 0.0, 0.0);
        assert!(!view.sees_quad(&outside, bounds));
        assert!(view.sees_quad(&outside.with_translation(Vec3::new(110.0, 0.0, 100.0)), bounds));
        let reflected = Transform::from_xyz(85.0, 0.0, 0.0)
            .with_scale(Vec3::new(-1.0, 1.0, 1.0));
        assert!(view.sees_quad(&reflected, bounds));
    }

    #[test]
    fn a_wide_orbit_keeps_the_visible_part_of_the_room() {
        let mut lens = bevy::prelude::PerspectiveProjection {
            fov: 45_f32.to_radians(),
            far: 3000.0,
            ..Default::default()
        };
        let rotation = Quat::from_rotation_y(68_f32.to_radians());
        let eye = Transform::from_translation(rotation * Vec3::Z * 1000.0).with_rotation(rotation);
        let view = projected_footprint(&mut lens, UVec2::new(1920, 1080), 1.0, eye).unwrap();
        assert!(view.bounds(Vec2::X).contains(Vec2::ZERO));
        let backdrop = view.bounds_at_depth(-400.0).unwrap();
        assert!(backdrop.contains(Vec2::new(-990.0, 0.0)));
        assert!(backdrop.width() < 6000.0);
    }

    #[test]
    fn zoom_and_tilt_change_the_inset_pixel_density_independently_of_its_bounds() {
        let frame = PresentedViewFrame {
            room: LiveRoomInstance::ACTIVATION,
            plane_center: Vec2::ZERO,
            roll_radians: 0.0,
            orthographic_scale: 1.0,
        };
        let settings = CardViewSettings {
            viewport_fraction: 0.5,
            zoom: 6.0,
            yaw_radians: 60_f32.to_radians(),
            pitch_radians: 0.0,
            ..CardViewSettings::for_game(CardViewMode::Inset)
        };
        let pixels = UVec2::new(1280, 800);
        let plane = footprint(
            OrthographicProjection::default_2d(),
            pixels,
            2.0,
            Transform::IDENTITY,
        )
        .unwrap();
        let inset = card_footprint(&settings, &frame, Default::default(), settings.inset_size(pixels).unwrap(), 2.0)
            .unwrap();

        assert!(plane.bounds(Vec2::X).contains(inset.bounds(Vec2::X).max));
        assert_eq!(plane.texels_per_world(Vec2::X), Some(Vec2::splat(2.0)));
        let inset_density = inset.texels_per_world(Vec2::X).unwrap();
        assert!(inset_density.abs_diff_eq(Vec2::new(3.0, 6.0), 1e-4), "{inset_density:?}");
    }

    #[test]
    fn perspective_zoom_moves_the_eye_by_the_aperture_scale() {
        use crate::rendering::card_view::{card_camera_transform, CardProjection};
        let mut frame = PresentedViewFrame {
            room: LiveRoomInstance::ACTIVATION,
            plane_center: Vec2::new(130.0, -40.0),
            roll_radians: 0.0,
            orthographic_scale: 0.45,
        };
        let settings = CardViewSettings {
            projection: CardProjection::Perspective,
            ..CardViewSettings::for_game(CardViewMode::SideOn)
        };
        let entry = card_camera_transform(&frame, &settings, Default::default(), 720.0);
        frame.orthographic_scale *= 0.5;
        let exit = card_camera_transform(&frame, &settings, Default::default(), 720.0);
        assert!(exit.translation.abs_diff_eq(
            entry.translation.truncate().extend(entry.translation.z * 0.5), 1e-4,
        ));
    }
}
