use bevy::prelude::*;
// Fixed-resolution desktop window sizing — only the native `build_visible_app`
// sets it; the web build sizes its canvas from CSS.
#[cfg(not(target_arch = "wasm32"))]
use bevy::window::WindowResolution;

#[cfg(not(target_arch = "wasm32"))]
use ambition_platformer2d::engine_core::config::{WINDOW_H, WINDOW_W};
use ambition_platformer2d::sprite_sheet::game_assets::GameAssetConfig;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn desktop_asset_root() -> String { "assets".to_owned() }

/// The `game://` asset source root: the content crate's `assets/` tree in
/// a dev checkout (worlds live there post-R3.2), the exe-relative
/// `assets` dir in shipped builds.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn game_asset_root() -> String {
    if std::env::var_os("BEVY_ASSET_ROOT").is_some() {
        return "assets".to_string();
    }
    let dev_assets =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ambition_content/assets");
    match dev_assets.canonicalize() {
        Ok(path) if path.is_dir() => path.to_string_lossy().into_owned(),
        _ => "assets".to_string(),
    }
}

/// True when no display server is reachable for `bevy_winit` to attach to.
/// Linux only — other platforms always return `false` and rely on Bevy's
/// own diagnostics. The check is conservative: any of `DISPLAY`,
/// `WAYLAND_DISPLAY`, or `WAYLAND_SOCKET` being set means we attempt the
/// visible path. If `--headless` was passed on the CLI, the caller has
/// already chosen the headless path and this check doesn't run.
///
/// The check intentionally skips wasm32 — the browser build has no env
/// vars to consult and would always trip the headless fallback otherwise.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn no_display_server_available() -> bool {
    if cfg!(not(target_os = "linux")) {
        return false;
    }
    std::env::var_os("DISPLAY").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_none()
        && std::env::var_os("WAYLAND_SOCKET").is_none()
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn cli_force_headless() -> bool {
    std::env::args().any(|arg| arg == "--headless")
}

#[cfg(not(target_arch = "wasm32"))]
fn cli_headless_acceptance_cycle() -> bool {
    std::env::args().any(|arg| arg == "--headless-acceptance-cycle")
}

#[cfg(not(target_arch = "wasm32"))]
fn args_request_headless_ticks(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg == "--headless-ticks" || arg.starts_with("--headless-ticks="))
}

#[cfg(not(target_arch = "wasm32"))]
fn cli_headless_ticks_requested() -> bool {
    args_request_headless_ticks(&std::env::args().collect::<Vec<_>>())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn cli_headless_ticks() -> u32 {
    let args: Vec<String> = std::env::args().collect();
    parse_headless_ticks(&args).unwrap_or(120)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn parse_headless_ticks(args: &[String]) -> Option<u32> {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--headless-ticks" => return args.get(i + 1).and_then(|raw| raw.parse().ok()),
            arg if arg.starts_with("--headless-ticks=") => {
                return arg.trim_start_matches("--headless-ticks=").parse().ok();
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod headless_arg_tests {
    use super::{args_request_headless_ticks, parse_headless_ticks};

    fn args(slice: &[&str]) -> Vec<String> {
        slice.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_flag_returns_none() {
        assert_eq!(parse_headless_ticks(&args(&[])), None);
        assert_eq!(parse_headless_ticks(&args(&["--headless"])), None);
    }

    #[test]
    fn space_form() {
        assert_eq!(
            parse_headless_ticks(&args(&["--headless-ticks", "300"])),
            Some(300)
        );
    }

    #[test]
    fn requesting_a_tick_budget_implies_headless_mode() {
        assert!(args_request_headless_ticks(&args(&[
            "--headless-ticks",
            "120"
        ])));
        assert!(args_request_headless_ticks(&args(&[
            "--headless-ticks=120"
        ])));
        assert!(!args_request_headless_ticks(&args(&["--headless"])));
    }

    #[test]
    fn equals_form() {
        assert_eq!(
            parse_headless_ticks(&args(&["--headless-ticks=42"])),
            Some(42)
        );
    }

    #[test]
    fn invalid_value_returns_none() {
        assert_eq!(
            parse_headless_ticks(&args(&["--headless-ticks", "abc"])),
            None
        );
    }
}

/// Build + run the visible Bevy app. The thin `fn main()` shim in
/// `src/main.rs` calls this.
///
/// Falls back to the headless simulation runner when no display server is
/// reachable (no `DISPLAY` / `WAYLAND_DISPLAY` on Linux), or when the
/// caller passes `--headless` on the CLI. The fallback path prints a
/// short diagnostic so users on a headless VM get a working
/// `cargo run` instead of a `bevy_winit` event-loop panic. Override the
/// number of ticks with `--headless-ticks N` (default 120).
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn run_visible() {
    #[cfg(feature = "input")]
    if std::env::args().any(|arg| arg == "--explain-bindings") {
        super::binding_census::print();
        return;
    }
    // Wall-clock zero for `[startup]`, taken before any Bevy work. Anchoring it
    // later -- as the profiler resource's own creation used to -- hides plugin
    // construction, which is the larger half of startup.
    ambition_platformer2d::dev_tools::profiling::note_process_start();
    let mut args = std::env::args();
    let renderer = args.find_map(|arg| {
        if arg == "--renderer" {
            Some(String::new())
        } else if arg == "--card-view" {
            Some("side-on".into())
        } else {
            arg.strip_prefix("--renderer=").map(str::to_owned)
        }
    }).map(|name| if name.is_empty() { args.next().unwrap_or_default() } else { name });
    let renderer = renderer.or_else(|| match std::env::var("AMBITION_CARD_VIEW").as_deref() {
        Ok("1" | "orthographic") => Some("orthographic".into()),
        Ok("0" | "plane") => Some("plane".into()),
        Ok("perspective") => Some("perspective".into()),
        _ => None,
    });
    let headless = cli_force_headless()
        || cli_headless_acceptance_cycle()
        || cli_headless_ticks_requested()
        || no_display_server_available();
    if renderer.as_deref().is_some_and(|renderer| !matches!(renderer, "plane" | "2d"))
        && (headless || !cfg!(feature = "card_view"))
    {
        let reason = if headless {
            "the 2.5D view needs a window"
        } else {
            "this build needs the card_view Cargo feature"
        };
        eprintln!("ambition_app: spatial 2.5D: {reason}");
        std::process::exit(2);
    }
    if headless {
        let max_ticks = cli_headless_ticks();
        let reason = if cli_headless_acceptance_cycle() {
            "--headless-acceptance-cycle flag"
        } else if cli_force_headless() {
            "--headless flag"
        } else if cli_headless_ticks_requested() {
            "--headless-ticks flag"
        } else {
            "no DISPLAY / WAYLAND_DISPLAY env var"
        };
        if cli_direct_entry() {
            eprintln!("ambition_app: running the explicit direct sandbox headlessly ({reason})");
            match crate::headless::run_headless(max_ticks) {
                Ok(report) => {
                    println!("{report}");
                    return;
                }
                Err(error) => {
                    eprintln!("direct headless run failed: {error}");
                    std::process::exit(1);
                }
            }
        }
        eprintln!("ambition_app: running the production shared host headlessly ({reason})");
        if cli_headless_acceptance_cycle() {
            let report = run_shared_host_acceptance_cycle();
            println!("{report}");
            if !report.completed {
                std::process::exit(1);
            }
        } else {
            let report = run_shared_host_headless(max_ticks);
            println!("{report}");
        }
        return;
    }
    let shell_hosted = !cli_direct_entry();
    let mut app = build_visible_app_with(VisibleRenderMode::Windowed, shell_hosted, |_app| {
        #[cfg(feature = "card_view")]
        configure_card_view(_app, renderer.as_deref());
    });
    // The production windowed host opens on the "Powered by Ambition" card, then
    // hands off to the launcher. Direct entry and the headless ownership tests
    // (which call `build_visible_app` directly) deliberately skip it.
    if shell_hosted {
        super::shell_host::compose_ambition_startup_sequence(&mut app);

    }
    app.run();
}

#[cfg(all(not(target_arch = "wasm32"), feature = "card_view"))]
fn configure_card_view(app: &mut App, renderer: Option<&str>) {
    use ambition_platformer2d::render::rendering::card_view::CardViewSettings;
    let settings = match renderer {
        None => CardViewSettings::default(),
        Some(name) => CardViewSettings::renderer(name).unwrap_or_else(|| {
            eprintln!("ambition_app: unknown renderer '{name}'. Use plane, orthographic, or perspective.");
            std::process::exit(2);
        }),
    };
    eprintln!("[renderer] gameplay={}", renderer.unwrap_or("perspective"));
    app.insert_resource(settings);
    app.add_systems(PreUpdate, card_view_shortcuts.after(bevy::input::InputSystems));
}

#[cfg(all(not(target_arch = "wasm32"), feature = "card_view"))]
fn card_view_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<ambition_platformer2d::render::rendering::card_view::CardViewSettings>,
) {
    if keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
        return;
    }
    let control = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if control != shift && keys.just_pressed(KeyCode::F5) {
        use ambition_platformer2d::render::rendering::card_view::{CardProjection, CardViewMode};
        if settings.mode == CardViewMode::SideOn && settings.projection == CardProjection::Orthographic {
            settings.projection = CardProjection::Perspective;
        } else {
            settings.mode = settings.mode.next();
            settings.projection = CardProjection::Orthographic;
        }
        info!("Gameplay renderer: {:?} {:?}", settings.mode, settings.projection);
    }
    if !control {
        return;
    }
    let direction = i32::from(keys.just_pressed(KeyCode::BracketRight))
        - i32::from(keys.just_pressed(KeyCode::BracketLeft));
    if direction != 0 {
        let angle = if shift { &mut settings.pitch_radians } else { &mut settings.yaw_radians };
        let limit = if shift { 25_f32 } else { 45_f32 }.to_radians();
        *angle = (*angle + (direction as f32 * 3.0).to_radians()).clamp(-limit, limit);
    }
}

/// Observable result of stepping the exact production shared-host composition
/// without a window or GPU backend.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedHostHeadlessReport {
    /// Executions of Bevy's `FixedUpdate` — the OUTER host clock.
    ///
    /// ⛔⛤ **THIS FIELD WAS CALLED `ticks_run` AND THAT NAME WAS A LIE ON THIS
    /// RUNNER — NAMED BY THE GPT REVIEW OF 2026-09-16.** `6bab891e5` correctly
    /// stopped the headless reports returning the REQUESTED tick count, and
    /// applied the same repair here by counting `FixedUpdate`. But this
    /// composition is `SimulationHost::Rollback`, and the rollback backend
    /// advances `GgrsSchedule` from `PreUpdate` via `RunGgrsSystems`. Those are
    /// different clocks, and there is no invariant making one Bevy fixed step
    /// equal one GGRS advance: a rollback host can advance zero, one or several
    /// times per outer frame depending on synchronisation and resimulation.
    ///
    /// ⇒ So this is an honest answer to *"how many outer fixed steps ran"*, which
    /// is not the question a caller asking *"did the simulation run"* means. That
    /// caller wants [`Self::simulation_advances`].
    pub outer_fixed_steps: u32,
    /// Executions of the SIMULATION schedule — whichever host this composition
    /// built, read through `SimScheduleExt::sim_schedule`.
    ///
    /// ⭐ **DELIBERATELY NOT ROLLBACK-REGISTERED, so a resimulated frame counts
    /// again.** The question this answers is *"did the simulation schedule
    /// execute"*, and a rewind re-executing ten frames genuinely is ten more
    /// executions. A confirmed-frame count is a different measurement and
    /// `SimTick` already owns it.
    ///
    /// ⚠ **ZERO IS A LEGITIMATE AND IMPORTANT ANSWER.** A shared-host run idling
    /// on the launcher has no gameplay session, so nothing simulates however many
    /// outer frames pass — which is exactly the case that made the old single
    /// number misleading, and `the_launcher_idle_run_simulates_nothing` pins it.
    pub simulation_advances: u32,
    pub active_route: Option<String>,
    pub launcher_active: bool,
    pub gameplay_session_active: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl std::fmt::Display for SharedHostHeadlessReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shared host: {} outer fixed step(s), {} simulation advance(s), \
             route={}, launcher={}, gameplay_session={}",
            self.outer_fixed_steps,
            self.simulation_advances,
            self.active_route.as_deref().unwrap_or("<none>"),
            self.launcher_active,
            self.gameplay_session_active,
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub const SHARED_HOST_HEADLESS_TICK_HZ: f64 = 60.0;

/// Ticks needed for [`run_shared_host_headless`] to play the WHOLE startup
/// run-in and reach the launcher, plus a one-second margin.
///
/// Derived from the composed sequence rather than restated as a constant: the
/// run-in has already grown from one card to two, and a hardcoded budget silently
/// becomes "asserts the host is still on the first card" the moment it does.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn shared_host_startup_ticks(_world: &mut World) -> u32 {
    let seconds = super::shell_host::ambition_startup_duration().as_secs_f64();
    (seconds * SHARED_HOST_HEADLESS_TICK_HZ).ceil() as u32 + SHARED_HOST_HEADLESS_TICK_HZ as u32
}

/// How many room preparations the neighbour prefetch has performed.
///
/// an instrument, exposed because the cost of FILLING the cache is the one thing its own
/// counters never described — `hits`/`misses`/`stale_misses` all answer "what did a transition
/// get out of it".
#[cfg(feature = "render")]
pub fn prefetch_preparations(world: &bevy::prelude::World) -> u64 {
    ambition_platformer2d::world_flow::prefetch_preparations(world)
}

/// Step the same multi-game host that the windowed binary ships, using Bevy's
/// no-window/no-backend presentation mode and deterministic frame time.
///
/// This is intentionally distinct from [`crate::headless::run_headless`], the
/// explicit direct-sandbox runner. Startup, launcher, providers, session bridge,
/// frontend audio context, and host-relative routing are all composed here.
///
/// `AMBITION_HEADLESS_GAMEPLAY_ROOM=<room id>` selects a gameplay room instead of
/// idling on the launcher; see [`run_shared_host_headless_in_room`], which is the
/// same road with the room as an argument.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn run_shared_host_headless(max_ticks: u32) -> SharedHostHeadlessReport {
    // ⭐ THE ENV VAR IS READ IN EXACTLY ONE PLACE AND IMMEDIATELY BECOMES AN
    // ARGUMENT. It used to be read inside the body, which made the gameplay-room
    // road reachable only by mutating process environment — so no test could take
    // it, and `simulation_advances` had no positive control: a run reporting ZERO
    // advances was indistinguishable from a counter that was never installed.
    let room = std::env::var("AMBITION_HEADLESS_GAMEPLAY_ROOM")
        .ok()
        .filter(|room| !room.trim().is_empty());
    run_shared_host_headless_in_room(room, max_ticks)
}

/// [`run_shared_host_headless`] with the gameplay room stated rather than read
/// from the environment.
///
/// `Some(room)`: select the Ambition route and play `max_ticks` ticks in that
/// room. This is the whole shipped host — every schedule the windowed binary
/// runs, minus the render app — in a room of choice, which is what
/// `--start-room` cannot give (it selects the direct sandbox host, with no
/// rollback session). `None`: idle on the launcher.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn run_shared_host_headless_in_room(
    gameplay_room: Option<String>,
    max_ticks: u32,
) -> SharedHostHeadlessReport {
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    // The room override is a composition input, so it goes in through the one
    // hook that exists for that.
    let room_for_compose = gameplay_room.clone();
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, move |app| {
        if let Some(room) = room_for_compose {
            app.insert_resource(super::StartRoomOverride(room));
            app.insert_resource(super::StartRoomMustResolve);
        }
        // `build_visible_app` drops `LogPlugin` from `NoWindow` because a TEST
        // process builds several Apps and the tracing subscriber is
        // process-global. This is not that process: it is an executable host
        // with exactly one App. Tracy's recorder is a LAYER ON THAT SUBSCRIBER,
        // so without it a `--features profile` headless capture records zero
        // zones — and per-system timing is the measurement a machine with no
        // GPU still has. Gated on the profiling feature, so the no-window tests
        // keep their silent composition. Added through the compose hook because
        // the builder finishes the plugins before it returns. `perf_probe` needs
        // the subscriber for the same reason.
        #[cfg(any(feature = "profile", feature = "perf_probe"))]
        app.add_plugins(ambition_log_plugin());
    });
    super::shell_host::compose_ambition_startup_sequence(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / SHARED_HOST_HEADLESS_TICK_HZ,
    )));
    if let Some(room) = gameplay_room {
        use ambition_platformer2d::game_shell::ShellLauncherCommand;
        use shell_drive::*;
        let launcher = super::shell_host::AMBITION_LAUNCHER_ROUTE;
        let route = ambition_content::provider::AMBITION_GAMEPLAY_ROUTE;
        // LOUD at every step: a benchmark that quietly idled on the launcher
        // would publish the launcher's cost under the room's name.
        assert!(
            shell_step_until_title_zero_state(&mut app, launcher),
            "the startup run-in did not reach a ready launcher"
        );
        assert!(
            shell_select_launcher_route(&mut app, route),
            "the launcher offers no route {route:?}"
        );
        app.world_mut()
            .write_message(ShellLauncherCommand::LaunchSelected);
        // Ready, and in the room asked for: the room comes up under a load
        // cover. `StartRoomMustResolve` already made a bad id fatal.
        let in_room = crate::app::readiness::step_until_ready_where(&mut app, route, |world| {
            ambition_platformer2d::world::rooms::sole_live_room_spec(world)
                .is_some_and(|live| live.id == room)
        });
        assert!(in_room.is_ok(), "route {route:?} was not ready in {room:?}: {in_room:?}");
        eprintln!("ambition_app: headless gameplay in {room:?}; measuring {max_ticks} ticks");
    }
    // Same fix as `headless.rs`: `TimeUpdateStrategy::Automatic` makes the number
    // of fixed steps per `update()` wall-time-derived. Pin the clock so a frame is
    // a tick, and report what the schedule ran rather than what the caller asked for.
    #[derive(bevy::prelude::Resource, Default)]
    struct FixedStepsTaken(u32);
    // ⛔⛤ THE SECOND CLOCK, BECAUSE THE FIRST ONE IS NOT THE SIMULATION'S. See
    // `SharedHostHeadlessReport::outer_fixed_steps`: this composition is
    // `SimulationHost::Rollback`, whose backend advances `GgrsSchedule` from
    // `PreUpdate`, so counting `FixedUpdate` answers a question about the host
    // and labels it as an answer about the simulation.
    #[derive(bevy::prelude::Resource, Default)]
    struct SimAdvancesTaken(u32);
    let timestep = app
        .world()
        .resource::<bevy::time::Time<bevy::time::Fixed>>()
        .timestep();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(timestep));
    app.init_resource::<FixedStepsTaken>();
    app.init_resource::<SimAdvancesTaken>();
    app.add_systems(
        bevy::prelude::FixedUpdate,
        |mut taken: bevy::prelude::ResMut<FixedStepsTaken>| taken.0 += 1,
    );
    {
        use ambition_platformer2d::sim::SimScheduleExt;
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            |mut taken: bevy::prelude::ResMut<SimAdvancesTaken>| taken.0 += 1,
        );
    }
    // The first `update()` runs `Startup` and steps the fixed schedule zero times,
    // so a plain `0..max_ticks` frame loop is one tick short. The frame budget
    // bounds a fixed loop that stops advancing; the count it then reports is short,
    // which is the visible failure.
    let mut frames = 0u32;
    while app.world().resource::<FixedStepsTaken>().0 < max_ticks && frames < max_ticks + 8 {
        app.update();
        frames += 1;
    }
    let outer_fixed_steps = app.world().resource::<FixedStepsTaken>().0;
    let simulation_advances = app.world().resource::<SimAdvancesTaken>().0;

    let world = app.world();
    let active_route = world
        .get_resource::<ambition_platformer2d::game_shell::ShellRouter>()
        .and_then(|router| router.active.as_ref())
        .map(|active| active.route_id.as_str().to_owned());
    let launcher_active = world
        .get_resource::<ambition_platformer2d::game_shell::ShellLauncherState>()
        .is_some_and(|launcher| launcher.active);
    let gameplay_session_active = world
        .get_resource::<ambition_platformer2d::game_shell::ActiveGameplaySession>()
        .is_some_and(|session| session.0.is_some());

    SharedHostHeadlessReport {
        outer_fixed_steps,
        simulation_advances,
        active_route,
        launcher_active,
        gameplay_session_active,
    }
}


// The launcher-driving helpers the acceptance cycle and the headless gameplay
// entry share: they are how a no-window host gets from the launcher into a
// route without a human at the keyboard.
#[cfg(not(target_arch = "wasm32"))]
mod shell_drive {
    use ambition_platformer2d::game_shell::{
        ShellExperienceRegistry, ShellLauncherCommand, ShellLauncherState,
    };
    use bevy::prelude::*;

    /// Step until `route` is ready (see [`crate::app::readiness`]): the one
    /// wait, bounded by time, that tests and benchmarks also use.
    pub(super) fn shell_step_until(app: &mut App, route: &str) -> bool {
        crate::app::readiness::step_until_ready(app, route)
            .inspect_err(|missing| eprintln!("[acceptance] `{route}` is not ready: {missing:?}"))
            .is_ok()
    }

    pub(super) fn shell_title_is_zero_state(world: &World) -> bool {
        world
            .resource::<ambition_platformer2d::game_shell::ActiveGameplaySession>()
            .0
            .is_none()
            && world
                .resource::<ambition_platformer2d::platformer::lifecycle::ActiveSessionScope>()
                .current()
                .is_none()
            && world
                .resource::<ambition_platformer2d::load::LoadCoordinator>()
                .is_empty()
            && world
                .resource::<ambition_platformer2d::game_shell::PreparedSessionRegistry>()
                .is_empty()
            && ambition_platformer2d::platformer::lifecycle::session_world_entity(world).is_none()
    }

    pub(super) fn shell_step_until_title_zero_state(app: &mut App, route: &str) -> bool {
        crate::app::readiness::step_until_ready_where(app, route, shell_title_is_zero_state).is_ok()
    }

    pub(super) fn shell_select_launcher_route(app: &mut App, route: &str) -> bool {
        let target = app
            .world()
            .resource::<ShellExperienceRegistry>()
            .launch_entries()
            .iter()
            .filter(|entry| entry.available)
            .position(|entry| entry.route_id.as_str() == route);
        let Some(target) = target else {
            eprintln!("[acceptance] the launcher has no row for `{route}`");
            return false;
        };
        let selectable = app
            .world()
            .resource::<ShellExperienceRegistry>()
            .launch_entries()
            .iter()
            .filter(|entry| entry.available)
            .count()
            + usize::from(
                app.world()
                    .resource::<ambition_platformer2d::game_shell::ShellLauncherPresentation>()
                    .exit_label
                    .is_some(),
            );
        if selectable == 0 {
            return false;
        }
        for _ in 0..selectable {
            if app.world().resource::<ShellLauncherState>().selected == target {
                return true;
            }
            app.world_mut().write_message(ShellLauncherCommand::Next);
            app.update();
        }
        app.world().resource::<ShellLauncherState>().selected == target
    }

    pub(super) fn shell_select_launcher_exit(app: &mut App) -> bool {
        let target = app
            .world()
            .resource::<ShellExperienceRegistry>()
            .launch_entries()
            .iter()
            .filter(|entry| entry.available)
            .count();
        let has_exit = app
            .world()
            .resource::<ambition_platformer2d::game_shell::ShellLauncherPresentation>()
            .exit_label
            .is_some();
        if !has_exit {
            return false;
        }
        let selectable = target + 1;
        for _ in 0..selectable {
            if app.world().resource::<ShellLauncherState>().selected == target {
                return true;
            }
            app.world_mut().write_message(ShellLauncherCommand::Next);
            app.update();
        }
        app.world().resource::<ShellLauncherState>().selected == target
    }

}

/// Result of the executable multi-provider shipping-host acceptance cycle.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedHostAcceptanceReport {
    pub completed: bool,
    pub route_stops: Vec<String>,
    pub title_zero_state_stops: u32,
    pub exit_requested: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl std::fmt::Display for SharedHostAcceptanceReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shared-host acceptance: completed={}, zero-state-stops={}, exit={}, routes={}",
            self.completed,
            self.title_zero_state_stops,
            self.exit_requested,
            self.route_stops.join(" -> "),
        )
    }
}

/// Execute startup -> launcher -> Ambition -> launcher -> Sanic -> launcher ->
/// Mary-O -> launcher -> Sanic -> launcher -> Exit through the exact shipping
/// composition. This is exposed to `run_game.sh -- --headless-acceptance-cycle`.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn run_shared_host_acceptance_cycle() -> SharedHostAcceptanceReport {
    use ambition_platformer2d::game_shell::{ShellCommand, ShellLauncherCommand, ShellRouter};
    use bevy::time::TimeUpdateStrategy;
    use shell_drive::*;
    use std::time::Duration;

    let mut app = build_visible_app(VisibleRenderMode::NoWindow, true);
    super::shell_host::compose_ambition_startup_sequence(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));

    let mut routes = Vec::new();
    let mut title_zero_state_stops = 0_u32;
    let launcher = super::shell_host::AMBITION_LAUNCHER_ROUTE;
    // The first hop plays the whole startup run-in before the launcher exists,
    // so budget it from the composed sequence rather than a constant that goes
    // stale the next time a card is added or retimed.
    let mut completed =
        shell_step_until_title_zero_state(&mut app, launcher);
    if completed {
        // The launch-to-title mark: a harness timestamps this line against
        // the process start.
        eprintln!("[acceptance] title ready: `{launcher}` is ready and no session exists");
        routes.push(launcher.to_owned());
        title_zero_state_stops += 1;
    }

    let ambition = ambition_content::provider::AMBITION_GAMEPLAY_ROUTE;
    #[cfg(feature = "hub_games")]
    use ambition_demo_sanic::provider::{SANIC_GAMEPLAY_ROUTE, SANIC_SELECT_ROUTE};
    // The row of the launcher, and the game that it leads to: Sanic starts at
    // his character select.
    let visits = [
        (ambition, ambition),
        #[cfg(feature = "hub_games")]
        (SANIC_SELECT_ROUTE, SANIC_GAMEPLAY_ROUTE),
        #[cfg(feature = "hub_games")]
        ("mary_o_gameplay", "mary_o_gameplay"),
        #[cfg(feature = "hub_games")]
        (SANIC_SELECT_ROUTE, SANIC_GAMEPLAY_ROUTE),
    ];
    for (row, route) in visits {
        if !completed {
            break;
        }
        completed = shell_select_launcher_route(&mut app, row);
        if !completed {
            break;
        }
        app.world_mut()
            .write_message(ShellLauncherCommand::LaunchSelected);
        completed = shell_step_until(&mut app, row);
        if completed && row != route {
            app.world_mut().write_message(ShellCommand::GoTo(route.into()));
            completed = shell_step_until(&mut app, route);
        }
        if !completed {
            break;
        }
        routes.push(route.to_owned());
        app.world_mut().write_message(ShellCommand::QuitToHome);
        completed = shell_step_until_title_zero_state(&mut app, launcher);
        if completed {
            routes.push(launcher.to_owned());
            title_zero_state_stops += 1;
        }
    }

    if completed {
        completed = shell_select_launcher_exit(&mut app);
        if completed {
            app.world_mut()
                .write_message(ShellLauncherCommand::LaunchSelected);
            for _ in 0..8 {
                app.update();
                if app.world().resource::<ShellRouter>().exit_requested {
                    break;
                }
            }
        }
    }
    let exit_requested = app.world().resource::<ShellRouter>().exit_requested;
    completed &= exit_requested && title_zero_state_stops == visits.len() as u32 + 1;

    SharedHostAcceptanceReport {
        completed,
        route_stops: routes,
        title_zero_state_stops,
        exit_requested,
    }
}

/// The app's Bevy plugins: the engine's `default_plugins`, less Bevy's render
/// debug overlay. `bevy_dev_tools` is here for the FPS counter and the
/// diagnostics panel; with `bevy_pbr` present, `DefaultPlugins` also adds
/// `RenderDebugOverlayPlugin`, which nothing here reads. Its `update_overlay`
/// queues an insert on every camera it has not seen, so a camera that a room
/// retirement despawns in that frame made the command panic, and its F1/F2
/// keys are the developer hotkeys' too.
#[cfg(feature = "render")]
fn host_default_plugins() -> bevy::app::PluginGroupBuilder {
    use bevy::dev_tools::render_debug::RenderDebugOverlayPlugin;
    let plugins = ambition_platformer2d::app::default_plugins();
    if plugins.contains::<RenderDebugOverlayPlugin>() {
        plugins.disable::<RenderDebugOverlayPlugin>()
    } else {
        plugins
    }
}

/// How [`build_visible_app`] creates its render surface.
///
/// Desktop-only: the browser build has exactly one surface (its `<canvas>`), so
/// `run_web` composes plugins directly rather than selecting a mode.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VisibleRenderMode {
    /// A real desktop window.
    Windowed,
    /// The full render graph with NO window and NO wgpu backend — the
    /// standard Bevy recipe for exercising the real presentation composition
    /// in tests/CI without a GPU or display server.
    ///
    /// `backends: None` OMITS THE RENDER APP. Nothing is ever drawn, so
    /// anything that needs pixels to exist — a screenshot, a readback, the
    /// tilemap spine — cannot work here and cannot be made to. That is not a
    /// limitation to route around; it is what this mode is. Use
    /// [`Self::OffscreenGpu`] when the output is an IMAGE.
    NoWindow,
    /// No window, but a REAL wgpu backend — so there IS a render app, the
    /// render graph runs, and a readback can complete.
    ///
    /// The difference from [`Self::NoWindow`] is one field (`backends`) and it
    /// is the whole difference between "composes the presentation" and
    /// "produces pixels". `capture_scene` has always built this shape by hand
    /// for ROOMS; naming it here is what lets a shell ROUTE — the launcher, the
    /// title cards, the versus stage and its HUD — be photographed through the
    /// same composition a player runs, which is the thing the room-only capture
    /// tool could never reach.
    ///
    /// Needs a working wgpu adapter, software or otherwise. A machine without
    /// one should use `NoWindow` and expect no image.
    OffscreenGpu,
}

/// Assemble the visible Ambition app — the ONE composition the desktop binary
/// runs and the rendered ownership tests drive.
///
/// `shell_hosted` no longer means what its name says, and the name is kept
/// on purpose. Since K2b both arms ARE shell-hosted; the flag only chooses the
/// INITIAL ROUTE — `true` boots the multi-game launcher, `false` boots straight
/// to gameplay, which is what `--direct` and every `--start-room` alias mean.
/// Renaming it would touch 33 call sites to restate a boolean whose two values
/// are unchanged, which is churn rather than clarity; this sentence is the fix.
///
/// Desktop-only: it reaches the filesystem asset root and the `game://` source
/// builder (both `not(wasm32)`) and disables the terminal Ctrl-C handler. Every
/// caller (`run_visible`, the shared-host headless + acceptance runners) is
/// already `not(wasm32)`; the browser entry is `run_web`.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn build_visible_app(render: VisibleRenderMode, shell_hosted: bool) -> App {
    build_visible_app_with(render, shell_hosted, |_| {})
}

/// The log filter this game runs with, and where a person changes it.
///
/// ⭐⭐ THE DEFAULT NAMES THE GAME'S OWN CHANNELS. Bevy's default filter is about
/// Bevy — it quiets `wgpu` and `naga` and says nothing about us — so the
/// engine's own diagnostic targets were on only for whoever knew to export
/// `RUST_LOG`. Jon, after a bug that took a play session to pin down: *"Can we
/// also make those mount and moves info logs enabled by default? … or maybe a
/// config file somewhere where it is very easy to set what you want the defaults
/// of the logging to be."* A log nobody can see by default is not a diagnostic.
///
/// ⭐ THREE PLACES, MOST SPECIFIC WINS:
///
/// 1. `RUST_LOG` — the one-off, unchanged from what everybody already expects.
/// 2. `log_filter.txt` at the repo/working root — the durable per-machine
///    answer, one line, no format to learn.
/// 3. [`DEFAULT_LOG_FILTER`] — what ships.
///
/// ⛔ A MISSING FILE IS NOT AN ERROR, and neither is an unreadable one: logging
/// configuration must never be a reason the game does not start.
///
/// ⚠ NOT gated off wasm, and it used to be by ACCIDENT: `build_visible_app_with`'s
/// doc block and its `cfg(not(wasm32))` had drifted up above this constant, so the
/// gate landed here and `run_web` — which installs [`ambition_log_plugin`] too —
/// could not resolve it. The three-place resolution above degrades correctly in a
/// browser on its own: no `RUST_LOG`, no readable file, so the shipped default wins.
const DEFAULT_LOG_FILTER: &str = concat!(
    "info,wgpu=error,naga=warn,",
    // The game's own channels, on by default because they exist to be read.
    "ambition::mount=info,ambition::moves=info",
);

/// Where a person writes their own filter. One line, `EnvFilter` syntax.
const LOG_FILTER_FILE: &str = "log_filter.txt";

fn resolved_log_filter() -> String {
    if let Ok(from_env) = std::env::var("RUST_LOG") {
        if !from_env.trim().is_empty() {
            return from_env;
        }
    }
    if let Ok(text) = std::fs::read_to_string(LOG_FILTER_FILE) {
        // Comments and blank lines, so the file can explain itself.
        let filter: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect();
        if !filter.is_empty() {
            return filter.join(",");
        }
    }
    DEFAULT_LOG_FILTER.to_string()
}

/// The IO task pool's thread count, if the environment asks for one.
///
/// ⭐ A MEASUREMENT KNOB FOR A DECODE-BOUND COVER. Bevy sizes the IO pool —
/// where every asset load, PNG decode included, runs — at 25% of cores,
/// clamped to at most FOUR (`bevy_app` `task_pool_plugin.rs`), so a 16-core
/// host decodes the hall's 434 MP on four threads. Jon's 2026-09-02 run
/// decoded 36 MP in 292 ms under the cover (~123 MP/s aggregate); at Full
/// that predicts a ~3.5 s hold, decode-bound, not ration-bound
/// (`asset-preparation-and-residency.md` §3). Threads taken here come out of
/// the compute pool, which a covered load does not need and an uncovered
/// frame does — so this is an A/B for the host walk, not a default.
///
/// ⛔ NOT A SIMULATION INPUT. Thread counts change when work lands, never what
/// it computes: every deterministic consumer reads assets by handle state,
/// not by arrival time. Unset — every shipped run — is Bevy's default.
pub const IO_THREADS_ENV: &str = "AMBITION_IO_THREADS";

/// The compute task pool's thread count, if the environment asks for one: the
/// threads that share the parallel loops of a frame. Unset is the count of the
/// engine, which is one. Like [`IO_THREADS_ENV`], it is for an A/B and is no
/// simulation input.
pub const COMPUTE_THREADS_ENV: &str = "AMBITION_COMPUTE_THREADS";

/// `"8"` → 8; blank, non-numeric or zero → `None` (a zero-thread IO pool would
/// never load anything and read like a hang, not like a knob).
pub(crate) fn pool_threads_from(raw: Option<&str>) -> Option<usize> {
    raw.and_then(|raw| raw.trim().parse::<usize>().ok())
        .filter(|threads| *threads >= 1)
}

/// The engine's threads (`ambition_platformer2d::app::task_pools`), with the
/// counts that the environment asks for.
pub(crate) fn ambition_task_pool_plugin() -> bevy::app::TaskPoolPlugin {
    let mut options = ambition_platformer2d::app::task_pools();
    if let Some(threads) = pool_threads_from(std::env::var(IO_THREADS_ENV).ok().as_deref()) {
        options.io.min_threads = threads;
        options.io.max_threads = threads;
        eprintln!(
            "[io-threads] {IO_THREADS_ENV}={threads}: the IO pool runs {threads} thread(s) \
             (Bevy's default is 25% of cores, at most 4)"
        );
    }
    if let Some(threads) = pool_threads_from(std::env::var(COMPUTE_THREADS_ENV).ok().as_deref()) {
        options.compute.min_threads = threads;
        options.compute.max_threads = threads;
        eprintln!("[compute-threads] {COMPUTE_THREADS_ENV}={threads}: the compute pool runs {threads} thread(s)");
    }
    bevy::app::TaskPoolPlugin {
        task_pool_options: options,
    }
}

/// The log plugin this game's compositions install. See [`DEFAULT_LOG_FILTER`].
pub(crate) fn ambition_log_plugin() -> bevy::log::LogPlugin {
    bevy::log::LogPlugin {
        filter: resolved_log_filter(),
        // The probe's span stack rides on this subscriber.
        #[cfg(feature = "perf_probe")]
        custom_layer: ambition_platformer2d::dev_tools::perf_probe::log_layer,
        ..bevy::log::LogPlugin::default()
    }
}

/// [`build_visible_app`], plus the ONE moment a caller can reach: after the App
/// exists, before the simulation plugin builds.
///
/// this exists because the alternative was a second app builder, and that fork cost five
/// bugs. `StartRoomOverride`, `StartRoomMustResolve`, `StartingCharacterOverride` and
/// `SeatsAMatchInsteadOfAHomeBody` are COMPOSITION INPUTS: `init_sandbox_resources` removes
/// them while the simulation plugin builds, so a caller who wants to set one has to write it
/// into a world that already exists and has not yet built that plugin. There was no such
/// moment.
///
/// a closure rather than a struct of known inputs. A struct would have to
/// enumerate the composition inputs, and the fifth one added elsewhere would not
/// be reachable here — which is the same "a caller cannot say this" hole, one
/// release later. The hook says *when*, and the resources say *what*.
///
/// It runs AFTER [`insert_starting_character_override`] reads
/// `AMBITION_START_CHARACTER`, so an explicit caller wins over the environment,
/// and after `AmbitionShellHosted`, so nothing here can be undone by the builder.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub fn build_visible_app_with(
    render: VisibleRenderMode,
    shell_hosted: bool,
    compose_inputs: impl FnOnce(&mut App),
) -> App {
    build_visible_app_for_project(render, shell_hosted, super::project::cli_project(), compose_inputs)
}

#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
pub(super) fn build_visible_app_for_project(
    render: VisibleRenderMode,
    shell_hosted: bool,
    project: Option<&super::project::Project>,
    compose_inputs: impl FnOnce(&mut App),
) -> App {
    let asset_config = GameAssetConfig::from_args();
    let asset_root = desktop_asset_root();
    match ambition_platformer2d::asset_manager::exe_bundle::ExeBundle::of_running_exe() {
        Some(bundle) => eprintln!(
            "ambition_app: assets = {} files inside {}",
            bundle.len(),
            bundle.file().display()
        ),
        None => eprintln!("ambition_app: asset root = {asset_root}"),
    }
    let mut app = App::new();
    // The simulation host, the boot curtain, and every other game-side choice
    // are made once for all platforms by `compose_ambition_visible_game` at the
    // end of this function. What is decided HERE is what a desktop host uniquely
    // answers for: which surface exists, and which side effects a non-session
    // process must not have.
    let direct_windowed = matches!(render, VisibleRenderMode::Windowed) && !shell_hosted;
    if matches!(
        render,
        VisibleRenderMode::NoWindow | VisibleRenderMode::OffscreenGpu
    ) {
        // Automated no-window hosts exercise the real ownership, resolver, and
        // playback-state path, but the final output side effect is recorded
        // instead of issuing Kira `play` commands to the user's speakers.
        app.insert_resource(ambition_platformer2d::audio::AudioOutputMode::Recording);
        // ...and the SAME rule for the other side effect a non-session App must not have: writing
        // the user's settings and save.
        //
        // that directory is per-USER, not per-checkout: every `app_it` test
        // shared three mutable files with every other test, every other
        // worktree, and every concurrent session on the machine. A headless
        // acceptance run could overwrite a real save.
        app.insert_resource(ambition_platformer2d::persistence::PersistenceRoot::isolated());
        // A windowless host has no display to pace against, so "real time" is not a thing it is
        // synchronising to — it is just whatever the machine was doing.
        //
        // `dev/journals/rollback-determinism-and-schedules.md` already states the lesson, and stating a lesson is what
        // a rule does instead of enforcing it.
        //
        // the same shape as the two above: a non-session App must not have
        // the side effect, so the HOST removes it once rather than 42 call sites
        // remembering to. A test that wants a different dt still inserts its own
        // — this is a default, not a lock.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
    }
    // The game's OWN asset source (`game://`): the content crate's assets
    // dir in a dev checkout, the shipped `assets/` dir otherwise. The
    // WorldManifest rows address their .ldtk files through it, so the
    // tile-render spine loads content-owned files without the engine's
    // asset root ever containing a world. Must register before
    // DefaultPlugins builds AssetPlugin.
    //
    // A PACKAGED GAME HOLDS ITS ASSET TREE INSIDE ITS OWN FILE
    // (`asset_manager::exe_bundle`). That tree is the one flat `assets/` tree
    // of a packaged build, so the default source and `game://` are the same
    // reader, and no root on the disk is read. `file_path` below is then not
    // used: the default source is registered here first.
    ambition_platformer2d::asset_manager::library_source::register_sources(&mut app, &asset_root);
    let game_root = if ambition_platformer2d::asset_manager::exe_bundle::ExeBundle::of_running_exe().is_some() {
        "assets".to_owned()
    } else { game_asset_root() };
    ambition_platformer2d::asset_manager::library_source::register_game_source(&mut app, "game", &game_root);
    if let Some(project) = project {
        project.register_world_asset_source(&mut app);
    }
    let plugins = host_default_plugins()
        .set(ambition_log_plugin())
        .set(ambition_task_pool_plugin())
        .set(bevy::asset::AssetPlugin {
            // See `desktop_asset_root`: post-bisection the binary's
            // crate has no assets/ tree; the canonical one lives with
            // the machinery lib.
            file_path: asset_root,
            ..default()
        });
    match render {
        VisibleRenderMode::Windowed => {
            // ⛔ THE WINDOWED HOST IS THE ONLY ONE THAT GETS A RECOVERY POLICY.
            // `NoWindow` has no render app to lose. `OffscreenGpu` is a capture
            // tool, and its right answer to a dead device is to fail the run
            // loudly rather than quietly rebuild one and hand back a picture of
            // something else. See `host::render_recovery` for what each error
            // category means and why `Ignore` appears nowhere.
            crate::host::render_recovery::install_render_recovery(&mut app);
            app.add_plugins(ambition_platformer2d::app::WindowOutlivesMonitorPlugin);
            app.add_plugins(plugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Ambition - Tangent Space Sandbox (Bevy)".into(),
                    resolution: WindowResolution::new(WINDOW_W, WINDOW_H),
                    // Direct entry exposes the window only after Startup has
                    // built an opaque loading surface. This prevents the OS
                    // compositor from briefly showing stale desktop pixels or
                    // an uninitialized swapchain. Shell-hosted startup keeps
                    // its existing visible route presentation.
                    visible: !direct_windowed,
                    resizable: true,
                    resize_constraints: WindowResizeConstraints {
                        min_width: 640.0,
                        min_height: 360.0,
                        ..default()
                    },
                    ..default()
                }),
                ..default()
            }));
        }
        VisibleRenderMode::NoWindow => {
            use bevy::render::settings::{RenderCreation, WgpuSettings};
            use bevy::render::RenderPlugin;
            use bevy::window::ExitCondition;
            app.add_plugins(
                plugins
                    // Tests build several Apps per process; the tracing
                    // subscriber is process-global.
                    .disable::<bevy::log::LogPlugin>()
                    // A test process builds several Apps. Ctrl+C ownership is
                    // process-global and belongs to executable hosts, not these
                    // manually stepped no-window Apps.
                    .disable::<bevy::app::TerminalCtrlCHandlerPlugin>()
                    // `backends: None` omits the RenderApp; disable plugins whose
                    // only job is to register extraction/render work there.
                    .disable::<bevy::core_pipeline::CorePipelinePlugin>()
                    .disable::<bevy::gizmos_render::GizmoRenderPlugin>()
                    .set(RenderPlugin {
                        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                            backends: None,
                            ..default()
                        })),
                        ..default()
                    })
                    .set(WindowPlugin {
                        primary_window: None,
                        exit_condition: ExitCondition::DontExit,
                        close_when_requested: false,
                        ..default()
                    })
                    // No window means no event loop; tests run off the main
                    // thread where winit refuses to initialize one.
                    .without_winit(),
            );
            // ⛔⛤ **BEVY INSTALLS THE RENDER-SYNC HOOKS AND OMITS THE RESOURCE
            // THEY READ WHEN THERE IS NO BACKEND — `Q114`, MEASURED 2026-09-13.**
            //
            // `RenderPlugin::build` adds `ExtractPlugin` — and with it
            // `SyncWorldPlugin`, which owns `PendingSyncEntity` — **only when a
            // backend is available**. It then adds `CameraPlugin`, `ViewPlugin`
            // and the rest UNCONDITIONALLY, and those register
            // `SyncComponentPlugin` REMOVE HOOKS that do
            // `world.resource_mut::<PendingSyncEntity>()`. ⇒ Under `backends:
            // None` the hooks exist and the resource does not, so **despawning a
            // camera panics**:
            //
            // ```text
            // bevy_render-0.19.1/src/sync_component.rs:55
            //   Requested resource bevy_render::sync_world::PendingSyncEntity
            //   does not exist in the `World`.
            // ```
            //
            // ⚠ **AND THE ROW THAT REPORTED THIS BLAMED THE WRONG THING, WHICH IS
            // WHY THE FIX LOOKED LIKE A MAINTAINER'S CALL.** `D-HEADLESS-DESPAWN`
            // read *"spawning a render-synced entity headless is fine; DESPAWNING
            // one is fatal"* and offered three options, two of which are about
            // which systems THIS composition installs. MEASURED at HEAD: a
            // `Sprite` carries `SyncToRenderWorld` and despawns fine, by both the
            // direct and the queued-command road. It is the CAMERA that panics,
            // through a hook `bevy_render` registers no matter what this profile
            // does. ⇒ Of the three options only *"install the resource"* is
            // implementable here at all; the other two are changes to bevy.
            //
            // ⭐ `SyncWorldPlugin` is public and trivial — one resource and two
            // observers — so this is the whole fix.
            //
            // ⚠ **WHAT IT COSTS, STATED RATHER THAN DISCOVERED LATER:**
            // `PendingSyncEntity` is drained by `entity_sync_system` in
            // `ExtractSchedule`, which lives in the render app this profile does
            // not have. So the queue GROWS with entity churn and is never read.
            // It is `pub(crate)` in `bevy_render`, so nothing here can clear it.
            // Bounded by churn rather than by frames, and a headless run that
            // spawns and despawns for long enough will hold one record per
            // event. That is a leak; it is also strictly better than a crash,
            // and it is the only lever this side of the boundary has.
            app.add_plugins(bevy::render::sync_world::SyncWorldPlugin);
        }
        VisibleRenderMode::OffscreenGpu => {
            use bevy::app::ScheduleRunnerPlugin;
            use bevy::window::ExitCondition;
            // The SAME recipe as NoWindow minus the one field that matters:
            // no `backends: None`, so wgpu picks a real adapter, the render app
            // exists, and a readback can complete. `CorePipelinePlugin` and
            // `GizmoRenderPlugin` stay ENABLED for the same reason — their work
            // has somewhere to go.
            app.add_plugins(
                plugins
                    .disable::<bevy::log::LogPlugin>()
                    .disable::<bevy::app::TerminalCtrlCHandlerPlugin>()
                    .set(WindowPlugin {
                        primary_window: None,
                        exit_condition: ExitCondition::DontExit,
                        close_when_requested: false,
                        ..default()
                    })
                    .without_winit(),
            );
            // Winit is the loop runner for a windowed app; without it `run()`
            // executes ONE update and exits, having drawn nothing. That is the
            // first thing the Z1 attempt tripped over, and it failed silently.
            app.add_plugins(ScheduleRunnerPlugin::run_loop(
                std::time::Duration::from_millis(0),
            ));
        }
    }
    // AND NOW THE PART THAT IS NOT DESKTOP BUSINESS. Everything above
    // chose a render surface; everything below is the game, and it is the SAME
    // game the browser runs. See `visible_composition` for why that is one
    // function and not a passage repeated per host.
    //
    // Host mode: the shell-routed multi-game title screen is the DEFAULT. Direct
    // development entry (straight into gameplay, no launcher) is host
    // configuration: `--direct`, or any explicit start-room request (the
    // run_game.sh mode aliases pass `--start-room`, and their intent is to land
    // in that room immediately).
    super::visible_composition::compose_ambition_visible_game(
        &mut app,
        super::visible_composition::VisibleGameSpec {
            shell_hosted,
            startup_loading_curtain: direct_windowed,
            asset_config,
        },
        move |app: &mut App| {
            if let Some(project) = project {
                project.compose(app).unwrap_or_else(|error| panic!("project \"{}\": {error}", project.name));
            }
            compose_inputs(app);
            // A hosted world's host or guest (`--host-world`, `--join-world`):
            // it chooses the simulation host, so it goes in before the
            // simulation plugins, like every other composition input.
            #[cfg(feature = "hosted_world")]
            match super::hosted_launch::hosted_launch_from(&std::env::args().collect::<Vec<_>>()) {
                Ok(Some(launch)) => super::hosted_launch::compose_hosted_world(app, launch),
                Ok(None) => {}
                Err(error) => {
                    eprintln!("ambition_app: {error}");
                    std::process::exit(2);
                }
            }
        },
    );
    // ⭐ FINISH THE PLUGINS. A no-window app is stepped with `App::update()`,
    // which never calls `Plugin::finish` — only a runner does — so everything a
    // plugin registers there was ABSENT from every test and headless host: the
    // `ImageLoader` above all (`ImagePlugin::finish`), which left every image
    // `Loading` forever, no room barrier able to open, and the whole asset
    // pipeline unmeasurable off-GPU. Finishing here makes the composition the
    // one a player runs, at the price that a caller may not add plugins after
    // this returns (use `compose_inputs`).
    if matches!(render, VisibleRenderMode::NoWindow) {
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
    }
    app
}

/// True when this process should boot straight into gameplay (the pre-shell
/// behavior): `--direct`, `AMBITION_DIRECT=1`, or an explicit start-room
/// request.
///
/// Desktop-only, like every other reader of the command line: a browser has no
/// argv to carry a development entry flag, so `run_web` never asks.
#[cfg(all(not(target_arch = "wasm32"), feature = "render"))]
fn cli_direct_entry() -> bool {
    if std::env::var("AMBITION_DIRECT").is_ok_and(|v| v == "1") {
        return true;
    }
    // A project that names its entry room starts in it.
    if super::project::cli_project().is_some_and(|project| project.entry_room.is_some() || project.worlds_root.is_some()) {
        return true;
    }
    std::env::args().any(|arg| {
        arg == "--direct"
            || arg == "--start-room"
            || arg.starts_with("--start-room=")
            || arg.starts_with("--start-milestone")
            || arg == "--room"
            || arg.starts_with("--room=")
    })
}

/// Build + run the visible Bevy app for a browser (wasm32) target.
///
/// This function is a PLATFORM FOUNDATION and nothing else. It answers the
/// three questions a browser host uniquely owns — which surface (the page's
/// `<canvas>`), which asset profile (the one its Cargo feature set was built
/// for), and how the app runs — and then hands off to
/// [`super::visible_composition::compose_ambition_visible_game`], the same
/// function the desktop builder calls.
///
/// A build gate proves *links*; nothing there proved *composes*.
///
/// It still bypasses every desktop-only branch in [`run_visible`]: no CLI
/// parsing (`std::env::args` is empty in the browser), no `DISPLAY` / Wayland
/// probe, and no headless fallback (the browser has no terminal to print to and
/// `process::exit` traps).
///
/// Audio, dev tools, the file watcher, mobile touch, and physics debris are
/// controlled by the Cargo feature set — build with
/// `--no-default-features --features web` (embedded core assets) or
/// `--features web_served_assets` (the full game over HTTP).
///
/// The `#[wasm_bindgen(start)]` shim that calls this lives in
/// `ambition_app::lib`'s root, behind the same `cfg(target_arch = "wasm32")` +
/// `feature = "web_platform"` gate.
#[cfg(all(target_arch = "wasm32", feature = "web_platform"))]
pub fn run_web() {
    let mut app = App::new();
    ambition_platformer2d::asset_manager::library_source::register_sources(&mut app, "assets");
    // THE `game://` SOURCE WAS NEVER REGISTERED HERE. The world manifest
    // addresses every `.ldtk` file as `game://worlds/<file>` (and the vanity card
    // its own art the same way), so on the browser those loads resolved through
    // a source that did not exist. `static_map` hid it for the worlds — the
    // embedded fallback answered instead — and nothing hid it for anything else.
    //
    // the two roots are ONE root here: a packaged build has had its roots MERGED
    // BY THE PACKAGER already (here, by `package_asset_guard.py compose`, which
    // publishes `web/assets/`). On wasm the platform reader is Bevy's HTTP
    // reader, fetching `/assets/<path>` from the page origin for both sources.
    //
    // Must register before DefaultPlugins builds AssetPlugin.
    ambition_platformer2d::asset_manager::library_source::register_game_source(&mut app, "game", "assets");
    app.add_plugins(
        host_default_plugins()
            .set(ambition_log_plugin())
            .set(bevy::asset::AssetPlugin {
                // NEVER PROBE FOR `.meta`, AND THIS IS NOT LOG HYGIENE.
                //
                // Bevy's default `AssetMetaCheck::Always` asks for `<path>.meta`
                // before every asset. This repo contains ZERO `.meta` files under
                // either asset root and generates none, so every one of those probes
                // is a request that cannot succeed — on the desktop a cheap failed
                // stat, in a browser a full HTTP round trip that 404s.
                //
                // the day this repo starts SHIPPING processed assets with meta
                // sidecars, this is the line that has to change — and the absence of
                // any `.meta` file is what makes it safe today, not a preference.
                meta_check: bevy::asset::AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Ambition - Tangent Space Sandbox (Web)".into(),
                    // The canvas selector matches `<canvas id="bevy">` in
                    // `game/ambition_app/web/index.html`. Without this Bevy
                    // would mint its own canvas and append it to <body>; pinning
                    // the selector lets the page own layout / sizing / focus.
                    canvas: Some("#bevy".to_string()),
                    // Resize the canvas to follow its CSS-styled parent. The
                    // template wraps the canvas in a full-viewport flexbox parent
                    // so this fills the page without needing a JS resize observer.
                    fit_canvas_to_parent: true,
                    // Don't let the canvas swallow the browser's own keyboard
                    // shortcuts; the page wants the user to be able to refresh /
                    // open devtools without leaving it.
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            }),
    );
    // GameAssetConfig defaults match the no-args desktop path — no
    // `std::env::args` parsing on the web because the browser provides
    // none and the helper hits stdlib paths that don't exist on wasm.
    let asset_config = GameAssetConfig::default();
    bevy::log::info!("web start: asset profile {}", asset_config.asset_profile.label());
    super::visible_composition::compose_ambition_visible_game(
        &mut app,
        super::visible_composition::VisibleGameSpec::browser(asset_config),
        |_| {},
    );
    #[cfg(feature = "web_audio")]
    browser_sound::install(&mut app);
    app.run();
}

/// Parse + validate the embedded LDtk world, build the `RoomSet`, and insert
/// the sim-required resources both visible and headless binaries need.
///
/// Both binaries call this after registering Bevy's plugin foundation
/// (DefaultPlugins or MinimalPlugins + AssetPlugin + StatesPlugin +
/// `init_state::<GameMode>`) and before the App-builder helpers.
///
/// Exits with status 2 on LDtk validation errors — invalid sandbox content
/// is a hard error per the LDtk authoring rules (see ADR 0009 + LDtk
/// authoring memory).
/// The start profile a typed `--start-profile NAME` asks for
/// (`data/start_profiles.ron`), if one does.
pub(super) fn cli_start_profile_arg() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse_start_profile_arg(&args)
}

pub(super) fn parse_start_profile_arg(args: &[String]) -> Option<String> {
    value_of(args, "--start-profile")
}

/// The milestone a typed `--start-milestone ID` begins the run at
/// (`data/milestones.ron`), if one does. The run does not write to the save.
pub(super) fn cli_start_milestone_arg() -> Option<String> {
    value_of(&std::env::args().skip(1).collect::<Vec<_>>(), "--start-milestone")
}

/// The value of `--name value` or `--name=value`.
fn value_of(args: &[String], name: &str) -> Option<String> {
    args.iter().enumerate().find_map(|(index, arg)| match arg.strip_prefix(name)? {
        "" => args.get(index + 1).cloned(),
        rest => rest.strip_prefix('=').map(str::to_owned),
    })
}

pub(super) fn cli_start_room_arg() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse_start_room_arg(&args)
}

pub(super) fn parse_start_room_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--start-room" | "--room" => {
                return args.get(i + 1).cloned();
            }
            arg if arg.starts_with("--start-room=") => {
                return Some(arg.trim_start_matches("--start-room=").to_string());
            }
            arg if arg.starts_with("--room=") => {
                return Some(arg.trim_start_matches("--room=").to_string());
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod cli_arg_tests {
    use super::parse_start_room_arg;

    fn args(slice: &[&str]) -> Vec<String> {
        slice.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_start_room_flag_returns_none() {
        assert_eq!(parse_start_room_arg(&args(&[])), None);
        assert_eq!(parse_start_room_arg(&args(&["--no-assets"])), None);
    }

    #[test]
    fn start_room_space_form() {
        assert_eq!(
            parse_start_room_arg(&args(&["--start-room", "goblin_encounter"])),
            Some("goblin_encounter".to_string())
        );
        assert_eq!(
            parse_start_room_arg(&args(&["--room", "central_hub_main"])),
            Some("central_hub_main".to_string())
        );
    }

    #[test]
    fn start_room_equals_form() {
        assert_eq!(
            parse_start_room_arg(&args(&["--start-room=water_world"])),
            Some("water_world".to_string())
        );
        assert_eq!(
            parse_start_room_arg(&args(&["--room=basement_boss"])),
            Some("basement_boss".to_string())
        );
    }

    #[test]
    fn start_room_first_match_wins() {
        // If both --start-room and --room are provided, the first one
        // in arg order wins. Bevy's own arg parsing leaves both alone.
        assert_eq!(
            parse_start_room_arg(&args(&["--room", "a", "--start-room", "b"])),
            Some("a".to_string())
        );
    }

    #[test]
    fn start_room_without_value_returns_none() {
        // Trailing flag with no value: don't crash, just return None.
        assert_eq!(parse_start_room_arg(&args(&["--start-room"])), None);
    }
}

#[cfg(test)]
mod io_threads_tests {
    /// The IO-threads knob: a count is a count, and nothing else is one — a
    /// zero would be an IO pool that never loads, indistinguishable from a hang.
    #[test]
    fn the_io_threads_knob_takes_a_positive_count_and_nothing_else() {
        assert_eq!(super::pool_threads_from(Some("8")), Some(8));
        assert_eq!(super::pool_threads_from(Some(" 2 ")), Some(2));
        for raw in [None, Some(""), Some("0"), Some("four"), Some("-1"), Some("2.5")] {
            assert_eq!(super::pool_threads_from(raw), None, "{raw:?}");
        }
    }
}

/// Leave winit out of a plugin group. A build with no platform feature has
/// no winit in its Bevy and so none to leave out.
trait WithoutWinit {
    fn without_winit(self) -> Self;
}

impl WithoutWinit for bevy::app::PluginGroupBuilder {
    fn without_winit(self) -> Self {
        #[cfg(any(feature = "desktop_platform", feature = "android_platform", feature = "web_platform"))]
        return self.disable::<bevy::winit::WinitPlugin>();
        #[cfg(not(any(feature = "desktop_platform", feature = "android_platform", feature = "web_platform")))]
        self
    }
}

#[cfg(all(target_arch = "wasm32", feature = "web_platform", feature = "web_audio"))]
mod browser_sound {
    use ambition_platformer2d::audio::web_unlock::BrowserAudioStartup;
    use ambition_platformer2d::persistence::settings::UserSettings;
    use bevy::prelude::*;
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = ambitionAudioStatus)]
        fn audio_status(waiting: bool, effects: bool, music: bool, failed: bool) -> u32;
    }

    pub(super) fn install(app: &mut App) {
        if let Some(demo) = ambition_content::worlds::distribution() {
            app.insert_resource(ambition_platformer2d::world_flow::TitleRoomMusic {
                provider_id: ambition_content::AMBITION_CONTENT_PROVIDER.into(),
                room_id: demo.spec.entry_room.clone(),
                track: demo.entry_track.clone(),
            });
        }
        app.init_resource::<BrowserAudioStartup>()
            .add_systems(PreUpdate, poll);
    }

    fn poll(mut state: ResMut<BrowserAudioStartup>, mut settings: ResMut<UserSettings>) {
        let flags = audio_status(
            state.waiting, state.bank_pending, state.music_pending, state.failed,
        );
        if flags & 4 != 0 && !settings.audio.muted {
            settings.audio.toggle_mute();
        }
        let audio = &settings.audio;
        let muted = audio.muted || audio.master_volume <= 0.;
        *state = BrowserAudioStartup {
            running: flags & 1 != 0,
            retry: flags & 2 != 0,
            skip_music: muted || audio.music_volume <= 0.,
            skip_effects: muted || audio.sfx_volume <= 0.,
            ..default()
        };
    }
}
