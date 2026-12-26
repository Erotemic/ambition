//! Ambition app plugin composition.

use ambition_platformer2d::combat::feel::FeelTuning;
use ambition_platformer2d::dev_tools::dev_tools::{
    DeveloperTools, EditableAbilitySet, EditableMovementTuning, EditablePlayerStats,
    MovementProfile, PlayerBodyProfile,
};
#[cfg(feature = "render")]
use ambition_platformer2d::inventory_ui;
use ambition_platformer2d::platformer::schedule::{
    Platformer2dSimulationPhase, PresentationSetupSet, SimScheduleExt,
};
// The rest of `fx` moved to `HostVfxPresentationPlugin` (see
// `install_projectile_and_vfx_systems`); the blink preview ring is the one
// pass still registered here, and only under the `input` persona.
#[cfg(all(feature = "input", feature = "render"))]
use ambition_platformer2d::render::fx;
#[cfg(feature = "render")]
use ambition_platformer2d::render::rendering::{sync_visuals, ViewCameraSet};
#[cfg(feature = "render")]
use ambition_platformer2d::render::ui_fonts;
use bevy::prelude::*;

#[cfg(feature = "render")]
use crate::dev::debug_overlay;
use crate::host::windowing;

use super::dev_runtime::{
    handle_debug_hotkeys, handle_ldtk_hot_reload, restart_local_ggrs_after_hot_reload,
};
#[cfg(feature = "render")]
use super::hud::{update_hud, update_quest_panel};
use super::resources::init_sandbox_resources;
#[cfg(feature = "render")]
use super::setup_systems::{
    reload_visual_quality_assets_on_scale_change, setup_host_presentation_system,
};
use super::sim_systems::apply_player_reset_input_system;
use ambition_platformer2d::platformer::schedule::GameplayGated;

/// Register core simulation plugins, message types, and the gameplay
/// schedule. Headless and visible both call this.
///
/// The body is split into per-set helpers below so each section is short
/// enough to read in one screen and stays under Bevy's 20-system tuple
/// arity limit. New simulation systems should go into the matching
/// `register_*_systems` helper rather than back into this orchestrator.
pub fn add_simulation_plugins(app: &mut App) {
    ambition_input_opinions::install(app);
    app.add_message::<ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction>();
    // AmbitionPhysicsPlugin (Avian2D) is intentionally NOT here. Per ADR 0007 Avian is
    // secondary physics for debris/ragdoll visuals; the player controller is custom via parry2d
    // in ambition_platformer2d::engine_core. Avian's collider backend needs `SceneSpawner`
    // (from ScenePlugin in DefaultPlugins), which headless doesn't have.

    // Room transitions are load transactions in both direct-entry and shell
    // hosts. Install the contributor-neutral coordinator at the simulation
    // boundary; shell composition later adds only its route adapter and
    // presentation. The plugin is idempotent, so this needs no order guard.
    app.add_plugins(ambition_platformer2d::load::AmbitionLoadPlugin);
    // `RoomTransitionLoadState` / `RoomTransitionContentEpoch` are the engine's
    // now — `RoomTransitionComposerPlugin` owns them.

    // The canonical simulation-phase sets + engine resources now live in
    // `ambition_platformer2d::runtime::Platformer2dSimulationFoundationPlugin` (first in the engine group below).
    // Host configuration overrides are consumed before simulation plugins
    // build. Live gameplay-world values are already components on the exact
    // direct/session root; no canonical world value is initialized as a resource.

    // The construction-time host must be chosen before the first content/sim
    // plugin. Missing means the lightweight render-frame host.
    let simulation_host = app
        .world()
        .get_resource::<ambition_platformer2d::runtime::SimulationHost>()
        .copied()
        .unwrap_or_default();

    // A semantic rollback host does not itself name a concrete Bevy schedule.
    // Install the selected backend BEFORE any content/simulation plugin can ask
    // `app.sim_schedule()` where to register. The generic engine group below
    // then verifies `RollbackHostReady` and assembles against the schedule the
    // backend selected.
    if simulation_host.is_rollback() {
        app.add_plugins(ambition_platformer2d::rollback::AmbitionRollbackPlugin);
    }

    app.add_plugins(super::sim_resources::AmbitionGameSimulationSetupPlugin);

    // Ambition's content, dialogue, rollback rows and looks are installed by
    // its provider (`AmbitionExperiencePlugin`), which the shell host adds.
    // A saved movement-defaults edit is played by a running development build.
    #[cfg(not(feature = "static_content"))]
    super::movement_defaults_watch::register(app);
    // A saved sprite sheet edit is played by a running development build: a
    // page image at once, a sheet manifest from the next session.
    #[cfg(not(feature = "static_content"))]
    app.add_plugins(ambition_platformer2d::content::sprite_reload::SpriteSheetReloadPlugin::default());

    // Yarn dialogue stack: compile `.yarn`, bridge runner events into sandbox
    // state, and register the commands / functions / markup used by content.
    #[cfg(feature = "ui")]
    {
        app.add_plugins(ambition_platformer2d::conversation::dialog::YarnBridgePlugin);
        app.add_plugins(ambition_platformer2d::conversation::dialog::YarnBindingsPlugin);
    }

    // The content-free engine SIMULATION plugins (E5): the SAME
    // `PlatformerEnginePlugins` group a demo app builds on — the sandbox sets
    // + engine resources, the sim schedule, the universal brain, gravity,
    // traversal abilities, item pickups, encounters/cutscenes, feature
    // collection/interaction/effects/view-sync, room reset, traces,
    // affordances, and the combat-phase chain. Ordering is set-based, so
    // group membership does not change the resolved schedule.
    //
    // Portals are left out when no game this hub installs uses them; the
    // host's and the renderer's portal halves follow the simulation.
    let mut engine = ambition_platformer2d::engine::PlatformerEnginePlugins::new(simulation_host);
    let portals = ambition_platformer2d::platformer::capability::Capability::Portals;
    if !super::hub_games::selection_uses(portals) {
        engine = engine.without(portals);
    }
    app.add_plugins(engine);

    // This is the composition statement that replaced it; it must come after the group, which is
    // what sets `SimulationHost` for the rollback registrar. The spine indexes
    // what `bevy_ecs_ldtk` spawns, which only a render app does, so a
    // simulation-only build has none (CB4).
    #[cfg(feature = "ldtk_runtime")]
    app.add_plugins(ambition_platformer2d::runtime::LdtkWorldPlugin);

    // The rules of Ambition's own rooms (death replay, heavy hits, landing
    // lag) are content: `AmbitionContentPlugin` declares them from the pack's
    // `room_rules` source, and a reload restates them.

    // App-LOCAL residue the E5 step-5 carve deliberately left behind. The
    // engine group above registers the shared per-frame wiring (player input
    // chain, brains, possession, room-transition detect/reset, portal
    // schedule, progression); these systems wrap app-only concerns
    // (`reset_sandbox`, `load_room` + render spawns) and pin themselves into
    // the documented ordering SLOTS between engine systems (see
    // `ambition_platformer2d::runtime::PlayerSchedulePlugin` /
    // `RoomTransitionSchedulePlugin` module docs).
    register_app_local_sim_systems(app);

    // A script and the content it uses reload as one candidate.
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(super::source_pairing::SourcePairingPlugin);

    // All construction/snapshot registries are now installed. Publish the
    // direct-entry session root from the same immutable prepared-content path
    // used by shell activation.
    // PROBE-K2B-EDIT2: deleted
}

fn register_app_local_sim_systems(app: &mut App) {
    let sim = app.sim_schedule();
    // ── The PlayerInput gap: Ambition's reset-INPUT consumer ──────────────
    //
    // It stays app-side because the button binding is Ambition's; the reset it performs is the
    // engine's `reset_sandbox`.
    app.add_systems(
        sim,
        apply_player_reset_input_system
            .in_set(GameplayGated)
            .in_set(Platformer2dSimulationPhase::PlayerInput)
            // It spends `reset_pressed`; the recorder keeps the admitted press.
            .after(ambition_platformer2d::runtime::AdmittedSeatInput)
            .before(ambition_platformer2d::actors::control::InputTimersAdvanced)
            .before(ambition_platformer2d::runtime::RoomReplayAdmission),
    );

    app.add_systems(
        sim,
        super::combo_trace::record_combo_trace.in_set(GameplayGated).in_set(
            ambition_platformer2d::platformer::schedule::PlayerSimulationSet::PostPossession,
        ),
    );
    app.add_observer(super::combo_trace::restart_combo_trace);
}

/// Register presentation-side plugins (input, dialogue, inspector, audio
/// and VFX subscribers, HUD, debug overlays). Visible binary only.
#[cfg(feature = "render")]
pub fn add_presentation_plugins(app: &mut App) {
    // Generic load presentation is a presentation-tier service, not a shell
    // service. Install it for direct entry, shell-hosted play, and no-window
    // presentation harnesses alike; the shell contributes only its adapter.
    if !app.is_plugin_added::<ambition_platformer2d::load_presentation::AmbitionLoadPresentationPlugin>() {
        app.add_plugins(ambition_platformer2d::load_presentation::MinimalLoadPresentationPlugins);
    }
    app.add_plugins(ambition_platformer2d::world_flow::RoomLoadingPresentationPlugin);
    // The windowed-host face (E5 step 5): leafwing input bindings + the
    // camera follow/shake cluster (+ portal camera continuity). The SAME
    // group a windowed demo adds; the app-local presentation below layers
    // Ambition's HUD/menu/dev stack on top.
    app.add_plugins(ambition_platformer2d::host::PlatformerHostPlugins);
    install_presentation_resources_and_subplugins(app);
    app.add_plugins((
        ambition_platformer2d::persistence::PersistenceSchedulePlugin,
        ambition_platformer2d::dev_tools::DeveloperPersistenceSchedulePlugin,
    ));
    install_menu_setup_and_hotkeys(app);
    app.add_plugins(ambition_platformer2d::render::rendering::PresentationVisualAnimationPlugin);
    install_camera_and_debug_overlay_systems(app);
    app.add_plugins(ambition_platformer2d::render::rendering::ActorNameplatePresentationPlugin);
    install_fx_and_hud_systems(app);
    install_misc_visual_sync_systems(app);
    app.add_plugins(ambition_platformer2d::render::rendering::PlayerVisualSchedulePlugin);
    install_projectile_and_vfx_systems(app);
    // The presentation half of the profiling census: cameras and their roles,
    // offscreen targets, portal capture rigs, the draw population, and Bevy's
    // render-pass diagnostics. Same gate and same clock as the sim half added
    // by `AmbitionGameSimulationSetupPlugin`.
    app.add_plugins(ambition_platformer2d::render::runtime_census::PresentationCensusPlugin);
    // The render-world stamp of the image stage ledger (`[image-gpu]` lines);
    // a no-op without a render world.
    app.add_plugins(ambition_platformer2d::render::asset_census::ImageStagePlugin);
    // What the room on screen has still to draw, which each cover waits on.
    app.add_plugins(ambition_platformer2d::render::rendering::presentation_settling::PresentationSettlingPlugin);
    // How a room change looks (the engine's default: a fade to black).
    // The note highway over the final boss's stage.
    #[cfg(feature = "card_view")]
    app.add_plugins(ambition_rhythm::final_boss::FinalBossHighwayPlugin);
    // The notes of a move that a player plays along with.
    #[cfg(feature = "card_view")]
    app.add_plugins(ambition_riff_track::RiffPlugin);
}

/// Visible-side resources, registered types, and presentation child
/// plugins (input, audio, dev_tools, ui, mobile touch, FPS overlay, font
/// loader). Ambition's provider installs its physics debris.
#[cfg(feature = "render")]
fn install_presentation_resources_and_subplugins(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(0.020, 0.024, 0.035)))
        .insert_resource(windowing::DisplayModeState::default())
        .register_type::<DeveloperTools>()
        .register_type::<PlayerBodyProfile>()
        .register_type::<MovementProfile>()
        .register_type::<EditableAbilitySet>()
        .register_type::<EditableMovementTuning>()
        .register_type::<EditablePlayerStats>()
        .register_type::<FeelTuning>()
        .register_type::<ambition_platformer2d::portal::PortalConvention>()
        .register_type::<ambition_platformer2d::portal::PortalTuning>();

    #[cfg(feature = "portal_render")]
    app.register_type::<ambition_platformer2d::portal_presentation::PortalVisualEffect>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalEffectSelection>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalCameraTransitMode>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalCameraContinuitySelection>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalCameraContinuityConfig>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalCameraContinuityState>()
        .register_type::<ambition_platformer2d::portal_presentation::PortalViewConeConfig>();

    app.add_plugins(crate::host::platform::PlatformPlugin);
    app.add_plugins(ambition_platformer2d::render::screen_effects::ScreenEffectsPlugin);
    app.add_plugins(ambition_platformer2d::render::held_frame::HeldFramePlugin);
    // Loads baked `*_spritesheet.ron` manifests for runtime sheet metadata.
    app.add_plugins(ambition_platformer2d::sprite_sheet::SpriteContentPlugin);
    app.add_plugins(crate::dev::DevToolsPlugin);
    // No UI-widget-framework plugin is installed here, and there is no `add_ui_plugins` to
    // call. This app's UI is plain Bevy UI plus the typography Ambition owns (`MenuFont`, and
    // menu text sizes authored as `FontSize::Vh`). See the note on the `ui` feature in
    // `Cargo.toml` for what that feature still buys. Input bindings/bridge live in
    // `ambition_platformer2d::host::HostInputBindingsPlugin` (E5 step 5). The engine owns it
    // now: `sync_primary_recipe_from_settings` + `ambition_input::rebuild_maps_from_recipes` in
    // the host input pipeline (`InputSet::Collect`), for every seat in every composition.
    add_audio_plugins(app);
    add_mobile_touch_plugin(app);
    // V-sync: the Video setting → the primary window's present mode. Not
    // feature-gated — it is one system that does nothing without a window.
    app.add_plugins(ambition_platformer2d::host::vsync::VsyncPlugin);
    // The per-frame GPU upload budget, the one pacing authority for asset
    // arrival: on while gameplay is visible, lifted under a loading cover.
    crate::host::render_asset_budget::install_render_asset_budget(app);

    // the PLUGIN, not the bare system: `load_ui_fonts` is engine code, and registering it here
    // alone left every non-app composition with no `UiFonts` and a vacuous
    // `.after(UiFontsLoaded)`.
    ui_fonts::UiFontsPlugin::ensure_installed(app);
    // They were apart, and the half that MOVES was registered here alone — so every other
    // composition held a `ResolvedVisualQuality` that never left its default. and the OWNER, for
    // the same reason as `UiFontsPlugin` above: this function registers systems that take
    // `Res<ResolvedVisualQuality>`, and the plugin that installs it was reached only along the
    // shipped host's path (`SessionRoomVisualsPlugin`). `capture_scene` composes this function
    // WITHOUT that path, so it panicked on a missing resource before drawing a frame. Idempotent by
    // construction (`is_unique() -> false` plus a marker), so saying it here costs the host
    // nothing.
    app.add_plugins(ambition_platformer2d::render::quality::VisualQualityPlugin);
    ambition_platformer2d::game_assets::install_effect_sheet_convergence(app);
    app.add_systems(
        Update,
        (
            // Before demand and the transition contributor: a quality change
            // replaces the entity and boss handles a pending
            // transition re-demands, and a re-demand that ran first would
            // prove the old ones (A7).
            reload_visual_quality_assets_on_scale_change
                .after(ambition_platformer2d::render::quality::VisualQualitySet)
                .before(ambition_platformer2d::world_flow::RoomArtReadinessSet)
                .before(ambition_platformer2d::game_assets::PropSheetDemandSet),
            // Its own early return, as a condition: the handles move only with the assets.
            ambition_platformer2d::render::rendering::refresh_entity_sprite_handles_on_game_assets_change.run_if(
                resource_exists_and_changed::<ambition_platformer2d::sprite_sheet::game_assets::GameAssets>,
            ),
        )
            .chain()
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
    // Prop sheets decode on demand, for the rooms the session can show soon:
    // the host's boot loads none (`setup_host_presentation_system`).
    app.add_systems(
        Update,
        ambition_platformer2d::game_assets::load_the_prop_sheets_in_reach
            .in_set(ambition_platformer2d::game_assets::PropSheetDemandSet)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
    // `sync_portal_quality_budget` left this file, for exactly
    // the reason the note above gives for its sibling: it REQUIRES
    // `Res<ResolvedVisualQuality>`, which `VisualQualityPlugin` owns, and being
    // registered apart from it panicked every other composition that installs the
    // render presentation — `capture_scene` among them.
}

/// Pause menu, inventory, map menu, presentation startup, dev/dialog
/// hotkeys.
#[cfg(feature = "render")]
fn install_menu_setup_and_hotkeys(app: &mut App) {
    // An open inventory OWNS the seat's input, declared rather than derived:
    // every site that wanted this fact used to spell it `Paused &&
    // inventory.visible`, which is the `GameMode` derivation the participant
    // layer's own header forbids — and which said nothing at all in a
    // composition that never registers `GameMode`.
    app.add_plugins(inventory_ui::InventoryInputContextPlugin);
    // A save is not presentation; it belongs to every composition that simulates a world.
    // `ambition_platformer2d_runtime::durable_save_horizon::DurableSaveHorizonPlugin` owns it now,
    // beside the checkpoint horizon it serializes.
    // ⭐ THE MAP MENU'S THREE SYSTEMS, IN ONE CALL. They used to be three separate
    // `add_systems` registrations here, naming three private functions inside
    // `ambition_menu`. The crate owns their ordering now; this composition still
    // decides that it wants them at all, which is what keeps a host without a
    // keyboard from being handed a keyboard system.
    ambition_platformer2d::menu::map::install_map_menu_systems(app);
    #[cfg(any(feature = "bevy_ui_menu", feature = "kaleidoscope_menu"))]
    crate::menu::lifecycle::install_session_menus(app);
    app.add_systems(
            Startup,
            (
                ambition_platformer2d::dev_tools::profiling::phase_mark(
                    "before_setup_presentation",
                ),
                // `PresentationSetupSet` is the machinery-facing label for
                // this slot: audio init (and any future machinery startup
                // work) orders `.after(the set)` instead of naming this
                // app system.
                // K2b edit 3: the direct-entry presentation startup is gone
                // with its entry path; the host one is UNCONDITIONAL now,
                // because there is no longer a composition without the marker
                // it was testing for.
                setup_host_presentation_system.in_set(PresentationSetupSet),
                ambition_platformer2d::dev_tools::profiling::phase_mark("after_setup_presentation"),
                // Audio init's marks, from OUTSIDE the kernel. They used to sit
                // inside `audio/plugin.rs`, which made a simulation crate name a
                // profiler to describe itself; the plugin publishes
                // `AudioInitSet` and the host brackets it here, beside every
                // other `phase_mark`. Same two names, so existing startup
                // profiles still compare.
                ambition_platformer2d::dev_tools::profiling::phase_mark("before_audio_init")
                    .before(ambition_platformer2d::platformer::schedule::AudioInitSet),
                ambition_platformer2d::dev_tools::profiling::phase_mark("after_audio_init")
                    .after(ambition_platformer2d::platformer::schedule::AudioInitSet),
                // `populate_map_rooms` is installed by `install_map_menu_systems`,
                // in the published `MapMenuSpawnSet` — the same shape as
                // `AudioInitSet` above. The mark brackets the SET now, so the
                // startup profile keeps its name and stops naming the function.
                ambition_platformer2d::dev_tools::profiling::phase_mark("after_map_menu_spawn")
                    .after(ambition_platformer2d::menu::map::MapMenuSpawnSet),
            )
                .chain()
                // ⛔⛔ `.after(setup_simulation_system)` REMOVED: IT ORDERED AGAINST
                // A SYSTEM THAT IS NEVER REGISTERED. Measured 2026-09-06 — that
                // function has THREE mentions in the whole tree: its definition,
                // its import, and this constraint. Bevy accepts an ordering edge
                // to an unscheduled system silently, so this chain has had NO
                // guarantee relative to world setup for as long as the direct-entry
                // path has been gone (see "the direct-entry presentation startup is
                // gone with its entry path", above).
                //
                // ⚠ REMOVING IT CHANGES NOTHING AT RUNTIME — that is the point. It
                // was a claim, not a constraint, and a false claim about ordering is
                // worse than none because it answers the question a reader came to
                // ask.
                //
                // ⇒ AND THE CLAIM WAS WRONG EVEN IF IT HAD WORKED: the system it
                // was protecting, `populate_map_rooms`, needs
                // `Res<ActiveLdtkProject>` — a RESOURCE inserted during app
                // construction — not the simulation world.
                .after(ui_fonts::UiFontsLoaded),
        )
        // ⛔⛔ F1 IS NOT A SESSION FACT, AND IT USED TO BE GATED LIKE ONE.
        // `handle_debug_hotkeys` reads only `DeveloperRuntimeState` and
        // `DeveloperTools` — two HOST resources — but it sat in the chain below
        // under `session_world_exists`, so pressing F1 on the launcher, the
        // title screen or a loading screen changed nothing, and the debug mode a
        // developer thought they had turned on before entering a game was never
        // on. The producer was never gated: `emit_developer_actions` runs in
        // `PreUpdate` unconditionally, so the message was always there and only
        // the consumer refused to hear it.
        //
        // ⭐ ORDERED, NOT MERELY UNGATED. It still runs before the session
        // handlers, because both it and `handle_ldtk_hot_reload` write
        // `DeveloperRuntimeState` and the chain used to decide that between
        // them; an edge across a `run_if` boundary is honoured whether or not
        // the gated system runs.
        .init_resource::<super::dev_runtime::StagedWorldCandidate>()
        .add_systems(Update, handle_debug_hotkeys.before(handle_ldtk_hot_reload))
        .add_systems(
            Update,
            (
                // The developer world reload of the running session's world,
                // whichever provider's: the watch follows that provider, its
                // reader reads the file, and the publication rebuilds the live
                // rooms. A hub without Ambition has no world manifest.
                (
                    super::dev_runtime::follow_the_running_world,
                    super::dev_runtime::read_the_world_reload_candidate,
                    handle_ldtk_hot_reload,
                )
                    .chain()
                    .run_if(
                        resource_exists::<ambition_platformer2d::world::world_manifest::WorldManifest>,
                    ),
                ambition_platformer2d::trace_recorder::handle_trace_hotkey,
                // `handle_map_menu_hotkeys` LEFT THIS CHAIN: `MapStatePlugin`
                // installs it now, ordered against the simulation phase rather
                // than behind two systems it shares no state with. The chain's
                // reason belongs to the pair above it.
            )
                .chain()
                .after(Platformer2dSimulationPhase::CoreSimulation)
                .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
        )
        .add_systems(
            PostUpdate,
            // Exclusive, so only on the frame a reload asks for it.
            restart_local_ggrs_after_hot_reload.run_if(resource_exists::<super::dev_runtime::RestartLocalGgrsAfterLdtkReload>),
        );

    // Unified menu (the one menu): install backend-agnostic menu state first,
    // then install each compiled backend independently. The backend features are
    // platform-neutral so desktop and Android stay in sync unless a build profile
    // intentionally opts out of a backend.
    crate::menu::kaleidoscope_app::install_unified_menu_shared(app);
    // The controller-layout screen's device pictures.
    #[cfg(feature = "input")]
    crate::menu::bindings::install_device_layouts(app);
    // The cube backend exists only when its feature is on. The runtime constant
    // below is the SELECTION (a build may compile the cube and still boot on the
    // grid); the cfg is whether there is a cube to select at all. Both are
    // needed, and conflating them is what made the web build fail to compile the
    // FLAT menu.
    // The ONE statement of which backend's nav consumes a press first. It lives
    // here because this is the only place that knows both backends exist; neither
    // backend can name the other (different features). Configured unconditionally
    // so the order holds in every build that compiles either one.
    app.configure_sets(
        Update,
        (crate::menu::GridMenuNav, crate::menu::KaleidoscopeMenuNav).chain(),
    );
    #[cfg(feature = "kaleidoscope_menu")]
    if ambition_platformer2d::menu::backend::KALEIDOSCOPE_MENU_BACKEND_ENABLED {
        crate::menu::kaleidoscope_app::install_kaleidoscope_menu_backend(app);
    }
    #[cfg(feature = "bevy_ui_menu")]
    if ambition_platformer2d::menu::backend::BEVY_UI_MENU_BACKEND_ENABLED {
        crate::menu::grid_backend::install_grid_unified_menu(app);
    }
}

#[cfg(feature = "render")]
fn install_camera_and_debug_overlay_systems(app: &mut App) {
    app.add_plugins(ambition_platformer2d::render::rendering::observed_geometry::ObservedGeometryPlugin);
    app.add_systems(PostUpdate, super::hud::fit_primary_inspection_hud.before(bevy::ui::UiSystems::Prepare));
    app.init_resource::<debug_overlay::DebugOverlayLabels>();
    // With portals, the continuity camera tag (registered by HostCameraPlugin)
    // must land before the overlay reads it.
    #[cfg(feature = "portal_render")]
    let overlay = (
        debug_overlay::draw_debug_overlay,
        debug_overlay::label_observed_geometry
            .after(ambition_platformer2d::render::rendering::observed_geometry::collect_observed_geometry),
        // Labels use the same frame and room as their shapes.
        debug_overlay::render_debug_overlay_labels,
    )
        .chain()
        .after(ViewCameraSet)
        .after(ambition_platformer2d::host::portal::PortalContinuityCameraTagged);
    #[cfg(not(feature = "portal_render"))]
    let overlay = (
        debug_overlay::draw_debug_overlay,
        debug_overlay::label_observed_geometry
            .after(ambition_platformer2d::render::rendering::observed_geometry::collect_observed_geometry),
        debug_overlay::render_debug_overlay_labels,
    )
        .chain()
        .after(ViewCameraSet);
    app.add_systems(
        Update,
        overlay.run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
    app.init_resource::<crate::dev::navigation_overlay::NavigationOverlay>();
    app.add_systems(
        Update,
        crate::dev::navigation_overlay::draw_navigation_overlay
            .run_if(resource_exists::<Assets<bevy::gizmos::GizmoAsset>>)
            .run_if(crate::dev::navigation_overlay::navigation_overlay_is_shown_or_drawn),
    );
}

#[cfg(feature = "render")]
fn install_fx_and_hud_systems(app: &mut App) {
    // Until then this app was the only one that DREW a `VfxMessage` it had written — which is why
    // Mary-O's coin never popped.
    app.add_systems(
        Update,
        (
            update_hud,
            // A named boss's bar: asleep where no live room's game has one.
            ambition_platformer2d::render::rendering::sync_boss_health_bar_overlay
                .run_if(ambition_platformer2d::render::rendering::boss_stage::bosses_are_shown_or_were)
                .in_set(
                ambition_platformer2d::platformer::capability::CapabilityPresentationSet(
                    ambition_platformer2d::platformer::capability::Capability::BossEncounters,
                ),
            ),
            // It is now CHAINED after the input in one plugin, which those two never were here.
            ambition_platformer2d::render::cutscene::sync_cutscene_ui
                .run_if(ambition_platformer2d::render::cutscene::a_cutscene_plays_or_is_drawn),
            // Keeps the overlay in the reading rect as the layout moves; the
            // spawn above only gets the first frame right. See
            // `ambition_render::reading_layout`.
            ambition_platformer2d::render::reading_layout::fit_to_reading_rect::<
                ambition_platformer2d::render::cutscene::CutsceneOverlayRoot,
            >,
        )
            .chain()
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    )
    // Always-on *during gameplay* player HUD overlay (health / mana /
    // money bars). The title route owns no gameplay HUD authority.
    .add_systems(
        Update,
        (
            // Mana regen is not here: it writes the body's rollback-registered
            // resource bank, so it runs in the engine's FeatureCollection phase
            // where a rewind resimulates it.
            ambition_platformer2d::render::hud::spawn_player_hud,
            ambition_platformer2d::render::hud::update_player_hud,
            // Ambition's built-in HP/MP/$ row hides whenever the active game
            // declared its OWN HUD (Sanic rings, Mary-O score), so vitals never
            // overlay a game that has no health/mana.
            ambition_platformer2d::render::hud::toggle_builtin_hud_for_declared_games,
            // Consumes THIS frame's resolved HUD regions, so a profile that
            // reserves surround for HUD actually gets the HUD put there.
            ambition_platformer2d::render::hud::place_player_hud.after(
                ambition_platformer2d::platformer::gameplay_presentation::GameplayPresentationSet,
            ),
        )
            .chain()
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
}

/// Health overlays, portal sprite sync, parallax, dialog redirect,
/// lock-wall visuals, NPC sprite upgrade, map-menu pointer dismiss,
/// quest panel. Each system is its own `add_systems` call because the
/// big presentation tuple is already at Bevy's 20-system arity ceiling.
#[cfg(feature = "render")]
fn install_misc_visual_sync_systems(app: &mut App) {
    #[cfg(feature = "portal_render")]
    app.add_systems(
        Update,
        ambition_platformer2d::render::rendering::sync_portal_capture_parallax_layers
            .after(ambition_platformer2d::portal_presentation::PortalPresentationSet)
            .after(ambition_platformer2d::render::rendering::ParallaxPresentationSet)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );

    app.add_systems(
        Update,
        ambition_platformer2d::render::rendering::sync_health_overlays
            .run_if(ambition_platformer2d::render::rendering::health_bars_are_on_or_drawn)
            .after(sync_visuals)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    )
    // A wormhole is heard opening, humming while open, and taking a body in and
    // giving one out: from the same phases and passages the visuals draw.
    .add_systems(
        Update,
        ambition_platformer2d::render::rendering::gate_portal_audio::sync_gate_portal_audio
            .after(sync_visuals)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    )
    // Dev "hide sprites" / "placeholder sprites" overrides — must run
    // after every other visibility- or sprite-setting system so they
    // win the last-write battle. `sync_morph_ball_visual`,
    // `sync_bubble_shield_visual`, and the projectile rebuild systems
    // all also run `.after(sync_visuals)` and unconditionally set
    // `Visibility` (or despawn-respawn fresh `Inherited` sprites). If
    // the override ran in parallel, Bevy could schedule either order
    // and the player / shield / projectile sprites would sporadically
    // remain visible. Explicit ordering keeps the toggle deterministic.
    .add_systems(
        Update,
        (
            ambition_platformer2d::render::rendering::apply_placeholder_sprites_override
                .run_if(ambition_platformer2d::render::rendering::actors::placeholders_are_on_or_kept),
            ambition_platformer2d::render::rendering::apply_hide_sprites_override
                .run_if(ambition_platformer2d::render::rendering::actors::hide_sprites_is_on_or_was),
        )
            .chain()
            // One boundary instead of four names: `SpriteVisualSync` holds
            // every pass that decides a sprite's handle, tint or visibility, so
            // a new one joins it and this override keeps working.
            .after(ambition_platformer2d::render::rendering::SpriteVisualSync)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    )
    // Mouse / touch dismissal for the map menu is installed by `MapStatePlugin`,
    // beside the hotkey it belongs with.
    // Quest panel runs alongside the verbose HUD.
    .add_systems(
        Update,
        update_quest_panel
            .run_if(super::hud::the_quest_panel_may_be_stale)
            .after(ambition_platformer2d::render::dialog_ui::DialogPresentationSet)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
}

/// Projectile sprite ring + VFX/debris message subscribers + (input-
/// feature-gated) blink preview ring.
#[cfg(feature = "render")]
fn install_projectile_and_vfx_systems(app: &mut App) {
    // Projectile presentation is entity-backed now: the host renders the shared
    // `LiveProjectile` occurrence family after simulation, using `ProjectileVisualId` /
    // optional `ProjectileKind` rather than a player/enemy pool.
    //
    // This app was the only composition that drew a `VfxMessage` it had written, so the Mary-O
    // demo's coin pop, its brick-break burst and every impact spark in the smash demo were spawned
    // into nothing.
    //
    // Live blink-destination preview ring. Reads leafwing action state to
    // know when the blink button is held, so it lives behind the `input`
    // feature alongside the other gameplay-input-driven presentation.
    #[cfg(not(feature = "input"))]
    let _ = app;
    #[cfg(feature = "input")]
    app.add_systems(
        Update,
        fx::update_blink_preview
            .after(Platformer2dSimulationPhase::CoreSimulation)
            .run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists),
    );
}

// Ambition's UI is plain Bevy UI, and no widget framework is installed here.
// Typography is owned by `ambition_menu` — `MenuFont`, and menu text sizes
// authored as a percentage of viewport height and spawned as `FontSize::Vh`.
//
// The leafwing input bindings + the device→ControlFrame bridge live in
// `ambition_platformer2d::host::HostInputBindingsPlugin` (E5 step 5); the dev
// preset-input-map sync stays registered app-side (dev_runtime).

/// Register the [`TouchControlsPlugin`](ambition_platformer2d::touch_input::TouchControlsPlugin)
/// (`virtual_joystick` stick + on-screen action buttons). The touch overlay is
/// a VIRTUAL DEVICE: its state is exposed to leafwing as registered input
/// kinds and bound in the persistent participant's `InputMap`, so touch
/// resolves through the same bindings/context pipeline as the keyboard and
/// gamepad — there is no second `ControlFrame` writer. The adapter lives in
/// the sibling `ambition_platformer2d::touch_input` crate (app-thinness); the app's
/// `mobile_touch` feature forwards to `ambition_platformer2d::touch_input/mobile_touch`,
/// which pulls the optional `virtual_joystick` dep. Added UNCONDITIONALLY
/// whenever `mobile_touch` is compiled — no runtime boolean gates it. To rip
/// the touch controls out, remove the single `add_plugins(TouchControlsPlugin)`
/// line below. On builds compiled without `mobile_touch` this is a no-op.
#[cfg(feature = "mobile_touch")]
pub(super) fn add_mobile_touch_plugin(app: &mut App) {
    app.add_plugins(ambition_platformer2d::touch_input::TouchControlsPlugin);
}

#[cfg(not(feature = "mobile_touch"))]
pub(super) fn add_mobile_touch_plugin(_app: &mut App) {}

/// Install the sandbox audio subsystem. Gated by `audio` so headless
/// / RL builds drop `bevy_kira_audio` from the dep graph entirely;
/// the sim still emits `SfxMessage`s and the queue drains harmlessly
/// per the ADR 0012 seam.
#[cfg(feature = "audio")]
pub(super) fn add_audio_plugins(app: &mut App) {
    app.add_plugins(ambition_platformer2d::platformer_audio::Platformer2dAudioPlugin);
}

#[cfg(not(feature = "audio"))]
pub(super) fn add_audio_plugins(_app: &mut App) {}

// ── Domain plugin structs ──────────────────────────────────────────────────
//
// These are the public Bevy `Plugin` API for callers that just want to
// `app.add_plugins(…)` without knowing about the internal helper functions.
// The helper functions (`init_sandbox_resources`, `add_simulation_plugins`,
// etc.) stay public so callers that need to inject resources between steps
// (e.g. inserting `StartRoomOverride` before resources are consumed) can
// still call them in sequence.

/// Installs all sandbox simulation resources and systems — the subset
/// that is safe for both visible and headless builds. Calls
/// `init_sandbox_resources` then `add_simulation_plugins`.
pub struct AmbitionGameSimulationPlugin;

impl Plugin for AmbitionGameSimulationPlugin {
    fn build(&self, app: &mut App) {
        // `init_sandbox_resources` composes provider catalogs before building
        // the asset manifest and world/session resources.
        //
        // ⚠ THIS NOTE USED TO END *"the later content plugin registration is
        // byte-identical and therefore idempotent"* — a sentence that is a SYNC
        // where an authority belongs, and it was load-bearing for exactly one
        // fact: the starter `OwnedItems` roster, inserted here and again by the
        // content side. The roster now has one home (`AmbitionContentPlugin`)
        // and nothing here needs the two to agree.
        init_sandbox_resources(app);
        add_simulation_plugins(app);
    }
}

/// Installs all presentation-side plugins: input, audio, VFX, HUD, debug
/// overlays, and platform plugins. Visible binary only.
#[cfg(feature = "render")]
pub struct AmbitionGamePresentationPlugin;

#[cfg(feature = "render")]
impl Plugin for AmbitionGamePresentationPlugin {
    fn build(&self, app: &mut App) {
        add_presentation_plugins(app);
    }
}
