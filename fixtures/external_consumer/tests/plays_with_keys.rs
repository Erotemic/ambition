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

/// Outlander states one sound, its jump. The rest and the music are the
/// standard ones, and the tune is a text file that the engine plays.
#[test]
fn the_game_plays_its_own_jump_the_standard_landing_and_the_standard_tune() {
    use ambition_platformer2d::audio::{catalog::AudioCatalogRegistry, library::MusicPlaybackState, SfxPlaybackState, SfxSourceKind};
    use ambition_platformer2d::sfx::ids;

    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    let sounds = app.world().resource::<AudioCatalogRegistry>().sfx_for(outlander::OUTLANDER_EXPERIENCE).expect("sounds").clone();
    let pitch = |id| sounds.spec_for_id(id).map(|spec| spec.frequency);
    assert_eq!(pitch(ids::PLAYER_JUMP), Some(outlander::OUTLANDER_JUMP_HZ), "a cue that the game states is the game's");
    assert!(pitch(ids::PLAYER_LAND).is_some(), "a cue that it does not state is the standard one");

    let mut heard = Vec::new();
    for tick in 0..240 {
        if tick == 60 {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyZ);
        }
        app.update();
        heard.extend(app.world().resource::<SfxPlaybackState>().played_this_pass.iter().map(|played| (played.id, played.source.kind)));
    }
    for id in [ids::PLAYER_JUMP, ids::PLAYER_LAND] {
        assert!(heard.contains(&(id, SfxSourceKind::Procedural)), "{id} was not heard in {heard:?}");
    }

    assert_eq!(app.world().resource::<MusicPlaybackState>().active_track(), "standard.tune");
    let tune = app.world().resource::<AssetServer>().load::<ambition_platformer2d::audio::library::KiraAudioSource>(
        "embedded://ambition_standard_game/standard.tune.ron",
    );
    let loaded = (0..600).any(|_| {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.world().resource::<AssetServer>().is_loaded(&tune)
    });
    assert!(loaded, "the standard tune does not load");
}
