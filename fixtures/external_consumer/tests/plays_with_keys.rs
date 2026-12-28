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
    let file = |id| sounds.spec_for_id(id).map(|spec| spec.sample.as_deref());
    assert_eq!(file(ids::PLAYER_JUMP), Some(Some(outlander::OUTLANDER_JUMP_FILE)), "a cue that the game states is the game's");
    assert_eq!(file(ids::PLAYER_LAND), Some(None), "a cue that it does not state is the standard one");

    let mut heard = Vec::new();
    for tick in 0..240 {
        if tick == 60 {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyZ);
        }
        app.update();
        heard.extend(app.world().resource::<SfxPlaybackState>().played_this_pass.iter().map(|played| (played.id, played.source.kind)));
    }
    for cue in [(ids::PLAYER_JUMP, SfxSourceKind::Sample), (ids::PLAYER_LAND, SfxSourceKind::Procedural)] {
        assert!(heard.contains(&cue), "{cue:?} was not heard in {heard:?}");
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

/// The door in the west wall leads to the hollow, and the hollow's door back.
#[test]
fn the_player_walks_through_the_door_and_back() {
    use ambition_platformer2d::world::rooms::sole_live_room_spec;

    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    let mut walk_to = |key: KeyCode, room: &str| {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        let arrived = (0..600).any(|_| {
            app.update();
            sole_live_room_spec(app.world()).is_some_and(|spec| spec.id == room)
        });
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        for _ in 0..30 {
            app.update();
        }
        assert!(arrived, "{key:?} did not lead to {room}");
    };
    walk_to(KeyCode::ArrowLeft, outlander::OUTLANDER_HOLLOW_ID);
    walk_to(KeyCode::ArrowRight, outlander::OUTLANDER_ROOM_ID);
}

/// The cave is a map file, two doors to the west. Its floor holds the player,
/// and it is drawn with the tiles that the map names.
#[test]
fn the_player_walks_into_the_painted_cave() {
    use ambition_platformer2d::render::rendering::painted_tiles::PaintedMesh;
    use ambition_platformer2d::world::rooms::sole_live_room_spec;

    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ArrowLeft);
    let arrived = (0..1200).any(|_| {
        app.update();
        sole_live_room_spec(app.world()).is_some_and(|spec| spec.id == outlander::OUTLANDER_CAVE_ID)
    });
    assert!(arrived, "the doors to the west lead to the cave");
    for _ in 0..60 {
        app.update();
    }
    let feet = {
        let kin = app.world_mut().query_filtered::<&BodyKinematics, With<PrimaryPlayer>>().single(app.world()).expect("one player");
        kin.pos.y + kin.half_extent().y
    };
    assert!((feet - 496.0).abs() < 2.0, "the player stands on the drawn floor, not at {feet}");
    let painted = (0..600).any(|_| {
        app.update();
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.world_mut().query_filtered::<(), With<PaintedMesh>>().iter(app.world()).count() > 0
    });
    assert!(painted, "the ground of the map is drawn from its tiles");
}

/// Outlander declares no HUD, so the window shows the engine's basic one: its
/// health as hearts. It has no coins, so no count of them.
#[test]
fn the_window_shows_the_hearts_of_the_basic_hud() {
    use ambition_platformer2d::platformer::gameplay_presentation::{HudFigure, HudReadouts};

    let mut app = outlander::stepped_windowed_app();
    outlander::activate_outlander(&mut app).expect("the session starts");
    for _ in 0..30 {
        app.update();
    }
    let readouts = app.world().resource::<HudReadouts>();
    let hearts = readouts.get(&"hearts".into()).expect("the health of the player");
    let Some(HudFigure::Pips { full, of, .. }) = &hearts.figure else { panic!("{hearts:?}") };
    assert!(*of > 0 && *full == *of as f32, "{hearts:?}");
    assert!(!readouts.holds("coins"));
}

/// The title screen has the name of the game. Enter plays, and Quit in the
/// pause menu comes back to it.
#[test]
fn enter_on_the_title_plays_and_quit_comes_back_to_it() {
    use ambition_platformer2d::game_shell::{ShellLauncherPresentation, ShellLauncherState};
    use ambition_platformer2d::world::rooms::sole_live_room_spec;

    let mut app = outlander::stepped_title_app();
    let on_title = |app: &App| app.world().resource::<ShellLauncherState>().active;
    let until = |app: &mut App, what: &str, done: &dyn Fn(&App) -> bool| {
        let came = (0..600).any(|_| {
            app.update();
            done(app)
        });
        assert!(came, "{what}");
    };
    until(&mut app, "the title is not shown", &on_title);
    assert_eq!(app.world().resource::<ShellLauncherPresentation>().title, "Outlander");
    for _ in 0..30 {
        app.update();
    }
    assert!(sole_live_room_spec(app.world()).is_none(), "control: no room is live at the title");

    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Enter);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::Enter);
    until(&mut app, "Enter did not start the game", &|app| {
        !on_title(app) && sole_live_room_spec(app.world()).is_some_and(|room| room.id == outlander::OUTLANDER_ROOM_ID)
    });

    app.world_mut().write_message(ShellCommand::QuitToHome);
    until(&mut app, "Quit did not come back to the title", &on_title);
}

/// A game draws its own title and has no HUD and no pause menu. The shell
/// still starts the game from the title that the game draws.
#[test]
fn a_game_replaces_the_title_and_leaves_parts_out() {
    use ambition_platformer2d::app::prelude::{GameModule, ModuleDraft, Part};
    use ambition_platformer2d::game_shell::{BasicShellUiRoot, ShellLauncherState, ShellPauseMenuPlugin};
    use ambition_platformer2d::platformer::gameplay_presentation::HudReadouts;
    use ambition_platformer2d::world::rooms::sole_live_room_spec;

    #[derive(Component)]
    struct OwnTitle;
    fn draw_own_title(mut commands: Commands, launcher: Res<ShellLauncherState>, drawn: Query<Entity, With<OwnTitle>>) {
        if launcher.active && drawn.is_empty() {
            commands.spawn((OwnTitle, Text::new("OUTLANDER")));
        }
    }
    struct OwnParts;
    impl GameModule for OwnParts {
        fn define(&self, module: &mut ModuleDraft) {
            module
                .replace(Part::Title, |app: &mut App| {
                    app.add_systems(Update, draw_own_title);
                })
                .without(Part::Hud)
                .without(Part::Pause);
        }
    }
    let count = |app: &mut App| {
        let engine = app.world_mut().query_filtered::<(), With<BasicShellUiRoot>>().iter(app.world()).count();
        (engine, app.world_mut().query_filtered::<(), With<OwnTitle>>().iter(app.world()).count())
    };

    let mut plain = outlander::stepped_title_app();
    let mut app = ambition_standard_game::standard(outlander::OutlanderModule)
        .mount(OwnParts)
        .without_gpu()
        .start_at_launcher()
        .build();
    ambition_platformer2d::app::finish_stepped_app(&mut app);
    ambition_platformer2d::app::enable_manual_stepping(&mut app);
    for _ in 0..60 {
        plain.update();
        app.update();
    }
    assert_eq!(count(&mut plain), (1, 0), "control: the engine draws the title");
    assert!(plain.is_plugin_added::<ShellPauseMenuPlugin>(), "control");
    assert_eq!(count(&mut app), (0, 1), "the game draws the title, and the engine does not");
    assert!(!app.is_plugin_added::<ShellPauseMenuPlugin>());

    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Enter);
    let started = (0..600).any(|_| {
        app.update();
        sole_live_room_spec(app.world()).is_some()
    });
    assert!(started, "Enter did not start the game from its own title");
    for _ in 0..30 {
        app.update();
    }
    assert!(app.world().get_resource::<HudReadouts>().is_none_or(HudReadouts::is_empty), "a HUD that the game left out");
}
