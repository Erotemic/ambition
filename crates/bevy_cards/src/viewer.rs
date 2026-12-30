//! Viewers: the presentations of one table.
//!
//! A table can be shown to several people at once: two players at one
//! screen, each in a part of it, or a player and a spectator. Each viewer is
//! an entity ([`TableViewer`]) with its own view of the table (what its seat
//! may see), its own layout (its seat at the near corner), its own render
//! layer and cameras, its own area of the window, and its own controls and
//! devices. Everything drawn for a viewer carries [`InView`].
//!
//! The table itself is one: one session, one director, one presentation
//! clock. Each beat is presented once, and each viewer applies it as its
//! seat may see it. The first viewer is the table's voice: its drawing plays
//! the sounds and starts the characters' reactions, so that two views of one
//! table do not sound twice, and every view's characters react.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::Viewport;
use bevy::prelude::*;
use bevy_poker_core::Seat;

use crate::layout::{HeroCorner, TableLayout};
use crate::scene::TableCamera;

/// One presentation of the table. Its entity also holds its
/// [`crate::TableView`], [`crate::TableLayout`], [`crate::ui::BetSize`],
/// [`crate::SeatHands`], [`crate::TableInputSource`],
/// [`crate::TableCameraOrder`], [`ViewArea`] and, from a host that names
/// the controls, [`crate::ControlPrompts`].
#[derive(Component, Clone, Debug)]
#[require(crate::ui::LeaveAsked)]
pub struct TableViewer {
    /// The seat the table is drawn from; `None`: a spectator.
    pub seat: Option<Seat>,
    pub layer: RenderLayers,
    /// The viewer's 2D camera (in depth, the overlay over its 3D camera):
    /// its controls draw there.
    pub camera: Entity,
    /// The table's voice: the first viewer.
    pub voice: bool,
}

/// The viewer an entity is drawn for.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InView(pub Entity);

/// The part of the window a viewer draws in, as fractions of the window's
/// size, y down. A host moves it as its screen splits.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ViewArea(pub Rect);

impl Default for ViewArea {
    fn default() -> Self {
        Self(Rect::new(0.0, 0.0, 1.0, 1.0))
    }
}

/// The part of each edge of the window that the system covers, in physical pixels.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TableDisplayInsets {
    pub top_left: Vec2,
    pub bottom_right: Vec2,
}

impl ViewArea {
    /// Area `index` of `count` side by side: two views share the window as
    /// halves, three or four as quarters.
    pub fn split(index: usize, count: usize) -> Self {
        let (columns, rows) = match count {
            0 | 1 => (1, 1),
            2 => (2, 1),
            n => (2, n.div_ceil(2)),
        };
        let (column, row) = ((index % columns) as f32, (index / columns) as f32);
        let size = Vec2::new(1.0 / columns as f32, 1.0 / rows as f32);
        Self(Rect::from_corners(Vec2::new(column, row) * size, Vec2::new(column + 1.0, row + 1.0) * size))
    }

    /// Fit the split inside the safe part of the render target.
    fn viewport(self, size: UVec2, insets: TableDisplayInsets) -> Option<Viewport> {
        let target = size.as_vec2();
        let safe = Rect::from_corners(Vec2::ZERO, target);
        let min = insets.top_left.max(Vec2::ZERO);
        let max = target - insets.bottom_right.max(Vec2::ZERO);
        let safe = if (max - min).cmpge(Vec2::ONE).all() { Rect { min, max } } else { safe };
        let at = (safe.min + self.0.min * safe.size()).round().as_uvec2();
        let end = (safe.min + self.0.max * safe.size()).round().as_uvec2().min(size);
        if at == UVec2::ZERO && end == size {
            return None;
        }
        Some(Viewport { physical_position: at, physical_size: (end - at).max(UVec2::ONE), ..default() })
    }
}

/// What a viewer's layout is fitted from (on the viewer's entity). A viewer
/// whose host gave it a layout has none: its layout is drawn as given.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct LayoutFit {
    pub seats: usize,
    pub hero: Option<Seat>,
    pub corner: HeroCorner,
    /// The view's size the layout is fitted to, in logical pixels; `None`
    /// until the view's size is known.
    pub view: Option<Vec2>,
}

/// Fit each viewer's layout to its view's size, when the size is known and
/// when it changes: a new split of the window, or a window made larger.
pub(crate) fn fit_layouts(mut viewers: Query<(&TableViewer, &mut LayoutFit, &mut TableLayout)>, cameras: Query<&Camera, With<TableCamera>>) {
    for (viewer, mut fit, mut layout) in &mut viewers {
        let Some(size) = cameras.get(viewer.camera).ok().and_then(Camera::logical_viewport_size) else { continue };
        // Less than a pixel is a rounding of the same split.
        if fit.view.is_some_and(|v| (v - size).abs().max_element() < 1.0) {
            continue;
        }
        fit.view = Some(size);
        let fitted = TableLayout::for_view(fit.seats, fit.hero, fit.corner, size);
        if *layout != fitted {
            *layout = fitted;
        }
    }
}

/// Frame each viewer's 2D camera on its layout's frame. (In depth, the
/// overlay follows the 3D camera while it is orbited:
/// `spatial::overlay_camera`.)
#[allow(clippy::type_complexity)]
pub(crate) fn frame_cameras(
    viewers: Query<(Entity, &TableViewer, &TableLayout), Changed<TableLayout>>,
    mut cameras: Query<&mut Projection, With<TableCamera>>,
    #[cfg(feature = "spatial")] following: Query<&crate::spatial::SpatialView>,
) {
    for (_entity, viewer, layout) in &viewers {
        #[cfg(feature = "spatial")]
        if following.get(_entity).is_ok_and(|s| s.following) {
            continue;
        }
        if let Ok(mut projection) = cameras.get_mut(viewer.camera) {
            *projection = crate::scene::table_projection(layout.frame);
        }
    }
}

/// The order a viewer's cameras draw at now. It starts as its
/// `ViewSpec::camera_order`; a host may move it, for example under its
/// menus while a menu has the player's input and back over its HUD after.
/// In depth the 3D camera takes the order and the overlay the next.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableCameraOrder(pub isize);

/// Draw each viewer's cameras in its area, at its order.
#[allow(clippy::type_complexity)]
pub(crate) fn place_cameras(
    viewers: Query<(&TableViewer, &ViewArea, &TableCameraOrder)>,
    insets: Res<TableDisplayInsets>,
    mut flat: Query<(&mut Camera, &InView), With<TableCamera>>,
    #[cfg(feature = "spatial")] mut deep: Query<(&mut Camera, &InView), (With<crate::spatial::TableCamera3d>, Without<TableCamera>)>,
) {
    let fit = |camera: &mut Camera, area: ViewArea| {
        let Some(size) = camera.physical_target_size() else { return };
        let viewport = area.viewport(size, *insets);
        // `Viewport` has no equality: compare where it is and its size.
        let key = |v: &Option<Viewport>| v.as_ref().map(|v| (v.physical_position, v.physical_size));
        if key(&camera.viewport) != key(&viewport) {
            camera.viewport = viewport;
        }
    };
    #[cfg(feature = "spatial")]
    let mut in_depth = Vec::new();
    #[cfg(feature = "spatial")]
    for (mut camera, in_view) in &mut deep {
        let Ok((_, area, order)) = viewers.get(in_view.0) else { continue };
        fit(&mut camera, *area);
        if camera.order != order.0 {
            camera.order = order.0;
        }
        in_depth.push(in_view.0);
    }
    for (mut camera, in_view) in &mut flat {
        let Ok((_, area, order)) = viewers.get(in_view.0) else { continue };
        fit(&mut camera, *area);
        // Over a 3D camera, the overlay follows it (`spatial::overlay_camera`).
        #[cfg(feature = "spatial")]
        if in_depth.contains(&in_view.0) {
            continue;
        }
        if camera.order != order.0 {
            camera.order = order.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_areas_tile_the_safe_part_of_a_phone_display() {
        let display = UVec2::new(1080, 480);
        let insets = TableDisplayInsets {
            top_left: Vec2::new(48.0, 0.0),
            bottom_right: Vec2::new(0.0, 36.0),
        };
        let full = ViewArea::default().viewport(display, insets).unwrap();
        assert_eq!((full.physical_position, full.physical_size), (UVec2::new(48, 0), UVec2::new(1032, 444)));
        let half = ViewArea::split(1, 2).viewport(display, insets).unwrap();
        assert_eq!((half.physical_position, half.physical_size), (UVec2::new(564, 0), UVec2::new(516, 444)));
    }

    #[test]
    fn split_areas_tile_the_window() {
        assert_eq!(ViewArea::split(0, 1), ViewArea::default());
        assert_eq!(ViewArea::split(1, 2).0, Rect::new(0.5, 0.0, 1.0, 1.0));
        assert_eq!(ViewArea::split(2, 3).0, Rect::new(0.0, 0.5, 0.5, 1.0));
        let viewport = ViewArea::split(1, 2).viewport(UVec2::new(1280, 720), TableDisplayInsets::default()).unwrap();
        assert_eq!((viewport.physical_position, viewport.physical_size), (UVec2::new(640, 0), UVec2::new(640, 720)));
        assert!(ViewArea::default().viewport(UVec2::new(1280, 720), TableDisplayInsets::default()).is_none());
    }
}
