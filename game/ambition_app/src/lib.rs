//! Ambition app shell (Stage 20 / A3 bisection).
//!
//! The COMPOSITION layer: Bevy app assembly (`app/`), platform/host glue
//! (`host/`), app-level dev overlays (`dev/`), the game-side menu host stack
//! (`menu/`), the headless driver (`headless`), and the RL stepping API
//! (`rl_sim`, feature-gated). Sits on top of the machinery lib
//! (`ambition_platformer2d::actors`) and the named-content crate (`ambition_content`); this is
//! the only crate allowed to name both.
//!
//! Binaries: `ambition_game_bin`, `headless`, `rl_random_walker`, `rl_smoke`,
//! and `trace_replay` (rl_sim feature for the stepping drivers).

// A simulation-only build (`rl_sim` without `visible`, the tools' `sim`
// family) still compiles the menu and debug-overlay modules whose systems only
// a visible app installs; their helpers are unused there, not dead.
#![cfg_attr(not(feature = "visible"), allow(dead_code, unused_imports))]

// Process-wide allocator, declared in the LIB so it covers every entry point that links it: the
// desktop bin, the headless drivers, AND the Android shared library that `build_for_android.sh`
// asks for (a bin-local declaration never reaches
// the shared library). Opt out by building without `mimalloc_alloc`.
#[cfg(all(feature = "mimalloc_alloc", not(feature = "perf_probe"), not(target_arch = "wasm32")))]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

// `perf_probe` counts allocations per span around the same allocator.
#[cfg(all(feature = "perf_probe", feature = "mimalloc_alloc", not(target_arch = "wasm32")))]
#[global_allocator]
static GLOBAL_ALLOCATOR: ambition_platformer2d::dev_tools::perf_probe::CountingAlloc<
    mimalloc::MiMalloc,
> = ambition_platformer2d::dev_tools::perf_probe::CountingAlloc::new(mimalloc::MiMalloc);
#[cfg(all(feature = "perf_probe", not(feature = "mimalloc_alloc")))]
#[global_allocator]
static GLOBAL_ALLOCATOR: ambition_platformer2d::dev_tools::perf_probe::CountingAlloc<
    std::alloc::System,
> = ambition_platformer2d::dev_tools::perf_probe::CountingAlloc::new(std::alloc::System);

/// The LDtk nouns THIS composition understands.
///
/// one place, because it is a composition decision. The world this app loads is Ambition's, and
/// its provider prepares it, so the provider states the vocabulary.
pub fn composed_ldtk_vocabulary() -> ambition_platformer2d::ldtk_map::LdtkVocabulary {
    ambition_content::world_preparation::ldtk_vocabulary()
}

pub mod app;
pub use ambition_dev_ui as dev;
#[cfg(test)]
mod dev_tests;
pub mod headless;
pub mod host;
pub mod menu;
pub mod operation_reference;
#[cfg(feature = "rl_sim")]
pub mod rl_sim;

pub use headless::{run_headless, HeadlessReport};
#[cfg(feature = "rl_sim")]
pub use rl_sim::{
    AgentAction, AgentObservation, AmbitionSim, Lcg, Platformer2dSimHarness,
    Platformer2dSimHarnessOptions, RandomWalkPolicy, RandomWalkTuning, TimestepMode,
};

/// Android shared-library entry point.
///
/// Desktop builds enter through `src/bin/ambition_game_bin.rs`, but the Android Gradle project
/// packages this crate as a shared library. GameActivity / android-activity expects the library to
/// export `android_main`; Bevy's `#[bevy_main]` macro generates that boilerplate and registers the
/// Android app handle for `bevy_winit` before calling into our normal visible app builder.
#[cfg(target_os = "android")]
#[bevy::prelude::bevy_main]
fn main() {
    adopt_launch_env();
    app::run_visible();
}

/// An APK has no environment. `scripts/measure/profile_android.sh --launch-env` gives
/// ONE launch one: `KEY=VALUE` lines in `launch_env` in the app's external
/// files directory, set here as this process's environment, before the app
/// reads any of it, and the file deleted. So a profile launch plays itself
/// (`AMBITION_AUTOPLAY`, `AMBITION_BOOT_ROUTE`) and the next launch from the
/// icon is the plain game, with or without the cable.
#[cfg(target_os = "android")]
fn adopt_launch_env() {
    let Some(dir) = bevy::android::ANDROID_APP.get().and_then(|app| app.external_data_path()) else {
        return;
    };
    let path = dir.join("launch_env");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let _ = std::fs::remove_file(&path);
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        // Before the app is built: nothing else reads the environment yet.
        std::env::set_var(key.trim(), value.trim());
    }
}

/// Browser (`wasm32-unknown-unknown`) entry point. The analog of the Android
/// shim above: the platform supplies the entry-point convention, and we hand
/// off to the browser-flavored Bevy app builder.
#[cfg(all(target_arch = "wasm32", feature = "web_platform"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn web_start() {
    // Forward panics to `console.error` instead of the default `abort`
    // so a first-pass crash is debuggable from devtools without a
    // separate wasm symbol pass. Cheap; `set_once` is idempotent.
    console_error_panic_hook::set_once();
    app::run_web();
}
