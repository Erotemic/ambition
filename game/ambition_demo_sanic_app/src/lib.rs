//! See `main.rs` for the doctrine this file encodes.

use bevy::prelude::*;
use ambition_platformer2d::app::{GameModule, ModuleDraft, PlatformerApp};

// `perf_probe` counts allocations per tracing span. Declared in the lib so
// every binary of this package gets it.
#[cfg(feature = "perf_probe")]
#[global_allocator]
static GLOBAL_ALLOCATOR: ambition_platformer2d::app::CountingAlloc<
    std::alloc::System,
> = ambition_platformer2d::app::CountingAlloc::new(std::alloc::System);

/// Assemble the demo: foundation + the engine group + the host group + the Sanic
/// experience under a standalone shell host. Zero engine edits, zero
/// `ambition_app`.
///
/// The shell owns entry: `initial_route = sanic_gameplay` (direct standalone
/// entry) and `home_route = sanic_launcher`, so a `QuitToHome` returns to a
/// Sanic-only launcher and a relaunch rebuilds a fresh, scope-clean session. The
/// SAME [`SanicExperiencePlugin`] powers direct entry and launcher relaunch.
///
/// Headless-foundation here; a windowed shell swaps that one call for
/// `DefaultPlugins` + `ambition_platformer2d::engine::init_engine_states`.
pub fn build_demo_app() -> App {
    build_demo_app_with_home(ambition_demo_sanic::SANIC_LAUNCHER_ROUTE)
}

/// The same standalone Sanic host, but with an explicitly named home route.
///
/// Exposed so a lifecycle test can build a SECOND host from the identical
/// provider and prove that `QuitToHome` resolves relative to whichever home this
/// host declared — the provider never names either launcher.
pub fn build_demo_app_with_home(home_route: &str) -> App {
    game(PlatformerApp::headless(), home_route).build()
}

struct Sanic<'a> {
    home: &'a str,
}

impl GameModule for Sanic<'_> {
    fn define(&self, module: &mut ModuleDraft) {
        module.experience(ambition_demo_sanic::SANIC_EXPERIENCE)
            .launcher_route(self.home)
            .gameplay_route(ambition_demo_sanic::SANIC_GAMEPLAY_ROUTE)
            .content_pack(&ambition_demo_sanic::pack::PACK)
            .room(ambition_demo_sanic::sanic_starting_room_metadata())
            .capability(ambition_input_opinions::install)
            .capability(ambition_demo_sanic::SanicExperiencePlugin);
    }
}

fn game(host: PlatformerApp, home: &str) -> PlatformerApp {
    use ambition_platformer2d::effects::{FrontendAudioProfile, sound_ids};
    let menu = FrontendAudioProfile::new(ambition_demo_sanic::SANIC_EXPERIENCE)
        .with_sfx([sound_ids::UI_MENU_MOVE, sound_ids::UI_MENU_ACCEPT, sound_ids::UI_MENU_BACK]);
    host.profile(ENGINE_PROFILE).frontend_audio(menu).mount(Sanic { home })
}

/// Open the character selector in a window. A scripted run starts in the level.
#[cfg(feature = "visible")]
pub fn build_windowed_demo_app(render: RenderMode) -> App {
    let initial_route = if matches!(render, RenderMode::Windowed)
        && ambition_platformer2d::scripted_input::autoplay_from_env().is_none()
    {
        ambition_demo_sanic::SANIC_SELECT_ROUTE
    } else {
        ambition_demo_sanic::SANIC_GAMEPLAY_ROUTE
    };
    build_windowed_demo_app_at(render, ambition_demo_sanic::SANIC_LAUNCHER_ROUTE, initial_route)
}

/// The windowed host with an explicitly named home route.
///
/// a capture needs the GAMEPLAY route, not the launcher — booting the
/// default home and counting frames photographs a menu. Mary-O's binary learned
/// this by writing a blank file first.
#[cfg(all(feature = "visible", not(target_arch = "wasm32")))]
pub fn build_windowed_demo_app_with_home(render: RenderMode, home_route: &str) -> App {
    build_windowed_demo_app_at(render, home_route, ambition_demo_sanic::SANIC_GAMEPLAY_ROUTE)
}

#[cfg(feature = "visible")]
fn build_windowed_demo_app_at(render: RenderMode, home_route: &str, initial_route: &str) -> App {
    let host = PlatformerApp::windowed("Sanic");
    let host = match render {
        RenderMode::Windowed => host,
        RenderMode::Headless => host.without_gpu(),
        RenderMode::OffscreenGpu => host.offscreen(),
    };
    let mut app = game(host, home_route).start_at_route(initial_route).build();
    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(ambition_platformer2d::windowed_host::VsyncPlugin);
    ambition_menu_opinions::install_standalone(
        &mut app,
        matches!(render, RenderMode::Windowed).then_some("sanic"),
        cfg!(feature = "desktop"),
    );
    app.insert_resource(ClearColor(Color::srgb(0.025, 0.045, 0.09)));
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
    /// No window and a REAL backend — the mode that produces pixels without
    /// a display. `Headless` cannot: it sets `backends: None`, so there is no
    /// RenderApp and nothing to read a texture out of. See
    /// `ambition_render::capture` and Mary-O's identical variant.
    OffscreenGpu,
}
#[cfg(all(test, feature = "visible", not(target_arch = "wasm32")))]
mod tests {
    #[test]
    fn headless_demo_uses_the_device_free_recording_audio_backend() {
        let app = super::build_windowed_demo_app(super::RenderMode::Headless);
        let backend = app
            .world()
            .resource::<ambition_platformer2d::effects::AudioBackendState>();
        assert_eq!(
            backend.mode,
            ambition_platformer2d::effects::AudioOutputMode::Recording
        );
        assert!(!backend.device_backend_installed);
    }

    #[test]
    fn published_local_sanic_forms_bind_through_game_assets() {
        let forms = [
            (ambition_demo_sanic::SANIC_CHARACTER_ID, "sanic_spritesheet"),
            (
                ambition_demo_sanic::SUPER_SANIC_CHARACTER_ID,
                "super_sanic_spritesheet",
            ),
        ];
        let mut app = super::build_windowed_demo_app(super::RenderMode::Headless);
        // Start the asset pipeline without advancing session activation.
        // The selected library owns each form's source paths.
        app.finish();
        app.cleanup();
        app.world_mut().run_schedule(bevy::app::Startup);
        // Both forms must be DECLARED, then materialize through the ENGINE.
        let declared: Vec<String> = {
            let assets = app
                .world()
                .resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssets>();
            assets
                .characters
                .declared_character_ids()
                .into_iter()
                .map(str::to_string)
                .collect()
        };
        for (character_id, _) in forms {
            assert!(
                declared.iter().any(|id| id == character_id),
                "published {character_id} must be declared for materialization \
                 (declared: {declared:?})"
            );
        }

        // Demand both forms and wait for the engine to report each outcome.
        {
            let mut demand =
                app.world_mut()
                    .resource_mut::<ambition_platformer2d::characters::load_demand::CharacterLoadDemand>();
            for (character_id, _) in forms {
                demand.request(character_id);
            }
        }
        for _ in 0..64 {
            app.update();
            let states = app
                .world()
                .resource::<ambition_platformer2d::assets::materialization::CharacterLoadStates>(
            );
            if forms.iter().all(|(id, _)| {
                states.outcome(id).is_some()
            }) {
                break;
            }
        }

        let states = app
            .world()
            .resource::<ambition_platformer2d::assets::materialization::CharacterLoadStates>(
        );
        for (character_id, sheet_stem) in forms {
            assert_eq!(
                states.outcome(character_id),
                Some(ambition_platformer2d::assets::materialization::CharacterLoadOutcome::Ready),
                "published {sheet_stem}.png + .ron must materialize for {character_id}"
            );
        }
        let assets = app
            .world()
            .resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssets>();
        for (character_id, _) in forms {
            assert!(
                assets.characters.sheet(character_id).is_some(),
                "{character_id} must resolve a decoded sheet after materialization"
            );
        }
    }
}

/// The engine this game runs on: the `level-platformer` profile, which leaves
/// out dialogue, named boss encounters and held use. His badniks are enemy
/// bodies and his spin dash is his own rule.
/// Both host builders in this file use it, and they admit the game's pack
/// against what the profile installs: a pack that needs an omitted capability
/// is a composition fault, refused before the first frame.
pub const ENGINE_PROFILE: ambition_platformer2d::app::profile::EngineProfile =
    ambition_platformer2d::app::profile::LEVEL_PLATFORMER;
