//! Place backdrop art in the room's centered render coordinates.

use bevy::prelude::*;

use super::{FOREGROUND_PARALLAX_Z, ParallaxLayerVisual, ParallaxWrap, wrapped_scroll_x};
use crate::rendering::camera::{perspective_eye_distance, PERSPECTIVE_NEAR, REFERENCE_FOV_DEGREES};

/// The depth of a backdrop layer at infinity (no parallax): behind the deepest
/// card any room places, and inside the card camera's far plane.
pub(in crate::rendering) const AT_INFINITY_DEPTH: f32 = 16000.0;

/// The longest room that a layer at infinity moves across in full. In a longer
/// one the layer goes with the camera, so that from one end to the other its
/// picture moves as in a room of this length. Without that, the picture grew
/// with the room to cover all of its views, and a view of a long room showed
/// a small piece of it: a sky with no planet.
const INFINITY_REACH: f32 = 4096.0;

const DESIGN_VIEW: Vec2 = Vec2::new(568.0, 320.0);

/// The largest view that a picture must cover: as high as `COVER_VIEW` of the
/// scenery tool, and of the shape of the design view.
const LARGEST_VIEW: Vec2 = Vec2::new(1775.0, 1000.0);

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

/// The size of the box, about the middle of the room, that a camera of the
/// room stays in.
///
/// It is the room, for a room that a camera is clamped to. A room that states
/// how far past its sides AND its top a body goes is an arena, and the camera
/// of a match there follows the bodies out (`CastCameraBounds`): it is the
/// room and those margins. A match may stop its camera nearer, not farther.
pub(super) fn camera_reach(world: &ambition_platformer2d_core::World) -> Vec2 {
    let size = Vec2::new(world.size.x.max(1.0), world.size.y.max(1.0));
    let (Some(side), Some(rise)) = (world.edges.side, world.edges.rise) else {
        return size;
    };
    size + 2.0 * Vec2::new(side, rise.max(world.edges.fall)).max(Vec2::ZERO)
}

/// The largest growth that keeps a turned view covered. Near the horizon the
/// footprint of a plane has no useful bound.
pub(in crate::rendering) const MAX_COVER: f32 = 4.0;

/// The card that covers `seen` with the least change to `panel`.
///
/// The card slides the least distance that covers `seen`. It grows about
/// `about` only when `seen` is larger than the card, and it grows at most
/// [`MAX_COVER`] times. A wrapping row changes only its height: its panels
/// cover the width together. Thus a slightly turned view sees the card at its
/// 2D scale, and a card that has to slide follows the camera as very distant
/// scenery does.
pub(in crate::rendering) fn cover(panel: Rect, seen: Rect, about: Vec2, height_only: bool) -> Rect {
    let axes = if height_only { Vec2::Y } else { Vec2::ONE };
    let growth = (seen.size() / panel.size() * axes).max_element().clamp(1.0, MAX_COVER);
    let grown = Rect::from_corners(about + (panel.min - about) * growth, about + (panel.max - about) * growth);
    let shift = Vec2::select(seen.min.cmplt(grown.min), seen.min - grown.min, Vec2::ZERO)
        + Vec2::select(seen.max.cmpgt(grown.max), seen.max - grown.max, Vec2::ZERO);
    // A card larger than `seen` needs at most one of the two shifts on each
    // axis. A card at its largest growth is centred on what it can not cover.
    let shift = Vec2::select(grown.size().cmpge(seen.size()), shift, seen.center() - grown.center()) * axes;
    Rect::from_corners(grown.min + shift, grown.max + shift)
}

/// A panel's room-space placement. Positive depth is behind the play plane.
#[derive(Component, Clone, Copy, Debug)]
pub enum SceneryLayout {
    /// `with_camera` is the part of the camera's way from the middle of the
    /// room that the picture goes with it: 0 stands in the room. One that
    /// `covers` is a backdrop, and no view sees past its edge: a view wider
    /// than it was sized for (a phone, a wide monitor) slides it or makes it
    /// larger. One that does not is a thing with sides.
    Finite { room: Rect, depth: f32, with_camera: Vec2, covers: bool },
    Repeat { units_per_texel: f32, depth: f32 },
}

impl SceneryLayout {
    /// A finite picture that covers each view of a camera that stays in a box
    /// of `reach` about the room's middle ([`camera_reach`]).
    pub fn migrate(layer: &ParallaxLayerVisual, reach: Vec2) -> Self {
        let depth = Self::depth_from(layer.factor.x, layer.z);
        let magnification = 1.0 + depth / perspective_eye_distance(DESIGN_VIEW.y, REFERENCE_FOV_DEGREES);
        let reference = layer.panel_size(DESIGN_VIEW) * magnification;
        // A camera's middle stays half a view inside the reach. The part of the
        // way that the picture goes with it leaves that much of the largest
        // view to cover, and the share is what gives a long reach the same
        // picture as `INFINITY_REACH`.
        let share = if depth == AT_INFINITY_DEPTH {
            let of = |reach: f32, view: f32| if reach > INFINITY_REACH { (INFINITY_REACH - view) / (reach - view) } else { 1.0 };
            Vec2::new(of(reach.x, LARGEST_VIEW.x), of(reach.y, LARGEST_VIEW.y))
        } else {
            Vec2::ONE
        };
        let travel = reach * share + LARGEST_VIEW * (Vec2::ONE - share) + DESIGN_VIEW * (magnification - 1.0).max(0.0);
        let size = reference.max(Vec2::splat(travel.max_element()));
        Self::Finite { room: Rect::from_center_size(Vec2::ZERO, size), depth, with_camera: Vec2::ONE - share, covers: depth > 0.0 }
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

    /// The layout moved by `offset` in the room. A foreground that a portal
    /// carried is drawn so until it has followed the camera
    /// (`PortalParallaxCarry`). A repeated texture has no place to move.
    pub(in crate::rendering) fn moved(self, offset: Vec2) -> Self {
        match self {
            Self::Finite { room, depth, with_camera, covers } => Self::Finite {
                room: Rect::from_center_size(room.center() + offset, room.size()), depth, with_camera, covers,
            },
            repeat => repeat,
        }
    }

    pub fn depth(self) -> f32 {
        match self {
            Self::Finite { depth, .. } | Self::Repeat { depth, .. } => depth,
        }
    }

    pub(in crate::rendering) fn sample(self, seen_at_depth: Option<Rect>, wrap: Option<&ParallaxWrap>, time: f32) -> Option<ScenerySample> {
        match self {
            Self::Finite { room, with_camera, .. } => {
                let offset = wrap.map_or(0.0, |wrap| wrapped_scroll_x(wrap.slot, wrap.speed_px_s, time, room.width()));
                let carried = seen_at_depth.map_or(Vec2::ZERO, |seen| seen.center() * with_camera);
                let rect = Rect::from_center_size(room.center() + carried + Vec2::X * offset, room.size());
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
        Some(self.covering(ScenerySample { rect, ..sample }, Some(visible), wrap))
    }

    /// `sample`, where a view that sees `seen` of its plane draws it.
    pub(in crate::rendering) fn covering(self, sample: ScenerySample, seen: Option<Rect>, wrap: Option<&ParallaxWrap>) -> ScenerySample {
        match (self, seen) {
            (Self::Finite { covers: true, .. }, Some(seen)) => {
                ScenerySample { rect: cover(sample.rect, seen, seen.center(), wrap.is_some()), ..sample }
            }
            _ => sample,
        }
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

    /// A Smash camera goes past the sides of its room, and its views were wider
    /// than the backdrop: a black bar was at the edge of the screen.
    #[test]
    fn a_backdrop_covers_each_view_of_an_arena_past_the_sides_of_its_room() {
        let mut world = ambition_platformer2d_core::World::new("arena", Vec2::new(640.0, 480.0), Vec2::ZERO, Vec::new());
        assert_eq!(camera_reach(&world), world.size, "a camera stays in a room with no open sides");
        (world.edges.side, world.edges.rise, world.edges.fall) = (Some(400.0), Some(240.0), 240.0);
        let reach = Rect::from_center_size(Vec2::ZERO, camera_reach(&world));
        for spec in super::super::RUNTIME_PARALLAX_LAYERS.iter().filter(|spec| spec.z < FOREGROUND_PARALLAX_Z) {
            let layer = ParallaxLayerVisual {
                factor: Vec2::splat(spec.factor), z: spec.z, panel_scale: spec.panel_scale,
                travel: Vec2::ZERO, world_size: world.size,
            };
            let layout = SceneryLayout::migrate(&layer, camera_reach(&world));
            for height in [150.0, 320.0, 600.0, 800.0] {
                let view = DESIGN_VIEW * height / DESIGN_VIEW.y;
                for corner in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::ZERO] {
                    let center = corner * (reach.size() - view) * 0.5;
                    let seen = Rect::from_center_size(center, view);
                    let drawn = layout.project(HeadOnEye::new(center, height), seen, layout.depth(), None, 0.0).unwrap().rect.inflate(0.1);
                    assert!(
                        drawn.contains(seen.min) && drawn.contains(seen.max),
                        "{:?}: the picture {drawn:?} does not cover the view {seen:?}", spec.asset
                    );
                }
            }
        }
    }

    /// A view wider than 16:9 (a phone, a wide monitor) sees no edge of a
    /// backdrop, and a 16:9 view sees it as it was sized.
    #[test]
    fn a_wide_view_sees_no_edge_of_a_backdrop() {
        let reach = Vec2::new(1600.0, 640.0);
        for spec in super::super::RUNTIME_PARALLAX_LAYERS.iter().filter(|spec| spec.z < FOREGROUND_PARALLAX_Z) {
            for factor in [0.0, spec.factor] {
                let layer = ParallaxLayerVisual {
                    factor: Vec2::splat(factor), z: spec.z, panel_scale: spec.panel_scale, travel: Vec2::ZERO, world_size: reach,
                };
                let layout = SceneryLayout::migrate(&layer, reach);
                for aspect in [DESIGN_VIEW.x / DESIGN_VIEW.y, 20.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
                    let view = Vec2::new(320.0 * aspect, 320.0);
                    for end in [-0.5, 0.0, 0.5] {
                        let center = Vec2::new((reach.x - view.x) * end, 0.0);
                        let (eye, seen) = (HeadOnEye::new(center, view.y), Rect::from_center_size(center, view));
                        let drawn = layout.project(eye, seen, layout.depth(), None, 0.0).unwrap().rect;
                        assert!(drawn.inflate(0.1).contains(seen.min) && drawn.inflate(0.1).contains(seen.max), "{:?} {aspect} {end}: {drawn:?} over {seen:?}", spec.asset);
                        if aspect < 1.8 {
                            let sized = eye.place(layout.sample(eye.room_bounds(seen, layout.depth()), None, 0.0).unwrap().rect, layout.depth()).unwrap();
                            assert!(drawn.min.abs_diff_eq(sized.min, 0.1) && drawn.max.abs_diff_eq(sized.max, 0.1), "{:?} {end}: {drawn:?} was {sized:?}", spec.asset);
                        }
                    }
                }
            }
        }
    }

    /// A sky at infinity keeps its size in a room of any length, and covers
    /// a view of any height at each end.
    #[test]
    fn a_sky_at_infinity_has_one_size_in_a_long_room_and_in_a_short_one() {
        let sky = |width: f32| {
            let reach = Vec2::new(width, 2368.0);
            let layer = ParallaxLayerVisual { factor: Vec2::ZERO, z: -18.0, panel_scale: 1.0, travel: Vec2::ZERO, world_size: reach };
            let layout = SceneryLayout::migrate(&layer, reach);
            [-0.5, 0.5].map(|end| {
                let width_of = |view: Vec2| {
                    let center = Vec2::new((width - view.x) * end, 0.0);
                    let seen = Rect::from_center_size(center, view);
                    let drawn = layout.project(HeadOnEye::new(center, view.y), seen, layout.depth(), None, 0.0).unwrap().rect;
                    assert!(drawn.inflate(0.1).contains(seen.min) && drawn.inflate(0.1).contains(seen.max), "{width}: {drawn:?} over {seen:?}");
                    drawn.width()
                };
                width_of(LARGEST_VIEW);
                width_of(DESIGN_VIEW * 2.0);
                width_of(DESIGN_VIEW)
            })
        };
        let (short, long) = (sky(4096.0), sky(57_344.0));
        assert!((long[0] / short[0] - 1.0).abs() < 0.05 && long[0] == long[1], "{short:?} {long:?}");
    }

    /// A portal moves the camera, and the foreground moved by the same way is at
    /// the same place on the screen.
    #[test]
    fn a_foreground_moved_with_the_camera_stays_on_the_screen() {
        let layout = SceneryLayout::Finite {
            room: Rect::from_center_size(Vec2::new(30.0, 8.0), Vec2::new(900.0, 400.0)), depth: -140.0, with_camera: Vec2::ZERO, covers: false,
        };
        let (before, carried) = (Vec2::new(-120.0, 15.0), Vec2::new(256.0, -40.0));
        let on_screen = |layout: SceneryLayout, camera: Vec2| {
            let seen = Rect::from_center_size(camera, DESIGN_VIEW);
            let rect = layout.project(HeadOnEye::new(camera, DESIGN_VIEW.y), seen, layout.depth(), None, 0.0).unwrap().rect;
            (rect.center() - camera, rect.size())
        };
        let (at, size) = on_screen(layout, before);
        let (then, size_then) = on_screen(layout.moved(carried), before + carried);
        assert!(at.abs_diff_eq(then, 1e-3) && size.abs_diff_eq(size_then, 1e-3), "{at} {then}");
        assert!(!at.abs_diff_eq(on_screen(layout, before + carried).0, 1.0), "the control: one that is not moved jumps");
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
