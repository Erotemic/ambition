//! Sandbox app-builder: domain plugins, helpers, and gameplay systems shared
//! between the visible binary (`src/bin/ambition_game_bin.rs`) and headless drivers
//! (`src/headless.rs`, `src/rl_sim/mod.rs`).
//!
//! ## Plugin API (preferred)
//!
//! * [`AmbitionGameSimulationPlugin`] — all sim resources + systems; safe for
//!   headless and visible builds.
//! * [`AmbitionGamePresentationPlugin`] — input, audio, VFX, HUD, debug; visible only.
//!
//! ## Function API (lower-level)
//!
//! * [`init_sandbox_resources`] — parse + validate LDtk world, insert resources.
//! * [`add_simulation_plugins`] — register sim plugins and update schedule.
//! * [`add_presentation_plugins`] — register presentation systems.
//!
//! Use the function API when you need to inject resources between steps
//! (e.g. `StartRoomOverride`); use the plugin API otherwise.

// `pub(crate)` for `ambition_log_plugin`: the headless runner in
// `crate::headless` installs the same log plugin under `--features profile`,
// because Tracy records through a layer on the tracing subscriber.
pub(crate) mod cli;
#[cfg(all(feature = "input", not(target_arch = "wasm32")))]
mod binding_census;
mod combo_trace;
mod dev_runtime;
mod feedback;
#[cfg(feature = "render")]
mod hud;
#[cfg(not(feature = "static_content"))]
pub mod movement_defaults_watch;
pub mod hub_games;
#[cfg(all(feature = "hosted_world", not(target_arch = "wasm32")))]
pub mod hosted_launch;
mod plugins;
pub mod project;
pub mod readiness;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub mod content_check;
#[cfg(not(target_arch = "wasm32"))]
pub mod source_pairing;
mod resources;
#[cfg(feature = "render")]
mod scene_setup;
mod setup_systems;
pub mod host_pack;
pub mod shell_host;
pub mod title_screen;
mod sim_resources;
mod sim_systems;
mod startup_loading;
pub mod versus;
pub mod versus_fighters;
pub mod versus_rules;
#[cfg(feature = "render")]
pub mod visible_composition;
#[cfg(test)]
mod world_flow_fixture_tests;

#[cfg(feature = "input")]
pub use ambition_platformer2d::runtime::input::project_primary_menu_frame;
pub use ambition_platformer2d::input::MenuNavConsume;
pub use ambition_platformer2d::runtime::schedule::configure_platformer2d_simulation_phases;
pub use ambition_platformer2d::sim::{
    BossSteerSlot, Platformer2dSimulationPhase, PresentationSetupSet,
};
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub use cli::run_visible;
#[cfg(all(target_arch = "wasm32", feature = "web_platform"))]
pub use cli::run_web;
#[cfg(not(target_arch = "wasm32"))]
pub use cli::{SharedHostAcceptanceReport, SharedHostHeadlessReport, SHARED_HOST_HEADLESS_TICK_HZ};
// The shared-host runners build the visible app (with no window), so they
// are a drawing persona's.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub use cli::{
    build_visible_app, build_visible_app_with, prefetch_preparations,
    run_shared_host_acceptance_cycle, run_shared_host_headless,
    run_shared_host_headless_in_room, shared_host_startup_ticks, VisibleRenderMode,
};
pub use feedback::ProgressionResources;
#[cfg(feature = "render")]
pub use hud::update_quest_panel;
pub use plugins::{add_simulation_plugins, AmbitionGameSimulationPlugin};
#[cfg(feature = "render")]
pub use plugins::{add_presentation_plugins, AmbitionGamePresentationPlugin};
pub use ambition_content::world_preparation::{
    SeatsAMatchInsteadOfAHomeBody, StartRoomMustResolve, StartRoomOverride, StartingCharacterOverride,
};
pub use resources::init_sandbox_resources;
pub use sim_systems::apply_player_reset_input_system;
