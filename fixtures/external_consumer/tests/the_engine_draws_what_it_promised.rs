//! The backdrop of a game that names none: the standard hills with
//! `StandardGame`, nothing without it, and never a picture of another game.

#![cfg(feature = "visible")]

use ambition_platformer2d::app::{enable_manual_stepping, finish_stepped_app, PlatformerApp};
use ambition_platformer2d::view::ParallaxPanel;
use bevy::prelude::*;

/// The pictures of the backdrop, a minute after the start.
fn backdrop(mut app: App) -> Vec<String> {
    outlander::activate_outlander(&mut app).expect("the consumer's session activates");
    for _ in 0..60 {
        app.update();
    }
    let mut layers = app.world_mut().query::<&ParallaxPanel>();
    let server = app.world().resource::<AssetServer>();
    layers.iter(app.world()).filter_map(|panel| server.get_path(panel.image.id())).map(|path| path.to_string()).collect()
}

#[test]
fn a_game_that_names_no_backdrop_has_the_standard_one_or_none() {
    let standard = backdrop(outlander::stepped_windowed_app());
    assert!(standard.iter().all(|path| path.starts_with("content://ambition_starter/")), "{standard:?}");
    // The pictures are made by a command, and a checkout can be without them.
    let made = ambition_standard_game::library().manifest.with_file_name("generated/art_publication/published.json").is_file();
    assert_eq!(standard.is_empty(), !made, "{standard:?}");

    let mut bare = PlatformerApp::for_game().mount(outlander::OutlanderModule).profile(outlander::OUTLANDER_PROFILE).without_gpu().build();
    finish_stepped_app(&mut bare);
    enable_manual_stepping(&mut bare);
    assert_eq!(backdrop(bare), Vec::<String>::new());
}
