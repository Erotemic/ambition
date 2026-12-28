//! What a game on the engine gets when it says nothing.
//!
//! The engine has no opinion about keys. A game mounts [`StandardGame`] beside
//! its own module, and what the game states itself wins:
//!
//! ```ignore
//! fn main() { ambition_standard_game::run(CoinCave) }
//! ```

use ambition_menu_opinions::{RebindPausePage, VideoMenuOption, VideoPausePage};
use ambition_platformer2d::app::{GameDefaults, GameModule, ModuleDraft, ModuleManifest, PlatformerApp};
use ambition_platformer2d::audio::spec::{MusicRegistry, MusicTrack, SfxRegistry};
use ambition_platformer2d::platformer::gameplay_presentation::HudDeclaration;
use bevy::prelude::{App, Plugin};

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
            .hud(HudDeclaration::basic())
            .windowed_plugins((VideoPausePage(options), RebindPausePage, StandardTunePlugin));
        #[cfg(not(target_arch = "wasm32"))]
        let defaults = defaults.windowed_plugins(ambition_platformer2d::host::vsync::VsyncPlugin);
        module.defaults(defaults);
    }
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
    standard(game).run();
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
