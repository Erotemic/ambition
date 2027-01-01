//! See `main.rs` for the doctrine this file encodes.

use bevy::prelude::*;
use ambition_platformer2d::app::{GameModule, ModuleDraft, PlatformerApp};

/// Start the standalone game in the page's canvas.
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn web_start() {
    console_error_panic_hook::set_once();
    let mut app = build_windowed_demo_app(RenderMode::Windowed);
    let profile = app.world()
        .resource::<ambition_platformer2d::view::GameAssetConfig>()
        .asset_profile;
    bevy::log::info!("web start: AssetProfile = {}", profile.label());
    app.run();
}

// `perf_probe` counts allocations per tracing span. Declared in the lib so
// every binary of this package gets it.
#[cfg(feature = "perf_probe")]
#[global_allocator]
static GLOBAL_ALLOCATOR: ambition_platformer2d::app::CountingAlloc<
    std::alloc::System,
> = ambition_platformer2d::app::CountingAlloc::new(std::alloc::System);

/// Assemble the demo under a standalone shell host: foundation + engine + host +
/// the Mary-O experience. Zero engine edits, zero `ambition_app`.
///
/// The shell owns entry: `initial_route = mary_o_gameplay` (direct standalone
/// entry) and `home_route = mary_o_launcher`, so `QuitToHome` returns to a
/// Mary-O-only launcher and a relaunch rebuilds a fresh, scope-clean session. The
/// SAME [`MaryOExperiencePlugin`](ambition_demo_mary_o::MaryOExperiencePlugin) powers
/// direct entry and launcher relaunch.
pub fn build_demo_app() -> App {
    build_demo_app_with_home(ambition_demo_mary_o::MARY_O_LAUNCHER_ROUTE)
}

/// The same standalone host with an explicitly named home route — exposed so a
/// lifecycle test can build a SECOND host from the identical provider and prove
/// `QuitToHome` resolves relative to whichever home this host declared.
pub fn build_demo_app_with_home(home_route: &str) -> App {
    build_demo_app_on(App::new(), home_route)
}

/// The demo with its characters' published body rigs admitted
/// (`BodyRigAdmission`): the articulated-rig trial. The shipped demo does not
/// admit them.
pub fn build_demo_app_with_body_rigs() -> App {
    let mut app = App::new();
    app.insert_resource(ambition_platformer2d::actor::BodyRigAdmission::ADMIT);
    build_demo_app_on(app, ambition_demo_mary_o::MARY_O_LAUNCHER_ROUTE)
}

/// The demo with these `.wasm` module files loaded: each file's modules
/// replace the linked modules of the same key (`ExtensionModuleFiles`). The
/// developer road is the variable `AMBITION_EXTENSION_MODULES`; this is the
/// same road for a test, which must not set a process variable.
pub fn build_demo_app_loading(files: Vec<std::path::PathBuf>) -> App {
    let mut app = App::new();
    app.insert_resource(ambition_platformer2d::extension::ExtensionModuleFiles(files));
    build_demo_app_on(app, ambition_demo_mary_o::MARY_O_LAUNCHER_ROUTE)
}

struct MaryO<'a> {
    home: &'a str,
    #[cfg(feature = "visible")]
    entry: Option<&'a str>,
}

impl GameModule for MaryO<'_> {
    fn define(&self, module: &mut ModuleDraft) {
        use ambition_demo_mary_o::{MaryOExperiencePlugin, MARY_O_EXPERIENCE, MARY_O_GAMEPLAY_ROUTE};
        module.experience(MARY_O_EXPERIENCE)
            .launcher_route(self.home)
            .gameplay_route(MARY_O_GAMEPLAY_ROUTE)
            .content_pack(&ambition_demo_mary_o::pack::PACK)
            .capability(ambition_input_opinions::install)
            .capability(ambition_platformer2d::scripted_input::install_autoplay_from_env)
            .capability(MaryOExperiencePlugin);
        #[cfg(feature = "visible")]
        if let Some(entry) = self.entry {
            // The asset catalog needs the theme before the session starts.
            let generation = ambition_demo_mary_o::pack::PACK.prepared();
            let rules = ambition_demo_mary_o::rules::mary_o_rules_of(generation);
            let room = ambition_demo_mary_o::provider::mary_o_session_world_entering(&rules, entry);
            module.room(room.room_set.activation_spec().metadata.clone());
        }
    }
}

fn build_demo_app_on(mut app: App, home_route: &str) -> App {
    PlatformerApp::headless()
        .profile(ENGINE_PROFILE)
        .mount(MaryO {
            home: home_route,
            #[cfg(feature = "visible")]
            entry: None,
        })
        .install_into(&mut app)
        .expect("Mary-O needs a valid level platformer composition");
    app
}

/// Build the same game with presentation. The display mode selects the GPU and window.
#[cfg(feature = "visible")]
pub fn build_windowed_demo_app(render: RenderMode) -> App {
    build_windowed_demo_app_entering(
        render,
        ambition_demo_mary_o::MARY_O_LAUNCHER_ROUTE,
        ambition_demo_mary_o::LEVEL_1_1_ROOM_ID,
    )
}

/// The windowed host with an explicitly named home route AND entry room — the
/// sibling of [`build_demo_app_with_home`], and the reason it exists is the same.
///
/// There was no way to look at 1-2 at all, which is why three open observations about it could only
/// be argued.
///
/// the entry room is answered ONCE here, and the asset bind room is read off the same
/// session world rather than off `mary_o_session_world()`.
#[cfg(feature = "visible")]
pub fn build_windowed_demo_app_entering(
    render: RenderMode,
    home_route: &str,
    entry_room: &str,
) -> App {
    let mut app = App::new();
    app.insert_resource(ambition_demo_mary_o::provider::MaryOEntryRoom(entry_room.to_owned()));
    let builder = PlatformerApp::windowed("Super Mary-O — 1-1");
    let builder = match render {
        RenderMode::Windowed => builder,
        RenderMode::Headless => builder.without_gpu(),
        RenderMode::OffscreenGpu => builder.offscreen(),
    };
    builder.profile(ENGINE_PROFILE)
        .mount(MaryO { home: home_route, entry: Some(entry_room) })
        .install_into(&mut app)
        .expect("Mary-O needs a valid level platformer composition");
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(ambition_platformer2d::windowed_host::VsyncPlugin);
    ambition_menu_opinions::install_standalone(
        &mut app,
        matches!(render, RenderMode::Windowed).then_some("mary_o"),
        cfg!(feature = "desktop"),
    );
    #[cfg(feature = "web")]
    app.add_plugins(ambition_platformer2d::windowed_host::TouchControlsPlugin);
    if render == RenderMode::Headless {
        ambition_platformer2d::app::finish_stepped_app(&mut app);
    }
    app
}

/// Whether [`build_windowed_demo_app`] opens a window and creates a GPU device.
#[cfg(feature = "visible")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    /// A real window and a real backend. What `cargo run --features visible` wants.
    Windowed,
    /// The render graph, no backend, no window. What CI wants.
    Headless,
    /// No window and a REAL backend — the mode that can produce pixels
    /// without a display.
    ///
    /// `Headless` cannot be used for this: it sets `backends: None`, so there is no RenderApp
    /// and nothing to read a texture out of.
    ///
    /// Everything a window would have given us stays: `CorePipelinePlugin`, the
    /// gizmo pass, the real wgpu backend. Only `winit` and the window itself go.
    OffscreenGpu,
}
// Gated exactly as `RenderMode` is: the enum lives behind `visible`, so an impl
// mentioning it outside the gate is a compile error in the no-warnings job.
/// The engine this game runs on: the `level-platformer` profile, which leaves
/// out dialogue, named boss encounters and held use. Her one boss, the Void
/// Lizard, is an enemy body with a brain, and her spark is her moveset's
/// ranged verb.
/// Both host builders in this file use it, and they admit the game's pack
/// against what the profile installs: a pack that needs an omitted capability
/// is a composition fault, refused before the first frame.
pub const ENGINE_PROFILE: ambition_platformer2d::app::profile::EngineProfile =
    ambition_platformer2d::app::profile::LEVEL_PLATFORMER;
