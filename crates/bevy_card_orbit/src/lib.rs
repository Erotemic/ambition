//! Orbit a 2.5D camera to inspect the scene's layering and depth.
//!
//! Hold the middle mouse button over a view and drag: across turns the camera
//! about the view's up (yaw), up and down tilts it (pitch). Turn the wheel
//! while the button is held to zoom the view in or out about its centre. The
//! angle and zoom stay when the button is released; a double middle click
//! puts the view back.
//!
//! The crate owns the gesture and the orbit's limits, not the camera's pose.
//! A host marks each camera that can orbit with a [`CardOrbitCamera`], which
//! names the entity that keeps the camera's [`CardViewOrbit`] (the camera
//! itself, or a view it presents, so that each split-screen view keeps its
//! own) and the camera's rotation before the orbit. The host composes the
//! orbit into the camera's pose after [`CardOrbitSystems`]:
//! [`CardViewOrbit::applied`] turns its base rotation, and
//! [`CardViewOrbit::zoom_doublings`] scales its lens.
//!
//! The orbit turns about the axes of the view's own frame (its roll), so a
//! drag across always turns the picture across the screen. It cannot turn
//! the picture plane edge-on or show its back ([`MIN_FACING`]).
//!
//! Presentation only. It runs in `Update`, also during pause.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// Radians of turn per logical pixel of drag.
pub const ORBIT_RADIANS_PER_PIXEL: f32 = 0.005;
/// The farthest either axis of an orbit turns from the base angle.
pub const ORBIT_LIMIT_RADIANS: f32 = 1.2;
/// The least the camera's offset from its target keeps toward the viewer's
/// side of the picture plane (the cosine of its angle from the plane's
/// normal): about 75 degrees, short of edge-on.
pub const MIN_FACING: f32 = 0.26;
/// Doublings of zoom per wheel notch: about 1.19x a notch.
pub const ZOOM_DOUBLINGS_PER_NOTCH: f32 = 0.25;
/// The most an orbit zooms in or out, in doublings: 4x either way.
pub const ZOOM_LIMIT_DOUBLINGS: f32 = 2.0;
/// Pixels of a pixel-unit scroll (a touchpad) that count as one notch.
const PIXELS_PER_NOTCH: f32 = 60.0;
/// The longest gap between the two presses of a double click.
const DOUBLE_CLICK_SECONDS: f64 = 0.35;
/// How far the cursor may move between the two presses of a double click.
const DOUBLE_CLICK_SLOP: f32 = 6.0;

/// A view's orbit away from its base angle, about its own roll-relative up
/// (yaw) and right (pitch), and its zoom, in doublings (0 is the base scale,
/// 1 shows the scene twice as large). On the holder a [`CardOrbitCamera`]
/// names; a view without one is neither orbited nor zoomed.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct CardViewOrbit {
    pub yaw_radians: f32,
    pub pitch_radians: f32,
    pub zoom_doublings: f32,
}

impl CardViewOrbit {
    /// The picture plane's scale (world units per logical pixel) that this
    /// orbit's zoom shows in place of `plane_scale`.
    pub fn plane_scale(self, plane_scale: f32) -> f32 {
        plane_scale * (-self.zoom_doublings).exp2()
    }

    /// This orbit zoomed by `notches` of the wheel (positive zooms in),
    /// limited to [`ZOOM_LIMIT_DOUBLINGS`].
    pub fn zoomed(self, notches: f32) -> Self {
        let zoom = self.zoom_doublings + notches * ZOOM_DOUBLINGS_PER_NOTCH;
        Self { zoom_doublings: zoom.clamp(-ZOOM_LIMIT_DOUBLINGS, ZOOM_LIMIT_DOUBLINGS), ..self }
    }

    /// The orbit's turn for a view rolled by `roll`: a yaw about the view's
    /// up and a pitch about its right, both in the view's own frame.
    pub fn rotation(self, roll: f32) -> Quat {
        let frame = Quat::from_rotation_z(roll);
        frame * Quat::from_euler(EulerRot::YXZ, self.yaw_radians, -self.pitch_radians, 0.0) * frame.inverse()
    }

    /// How far toward the viewer the camera at `base` (turned by this orbit
    /// in a view rolled by `roll`) stands from the picture plane: 1 square
    /// on, 0 edge-on, below 0 behind it.
    pub fn facing(self, base: Quat, roll: f32) -> f32 {
        (self.rotation(roll) * base * Vec3::Z).z
    }

    /// The camera's rotation: `base` turned by this orbit, scaled back toward
    /// none as far as it must be to keep [`MIN_FACING`]. An orbit an input
    /// admitted is never scaled; a change of base under a held orbit is.
    pub fn applied(self, base: Quat, roll: f32) -> Quat {
        if self.yaw_radians == 0.0 && self.pitch_radians == 0.0 {
            return base;
        }
        if self.facing(base, roll) >= MIN_FACING {
            return self.rotation(roll) * base;
        }
        let scaled = |t: f32| Self { yaw_radians: self.yaw_radians * t, pitch_radians: self.pitch_radians * t, ..self };
        let (mut kept, mut lost) = (0.0, 1.0);
        for _ in 0..20 {
            let mid = (kept + lost) * 0.5;
            if scaled(mid).facing(base, roll) >= MIN_FACING { kept = mid } else { lost = mid }
        }
        scaled(kept).rotation(roll) * base
    }

    /// This orbit dragged by `delta` radians (yaw, pitch). Each axis is
    /// limited to [`ORBIT_LIMIT_RADIANS`], and an axis whose turn would bring
    /// the camera under [`MIN_FACING`] does not move, so a drag stops at the
    /// limit and turns back from it at once.
    pub fn dragged(self, delta: Vec2, base: Quat, roll: f32) -> Self {
        let limit = |angle: f32| angle.clamp(-ORBIT_LIMIT_RADIANS, ORBIT_LIMIT_RADIANS);
        let mut next = self;
        let yawed = Self { yaw_radians: limit(next.yaw_radians + delta.x), ..next };
        if yawed.facing(base, roll) >= MIN_FACING || yawed.facing(base, roll) >= next.facing(base, roll) {
            next = yawed;
        }
        let pitched = Self { pitch_radians: limit(next.pitch_radians + delta.y), ..next };
        if pitched.facing(base, roll) >= MIN_FACING || pitched.facing(base, roll) >= next.facing(base, roll) {
            next = pitched;
        }
        next
    }
}

/// A camera a middle drag can orbit. The host keeps `base` and `roll` up to
/// date, and composes the holder's [`CardViewOrbit`] into the camera's pose.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CardOrbitCamera {
    /// The entity that keeps this camera's [`CardViewOrbit`].
    pub holder: Entity,
    /// The camera's rotation before the orbit: the drag limits are measured
    /// from it.
    pub base: Quat,
    /// The view's roll: the orbit turns about the view's own axes.
    pub roll: f32,
    /// Whether the camera shows depth now. A disabled camera does not orbit,
    /// and a drag over it stops.
    pub enabled: bool,
}

impl CardOrbitCamera {
    /// A camera whose orbit `holder` keeps, square on and unrolled.
    pub fn held_by(holder: Entity) -> Self {
        Self { holder, base: Quat::IDENTITY, roll: 0.0, enabled: true }
    }
}

/// Whether a UI over the game wants the pointer this frame (a panel under the
/// cursor, a field being dragged). A host with such a UI sets it; an orbit
/// does not start while it is set. A Bevy UI node under the cursor
/// ([`Interaction`]) counts without it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardOrbitPointerCaptured(pub bool);

/// The orbit's input system. A host places its cameras after this set.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct CardOrbitSystems;

/// Reads the middle drag and the wheel into each orbiting view's
/// [`CardViewOrbit`]. Add it once per app: a host that already has it keeps
/// the one.
pub struct CardOrbitPlugin;

impl Plugin for CardOrbitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CardOrbitPointerCaptured>()
            .add_systems(Update, orbit_card_views.in_set(CardOrbitSystems));
    }
}

/// Add [`CardOrbitPlugin`] unless the app has it: two hosts in one app (the
/// game's view and a minigame's) share one gesture, as a second reader would
/// turn each view twice.
pub fn install(app: &mut App) {
    if !app.is_plugin_added::<CardOrbitPlugin>() {
        app.add_plugins(CardOrbitPlugin);
    }
}

/// The drag in progress and the last press, for the double click.
#[derive(Default)]
pub struct OrbitDrag {
    /// The camera being orbited, from the press until the release: a drag
    /// that crosses into another split-screen view keeps turning its own.
    camera: Option<Entity>,
    last_press: Option<(f64, Vec2, Entity)>,
}

/// The orbiting camera that draws under `cursor` (physical pixels): the top
/// one, by camera order.
fn camera_under(cursor: Vec2, cameras: &Query<(Entity, &Camera, &CardOrbitCamera)>) -> Option<Entity> {
    cameras
        .iter()
        .filter(|(_, camera, orbit)| camera.is_active && orbit.enabled)
        .filter(|(_, camera, _)| {
            camera.physical_viewport_rect().is_none_or(|rect| {
                let (min, max) = (rect.min.as_vec2(), rect.max.as_vec2());
                cursor.cmpge(min).all() && cursor.cmplt(max).all()
            })
        })
        .max_by_key(|(_, camera, _)| camera.order)
        .map(|(entity, ..)| entity)
}

/// Orbit the view under the cursor while the middle button is held, and
/// zoom it by the wheel then; reset it on a double middle click.
#[allow(clippy::too_many_arguments)]
pub fn orbit_card_views(
    mut commands: Commands,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    motion: Option<Res<AccumulatedMouseMotion>>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    time: Res<Time<Real>>,
    captured: Option<Res<CardOrbitPointerCaptured>>,
    interactions: Query<&Interaction>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(Entity, &Camera, &CardOrbitCamera)>,
    mut orbits: Query<&mut CardViewOrbit>,
    mut drag: Local<OrbitDrag>,
) {
    let Some(buttons) = buttons else { return };
    if buttons.just_released(MouseButton::Middle) || !buttons.pressed(MouseButton::Middle) {
        drag.camera = None;
    }
    if drag.camera.is_some_and(|camera| !cameras.get(camera).is_ok_and(|(_, c, orbit)| c.is_active && orbit.enabled)) {
        drag.camera = None;
    }
    if buttons.just_pressed(MouseButton::Middle) {
        let ui_wants_it = captured.is_some_and(|captured| captured.0)
            || interactions.iter().any(|interaction| *interaction != Interaction::None);
        let cursor = windows.single().ok().and_then(Window::physical_cursor_position);
        let under = (!ui_wants_it).then_some(cursor).flatten().and_then(|cursor| camera_under(cursor, &cameras).map(|camera| (cursor, camera)));
        if let Some((cursor, camera)) = under {
            let now = time.elapsed_secs_f64();
            let double = drag.last_press.is_some_and(|(at, from, last)| {
                last == camera && now - at <= DOUBLE_CLICK_SECONDS && from.distance(cursor) <= DOUBLE_CLICK_SLOP
            });
            if double {
                if let Ok((_, _, aim)) = cameras.get(camera) {
                    if let Ok(mut orbit) = orbits.get_mut(aim.holder) {
                        *orbit = CardViewOrbit::default();
                    }
                }
                drag.last_press = None;
                drag.camera = None;
                return;
            }
            drag.last_press = Some((now, cursor, camera));
            drag.camera = Some(camera);
        }
    }
    let Some((_, _, view)) = drag.camera.and_then(|camera| cameras.get(camera).ok()) else { return };
    let delta = motion.map_or(Vec2::ZERO, |motion| motion.delta) * ORBIT_RADIANS_PER_PIXEL;
    let notches = scroll.map_or(0.0, |scroll| match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_NOTCH,
    });
    if delta == Vec2::ZERO && notches == 0.0 {
        return;
    }
    let step = |orbit: CardViewOrbit| orbit.dragged(delta, view.base, view.roll).zoomed(notches);
    match orbits.get_mut(view.holder) {
        Ok(mut orbit) => {
            let next = step(*orbit);
            if *orbit != next {
                *orbit = next;
            }
        }
        Err(_) => {
            commands.entity(view.holder).try_insert(step(CardViewOrbit::default()));
        }
    }
}

#[cfg(test)]
mod tests;
