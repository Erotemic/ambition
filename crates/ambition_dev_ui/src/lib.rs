//! App-level developer presentation: debug overlays, inspectors, the F6 FPS
//! counter, and the F9 one-shot GGRS rollback proof. These are host/presentation systems with
//! no simulation-state ownership. The observatory's control resource is
//! platform-neutral so desktop keys and future Android developer UI can share
//! one proof-request seam.
#[cfg(feature = "render")]
pub mod debug_overlay;
pub mod day_time;
#[cfg(feature = "world_reload")]
mod world_reload;
#[cfg(feature = "world_reload")]
pub use world_reload::WorldReload;
#[cfg(feature = "render")]
pub mod navigation_overlay;
#[cfg(feature = "render")]
pub mod diagnostics_panel;
#[cfg(feature = "render")]
pub mod fps_overlay;
#[cfg(feature = "dev_tools")]
pub mod frame_step;
#[cfg(feature = "dev_tools")]
pub mod frame_data;
#[cfg(feature = "dev_tools")]
pub mod presentation_probe;
#[cfg(all(feature = "dev_tools", feature = "render"))]
mod ignition_preview;
#[cfg(all(feature = "dev_tools", feature = "card_view", not(any(target_arch = "wasm32", target_os = "android"))))]
mod renderer_panel;
pub mod gamepad_probe;
pub mod portal_inspector;
#[cfg(feature = "dev_tools")]
pub mod rollback_observatory;
#[cfg(feature = "dev_tools")]
mod room_jump;
#[cfg(all(feature = "dev_tools", feature = "render"))]
mod room_editor;
#[cfg(feature = "dev_tools")]
pub use room_jump::DevRequestDir;

use bevy::prelude::*;

/// The game's developer tooling, as one plugin (components-as-plugins):
/// the debug overlay + F6 FPS counter, plus (behind the `dev_tools`
/// feature) the egui resource/world inspectors. The dev STATE it drives
/// (`DeveloperTools`, the editable profiles) lives in the machinery lib
/// (`ambition_platformer2d::dev_tools::dev_tools`); this plugin only wires the
/// app-side presentation/inspection of it.
pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d::host::developer_keys::DeveloperHotkeyPlugin;
        if !app.is_plugin_added::<DeveloperHotkeyPlugin>() {
            app.add_plugins(DeveloperHotkeyPlugin);
        }
        #[cfg(feature = "world_reload")]
        world_reload::install(app);
        // FPS overlay (ON by default on wasm, OFF on desktop; F6 toggles).
        #[cfg(feature = "render")]
        app.add_plugins(fps_overlay::FpsOverlayPlugin);
        // F1's numeric panel. Registered beside the FPS counter because both are
        // HOST diagnostics: neither needs a gameplay session to mean something.
        #[cfg(feature = "render")]
        app.add_plugins(diagnostics_panel::AmbitionDiagnosticsPanelPlugin);
        // What the stick actually reports, per pad, with a peak-hold. Shift+F6.
        app.add_plugins(gamepad_probe::GamepadProbePlugin);
        #[cfg(feature = "dev_tools")]
        app.add_plugins(rollback_observatory::RollbackObservatoryPlugin);
        // A tool sends the running game to a room (`.agent/game_requests/`).
        #[cfg(feature = "dev_tools")]
        {
            room_jump::install(app);
        }
        // Shift+F11: edit the room on screen, in the game.
        #[cfg(all(feature = "dev_tools", feature = "render"))]
        room_editor::install(app);
        install_egui_inspectors(app);
        install_debug_input_context(app);
        #[cfg(feature = "render")]
        install_overlays(app);
    }
}

/// A developer typing into an inspector is not steering the character.
///
/// the condition is "egui WANTS the keyboard", not "the inspector is
/// visible". Watching values while playing is the normal way to use an
/// inspector; capturing input for the whole time a panel is up would break the
/// thing the panel is there to observe. egui already answers the narrower
/// question, and only while a text field actually holds focus.
///
/// The answer is one frame old (egui resolves focus in its own pass, after
/// this set). That is the correct frame anyway: focus is taken by a CLICK, so
/// the first keystroke a developer types is already inside a focused field.
#[cfg(feature = "dev_tools")]
fn install_debug_input_context(app: &mut App) {
    use ambition_platformer2d::input::participant::{
        context_priority, ContextClaim, InputParticipant, ParticipantContexts, DEBUG_CONTEXT,
    };
    use bevy_inspector_egui::bevy_egui::{EguiContext, PrimaryEguiContext};

    fn declare_debug_context(
        mut egui: Query<&mut EguiContext, With<PrimaryEguiContext>>,
        mut participants: Query<&mut ParticipantContexts, With<InputParticipant>>,
        tools: Option<Res<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>>,
    ) {
        // The room editor holds the player too: its clicks, drags and keys
        // edit the room and must not also steer the character.
        let typing = tools.is_some_and(|tools| tools.room_editor_visible)
            || egui
                .iter_mut()
                .any(|mut context| context.get_mut().egui_wants_keyboard_input());
        for mut contexts in &mut participants {
            // Touch the component only when the claim actually moves, so a
            // quiet frame is not a change-detection event downstream.
            if contexts.is_declared(DEBUG_CONTEXT) != typing {
                contexts.sync(
                    ContextClaim::capturing(DEBUG_CONTEXT, context_priority::DEBUG),
                    typing,
                );
            }
        }
    }

    app.add_systems(
        Update,
        declare_debug_context.in_set(ambition_platformer2d::input::InputSet::ResolveContext),
    );
}

#[cfg(not(feature = "dev_tools"))]
fn install_debug_input_context(_app: &mut App) {}

/// Install the egui inspector plugins. Gated by `dev_tools` so
/// shipping/headless builds don't pull `bevy-inspector-egui` /
/// `bevy_egui` into the dep graph; the quick plugins require
/// `EguiPlugin` first, hence the shared gate.
#[cfg(feature = "dev_tools")]
fn install_egui_inspectors(app: &mut App) {
    use ambition_platformer2d::dev_tools::dev_tools::{
        inspector_visible, world_inspector_visible, DeveloperTools, EditableAbilitySet,
        EditableMovementTuning, EditablePlayerStats,
    };
    use bevy_inspector_egui::bevy_egui::EguiPlugin;
    use bevy_inspector_egui::quick::{ResourceInspectorPlugin, WorldInspectorPlugin};

    // ⭐⭐ THE EGUI PASS ITSELF IS GATED, NOT JUST THE INSPECTORS INSIDE IT.
    // Tracy attribution on a headless Smash match, 2026-08-29: egui was the
    // ONLY named per-system cost in the whole frame —
    // `egui::Context::run` 87.6us/frame, plus begin_pass 40.8, end_pass 31.1
    // and the plugin hooks, all Tracy-inflated ~2.4x so roughly 36us real, ~1.2%
    // of a `profiling` frame. It ran EVERY FRAME with no window open and no
    // inspector on screen, because the `run_if(inspector_visible)` below gates
    // the inspector WIDGETS while `EguiPlugin` runs its context pass
    // unconditionally.
    //
    // ⛔ BOTH ENDS OR NEITHER. `EguiPreUpdateSet::BeginPass` opens a pass and
    // `EguiPostUpdateSet::EndPass` closes it; gating only one leaves egui with a
    // pass that is never closed. Gated together, no pass is begun at all while
    // every inspector is hidden, and the frame it is un-hidden begins and ends
    // normally.
    //
    // ⭐ Jon, 2026-08-29: *"developer tooling should be optimized too"* — the
    // inspector still works the instant it is shown; it simply stops running a
    // full egui pass to draw nothing.
    {
        use bevy_inspector_egui::bevy_egui::{EguiPostUpdateSet, EguiPreUpdateSet};

        // ⛔ APPLY F3/F4 BEFORE BEGINPASS, THEN LATCH THE ANSWER ONCE. The old
        // path toggled `DeveloperTools` in `Update`, between BeginPass and
        // EndPass, so an F3 close could begin a pass and skip its end while an
        // F3 open could end a pass that never began. The developer UI now owns
        // those two actions in PreUpdate after semantic hotkey emission, and
        // this latch makes BeginPass/EndPass/ProcessOutput share one decision.
        #[derive(Resource, Default)]
        struct DeveloperEguiPassLatch(bool);

        fn apply_developer_egui_hotkeys(
            mut actions: MessageReader<
                ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction,
            >,
            mut tools: ResMut<DeveloperTools>,
        ) {
            use ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction;
            for action in actions.read() {
                match action {
                    DeveloperAction::ToggleInspector => {
                        tools.inspector_visible = !tools.inspector_visible;
                    }
                    DeveloperAction::ToggleWorldInspector => {
                        tools.world_inspector_visible = !tools.world_inspector_visible;
                    }
                    DeveloperAction::ToggleRoomEditor => {
                        tools.room_editor_visible = !tools.room_editor_visible;
                    }
                    _ => {}
                }
            }
        }

        fn latch_developer_egui_pass(
            mut latch: ResMut<DeveloperEguiPassLatch>,
            tools: Option<Res<DeveloperTools>>,
        ) {
            latch.0 = tools.is_some_and(|tools| tools.any_panel_visible());
        }

        fn developer_egui_pass_wanted(
            latch: Option<Res<DeveloperEguiPassLatch>>,
        ) -> bool {
            latch.is_some_and(|latch| latch.0)
        }

        app.init_resource::<DeveloperEguiPassLatch>()
            .add_systems(
                bevy::app::PreUpdate,
                (apply_developer_egui_hotkeys, latch_developer_egui_pass)
                    .chain()
                    .after(
                        ambition_platformer2d::platformer::developer_hotkeys::DeveloperHotkeyEmitSet,
                    )
                    .before(EguiPreUpdateSet::BeginPass),
            );
        // The input readers fill what the pass reads, so they wait with it. They
        // run before the latch: a panel reads its first input one frame after it
        // opens.
        app.configure_sets(
            bevy::app::PreUpdate,
            (
                EguiPreUpdateSet::ProcessInput.run_if(developer_egui_pass_wanted),
                EguiPreUpdateSet::BeginPass.run_if(developer_egui_pass_wanted),
            ),
        );
        // ⛔⛔ THREE SETS, NOT TWO — AND THE THIRD COST 28,353 ERRORS A RUN.
        // The first version of this gated `BeginPass` and `EndPass` only, having
        // reasoned that a pass must be begun and ended together. It must, but
        // `process_output_system` lives in a THIRD set, `ProcessOutput`, and it
        // CONSUMES what the pass produced: with the pass never begun it took the
        // `None` branch and logged `"bevy_egui pass output has not been prepared"`
        // once per frame. Headless there is no render app and nothing complained,
        // so the gate looked clean on the only path it was measured on; the first
        // windowed run produced one error per rendered frame.
        app.configure_sets(
            bevy::app::PostUpdate,
            (
                EguiPostUpdateSet::EndPass,
                EguiPostUpdateSet::ProcessOutput,
                EguiPostUpdateSet::PostProcessOutput,
            )
                .run_if(developer_egui_pass_wanted),
        );
    }

    app.add_plugins(EguiPlugin::default());

    // The developer panels have a camera of their own, the last one of the
    // window. `bevy_egui` otherwise gives its primary context to the first
    // camera its query returns, which is not the first camera spawned, and it
    // has no order against the `bevy_ui` pass of that camera (its `bevy_ui`
    // feature is off in this build). Measured in a window, 2026-10-12: F3 and
    // F4 drew nothing; on the HUD camera the panels drew UNDER the pillarbox.
    //
    // The camera draws no world layer and is active only while a panel shows.
    {
        use bevy::camera::visibility::RenderLayers;
        use bevy_inspector_egui::bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};

        /// Over the front HUD camera (order 9) and each camera a game adds.
        const DEVELOPER_PANEL_CAMERA_ORDER: isize = 1000;

        #[derive(Component)]
        struct DeveloperPanelCamera;

        fn spawn_developer_panel_camera(mut commands: Commands) {
            commands.spawn((
                Camera2d,
                Camera {
                    order: DEVELOPER_PANEL_CAMERA_ORDER,
                    clear_color: ClearColorConfig::None,
                    is_active: false,
                    ..default()
                },
                RenderLayers::none(),
                PrimaryEguiContext,
                DeveloperPanelCamera,
                Name::new("Developer Panel Camera"),
            ));
        }

        fn show_developer_panel_camera_with_its_panels(
            tools: Res<DeveloperTools>,
            mut cameras: Query<&mut Camera, With<DeveloperPanelCamera>>,
        ) {
            let wanted = tools.any_panel_visible();
            for mut camera in &mut cameras {
                if camera.is_active != wanted {
                    camera.is_active = wanted;
                }
            }
        }

        app.world_mut()
            .resource_mut::<EguiGlobalSettings>()
            .auto_create_primary_context = false;
        app.add_systems(bevy::app::Startup, spawn_developer_panel_camera)
            // `Last`: a hotkey and the developer menu each change the tools in
            // a different schedule, and the camera is read after all of them.
            .add_systems(bevy::app::Last, show_developer_panel_camera_with_its_panels);
    }

    app.add_plugins(ResourceInspectorPlugin::<DeveloperTools>::default().run_if(inspector_visible))
        .add_plugins(
            ResourceInspectorPlugin::<EditableAbilitySet>::default().run_if(inspector_visible),
        )
        .add_plugins(
            ResourceInspectorPlugin::<EditableMovementTuning>::default().run_if(inspector_visible),
        )
        .add_plugins(
            ResourceInspectorPlugin::<EditablePlayerStats>::default().run_if(inspector_visible),
        )
        .add_plugins(
            // ⛔⛤ **THE MIRROR, NOT THE AUTHORITY.** This was
            // `ResourceInspectorPlugin::<FeelTuning>`, so
            // bevy-inspector wrote the resource deterministic simulation reads
            // with no proposal, no admission and no rebase — while
            // `developer_edits_under_rollback.rs` already carried a test naming
            // that hole. See `ambition_combat::feel::EditableFeelTuning`.
            ResourceInspectorPlugin::<ambition_platformer2d::combat::feel::EditableFeelTuning>::default()
                .run_if(inspector_visible),
        )
        .add_plugins(portal_inspector::PortalInspectorPlugin)
        .add_plugins(frame_step::FrameStepPanelPlugin)
        .add_plugins(frame_data::FrameDataPanelPlugin)
        .add_plugins(presentation_probe::PresentationProbePlugin);

    #[cfg(all(feature = "card_view", not(any(target_arch = "wasm32", target_os = "android"))))]
    renderer_panel::install(app);
    #[cfg(feature = "render")]
    ignition_preview::install(app);
    app.add_plugins(WorldInspectorPlugin::new().run_if(world_inspector_visible));
}

#[cfg(not(feature = "dev_tools"))]
fn install_egui_inspectors(_app: &mut App) {}

#[cfg(feature = "render")]
fn install_overlays(app: &mut App) {
    use ambition_platformer2d::render::rendering::ViewCameraSet;
    app.add_plugins(ambition_platformer2d::render::rendering::observed_geometry::ObservedGeometryPlugin);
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
    app.init_resource::<navigation_overlay::NavigationOverlay>();
    app.add_systems(
        Update,
        navigation_overlay::draw_navigation_overlay
            .run_if(resource_exists::<Assets<bevy::gizmos::GizmoAsset>>)
            .run_if(navigation_overlay::navigation_overlay_is_shown_or_drawn),
    );
}

#[cfg(all(feature = "dev_tools", feature = "render", feature = "test-support"))]
pub use room_editor::playtest::probe as playtest_probe;
