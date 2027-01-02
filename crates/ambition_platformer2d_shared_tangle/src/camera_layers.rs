//! Shared presentation-camera markers and render-layer reservations.

use bevy::prelude::*;
use crate::lifecycle::LiveRoomInstance;

/// Render layer reserved for the front HUD camera; gameplay remains on layer 0.
pub const FRONT_HUD_LAYER: usize = 1;

/// Resting render layer for camera-relative parallax in a single-view session,
/// and for the other camera-relative overlays that a main camera draws and a
/// portal capture does not (the daylight veil).
///
/// Portal captures and multi-view compositions use isolated copies/layers so a
/// camera never draws another view's camera-relative backdrop.
pub const PARALLAX_BACKGROUND_LAYER: usize = 2;

/// Render layer of the through-portal window meshes while one room is live.
/// Each main camera draws it. While two or more rooms are live, a window that
/// is stamped into a live room draws on that room's window layer in its place
/// ([`live_room_window_layer`]).
pub const PORTAL_WINDOW_RENDER_LAYER: usize = 5;

/// Render layer of the private cameras that composite a part-drawn body into
/// its impostor texture (`ambition_render::rendering::actors::rigged`). Only
/// those cameras draw it, so no view sees a body's loose parts; each body's
/// parts stand in a cell of their own far below any world.
pub const RIGGED_IMPOSTOR_LAYER: usize = 6;

/// Render layer of an entity stamped into a room that is no longer live, while
/// two or more rooms are live. No camera draws it. A room that is not live has
/// no view, and the live rooms share one coordinate space, so on the world
/// layer every camera would draw it over its own room (the particles of a
/// replayed room, which outlive the room by their lifetime).
pub const RETIRED_ROOM_RENDER_LAYER: usize = 7;

/// Render layer of the private cameras that draw a two-state room's front one
/// texel a cell (`ambition_content`'s room look, `room_front_field.wgsl`).
/// Only those cameras draw it; the field's quad stands far from any world.
pub const ROOM_FRONT_FIELD_LAYER: usize = 8;

/// The optional 3D card view's own layer (RV2): its camera draws only its
/// cards and cart meshes, and no 2D camera draws them.
pub const CARD_VIEW_LAYER: usize = 9;

/// Render layer of a full-screen activity drawn over the world, such as a
/// card table: its own entities, which only its own cameras draw. An
/// activity shown in several views at once (two players at one table) draws
/// view `i` on `ACTIVITY_RENDER_LAYER + i`, for `i` below [`ACTIVITY_VIEWS`].
pub const ACTIVITY_RENDER_LAYER: usize = 10;

/// The most views of one activity: the layers from [`ACTIVITY_RENDER_LAYER`]
/// up to this many are the activity's.
pub const ACTIVITY_VIEWS: usize = 4;

/// Render layer of the private cameras that film a fighter's note track into
/// the picture on the floor before them (`ambition_riff_track`). Track `i`
/// is on `RIFF_RENDER_LAYER + i`, for `i` below [`RIFF_VIEWS`].
pub const RIFF_RENDER_LAYER: usize = 14;

/// The most note tracks of fighters at once.
pub const RIFF_VIEWS: usize = 4;

/// Camera order of a full-screen activity's cameras (it may also use the
/// next order) while it has the player's input: over the front HUD camera
/// (order 9), so the HUD and the on-screen gamepad do not cover it. View `i`
/// of an activity in several views draws at `ACTIVITY_CAMERA_ORDER + 2 * i`
/// (and the next): two 3D cameras at one order in one window draw only one
/// view.
pub const ACTIVITY_CAMERA_ORDER: isize = 10;

/// Camera order of a full-screen activity's cameras while a menu, a
/// conversation or a cutscene has the player's input: above the gameplay
/// cameras and the card view (order 6), under the front HUD camera, which
/// draws those surfaces.
pub const ACTIVITY_UNDER_HUD_CAMERA_ORDER: isize = 7;

const PRIVATE_CAMERA_LAYER_BASE: usize = 1024;

/// Render layer families for camera-specific products.
#[derive(Clone, Copy)]
pub enum PrivateCameraLayer {
    LocalView,
    MenuScene,
    PortalCarry,
    PortalBackdrop,
    CardOutput,
    /// What portal captures draw of a live room's drawings that are kept to one
    /// view each. See [`captured_projection_layer`].
    CapturedProjection,
}

impl PrivateCameraLayer {
    const STRIDE: usize = Self::CapturedProjection as usize + 1;

    /// Get the layer for an ordinal in this family.
    pub fn at(self, ordinal: usize) -> usize {
        PRIVATE_CAMERA_LAYER_BASE + Self::STRIDE * ordinal + self as usize
    }

    /// Check whether this family owns a layer.
    pub fn contains(self, layer: usize) -> bool {
        layer.checked_sub(PRIVATE_CAMERA_LAYER_BASE)
            .is_some_and(|offset| offset % Self::STRIDE == self as usize)
    }
}

/// The layer on which a portal capture of the room on `room_band` (`None`: the
/// one live room) sees the drawings of that room that each view has its own
/// copy of, one copy of each. A capture is no view, so it is on no view's layer.
pub fn captured_projection_layer(room_band: Option<usize>) -> usize {
    PrivateCameraLayer::CapturedProjection.at(room_band.map_or(0, |band| band + 1 - LIVE_ROOM_RENDER_LAYER_BASE))
}

/// Base of the render-layer band for live rooms. While two or more rooms are
/// live, an entity stamped into a live room draws on its room's layer instead
/// of the world layer, and a camera draws the room its view frames. The band
/// is below the portal window band (512).
pub const LIVE_ROOM_RENDER_LAYER_BASE: usize = 256;

/// The highest live-room render layer. More live rooms than the band holds
/// share its last layer.
pub const LIVE_ROOM_RENDER_LAYER_LAST: usize = 511;

/// Base of the render-layer band for the through-portal windows of live
/// rooms. It is a band of its own, and not the room band: the capture of a
/// window adds the band of its room to see that room's world, so a window on
/// the room band would be in its own capture. The band is above the
/// per-portal window layers (512 + slot, slot below 300) and below the local
/// view band (1024).
pub const LIVE_ROOM_WINDOW_LAYER_BASE: usize = 832;

/// The highest live-room window layer. More live rooms than the band holds
/// share its last layer.
pub const LIVE_ROOM_WINDOW_LAYER_LAST: usize = 1023;

/// Render layer of a through-portal window stamped into a room that is no
/// longer live, while two or more rooms are live. No camera draws it. It is
/// the window layer's [`RETIRED_ROOM_RENDER_LAYER`]: a layer of its own, so
/// that the window returns to the window layer and not to the world layer.
pub const RETIRED_ROOM_WINDOW_LAYER: usize = 831;

/// The window layer of the live room whose room layer is `room_layer` (a
/// result of [`live_room_render_layer`] or [`live_room_band`]). One rule for
/// the pass that puts a window there and for a camera that must draw it.
pub fn live_room_window_layer(room_layer: usize) -> usize {
    (LIVE_ROOM_WINDOW_LAYER_BASE + room_layer.saturating_sub(LIVE_ROOM_RENDER_LAYER_BASE))
        .min(LIVE_ROOM_WINDOW_LAYER_LAST)
}

/// Render layer for a live-room ordinal (the room's place among the live
/// rooms in instance order), not a `LiveRoomInstance`.
pub fn live_room_render_layer(ordinal: usize) -> usize {
    (LIVE_ROOM_RENDER_LAYER_BASE + ordinal).min(LIVE_ROOM_RENDER_LAYER_LAST)
}

/// The render band of live room `room` among the `live` rooms: its ordinal in
/// instance order. `None` while fewer than two rooms are live (nothing is
/// banded) or when `room` is not live. The room-band pass puts a stamped
/// entity's world layer on this band, and a camera that must see that room's
/// world adds it, so both read this one rule.
pub fn live_room_band(
    live: impl IntoIterator<Item = crate::lifecycle::LiveRoomInstance>,
    room: crate::lifecycle::LiveRoomInstance,
) -> Option<usize> {
    let mut ordered: Vec<_> = live.into_iter().collect();
    ordered.sort();
    ordered.dedup();
    if ordered.len() < 2 {
        return None;
    }
    ordered.iter().position(|live| *live == room).map(live_room_render_layer)
}

/// Render layer for a menu scene ordinal, separate from all local-view slots.
pub fn menu_scene_render_layer(ordinal: usize) -> usize {
    PrivateCameraLayer::MenuScene.at(ordinal)
}

/// Marks a gameplay camera for one local view; this marker is not a singleton.
/// Pair it with `ambition_sim_view::PresentsView` when view identity is required.
/// A gameplay camera blends in the world's compositing space
/// (`ambition_render::rendering::WORLD_COMPOSITING`, required where the
/// renderer is composed).
#[derive(Component)]
pub struct MainCamera;

/// Marks the front HUD/UI camera (order 9) that carries `IsDefaultUiCamera`.
#[derive(Component)]
pub struct FrontHudCamera;

/// Spawn record for single-camera compositions.
///
/// Multi-view code must address cameras through [`MainCamera`] plus
/// `ambition_sim_view::PresentsView`; display-scoped UI should target its own UI camera.
#[derive(Resource, Clone, Copy)]
pub struct MainCameraEntity(pub Entity);

/// Publish [`MainCameraEntity`] for a single-camera composition.
///
/// The first writer wins and a conflicting second writer is reported. The check
/// is queued so multiple startup writers are serialized against the actual world
/// resource rather than each observing it absent before command application.
pub fn publish_main_camera(commands: &mut Commands, camera: Entity) {
    commands.queue(move |world: &mut World| {
        if let Some(existing) = world.get_resource::<MainCameraEntity>() {
            if existing.0 != camera {
                tracing::error!(
                    ?camera,
                    published = ?existing.0,
                    "a second main-camera rig tried to publish itself as THE main \
                     camera. `MainCameraEntity` is a single-camera spawn record — \
                     address several rigs by `MainCamera` plus the view each one \
                     presents."
                );
            }
            return;
        }
        world.insert_resource(MainCameraEntity(camera));
    });
}

/// A room of ordinary length shows all of its art.
pub const WIDE_ROOM: f32 = 7680.0;
/// How far past the edge of a view the art is ready. The fastest traveler, a
/// ship at 6,000 px/s, crosses it in half a second.
pub const REACH: f32 = 3000.0;
/// The least distance of the eye from the play plane. A view shows more of
/// what stands behind the plane, in proportion.
const EYE: f32 = 900.0;

/// What a view of one room reaches: its middle, and half of its width.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reach {
    pub room: LiveRoomInstance,
    pub x: f32,
    pub half: f32,
}

impl Reach {
    pub fn holds(&self, left: f32, right: f32, behind: f32) -> bool {
        let half = self.half * (1.0 + behind.max(0.0) / EYE);
        left <= self.x + half && right >= self.x - half
    }
}

/// What the views of each wide room reach. An ordinary room has no entry, and
/// there is none while a portal can show any part of a room.
#[derive(Resource, Default)]
pub struct WideRoomReach {
    pub views: Vec<Reach>,
    pub portal: bool,
}

impl WideRoomReach {
    /// Whether a view can soon show what is at `x` (render axis) in `room`.
    pub fn holds(&self, room: LiveRoomInstance, x: f32) -> bool {
        self.holds_span(room, x, x)
    }

    pub fn holds_span(&self, room: LiveRoomInstance, left: f32, right: f32) -> bool {
        let mut views = self.views.iter().filter(|reach| reach.room == room).peekable();
        views.peek().is_none() || views.any(|reach| reach.holds(left, right, 0.0))
    }
}

/// Before the first camera frame, allow a 1280 px view at the entry.
pub fn near_entry(width: f32, entry: f32, x: f32) -> bool {
    near_entry_span(width, entry, x, x, 0.0)
}

pub fn near_entry_span(width: f32, entry: f32, left: f32, right: f32, behind: f32) -> bool {
    let half = (REACH + 640.0) * (1.0 + behind.max(0.0) / EYE);
    width <= WIDE_ROOM || (left <= entry + half && right >= entry - half)
}
