//! The windowed game answers a real key, and leaves by the shell's Exit.
//! Outlander states no key of its own: `StandardGame` gives them.
#![cfg(feature = "visible")]

use ambition_platformer2d::actor::{BodyKinematics, PrimaryPlayer};
use ambition_platformer2d::game_shell::ShellCommand;
use bevy::prelude::*;

fn player_x(app: &mut App) -> f32 {
    app.world_mut().query_filtered::<&BodyKinematics, With<PrimaryPlayer>>().single(app.world()).expect("one player").pos.x
}

#[test]
fn the_right_arrow_walks_the_player_and_exit_ends_the_game() {
    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    for _ in 0..30 {
        app.update();
    }
    let from = player_x(&mut app);
    for _ in 0..30 {
        app.update();
    }
    assert!((player_x(&mut app) - from).abs() < 1.0, "control: with no key the player stands");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ArrowRight);
    for _ in 0..30 {
        app.update();
    }
    let to = player_x(&mut app);
    assert!(to > from + 10.0, "the right arrow moved the player from {from} to {to}");

    assert!(app.should_exit().is_none(), "control: nobody asked to leave");
    app.world_mut().write_message(ShellCommand::ExitProcess);
    let left = (0..5).any(|_| {
        app.update();
        app.should_exit().is_some()
    });
    assert!(left, "Exit did not end the game");
}
