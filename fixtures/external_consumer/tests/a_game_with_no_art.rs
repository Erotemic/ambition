//! A game that names no theme and no sheet: what `StandardGame` gives it, and
//! that it starts also when nobody has made those pictures.

#![cfg(feature = "visible")]

use ambition_platformer2d::app::{finish_stepped_app, enable_manual_stepping, GameDefaults, GameModule, ModuleDraft, PlatformerApp};
use ambition_platformer2d::libraries::DefaultLibrary;
use ambition_platformer2d::world::rooms::sole_live_room_spec;
use bevy::prelude::App;
use outlander::first_game::{first_game, FirstGame, HERO, MEADOW};

fn played(game: PlatformerApp) -> App {
    let mut app = game.without_gpu().build();
    finish_stepped_app(&mut app);
    enable_manual_stepping(&mut app);
    outlander::activate_room(&mut app, MEADOW).unwrap();
    for _ in 0..60 {
        app.update();
    }
    app
}

fn sheet(app: &App) -> String {
    use ambition_platformer2d::character::CharacterCatalog;
    app.world().resource::<CharacterCatalog>().get(HERO).unwrap().manifest.clone()
}

#[test]
fn a_game_that_names_nothing_has_the_standard_theme_and_hero() {
    let app = played(first_game());
    let room = sole_live_room_spec(app.world()).unwrap();
    assert_eq!(room.metadata.visual_profile.parallax_theme.as_deref(), Some("starter"));
    assert_eq!(sheet(&app), ambition_standard_game::HERO_SHEET);
    let rooms = ambition_platformer2d::world::rooms::sole_live_room_spec(app.world()).unwrap();
    assert_eq!(rooms.id, MEADOW);
}

/// The standard defaults, with the library before anybody made its pictures.
struct Unmade(std::path::PathBuf);

impl GameModule for Unmade {
    fn define(&self, module: &mut ModuleDraft) {
        module.defaults(
            GameDefaults::default()
                .controls(Default::default())
                .sounds(ambition_standard_game::sounds())
                .music(ambition_standard_game::music())
                .library(DefaultLibrary { manifest: self.0.clone(), embedded: None })
                .room_theme("starter")
                .character_sheet(ambition_standard_game::HERO_SHEET),
        );
    }
}

/// The hero falls to the ground and stays on it: the game plays.
fn plays_with(manifest: std::path::PathBuf) {
    let mut app = played(PlatformerApp::for_game().mount(Unmade(manifest)).mount(FirstGame));
    let world = app.world_mut();
    let mut hero = world.query_filtered::<&ambition_platformer2d::actor::BodyKinematics, bevy::prelude::With<ambition_platformer2d::actor::PrimaryPlayer>>();
    let pos = hero.single(world).unwrap().pos;
    assert!((380.0..440.0).contains(&pos.y), "the hero is at {pos}");
}

#[test]
fn a_game_plays_before_anybody_made_the_standard_pictures() {
    let source = ambition_standard_game::library().manifest;
    let folder = std::env::temp_dir().join(format!("starter_unmade_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("authored/runtime/data")).unwrap();
    for file in ["library.json", "authored/catalog.json", "authored/runtime/data/room_themes.json"] {
        std::fs::copy(source.with_file_name(file), folder.join(file)).unwrap();
    }
    plays_with(folder.join("library.json"));
    // A program on a computer that has no checkout.
    plays_with(folder.join("nowhere/library.json"));
}

/// The first game states no HUD, so the window shows the engine's basic one:
/// its health as hearts. It has no coins, so no count of them.
#[test]
fn a_game_that_states_no_hud_shows_its_health_as_hearts() {
    use ambition_platformer2d::platformer::gameplay_presentation::{HudFigure, HudReadouts};

    let app = played(first_game());
    let readouts = app.world().resource::<HudReadouts>();
    let hearts = readouts.get(&"hearts".into()).expect("the health of the player");
    let Some(HudFigure::Pips { full, of, .. }) = &hearts.figure else { panic!("{hearts:?}") };
    assert!(*of > 0 && *full == *of as f32, "{hearts:?}");
    assert!(!readouts.holds("coins"));
}
