//! What a game on the engine gets when it says nothing.
//!
//! The engine has no opinion about keys. A game mounts [`StandardGame`] beside
//! its own module, and what the game states itself wins:
//!
//! ```ignore
//! fn main() { ambition_standard_game::run("Coin Cave", CoinCave) }
//! ```

use ambition_menu_opinions::{RebindPausePage, VideoMenuOption, VideoPausePage};
use ambition_platformer2d::app::{GameDefaults, GameModule, ModuleDraft, ModuleManifest, PlatformerApp};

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
            .windowed_plugins((VideoPausePage(options), RebindPausePage));
        #[cfg(not(target_arch = "wasm32"))]
        let defaults = defaults.windowed_plugins(ambition_platformer2d::host::vsync::VsyncPlugin);
        module.defaults(defaults);
    }
}

/// `game` in a window with the title `title`, with the defaults.
pub fn standard(title: impl Into<String>, game: impl GameModule) -> PlatformerApp {
    PlatformerApp::windowed(title).mount(StandardGame).mount(game)
}

/// Run [`standard`].
pub fn run(title: impl Into<String>, game: impl GameModule) {
    standard(title, game).run();
}
