use bevy::camera::{CameraProjection, SubCameraView};
use bevy::math::{Affine3A, Vec3A};
use bevy::prelude::*;

use super::super::CAMERA_DISTANCE;

/// Draw along the mapped ray in the same image chart as the window mesh.
#[derive(Clone, Debug)]
pub(super) struct PortalProjection {
    pub(super) chart: OrthographicProjection,
    chart_from_view: Mat2,
}

impl PortalProjection {
    pub(super) fn along(
        chart: OrthographicProjection,
        place: &Transform,
        back: Vec3,
    ) -> (Self, Transform) {
        if back == Vec3::Z {
            let camera = place.with_translation(place.translation + back * CAMERA_DISTANCE);
            return (
                Self {
                    chart,
                    chart_from_view: Mat2::IDENTITY,
                },
                camera,
            );
        }

        let rotation = Quat::from_rotation_arc(Vec3::Z, back) * place.rotation;
        let camera = Transform::from_translation(place.translation + back * CAMERA_DISTANCE)
            .with_rotation(rotation);
        let slope = back.truncate() / back.z;
        let world_to_chart = place.rotation.inverse();
        let project_axis = |axis| {
            let world: Vec3 = rotation * axis;
            let on_plane = world.truncate() - slope * world.z;
            (world_to_chart * on_plane.extend(0.0)).truncate()
        };
        // The mesh samples this chart on the play plane. Each ray through
        // that plane must reach the same texel at every depth.
        let chart_from_view = Mat2::from_cols(project_axis(Vec3::X), project_axis(Vec3::Y));
        (
            Self {
                chart,
                chart_from_view,
            },
            camera,
        )
    }

    pub(super) fn chart_from_view(&self) -> Affine3A {
        Affine3A::from_mat3(Mat3::from_cols(
            self.chart_from_view.x_axis.extend(0.0),
            self.chart_from_view.y_axis.extend(0.0),
            Vec3::Z,
        ))
    }

    pub(super) fn into_camera(self) -> Projection {
        if self.chart_from_view == Mat2::IDENTITY {
            Projection::Orthographic(self.chart)
        } else {
            Projection::custom(self)
        }
    }
}

impl CameraProjection for PortalProjection {
    fn get_clip_from_view(&self) -> Mat4 {
        self.chart.get_clip_from_view() * self.chart_from_view()
    }

    fn get_clip_from_view_for_sub(&self, sub_view: &SubCameraView) -> Mat4 {
        self.chart.get_clip_from_view_for_sub(sub_view) * self.chart_from_view()
    }

    fn update(&mut self, width: f32, height: f32) {
        self.chart.update(width, height);
    }

    fn far(&self) -> f32 {
        self.chart.far()
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let view_from_chart = self.chart_from_view().inverse();
        self.chart
            .get_frustum_corners(z_near, z_far)
            .map(|corner| view_from_chart.transform_point3a(corner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mapped_view_keeps_window_texels_on_the_play_plane() {
        let mut chart = OrthographicProjection {
            scaling_mode: bevy::camera::ScalingMode::Fixed {
                width: 240.0,
                height: 90.0,
            },
            ..OrthographicProjection::default_3d()
        };
        chart.update(512.0, 256.0);
        let place =
            Transform::from_xyz(83.0, -110.0, 0.0).with_rotation(Quat::from_rotation_z(0.7));
        let back = Vec3::new(-0.4, 0.3, 1.0).normalize();
        let (lens, camera) = PortalProjection::along(chart.clone(), &place, back);
        let plane_clip = chart.get_clip_from_view() * place.to_matrix().inverse();
        let spatial_clip = lens.get_clip_from_view() * camera.to_matrix().inverse();
        for point in [
            place.translation,
            Vec3::new(124.0, -87.0, 0.0),
            Vec3::new(35.0, -62.0, 0.0),
        ] {
            let plane_texel = plane_clip.transform_point3(point).truncate();
            let same_ray = point + back * 47.0;
            let raised = point + Vec3::Z * 47.0;
            assert!(
                spatial_clip
                    .transform_point3(point)
                    .truncate()
                    .abs_diff_eq(plane_texel, 1e-5)
            );
            assert!(
                spatial_clip
                    .transform_point3(same_ray)
                    .truncate()
                    .abs_diff_eq(plane_texel, 1e-5)
            );
            assert!(
                !spatial_clip
                    .transform_point3(raised)
                    .truncate()
                    .abs_diff_eq(plane_texel, 1e-2)
            );
        }
    }
}
