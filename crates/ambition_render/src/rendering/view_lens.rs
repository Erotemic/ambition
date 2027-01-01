//! Which point of the room a pixel of a view shows, for a tool that points.
//!
//! [`ViewSight`] is square on. The card camera that draws the view can be
//! turned, tilted and zoomed by its orbit, so a pointer must go through that
//! camera: a tool that reads only the sight finds another thing than the one
//! that the author sees.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

#[cfg(feature = "card_view")]
use super::card_view::{CardViewCamera, CardViewSettings};
use super::parallax::scenery::HeadOnEye;
use super::per_view::{ViewSight, ViewSights};

/// The camera of one view, as rays. A point of the screen is a fraction of the
/// view: (0, 0) is its top left and (1, 1) its bottom right.
#[derive(Clone, Copy, Debug)]
pub struct ViewLens {
    eye: Vec3,
    rotation: Quat,
    /// Half of what the view shows: at distance 1 in perspective, else in units.
    half: Vec2,
    perspective: bool,
}

impl ViewLens {
    /// The square-on view that the 2D drawing has.
    pub fn head_on(sight: &ViewSight) -> Self {
        let distance = HeadOnEye::new(sight.center, sight.size.y).distance;
        Self {
            eye: sight.center.extend(distance),
            rotation: Quat::from_rotation_z(sight.roll),
            half: sight.size * 0.5 / distance.max(1e-3),
            perspective: true,
        }
    }

    #[cfg(feature = "card_view")]
    fn of_camera(camera: &Camera, at: &Transform) -> Option<Self> {
        let clip = camera.clip_from_view();
        let scale = Vec2::new(clip.x_axis.x, clip.y_axis.y);
        (scale.x > 0.0 && scale.y > 0.0).then(|| Self {
            eye: at.translation,
            rotation: at.rotation,
            half: scale.recip(),
            perspective: clip.w_axis.w == 0.0,
        })
    }

    /// The point of the plane at `depth` (negative is behind the play plane)
    /// that the view shows at `part`. `None` past the horizon of that plane.
    pub fn point(&self, part: Vec2, depth: f32) -> Option<Vec2> {
        let across = (Vec2::new(part.x, 1.0 - part.y) * 2.0 - 1.0) * self.half;
        let (from, along) = if self.perspective {
            (self.eye, self.rotation * across.extend(-1.0))
        } else {
            (self.eye + self.rotation * across.extend(0.0), self.rotation * Vec3::NEG_Z)
        };
        let t = (depth - from.z) / along.z;
        (t.is_finite() && t > 0.0).then(|| (from + along * t).truncate())
    }

    /// Where the view shows a point of render space. `None` behind the eye.
    pub fn part(&self, point: Vec3) -> Option<Vec2> {
        let seen = self.rotation.inverse() * (point - self.eye);
        let scale = if self.perspective { -seen.z } else { 1.0 };
        if scale <= 1e-3 { return None; }
        let clip = seen.truncate() / scale / self.half;
        Some(Vec2::new(clip.x, -clip.y) * 0.5 + 0.5)
    }

    /// How large the play plane shows a thing at `depth`, and the point that
    /// this scale is about (or the slide, when the rays are parallel).
    fn law(&self, depth: f32) -> Option<(f32, Vec2)> {
        if self.perspective {
            let from_eye = self.eye.z - depth;
            let scale = self.eye.z / from_eye;
            return (from_eye > 1.0 && scale > 0.0).then(|| (scale, self.eye.truncate() * (1.0 - scale)));
        }
        let along = self.rotation * Vec3::NEG_Z;
        (along.z < -1e-3).then(|| (1.0, -along.truncate() * (depth / along.z)))
    }

    /// Where the view shows a rectangle at `depth`, on the play plane, and how
    /// large. It stays a rectangle there, however the camera is turned.
    pub fn on_play_plane(&self, at: Rect, depth: f32) -> Option<(Rect, f32)> {
        let (scale, slide) = self.law(depth)?;
        Some((Rect { min: at.min * scale + slide, max: at.max * scale + slide }, scale))
    }

    /// The point at `depth` that the view shows at `seen` of the play plane.
    pub fn at_depth(&self, seen: Vec2, depth: f32) -> Option<Vec2> {
        let (scale, slide) = self.law(depth)?;
        Some((seen - slide) / scale)
    }
}

/// The lens of the one local view.
#[derive(SystemParam)]
pub struct ViewLenses<'w, 's> {
    sights: Res<'w, ViewSights>,
    #[cfg(not(feature = "card_view"))]
    _views: Query<'w, 's, ()>,
    #[cfg(feature = "card_view")]
    settings: Option<Res<'w, CardViewSettings>>,
    #[cfg(feature = "card_view")]
    cameras: Query<'w, 's, (&'static Camera, &'static Transform, &'static ambition_sim_view::PresentsView), With<CardViewCamera>>,
}

impl ViewLenses<'_, '_> {
    pub fn sight(&self) -> Option<&ViewSight> {
        self.sights.sight_for(None, None)
    }

    /// The card camera where it draws the view, else the 2D view.
    pub fn lens(&self) -> Option<ViewLens> {
        let sight = self.sight()?;
        #[cfg(feature = "card_view")]
        if self.settings.as_ref().is_some_and(|settings| settings.mode.replaces_plane()) {
            let drawn = self.cameras.iter().find(|(camera, _, presents)| camera.is_active && presents.0 == sight.view)
                .and_then(|(camera, at, _)| ViewLens::of_camera(camera, at));
            if drawn.is_some() { return drawn; }
        }
        Some(ViewLens::head_on(sight))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card at a depth is picked where a turned camera shows it.
    #[test]
    fn a_turned_view_finds_a_far_card_at_the_pixel_that_shows_it() {
        for perspective in [true, false] {
            let rotation = Quat::from_euler(EulerRot::YXZ, 0.4, -0.2, 0.0);
            let half = if perspective { Vec2::new(0.6, 0.35) } else { Vec2::new(500.0, 300.0) };
            let eye = Vec3::new(900.0, -200.0, 0.0) + rotation * Vec3::Z * 800.0;
            let lens = ViewLens { eye, rotation, half, perspective };
            let (card, depth) = (Rect::from_center_size(Vec2::new(700.0, -150.0), Vec2::new(80.0, 40.0)), -600.0);
            let (seen, _) = lens.on_play_plane(card, depth).unwrap();
            for (far, near) in [(card.min, seen.min), (card.max, seen.max)] {
                let pixel = lens.part(far.extend(depth)).unwrap();
                assert!(lens.point(pixel, 0.0).unwrap().distance(near) < 0.1);
                assert!(lens.at_depth(near, depth).unwrap().distance(far) < 0.1);
            }
        }
    }
}
