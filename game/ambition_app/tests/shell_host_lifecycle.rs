//! X0 — the full multi-game host lifecycle, headless.
//!
//! Drives the REAL Ambition shell-host composition (the same
//! `compose_ambition_shell_host` the visible binary uses) through the whole
//! required acceptance sequence:
//!
//! ```text
//! launcher → Sanic → launcher → Mary-O → launcher
//!          → Ambition → launcher → Sanic (fresh) → launcher → Exit
//! ```
//!
//! At every home visit it asserts the zero-state contract (no session, no
//! session entities, no player, no audio authority, frozen sim timeline) and
//! at every activation the identity contract (correct provider, exactly one
//! player wearing the provider's character, the provider's room/world
//! authority, the provider's audio selection, a NEVER-reused session scope).
//!
//! This is not a shell-only mock: Ambition's activation lowers the real LDtk
//! `central_hub_complex` into a session-scoped simulation world, and the two
//! demo providers run their real generated worlds — all in ONE App.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use bevy::asset::AssetPlugin;
use bevy::ecs::system::RunSystemOnce;
use bevy::image::ImagePlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::transform::TransformPlugin;
use bevy::MinimalPlugins;

use ambition_app::app::shell_host;
use ambition_platformer2d::audio::selection::ActiveAudioSelection;
use ambition_platformer2d::game_shell::{
    ActiveGameplaySession, ShellCommand, ShellHoldId, ShellLauncherCommand, ShellRouteHolds,
    ShellRouter,
};
use ambition_platformer2d::platformer::lifecycle::{
    session_world_component, session_world_entity, ActiveSessionScope, SessionRoot, SessionScopeId,
    SessionScopedEntity, SessionWorldMut,
};
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use ambition_platformer2d::world::rooms::RoomSet;

/// The shipped shell host, headless, under an EXPLICIT simulation host.
///
/// ⛔⛔ THE HOST IS NOT A DETAIL OF THE FIXTURE. This walk ran only under
/// [`SimulationHost::RenderFrame`] for its whole life, which means GGRS was
/// never installed and the entire class of cross-session rollback contamination
/// was structurally invisible to the one test that walks every game in
/// sequence. `SimulationHost::Rollback` is what the visible binary actually
/// composes (`visible_composition.rs`), so the render-frame arm is the
/// approximation, not the other way round.
fn shell_host_app_hosted_by(host: ambition_platformer2d::runtime::SimulationHost) -> App {
    shell_host_app_started_in(host, Some(crate::common::SANDBOX_HUB))
}

/// The same host, with Ambition's start room PINNED.
///
/// ⛔ A ROOM IS A POPULATION, WHICH IS WHY A WITNESS NEEDS THIS. Several
/// rollback registrations only ever have carriers in a room that authors them —
/// `portal.placed` needs a fixed portal, `feature.hazard` a hazard block — so an
/// arm that walks only the authored start room reports agreement about rows that
/// were never present. Measured 2026-09-17: six of S7's twelve sharp rows carried
/// state from the authored start room, and the six silent ones were not evidence
/// of anything.
///
/// ⛔ `StartRoomMustResolve` travels with the override, always. A programmatic
/// override that does not resolve falls back to the authored start room and says
/// so only in a log line, so a renamed room would leave this comparing two hosts
/// somewhere neither of them asked for — which is the failure `capture_scene`
/// already paid for once.
fn shell_host_app_started_in(
    host: ambition_platformer2d::runtime::SimulationHost,
    room: Option<&str>,
) -> App {
    shell_host_app_composed_by(host, room, shell_host::compose_ambition_shell_host)
}

/// The same host, with the composer stated. Every walk but one uses the
/// shipped composer; see [`RetirementOrder::LocalSessionOwnerFirst`].
fn shell_host_app_composed_by(
    host: ambition_platformer2d::runtime::SimulationHost,
    room: Option<&str>,
    compose: fn(&mut App),
) -> App {
    use ambition_platformer2d::runtime::SimulationHostAppExt as _;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    // PINNED, because `app.update()` is otherwise a unit of WALL CLOCK — and a
    // rollback host derives its tick count from elapsed time, so an unpinned
    // clock advances the GGRS timeline zero frames in a headless walk.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.add_plugins(AssetPlugin::default());
    app.add_plugins(ImagePlugin::default());
    app.add_plugins(TransformPlugin);
    app.add_plugins(StatesPlugin);
    app.init_state::<ambition_platformer2d::platformer::schedule::GameMode>();
    // Host configuration FIRST: the startup constructors consult it.
    app.insert_resource(shell_host::AmbitionShellHosted);
    // Before `init_sandbox_resources`, which is what consumes both.
    if let Some(room) = room {
        app.insert_resource(ambition_app::app::StartRoomOverride(room.to_string()));
        app.insert_resource(ambition_app::app::StartRoomMustResolve);
    }
    ambition_app::app::init_sandbox_resources(&mut app);
    // Bevy seals the simulation schedule when the first simulation plugin
    // registers, so the host is chosen before `add_simulation_plugins` — the
    // same deadline `visible_composition.rs` documents.
    app.set_simulation_host(host);
    ambition_app::app::add_simulation_plugins(&mut app);
    compose(&mut app);
    app
}

fn shell_host_app() -> App {
    shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::RenderFrame)
}

#[test]
fn sanic_stays_above_the_floor_after_a_hosted_pit_death() {
    use ambition_platformer2d::engine_core as ae;
    use ambition_platformer2d::platformer::lifecycle::LiveRoomInstance;
    use ambition_platformer2d::session::sole_live_room_component;
    let mut app = shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
    settle(&mut app);
    launch_sanic_default(&mut app);
    for _ in 0..120 { app.update(); }
    let room = sole_live_room_component::<ae::RoomGeometry>(app.world()).unwrap().0.clone();
    for rolled in [false, true] {
        let before = *sole_live_room_component::<LiveRoomInstance>(app.world()).unwrap();
        let world = app.world_mut();
        if rolled {
            let mut bodies = world.query_filtered::<(Entity, &mut ae::BodyKinematics), With<PrimaryPlayer>>();
            let (entity, mut body) = bodies.single_mut(world).unwrap();
            body.canonical_size = ambition_demo_sanic::ball_dash::spin_dash_tuning_of(ambition_demo_sanic::pack::PACK.prepared()).ball_size();
            world.entity_mut(entity).insert(ambition_demo_sanic::ball_dash::Rolling {
                ends: ambition_demo_sanic::ball_dash::RollEnd::Landing,
            });
        }
        let mut bodies = world.query_filtered::<(ae::BodyClusterQueryData,
            &mut ambition_platformer2d::actor::MotionModel), With<PrimaryPlayer>>();
        let (mut clusters, mut model) = bodies.single_mut(world).unwrap();
        ae::movement::transit_body(&mut model, &mut clusters.as_clusters_mut(),
            Vec2::new(room.spawn.x, room.size.y + room.edges.fall * 0.5),
            ae::movement::TransitVelocity::Zero);
        let mut replayed = None;
        for _ in 0..600 {
            app.update();
            let current = *sole_live_room_component::<LiveRoomInstance>(app.world()).unwrap();
            if current != before { replayed = Some(current); break; }
        }
        let replayed = replayed.expect("the pit death must replay the act");
        for _ in 0..300 {
            app.update();
            assert_eq!(*sole_live_room_component::<LiveRoomInstance>(app.world()).unwrap(), replayed,
                "an idle respawn must not enter another death loop");
            let world = app.world_mut();
            let mut bodies = world.query_filtered::<&ae::BodyKinematics, With<PrimaryPlayer>>();
            let body = bodies.single(world).unwrap();
            assert!(body.pos.distance(room.spawn) < 96.0,
                "Sanic must remain at the supported spawn (rolled={rolled}): {:?}, spawn {:?}", body.pos, room.spawn);
        }
    }
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

fn active_route(app: &App) -> Option<String> {
    app.world()
        .resource::<ShellRouter>()
        .active
        .as_ref()
        .map(|active| active.route_id.as_str().to_owned())
}

fn live_scope(app: &App) -> Option<SessionScopeId> {
    app.world().resource::<ActiveSessionScope>().current()
}

fn primary_players(app: &mut App) -> usize {
    let mut query = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryPlayer>>();
    query.iter(app.world()).count()
}

fn session_entities(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&SessionScopedEntity>();
    query.iter(app.world()).count()
}

fn session_roots(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&SessionRoot>();
    query.iter(app.world()).count()
}

fn live_room_set(app: &App) -> &RoomSet {
    session_world_component::<RoomSet>(app.world()).expect("one exact live session room set")
}

fn live_room_spec(app: &App) -> &ambition_platformer2d::world::rooms::RoomSpec {
    ambition_platformer2d::world::rooms::sole_live_room_spec(app.world())
        .expect("one live room seated with its definition")
}

fn sim_tick(app: &App) -> u64 {
    app.world()
        .resource::<ambition_platformer2d::runtime::SimTick>()
        .0
}

fn worn_character(app: &mut App) -> Option<String> {
    let mut query = app
        .world_mut()
        .query_filtered::<&ambition_platformer2d::characters::actor::CharacterForm, With<PrimaryPlayer>>();
    query
        .iter(app.world())
        .next()
        .map(|worn| worn.id().to_owned())
}

/// The home/title zero-state contract.
fn assert_home(app: &mut App, context: &str) {
    assert_eq!(
        active_route(app),
        Some(shell_host::AMBITION_LAUNCHER_ROUTE.to_owned()),
        "{context}: the launcher is the active route"
    );
    assert!(
        app.world().resource::<ActiveGameplaySession>().0.is_none(),
        "{context}: no active gameplay session at home"
    );
    // Structural (not merely gated) absence of world authority: the session is
    // the canonical world reference-holder, and there is no session at home.
    assert!(
        app.world()
            .resource::<ActiveGameplaySession>()
            .active_world_entity()
            .is_none(),
        "{context}: no active gameplay-world authority at home (session owns the world ref)"
    );
    assert!(
        session_world_entity(app.world()).is_none(),
        "{context}: no canonical session-world root exists at home"
    );
    assert_eq!(
        session_roots(app),
        0,
        "{context}: title structurally exposes no gameplay-world authority"
    );
    assert!(
        app.world()
            .resource::<ambition_platformer2d::game_shell::PreparedSessionRegistry>()
            .is_empty(),
        "{context}: no prepared-session publication remains"
    );
    assert!(
        app.world()
            .resource::<ambition_platformer2d::load::LoadCoordinator>()
            .is_empty(),
        "{context}: no provider load transaction remains"
    );
    assert_eq!(live_scope(app), None, "{context}: no live session scope");
    assert_eq!(
        session_entities(app),
        0,
        "{context}: zero session-scoped entities at home"
    );
    assert_eq!(primary_players(app), 0, "{context}: zero players at home");
    let selection = app.world().resource::<ActiveAudioSelection>();
    assert!(
        matches!(
            selection.owner(),
            Some(ambition_platformer2d::sfx::AudioContextOwner::Frontend(_))
        ),
        "{context}: the exact launcher activation owns frontend audio"
    );
    // No title-track assertion here on purpose. `preferred_track()` and the
    // music authority are both BUILT from `FrontendAudioProfile::title_track`,
    // so comparing them to it only proves one field can be read through two
    // accessors. What this test is actually about is ownership — asserted above
    // and below: the exact launcher activation owns frontend audio, and menu
    // SFX are authorized without granting gameplay SFX. Whether the configured
    // theme reaches the speakers is proven end-to-end in
    // `shell_host_rendered::provider_relative_music_drives_the_base_channel`,
    // which drives the real director and reads the base channel.
    assert!(
        selection
            .sfx_authority()
            .allows(ambition_platformer2d::sfx::ids::UI_MENU_MOVE),
        "{context}: frontend menu SFX are authorized without granting gameplay SFX"
    );
    // The simulation — its tick timeline included — sleeps at the title.
    let frozen = sim_tick(app);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        sim_tick(app),
        frozen,
        "{context}: the sim timeline is frozen at home"
    );
}

/// Select the launcher entry at `index` (registration order:
/// Ambition, Sanic, Mary-O, Smash, Versus, Exit) and confirm it.
/// Launcher rows = registered experience entries + built-in host actions (the
/// Exit row, when the host shows it). Derived, never a literal.
fn launcher_row_count(app: &App) -> usize {
    use ambition_platformer2d::game_shell::{ShellExperienceRegistry, ShellLauncherPresentation};
    let experiences = app.world().resource::<ShellExperienceRegistry>().launch_entries().len();
    let exit = app
        .world()
        .resource::<ShellLauncherPresentation>()
        .exit_label
        .is_some() as usize;
    experiences + exit
}

fn launch_entry(app: &mut App, index: usize) {
    select_entry(app, index);
    app.world_mut()
        .write_message(ShellLauncherCommand::LaunchSelected);
    settle(app);
}

/// Launch the row with this LABEL.
///
/// A label is what the walk actually means, it survives reordering, and it makes
/// the panic name the game somebody was looking for.
fn launch_labeled(app: &mut App, label: &str) {
    let index = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .iter()
        .position(|entry| entry.label == label)
        .unwrap_or_else(|| {
            let offered: Vec<String> = app
                .world()
                .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
                .launch_entries()
                .into_iter()
                .map(|entry| entry.label)
                .collect();
            panic!("the launcher offers no `{label}` row; it offers {offered:?}")
        });
    launch_entry(app, index);
}

fn launch_sanic_default(app: &mut App) {
    use ambition_platformer2d::input::MenuControlFrame;

    launch_labeled(app, "Sanic");
    assert_eq!(active_route(app).as_deref(), Some(ambition_demo_sanic::SANIC_SELECT_ROUTE));
    app.world_mut().insert_resource(MenuControlFrame { select: true, ..default() });
    app.update();
    app.world_mut().remove_resource::<MenuControlFrame>();
    settle(app);
}

/// Move the launcher cursor to `index` and prove it arrived, without launching.
///
/// See the exit block in the lifecycle walk.
fn select_entry(app: &mut App, index: usize) {
    // Reset the cursor to the top deterministically, then walk down.
    for _ in 0..8 {
        app.world_mut().write_message(ShellLauncherCommand::Next);
        app.update();
    }
    // Simpler and exact: read-modify via commands only — set with Previous presses to index 0
    // (wrapping), so compute walk from current selection.
    let current = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellLauncherState>()
        .selected;
    // Derive the row count from the registered entries plus the built-in host
    // actions (the Exit row), never a hard-coded literal — adding a provider or
    // toggling Exit must not silently desync this walk.
    let total = launcher_row_count(app);
    let steps = (index + total - current % total) % total;
    for _ in 0..steps {
        app.world_mut().write_message(ShellLauncherCommand::Next);
        app.update();
    }
    assert_eq!(
        app.world()
            .resource::<ambition_platformer2d::game_shell::ShellLauncherState>()
            .selected,
        index,
        "launcher cursor reached entry {index}"
    );
}

/// The in-session identity contract. Returns the session's scope for
/// freshness comparisons.
fn assert_in_game(
    app: &mut App,
    route: &str,
    experience: &str,
    worn: Option<&str>,
    audio_provider: &str,
    context: &str,
) -> SessionScopeId {
    assert_eq!(
        active_route(app),
        Some(route.to_owned()),
        "{context}: gameplay route active"
    );
    let session = app.world().resource::<ActiveGameplaySession>();
    let instance = session.0.as_ref().unwrap_or_else(|| {
        panic!("{context}: a gameplay session is active");
    });
    assert_eq!(
        instance.activation.experience_id.as_str(),
        experience,
        "{context}: session belongs to the selected provider"
    );
    let scope = instance.scope;
    // The exact session root is the sole live world authority. Its RoomSet
    // component names THIS activation's active room; no resident projection
    // exists to retain stale state across providers.
    let world_entity = session
        .active_world_entity()
        .unwrap_or_else(|| panic!("{context}: the session owns a live world entity"));
    assert_eq!(
        session_world_entity(app.world()),
        Some(world_entity),
        "{context}: the active session owns the unique canonical world root"
    );
    let live_definition = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world()).cloned()
        .unwrap_or_else(|| panic!("{context}: the live room root carries its definition"));
    let session_room = app
        .world()
        .get::<RoomSet>(world_entity)
        .unwrap_or_else(|| panic!("{context}: the live root carries RoomSet authority"))
        .spec(&live_definition)
        .id
        .clone();
    let prepared = app
        .world()
        .get::<ambition_platformer2d::runtime::PreparedContent>(world_entity)
        .unwrap_or_else(|| {
            panic!("{context}: the live root owns exact immutable prepared content")
        });
    let prepared_identity = app
        .world()
        .get::<ambition_platformer2d::runtime::PreparedContentIdentity>(world_entity)
        .copied()
        .unwrap_or_else(|| panic!("{context}: the live root exposes exact content identity"));
    assert_eq!(
        prepared.identity(),
        prepared_identity,
        "{context}: inspectable identity describes the exact prepared object",
    );
    assert_eq!(
        prepared.source().catalogs().world_provider.as_str(),
        experience,
        "{context}: prepared world ownership matches the activated provider",
    );
    assert_eq!(
        prepared.snapshot_schema(),
        app.world()
            .resource::<ambition_platformer2d::rollback::RollbackRegistry>()
            .schema_fingerprint(),
        "{context}: prepared content is bound to the active GGRS rollback schema",
    );
    assert_eq!(
        session_room,
        live_room_spec(app).id,
        "{context}: every reader observes the same root component"
    );
    assert_eq!(
        session_roots(app),
        1,
        "{context}: exactly one canonical session-world root exists"
    );
    assert_eq!(
        live_scope(app),
        Some(scope),
        "{context}: the live spawn scope is the session's"
    );
    assert_eq!(
        primary_players(app),
        1,
        "{context}: exactly one player in gameplay"
    );
    if let Some(expected_worn) = worn {
        assert_eq!(
            worn_character(app).as_deref(),
            Some(expected_worn),
            "{context}: the player wears the provider's character"
        );
    }
    let selection = app.world().resource::<ActiveAudioSelection>();
    assert_eq!(
        selection.provider_id(),
        Some(audio_provider),
        "{context}: the provider owns audio playback"
    );
    // Authority is the PERMISSION the music director enforces, not merely a
    // selection label. A session that authored music governs exactly its own
    // tracks; a music-less provider is deliberate silence (never "retain the
    // previous provider's track").
    let authority = selection.music_authority();
    assert!(
        authority.is_governed(),
        "{context}: an active session governs music authority"
    );
    assert!(
        selection.sfx_authority().is_governed(),
        "{context}: an active session governs SFX authority (never ungoverned in gameplay)"
    );
    match selection.music() {
        Some(music) => {
            assert!(
                !authority.is_deliberate_silence(),
                "{context}: a provider with music is not silence"
            );
            assert!(
                authority.allows(&music.default_track),
                "{context}: the provider's own default track is authorized"
            );
        }
        None => assert!(
            authority.is_deliberate_silence(),
            "{context}: a music-less provider is deliberate silence, not retain"
        ),
    }
    // The simulation runs while a session is live.
    let before = sim_tick(app);
    app.update();
    app.update();
    assert!(
        sim_tick(app) > before,
        "{context}: the sim timeline advances in-session"
    );
    scope
}

/// The whole walk, under BOTH shipped simulation hosts.
///
/// ⭐ Parameterized rather than duplicated: every leak this walk looks for is a
/// property of session lifetime, and session lifetime is exactly what changes
/// when a rollback timeline is installed underneath it.
#[test]
fn the_full_multi_game_lifecycle_is_leak_free() {
    the_full_multi_game_lifecycle(ambition_platformer2d::runtime::SimulationHost::RenderFrame);
}

#[test]
fn the_full_multi_game_lifecycle_is_leak_free_under_rollback() {
    the_full_multi_game_lifecycle(ambition_platformer2d::runtime::SimulationHost::Rollback);
}

fn the_full_multi_game_lifecycle(host: ambition_platformer2d::runtime::SimulationHost) {
    let mut app = shell_host_app_hosted_by(host);
    settle(&mut app);

    // Boot lands on the title screen: no gameplay was constructed at startup.
    assert_home(&mut app, "boot");

    // The launcher derives its entries from provider registrations. Each row
    // is named by its route: a row's words are its game's text file's, and a
    // shown word is not an identity.
    let entries: Vec<String> = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .iter()
        .map(|entry| entry.route_id.as_str().to_string())
        .collect();
    #[allow(unused_mut)]
    let mut expected = vec![
        ambition_content::provider::AMBITION_GAMEPLAY_ROUTE,
        ambition_demo_sanic::SANIC_SELECT_ROUTE,
        ambition_demo_mary_o::provider::MARY_O_GAMEPLAY_ROUTE,
        // Smash's row opens its select screen, not a match.
        ambition_demo_smash::SMASH_SELECT_ROUTE,
    ];
    // The card tables draw, so the hub installs it only in a build that renders.
    #[cfg(feature = "render")]
    expected.push(ambition_cards::CARDS_ROUTE);
    #[cfg(feature = "card_view")]
    expected.push(ambition_rhythm::RHYTHM_ROUTE);
    assert_eq!(
        entries,
        expected,
        "launcher entries derive from the registered experiences, MINUS the \
         unlisted ones. An exact list on purpose — a launcher that silently gains \
         or loses a row is the first thing a player sees."
    );

    // Dropping their composition would have been the tempting reading and the wrong one: `Versus`
    // CANNOT be a standalone binary, because its fighters come from two different provider plugins
    // and this host is the only place both casts exist. So the row goes and the stage stays.
    let registered: Vec<String> = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .iter()
        .map(|registration| registration.launch_route.as_str().to_string())
        .collect();
    // ⚠ POCKET LEFT THE SHIPPED COMPOSITION 2026-09-01 (it was already unlisted;
    // now it is not registered either, and builds only for tests). `Versus` still
    // carries this property — an experience may be REGISTERED and not offered.
    for unlisted in [
        ambition_app::app::versus::VERSUS_GAMEPLAY_ROUTE,
        #[cfg(feature = "render")]
        ambition_cards::showcase::SHOWCASE_ROUTE,
    ] {
        assert!(
            registered.iter().any(|name| name == unlisted),
            "`{unlisted}` must stay REGISTERED while being unlisted; found {registered:?}"
        );
        assert!(
            !entries.iter().any(|name| name == unlisted),
            "`{unlisted}` must not be offered in the launcher"
        );
    }

    // A ROW MAY LEAD TO A QUESTION RATHER THAN TO A GAME. Smash is the first
    // one that does: its entry opens character select, and the stage route it
    // reaches afterwards is a different route entirely. A launcher that could
    // only address gameplay routes would have had to drop a lone duelist onto the
    // platform with nobody to fight.
    let smash_row = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .iter()
        .find(|entry| entry.label == "Smash Siblings")
        .expect("the smash row exists")
        .clone();
    assert_eq!(
        smash_row.route_id,
        ambition_platformer2d::game_shell::ShellRouteId::new(
            ambition_demo_smash::SMASH_SELECT_ROUTE
        ),
        "the Smash row must open the select screen, not the stage"
    );

    let mut seen_scopes: Vec<SessionScopeId> = Vec::new();
    let mut fresh = |scope: SessionScopeId, context: &str| {
        assert!(
            !seen_scopes.contains(&scope),
            "{context}: session scope must never be reused"
        );
        seen_scopes.push(scope);
    };

    // ── Sanic ──────────────────────────────────────────────────────────
    launch_sanic_default(&mut app);
    let scope = assert_in_game(
        &mut app,
        "sanic_gameplay",
        "sanic",
        Some(ambition_demo_sanic::AVECICICIC_CHARACTER_ID),
        "sanic",
        "sanic #1",
    );
    fresh(scope, "sanic #1");
    let sanic_world_1 = app
        .world()
        .resource::<ActiveGameplaySession>()
        .active_world_entity()
        .expect("sanic #1 owns a canonical world entity");
    let sanic_content_1 = *app
        .world()
        .get::<ambition_platformer2d::runtime::PreparedContentIdentity>(sanic_world_1)
        .expect("sanic #1 owns exact content identity");
    assert_eq!(
        live_room_spec(&app).metadata.mode.as_deref(),
        Some("sanic"),
        "sanic #1: Sanic's world authority is active"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after sanic");

    // ── Mary-O ─────────────────────────────────────────────────────────
    launch_labeled(&mut app, "Mary-O");
    let scope = assert_in_game(
        &mut app,
        "mary_o_gameplay",
        "mary_o",
        Some("mary_o"),
        "mary_o",
        "mary-o",
    );
    fresh(scope, "mary-o");
    // Mary-O authors its own "Support Theme": provider-relative audio selects
    // Mary-O's own track, never inherited residue from Sanic or Ambition.
    assert_eq!(
        app.world()
            .resource::<ActiveAudioSelection>()
            .music()
            .map(|registry| registry.default_track.as_str()),
        Some("support_theme"),
        "mary-o: plays its own authored theme, not a previous provider's music"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after mary-o");

    // ── Ambition ───────────────────────────────────────────────────────
    launch_labeled(&mut app, "Ambition");
    let scope = assert_in_game(
        &mut app,
        ambition_content::provider::AMBITION_GAMEPLAY_ROUTE,
        ambition_content::provider::AMBITION_EXPERIENCE,
        None,
        "ambition",
        "ambition",
    );
    fresh(scope, "ambition");
    assert_eq!(
        live_room_spec(&app).id.as_str(),
        "central_hub_complex",
        "ambition: the real LDtk entry room is the active world authority"
    );
    let ambition_world_entity = app
        .world()
        .resource::<ActiveGameplaySession>()
        .active_world_entity()
        .expect("Ambition owns a canonical world entity");
    let ambition_identity_before_room_change = *app
        .world()
        .get::<ambition_platformer2d::runtime::PreparedContentIdentity>(ambition_world_entity)
        .expect("Ambition root owns exact prepared identity");
    let alternate_room = live_room_set(&app)
        .rooms()
        .iter()
        .find(|room| room.id != "central_hub_complex")
        .map(|room| room.id.clone())
        .expect("Ambition publishes more than one room");
    let alternate_room_for_edit = alternate_room.clone();
    app.world_mut()
        .run_system_once(
            move |room_set: SessionWorldMut<RoomSet>,
                  mut live: Single<
                &mut ambition_platformer2d::world::rooms::LiveRoomDefinition,
                bevy::prelude::With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>,
            >,
                  mut geometry: Single<
                &mut ambition_platformer2d::engine_core::RoomGeometry,
                bevy::prelude::With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>,
            >| {
                let definition = room_set
                    .definition_by_id(&alternate_room_for_edit)
                    .expect("alternate authored room exists");
                geometry.0 = definition.spec().world.clone();
                **live = definition;
            },
        )
        .expect("session-world mutation system runs");
    app.update();
    let live_entity = app
        .world()
        .resource::<ActiveGameplaySession>()
        .active_world_entity()
        .expect("Ambition world remains active");
    let live_definition = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world()).cloned()
        .expect("the live room root carries its definition");
    assert_eq!(
        app.world()
            .get::<RoomSet>(live_entity)
            .expect("canonical live RoomSet")
            .spec(&live_definition)
            .id,
        alternate_room,
        "a room change is recorded on the live room root and read through the session's room set",
    );
    assert_eq!(
        live_room_spec(&app).id.as_str(),
        alternate_room.as_str(),
        "all world readers observe the same exact root component",
    );
    assert_eq!(
        app.world()
            .get::<ambition_platformer2d::runtime::PreparedContentIdentity>(live_entity)
            .copied(),
        Some(ambition_identity_before_room_change),
        "ordinary room movement must retain the exact prepared fingerprint and epoch",
    );

    let ambition_default_track = app
        .world()
        .resource::<ActiveAudioSelection>()
        .music()
        .expect("ambition: Ambition's authored music is selected")
        .default_track
        .clone();

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after ambition");

    // ── Sanic again: a FRESH session, not a resurrection ───────────────
    launch_sanic_default(&mut app);
    let scope = assert_in_game(
        &mut app,
        "sanic_gameplay",
        "sanic",
        Some(ambition_demo_sanic::AVECICICIC_CHARACTER_ID),
        "sanic",
        "sanic #2",
    );
    fresh(scope, "sanic #2");
    let sanic_world_2 = app
        .world()
        .resource::<ActiveGameplaySession>()
        .active_world_entity()
        .expect("sanic #2 owns a canonical world entity");
    let sanic_content_2 = *app
        .world()
        .get::<ambition_platformer2d::runtime::PreparedContentIdentity>(sanic_world_2)
        .expect("sanic #2 owns exact content identity");
    assert_eq!(
        sanic_content_1.fingerprint, sanic_content_2.fingerprint,
        "same authored definitions have the same content fingerprint",
    );
    assert_ne!(
        sanic_content_1.epoch, sanic_content_2.epoch,
        "a sequential activation receives a fresh App-local content epoch",
    );
    assert_ne!(
        sanic_world_1, sanic_world_2,
        "same-provider relaunch constructs a fresh mutable world entity",
    );
    assert_eq!(
        live_room_spec(&app).id.as_str(),
        ambition_demo_sanic::SPEEDWAY_ROOM_ID,
        "same-provider relaunch starts from newly authored world state",
    );
    // Provider-relative-authority poison (Issue 1): Ambition ran a moment ago and
    // its default track is still resident in the process-wide combined library.
    // A Sanic session must NOT be authorized to play it — the library is storage,
    // the provider is permission.
    let sanic_authority = app
        .world()
        .resource::<ActiveAudioSelection>()
        .music_authority();
    assert!(
        !sanic_authority.allows(&ambition_default_track),
        "sanic #2: an Ambition track present in the combined library is NOT \
         authorized for a Sanic session"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after sanic #2");

    // ── Exit ───────────────────────────────────────────────────────────
    let exit_index = app
        .world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .len();
    select_entry(&mut app, exit_index);
    app.world_mut()
        .write_message(ShellLauncherCommand::LaunchSelected);

    // A flaky standing guard is worse than no guard: it teaches the reader to re-run rather than to
    // look.
    let mut saw_app_exit = false;
    for _ in 0..8 {
        app.update();
        if !app.world().resource::<Messages<AppExit>>().is_empty() {
            saw_app_exit = true;
            break;
        }
    }
    assert!(
        app.world().resource::<ShellRouter>().exit_requested,
        "selecting Exit raises the shell exit request"
    );
    assert!(
        saw_app_exit,
        "the HOST maps the shell exit request to Bevy AppExit"
    );
}

/// Every live encounter authority, as `(encounter id, owning session scope)`.
fn encounter_authorities(app: &mut App) -> Vec<(String, Option<SessionScopeId>)> {
    let mut query = app.world_mut().query::<(
        &ambition_platformer2d::encounter::Encounter,
        Option<&SessionScopedEntity>,
    )>();
    let mut rows: Vec<_> = query
        .iter(app.world())
        .map(|(enc, owner)| (enc.id.clone(), owner.map(|owner| owner.0)))
        .collect();
    rows.sort();
    rows
}

/// A GGRS session contract never survives session retirement.
///
/// The shell does not start networking by default, but the exact content/schema
/// contract is session-scoped. Retiring the canonical root removes the only
/// prepared identity a future GGRS session may bind to; successor activation
/// receives a fresh session scope and prepared epoch.
#[test]
fn rollback_contract_inputs_never_leak_across_sessions() {
    let mut app = shell_host_app();
    settle(&mut app);

    launch_entry(&mut app, 0);
    settle(&mut app);
    let scope_a = live_scope(&app).expect("Ambition session A is live");
    let identity_a = {
        let world = app.world_mut();
        let mut query = world.query::<&ambition_platformer2d::runtime::PreparedContentIdentity>();
        query
            .single(world)
            .copied()
            .expect("session A exposes prepared identity")
    };

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    let prepared_identity_is_gone = {
        let world = app.world_mut();
        let mut query = world.query::<&ambition_platformer2d::runtime::PreparedContentIdentity>();
        query.iter(world).next().is_none()
    };
    assert!(
        prepared_identity_is_gone,
        "retirement removes the prepared identity a rollback session would bind to"
    );

    launch_entry(&mut app, 0);
    settle(&mut app);
    let scope_b = live_scope(&app).expect("Ambition session B is live");
    let identity_b = {
        let world = app.world_mut();
        let mut query = world.query::<&ambition_platformer2d::runtime::PreparedContentIdentity>();
        query
            .single(world)
            .copied()
            .expect("session B exposes prepared identity")
    };

    assert_ne!(scope_a, scope_b, "session scopes are never reused");
    assert_ne!(
        identity_a.epoch, identity_b.epoch,
        "successor activation gets a fresh content epoch"
    );
    assert_eq!(
        identity_a.fingerprint, identity_b.fingerprint,
        "equivalent authored content keeps its fingerprint"
    );
}

/// Activate A, prove ownership; retire A, prove nothing remains; activate B, prove exactly one
/// authority per id, all B's.
#[test]
fn the_encounter_authorities_belong_to_their_session() {
    let mut app = shell_host_app();
    settle(&mut app);
    assert_home(&mut app, "boot");

    // ── Session A: Ambition ────────────────────────────────────────────
    launch_entry(&mut app, 0);
    settle(&mut app);
    let scope_a = live_scope(&app).expect("Ambition session A is live");
    let authorities_a = encounter_authorities(&mut app);
    assert!(
        !authorities_a.is_empty(),
        "Ambition's activation populates encounter authorities"
    );
    assert!(
        authorities_a
            .iter()
            .any(|(id, _)| id == "symmetry_attunement"),
        "the Noether attunement authority is among them: {authorities_a:?}"
    );
    for (id, owner) in &authorities_a {
        assert_eq!(
            *owner,
            Some(scope_a),
            "authority `{id}` is owned by session A"
        );
    }
    let ids_a: Vec<&String> = authorities_a.iter().map(|(id, _)| id).collect();
    let mut unique_a = ids_a.clone();
    unique_a.dedup();
    assert_eq!(ids_a, unique_a, "exactly one authority per encounter id");

    // ── Retire A ───────────────────────────────────────────────────────
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after Ambition session A");
    assert_eq!(
        encounter_authorities(&mut app),
        vec![],
        "no encounter authority survives its session's retirement"
    );

    // ── Session B: Ambition again ──────────────────────────────────────
    launch_entry(&mut app, 0);
    settle(&mut app);
    let scope_b = live_scope(&app).expect("Ambition session B is live");
    assert_ne!(scope_a, scope_b, "session scopes are never reused");
    let authorities_b = encounter_authorities(&mut app);
    assert_eq!(
        authorities_b.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        ids_a,
        "session B repopulates the same authority roster, one per id"
    );
    for (id, owner) in &authorities_b {
        assert_eq!(
            *owner,
            Some(scope_b),
            "authority `{id}` is owned by session B, not a survivor of A"
        );
    }
}

// ──────────────────────────────────────────────────────────────────────────
// Cross-game rollback contamination
// ──────────────────────────────────────────────────────────────────────────

/// The confirmation authority the ACTIVE gameplay session may read.
///
/// ⛔ ASKED THE WAY A GAMEPLAY SYSTEM ASKS IT: for the LIVE scope. A test that
/// read the authority's own status would pass while every consumer refused,
/// because the whole defect is that the value belonged to somebody else.
fn confirmation(app: &App) -> ambition_platformer2d::runtime::RollbackConfirmationState {
    use ambition_platformer2d::platformer::lifecycle::live_session_scope;

    app.world()
        .get_resource::<ambition_platformer2d::rollback::ActiveRollbackAuthority>()
        .map(|authority| authority.confirmation_for(live_session_scope(app.world())))
        .unwrap_or(ambition_platformer2d::runtime::RollbackConfirmationState::Unavailable)
}

fn ggrs_session_is_live(app: &App) -> bool {
    ambition_platformer2d::rollback::session_is_active(app.world())
}

/// The active room id of the one exact live session world.
fn active_room(app: &App) -> Option<String> {
    ambition_platformer2d::world::rooms::sole_live_room_spec(app.world())
        .map(|spec| spec.id.as_str().to_owned())
}

/// Stand the controlled body inside an overlap-fire loading zone of the live
/// room and report the room it should leave.
///
/// ⭐ AN OVERLAP-FIRE ZONE, not a door: `EdgeExit` and `Walk` fire on overlap,
/// so this exercises the transition authority without also requiring the host
/// input stack. `door_entry` and `door_with_the_touch_overlay` own the press.
fn stand_in_an_overlap_transition(app: &mut App) -> String {
    use ambition_platformer2d::world::rooms::LoadingZoneActivation;

    let before = active_room(app).expect("a live session room");
    let zone = {
        let live_definition = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world()).cloned()
            .expect("the session has a live room");
        let rooms = session_world_component::<RoomSet>(app.world()).expect("a live session room");
        rooms
            .spec(&live_definition).loading_zones
            .iter()
            .find(|zone| {
                matches!(
                    zone.activation,
                    LoadingZoneActivation::EdgeExit | LoadingZoneActivation::Walk
                )
            })
            .cloned()
            .unwrap_or_else(|| {
                panic!("room `{before}` authors no overlap-fire loading zone to walk into")
            })
    };
    let world = app.world_mut();
    let mut bodies = world.query_filtered::<&mut ambition_platformer2d::actor::BodyKinematics, With<PrimaryPlayer>>();
    let mut kin = bodies
        .single_mut(world)
        .expect("the live session seats exactly one primary player");
    kin.pos = ambition_platformer2d::engine_core::AabbExt::center(zone.aabb);
    kin.vel = ambition_platformer2d::engine_core::Vec2::ZERO;
    before
}

/// Step until the active room changes, or give up after `frames`.
fn settle_until_the_room_changes(app: &mut App, before: &str, frames: u32) -> Option<String> {
    for _ in 0..frames {
        app.update();
        match active_room(app) {
            Some(room) if room != before => return Some(room),
            _ => {}
        }
    }
    None
}

/// Which admissible order the local-session owner and the shell's session
/// bridge run in.
///
/// ⛔⛔ NOTHING IN THE SHIPPED SCHEDULE ORDERED THEM UNTIL 2026-10-04.
/// `LocalSessionSet::Maintain` was constrained only against
/// `InputSet::Collect`; `GameplaySessionSet::Bridge` only against
/// `AmbitionGameShellSet::Pending`. Both live in `Update`, so both orders below
/// were things this app could legitimately do — and they are not equally
/// survivable: with the owner running FIRST, retirement removes the canonical
/// root while the GGRS session is still installed, and the contract check on
/// the next `PreUpdate` reads deliberate teardown as corruption.
///
/// ⭐ The fix orders them (`SessionScopeSet::RetireAuthority`), but ordering is
/// hygiene. These arms exist to prove the OWNERSHIP holds when the ordering does
/// not, which is the only version of the guarantee worth having.
///
/// The shipped host now puts the maintainer after the providers, and thus
/// after the bridge (`rollback::start_the_timeline_with_the_session_world`):
/// the frame on which the timeline starts is a decision. The second arm stays,
/// because an edge can be removed.
#[derive(Clone, Copy, Debug)]
enum RetirementOrder {
    /// The shipped schedule: the bridge retires the session, then the
    /// maintainer runs.
    AsScheduled,
    /// The owner retires first — a scheduling regression, simulated. This arm
    /// is composed WITHOUT the shipped edge
    /// (`compose_ambition_shell_host_with_the_timeline_start_unordered`) and
    /// puts the maintainer before the bridge. The two edges together are a
    /// cycle. ⚠ So in this arm the maintainer also runs before the providers,
    /// and each session comes up one frame after its world, on purpose.
    LocalSessionOwnerFirst,
}

/// ⭐⭐ THE ACCEPTANCE WALK: Smash → title → Ambition, and the doors still work.
///
/// The user-visible symptom was not a status enum. Ambition's player could move
/// and could not change rooms, because room-transition commit refuses every
/// transition while confirmation authority is unhealthy — and the unhealthy
/// value belonged to the SMASH session that had already ended.
///
/// ⛔ SO THE ASSERTION IS A ROOM CHANGE, not `Healthy`. A health flag can be
/// cleared by any number of wrong fixes; the transition is the authority that
/// actually failed.
#[test]
fn a_smash_session_does_not_take_ambitions_doors_with_it() {
    smash_then_ambition(RetirementOrder::AsScheduled);
}

/// The same walk with the scheduling regressed back to the order that broke it.
#[test]
fn a_smash_session_does_not_take_ambitions_doors_even_when_retirement_is_misordered() {
    smash_then_ambition(RetirementOrder::LocalSessionOwnerFirst);
}

fn smash_then_ambition(order: RetirementOrder) {
    let mut app = shell_host_app_composed_by(
        ambition_platformer2d::runtime::SimulationHost::Rollback,
        None,
        match order {
            RetirementOrder::AsScheduled => shell_host::compose_ambition_shell_host,
            RetirementOrder::LocalSessionOwnerFirst => {
                shell_host::compose_ambition_shell_host_with_the_timeline_start_unordered
            }
        },
    );
    if let RetirementOrder::LocalSessionOwnerFirst = order {
        app.configure_sets(
            Update,
            ambition_platformer2d::rollback::local_session::LocalSessionSet::Maintain
                .before(ambition_platformer2d::game_shell::GameplaySessionSet::Bridge),
        );
    }
    settle(&mut app);
    assert_home(&mut app, "boot");

    // ── Session A: Smash ───────────────────────────────────────────────
    // The launcher's Smash row opens character select (a question, not a game),
    // so the stage route is addressed directly. What matters here is only that
    // a DIFFERENT gameplay session ran first and installed a rollback timeline.
    app.world_mut().write_message(ShellCommand::GoTo(
        ambition_platformer2d::game_shell::ShellRouteId::new(
            ambition_demo_smash::SMASH_GAMEPLAY_ROUTE,
        ),
    ));
    settle(&mut app);
    let scope_a = live_scope(&app).expect("the Smash session is live");
    assert!(
        ggrs_session_is_live(&app),
        "the rollback host installs a GGRS session for the Smash match, or this \
         walk is measuring the render-frame host again ({order:?})"
    );

    // ── Back to the title ──────────────────────────────────────────────
    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_home(&mut app, "after Smash");

    // ── Session B: Ambition ────────────────────────────────────────────
    launch_labeled(&mut app, "Ambition");
    settle(&mut app);
    let scope_b = live_scope(&app).expect("the Ambition session is live");
    assert_ne!(scope_a, scope_b, "session scopes are never reused");

    assert_eq!(
        confirmation(&app),
        ambition_platformer2d::runtime::RollbackConfirmationState::Healthy,
        "{order:?}: session B's confirmation authority is its own, and it is \
         healthy — a value inherited from the retired Smash scope is not B's to read"
    );

    // ── The authority that actually failed ─────────────────────────────
    let before = stand_in_an_overlap_transition(&mut app);
    let after = settle_until_the_room_changes(&mut app, &before, 240).unwrap_or_else(|| {
        panic!(
            "{order:?}: the Ambition body stood in an overlap-fire loading zone of \
             `{before}` for 240 frames and the room never changed. Confirmation \
             authority is {:?}: a transition cannot commit while it is unhealthy, \
             and an unhealthy value that outlived session {scope_a:?} is not \
             session {scope_b:?}'s to inherit",
            confirmation(&app)
        )
    });
    assert_ne!(
        before, after,
        "the transition committed and the room changed"
    );
}

/// Every canonical `SimId` the live world holds, sorted.
///
/// ⛔⛤ THE CENSUS IS OVER VALUES, NOT TYPES. `id_peer_audit` censuses registered
/// TYPE NAMES, and `SimId` is a type that is SUPPOSED to be canonical — both
/// provenance defects found so far (the match-spawn tick, in a constructor's
/// argument; the session root, in a singleton's key) were invisible to a type
/// census because the TYPE was right and the STRING it held was not. This reads
/// the strings out of a fully built world.
fn canonical_identities(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&ambition_platformer2d::observation::SimId>();
    let mut rows: Vec<String> = query.iter(world).map(|id| id.as_str().to_owned()).collect();
    rows.sort();
    rows
}

/// The host's local route history, as the tokens that actually differ between
/// two hosts: the session scope counter and the content epoch.
fn local_lifecycle_tokens(app: &mut App) -> String {
    let scope = format!("{:?}", live_scope(app));
    let world = app.world_mut();
    let mut query = world.query::<&ambition_platformer2d::runtime::PreparedContentIdentity>();
    let epochs: Vec<String> = query
        .iter(world)
        .map(|identity| format!("{:?}", identity.epoch))
        .collect();
    format!("{scope} {epochs:?}")
}

/// The pair every differing-history arm needs: the same shipped route reached by
/// two different local route histories.
///
/// ⭐ ONE ROAD, TWO QUESTIONS. The identity arm asks whether the two worlds NAME
/// their entities the same; the value arm asks whether they COMPUTE the same
/// numbers. Both need the same construction and the same control, and building it
/// twice is how the control drifts out of one of them.
///
/// Returns `(fresh, veteran)`: Ambition launched first, and Ambition launched
/// third after Sanic and Mary-O have each come and gone.
fn two_hosts_with_different_route_histories() -> (App, App) {
    let mut fresh = shell_host_app();
    settle(&mut fresh);
    launch_labeled(&mut fresh, "Ambition");
    settle(&mut fresh);

    let mut veteran = shell_host_app();
    settle(&mut veteran);
    for provider in ["Sanic", "Mary-O"] {
        launch_labeled(&mut veteran, provider);
        settle(&mut veteran);
        veteran.world_mut().write_message(ShellCommand::QuitToHome);
        settle(&mut veteran);
    }
    launch_labeled(&mut veteran, "Ambition");
    settle(&mut veteran);
    (fresh, veteran)
}

/// ⭐⭐ **THE SAME ROUTE, REACHED BY TWO DIFFERENT LOCAL HISTORIES, NAMES EVERY
/// SIMULATED ENTITY IDENTICALLY — measured over the whole world, not one id.**
///
/// ⛔⛤ **AND THE ARM THAT WAS CITED FOR THIS CLASS HELD THE ROAD PRODUCTION DOES
/// NOT TAKE — MEASURED 2026-09-16 BY POISONING EACH MINT SEPARATELY.** The
/// session root had two mints, and the arm that closed this class called the one
/// with NO production caller: A10's candidate road builds its own root and hands
/// it to `adopt_world`, which `PlatformerSessionBuilder::build_candidate` says in
/// its own doc it must. Re-keying the dead primitive's mint on the activation
/// count left this walk's census untouched; re-keying the CANDIDATE mint on the
/// scope counter turns `session:root` into `session:root-0` against
/// `session:root-2` — and the whole pre-existing app suite stayed green at 705
/// passed / 0 failed under exactly that poison. The dead primitive and its arm
/// are both deleted now, so this is the only arm the class has.
///
/// ⇒ This arm holds all 22 identities against the shipped composition: launch
/// Ambition first, and launch Ambition third after two other providers have come
/// and gone. The local tokens genuinely differ — scope `0` vs `2`, epoch `1` vs
/// `3`, asserted below so the comparison is controlled rather than two readings
/// of the same input — and the census does not move.
///
/// ⚠ **AN EQUALITY ASSERTION IS SATISFIED BY EVERY PROJECTION THAT THROWS
/// INFORMATION AWAY, THE CONSTANT INCLUDED**, so the third arm is a
/// DISAGREEMENT: a Sanic session's census is a different 43 rows, sharing only
/// the three identities that are supposed to be shared — the session root, the
/// player slot, and the process-wide encounter authority the content crate
/// installs at App build. A projection that collapsed to a constant would fail
/// there, and a projection that lost the two rows whose provenance defects were
/// actually found would fail the floor.
#[test]
fn two_local_histories_name_and_compute_the_same_world() {
    const STEPS: usize = 120;
    let (mut first_launch, mut third_launch) = two_hosts_with_different_route_histories();

    // The comparison is only worth anything if the INPUT moved.
    let fresh_tokens = local_lifecycle_tokens(&mut first_launch);
    let veteran_tokens = local_lifecycle_tokens(&mut third_launch);
    assert_ne!(
        fresh_tokens, veteran_tokens,
        "the two hosts must reach Ambition with different local lifecycle state, \
         or this test compares one input with itself"
    );

    let fresh = canonical_identities(&mut first_launch);
    let veteran = canonical_identities(&mut third_launch);
    assert_eq!(
        fresh, veteran,
        "a canonical identity may not record how many routes the host visited \
         first ({fresh_tokens} vs {veteran_tokens})"
    );

    // The floor: the two rows whose provenance defects were actually found, in a
    // census large enough to be the world rather than a fragment of it.
    assert!(
        fresh.len() >= 20,
        "the canonical census collapsed to {} rows, so it is no longer reading a \
         built world: {fresh:?}",
        fresh.len()
    );
    for required in ["session:root", "slot:0"] {
        assert!(
            fresh.contains(&required.to_owned()),
            "{required} is absent from the census, so this test cannot see the \
             class of defect it exists to catch: {fresh:?}"
        );
    }

    // The same pair, the values: a route's construction and its per tick
    // motion may not depend on what the host visited first.
    // ── The construction half: values a route builds and does not then move.
    let fresh_items = ground_item_values(&mut first_launch);
    let veteran_items = ground_item_values(&mut third_launch);
    assert!(
        fresh_items.len() >= 14,
        "the ground-item census collapsed to {} rows, so it is reading a fragment \
         of the world rather than the world",
        fresh_items.len()
    );
    assert_eq!(
        fresh_items, veteran_items,
        "two hosts built the same route's ground items at different positions, \
         sizes or velocities, decided by what each visited first \
         ({fresh_tokens} vs {veteran_tokens})"
    );

    // ── The per-tick half.
    let mut fresh_trace = Vec::with_capacity(STEPS);
    let mut veteran_trace = Vec::with_capacity(STEPS);
    for _ in 0..STEPS {
        first_launch.update();
        third_launch.update();
        fresh_trace.push(animation_facts(&mut first_launch));
        veteran_trace.push(animation_facts(&mut third_launch));
    }

    assert!(
        fresh_trace.iter().all(|rows| rows.len() >= 2),
        "the animation-fact census lost a carrier mid-window, so some steps \
         compare fewer bodies than others"
    );

    // ⭐ THE MOTION FLOOR, AND IT IS THE ASSERTION THIS FILE'S SUBJECT MOST NEEDS.
    // `simulation-authority-and-determinism.md` records the same trap one level
    // down: a window chosen from a field name produced 36 clean comparisons of
    // values that never left `0.000`, and a verdict about rest reads exactly like
    // a verdict about motion. A census that takes ONE value across the whole
    // window agrees with itself for free.
    let distinct: std::collections::BTreeSet<&Vec<String>> = fresh_trace.iter().collect();
    assert!(
        distinct.len() > 1,
        "the animation facts took ONE value across all {STEPS} steps, so the \
         agreement below is about a world at rest"
    );

    // ⛔ THE FIRST DIVERGING STEP, NOT THE WHOLE TRACE. A bare `assert_eq!` over
    // 120 steps prints both traces in full — hundreds of lines in which the one
    // row that moved is invisible. A comparison this wide has to report where it
    // broke, or its failure is unreadable and gets re-run rather than read.
    let first_divergence = fresh_trace
        .iter()
        .zip(veteran_trace.iter())
        .enumerate()
        .find(|(_, (fresh_rows, veteran_rows))| fresh_rows != veteran_rows);
    assert!(
        first_divergence.is_none(),
        "two hosts computed different animation facts for the same route from \
         the same starting world, decided by what each visited first \
         ({fresh_tokens} vs {veteran_tokens}). That is a value outside the peer \
         checksum diverging on local history — S7's question answered as a \
         defect.\n  step {}\n  fresh   {:?}\n  veteran {:?}",
        first_divergence.map(|(step, _)| step).unwrap_or_default(),
        first_divergence.map(|(_, (fresh_rows, _))| fresh_rows),
        first_divergence.map(|(_, (_, veteran_rows))| veteran_rows),
    );

    // The disagreement half: a different provider is named differently.
    let mut other_provider = shell_host_app();
    settle(&mut other_provider);
    launch_labeled(&mut other_provider, "Sanic");
    settle(&mut other_provider);
    let sanic = canonical_identities(&mut other_provider);
    assert_ne!(
        fresh, sanic,
        "two different worlds project to the same census, so the projection is \
         throwing away everything this test claims to compare"
    );
    let shared: Vec<&String> = fresh.iter().filter(|id| sanic.contains(id)).collect();
    assert_eq!(
        shared,
        vec!["room_instance:0", "session:root", "slot:0"],
        "exactly the session root, its live room's root and the player slot are \
         shared between two providers; anything else shared is one provider's \
         content leaking into another's identity space (Ambition's attunement \
         encounter did, until its systems ran only in Ambition's rooms)"
    );
}

type BodyAnimFacts = ambition_platformer2d::characters::actor::BodyAnimFacts;

/// Every animation-fact carrier, BITWISE, keyed by canonical identity.
///
/// ⛔ `SimId`-keyed rather than entity-keyed, because two hosts that built the
/// same world in a different order hold different `Entity` values by
/// construction — the identity arm above is what makes this key trustworthy.
/// ⛔ `to_bits`, not `==`: this is a peer-agreement question, and two floats that
/// compare equal under a tolerance are still two different checksums.
fn animation_facts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut rows: Vec<String> = world
        .query::<(&ambition_platformer2d::observation::SimId, &BodyAnimFacts)>()
        .iter(world)
        .map(|(id, facts)| {
            format!(
                "{}|{:08x}|{:08x}|{}|{:08x}|{:08x}|{}|{:08x}|{}|{:08x}|{:08x}",
                id.as_str(),
                facts.slash_anim_timer.to_bits(),
                facts.land_anim_timer.to_bits(),
                u8::from(facts.land_anim_hard),
                facts.land_picture_left.to_bits(),
                facts.dash_startup_timer.to_bits(),
                u8::from(facts.anim_prev_dashing),
                facts.shoot_anim_timer.to_bits(),
                u8::from(facts.aim_anim_active),
                facts.wall_jump_anim_timer.to_bits(),
                facts.interact_anim_timer.to_bits(),
            )
        })
        .collect();
    rows.sort();
    rows
}

/// The complete physical state of each ground item, keyed by stable identity.
fn ground_item_values(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut rows: Vec<String> = world
        .query_filtered::<(&ambition_platformer2d::observation::SimId, &ambition_platformer2d::engine_core::BodyKinematics), With<ambition_platformer2d::item::GroundItem>>()
        .iter(world)
        .map(|(id, body)| {
            let mut bytes = Vec::new();
            ambition_platformer2d::engine_core::snapshot::SnapshotState::encode(body, &mut bytes);
            format!("{}|{:02x?}", id.as_str(), bytes)
        })
        .collect();
    rows.sort();
    rows
}


/// ⭐⭐ **THE WHOLE PEER-VISIBLE SURFACE, ACROSS TWO LOCAL HISTORIES — THE
/// HOSTILE VERSION OF THE ARM ABOVE, AND IT FOUND SOMETHING.**
///
/// The arm above compares two hand-named component types. This one asks the
/// rollback registry which registrations FEED THE PEER CHECKSUM — **146 of the
/// baseline's 491 rows, MEASURED 2026-09-17 at `88274c3ba`** — censuses exactly
/// those on both hosts, and compares. ⚠ Neither figure is asserted here and
/// neither should be read as current: the arm's floor is `keep.len() >= 140`,
/// and the way to re-derive them is to raise that floor until it fails, plus
/// `tail -n +2 game/ambition_app/tests/rollback_schema_baseline.txt | wc -l`.
/// This comment said `145 of 488` for a day after `Q142` added three rows.
/// Requested by the
/// GPT architecture review of 2026-09-16 as the last check before calling
/// ID-PEER complete for its current scope. It was not clean.
///
/// ⛔⛤ **THE FIRST VERSION CENSUSED ALL 364 PROBES AND REPORTED SEVEN DIFFERING
/// ROWS, WHICH IS NOT THE QUESTION.** `probes.rs` says so in its own words —
/// *"what makes an entry dangerous is that it ALSO feeds the peer checksum,
/// which the registry knows and this does not; the JOIN is the finding"* — and
/// records a previous instance of exactly this over-reporting. Seven was also
/// what that earlier broken instrument produced. ⇒ The join against
/// `RollbackEntryKind::feeds_peer_checksum` is what makes the number mean
/// anything.
///
/// ⛔⛤ **AND THE PROBE IS STILL NOT THE PEER PROJECTION FOR THREE REGISTRATION
/// ARMS.** `rollback_component_canonical_checksum`,
/// `rollback_resource_canonical_checksum` and
/// `rollback_resource_optional_canonical_checksum` each hand a
/// `fn(&T) -> u64` to GGRS and then register the probe with `census_state` —
/// the whole canonical state, including the local terms the projection exists to
/// drop. `census_with`'s own doc claims the opposite: *"the registration arms
/// that take `checksum: fn(&T) -> u64` hand the same function to GGRS and to
/// this, so the probe measures byte-for-byte what the session's aggregate
/// measures"*. Measured false for three of the four such arms.
///
/// ⇒ **`TransactionId` is the proof and the warning.** Its census differs
/// between the two hosts; its ACTUAL projection, folded by hand, is
/// `(18, 5177721695145214374)` on both. ID-PEER's closure holds and the probe
/// was over-reporting. So a row in `EXPECTED_TO_DIFFER` below is only a finding
/// once its real projection has been read.
///
/// ⚠ **WHAT THIS IS NOT.** No transport, no input exchange, no interleaving, no
/// timeline rebase. It answers the state half of ID-PEER's acceptance test and
/// does not retire netcode's `N2`.
/// ⭐⭐ **THE OTHER HALF OF THE SURFACE: ROWS NO PEER CHECKSUM COMPARES.**
///
/// `the_peer_visible_surface_does_not_record_which_route_the_host_visited_first`
/// joins the probe census against the registrations that feed the peer checksum
/// (146 of 491 when last measured; the arm's own floor is the live authority). This arm asks the complement question S7 poses in
/// [`simulation-authority-and-determinism.md`]: of the rows OUTSIDE that
/// checksum, twenty-five are read by an unfiltered per-tick query AND carry a
/// float-bearing field, and **twelve of those are mutably borrowed in
/// production**. A value nothing compares is reproducible locally and divergent
/// across peers at the same time, and only the second half is invisible from
/// inside one App.
///
/// ⛔ **THIS IS NOT N2 AND DOES NOT RETIRE IT.** Two Apps with different local
/// histories is not two peers: no transport, no input exchange, no interleaving,
/// no rebase. What it CAN decide is whether a row's value depends on where this
/// host has been — which is the failure mode ID-PEER exists for, and the one a
/// type census cannot see.
///
/// ⚠ **AND A DIFFERENCE HERE IS A FINDING, NOT AUTOMATICALLY A DEFECT.** These
/// rows are outside the checksum for reasons; `EXPECTED_TO_DIFFER` names each
/// one that legitimately moves, so a NEW divergence cannot hide among them.
#[test]
fn two_local_histories_agree_about_the_sharp_unchecksummed_rows() {
    use ambition_platformer2d::rollback::{RollbackChecksumProbes, RollbackRegistry};

    /// The ten rows S7 ranks sharpest: outside the peer checksum, read by an
    /// unfiltered per-tick query, float-bearing, AND mutably borrowed in
    /// production. Row names, as the registry spells them.
    ///
    /// ⭐ TWELVE UNTIL 2026-09-19. `gravity.flip_switch` was the twelfth and it
    /// is not here because the row no longer exists: `Q137` ruled the
    /// unreachable overlap plate out and the component, its system and both
    /// its rollback registrations were deleted. See the note further down,
    /// which is about why it was never PLACED; this is about why it is gone.
    const SHARP_ROWS: &[&str] = &[
        "item.ground_item",
        "actor.animation_facts",
        "portal.placed",
        "body.death_beat",
        "actor.render_size",
        "feature.hazard",
        "player.blink_camera_state",
        "portal.emission",
        "portal.shot",
        "entity.transform",
    ];

    /// Rows measured to differ, each with the reason. ⛔ A row here is a reading,
    /// not a waiver.
    const EXPECTED_TO_DIFFER: &[(&str, &str)] = &[];

    fn build(veteran: bool, room: Option<&str>) -> App {
        let mut app = shell_host_app_started_in(
            ambition_platformer2d::runtime::SimulationHost::Rollback,
            room,
        );
        settle(&mut app);
        if veteran {
            for provider in ["Sanic", "Mary-O"] {
                launch_labeled(&mut app, provider);
                settle(&mut app);
                app.world_mut().write_message(ShellCommand::QuitToHome);
                settle(&mut app);
            }
        }
        launch_labeled(&mut app, "Ambition");
        settle(&mut app);
        // ⛔ Each sharp row is registered with a presence probe, whose census
        // is a carrier count. Without this the arm compared how many carriers
        // each row had on the two hosts, never a value (measured 2026-10-03).
        crate::common::strengthen_the_sharp_rows(app.world_mut());
        app
    }

    /// `{type name: row name}` for the sharp rows this App actually registers.
    fn sharp_types(app: &App) -> std::collections::BTreeMap<String, String> {
        let registry = app
            .world()
            .get_resource::<RollbackRegistry>()
            .expect("the rollback host installs a registry");
        let mut out = std::collections::BTreeMap::new();
        for descriptor in registry.descriptors() {
            if SHARP_ROWS.contains(&descriptor.name.as_str()) {
                // ⛔ THE PREMISE OF THE JOIN, ASSERTED RATHER THAN ASSUMED. A row
                // that started feeding the peer checksum is covered by the other
                // arm and must leave this one, or both arms drift into reading
                // the same thing while claiming to split the surface.
                assert!(
                    !descriptor.kind.feeds_peer_checksum(),
                    "`{}` feeds the peer checksum now, so it belongs to the \
                     peer-visible arm rather than to this one",
                    descriptor.name
                );
                out.insert(descriptor.type_name.clone(), descriptor.name.clone());
            }
        }
        out
    }

    fn census(
        app: &mut App,
        keep: &std::collections::BTreeMap<String, String>,
    ) -> std::collections::BTreeMap<String, (usize, u64)> {
        let probes = app
            .world()
            .get_resource::<RollbackChecksumProbes>()
            .cloned()
            .expect("the rollback host registers probes");
        probes
            .census_all(app.world_mut())
            .into_iter()
            .filter_map(|(name, reading)| {
                keep.get(name)
                    .map(|row| (row.clone(), (reading.count, reading.xor)))
            })
            .collect()
    }

    /// One walk: where it starts, whether anything is pressed, and what it is
    /// here to carry.
    struct Walk {
        room: Option<&'static str>,
        driven: bool,
        /// The first step whose Attack press this walk makes. A grounded strike
        /// roots the protagonist, so a walk pressing from step 0 never leaves
        /// its spawn; a walk that only has to ARRIVE never presses at all.
        presses_from: usize,
        carries: &'static str,
    }

    /// One step of a walk.
    ///
    /// ⛔ **BOTH HOSTS GET THE SAME SCRIPT, WHICH IS WHAT KEEPS A DIVERGENCE A
    /// FINDING.** The script is a pure function of the step index, so the two
    /// hosts differ in exactly one thing — which routes each visited before this
    /// one — and any disagreement below is about that.
    ///
    /// ⚠ `step % 10` is a PRESS AND A RELEASE, not a held button: the pickup and
    /// the fire both read an edge, and a permanently-held attack is one press
    /// followed by nothing.
    fn advance(app: &mut App, step: usize, driven: bool, presses_from: usize) {
        if driven {
            ambition_platformer2d::sim::drive_control_frame(
                app.world_mut(),
                ambition_platformer2d::engine_core::ControlFrame {
                    axis_x: 1.0,
                    buttons: ControlButtons::NONE.press_if(ControlButton::ATTACK, step >= presses_from && step % 10 == 0),
                    ..Default::default()
                },
            );
        }
        app.update();
    }

    /// ⛔⛤ **THE ROOMS, BECAUSE A ROOM IS THE POPULATION.** This arm walked only
    /// the authored start room until 2026-09-17, and measured six of the twelve
    /// sharp rows carrying any state at all: the other six agreed the way two
    /// empty sets agree. A row that no room in the walk AUTHORS is not evidence
    /// of a host's history failing to reach it. Each entry names what it is here
    /// to carry, measured over `game/ambition_content/assets/worlds/*.ldtk`.
    const ROOMS: &[Walk] = &[
        Walk {
            room: None,
            driven: false,
            presses_from: usize::MAX,
            carries: "the authored start room -- what pressing launch reaches",
        },
        // ⛔⛤ **DRIVEN SINCE 2026-09-17, AND THAT IS WHAT CARRIES
        // `portal.emission`.** S7 read this row as wanting an AIMED script — fire
        // at a wall, then walk into the aperture. It wants neither: `portal_lab`
        // AUTHORS the aperture (`a_purple`, a ground-ground pair at x 254..346
        // with normal `up`, 174px to the player's right), so holding right walks
        // the body into it and the transit emits at tick 50.
        Walk {
            room: Some("portal_lab"),
            driven: true,
            // It only has to walk into the authored aperture.
            presses_from: usize::MAX,
            carries: "fourteen authored `Portal` placements, and a ground-ground \
                      pair holding right walks into",
        },
        Walk {
            room: Some("basement_hazards"),
            driven: false,
            presses_from: usize::MAX,
            carries: "three authored `DamageVolume` placements",
        },
        // ⛔⛤ **THE WALK THAT PRESSES AND CARRIES A GUN**, and it is the only way
        // to reach a row a room cannot author AT ALL: a shot exists because
        // somebody fired. Measured 2026-09-17 in this room — the player starts at
        // x=94 and the pickup sits at x=180 with a 20px half-extent, so
        // holding right reaches it, and the gun is in hand on step 20.
        Walk {
            room: Some("portal_bridge"),
            driven: true,
            // The step the body reaches the pickup: the press there takes the
            // gun, and every later one fires it.
            presses_from: 20,
            carries: "an authored `PortalGunSpawn` 86px to the player's right",
        },
        // ⛔⛤ **A BOSS DOES NOT HAVE TO DIE, WHICH IS WHY THIS WALK IS UNDRIVEN
        // AND WHY S7 SAID THE OPPOSITE.** A `DeathBeat` is
        // inserted AT SPAWN on every body, so a room that places a
        // `BossSpawn` carries the row. ⚠ **AND THE CARRIER IS CONSTANT** —
        // measured `(1, 0)` at every one of the 121 observation points, driven or
        // not, because `since_s` stays `None` until something kills the boss
        // and 120 driven steps of holding right do not. ⇒ What this compares is
        // the carrier's PRESENCE and identity across two histories, not a varying
        // float. A real boss death is still the stronger observation and still
        // the expensive fixture; what is wrong is calling the row unreachable.
        Walk {
            room: Some("basement_boss"),
            driven: false,
            presses_from: usize::MAX,
            carries: "an authored `BossSpawn`, whose spawn inserts the row",
        },
    ];

    let mut compared = std::collections::BTreeSet::new();
    let mut registered_sharp_rows = 0usize;
    for Walk {
        room,
        driven,
        presses_from,
        carries,
    } in ROOMS
    {
        let room_label = room.unwrap_or("<authored>");
        eprintln!("[sharp-rows] room {room_label}: {carries}");
        let mut fresh = build(false, *room);
        let mut veteran = build(true, *room);

        // The control, first.
        let fresh_tokens = local_lifecycle_tokens(&mut fresh);
        let veteran_tokens = local_lifecycle_tokens(&mut veteran);
        assert_ne!(
            fresh_tokens, veteran_tokens,
            "the two hosts reached Ambition with the same local lifecycle state, so \
             nothing below is about a host's history reaching its peer state"
        );

        let keep = sharp_types(&fresh);
        registered_sharp_rows = keep.len();
        assert_eq!(
            keep,
            sharp_types(&veteran),
            "the two hosts register different sharp-row sets, so the comparison below \
             is between two different questions"
        );
        // ⛔⛤ **A RATCHET ON THE POPULATION, NOT A FLOOR UNDER IT — NAMED BY THE GPT
        // ARCHITECTURE REVIEW OF 2026-09-16.** The anti-vacuity check below asks
        // only that SOMETHING was compared, so eleven rows leaving the registry
        // while the twelfth agreed would read green: exactly the coverage erosion
        // this family of guards exists to stop. `SHARP_ROWS` is a named target
        // population, so the assertion is SET EQUALITY, which also names a spelling
        // or join mistake instead of quietly shrinking the census.
        // ⛔⛤ **AND THE SET EQUALITY BELOW CANNOT SEE THE LIST SHRINKING, WHICH A
        // POISON SHOWED RATHER THAN AN ARGUMENT.** Deleting `portal.shot` from
        // `SHARP_ROWS` left the arm GREEN: both sides of that comparison are derived
        // from the list, so editing the list moves them together. It catches the
        // registry losing a row and nothing else. ⇒ The population's SIZE is pinned
        // against the number S7 states, which is a constant a reviewer can check
        // without running anything.
        // ⭐ TWELVE UNTIL 2026-09-19, AND THE NUMBER CAME FROM S7 RATHER THAN
        // FROM THIS LIST. `Q137` deleted `gravity.flip_switch`'s whole
        // vertical, so the census was RE-RUN there
        // (`scripts/measure/measure_unchecksummed_rollback_rows.py`, 24 rows where it
        // printed 25) and the new number was carried here — which is the order
        // the message below demands of the next person. ELEVEN UNTIL 2026-11-11:
        // the portal gun became an ordinary ground item, so `portal.gun_pickup`
        // left the registry; the census re-run printed 22 rows, one of them
        // `actor.life_ledger`, which arrived the same day and S7 has not
        // classified yet.
        assert_eq!(
            SHARP_ROWS.len(),
            10,
            "S7 ranks TEN rows as sharp — outside the peer checksum, read every \
             tick, float-bearing and mutably written in production. This list has \
             {}. If S7's census genuinely moved, re-derive it THERE first and bring \
             the new number here with it; shrinking the list to make this arm green \
             is how a witness quietly stops witnessing",
            SHARP_ROWS.len()
        );
        let registered: std::collections::BTreeSet<&str> =
            keep.values().map(String::as_str).collect();
        let targeted: std::collections::BTreeSet<&str> = SHARP_ROWS.iter().copied().collect();
        assert_eq!(
            registered, targeted,
            "the registry no longer spells exactly S7's ten sharp rows. A row that \
             LEFT is coverage this arm silently lost; a row that arrived is one S7 \
             has not classified. Re-derive the list against \
             `docs/planning/engine/simulation-authority-and-determinism.md` rather \
             than editing SHARP_ROWS to match the registry"
        );

        let expected: std::collections::BTreeMap<&str, &str> =
            EXPECTED_TO_DIFFER.iter().copied().collect();
        // ⛔⛤ **EVERY TICK, BECAUSE A LADDER CANNOT SEE A SHORT-LIVED ROW — AND
        // THAT, NOT A MISSING ROUTE, IS WHY `portal.emission` READ SILENT UNTIL
        // 2026-09-17.** The four-rung ladder sampled 0/1/30/120. `PortalEmission`
        // lives `PortalTuning::emission_time_s` = 0.18 s, about 11 ticks, and the
        // driven `portal_lab` walk carries it at ticks 50-60, 68-78 and 140-150:
        // every window falls in a gap, and the widest gap was 90 ticks. A sample
        // point chosen to land inside an 11-tick window would be a magic number
        // that any movement-tuning change silently retires, so the arm samples
        // them all. ⇒ The 121 observation points are a SUPERSET of the old four,
        // and the labels-vs-delta error the GPT review of 2026-09-16 named here
        // (advancing by the label each time, so 0/1/30/120 were really 0/1/31/151)
        // is now unspellable: there is one index and it is both.
        // ⛔ PER ROOM, because the union cannot say WHICH walk carries a row —
        // and that attribution is what turns "no route places it" into a road.
        let mut here = std::collections::BTreeSet::new();
        for step in 0..=120usize {
            if step > 0 {
                advance(&mut fresh, step - 1, *driven, *presses_from);
                advance(&mut veteran, step - 1, *driven, *presses_from);
            }
            let ours = census(&mut fresh, &keep);
            let theirs = census(&mut veteran, &keep);
            // ⛔ ONLY ROWS WITH CARRIERS SAY ANYTHING. A row at count 0 in both hosts
            // agrees the way two empty sets agree, so it is not counted as compared.
            here.extend(
                ours.iter()
                    .filter(|(_, (count, _))| *count > 0)
                    .map(|(row, _)| row.clone()),
            );
            let unexpected: Vec<String> = ours
                .iter()
                .filter(|(row, reading)| {
                    theirs.get(*row) != Some(*reading) && !expected.contains_key(row.as_str())
                })
                .map(|(row, reading)| {
                    format!("{row}  fresh={reading:?} veteran={:?}", theirs.get(row))
                })
                .collect();
            assert!(
                unexpected.is_empty(),
                "after {step} steps, a SHARP unchecksummed row differs between \
                 two hosts whose only difference is which routes they visited first \
                 ({fresh_tokens} vs {veteran_tokens}).\n  {}\n\n\
                 ⛔ Nothing two peers compare would notice this: these rows are \
                 outside the peer checksum by construction. See S7 in \
                 `docs/planning/engine/simulation-authority-and-determinism.md`.",
                unexpected.join("\n  ")
            );
        }
        eprintln!("[sharp-rows] room {room_label} carried {here:?}");
        compared.extend(here);
    }

    // ⛔⛤ **THE COVERAGE IS PINNED AS A SET, BECAUSE THE FLOOR BELOW CANNOT SEE
    // IT ERODE.** `!compared.is_empty()` answers only "did this compare
    // anything", so seven rows losing their carriers while the eighth agreed
    // would read green. A row that LEAVES this set is coverage this arm lost in
    // silence — usually a room rename, since the override falls back to the
    // authored start room when it cannot resolve. A row that JOINS it is a room
    // authoring something S7 has not counted. Either way re-derive the split
    // from the walk rather than editing this list to match it.
    //
    // ⇒ **THE ONE THAT IS NOT HERE IS NOT AN OVERSIGHT, AND IT IS NOW GONE
    // ENTIRELY.** `gravity.flip_switch` was measured 2026-09-17 to be placeable
    // by no route at all: its only mutable writer was registered once in the
    // workspace and that registration was inside a `#[cfg(test)]` module.
    // `Q137` ruled on 2026-09-19 that gravity switching stays and the
    // unreachable overlap plate goes, so the row was deleted rather than
    // covered.
    //
    // ⛔⛤ **`boss.death_animation` WAS A SECOND, ON THE SAME MISTAKE AS THE
    // THIRD.** It was read as needing "a boss to die, the most expensive fixture
    // of the set". A boss does not have to die: the component is inserted at
    // SPAWN, so `basement_boss` carries it. Twice in one day a row read as
    // unreachable because the sentence described the EVENT the field is named
    // for rather than the code that inserts it — so read the insert site, not
    // the field name.
    //
    // ⛔⛤ **`portal.emission` WAS A THIRD, AND ITS STATED REASON WAS WRONG IN
    // BOTH HALVES.** It was read as needing an aimed script because the
    // gun-carrying walk never straddled what it shot. It needed no gun: a room
    // already in this list AUTHORS the aperture, and the row was invisible
    // because the observation ladder's narrowest gap was 29 ticks and the
    // component lives 11. A row can read "no route places it" when what is
    // missing is the LOOK, not the road.
    const CARRIED_BY_THE_WALK: &[&str] = &[
        "actor.animation_facts",
        "actor.render_size",
        "body.death_beat",
        "entity.transform",
        "feature.hazard",
        "item.ground_item",
        "player.blink_camera_state",
        "portal.emission",
        "portal.placed",
        "portal.shot",
    ];
    let carried: std::collections::BTreeSet<&str> =
        CARRIED_BY_THE_WALK.iter().copied().collect();
    assert_eq!(
        compared.iter().map(String::as_str).collect::<std::collections::BTreeSet<_>>(),
        carried,
        "the rooms in this walk no longer carry exactly the sharp rows they were measured to carry on 2026-09-17. {} of {} sharp rows are registered",
        registered_sharp_rows,
        SHARP_ROWS.len()
    );

    // ⛔ THE ANTI-VACUITY FLOOR, ON THE INTERSECTION RATHER THAN ITS OPERANDS. A
    // join keyed wrongly — row names on one side, type names on the other —
    // returns an empty map, and every assertion above then passes over nothing.
    assert!(
        !compared.is_empty(),
        "no sharp row had a single carrier in either host, so this arm compared \
         nothing: the registry spells {} of the {} sharp rows, and the probe \
         census matched {}",
        registered_sharp_rows,
        SHARP_ROWS.len(),
        compared.len()
    );
    eprintln!(
        "[sharp-rows] {} of {} sharp rows registered, {} carried state and were \
         compared: {:?}",
        registered_sharp_rows,
        SHARP_ROWS.len(),
        compared.len(),
        compared
    );
}

#[test]
fn the_peer_visible_surface_does_not_record_which_route_the_host_visited_first() {
    use ambition_platformer2d::rollback::{RollbackChecksumProbes, RollbackRegistry};

    /// Rows that differ for a reason already owned elsewhere. ⛔ A row here is a
    /// reading, not a waiver: each names the owner that has it, so a NEW
    /// divergence cannot hide among them.
    const EXPECTED_TO_DIFFER: &[(&str, &str)] = &[
        // ⛔ `AmbitionGameSave` WAS HERE (Q129) AND IS NOT NOW. It differed
        // because the veteran's Sanic and Mary-O sessions wrote their room
        // visits into the one process-wide save. The session activation now
        // gives the save to its experience (`SaveOwner`), so both hosts reach
        // Ambition with Ambition's save, and the save stays in the checksum.
        // ⛔⛤ **`TransactionId` WAS HERE AND IS NOT NOW, BECAUSE THE INSTRUMENT
        // WAS THE DEFECT.** The waiver read *"NOT A DIVERGENCE — the probe
        // measures `census_state` while the peer checksum is
        // `peer_stable_checksum`"*, with both hosts' hand-folded projections
        // recorded as `(18, 5177721695145214374)`. Three registration arms hand
        // `projection` to GGRS and recorded the probe with the WHOLE-STATE
        // census, so the census asked the restore question and this arm read the
        // answer as a peer divergence. Each of those arms declares a peer census
        // now (`ChecksumProbe::with_peer`), this arm calls
        // `census_all_as_peers_compare`, and the row needs no waiver.
    ];

    fn build(veteran: bool) -> App {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        settle(&mut app);
        if veteran {
            for provider in ["Sanic", "Mary-O"] {
                launch_labeled(&mut app, provider);
                settle(&mut app);
                app.world_mut().write_message(ShellCommand::QuitToHome);
                settle(&mut app);
            }
        }
        launch_labeled(&mut app, "Ambition");
        settle(&mut app);
        app
    }

    fn peer_types(app: &App) -> std::collections::BTreeSet<String> {
        app.world()
            .get_resource::<RollbackRegistry>()
            .expect("the rollback host installs a registry")
            .descriptors()
            .filter(|descriptor| descriptor.kind.feeds_peer_checksum())
            .map(|descriptor| descriptor.type_name.clone())
            .collect()
    }

    fn census(
        app: &mut App,
        keep: &std::collections::BTreeSet<String>,
    ) -> std::collections::BTreeMap<String, (usize, u64)> {
        let probes = app
            .world()
            .get_resource::<RollbackChecksumProbes>()
            .cloned()
            .expect("the rollback host registers probes");
        // ⛔ THE PEER QUESTION, ASKED THROUGH THE PEER PROJECTION. `census_all`
        // is the RESTORE question — whole state, local terms included, which is
        // what a rewind must put back — and asking it here over-reports for
        // every type whose peer checksum deliberately drops a host-local term.
        probes
            .census_all_as_peers_compare(app.world_mut())
            .into_iter()
            .filter(|(name, _)| keep.contains(*name))
            .map(|(name, reading)| (name.to_owned(), (reading.count, reading.xor)))
            .collect()
    }

    let mut fresh = build(false);
    let mut veteran = build(true);

    // The control, first.
    let fresh_tokens = local_lifecycle_tokens(&mut fresh);
    let veteran_tokens = local_lifecycle_tokens(&mut veteran);
    assert_ne!(
        fresh_tokens, veteran_tokens,
        "the two hosts reached Ambition with the same local lifecycle state, so \
         nothing below is about a host's history reaching its peer state"
    );

    let keep = peer_types(&fresh);
    assert_eq!(
        keep,
        peer_types(&veteran),
        "the two hosts register different peer-visible sets, so the comparison \
         below is between two different questions"
    );
    // ⛔⛤ **THE SPLIT THIS ARM DEPENDS ON, ASSERTED RATHER THAN ASSUMED.**
    // `census_all_as_peers_compare` falls back to whole state for a registration
    // that declares no peer projection, and that fallback is correct — but if the
    // three `*_canonical_checksum` arms stopped declaring one, this arm would
    // quietly return to asking the RESTORE question and `TransactionId` would
    // redden with a message about a divergence that is not one. So the premise is
    // checked here, where losing it is loud.
    let projected = fresh
        .world()
        .get_resource::<RollbackChecksumProbes>()
        .expect("the rollback host registers probes")
        .peer_projected_type_names();
    assert!(
        projected.contains("ambition_platformer2d_shared_tangle::construction::TransactionId"),
        "no registration declares a peer projection for `TransactionId`, so this \
         arm is comparing its WHOLE state — session stamp and app-local content \
         epoch included — and any difference it reports is the instrument. \
         {} type(s) declare one: {projected:?}",
        projected.len()
    );
    // 139 at schema 285 (2026-10-01): the boss specials' `content.*` rows left
    // with their native systems (281-285), so the floor came down from 140.
    assert!(
        keep.len() >= 130,
        "only {} registrations feed the peer checksum, so this arm is reading a \
         fragment of the surface rather than the surface",
        keep.len()
    );

    let expected: std::collections::BTreeMap<&str, &str> =
        EXPECTED_TO_DIFFER.iter().copied().collect();
    let mut moved = 0usize;
    let mut previous = None;
    // ⛔ ABSOLUTE LABELS, DELTA ADVANCE. See the sharp-row arm above: this
    // advanced by the label each time and sampled 0/1/31/151 while reporting
    // 0/1/30/120.
    let mut advanced = 0usize;
    for step in [0usize, 1, 30, 120] {
        for _ in advanced..step {
            fresh.update();
            veteran.update();
        }
        advanced = step;
        let ours = census(&mut fresh, &keep);
        let theirs = census(&mut veteran, &keep);
        if previous.as_ref().is_some_and(|before| before != &ours) {
            moved += 1;
        }
        previous = Some(ours.clone());

        let differing: Vec<&String> = ours
            .iter()
            .filter(|(name, reading)| theirs.get(*name) != Some(*reading))
            .map(|(name, _)| name)
            .collect();
        let unexpected: Vec<String> = differing
            .iter()
            .filter(|name| !expected.contains_key(name.as_str()))
            .map(|name| {
                format!(
                    "{name}  fresh={:?} veteran={:?}",
                    ours.get(*name),
                    theirs.get(*name)
                )
            })
            .collect();
        assert!(
            unexpected.is_empty(),
            "after {step} more steps, peer-visible state differs between two \
             hosts whose only difference is which routes they visited first \
             ({fresh_tokens} vs {veteran_tokens}).\n  {}\n\n\
             Before treating one as a defect, read its registration kind: for the \
             three `*_canonical_checksum` arms the probe censuses `census_state`, \
             not the projection peers compare, and `TransactionId` is the \
             standing example of a row that differs here and agrees there.",
            unexpected.join("\n  ")
        );

        // ⛔ AND THE ROWS WE EXPECT TO DIFFER MUST STILL DIFFER. Each is a live
        // finding or an open question; one going quiet means it was closed and
        // nobody deleted its row, and the next reader would inherit a list that
        // no longer describes anything.
        if step == 0 {
            for (name, why) in EXPECTED_TO_DIFFER {
                assert!(
                    differing.iter().any(|found| found.as_str() == *name),
                    "`{name}` no longer differs between the two hosts. If that is \
                     a repair, delete its row here; if it is an accident, the \
                     reason it was listed is: {why}"
                );
            }
        }
    }

    // ⭐ THE MOTION FLOOR. A census that takes one value across the whole window
    // agrees with itself for free — the trap
    // `simulation-authority-and-determinism.md` records one section below its S7
    // table, where 36 clean comparisons were all of `0.000`.
    assert!(
        moved > 0,
        "the peer-visible census never moved across the window, so the agreement \
         above is about a world at rest"
    );
}

/// How the second session of a session-edge arm comes up.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SessionSuccession {
    /// `ShellCommand::ReplaceWith`: one frame retires the old session and
    /// activates the new one (a world reload, a restart).
    ReplacedInPlace,
    /// `ShellCommand::QuitToHome`, the title, then a launch.
    ThroughTheTitle,
}

impl SessionSuccession {
    const BOTH: [Self; 2] = [Self::ReplacedInPlace, Self::ThroughTheTitle];

    /// End the session `first` of `veteran` and step to the frame that
    /// activates the next one.
    fn follow(
        self,
        veteran: &mut App,
        route: &ambition_platformer2d::game_shell::ShellRouteId,
        first: SessionScopeId,
    ) -> SessionScopeId {
        match self {
            Self::ReplacedInPlace => {
                veteran.world_mut().write_message(ShellCommand::ReplaceWith {
                    route: route.clone(),
                    request: None,
                });
            }
            Self::ThroughTheTitle => {
                veteran.world_mut().write_message(ShellCommand::QuitToHome);
                settle(veteran);
                assert_eq!(live_scope(veteran), None, "the title has no session");
                veteran
                    .world_mut()
                    .write_message(ShellCommand::GoTo(route.clone()));
            }
        }
        let second = enter_the_next_session(veteran, Some(first));
        assert_ne!(first, second);
        second
    }
}

/// One reading of what two hosts compare at a session edge: each row, with its
/// `(count, xor)`.
type EdgeCensus = std::collections::BTreeMap<String, (usize, u64)>;

/// The rows that two peers compare.
fn peer_census(app: &mut App) -> EdgeCensus {
    use ambition_platformer2d::rollback::{RollbackChecksumProbes, RollbackRegistry};
    let probes = app
        .world()
        .get_resource::<RollbackChecksumProbes>()
        .cloned()
        .expect("the rollback host registers probes");
    let peer_types: std::collections::BTreeSet<String> = app
        .world()
        .resource::<RollbackRegistry>()
        .descriptors()
        .filter(|descriptor| descriptor.kind.feeds_peer_checksum())
        .map(|descriptor| descriptor.type_name.clone())
        .collect();
    probes
        .census_all_as_peers_compare(app.world_mut())
        .into_iter()
        .filter(|(name, _)| peer_types.contains(*name))
        .map(|(name, reading)| (name.to_owned(), (reading.count, reading.xor)))
        .collect()
}

/// The named rows of the whole census, each with the prefix `whole `. Peers do
/// not compare these rows, so [`peer_census`] does not have them.
///
/// ⛔ A name that matches no row compares nothing, so each name must be there.
fn whole_census_of(app: &mut App, rows: &[&str]) -> EdgeCensus {
    use ambition_platformer2d::rollback::RollbackChecksumProbes;
    let probes = app
        .world()
        .get_resource::<RollbackChecksumProbes>()
        .cloned()
        .expect("the rollback host registers probes");
    let whole: std::collections::BTreeMap<&str, _> =
        probes.census_all(app.world_mut()).into_iter().collect();
    rows.iter()
        .map(|row| {
            let reading = whole
                .get(row)
                .unwrap_or_else(|| panic!("the whole census has no row `{row}`"));
            (format!("whole {row}"), (reading.count, reading.xor))
        })
        .collect()
}

/// The route of the launcher's Ambition row.
fn ambition_route(app: &App) -> ambition_platformer2d::game_shell::ShellRouteId {
    app.world()
        .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
        .launch_entries()
        .iter()
        .find(|entry| entry.label == "Ambition")
        .expect("the launcher offers the Ambition row")
        .route_id
        .clone()
}

/// Step to the frame that activates the next session.
fn enter_the_next_session(app: &mut App, before: Option<SessionScopeId>) -> SessionScopeId {
    let mut frames = 0;
    loop {
        match live_scope(app) {
            Some(scope) if Some(scope) != before => return scope,
            _ => {}
        }
        app.update();
        frames += 1;
        assert!(frames < 200, "no new session came up");
    }
}

/// Each room-scoped entity that no session owns, by name.
///
/// The session retirement despawns by the session stamp only, so an entity
/// here outlives its session.
fn room_scoped_with_no_session(app: &mut App) -> Vec<String> {
    use ambition_platformer2d::platformer::lifecycle::RoomScopedEntity;
    let mut names: Vec<String> = app
        .world_mut()
        .query_filtered::<(Entity, Option<&Name>), (With<RoomScopedEntity>, Without<SessionScopedEntity>)>()
        .iter(app.world())
        .map(|(entity, name)| match name {
            Some(name) => name.to_string(),
            None => format!("{entity:?} (no name)"),
        })
        .collect();
    names.sort();
    names
}

/// A reading on each frame of the session, from the frame of its activation
/// to the first frame of tick `ticks`, keyed by `(tick, frame of that tick)`.
fn record_from_the_activation(
    app: &mut App,
    ticks: u64,
    read: impl Fn(&mut App) -> EdgeCensus,
) -> std::collections::BTreeMap<(u64, usize), EdgeCensus> {
    let mut out = std::collections::BTreeMap::new();
    let mut frame_of_tick = 0;
    let mut frames = 0;
    loop {
        let tick = sim_tick(app);
        out.insert((tick, frame_of_tick), read(app));
        if tick >= ticks {
            return out;
        }
        app.update();
        frame_of_tick = if sim_tick(app) == tick { frame_of_tick + 1 } else { 0 };
        frames += 1;
        assert!(frames < 600, "the session never reached tick {ticks}");
    }
}

/// ⭐ A SESSION STARTS FROM WHAT A FRESH HOST STARTS FROM, ON EVERY TICK FROM 0.
///
/// Two hosts with EQUAL saves: a veteran whose Ambition session follows another
/// one, and a fresh host that was given the veteran's save before its first
/// launch. What two peers compare must agree at each `SimTick`, from the tick
/// before the first advance.
///
/// ⛔ THE OLD SESSION MUST LEAVE SOMETHING, so it is not a quiet one. It turns a
/// gate-portal switch on and runs until that portal is `On`, then it ends in
/// an impact hitstop. Measured 2026-10-04, before the repair:
///
/// - `GatePortalPhases`: the veteran's portal was `On` from tick 0 and the fresh
///   host's was `Opening` until tick 40. For 39 ticks one peer could take the
///   gate and the other could not.
/// - `WorldTime`: the old session's last step at tick 0, against zero.
/// - `OwnedItemsBaseline`: the old session's bag at tick 0, against zeros,
///   with equal bags. The restore writes it on tick 1.
/// - `RequestedClockScale`, `ClockState`: repaired the same day; see
///   `id_peer_audit::a_new_session_starts_at_the_neutral_pace_with_an_empty_clock_bus`.
///
/// ⚠ WHY THE OLDER TWO-HOST ARM DID NOT SEE THEM.
/// `the_peer_visible_surface_does_not_record_which_route_the_host_visited_first`
/// takes its first reading after `settle`, which is past tick 0, and its veteran
/// played other games quietly. This arm reads the frame of the activation.
///
/// ⚠ NOT TWO PEERS. Two Apps with different local histories; see that arm.
#[test]
fn a_session_that_follows_another_starts_as_a_fresh_hosts_does() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::persistence::save_data::AmbitionGameSaveData;
    use ambition_platformer2d::world::rooms::{
        GateNetworkCatalog, GateNetworkState, GatePortalCommand, GatePortalPhase, GatePortalPhases, GatePortalRegistry,
    };
    use std::collections::{BTreeMap, BTreeSet};

    /// Rows that differ for a reason another owner has. ⛔ A row here is a
    /// reading, not a waiver, and it must still differ: see the end of the arm.
    const EXPECTED_TO_DIFFER_AT_TICK_ZERO: &[(&str, &str)] = &[];

    /// The comparison window covers the gate's opening duration and later ticks.
    const TICKS: u64 = 48;

    fn host() -> App {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        settle(&mut app);
        app
    }

    fn gate_phase(app: &App, zone: &str) -> GatePortalPhase {
        app.world().resource::<GatePortalPhases>().phase(zone)
    }

    for succession in SessionSuccession::BOTH {
        // ── The veteran: a first session that leaves something. ──
        let mut veteran = host();
        let route = ambition_route(&veteran);
        veteran
            .world_mut()
            .write_message(ShellCommand::GoTo(route.clone()));
        let first = enter_the_next_session(&mut veteran, None);
        settle(&mut veteran);
        let zone = veteran.world().resource::<GatePortalRegistry>().iter()
            .find(|(_, config)| matches!(&config.command, GatePortalCommand::Dialed))
            .map(|(zone, _)| zone.clone())
            .expect("the live hub registers a dialed gate");
        let catalog = veteran.world().resource::<GateNetworkCatalog>().clone();
        let far_zone = {
            let source = catalog.ring(&zone).expect("the gate belongs to the network");
            let far = catalog.rings.iter().find(|ring| ring.facility != source.facility)
                .expect("the network has another facility");
            far.zone.clone()
        };
        veteran.world_mut().resource_mut::<GateNetworkState>()
            .open_link(&catalog, &zone, &far_zone).unwrap();
        for _ in 0..60 {
            veteran.update();
        }
        veteran
            .world_mut()
            .resource_mut::<ambition_platformer2d::combat::impact_hitstop::ImpactHitstop>()
            .until_tick = Some(u64::MAX);
        settle(&mut veteran);
        // ⛔ THE PREMISE. A first session that leaves the defaults makes an
        // edge that carries state look the same as one that resets it.
        assert_eq!(
            gate_phase(&veteran, &zone),
            GatePortalPhase::On,
            "{succession:?}: the first session did not open the portal `{zone}`, \
             so it leaves no phase for the next session to inherit"
        );
        let last_step = veteran
            .world()
            .resource::<ambition_platformer2d::time::WorldTime>()
            .sim_dt();
        assert_eq!(last_step, 0.0, "{succession:?}: hitstop must freeze the first session");
        let save: AmbitionGameSaveData = veteran.world().resource::<AmbitionGameSave>().0.clone();

        succession.follow(&mut veteran, &route, first);

        // ── The fresh host, with the veteran's save. ──
        let mut fresh = host();
        fresh.world_mut().resource_mut::<AmbitionGameSave>().0 = save;
        fresh.world_mut().write_message(ShellCommand::GoTo(route));
        enter_the_next_session(&mut fresh, None);

        // ⛔ THE PREMISE OF THE COMPARISON. With different saves, a difference
        // below is the durable state and not the session edge.
        assert!(
            fresh.world().resource::<AmbitionGameSave>().0
                == veteran.world().resource::<AmbitionGameSave>().0,
            "{succession:?}: the two hosts start the session with different saves"
        );
        assert_eq!(
            (sim_tick(&fresh), sim_tick(&veteran)),
            (0, 0),
            "{succession:?}: a host already ran a tick, so the frame of the \
             activation was missed"
        );

        for app in [&mut fresh, &mut veteran] {
            app.world_mut().resource_mut::<GateNetworkState>()
                .open_link(&catalog, &zone, &far_zone).unwrap();
        }
        let fresh_readings = record_from_the_activation(&mut fresh, TICKS, peer_census);
        let veteran_readings = record_from_the_activation(&mut veteran, TICKS, peer_census);

        // ⭐ THE MOTION FLOOR. The fresh host's portal opens inside the window:
        // a window that ends before it compares a portal that never moved.
        assert_eq!(
            gate_phase(&fresh, &zone),
            GatePortalPhase::On,
            "{succession:?}: the fresh host's portal is not open after {TICKS} \
             ticks, so the window does not span its opening"
        );

        let expected: BTreeMap<&str, &str> =
            EXPECTED_TO_DIFFER_AT_TICK_ZERO.iter().copied().collect();
        let mut still_differs: BTreeSet<&str> = BTreeSet::new();
        let mut unexpected: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut compared = 0usize;
        for (at, ours) in &fresh_readings {
            // The two hosts can spend a different number of frames on tick 0
            // (a launch against a replace). A frame only one of them has is
            // not compared.
            let Some(theirs) = veteran_readings.get(at) else {
                continue;
            };
            compared += 1;
            for (name, reading) in ours {
                if theirs.get(name) == Some(reading) {
                    continue;
                }
                if at.0 == 0 {
                    if let Some((known, _)) = expected.get_key_value(name.as_str()) {
                        still_differs.insert(*known);
                        continue;
                    }
                }
                unexpected.entry(name.clone()).or_default().push(format!(
                    "tick {} frame {}: fresh={reading:?} veteran={:?}",
                    at.0,
                    at.1,
                    theirs.get(name)
                ));
            }
        }
        assert!(
            compared as u64 > TICKS,
            "{succession:?}: only {compared} frames were compared over {TICKS} ticks"
        );
        assert!(
            unexpected.is_empty(),
            "{succession:?}: peer-compared state differs between a session that \
             followed another one and the first session of a fresh host with the \
             same save. The old session left it, and nothing reset it at the \
             session edge (name it in its domain's `DomainDeclaration::session`).\n  {}",
            unexpected
                .iter()
                .map(|(name, hits)| format!(
                    "{name}: {} frame(s), first at {}, last at {}",
                    hits.len(),
                    hits[0],
                    hits[hits.len() - 1]
                ))
                .collect::<Vec<_>>()
                .join("\n  ")
        );
        // ⛔ AND THE ROW THAT IS EXPECTED TO DIFFER MUST STILL DIFFER. One going
        // quiet means it was repaired and nobody deleted its row.
        for (name, why) in EXPECTED_TO_DIFFER_AT_TICK_ZERO {
            assert!(
                still_differs.contains(name),
                "{succession:?}: `{name}` no longer differs at tick 0. If that is \
                 a repair, delete its row here; the reason it was listed is: {why}"
            );
        }
    }
}

/// ⭐ WHAT A SESSION SPAWNED AS IT RAN, AND WHAT ITS ROOM CYCLED, DOES NOT REACH
/// THE NEXT SESSION.
///
/// The method of [`a_session_that_follows_another_starts_as_a_fresh_hosts_does`],
/// in two rooms whose play leaves something that the hub does not:
///
/// - `portal_bridge`: the old session fires the portal gun until a portal is
///   placed. Measured 2026-10-04, before the repair: the placed portal was in
///   the next session's world on each of its first 31 ticks, with three shots
///   in flight at tick 0. The peer rows `RoomScopedEntity`, `InRoomInstance`,
///   `SimId` and `SimIdCounter` differed from a fresh host's on each tick. The
///   cause: these entities were spawned with a room scope and NO session owner
///   (a plain `Commands` helper that is deleted now), and the session
///   retirement despawns by the session stamp only. With the entities gone,
///   `PortalFrameHistory` still held one frame of the old session at tick 0.
/// - `you_have_to_cut_the_rope`: the old session replays the room once, which
///   advances `CutRopeHeavyObjectCycle`. Before the repair the next session
///   held index 1 on each tick and a fresh host held index 0, in the peer
///   checksum: one host hung the piano and the other hung the anvil.
///
/// ⛔ THE OLD SESSION MUST LEAVE IT. Each arm asserts what the session left
/// before it ends.
///
/// ⛔ A ROOM-SCOPED ENTITY WITH NO SESSION OWNER IS THE DEFECT, so the arm asks
/// for it by name at the end of the old session. The census after it reads the
/// consequence, and it also reads the resources.
///
/// ⚠ `PortalFrameHistory` is registered with a presence probe: its map
/// iterates in no fixed order. The arm gives it a value probe (the count of
/// frames), or the whole census reads `(1, 0)` on each host at each tick.
#[test]
fn what_a_session_spawned_and_cycled_does_not_reach_the_next_session() {
    use ambition_content::bosses::cut_rope::CutRopeHeavyObjectCycle;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::portal::{PlacedPortal, PortalFrameHistory, PortalShot};
    use ambition_platformer2d::rollback::RollbackChecksumProbes;
    use std::any::type_name;
    use std::collections::BTreeMap;

    /// The ticks compared. A shot of the old session was gone by tick 20.
    const TICKS: u64 = 30;

    struct Arm {
        room: &'static str,
        /// Play the old session until it holds what the next one must not, and
        /// assert that it does.
        leave: fn(&mut App),
        /// Rows that peers do not compare and that this arm must read.
        whole_rows: fn() -> Vec<&'static str>,
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    /// Fire the portal gun to the right until a portal is placed, then for
    /// five more steps, so the session ends with shots in flight.
    fn place_a_portal(app: &mut App) {
        let mut placed_at = None;
        for step in 0..200usize {
            ambition_platformer2d::sim::drive_control_frame(
                app.world_mut(),
                ambition_platformer2d::engine_core::ControlFrame {
                    axis_x: 1.0,
                    buttons: ControlButtons::NONE.press_if(ControlButton::ATTACK, step >= 20 && step % 10 == 0),
                    ..Default::default()
                },
            );
            app.update();
            if placed_at.is_none() && count::<PlacedPortal>(app) > 0 {
                placed_at = Some(step);
            }
            if placed_at.is_some_and(|at| step >= at + 5) {
                break;
            }
        }
        assert_eq!(
            active_room(app).as_deref(),
            Some("portal_bridge"),
            "premise: the walk stayed in the room"
        );
        assert!(
            count::<PlacedPortal>(app) >= 1 && count::<PortalShot>(app) >= 1,
            "premise: the old session ends with a placed portal and a shot in \
             flight; it has {} and {}",
            count::<PlacedPortal>(app),
            count::<PortalShot>(app)
        );
        assert!(
            app.world().resource::<PortalFrameHistory>().len() >= 1,
            "premise: the old session ends with a portal frame in the history"
        );
    }

    fn replay_the_room(app: &mut App) {
        assert_eq!(
            app.world().resource::<CutRopeHeavyObjectCycle>().current_dialogue_id(&app.world().resource::<ambition_content::tuning::AmbitionTuning>().0.cut_rope_trap),
            "anvil",
            "premise: the old session starts on the first prop"
        );
        app.world_mut().write_message(
            ambition_platformer2d::session::reset::RoomReplayRequested::manual(),
        );
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<CutRopeHeavyObjectCycle>().current_dialogue_id(&app.world().resource::<ambition_content::tuning::AmbitionTuning>().0.cut_rope_trap),
            "piano",
            "premise: the replay moved the cycle off its default"
        );
    }

    fn host(room: &str) -> App {
        let mut app = shell_host_app_started_in(
            ambition_platformer2d::runtime::SimulationHost::Rollback,
            Some(room),
        );
        settle(&mut app);
        assert!(
            app.world_mut()
                .resource_mut::<RollbackChecksumProbes>()
                .strengthen_resource_with::<PortalFrameHistory>(|history| history.len() as u64),
            "`PortalFrameHistory` has no probe to strengthen, so its row is not read"
        );
        app
    }

    let arms = [
        Arm {
            room: "portal_bridge",
            leave: place_a_portal,
            whole_rows: || {
                vec![
                    type_name::<PlacedPortal>(),
                    type_name::<PortalShot>(),
                    type_name::<PortalFrameHistory>(),
                ]
            },
        },
        Arm {
            room: "you_have_to_cut_the_rope",
            leave: replay_the_room,
            whole_rows: Vec::new,
        },
    ];

    for arm in &arms {
        for succession in SessionSuccession::BOTH {
            let room = arm.room;
            let whole_rows = (arm.whole_rows)();
            let read = |app: &mut App| {
                let mut census = peer_census(app);
                census.extend(whole_census_of(app, &whole_rows));
                census
            };

            // ── The veteran: a first session that leaves something. ──
            let mut veteran = host(room);
            let route = ambition_route(&veteran);
            veteran
                .world_mut()
                .write_message(ShellCommand::GoTo(route.clone()));
            let first = enter_the_next_session(&mut veteran, None);
            settle(&mut veteran);
            (arm.leave)(&mut veteran);
            let unowned = room_scoped_with_no_session(&mut veteran);
            assert!(
                unowned.is_empty(),
                "{room} {succession:?}: room-scoped entities with no session owner. \
                 The session retirement despawns by `SessionScopedEntity`, so \
                 these stay in the world of the next session. Spawn them with \
                 `spawn_room_in_session`.\n  {}",
                unowned.join("\n  ")
            );
            let save = veteran.world().resource::<AmbitionGameSave>().0.clone();
            succession.follow(&mut veteran, &route, first);

            // ── The fresh host, with the veteran's save. ──
            let mut fresh = host(room);
            fresh.world_mut().resource_mut::<AmbitionGameSave>().0 = save;
            fresh.world_mut().write_message(ShellCommand::GoTo(route));
            enter_the_next_session(&mut fresh, None);

            assert!(
                fresh.world().resource::<AmbitionGameSave>().0
                    == veteran.world().resource::<AmbitionGameSave>().0,
                "{room} {succession:?}: the two hosts start the session with different saves"
            );
            assert_eq!(
                (sim_tick(&fresh), sim_tick(&veteran)),
                (0, 0),
                "{room} {succession:?}: a host already ran a tick, so the frame \
                 of the activation was missed"
            );
            assert_eq!(
                (active_room(&fresh).as_deref(), active_room(&veteran).as_deref()),
                (Some(room), Some(room)),
                "{room} {succession:?}: a host did not start in the room"
            );

            let fresh_readings = record_from_the_activation(&mut fresh, TICKS, read);
            let veteran_readings = record_from_the_activation(&mut veteran, TICKS, read);

            let mut differs: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let mut compared = 0usize;
            for (at, ours) in &fresh_readings {
                // A frame that only one host has is not compared; see the arm
                // above.
                let Some(theirs) = veteran_readings.get(at) else {
                    continue;
                };
                compared += 1;
                for (name, reading) in ours {
                    if theirs.get(name) != Some(reading) {
                        differs.entry(name.clone()).or_default().push(format!(
                            "tick {} frame {}: fresh={reading:?} veteran={:?}",
                            at.0,
                            at.1,
                            theirs.get(name)
                        ));
                    }
                }
            }
            assert!(
                compared as u64 > TICKS,
                "{room} {succession:?}: only {compared} frames were compared over {TICKS} ticks"
            );
            assert!(
                differs.is_empty(),
                "{room} {succession:?}: a session that followed another one \
                 differs from the first session of a fresh host with the same \
                 save. The old session left it, and nothing ended it at the \
                 session edge.\n  {}",
                differs
                    .iter()
                    .map(|(name, hits)| format!(
                        "{name}: {} frame(s), first at {}, last at {}",
                        hits.len(),
                        hits[0],
                        hits[hits.len() - 1]
                    ))
                    .collect::<Vec<_>>()
                    .join("\n  ")
            );
        }
    }
}

/// ⭐ AN EFFECT THAT A SESSION ASKED FOR IS NOT PRESENTED BY THE NEXT ONE.
///
/// The effects of a session's last tick are on the presentation channels in
/// `PreUpdate` of the update that replaces it, and that update's `Update`
/// activates the next session. A reader that runs after the activation then
/// presents them for the next session: an effect in its room 0 (the first
/// room of each session has the same live key). And a camera that the old
/// session moved (a shake, a finishing zoom) is the camera of the next one.
///
/// The old session asks, on each update while it is the live one, for a
/// camera shake, a finishing zoom and an effect in room 0. From the frame of
/// the next activation, the camera is at rest and the effect is on no bus.
///
/// ⛔ THE CONTROL: a sound crosses. Its reader plays a sound only for the live
/// owner (`ActiveAudioSelection::accepts_request_owner`), and the host writes
/// to that channel also.
///
/// ⚠ THIS ARM IS THE ONLY WITNESS OF THAT. Measured 2026-10-04: with the
/// sound channel emptied at the activation too, the whole of `app_it` fails
/// only the control below.
///
/// ⚠ THE FIXTURE WRITES IN `PreUpdate`, where a rollback host releases the
/// confirmed effects. A message that the test writes between two updates does
/// not reach the edge: a replacement takes effect on the second update, and a
/// bus keeps a message for two (measured 2026-10-04).
#[test]
fn an_effect_that_a_session_asked_for_is_not_presented_by_the_next() {
    use ambition_platformer2d::camera_presentation::{CameraShakeState, FinishZoomState};
    use ambition_platformer2d::platformer::camera_ease::{CameraShakeRequest, FinishZoomRequest};
    use ambition_platformer2d::platformer::lifecycle::{ActiveSessionScope, LiveRoomInstance};
    use ambition_platformer2d::sfx::{AudioContextOwner, OwnedSfxMessage, PresentationSourceId, SfxMessage};
    use ambition_platformer2d::vfx::vfx::VfxMessage;
    use ambition_platformer2d::vfx::VfxInRoom;
    use bevy::ecs::message::Messages;

    /// A position that no effect of the game has.
    const MARK: Vec2 = Vec2::new(12345.0, -6789.0);

    /// The session that asks.
    #[derive(Resource)]
    struct Asks(SessionScopeId);

    fn the_old_session_asks(
        asks: Option<Res<Asks>>,
        active: Res<ActiveSessionScope>,
        mut shakes: MessageWriter<CameraShakeRequest>,
        mut zooms: MessageWriter<FinishZoomRequest>,
        mut effects: MessageWriter<VfxInRoom>,
        mut sounds: MessageWriter<OwnedSfxMessage>,
    ) {
        if !asks.is_some_and(|asks| active.current() == Some(asks.0)) {
            return;
        }
        shakes.write(CameraShakeRequest { amplitude_px: 6.0, room: None });
        zooms.write(FinishZoomRequest { closeness: 1.0, room: None });
        effects.write(VfxInRoom {
            room: Some(LiveRoomInstance::ACTIVATION),
            vfx: VfxMessage::CoinPop { pos: MARK },
        });
        sounds.write(OwnedSfxMessage {
            group: None,
            owner: Some(AudioContextOwner::Frontend(u64::MAX)),
            source: PresentationSourceId::new("test.a_sound_the_host_wrote"),
            request: SfxMessage::Hit { pos: MARK },
            space: None,
        });
    }

    // A new cursor reads each message that the bus still holds.
    fn marked_effects(app: &App) -> usize {
        let messages = app.world().resource::<Messages<VfxInRoom>>();
        messages
            .get_cursor()
            .read(messages)
            .filter(|effect| matches!(effect.vfx, VfxMessage::CoinPop { pos } if pos == MARK))
            .count()
    }
    fn marked_sounds(app: &App) -> usize {
        let messages = app.world().resource::<Messages<OwnedSfxMessage>>();
        messages
            .get_cursor()
            .read(messages)
            .filter(|sound| matches!(sound.request, SfxMessage::Hit { pos } if pos == MARK))
            .count()
    }
    fn camera(app: &App) -> (f32, f32) {
        (
            app.world().resource::<CameraShakeState>().amplitude_px,
            app.world().resource::<FinishZoomState>().closeness,
        )
    }

    for succession in SessionSuccession::BOTH {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        app.add_systems(PreUpdate, the_old_session_asks);
        settle(&mut app);
        let route = ambition_route(&app);
        app.world_mut().write_message(ShellCommand::GoTo(route.clone()));
        let first = enter_the_next_session(&mut app, None);
        settle(&mut app);
        app.insert_resource(Asks(first));
        settle(&mut app);
        assert_eq!(
            (camera(&app), marked_effects(&app) > 0, marked_sounds(&app) > 0),
            ((6.0, 1.0), true, true),
            "{succession:?} premise: the old session moves its camera, and its \
             effect and the sound are on the bus"
        );

        succession.follow(&mut app, &route, first);

        if succession == SessionSuccession::ReplacedInPlace {
            assert!(
                marked_sounds(&app) > 0,
                "{succession:?} control: the activation took a sound from the bus"
            );
        }
        for frame in 0..=10 {
            assert_eq!(
                camera(&app),
                (0.0, 0.0),
                "{succession:?}, frame {frame} of the next session: its camera \
                 (shake px, zoom closeness) moves for a request of the session \
                 that ended"
            );
            assert_eq!(
                marked_effects(&app),
                0,
                "{succession:?}, frame {frame} of the next session: an effect \
                 of the session that ended is on the bus, in a room the next \
                 session has too"
            );
            app.update();
        }
    }
}

/// ⭐ A BAG THAT A SESSION CHANGED REACHES A LATER SESSION THROUGH ITS SAVE ONLY.
///
/// The bag (`OwnedItems`) is one process resource. This arm is the method of
/// [`a_session_that_follows_another_starts_as_a_fresh_hosts_does`] with a
/// first session that CHANGES the bag: it is granted bombs through the item
/// request. That walk did not change the bag, so it compared two starter bags.
///
/// - The same experience (a replacement in place, and through the title): the
///   veteran against a fresh host that was given the veteran's save.
/// - Another experience: the veteran then enters Sanic, against a fresh host
///   that enters Sanic first.
///
/// The readings on each frame from the activation: the bombs in the bag, the
/// items that the live save lists, and what two peers compare.
#[test]
fn a_bag_that_a_session_changed_reaches_a_later_session_through_its_save_only() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    type OwnedItems = ambition_platformer2d::item::OwnedItems;
    type ItemGrantRequested = ambition_platformer2d::item::ItemGrantRequested;

    /// One bomb more than the starter stock (bombs stack, to 9).
    const BOMBS: u32 = 1;
    const TICKS: u64 = 30;

    fn host() -> App {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        settle(&mut app);
        app
    }

    fn route_labeled(app: &App, label: &str) -> ambition_platformer2d::game_shell::ShellRouteId {
        app.world()
            .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
            .launch_entries()
            .iter()
            .find(|entry| entry.label == label)
            .unwrap_or_else(|| panic!("the launcher offers no `{label}` row"))
            .route_id
            .clone()
    }

    fn bombs_in_the_bag(app: &App) -> u32 {
        app.world().resource::<OwnedItems>().count(ambition_platformer2d::items::test_item("bomb"))
    }

    /// The count of all the items that the live save lists.
    fn items_in_the_save(app: &App) -> u32 {
        app.world()
            .resource::<AmbitionGameSave>()
            .0
            .items()
            .iter()
            .map(|item| item.count)
            .sum()
    }

    /// The peer census, with the two bomb readings as rows of their own.
    fn reading(app: &mut App) -> EdgeCensus {
        let mut census = peer_census(app);
        census.insert("bombs in the bag".to_owned(), (1, u64::from(bombs_in_the_bag(app))));
        census.insert("items in the save".to_owned(), (1, u64::from(items_in_the_save(app))));
        census
    }

    /// A host whose Ambition session was granted the bombs, with the scope of
    /// that session and the save it leaves.
    fn veteran_with_a_changed_bag() -> (App, SessionScopeId, u32) {
        let mut veteran = host();
        let route = ambition_route(&veteran);
        veteran.world_mut().write_message(ShellCommand::GoTo(route));
        let first = enter_the_next_session(&mut veteran, None);
        for _ in 0..30 {
            veteran.update();
        }
        let before = bombs_in_the_bag(&veteran);
        let saved_before = items_in_the_save(&veteran);
        veteran.world_mut().write_message(ItemGrantRequested {
            participant: None,
            item: ambition_platformer2d::items::test_item("bomb"),
            count: BOMBS,
        });
        for _ in 0..30 {
            veteran.update();
        }
        // ⛔ THE PREMISE. A first session that leaves the starter bag makes an
        // edge that carries the bag look the same as one that does not.
        assert_eq!(
            bombs_in_the_bag(&veteran),
            before + BOMBS,
            "the first session was not granted the bombs"
        );
        assert_eq!(
            items_in_the_save(&veteran),
            saved_before + BOMBS,
            "the save of the first session does not list the bombs"
        );
        (veteran, first, before)
    }

    /// Each row that differs between the two hosts, with its frames.
    fn differences(
        fresh: &std::collections::BTreeMap<(u64, usize), EdgeCensus>,
        veteran: &std::collections::BTreeMap<(u64, usize), EdgeCensus>,
    ) -> (usize, std::collections::BTreeMap<String, Vec<String>>) {
        let mut out: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        let mut compared = 0;
        for (at, ours) in fresh {
            let Some(theirs) = veteran.get(at) else {
                continue;
            };
            compared += 1;
            for (name, value) in ours {
                if theirs.get(name) != Some(value) {
                    out.entry(name.clone()).or_default().push(format!(
                        "tick {} frame {}: fresh={value:?} veteran={:?}",
                        at.0,
                        at.1,
                        theirs.get(name)
                    ));
                }
            }
        }
        (compared, out)
    }

    fn report(differing: &std::collections::BTreeMap<String, Vec<String>>) -> String {
        differing
            .iter()
            .map(|(name, hits)| {
                format!(
                    "{name}: {} frame(s), first at {}, last at {}",
                    hits.len(),
                    hits[0],
                    hits[hits.len() - 1]
                )
            })
            .collect::<Vec<_>>()
            .join("\n  ")
    }

    let mut wrong: Vec<String> = Vec::new();

    // ── The same experience. ──
    for succession in SessionSuccession::BOTH {
        let (mut veteran, first, before) = veteran_with_a_changed_bag();
        let route = ambition_route(&veteran);
        succession.follow(&mut veteran, &route, first);
        // The save the second session starts from. The first session's end
        // writes durable state that moves on its own (Hobford's residents
        // travel), so a copy taken before that end is an older save.
        let save = veteran.world().resource::<AmbitionGameSave>().0.clone();

        let mut fresh = host();
        fresh.world_mut().resource_mut::<AmbitionGameSave>().0 = save;
        fresh.world_mut().write_message(ShellCommand::GoTo(route));
        enter_the_next_session(&mut fresh, None);
        assert!(
            fresh.world().resource::<AmbitionGameSave>().0
                == veteran.world().resource::<AmbitionGameSave>().0,
            "{succession:?}: the two hosts start the session with different saves"
        );

        let fresh_readings = record_from_the_activation(&mut fresh, TICKS, reading);
        let veteran_readings = record_from_the_activation(&mut veteran, TICKS, reading);
        // The save reached the bag of each host inside the window.
        assert_eq!(
            (bombs_in_the_bag(&fresh), bombs_in_the_bag(&veteran)),
            (before + BOMBS, before + BOMBS),
            "{succession:?}: a host does not have the saved bombs after {TICKS} ticks"
        );
        let (compared, differing) = differences(&fresh_readings, &veteran_readings);
        assert!(compared as u64 > TICKS);
        eprintln!("[changed-bag] same experience, {succession:?}: {}", report(&differing));
        if !differing.is_empty() {
            wrong.push(format!(
                "{succession:?}, the same experience:\n  {}",
                report(&differing)
            ));
        }
    }

    // ── Another experience. ──
    {
        let (mut veteran, first, _) = veteran_with_a_changed_bag();
        let sanic = route_labeled(&veteran, "Sanic");
        veteran.world_mut().write_message(ShellCommand::ReplaceWith {
            route: sanic.clone(),
            request: None,
        });
        let second = enter_the_next_session(&mut veteran, Some(first));
        assert_ne!(first, second);
        // ⛔ THE PREMISE. With no inventory in the save, the restore keeps the
        // live bag, so the bag of this session is what the process holds.
        assert!(
            !veteran.world().resource::<AmbitionGameSave>().0.inventory_saved(),
            "the save of the Sanic session has an inventory at its activation"
        );

        let mut fresh = host();
        fresh.world_mut().write_message(ShellCommand::GoTo(sanic));
        enter_the_next_session(&mut fresh, None);

        let fresh_readings = record_from_the_activation(&mut fresh, TICKS, reading);
        let veteran_readings = record_from_the_activation(&mut veteran, TICKS, reading);
        let (compared, differing) = differences(&fresh_readings, &veteran_readings);
        assert!(compared as u64 > TICKS);
        eprintln!(
            "[changed-bag] another experience: bag fresh {} veteran {}; save fresh {} veteran {}\n  {}",
            bombs_in_the_bag(&fresh),
            bombs_in_the_bag(&veteran),
            items_in_the_save(&fresh),
            items_in_the_save(&veteran),
            report(&differing)
        );
        if !differing.is_empty() {
            wrong.push(format!("another experience (Sanic):\n  {}", report(&differing)));
        }
    }

    assert!(
        wrong.is_empty(),
        "a session reads a bag that its own save did not give it:\n{}",
        wrong.join("\n")
    );
}

/// ⭐ THE PERSON WHO COMES OUT OF A DEFEATED BOSS ENDS WITH THE SESSION.
///
/// The cut-rope room spawns a person when its boss is cleared, at run time and
/// not through room construction. Each other spawn of a room occupant takes a
/// session scope. This one was a plain `spawn` with the room stamps put on by
/// hand, so no session owned it and the session retirement did not end it.
///
/// ⚠ A CENSUS OF TWO HOSTS DOES NOT SEE THIS. The fresh host spawns the same
/// person with the same missing owner, so the peer rows agree. The readings
/// are the owner of the entity, the world at the title, and whether the next
/// session has the entity of the session that ended.
#[test]
fn the_victory_npc_of_a_cleared_boss_ends_with_its_session() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::persistence::save_data::PersistedEncounterState;

    const ROOM: &str = "you_have_to_cut_the_rope";
    const NPC: &str = "Post-boss NPC: Smirking Behemoth victory";

    fn npcs(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        world
            .query::<(Entity, &Name)>()
            .iter(world)
            .filter(|(_, name)| name.as_str() == NPC)
            .map(|(entity, _)| entity)
            .collect()
    }

    /// Step until the room has its person, 120 frames at most.
    fn the_person(app: &mut App) -> Vec<Entity> {
        for _ in 0..120 {
            let found = npcs(app);
            if !found.is_empty() {
                return found;
            }
            app.update();
        }
        Vec::new()
    }

    // Each wrong reading, so one run names all of them.
    let mut wrong: Vec<String> = Vec::new();
    for succession in SessionSuccession::BOTH {
        let mut app = shell_host_app_started_in(
            ambition_platformer2d::runtime::SimulationHost::Rollback,
            Some(ROOM),
        );
        settle(&mut app);
        let route = ambition_route(&app);
        app.world_mut().write_message(ShellCommand::GoTo(route.clone()));
        let first = enter_the_next_session(&mut app, None);
        assert_eq!(active_room(&app).as_deref(), Some(ROOM));
        // The save records a defeat by the id of the placement, and the room
        // is the authority for that id.
        let placements: Vec<String> = {
            let world = app.world_mut();
            world
                .query::<&ambition_platformer2d::boss_encounter::BossConfig>()
                .iter(world)
                .map(|config| config.id.clone())
                .collect()
        };
        assert_eq!(placements.len(), 1, "the room has one boss placement");
        app.world_mut()
            .resource_mut::<AmbitionGameSave>()
            .0
            .set_boss(placements[0].clone(), PersistedEncounterState::Cleared);

        let old = the_person(&mut app);
        assert_eq!(
            old.len(),
            1,
            "the premise: a session whose save says the boss is cleared has \
             one victory person"
        );
        let unowned = room_scoped_with_no_session(&mut app);
        if !unowned.is_empty() {
            wrong.push(format!(
                "{succession:?}: room-scoped entities that no session owns: {unowned:?}"
            ));
        }

        if succession == SessionSuccession::ThroughTheTitle {
            app.world_mut().write_message(ShellCommand::QuitToHome);
            settle(&mut app);
            assert_eq!(live_scope(&app), None, "the title has no session");
            let left = npcs(&mut app).len();
            if left != 0 {
                wrong.push(format!(
                    "{left} victory person(s) in the world at the title, after \
                     the session ended"
                ));
            }
            app.world_mut().write_message(ShellCommand::GoTo(route.clone()));
            enter_the_next_session(&mut app, None);
        } else {
            succession.follow(&mut app, &route, first);
        }
        // The next session is built with the boss cleared in its save.
        let new = the_person(&mut app);
        if new.len() != 1 {
            wrong.push(format!(
                "{succession:?}: the next session has {} victory persons, not 1",
                new.len()
            ));
        } else if new == old {
            wrong.push(format!(
                "{succession:?}: the next session has the victory person of the \
                 session that ended"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The fixture of the candidate-save witnesses: a host whose Ambition save
/// is stated, and the readings that tell a world built from one save from a
/// world built from another.
/// ⭐ EACH EXPERIENCE BEGINS WITH ITS OWN BAG.
///
/// The starting bag is an authored first condition of an experience
/// (`PlatformerExperienceAuthoring::with_initial_inventory`). It was a value
/// of the process: the bag that the composition was built with, given to each
/// session of each experience. On the shell host that bag is Ambition's
/// starter set, so a Sanic session began with 10 Ambition items and its
/// mirror wrote them into Sanic's save.
///
/// The fixture: a fresh host and a walk of experiences, each one replaced by
/// the next. The reading is of the last session of the walk: the items in
/// its bag on the frame of its activation and 30 frames later, and the items
/// that its save lists then.
///
/// - Ambition, alone and after Sanic: the starter set, [`STARTER`] items.
/// - Sanic, alone and after Ambition: no item. Sanic declares no bag.
#[test]
fn each_experience_begins_with_its_own_bag() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    type OwnedItems = ambition_platformer2d::item::OwnedItems;

    /// The items of Ambition's starter set: every real unlock (Jon,
    /// 2026-10-30), as `OwnedItems::starter` reads them from the catalog
    /// (cells, bombs, each ability at its top level and the held items; no
    /// key item, which quests give). Counted from the catalog: a count
    /// written here went stale with every item the game gained.
    fn starter(app: &App) -> u32 {
        let catalog = app.world().resource::<ambition_platformer2d::items::ItemCatalog>();
        let owned = OwnedItems::starter(catalog);
        owned.held().map(|(_, count)| count).sum()
    }

    fn items_in_the_bag(app: &App) -> u32 {
        let owned = app.world().resource::<OwnedItems>();
        owned.held().map(|(_, count)| count).sum()
    }
    fn items_in_the_save(app: &App) -> u32 {
        app.world()
            .resource::<AmbitionGameSave>()
            .0
            .items()
            .iter()
            .map(|item| item.count)
            .sum()
    }
    fn route_labeled(app: &App, label: &str) -> ambition_platformer2d::game_shell::ShellRouteId {
        app.world()
            .resource::<ambition_platformer2d::game_shell::ShellExperienceRegistry>()
            .launch_entries()
            .iter()
            .find(|entry| entry.label == label)
            .unwrap_or_else(|| panic!("the launcher offers no `{label}` row"))
            .route_id
            .clone()
    }

    let mut wrong: Vec<String> = Vec::new();
    for walk in [
        &["Ambition"][..],
        &["Sanic"][..],
        &["Ambition", "Sanic"][..],
        &["Sanic", "Ambition"][..],
    ] {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        settle(&mut app);
        let mut scope = None;
        for (step, label) in walk.iter().enumerate() {
            let route = route_labeled(&app, label);
            app.world_mut().write_message(if step == 0 {
                ShellCommand::GoTo(route)
            } else {
                ShellCommand::ReplaceWith { route, request: None }
            });
            scope = Some(enter_the_next_session(&mut app, scope));
            if step + 1 < walk.len() {
                for _ in 0..30 {
                    app.update();
                }
            }
        }
        let at_the_activation = items_in_the_bag(&app);
        for _ in 0..30 {
            app.update();
        }
        let reading = (at_the_activation, items_in_the_bag(&app), items_in_the_save(&app));
        let last = *walk.last().expect("a walk has a session");
        let bag = if last == "Ambition" { starter(&app) } else { 0 };
        eprintln!("[own-bag] {walk:?}: {reading:?} (bag at the activation, bag later, save later)");
        if reading != (bag, bag, bag) {
            wrong.push(format!(
                "{walk:?}: the {last} session has (bag at its activation, bag 30 frames \
                 later, items in its save) = {reading:?}; its experience begins with {bag}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

mod candidate_save {
    use super::*;
    pub(super) use ambition_platformer2d::persistence::save::{AmbitionGameSave, SaveOwner};
    pub(super) use ambition_platformer2d::persistence::save_data::{
        AmbitionGameSaveData, PersistedOccurrence, PersistedWhereabouts,
    };
    use ambition_platformer2d::combat::components::{
        ActorAggression, ActorIdentity, ActorInteraction, AggressionMode,
    };
    pub(super) use ambition_platformer2d::platformer::sim_id::SimId;
    type Custody = ambition_platformer2d::held_items::ItemCustody;

    /// The room that authors the two items.
    pub(super) const HUB: &str = "central_hub_complex";
    pub(super) const TAKEN: &str = "ground_gun_sword";
    pub(super) const UNTOUCHED: &str = "ground_grapple";
    /// The frames read after the frame of the activation.
    pub(super) const FRAMES: usize = 30;

    /// `(gun swords in the world, grapples in the world, the save says the
    /// gun sword is gone, the provoked person is hostile)`. The last one is
    /// `None` when that person is not in the world.
    pub(super) type Reading = (usize, usize, bool, Option<bool>);

    pub(super) fn host(save: &AmbitionGameSaveData) -> App {
        let mut app = shell_host_app_started_in(
            ambition_platformer2d::runtime::SimulationHost::Rollback,
            Some(HUB),
        );
        // The startup load runs first, so it does not replace the fixture save.
        settle(&mut app);
        app.world_mut().resource_mut::<AmbitionGameSave>().0 = save.clone();
        app
    }

    pub(super) fn lying(app: &mut App, name: &str) -> usize {
        let id = SimId::placement(name);
        let world = app.world_mut();
        world
            .query::<(&SimId, &Custody)>()
            .iter(world)
            .filter(|(sim_id, custody)| **sim_id == id && custody.in_world())
            .count()
    }

    pub(super) fn says_gone(save: &AmbitionGameSaveData) -> bool {
        let id = SimId::placement(TAKEN);
        save.occurrences().iter().any(|row| {
            row.id == id.as_str() && row.whereabouts == PersistedWhereabouts::Consumed
        })
    }

    /// The talkable people of the live room, each with whether it is hostile.
    pub(super) fn people(app: &mut App) -> std::collections::BTreeMap<String, bool> {
        let world = app.world_mut();
        world
            .query_filtered::<(&ActorIdentity, &ActorAggression), With<ActorInteraction>>()
            .iter(world)
            .map(|(identity, aggression)| {
                (identity.id.clone(), aggression.mode == AggressionMode::Hostile)
            })
            .collect()
    }

    pub(super) fn owner(app: &App) -> String {
        app.world().resource::<SaveOwner>().current().to_owned()
    }

    /// A reading on the frame of the activation and on each of `FRAMES` after.
    pub(super) fn readings(app: &mut App, provoked: &str) -> Vec<Reading> {
        assert_eq!(active_room(app).as_deref(), Some(HUB), "the session is in the hub");
        let mut out = Vec::new();
        for frame in 0..=FRAMES {
            if frame > 0 {
                app.update();
            }
            let gone = says_gone(&app.world().resource::<AmbitionGameSave>().0);
            let hostile = people(app).get(provoked).copied();
            out.push((lying(app, TAKEN), lying(app, UNTOUCHED), gone, hostile));
        }
        out
    }

    pub(super) fn launch_ambition_first(save: &AmbitionGameSaveData) -> App {
        let mut app = host(save);
        let route = ambition_route(&app);
        app.world_mut().write_message(ShellCommand::GoTo(route));
        enter_the_next_session(&mut app, None);
        app
    }

    /// The save that says the hub's gun sword is gone for good and that
    /// `provoked` was provoked.
    pub(super) fn the_save_that_takes_and_provokes(provoked: &str) -> AmbitionGameSaveData {
        let mut taken = AmbitionGameSaveData::new();
        taken.set_durable_horizon(
            vec![PersistedOccurrence::new(
                SimId::placement(TAKEN).as_str(),
                PersistedWhereabouts::Consumed,
            )],
            Vec::new(),
            Vec::new(),
        );
        taken.set_flag(
            ambition_platformer2d::persistence::save_data::npc_hostile_flag(provoked),
            true,
        );
        taken
    }

    /// A talkable person of the hub that a new save builds peaceful.
    pub(super) fn a_peaceful_person(app: &mut App) -> String {
        people(app)
            .into_iter()
            .find_map(|(id, hostile)| (!hostile).then_some(id))
            .expect("the hub authors a talkable person that is not hostile")
    }
}

/// ⭐ A SESSION IS BUILT FROM THE SAVE OF ITS OWN EXPERIENCE, ALSO WHEN IT IS
/// PREPARED WHILE ANOTHER EXPERIENCE PLAYS.
///
/// A candidate session is built hidden, before its route is activated. The
/// activation is what gives the live save to the experience of the session
/// (`SaveOwner`). So while the candidate is built, the live save still belongs
/// to the session that plays.
///
/// The fixture: the save of Ambition says that the hub's gun sword is gone for
/// good (`Consumed`). The veteran plays Sanic, which has its own save, and then
/// replaces that session with Ambition. The fresh host has the same save and
/// launches Ambition first. Both must have no gun sword, and the save of both
/// must still say `Consumed`.
///
/// ⛔ TWO READERS, TWO READINGS. The durable horizon (which items are gone) and
/// the commit facts of the first room (which bodies are dead or provoked) are
/// read by different code, so the save also says that one person of the hub
/// was provoked, and each frame reads whether that person is hostile.
///
/// ⛔ A REFUSED CANDIDATE CHANGES NO OWNERSHIP. The last arm puts two holders
/// of one identity in front of the candidate, so its first room is refused.
/// Sanic stays live with its own save, and a later replacement that is
/// admitted still has Ambition's save.
#[test]
fn a_session_prepared_while_another_experience_plays_is_built_from_its_own_save() {
    use candidate_save::*;

    /// A host with `save` as Ambition's save, in a live Sanic session.
    fn in_sanic(save: &AmbitionGameSaveData) -> (App, SessionScopeId, String) {
        let mut app = host(save);
        let ambition = owner(&app);
        launch_sanic_default(&mut app);
        let sanic = live_scope(&app).expect("Sanic is live");
        assert_ne!(owner(&app), ambition, "the premise: Sanic has the live save");
        assert!(
            !says_gone(&app.world().resource::<AmbitionGameSave>().0),
            "the premise: the save of Sanic has no row for the gun sword"
        );
        (app, sanic, ambition)
    }

    // ── The premises: the room authors both items and a peaceful person. ──
    let mut authored = launch_ambition_first(&AmbitionGameSaveData::new());
    let provoked = a_peaceful_person(&mut authored);
    assert_eq!(
        readings(&mut authored, &provoked),
        vec![(1, 1, false, Some(false)); FRAMES + 1],
        "with a new save the hub has one gun sword, one grapple, and `{provoked}` \
         is peaceful"
    );

    let taken = the_save_that_takes_and_provokes(&provoked);

    // ── The premise: the save removes the one and provokes the other. ──
    let fresh = readings(&mut launch_ambition_first(&taken), &provoked);
    assert_eq!(
        fresh,
        vec![(0, 1, true, Some(true)); FRAMES + 1],
        "a host that launches Ambition first has no gun sword, keeps the row, \
         and builds `{provoked}` hostile"
    );

    // ── Adoption: the candidate is prepared while Sanic is live. ──
    let (mut veteran, sanic, ambition) = in_sanic(&taken);
    let route = ambition_route(&veteran);
    SessionSuccession::ReplacedInPlace.follow(&mut veteran, &route, sanic);
    assert_eq!(owner(&veteran), ambition, "the activation gave the save to Ambition");
    let followed = readings(&mut veteran, &provoked);
    eprintln!(
        "[candidate-save] adoption: first {:?} last {:?} (fresh {:?})",
        followed.first(),
        followed.last(),
        fresh.first()
    );
    assert_eq!(
        followed, fresh,
        "a session that was prepared while Sanic had the live save is not the \
         session a fresh host builds from the same save: (gun swords, grapples, \
         the save says the gun sword is gone, `{provoked}` is hostile) on each \
         frame from the activation"
    );

    // ── Refusal: the candidate's first room cannot be verified. ──
    // The control: Sanic plays the same frames with no candidate. A playing
    // session writes its own save (the room it visits, the day's clock), so
    // the refused candidate is measured against this, not against the save
    // before the frames.
    let played_alone = {
        let (mut control, _, _) = in_sanic(&taken);
        for _ in 0..240 {
            control.update();
        }
        control.world().resource::<AmbitionGameSave>().0.clone()
    };
    let (mut veteran, sanic, ambition) = in_sanic(&taken);
    let route = ambition_route(&veteran);
    let sanic_owner = owner(&veteran);
    // Two process-resident holders of one identity are in each session's
    // world. See `a_candidate_session_the_transaction_refuses_leaves_the_live_session_playable`.
    let twins: Vec<Entity> = (0..2)
        .map(|_| veteran.world_mut().spawn(SimId::placement("corrupt_twin")).id())
        .collect();
    veteran.world_mut().write_message(ShellCommand::ReplaceWith {
        route: route.clone(),
        request: None,
    });
    for _ in 0..240 {
        veteran.update();
    }
    let verdict = veteran
        .world()
        .resource::<ambition_platformer2d::publication::LastConstructionVerification>()
        .clone();
    assert!(
        !verdict.published,
        "the premise: no room transaction was refused, so this arm is about \
         nothing: {verdict:?}"
    );
    assert_eq!(live_scope(&veteran), Some(sanic), "Sanic is still the live session");
    assert_eq!(
        owner(&veteran),
        sanic_owner,
        "a refused candidate took the live save from the session that plays"
    );
    assert_eq!(
        veteran.world().resource::<AmbitionGameSave>().0,
        played_alone,
        "a refused candidate changed the save of the session that plays (against \
         the same session playing the same frames alone)"
    );
    for twin in twins {
        veteran.world_mut().despawn(twin);
    }
    SessionSuccession::ReplacedInPlace.follow(&mut veteran, &route, sanic);
    assert_eq!(owner(&veteran), ambition);
    let after_refusal = readings(&mut veteran, &provoked);
    eprintln!(
        "[candidate-save] after a refusal: first {:?} last {:?}",
        after_refusal.first(),
        after_refusal.last()
    );
    assert_eq!(
        after_refusal, fresh,
        "the session admitted after a refusal is not built from Ambition's save"
    );
}

/// ⭐ A SESSION THAT REPLACES ITS OWN EXPERIENCE IS BUILT FROM THE SAVE AT ITS
/// ADOPTION.
///
/// A candidate session is built hidden, some frames before its route is
/// activated. When its experience is the one that plays (a restart), the save
/// it is built from is the live save, and the session that plays can change
/// that save before the candidate is adopted. The adoption does not give the
/// save to anybody, because the experience has it. So the world would be built
/// from the save as it was, beside the save as it is.
///
/// The fixture: Ambition plays from a new save and is replaced by its own
/// route. A hold with no gate keeps the route pending, as the loading screen
/// does. After the candidate is prepared and its gate has said `Admit`, the
/// live save gets the flag that says one person was provoked. The session
/// that is then adopted must be the session a fresh host builds from that
/// later save: equal to it on each frame, not only different from the first.
///
/// The candidate that was built from the earlier save is stale. It is
/// discarded and counted, and a new one is prepared: the adopted session has
/// the scope after the scope of the discarded candidate.
///
/// The control: no change of the save. The first candidate is adopted.
///
/// ⛔ THE FIXTURE CHANGES A FLAG AND NOT AN OCCURRENCE ROW. The session that
/// plays writes the occurrence rows of the save from its own ledger. Measured
/// 2026-10-05: a `Consumed` row for the gun sword, written into the live save
/// while the first session played, was gone one frame later. The adopted
/// session was then correct for the save at its adoption, and not equal to a
/// host of the save this fixture wrote. A flag stays where it is written.
#[test]
fn a_session_that_replaces_its_own_experience_is_built_from_the_save_at_its_adoption() {
    use candidate_save::*;

    // ── The two reference worlds, each from a fresh host. ──
    let mut authored = launch_ambition_first(&AmbitionGameSaveData::new());
    let provoked = a_peaceful_person(&mut authored);
    let from_the_new_save = readings(&mut authored, &provoked);
    let mut later = AmbitionGameSaveData::new();
    later.set_flag(ambition_platformer2d::persistence::save_data::npc_hostile_flag(&provoked), true);
    let from_the_later_save = readings(&mut launch_ambition_first(&later), &provoked);
    // ⛔ THE PREMISE: the two saves build worlds that the reading tells apart.
    assert_eq!(
        (from_the_new_save.first(), from_the_later_save.first()),
        (Some(&(1, 1, false, Some(false))), Some(&(1, 1, false, Some(true)))),
        "the two saves do not build the two worlds this arm compares"
    );

    let stale_discards = |app: &App| {
        app.world()
            .resource::<ambition_platformer2d::provider::lifecycle::CandidateSessionSlot>()
            .stale_discards()
    };
    let mut wrong: Vec<String> = Vec::new();
    // `None`: the control. `Some(frames)`: the save changes, and the screen
    // holds the route for that many more frames.
    for the_save_changes in [None, Some(0), Some(3)] {
        let arm = match the_save_changes {
            None => "control, the save does not change",
            Some(0) => "the save changes on the frame that releases the route",
            Some(_) => "the save changes while the route is still held",
        };
        let mut veteran = launch_ambition_first(&AmbitionGameSaveData::new());
        let first = live_scope(&veteran).expect("Ambition is live");
        let route = ambition_route(&veteran);
        // A hold with no gate, as the loading screen puts on a route while it
        // shows. With no such hold, this host prepares and adopts the
        // candidate in one frame, and no frame is between them (measured).
        let screen = ShellHoldId::new("test:loading-screen");
        veteran
            .world_mut()
            .resource_mut::<ShellRouteHolds>()
            .hold(route.clone(), screen.clone());
        veteran.world_mut().write_message(ShellCommand::ReplaceWith {
            route: route.clone(),
            request: None,
        });
        // ⛔ THE PREMISE: there is a frame with a hidden candidate while the
        // first session is still live. The save changes after that frame.
        let mut frames = 0;
        while ambition_platformer2d::platformer::construction::outstanding_candidates(
            veteran.world_mut(),
        ) == 0
        {
            assert!(frames < 600, "{arm}: no candidate session was prepared in 600 frames");
            veteran.update();
            frames += 1;
        }
        // The first room of the candidate gets its verdict in these frames,
        // and its gate says `Admit`.
        for _ in 0..3 {
            veteran.update();
        }
        if let Some(held_for) = the_save_changes {
            veteran.world_mut().resource_mut::<AmbitionGameSave>().0 = later.clone();
            for _ in 0..held_for {
                veteran.update();
            }
        }
        assert_eq!(
            live_scope(&veteran),
            Some(first),
            "{arm}: the route was activated while the screen held it"
        );
        veteran
            .world_mut()
            .resource_mut::<ShellRouteHolds>()
            .release(&route, &screen);
        let second = enter_the_next_session(&mut veteran, Some(first));
        let adopted = readings(&mut veteran, &provoked);
        // (the reference world, the stale candidates that were discarded)
        let (reference, stale) = match the_save_changes {
            None => (&from_the_new_save, 0),
            Some(_) => (&from_the_later_save, 1),
        };
        eprintln!(
            "[save-race] {arm}: scopes {} -> {}, stale discards {}; first {:?} last {:?} \
             (reference {:?})",
            first.0,
            second.0,
            stale_discards(&veteran),
            adopted.first(),
            adopted.last(),
            reference.first()
        );
        if &adopted != reference {
            wrong.push(format!(
                "{arm}: the adopted session is not the session a fresh host builds from the \
                 save at the adoption: first frame {:?}, last frame {:?}, a fresh host {:?} \
                 (gun swords, grapples, the save says the gun sword is gone, `{provoked}` is \
                 hostile)",
                adopted.first(),
                adopted.last(),
                reference.first()
            ));
        }
        // The discard is counted where it is done, and each candidate
        // reserves the next scope: the two numbers agree.
        let scope = first.0 + 1 + u64::from(stale);
        if (stale_discards(&veteran), second.0) != (stale, scope) {
            wrong.push(format!(
                "{arm}: {} stale candidate(s) were discarded and the adopted scope is {} \
                 (the first was {}); {stale} discard(s) and scope {scope} are correct",
                stale_discards(&veteran),
                second.0,
                first.0
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// ⭐⭐ **THE CHECKSUM GGRS ACTUALLY COMPUTES IS THE SAME ON TWO HOSTS WITH
/// DIFFERENT SHELL HISTORIES — AND IT WAS NOT UNTIL 2026-09-17.**
///
/// `ComponentChecksumPlugin` does not hash a component's value alone:
///
/// ```text
/// for (rollback_id, component) in carriers {
///     hasher = fresh;
///     rollback_ordered.order(rollback_id).hash(&mut hasher);
///     projection(component).hash(&mut hasher);
///     result ^= hasher.finish();
/// }
/// ```
///
/// `RollbackOrdered` assigns each `RollbackId` an insertion-order index the first
/// time `Rollback` is added and keeps every index ever handed out — despawned
/// entities included. Nothing rebased it: `install_rebased_sync_test_session`
/// reset `RollbackFrameCount`, `ConfirmedFrameCount`, the input authority and
/// `Time<GgrsTime>`, and deliberately retained the snapshot infrastructure. So
/// the peer-compared checksum carried this App's whole rollback lineage.
///
/// ⛔⛤ **MEASURED BEFORE THE REPAIR, and the numbers are why this arm exists.**
/// Two hosts reaching the shipped Ambition route by different shell histories
/// held the SAME 22 canonical identities at orders `0..21` against `74..95` — a
/// constant offset of 74, the rollback entities Sanic and Mary-O registered and
/// retired — and **59 of 146 real `ChecksumPart`s disagreed**, `BodyHealth`,
/// `ActorPose`, `Brain` and `CharacterForm` among them. After the rebase: **2**,
/// `SimTick` (`Q128`) and `AmbitionGameSave` (`Q129`). After `Q128` was decided
/// (2026-10-03, the tick is session-relative): **1**, the save. After the
/// save was given to its experience at activation (the same day): **0**.
///
/// ⚠ **A VALUE CENSUS CANNOT SEE ANY OF THIS, WHICH IS THE LESSON.**
/// `RollbackChecksumProbes` folds `count` and a wrapping sum of the per-value
/// projection and deliberately ignores which entity carried each value — so the
/// two-host value census agreed throughout. The probe measures GGRS's
/// PROJECTION; only this arm measures GGRS's CHECKSUM. Found by the GPT
/// architecture review of 2026-09-17, one day after the probe was corrected to
/// use the right projection.
///
/// ⇒ The repair is `rebase_rollback_carrier_order`, called where a session
/// declares frame zero. It keys on canonical `SimId` rather than `RollbackId`,
/// because `RollbackId` is the Bevy `Entity` that first received `Rollback` and
/// ordering by it would swap insertion history for allocation order — the same
/// defect one layer down.
///
/// ⚠ **AND THE INSTALLATION REFUSES WHILE A CANDIDATE WORLD IS IN FLIGHT** —
/// the INSTALLATION, not merely the rebase, and the distinction cost a review
/// round. The rebase's enumeration is an ordinary query and `InactiveCandidate`
/// is a disabling component, so a second review pass found the rebase blind to
/// candidates; the repair for THAT left
/// `install_rebased_sync_test_session` resetting the frame counters and
/// installing a session on the old order history anyway, which a third pass
/// named. The precondition is now the first thing the install road does and a
/// refusal mutates nothing. See `install_rebased_sync_test_session` and
/// `a_hidden_candidate_refuses_the_installation_and_mutates_nothing`; the
/// rebase's own doc carries why INCLUDING candidates would be worse than
/// refusing.
#[test]
fn two_local_histories_compute_the_same_ggrs_component_checksums() {
    use ambition_platformer2d::platformer::sim_id::SimId;
    use ambition_platformer2d::rollback::{ChecksumPart, RollbackId, RollbackOrdered};

    fn build(veteran: bool) -> App {
        let mut app =
            shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
        settle(&mut app);
        if veteran {
            for provider in ["Sanic", "Mary-O"] {
                launch_labeled(&mut app, provider);
                settle(&mut app);
                app.world_mut().write_message(ShellCommand::QuitToHome);
                settle(&mut app);
            }
        }
        launch_labeled(&mut app, "Ambition");
        settle(&mut app);
        // ⛔ THE SHELL FIXTURE COMPOSES FOR ROLLBACK AND DECLARES NO
        // PARTICIPANTS, so `rollback::start` refuses it with
        // `NotComposedForRollback` and NO CHECKSUM IS EVER COMPUTED — measured:
        // zero `ChecksumPart` entities exist until a session runs. A composition
        // built through `PlatformerApp::rollback(n)` inserts this; the shell host
        // is driven by the launcher instead, so the declaration is made here.
        app.insert_resource(ambition_platformer2d::rollback::DeclaredParticipants(1));
        let session = ambition_platformer2d::rollback::start(
            &mut app,
            ambition_platformer2d::rollback::RollbackPlan::new(),
        )
        .expect("the shipped Ambition route must reach a running rollback session");
        assert_eq!(session.participants(), 1);
        for _ in 0..8 {
            app.update();
        }
        app
    }

    /// `{canonical identity: carrier order}` for every live rollback entity the
    /// sim can name, plus how many orders this App has ever handed out.
    fn ordering(app: &mut App) -> (usize, std::collections::BTreeMap<String, u64>) {
        let world = app.world_mut();
        let pairs: Vec<(String, RollbackId)> = world
            .query::<(&SimId, &RollbackId)>()
            .iter(world)
            .map(|(id, rb)| (id.as_str().to_string(), *rb))
            .collect();
        let ordered = world.resource::<RollbackOrdered>().clone();
        let total = ordered.len();
        (
            total,
            pairs
                .into_iter()
                .map(|(sim, rb)| (sim, ordered.order(rb)))
                .collect(),
        )
    }

    /// `{checksummed type: its ChecksumPart}`, labelled by the `ChecksumFlag<T>`
    /// the part entity carries. ⛔ A bare list of 146 numbers cannot say WHICH
    /// type disagreed, and that is the half a repair needs.
    fn parts(app: &mut App) -> std::collections::BTreeMap<String, u128> {
        let world = app.world_mut();
        let raw: Vec<(bevy::prelude::Entity, u128)> = world
            .query::<(bevy::prelude::Entity, &ChecksumPart)>()
            .iter(world)
            .map(|(e, p)| (e, p.0))
            .collect();
        raw.into_iter()
            .map(|(entity, value)| {
                let flag = world
                    .inspect_entity(entity)
                    .expect("a part entity this query just yielded is live")
                    .map(|c| c.name().to_string())
                    .find(|name| name.contains("ChecksumFlag"))
                    .unwrap_or_else(|| format!("<unflagged {entity:?}>"));
                (flag, value)
            })
            .collect()
    }

    let mut fresh = build(false);
    let mut veteran = build(true);

    let (fresh_total, fresh_order) = ordering(&mut fresh);
    let (veteran_total, veteran_order) = ordering(&mut veteran);

    // ⛔ THE PREMISE, ASSERTED FIRST. Without differing histories the comparison
    // below is between two identical Apps and proves nothing.
    //
    // ⛔⛤ **AND THE PREMISE MUST NOT BE THE DEFECT.** It was
    // `fresh_total != veteran_total` — the two Apps having handed out different
    // numbers of rollback orders — which is exactly what a carrier-order rebase
    // makes false. The first run against the repair failed on the PREMISE, not
    // on the subject: an arm whose control dies when the bug is fixed cannot
    // witness the fix. The local lifecycle tokens are the same premise every
    // sibling arm here uses and they survive it.
    let fresh_tokens = local_lifecycle_tokens(&mut fresh);
    let veteran_tokens = local_lifecycle_tokens(&mut veteran);
    assert_ne!(
        fresh_tokens, veteran_tokens,
        "the two hosts reached Ambition with the same local lifecycle state, so \
         nothing below is about a host's history reaching its peer state"
    );
    // ⚠ Reported, not asserted: after a rebase both Apps hand out one order per
    // live carrier, so this pair is EQUAL on a repaired timeline and unequal on a
    // broken one. It is the diagnosis a failure wants, not the control.
    println!(
        "[carrier order] orders handed out: fresh {fresh_total}, veteran {veteran_total}"
    );
    // ⭐ AND THE CONTROL: the canonical layer AGREES. A checksum difference under
    // differing identities would be an ordinary desync, not this finding.
    assert_eq!(
        fresh_order.keys().collect::<Vec<_>>(),
        veteran_order.keys().collect::<Vec<_>>(),
        "the two hosts name different entities, so a checksum difference below \
         would not be about carrier ORDER"
    );

    let fresh_parts = parts(&mut fresh);
    let veteran_parts = parts(&mut veteran);
    /// Rows that differ for a reason an OPEN question owns. None now.
    /// `SimTick` was here until `Q128` was decided (2026-10-03): the session
    /// activation now starts it at `0`. `AmbitionGameSave` was here until the
    /// same day: the veteran's Sanic and Mary-O sessions had written their
    /// room visits into the one process-wide save, and the activation now
    /// gives the save to its experience (`SaveOwner`).
    /// ⛔ A row here is a reading, not a waiver: it is an open road with a
    /// ruling in front of it, and it is not about carrier order.
    const OWNED_ELSEWHERE: &[(&str, &str)] = &[];

    let owned = |name: &str| {
        OWNED_ELSEWHERE
            .iter()
            .any(|(ty, _)| name.contains(ty))
    };
    let differing: Vec<&String> = fresh_parts
        .iter()
        .filter(|(name, value)| veteran_parts.get(*name) != Some(*value))
        .map(|(name, _)| name)
        .filter(|name| !owned(name))
        .collect();
    // ⛔⛤ **A STALE WAIVER IS A HOLE WITH A COMMENT OVER IT.** Each row above is
    // excused because it differs for a reason somebody else owns; the day one of
    // them stops differing, the excuse must go rather than sit here covering
    // whatever moves in next.
    for (ty, why) in OWNED_ELSEWHERE {
        let still_differs = fresh_parts
            .iter()
            .any(|(name, value)| name.contains(ty) && veteran_parts.get(name) != Some(value));
        assert!(
            still_differs,
            "`{ty}` no longer differs between the two hosts, so the reading that \
             excuses it here is spent: {why}. Delete the row rather than leaving \
             it to cover the next type that lands on this surface"
        );
    }
    let agreeing_nonzero = fresh_parts
        .iter()
        .filter(|(name, value)| **value != 0 && veteran_parts.get(*name) == Some(*value))
        .count();
    // ⛔ THE PUREST ROW MUST BE IN THE POPULATION. `EntityChecksumPlugin` folds
    // `hash(active carrier count, RollbackOrdered.len())` — upstream's own words
    // for the second term are *"the quantity of total spawned rollback
    // entities"* — so it is this defect with nothing else mixed in. If it ever
    // leaves the part set, this arm keeps passing over a smaller surface and the
    // clearest evidence goes with it.
    assert!(
        fresh_parts
            .keys()
            .any(|name| name.ends_with("ChecksumFlag<bevy_ecs::entity::Entity>")),
        "no entity checksum part in {} part(s); the population no longer contains \
         the row that hashes `RollbackOrdered.len()` directly",
        fresh_parts.len()
    );
    // ⛔ THE ANTI-VACUITY FLOOR. Two Apps that computed no checksums at all agree
    // on nothing and on everything; a run that reaches here with no non-zero
    // agreeing part measured an empty session, not a clean one.
    assert!(
        agreeing_nonzero > 0,
        "no checksum part is both non-zero and equal, so no comparison happened"
    );
    assert!(
        differing.is_empty(),
        "{} of {} GGRS checksum parts differ between two hosts whose canonical \
         identities and values are identical. The usual cause is the CARRIER \
         ORDER: `ComponentChecksumPlugin` hashes `RollbackOrdered.order(..)` \
         beside each value, and that index is App-lifetime unless a session \
         rebases it — {fresh_total} orders handed out here against \
         {veteran_total} there, which are equal on a rebased timeline. \
         First few: {:?}",
        differing.len(),
        fresh_parts.len(),
        &differing[..differing.len().min(6)]
    );
}


/// A brick broken in one Mary-O session is whole in the next, and a monitor
/// spent in one Sanic session is whole in the next.
///
/// The state of an attempt is keyed by the live room (`PerLiveRoom`), and the
/// live-room counter is the session's, so the first room of each session is
/// `LiveRoomInstance::ACTIVATION` again. The re-arm keeps state whose key is
/// live, so before the activation reset the old session's first room gave its
/// state to the new session's first room.
///
/// It reads the collision overlay of the live room, which is what a body
/// collides with and what is drawn. The break is written into the ledger at a
/// real breakable block of the live room, because walking a body into a brick
/// is not what this asks.
#[test]
fn a_block_broken_in_one_session_is_whole_in_the_next() {
    use ambition_platformer2d::session::reset::AttemptScoped;
    use ambition_platformer2d::engine_core::RoomGeometry;
    use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    use ambition_platformer2d::session::sole_live_room_component;
    use ambition_platformer2d::world::FeatureEcsWorldOverlay;

    fn the_live_room(app: &mut App) -> LiveRoomInstance {
        let mut rooms = app
            .world_mut()
            .query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>();
        let rooms: Vec<_> = rooms.iter(app.world()).copied().collect();
        assert_eq!(rooms.len(), 1, "one live room: {rooms:?}");
        rooms[0]
    }

    fn removed(app: &App) -> Vec<String> {
        sole_live_room_component::<FeatureEcsWorldOverlay>(app.world())
            .expect("the live room has a collision overlay")
            .removed_block_names
            .clone()
    }

    fn one_block(app: &App, breaks: impl Fn(&str) -> bool) -> String {
        sole_live_room_component::<RoomGeometry>(app.world())
            .expect("the live room has geometry")
            .0
            .blocks
            .iter()
            .map(|block| block.name.clone())
            .find(|name| breaks(name))
            .expect("the live room authors a breakable block")
    }

    fn launch(app: &mut App, label: &str) {
        launch_labeled(app, label);
        for _ in 0..12 {
            app.update();
        }
    }

    fn quit(app: &mut App) {
        app.world_mut().write_message(ShellCommand::QuitToHome);
        settle(app);
        assert_home(app, "between the two sessions");
    }

    let mut app =
        shell_host_app_hosted_by(ambition_platformer2d::runtime::SimulationHost::Rollback);
    settle(&mut app);

    // ── Mary-O: a brick ──────────────────────────────────────────────────
    launch(&mut app, "Mary-O");
    let brick = one_block(&app, |name| {
        ambition_demo_mary_o::ldtk_vocabulary::block_of(name).is_some_and(|block| {
            block.look == ambition_demo_mary_o::ldtk_vocabulary::MaryOBlockLook::Brick
                && block.contents.breaks_when_empty()
        })
    });
    let room = the_live_room(&mut app);
    app.world_mut()
        .resource_mut::<ambition_demo_mary_o::bricks::BrokenBricks>()
        .attempts_mut()
        .in_room_mut(room)
        .insert(brick.clone());
    settle(&mut app);
    assert!(
        removed(&app).contains(&brick),
        "premise: the broken brick `{brick}` is out of the first session's world"
    );
    quit(&mut app);
    launch(&mut app, "Mary-O");
    assert_eq!(
        the_live_room(&mut app),
        room,
        "premise: the second session's first room has the first session's key"
    );
    assert!(
        !removed(&app).contains(&brick),
        "the brick `{brick}` that the first Mary-O session broke is broken in the \
         second: removed {:?}",
        removed(&app)
    );
    quit(&mut app);

    // ── Sanic: a monitor ─────────────────────────────────────────────────
    launch(&mut app, "Sanic");
    let monitor = one_block(&app, |name| {
        name.starts_with(ambition_demo_sanic::monitors::MONITOR_PREFIX)
    });
    let room = the_live_room(&mut app);
    app.world_mut()
        .resource_mut::<ambition_demo_sanic::monitors::SpentMonitors>()
        .spend(room, &monitor);
    settle(&mut app);
    assert!(
        removed(&app).contains(&monitor),
        "premise: the spent monitor `{monitor}` is out of the first session's world"
    );
    quit(&mut app);
    launch(&mut app, "Sanic");
    assert!(
        !removed(&app).contains(&monitor),
        "the monitor `{monitor}` that the first Sanic session spent is spent in the \
         second: removed {:?}",
        removed(&app)
    );
}

/// IN7: each game of the shipped launcher names the look of its own row, and
/// no two of them share one. The host resolves a look to a backdrop theme
/// (`ParallaxTheme::from_key`); the route name is not read. The game with no
/// look (Ambition) gets the hub.
#[test]
fn each_game_of_the_launcher_names_its_own_look() {
    use ambition_platformer2d::game_shell::ShellExperienceRegistry;
    use ambition_platformer2d::sprite_sheet::game_assets::ParallaxTheme;
    let app = shell_host_app();
    let rows: Vec<(String, ParallaxTheme)> = app
        .world()
        .resource::<ShellExperienceRegistry>()
        .launch_entries()
        .into_iter()
        .map(|entry| {
            let theme = entry.look.as_deref().and_then(ParallaxTheme::from_key).unwrap_or(ParallaxTheme::new("hub"));
            (entry.label, theme)
        })
        .collect();
    let theme = |label: &str| {
        rows.iter()
            .find(|(l, _)| l == label)
            .map(|(_, theme)| *theme)
            .unwrap_or_else(|| panic!("the launcher offers no `{label}` row: {rows:?}"))
    };
    assert_eq!(theme("Sanic"), ParallaxTheme::new("open_sky"), "{rows:?}");
    assert_eq!(theme("Mary-O"), ParallaxTheme::new("starlight"), "{rows:?}");
    assert_eq!(theme("Smash Siblings"), ParallaxTheme::new("eclipse"), "{rows:?}");
    let games = ["Ambition", "Sanic", "Mary-O", "Smash Siblings"].map(theme);
    for (i, a) in games.iter().enumerate() {
        for b in &games[i + 1..] {
            assert_ne!(a, b, "two games of the launcher show one look: {rows:?}");
        }
    }
}

/// The launcher's "Cards" row opens a choice of game. War and poker each open
/// their own table, a closed table goes back to the choice, and the way out
/// goes home.
#[cfg(feature = "render")]
#[test]
fn the_cards_row_offers_each_game_and_comes_back_to_the_choice() {
    use ambition_cards::choice::GameChoice;
    use ambition_cards::{CardGame, CardSession, TableCommand, TableGame};
    fn press(app: &mut App, key: bevy::input::keyboard::KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<bevy::input::keyboard::KeyCode>>().press(key);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<bevy::input::keyboard::KeyCode>>().release(key);
        for _ in 0..4 {
            app.update();
        }
    }
    use bevy::input::keyboard::KeyCode::{ArrowDown, ArrowRight, Enter};
    let mut app = shell_host_app();
    settle(&mut app);
    launch_labeled(&mut app, "Cards");
    settle(&mut app);
    assert_eq!(active_route(&app).as_deref(), Some(ambition_cards::CARDS_ROUTE));
    assert!(app.world().get_resource::<CardSession>().is_none(), "no game is open before the player takes one");
    for (place, game) in CardGame::ALL.into_iter().enumerate() {
        assert_eq!(app.world().resource::<GameChoice>().place, place, "{game:?} is marked");
        press(&mut app, Enter);
        settle(&mut app);
        assert!(app.world().get_resource::<GameChoice>().is_none(), "the table is in place of the choice");
        let session = app.world().resource::<CardSession>();
        assert_eq!(matches!(session.spec.game, TableGame::Piles { .. }), game == CardGame::War, "{game:?}");
        if game == CardGame::War {
            let seen = |app: &App| app.world().resource::<ambition_cards::house_war::HouseWar>().battles();
            assert_eq!(seen(&app), 0, "a battle waits for the player");
            app.world_mut().write_message(TableCommand::TurnUp { seat: 0 });
            for _ in 0..10 {
                app.update();
            }
            assert_eq!(seen(&app), 1);
        }
        app.world_mut().write_message(TableCommand::Close);
        settle(&mut app);
        assert!(app.world().get_resource::<CardSession>().is_none());
        assert_eq!(app.world().resource::<GameChoice>().place, place, "a closed table goes back to its tile");
        press(&mut app, ArrowRight);
    }
    press(&mut app, ArrowDown);
    press(&mut app, Enter);
    settle(&mut app);
    assert_home(&mut app, "the way out of the card games");
    assert!(app.world().get_resource::<GameChoice>().is_none());
}
