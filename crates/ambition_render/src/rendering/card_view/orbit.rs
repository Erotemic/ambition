//! The game's card views orbit through [`bevy_card_orbit`]: a middle drag
//! over a view turns its card camera, the wheel then zooms it, and a double
//! middle click puts it back.
//!
//! Each view's card camera carries a [`CardOrbitCamera`] whose holder is the
//! view, so each split-screen view keeps its own [`CardViewOrbit`], and
//! [`super::card_camera_transform`] composes it. Portal captures, room
//! coverage, and paint order use the camera's new pose. The room surfaces
//! keep their orientation. `Plane`, which shows no card, does not orbit.

pub use bevy_card_orbit::{
    CardOrbitCamera, CardOrbitPointerCaptured, CardOrbitSystems, CardViewOrbit, MIN_FACING,
    ORBIT_LIMIT_RADIANS, ORBIT_RADIANS_PER_PIXEL, ZOOM_DOUBLINGS_PER_NOTCH, ZOOM_LIMIT_DOUBLINGS,
};
use bevy::prelude::*;

use super::{CardViewCamera, CardViewMode, CardViewSettings, PresentedViewFrames};

/// Keep each card camera's orbit frame: its view as the holder, the
/// settings' angle under the view's roll as the base, and whether the mode
/// shows depth.
pub(super) fn aim_card_orbits(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    frames: Res<PresentedViewFrames>,
    mut cameras: Query<(Entity, &ambition_sim_view::PresentsView, Option<&mut CardOrbitCamera>), With<CardViewCamera>>,
) {
    for (camera, presents, aim) in &mut cameras {
        let roll = frames.of(presents.0).map_or(0.0, |frame| frame.roll_radians);
        let next = CardOrbitCamera {
            holder: presents.0,
            base: super::card_camera_base_rotation(&settings, roll),
            roll,
            enabled: settings.mode != CardViewMode::Plane,
        };
        match aim {
            Some(mut aim) => {
                if *aim != next {
                    *aim = next;
                }
            }
            None => {
                commands.entity(camera).try_insert(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod input {
        use super::super::*;
        use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
        use bevy::window::PrimaryWindow;
        use bevy_card_orbit::orbit_card_views;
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
                .add_systems(Update, (aim_card_orbits, orbit_card_views, place_card_view_cameras).chain());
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
