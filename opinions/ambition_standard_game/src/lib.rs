//! What a game on the engine gets when it says nothing.
//!
//! The engine has no opinion about keys. A game mounts [`StandardGame`] beside
//! its own module, and what the game states itself wins:
//!
//! ```ignore
//! fn main() { ambition_standard_game::run(CoinCave) }
//! ```

use ambition_menu_opinions::{RebindPausePage, VideoMenuOption, VideoPausePage};
use ambition_platformer2d::asset_manager::content_library::EmbeddedLibrary;
use ambition_platformer2d::libraries::DefaultLibrary;
use ambition_platformer2d::app::{GameDefaults, GameModule, ModuleDraft, ModuleManifest, PlatformerApp};
use ambition_platformer2d::audio::spec::{MusicRegistry, MusicTrack, SfxRegistry};
use ambition_platformer2d::platformer::gameplay_presentation::HudDeclaration;
use bevy::prelude::{App, Plugin};

#[cfg(feature = "dev")]
mod developer;

/// The defaults, as a module with no experience of its own. The order of the
/// mounts does not matter.
pub struct StandardGame;

impl GameModule for StandardGame {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::new("ambition_standard_game")
    }

    fn define(&self, module: &mut ModuleDraft) {
        let options = vec![
            VideoMenuOption::ViewShape,
            #[cfg(not(target_arch = "wasm32"))]
            VideoMenuOption::Vsync,
        ];
        let defaults = GameDefaults::default()
            .controls(ambition_input_opinions::defaults())
            .sounds(sounds())
            .music(music())
            .library(library())
            .room_theme("starter")
            .character_sheet(HERO_SHEET)
            .hud(HudDeclaration::basic())
            .windowed_plugins((VideoPausePage(options), RebindPausePage, StandardTunePlugin));
        #[cfg(not(target_arch = "wasm32"))]
        let defaults = defaults.windowed_plugins(ambition_platformer2d::host::vsync::VsyncPlugin);
        #[cfg(feature = "dev")]
        let defaults = defaults.windowed_plugins(ambition_dev_ui::DevToolsPlugin);
        module.defaults(defaults);
    }
}

/// The sheet of a character that names none: a plain traveller.
pub const HERO_SHEET: &str = "content://ambition_starter/sprites/full/starter_hero_spritesheet.ron";

/// The library `ambition_starter`: the hero, the theme `starter`, a coin, a
/// heart, a chest, a switch, a door, a platform and two fonts. The feature
/// `static_content` puts it in the program.
pub fn library() -> DefaultLibrary {
    #[cfg(feature = "static_content")]
    const EMBEDDED: Option<&[&EmbeddedLibrary]> = Some(&[&embedded::EMBEDDED]);
    #[cfg(not(feature = "static_content"))]
    const EMBEDDED: Option<&[&EmbeddedLibrary]> = None;
    DefaultLibrary { manifest: concat!(env!("CARGO_MANIFEST_DIR"), "/library/library.json").into(), embedded: EMBEDDED }
}

#[cfg(feature = "static_content")]
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_library.rs"));
}

/// The standard sounds, as text: `sounds.ron`.
pub fn sounds() -> SfxRegistry {
    ron::from_str(include_str!("sounds.ron")).expect("the standard sounds are a sound registry")
}

/// The one standard track: `standard.tune.ron`, notes that the engine plays.
pub fn music() -> MusicRegistry {
    let id = "standard.tune".to_string();
    MusicRegistry {
        default_track: id.clone(),
        tracks: vec![MusicTrack {
            id,
            display_name: "Standard tune".to_string(),
            asset_path: Some("embedded://ambition_standard_game/standard.tune.ron".to_string()),
            one_shot: false,
            score: None,
        }],
    }
}

/// Puts the file of the standard tune in the program.
struct StandardTunePlugin;

impl Plugin for StandardTunePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "standard.tune.ron");
    }
}

/// `game` in a window, with the defaults.
pub fn standard(game: impl GameModule) -> PlatformerApp {
    PlatformerApp::for_game().mount(StandardGame).mount(game)
}

/// Run [`standard`].
pub fn run(game: impl GameModule) {
    run_configured(standard(game));
}

/// Run a game after the caller sets its profile and adds modules.
pub fn run_configured(game: PlatformerApp) {
    #[cfg(feature = "dev")]
    if let Err(problem) = developer::run(game, std::env::args().skip(1)) {
        eprintln!("{problem}");
        std::process::exit(1);
    }
    #[cfg(not(feature = "dev"))]
    game.run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_sounds_and_the_tune_are_playable() {
        sounds().validate().unwrap();
        music().validate().unwrap();
        let tune = ambition_platformer2d::audio::tune::Tune::from_ron(include_str!("standard.tune.ron")).unwrap();
        let seconds = tune.render(22_050).unwrap().sound.frames.len() as f32 / 22_050.0;
        assert!((seconds - 32.0 * 60.0 / 84.0).abs() < 0.01, "the loop is {seconds} s");
    }
}
