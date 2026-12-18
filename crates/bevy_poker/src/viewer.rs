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

use crate::scene::TableCamera;

/// One presentation of the table. Its entity also holds its
/// [`crate::TableView`], [`crate::TableLayout`], [`crate::ui::BetSize`],
/// [`crate::SeatHands`], [`crate::PokerInputSource`],
/// [`crate::TableCameraOrder`], [`ViewArea`] and, from a host that names
/// the controls, [`crate::ControlPrompts`].
#[derive(Component, Clone, Debug)]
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

    /// The area in a target of `size` physical pixels; `None` for the whole.
    fn viewport(self, size: UVec2) -> Option<Viewport> {
        if self == Self::default() {
            return None;
        }
        let at = (self.0.min * size.as_vec2()).round().as_uvec2();
        let end = (self.0.max * size.as_vec2()).round().as_uvec2().min(size);
        Some(Viewport { physical_position: at, physical_size: (end - at).max(UVec2::ONE), ..default() })
    }
}

/// The order a viewer's cameras draw at now. It starts as its
/// `PokerView::camera_order`; a host may move it, for example under its
/// menus while a menu has the player's input and back over its HUD after.
/// In depth the 3D camera takes the order and the overlay the next.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableCameraOrder(pub isize);

/// Draw each viewer's cameras in its area, at its order.
#[allow(clippy::type_complexity)]
pub(crate) fn place_cameras(
    viewers: Query<(&TableViewer, &ViewArea, &TableCameraOrder)>,
    mut flat: Query<(&mut Camera, &InView), With<TableCamera>>,
    #[cfg(feature = "spatial")] mut deep: Query<(&mut Camera, &InView), (With<crate::spatial::TableCamera3d>, Without<TableCamera>)>,
) {
    let fit = |camera: &mut Camera, area: ViewArea| {
        let Some(size) = camera.physical_target_size() else { return };
        let viewport = area.viewport(size);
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
    fn split_areas_tile_the_window() {
        assert_eq!(ViewArea::split(0, 1), ViewArea::default());
        assert_eq!(ViewArea::split(1, 2).0, Rect::new(0.5, 0.0, 1.0, 1.0));
        assert_eq!(ViewArea::split(2, 3).0, Rect::new(0.0, 0.5, 0.5, 1.0));
        let viewport = ViewArea::split(1, 2).viewport(UVec2::new(1280, 720)).unwrap();
        assert_eq!((viewport.physical_position, viewport.physical_size), (UVec2::new(640, 0), UVec2::new(640, 720)));
        assert!(ViewArea::default().viewport(UVec2::new(1280, 720)).is_none());
    }
}
