//! Place backdrop art in the room's centered render coordinates.

use bevy::prelude::*;

use super::{FOREGROUND_PARALLAX_Z, ParallaxLayerVisual, ParallaxWrap, wrapped_scroll_x};
use crate::rendering::camera::{perspective_eye_distance, PERSPECTIVE_NEAR, REFERENCE_FOV_DEGREES};

/// The depth of a backdrop layer at infinity (no parallax): behind the deepest
/// card any room places, and inside the card camera's far plane.
pub(in crate::rendering) const AT_INFINITY_DEPTH: f32 = 16000.0;

const DESIGN_VIEW: Vec2 = Vec2::new(568.0, 320.0);

#[derive(Clone, Copy, Debug)]
pub(in crate::rendering) struct HeadOnEye {
    pub center: Vec2,
    pub distance: f32,
}

impl HeadOnEye {
    pub fn new(center: Vec2, view_height: f32) -> Self {
        Self { center, distance: perspective_eye_distance(view_height, REFERENCE_FOV_DEGREES) }
    }

    pub fn scale(self, depth: f32) -> Option<f32> {
        let from_eye = self.distance + depth;
        (from_eye > PERSPECTIVE_NEAR).then(|| self.distance / from_eye)
    }

    pub fn place(self, room: Rect, depth: f32) -> Option<Rect> {
        let scale = self.scale(depth)?;
        Some(Rect::from_center_size(self.center + (room.center() - self.center) * scale, room.size() * scale))
    }

    fn room_bounds(self, section: Rect, depth: f32) -> Option<Rect> {
        let scale = self.scale(depth)?;
        Some(Rect::from_center_size(self.center + (section.center() - self.center) / scale, section.size() / scale))
    }
}

/// A panel's room-space placement. Positive depth is behind the play plane.
#[derive(Component, Clone, Copy, Debug)]
pub enum SceneryLayout {
    Finite { room: Rect, depth: f32 },
    Repeat { units_per_texel: f32, depth: f32 },
}

impl SceneryLayout {
    pub fn migrate(layer: &ParallaxLayerVisual) -> Self {
        let depth = Self::depth_from(layer.factor.x, layer.z);
        let magnification = 1.0 + depth / perspective_eye_distance(DESIGN_VIEW.y, REFERENCE_FOV_DEGREES);
        let reference = layer.panel_size(DESIGN_VIEW) * magnification;
        let travel = layer.world_size + DESIGN_VIEW * (magnification - 1.0).max(0.0);
        let size = reference.max(Vec2::splat(travel.max_element()));
        Self::Finite { room: Rect::from_center_size(Vec2::ZERO, size), depth }
    }

    pub fn tiled(units_per_texel: f32, factor: f32, order: f32) -> Self {
        Self::Repeat { units_per_texel, depth: Self::depth_from(factor, order) }
    }

    pub(in crate::rendering) fn depth_from(factor: f32, order: f32) -> f32 {
        if factor <= 0.0 && order < FOREGROUND_PARALLAX_Z {
            // A layer at infinity (no parallax) stands behind every card a
            // room places, and within the card camera's far plane.
            return AT_INFINITY_DEPTH;
        }
        if order >= FOREGROUND_PARALLAX_Z {
            -140.0
        } else {
            150.0 * (factor.clamp(0.1, 1.0).recip() - 1.0)
        }
    }

    pub fn depth(self) -> f32 {
        match self {
            Self::Finite { depth, .. } | Self::Repeat { depth, .. } => depth,
        }
    }

    pub(in crate::rendering) fn sample(self, seen_at_depth: Option<Rect>, wrap: Option<&ParallaxWrap>, time: f32) -> Option<ScenerySample> {
        match self {
            Self::Finite { room, .. } => {
                let offset = wrap.map_or(0.0, |wrap| wrapped_scroll_x(wrap.slot, wrap.speed_px_s, time, room.width()));
                let rect = Rect::from_center_size(room.center() + Vec2::X * offset, room.size());
                Some(ScenerySample { rect, texels: None })
            }
            Self::Repeat { units_per_texel, .. } => {
                let rect = seen_at_depth?;
                let start = Vec2::new(rect.min.x, -rect.max.y) / units_per_texel;
                let texels = Rect::from_corners(start, start + rect.size() / units_per_texel);
                Some(ScenerySample { rect, texels: Some(texels) })
            }
        }
    }

    pub(in crate::rendering) fn project(
        self, eye: HeadOnEye, visible: Rect, depth: f32, wrap: Option<&ParallaxWrap>, time: f32,
    ) -> Option<ScenerySample> {
        let seen = eye.room_bounds(visible, depth);
        let sample = self.sample(seen, wrap, time)?;
        let rect = eye.place(sample.rect, depth)?;
        Some(ScenerySample { rect, ..sample })
    }
}

pub(in crate::rendering) struct ScenerySample {
    pub rect: Rect,
    pub texels: Option<Rect>,
}

#[cfg(test)]
mod tests {
    use bevy::camera::{CameraProjection, PerspectiveProjection};

    use super::*;

    #[test]
    fn legacy_factors_set_room_depth() {
        let depths = [0.0, 0.10, 0.20, 0.42, 0.60]
            .map(|factor| SceneryLayout::depth_from(factor, -18.0));
        // No parallax is a layer at infinity: behind every other layer.
        assert_eq!(depths[0], AT_INFINITY_DEPTH);
        assert!(depths.windows(2).all(|pair| pair[0] > pair[1]));
        assert!(depths[4] > 0.0);
        assert!(SceneryLayout::depth_from(1.0, FOREGROUND_PARALLAX_Z) < 0.0);
    }

    #[test]
    fn the_head_on_projection_agrees_with_the_perspective_camera() {
        let room = Rect::from_center_size(Vec2::new(55., 70.), Vec2::new(108., 63.));
        for (center, height, aspect, roll) in [
            (Vec2::ZERO, 320.0, 16. / 9., 0.),
            (Vec2::new(114., -30.), 600.0, 9. / 16., 0.7),
            (Vec2::new(-50., 80.), 160.0, 2.0, -0.4),
        ] {
            let eye = HeadOnEye::new(center, height);
            let width = aspect * height;
            let lens = PerspectiveProjection {
                fov: REFERENCE_FOV_DEGREES.to_radians(), aspect_ratio: aspect,
                ..default()
            };
            let camera = Transform::from_translation(center.extend(eye.distance))
                .with_rotation(Quat::from_rotation_z(roll));
            let clip = lens.get_clip_from_view() * camera.to_matrix().inverse();
            for depth in [-140., 0., 200., 1200.] {
                let placed = eye.place(room, depth).unwrap();
                for (world, projected) in [(room.min, placed.min), (room.max, placed.max)] {
                    let ndc = clip.project_point3(world.extend(-depth)).truncate();
                    let plane = (Quat::from_rotation_z(-roll) * (projected - center).extend(0.0)).truncate();
                    assert!(ndc.abs_diff_eq(plane * 2.0 / Vec2::new(width, height), 1e-5));
                }
            }
        }
    }

    #[test]
    fn views_that_crop_a_repeat_keep_the_texels_at_the_same_world_point() {
        let layout = SceneryLayout::Repeat { units_per_texel: 2., depth: 80. };
        let small = Rect::from_corners(Vec2::new(-12., -20.), Vec2::new(40., 118.));
        let large = Rect::from_corners(Vec2::new(-55., -42.), Vec2::new(120., 220.));
        let shared = Vec2::new(20., 50.);
        let at = |view| {
            let sample = layout.sample(Some(view), None, 0.).unwrap();
            let texels = sample.texels.unwrap();
            let offset = Vec2::new(shared.x - view.min.x, view.max.y - shared.y);
            texels.min + offset / view.size() * texels.size()
        };
        assert!(at(small).abs_diff_eq(at(large), 1e-5));
    }
}
