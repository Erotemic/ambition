use super::*;
use bevy::camera::Viewport;
use bevy::math::DVec2;

/// A base like the game's card view: turned 18 degrees, tilted 9, rolled.
fn base_turned(yaw_degrees: f32, roll: f32) -> Quat {
    Quat::from_rotation_z(roll) * Quat::from_euler(EulerRot::YXZ, yaw_degrees.to_radians(), -9f32.to_radians(), 0.0)
}

fn base(roll: f32) -> Quat {
    base_turned(18.0, roll)
}

#[test]
fn no_orbit_is_the_base_camera_exactly() {
    for roll in [0.0, 0.7, std::f32::consts::FRAC_PI_2, 3.0] {
        assert_eq!(CardViewOrbit::default().applied(base(roll), roll), base(roll));
    }
}

/// ⭐ However far a drag goes, on either axis, under any roll, the camera
/// stays on the viewer's side of the picture plane and short of edge-on.
#[test]
fn a_drag_never_turns_the_picture_plane_edge_on_or_away() {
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
fn the_orbit_turns_about_the_views_roll_relative_axes() {
    let yaw = CardViewOrbit { yaw_radians: 0.5, ..default() };
    let up = |roll: f32| Quat::from_rotation_z(roll) * Vec3::Y;
    for roll in [0.0, std::f32::consts::FRAC_PI_2, 1.1] {
        let turned = yaw.rotation(roll) * up(roll);
        assert!(turned.abs_diff_eq(up(roll), 1e-5), "the view's up is the yaw's axis (roll {roll}): {turned}");
    }
}

/// A base change that would put a held orbit past the limit scales the
/// orbit back rather than showing the plane edge-on.
#[test]
fn a_held_orbit_is_scaled_back_under_a_steeper_base() {
    let orbit = CardViewOrbit { yaw_radians: ORBIT_LIMIT_RADIANS, ..default() };
    let steep = base_turned(1f32.to_degrees(), 0.0);
    assert!(orbit.facing(steep, 0.0) < MIN_FACING, "premise: the held orbit would go past the limit");
    let shown = orbit.applied(steep, 0.0) * Vec3::Z;
    assert!(shown.z >= MIN_FACING - 1e-3, "{shown}");
}

/// ⭐ A camera that keeps its own orbit (a minigame's one view) orbits under
/// a middle drag, zooms by the held wheel, and a double click resets it; a
/// disabled camera does not orbit.
#[test]
fn a_camera_that_holds_its_own_orbit_turns_zooms_and_resets() {
    let mut app = App::new();
    app.init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<Time<Real>>();
    install(&mut app);
    install(&mut app);
    let camera = app.world_mut().spawn(Camera {
        is_active: true,
        viewport: Some(Viewport { physical_size: UVec2::new(400, 400), ..default() }),
        ..default()
    }).id();
    app.world_mut().entity_mut(camera).insert(CardOrbitCamera::held_by(camera));
    let mut window = Window::default();
    window.set_physical_cursor_position(Some(DVec2::new(100.0, 100.0)));
    app.world_mut().spawn((window, PrimaryWindow));
    let frame = |app: &mut App, press: Option<bool>, motion: Vec2, notches: f32| {
        {
            let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            buttons.clear();
            match press {
                Some(true) => buttons.press(MouseButton::Middle),
                Some(false) => buttons.release(MouseButton::Middle),
                None => {}
            }
        }
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = motion;
        *app.world_mut().resource_mut::<AccumulatedMouseScroll>() =
            AccumulatedMouseScroll { unit: MouseScrollUnit::Line, delta: Vec2::new(0.0, notches) };
        app.update();
    };
    let orbit = |app: &App| app.world().get::<CardViewOrbit>(camera).copied();

    frame(&mut app, Some(true), Vec2::new(40.0, 0.0), 0.0);
    let turned = orbit(&app).expect("the camera holds its orbit");
    assert!((turned.yaw_radians - 40.0 * ORBIT_RADIANS_PER_PIXEL).abs() < 1e-6, "one reader, one turn: {turned:?}");
    frame(&mut app, None, Vec2::ZERO, 2.0);
    assert!((orbit(&app).unwrap().zoom_doublings - 2.0 * ZOOM_DOUBLINGS_PER_NOTCH).abs() < 1e-6);
    frame(&mut app, Some(false), Vec2::ZERO, 0.0);
    frame(&mut app, Some(true), Vec2::ZERO, 0.0);
    assert_eq!(orbit(&app), Some(CardViewOrbit::default()), "a double click resets it");
    frame(&mut app, Some(false), Vec2::ZERO, 0.0);

    app.world_mut().get_mut::<CardOrbitCamera>(camera).unwrap().enabled = false;
    frame(&mut app, Some(true), Vec2::new(40.0, 0.0), 0.0);
    assert_eq!(orbit(&app), Some(CardViewOrbit::default()), "a disabled camera does not orbit");
}
