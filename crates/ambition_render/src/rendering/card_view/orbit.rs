//! Orbit a card view's camera to inspect the scene's layering and depth.
//!
//! Hold the middle mouse button over a view and drag: across turns the camera
//! about the view's up (yaw), up and down tilts it (pitch). Turn the wheel
//! while the button is held to zoom the view in or out about its centre. The
//! angle and zoom stay when the button is released; a double middle click
//! puts the view back.
//!
//! Presentation only. The offset is a [`CardViewOrbit`] on the view it was
//! dragged over, so each split-screen view keeps its own, and
//! [`super::card_camera_transform`] composes it. Portal captures, room
//! coverage, and paint order use the camera's new pose. The room surfaces
//! keep their orientation. This runs in `Update`, also during pause and
//! single-step operation.
//!
//! The orbit turns about the axes of the view's own gravity-relative frame
//! (its roll), so a drag across always turns the picture across the screen.
//! It cannot turn the play plane edge-on or show its back ([`MIN_FACING`]).

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::{CardViewCamera, CardViewMode, CardViewSettings};

/// Radians of turn per logical pixel of drag.
pub const ORBIT_RADIANS_PER_PIXEL: f32 = 0.005;
/// The farthest either axis of an orbit turns from the settings' angle.
pub const ORBIT_LIMIT_RADIANS: f32 = 1.2;
/// The least the camera's offset from its target keeps toward the viewer's
/// side of the play plane (the cosine of its angle from the plane's normal):
/// about 75 degrees, short of edge-on.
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

/// A view's orbit away from the card view's settings angle, about its own
/// gravity-relative up (yaw) and right (pitch), and its zoom, in doublings
/// (0 is the settings' scale, 1 shows the scene twice as large). On the view
/// entity; a view without one is neither orbited nor zoomed.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct CardViewOrbit {
    pub yaw_radians: f32,
    pub pitch_radians: f32,
    pub zoom_doublings: f32,
}

impl CardViewOrbit {
    /// The play plane's scale (world units per logical pixel) that this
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
    /// in a view rolled by `roll`) stands from the play plane: 1 square on,
    /// 0 edge-on, below 0 behind it.
    pub fn facing(self, base: Quat, roll: f32) -> f32 {
        (self.rotation(roll) * base * Vec3::Z).z
    }

    /// The camera's rotation: `base` turned by this orbit, scaled back toward
    /// none as far as it must be to keep [`MIN_FACING`]. An orbit an input
    /// admitted is never scaled; a change of settings under a held orbit is.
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

/// Whether a UI over the game wants the pointer this frame (a panel under the
/// cursor, a field being dragged). A host with such a UI sets it; an orbit
/// does not start while it is set.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardOrbitPointerCaptured(pub bool);

/// The drag in progress and the last press, for the double click.
#[derive(Default)]
pub(super) struct OrbitDrag {
    /// The view being orbited, from the press until the release: a drag that
    /// crosses into another split-screen view keeps turning its own.
    view: Option<Entity>,
    last_press: Option<(f64, Vec2, Entity)>,
}

/// The view whose card camera draws under `cursor` (physical pixels): the
/// top one, by camera order.
fn view_under(
    cursor: Vec2,
    cameras: &Query<(&Camera, &ambition_sim_view::PresentsView), With<CardViewCamera>>,
) -> Option<Entity> {
    cameras
        .iter()
        .filter(|(camera, _)| camera.is_active)
        .filter(|(camera, _)| {
            camera.physical_viewport_rect().is_none_or(|rect| {
                let (min, max) = (rect.min.as_vec2(), rect.max.as_vec2());
                cursor.cmpge(min).all() && cursor.cmplt(max).all()
            })
        })
        .max_by_key(|(camera, _)| camera.order)
        .map(|(_, presents)| presents.0)
}

/// The base rotation of a view's card camera, before its orbit.
fn base_rotation(settings: &CardViewSettings, roll: f32) -> Quat {
    super::card_camera_base_rotation(settings, roll)
}

/// Orbit the card view under the cursor while the middle button is held, and
/// zoom it by the wheel then; reset it on a double middle click.
#[allow(clippy::too_many_arguments)]
pub(super) fn orbit_card_views(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    motion: Option<Res<AccumulatedMouseMotion>>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    time: Res<Time<Real>>,
    captured: Option<Res<CardOrbitPointerCaptured>>,
    interactions: Query<&Interaction>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &ambition_sim_view::PresentsView), With<CardViewCamera>>,
    frames: Res<super::PresentedViewFrames>,
    mut orbits: Query<&mut CardViewOrbit>,
    mut drag: Local<OrbitDrag>,
) {
    let Some(buttons) = buttons else { return };
    if buttons.just_released(MouseButton::Middle) || !buttons.pressed(MouseButton::Middle) {
        drag.view = None;
    }
    if settings.mode == CardViewMode::Plane {
        drag.view = None;
        return;
    }
    if buttons.just_pressed(MouseButton::Middle) {
        let ui_wants_it = captured.is_some_and(|captured| captured.0)
            || interactions.iter().any(|interaction| *interaction != Interaction::None);
        let cursor = windows.single().ok().and_then(Window::physical_cursor_position);
        let view = (!ui_wants_it).then_some(cursor).flatten().and_then(|cursor| view_under(cursor, &cameras).map(|view| (cursor, view)));
        if let Some((cursor, view)) = view {
            let now = time.elapsed_secs_f64();
            let double = drag.last_press.is_some_and(|(at, from, last)| {
                last == view && now - at <= DOUBLE_CLICK_SECONDS && from.distance(cursor) <= DOUBLE_CLICK_SLOP
            });
            if double {
                if let Ok(mut orbit) = orbits.get_mut(view) {
                    *orbit = CardViewOrbit::default();
                }
                drag.last_press = None;
                drag.view = None;
                return;
            }
            drag.last_press = Some((now, cursor, view));
            drag.view = Some(view);
        }
    }
    let Some(view) = drag.view else { return };
    let delta = motion.map_or(Vec2::ZERO, |motion| motion.delta) * ORBIT_RADIANS_PER_PIXEL;
    let notches = scroll.map_or(0.0, |scroll| match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_NOTCH,
    });
    if delta == Vec2::ZERO && notches == 0.0 {
        return;
    }
    let roll = frames.of(view).map_or(0.0, |frame| frame.roll_radians);
    let base = base_rotation(&settings, roll);
    let step = |orbit: CardViewOrbit| orbit.dragged(delta, base, roll).zoomed(notches);
    match orbits.get_mut(view) {
        Ok(mut orbit) => {
            let next = step(*orbit);
            if *orbit != next {
                *orbit = next;
            }
        }
        Err(_) => {
            commands.entity(view).try_insert(step(CardViewOrbit::default()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(roll: f32) -> Quat {
        super::super::card_camera_base_rotation(&CardViewSettings::gameplay(), roll)
    }

    #[test]
    fn no_orbit_is_the_settings_camera_exactly() {
        for roll in [0.0, 0.7, std::f32::consts::FRAC_PI_2, 3.0] {
            assert_eq!(CardViewOrbit::default().applied(base(roll), roll), base(roll));
        }
    }

    /// ⭐ However far a drag goes, on either axis, under any roll, the camera
    /// stays on the viewer's side of the play plane and short of edge-on.
    #[test]
    fn a_drag_never_turns_the_play_plane_edge_on_or_away() {
        for roll in [0.0, 0.4, std::f32::consts::FRAC_PI_2, -2.5] {
            for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ONE, Vec2::new(-1.0, 0.3)] {
                let mut orbit = CardViewOrbit::default();
                for _ in 0..400 {
                    orbit = orbit.dragged(direction * 0.05, base(roll), roll);
                    assert!(orbit.facing(base(roll), roll) >= MIN_FACING - 1e-4,
                        "roll {roll} direction {direction}: facing {}", orbit.facing(base(roll), roll));
                }
                // And turns back from the limit at once.
                let back = orbit.dragged(-direction * 0.05, base(roll), roll);
                assert_ne!(back, orbit, "roll {roll} direction {direction}: the drag back moves");
            }
        }
    }

    /// The orbit turns about the view's own frame: in a view rolled a quarter
    /// (gravity sideways), a yaw turns the camera about the view's up, which
    /// is the world's x, as an unrolled yaw turns it about the world's y.
    #[test]
    fn the_orbit_turns_about_the_views_gravity_relative_axes() {
        let yaw = CardViewOrbit { yaw_radians: 0.5, ..default() };
        let up = |roll: f32| Quat::from_rotation_z(roll) * Vec3::Y;
        for roll in [0.0, std::f32::consts::FRAC_PI_2, 1.1] {
            let turned = yaw.rotation(roll) * up(roll);
            assert!(turned.abs_diff_eq(up(roll), 1e-5), "the view's up is the yaw's axis (roll {roll}): {turned}");
        }
    }

    /// A settings change that would put a held orbit past the limit scales
    /// the orbit back rather than showing the plane edge-on.
    #[test]
    fn a_held_orbit_is_scaled_back_under_a_steeper_setting() {
        let orbit = CardViewOrbit { yaw_radians: ORBIT_LIMIT_RADIANS, ..default() };
        let steep = CardViewSettings { yaw_radians: 1.0, ..CardViewSettings::gameplay() };
        let base = super::super::card_camera_base_rotation(&steep, 0.0);
        assert!(orbit.facing(base, 0.0) < MIN_FACING, "premise: the held orbit would go past the limit");
        let shown = orbit.applied(base, 0.0) * Vec3::Z;
        assert!(shown.z >= MIN_FACING - 1e-3, "{shown}");
    }

    mod input {
        use super::super::*;
        use super::super::super::{card_camera_transform, card_camera_base_rotation, place_card_view_cameras, PresentedViewFrames};
        use crate::rendering::camera::PresentedViewFrame;
        use ambition_sim_view::PresentsView;
        use bevy::camera::Viewport;

        struct Rig { app: App, views: [Entity; 2], cameras: [Entity; 2], frames: [PresentedViewFrame; 2] }

        /// Two split-screen views side by side, the left one rolled a quarter
        /// (gravity sideways). No simulation runs: as when the game is paused.
        fn rig() -> Rig {
            let mut app = App::new();
            app.insert_resource(CardViewSettings::gameplay())
                .init_resource::<ButtonInput<MouseButton>>()
                .init_resource::<AccumulatedMouseMotion>()
                .init_resource::<AccumulatedMouseScroll>()
                .init_resource::<Time<Real>>()
                .init_resource::<CardOrbitPointerCaptured>()
                .add_systems(Update, (orbit_card_views, place_card_view_cameras).chain());
            let views = [app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id()];
            let frame = |x: f32, roll: f32| PresentedViewFrame {
                room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION,
                plane_center: Vec2::new(x, 50.0), roll_radians: roll, orthographic_scale: 1.0,
            };
            let frames = [frame(100.0, std::f32::consts::FRAC_PI_2), frame(900.0, 0.0)];
            app.insert_resource(PresentedViewFrames::of_views(vec![(views[0], frames[0]), (views[1], frames[1])]));
            let cameras = [0u32, 1].map(|i| {
                let camera = Camera {
                    is_active: true,
                    viewport: Some(Viewport { physical_position: UVec2::new(400 * i, 0), physical_size: UVec2::new(400, 400), ..default() }),
                    ..default()
                };
                app.world_mut().spawn((CardViewCamera, camera, Transform::default(),
                    Projection::Orthographic(super::super::super::card_camera_projection()), PresentsView(views[i as usize]))).id()
            });
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            Rig { app, views, cameras, frames }
        }

        impl Rig {
            fn cursor(&mut self, at: Vec2) {
                let mut windows = self.app.world_mut().query_filtered::<&mut Window, With<PrimaryWindow>>();
                windows.single_mut(self.app.world_mut()).unwrap().set_physical_cursor_position(Some(at.as_dvec2()));
            }
            /// One frame: the button's edges and the frame's motion, as the
            /// input plugin leaves them.
            fn frame(&mut self, press: Option<bool>, motion: Vec2) {
                {
                    let mut buttons = self.app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
                    buttons.clear();
                    match press {
                        Some(true) => buttons.press(MouseButton::Middle),
                        Some(false) => buttons.release(MouseButton::Middle),
                        None => {}
                    }
                }
                self.app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = motion;
                self.app.update();
                self.app.world_mut().resource_mut::<AccumulatedMouseScroll>().delta = Vec2::ZERO;
            }
            /// One frame of `notches` of the wheel, the button's state unchanged.
            fn scroll(&mut self, notches: f32) {
                *self.app.world_mut().resource_mut::<AccumulatedMouseScroll>() =
                    AccumulatedMouseScroll { unit: MouseScrollUnit::Line, delta: Vec2::new(0.0, notches) };
                self.frame(None, Vec2::ZERO);
            }
            fn scale(&self, i: usize) -> f32 {
                match self.app.world().get::<Projection>(self.cameras[i]).unwrap() {
                    Projection::Orthographic(lens) => lens.scale,
                    other => panic!("{other:?}"),
                }
            }
            fn orbit(&self, i: usize) -> Option<CardViewOrbit> {
                self.app.world().get::<CardViewOrbit>(self.views[i]).copied()
            }
            fn camera(&self, i: usize) -> Transform {
                *self.app.world().get::<Transform>(self.cameras[i]).unwrap()
            }
            fn expected(&self, i: usize) -> Transform {
                let settings = self.app.world().resource::<CardViewSettings>();
                card_camera_transform(&self.frames[i], settings, self.orbit(i).unwrap_or_default(), 720.0)
            }
        }

        /// ⭐ A drag turns only the view it began over, keeps turning it when
        /// the cursor crosses into the other view, and stays when released; a
        /// double click resets it. The other view's camera never moves.
        #[test]
        fn a_middle_drag_orbits_its_own_view_and_a_double_click_resets_it() {
            let mut rig = rig();
            rig.frame(None, Vec2::ZERO);
            let untouched = rig.camera(1);
            rig.cursor(Vec2::new(100.0, 200.0));
            rig.frame(Some(true), Vec2::new(40.0, 0.0));
            let first = rig.orbit(0).expect("the left view is orbited");
            assert!((first.yaw_radians - 40.0 * ORBIT_RADIANS_PER_PIXEL).abs() < 1e-6);
            assert_eq!(rig.orbit(1), None, "the right view is not");
            // Across into the other view, still held: still the left one.
            rig.cursor(Vec2::new(600.0, 200.0));
            rig.frame(None, Vec2::new(0.0, 30.0));
            let dragged = rig.orbit(0).unwrap();
            assert!((dragged.pitch_radians - 30.0 * ORBIT_RADIANS_PER_PIXEL).abs() < 1e-6);
            assert_eq!(rig.orbit(1), None);
            assert_eq!(rig.camera(0), rig.expected(0), "the camera is the composed transform");
            let base = card_camera_base_rotation(rig.app.world().resource::<CardViewSettings>(), rig.frames[0].roll_radians);
            assert_ne!(rig.camera(0).rotation, base, "the orbit shows");
            assert_eq!(rig.camera(1), untouched, "the other view's camera does not move");
            // Released: the angle stays, and motion does nothing.
            rig.frame(Some(false), Vec2::ZERO);
            rig.frame(None, Vec2::new(80.0, 80.0));
            assert_eq!(rig.orbit(0), Some(dragged));
            // Double middle click over it: back to the settings' angle.
            rig.cursor(Vec2::new(100.0, 200.0));
            rig.frame(Some(true), Vec2::ZERO);
            rig.frame(Some(false), Vec2::ZERO);
            rig.frame(Some(true), Vec2::ZERO);
            assert_eq!(rig.orbit(0), Some(CardViewOrbit::default()));
            assert_eq!(rig.camera(0).rotation, base);
        }

        /// ⭐ The wheel zooms the view under a held middle button, and only
        /// then: the lens scale follows, the limit holds, and a double click
        /// resets the zoom with the angle.
        #[test]
        fn the_wheel_zooms_a_view_only_while_the_middle_button_is_held() {
            let mut rig = rig();
            rig.frame(None, Vec2::ZERO);
            let (settings_scale, other) = (rig.scale(0), rig.scale(1));
            rig.scroll(4.0);
            assert_eq!(rig.orbit(0), None, "the wheel alone does not zoom");
            rig.cursor(Vec2::new(100.0, 200.0));
            rig.frame(Some(true), Vec2::ZERO);
            rig.scroll(4.0);
            let zoomed = rig.orbit(0).expect("the held view zooms");
            assert!((zoomed.zoom_doublings - 4.0 * ZOOM_DOUBLINGS_PER_NOTCH).abs() < 1e-6);
            assert!((rig.scale(0) - settings_scale * 0.5).abs() < 1e-5, "one doubling halves the lens scale: {}", rig.scale(0));
            assert_eq!(rig.scale(1), other, "the other view does not zoom");
            assert_eq!(rig.camera(0), rig.expected(0));
            rig.scroll(-100.0);
            assert_eq!(rig.orbit(0).unwrap().zoom_doublings, -ZOOM_LIMIT_DOUBLINGS);
            rig.frame(Some(false), Vec2::ZERO);
            rig.frame(Some(true), Vec2::ZERO);
            assert_eq!(rig.orbit(0), Some(CardViewOrbit::default()));
            assert_eq!(rig.scale(0), settings_scale);
        }

        /// A press a UI holds does not orbit, and `Plane`, which shows no
        /// card, does not orbit.
        #[test]
        fn a_ui_held_press_and_the_plane_do_not_orbit() {
            let mut rig = rig();
            rig.app.insert_resource(CardOrbitPointerCaptured(true));
            rig.cursor(Vec2::new(600.0, 200.0));
            rig.frame(Some(true), Vec2::new(40.0, 0.0));
            rig.frame(None, Vec2::new(40.0, 0.0));
            assert_eq!(rig.orbit(1), None, "a UI held the press");
            rig.frame(Some(false), Vec2::ZERO);
            rig.app.insert_resource(CardOrbitPointerCaptured(false));
            rig.frame(Some(true), Vec2::new(40.0, 0.0));
            assert!(rig.orbit(1).is_some());
            rig.frame(Some(false), Vec2::ZERO);
            let held = rig.orbit(1);
            rig.app.world_mut().resource_mut::<CardViewSettings>().mode = CardViewMode::Plane;
            rig.frame(Some(true), Vec2::new(40.0, 0.0));
            assert_eq!(rig.orbit(1), held, "Plane does not orbit");
        }
    }
}
