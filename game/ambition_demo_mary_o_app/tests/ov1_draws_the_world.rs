//! Oracle-violation OV1, closed and gate-enforced.
//!
//! > *"A demo cannot DRAW its own world."* — `docs/planning/tracks.md`, OV1
//!
//! Playbook exit 3 proved the demo shell ASSEMBLES from the engine's public
//! groups. It then drew nothing, because spawning a camera and the room's static
//! visuals was app-local code inside `ambition_app`. Drawing a room is not
//! content, so that was an engine gap, and `ambition_render`'s
//! `PlatformerPresentationPlugin` is now the engine's answer.
//!
//! This test observes the ENTITIES, not pixels, and it runs the FULL render graph
//! against no wgpu backend and no window (`RenderMode::Headless` — the standard
//! Bevy recipe). The camera exists, the blocks exist as `RoomVisual` entities, and
//! the sprite chain is scheduled. A real window changes one enum value.
//!
//! The presentation face needs a renderer foundation, which is why it is NOT
//! in `build_demo_app` (that one is `add_headless_foundation` + no rasterizer, for
//! the sim-only shell and `tests/exit_3.rs`). Discovering that was worth the split:
//! a demo that wants to draw says `--features visible`, and one that only wants to
//! step the sim pays for no renderer at all.

#![cfg(feature = "visible")]

use bevy::prelude::*;

use ambition_platformer2d::game_shell::{ShellCommand, ShellLauncherCommand, ShellRouter};
use ambition_platformer2d::session::{RoomVisual, SessionScopedEntity};

use ambition_demo_mary_o_app::{build_windowed_demo_app, RenderMode};

fn drawn_demo() -> App {
    build_windowed_demo_app(RenderMode::Headless)
}

fn settle(app: &mut App) {
    use ambition_platformer2d::presentation::gameplay_presentation::PresentationCover;
    use ambition_platformer2d::render::rendering::room_transition_cover::RoomTransitionCover;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    for frame in 0..1200 {
        app.update();
        let router = app.world().resource::<ShellRouter>();
        let active = router.active.is_some() && router.pending.is_none();
        let covered = app.world_mut().query_filtered::<Entity,
            Or<(With<PresentationCover>, With<RoomTransitionCover>)>>()
            .iter(app.world()).next().is_some();
        if frame >= 4 && active && !covered { return; }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let router = app.world().resource::<ShellRouter>();
    let barrier = router.pending.as_ref().and_then(|pending| {
        app.world().resource::<ambition_platformer2d::load::LoadCoordinator>()
            .snapshot(&pending.barrier.load_id, &pending.barrier.barrier_id)
    });
    panic!(
        "the visible route did not finish its loading work: active={:?}, pending={:?}, barrier={barrier:?}",
        router.active, router.pending,
    );
}

fn room_visual_count(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&RoomVisual>();
    query.iter(app.world()).count()
}

fn scoped_entity_count(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&SessionScopedEntity>();
    query.iter(app.world()).count()
}

fn unscoped_room_visual_count(app: &mut App) -> usize {
    let mut query = app
        .world_mut()
        .query::<(&RoomVisual, Option<&SessionScopedEntity>)>();
    query
        .iter(app.world())
        .filter(|(_, owner)| owner.is_none())
        .count()
}

fn ui_node_count(app: &mut App) -> usize {
    let mut query = app.world_mut().query::<&bevy::ui::Node>();
    query.iter(app.world()).count()
}

/// UI nodes the ENGINE'S presentation face brought in — every `bevy_ui` node
/// that is NOT part of a HUD this demo itself declared.
///
/// Now it can, by DECLARING one on its provider — so the guard has to name what it forbids
/// (engine-owned UI) instead of forbidding all UI and thereby forbidding the demo's own feature.
fn engine_owned_ui_node_count(app: &mut App) -> usize {
    // ⛔⛔ THE PREDICATE MOVED TO THE MARKER (2026-09-04). It used to live here,
    // and the sanic copy of this same test carried a second one that had already
    // begun to diverge — different signature, different parent accessor — in the
    // commit that was meant to make them agree. Ownership-is-the-subtree is a
    // fact about `DeclaredHudRoot`, so `declared_hud_owns` lives beside it and a
    // third demo gets it right by construction.
    //
    // What it fixed, kept because the number is the argument: this returned 40
    // against an expected 0 on 2026-09-03, and all forty were the demo's OWN
    // declared HUD — five readouts x (panel, portrait, stocks row, four pips,
    // count). The doctrine this guards explicitly ALLOWS that: "A demo that
    // wants a HUD declares one." The engine was innocent and the filter was
    // wrong.
    let mut nodes = app
        .world_mut()
        .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<bevy::ui::Node>>();
    let candidates: Vec<bevy::prelude::Entity> = nodes.iter(app.world()).collect();
    candidates
        .into_iter()
        .filter(|entity| {
            !ambition_platformer2d::presentation::declared_hud_owns(app.world(), *entity)
        })
        .count()
}

/// Nodes belonging to the HUD this demo declared.
/// How many READOUTS the demo draws.
///
/// Counts `DeclaredHudSlot`, not `DeclaredHudRoot`. Both markers ride the nodes
/// this pass owns, but they answer different questions: `DeclaredHudRoot` is the
/// LIFETIME marker (the retire sweep keys on it, and a gauge bar carries it so
/// it dies with its slot), while a slot is one declared readout. Counting roots
/// made a demo that declared five readouts and published one gauge look like six
/// — the gauge is presentation OF a readout, not another one.
fn declared_hud_node_count(app: &mut App) -> usize {
    let mut query = app
        .world_mut()
        .query_filtered::<&bevy::ui::Node, bevy::prelude::With<ambition_platformer2d::presentation::DeclaredHudSlot>>();
    query.iter(app.world()).count()
}

/// The slot ids of the active route's declared HUD: what the renderer is asked
/// to draw.
fn declared_hud_slots(app: &App) -> Vec<String> {
    app.world()
        .resource::<ambition_platformer2d::presentation::ActiveHudDeclaration>()
        .slots()
        .iter()
        .map(|slot| slot.id.as_str().to_owned())
        .collect()
}

fn active_route(app: &App) -> Option<&str> {
    app.world()
        .resource::<ShellRouter>()
        .active
        .as_ref()
        .map(|active| active.route_id.as_str())
}

/// Mary-O's 1-1 authors ground segments, two one-way platforms, a stair pyramid,
/// and a goal pole. They must all appear as room visuals.
#[test]
fn the_demo_spawns_the_rooms_static_visuals() {
    let mut app = drawn_demo();
    settle(&mut app);

    let room_visuals = {
        let mut q = app
            .world_mut()
            .query::<&ambition_platformer2d::session::RoomVisual>();
        q.iter(app.world()).count()
    };
    assert!(
        room_visuals > 0,
        "the engine's presentation plugin must spawn the active room's static \
         visuals — this is what OV1 was: the code existed in `ambition_render`, \
         but no plugin called it, so every demo would have copied `ambition_app`'s"
    );
}

/// The world-label placement pass is part of the GENERIC face, not of
/// Ambition's composition.
///
/// `spawn_room_visuals` — engine code, called by the plugin under test — spawns
/// `WorldLabel` components for authored signage and fixture plates. For one
/// batch the systems that give those components meaning (placement, the subject
/// fade, the typeface) were installed only by
/// `ActorNameplatePresentationPlugin`, which lives in `ambition_app`'s plugin
/// list and in no demo. So AC12/AC20's "one ranked placement pass over every
/// world-space text label" was a policy of the full Ambition app, and this demo,
/// Sanic and the external consumer all still drew labels at raw anchors in
/// Bevy's fallback font.
///
/// Asserted by the POLICY, not by the plugin list: two labels from two families
/// are spawned on top of each other, and the pass must separate them. A test
/// that looked for the plugin would go green on a plugin that had stopped
/// working — presence is not behaviour.
#[test]
fn the_generic_presentation_face_places_world_labels() {
    use ambition_platformer2d::view::{WorldLabel, WorldLabelFamily};

    let mut app = drawn_demo();
    settle(&mut app);

    // The placement pass skips labels far outside the current view.
    let frame = app.world_mut()
        .query::<&ambition_platformer2d::view::ResolvedCameraSnapshot>()
        .iter(app.world()).find_map(|view| view.frame()).expect("the camera has a frame");
    let (room, center) = (frame.room, frame.snapshot.center_world);
    let (_, geometry) = app.world_mut()
        .query::<(&ambition_platformer2d::session::LiveRoomInstance, &ambition_platformer2d::world::RoomGeometry)>()
        .iter(app.world()).find(|(id, _)| **id == room).expect("the view has a room");
    let anchor = ambition_platformer2d::view::world_to_bevy(&geometry.0, center, 40.0);
    let spawn_label = |app: &mut App, id: &str, family: WorldLabelFamily| {
        app.world_mut()
            .spawn((
                Text2d::new("PLACEMENT PROBE"),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_translation(anchor),
                WorldLabel::new(id, family, anchor),
            ))
            .id()
    };
    let sign = spawn_label(&mut app, "probe:sign", WorldLabelFamily::Signage);
    let plate = spawn_label(&mut app, "probe:plate", WorldLabelFamily::Actor);
    settle(&mut app);

    let at = |app: &App, entity: Entity| app.world().get::<Transform>(entity).unwrap().translation;
    assert_eq!(
        at(&app, sign),
        anchor,
        "authored signage is the family that never yields — if this moved, the \
         ranking is upside down rather than absent"
    );
    assert_ne!(
        at(&app, plate),
        anchor,
        "two world labels from two families were left drawn through each other: \
         the placement pass is not scheduled in this composition, which is the \
         whole of the AC12 defect and not a demo-only cosmetic"
    );
}

/// The camera the host's camera stage drives. Before OV1 the app spawned it;
/// a demo that added the host group got follow logic pointed at nothing.
#[test]
fn the_demo_spawns_a_main_camera_and_publishes_it() {
    let mut app = drawn_demo();
    settle(&mut app);

    let cameras = {
        let mut q = app
            .world_mut()
            .query_filtered::<Entity, With<ambition_platformer2d::view::MainCamera>>();
        q.iter(app.world()).count()
    };
    assert_eq!(cameras, 1, "exactly one main camera");

    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::view::MainCameraEntity>()
            .is_some(),
        "`MainCameraEntity` must be published — the host's camera-follow and the \
         portal viewer both resolve the camera through it"
    );
}

/// The presentation plugin is generic: it draws a platformer, not Ambition. If a
/// future change drags the game's HUD or menus into it, a demo's dependency wall
/// grows silently. This is the guard.
///
/// A demo carrying it is correct. A demo carrying Ambition's HUD is not, and a UI node is what
/// a HUD is made of.
#[test]
fn the_presentation_plugin_adds_no_hud_and_no_menu() {
    let mut app = drawn_demo();
    settle(&mut app);

    assert_eq!(
        engine_owned_ui_node_count(&mut app),
        0,
        "the engine's presentation face draws the WORLD. Ambition's HUD, its \
         pause menu, and its dev overlays are the game's, assembled app-side. A \
         demo that wants a HUD declares one — that is what `owns` means in the \
         demos doctrine."
    );

    // The other direction, and it is not optional: filtering the count above by
    // a demo-owned marker would let an engine node hide simply by acquiring
    // that marker. Pinning the demo's own HUD to EXACTLY what it declared means
    // neither side can drift without a failure — too few and the demo's feature
    // regressed, too many and something else is wearing its marker.
    assert_eq!(
        declared_hud_slots(&app),
        ["score", "coins", "time", "lives", "boss", "card"],
        "this demo declares its score, coins, time, lives, the transient card and the boss gauge"
    );
    assert_eq!(
        declared_hud_node_count(&mut app),
        declared_hud_slots(&app).len(),
        "the demo draws exactly the HUD readouts it declares"
    );

    // ...and the engine's own visual-quality budget IS part of the face, because
    // `spawn_room_visuals` reads it to pick sprite variants.
    assert!(app
        .world()
        .get_resource::<ambition_platformer2d::render::quality::ResolvedVisualQuality>()
        .is_some(),);
}

#[test]
fn the_windowed_demo_selects_its_libraries_part_pages() {
    let app = drawn_demo();
    let libraries = app.world().resource::<ambition_platformer2d::asset_manager::content_library::ContentLibraries>();
    let page = libraries.resolve("content://ambition_shared/sprites/full/mary_o_v2_parts.png").expect("the demo selected its library");
    assert!(page.native_path().unwrap().is_file(), "generate the demo's selected part pages");
}

/// See `docs/systems/rigged-sprites.md`: Mary-O is
/// realized from her part pages alone. No page of her baked sheets is even
/// requested, so none is decoded or resident; her part pages are requested
/// instead.
///
/// ⚠ THE REQUEST, NOT THE LOAD. This composition runs the render graph with no
/// wgpu backend, and no image finishes loading in it (measured 2026-10-02: her
/// part page stayed `Loading` for 900 frames and 10 s). So this asks the asset
/// server which paths have a live handle. That her body then draws its impostor
/// cell is witnessed where images do load: `rendering::actors::rigged::tests`
/// and `scripts/measure/measure_rigged_parity.py`.
#[test]
fn mary_o_is_realized_from_her_parts_with_no_baked_page_requested() {
    use ambition_platformer2d::character::CharacterForm;
    use ambition_platformer2d::actor::PrimaryPlayer;
    use ambition_platformer2d::view::GameAssets;

    let mut app = drawn_demo();
    let mut worn = None;
    for _ in 0..300 {
        app.update();
        let world = app.world_mut();
        let mut players = world.query_filtered::<&CharacterForm, With<PrimaryPlayer>>();
        let id = players.iter(world).next().map(|worn| worn.id().to_string());
        if id.as_ref().is_some_and(|id| world.resource::<GameAssets>().characters.sheet(id).is_some()) {
            worn = id;
            break;
        }
    }
    let worn = worn.expect("Mary-O's sheet was never realized");
    let world = app.world();
    let assets = world.resource::<GameAssets>();
    let sheet = assets.characters.sheet(&worn).expect("her sheet");
    assert!(sheet.parts_only(), "`{worn}` was realized with its baked pages");
    let server = world.resource::<AssetServer>();
    let parts: Vec<String> = sheet
        .presentation_images()
        .into_iter()
        .filter_map(|page| server.get_path(page.id()).map(|path| path.to_string()))
        .collect();
    assert!(!parts.is_empty() && parts.iter().all(|path| path.contains("_parts")), "{parts:?}");
    let requested = |path: &str| server.get_handle::<Image>(path.to_owned()).is_some();
    // ⛔ A CONTROL FIRST: the lookup finds a page that IS requested, or a miss
    // below means nothing. The control is her own part pages. It was a baked
    // page of another character in the room, and 1-1 has none now: `ai_slop`
    // and `solid_snake` are drawn from parts also (measured 2026-10-08).
    for page in &parts {
        assert!(requested(page), "the path lookup cannot see the requested page {page}");
    }
    let mut baked = Vec::new();
    for directory in ["sprites", "sprites/half", "sprites/quarter", "sprites/potato"] {
        for form in ["mary_o_v2", "mary_o_v2_tall", "mary_o_v2_fire"] {
            let path = format!("{directory}/{form}_spritesheet.png");
            if requested(&path) {
                baked.push(path);
            }
        }
    }
    assert!(baked.is_empty(), "baked Mary-O pages were requested: {baked:?}");
}

#[test]
fn visible_mary_o_presentation_retires_and_relaunches_with_the_session() {
    let mut app = drawn_demo();
    settle(&mut app);

    assert_eq!(active_route(&app), Some("mary_o_gameplay"));
    let first_visual_count = room_visual_count(&mut app);
    assert!(
        first_visual_count > 0,
        "gameplay must materialize room presentation"
    );
    assert!(
        scoped_entity_count(&mut app) >= first_visual_count,
        "the active session must own at least the complete room presentation"
    );
    assert_eq!(
        unscoped_room_visual_count(&mut app),
        0,
        "every room visual must carry the exact session owner"
    );

    app.world_mut().write_message(ShellCommand::QuitToHome);
    settle(&mut app);
    assert_eq!(active_route(&app), Some("mary_o_launcher"));
    assert_eq!(
        room_visual_count(&mut app),
        0,
        "room presentation retires at home"
    );
    assert_eq!(
        scoped_entity_count(&mut app),
        0,
        "the visible host leaves no activation-owned entity at home"
    );
    assert!(
        ui_node_count(&mut app) > 0,
        "the minimal host launcher must become the visible frontend at home"
    );

    app.world_mut()
        .write_message(ShellLauncherCommand::LaunchSelected);
    settle(&mut app);
    assert_eq!(active_route(&app), Some("mary_o_gameplay"));
    assert!(
        room_visual_count(&mut app) > 0,
        "relaunch rebuilds presentation"
    );
    assert_eq!(
        unscoped_room_visual_count(&mut app),
        0,
        "relaunched room visuals remain activation-owned"
    );
    assert_eq!(
        engine_owned_ui_node_count(&mut app),
        0,
        "the launcher presentation retires when gameplay resumes"
    );
    // ...and the demo's own HUD comes back WITH the session. It is
    // session-scoped, so a relaunch that rebuilt the world but not the readouts
    // would leave a game running with no HUD — silently, since nothing else
    // counts these nodes.
    assert_eq!(
        declared_hud_node_count(&mut app),
        declared_hud_slots(&app).len(),
        "the declared HUD is session-scoped and must rebuild on relaunch"
    );
    assert!(!declared_hud_slots(&app).is_empty(), "the relaunched route declares its HUD");
}

/// A `VfxMessage` this demo writes must be DRAWN by this demo.
///
/// This demo composes `PlatformerEnginePlugins` + `PlatformerHostPlugins` and no `ambition_app`, so
/// the message went into a queue with no reader.
///
/// Exactly the OV1 shape the rest of this file guards, one message channel over:
/// the code existed in `ambition_render`, and no plugin a demo installs called
/// it. `ambition_platformer2d_host::HostVfxPresentationPlugin` is the answer.
///
/// asserted on the ENTITY, not on the plugin list. A test that looked for the
/// plugin would stay green on a plugin that had stopped working, and the same
/// assertion covers the brick-break `VfxMessage::Burst` and every impact spark,
/// which travel the same subscriber.
#[test]
fn a_vfx_message_this_demo_writes_is_drawn_by_this_demo() {
    const FRAME_SECONDS: f32 = 1.0 / 60.0;
    use ambition_platformer2d::render::fx::ParticleVisual;
    use ambition_platformer2d::effects::{VfxInRoom, VfxMessage};

    let mut app = drawn_demo();
    // One frame is one sixtieth of a second, whatever the machine is doing.
    // The windowed demo steps on the wall clock, and a coin lives for less than
    // a second: in the full suite, under load, five frames outlasted it, and
    // the comparison below read "0 -> 0" for a coin that was drawn and gone.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f32(FRAME_SECONDS),
    ));
    settle(&mut app);

    let particle_count = |app: &mut App| {
        let mut q = app.world_mut().query::<&ParticleVisual>();
        q.iter(app.world()).count()
    };
    // The session's own arrival makes about a hundred particles that fade
    // during its first second. A count taken while they fade goes DOWN across
    // the write (measured: 102 before, 54 six frames after, with the coin
    // drawn), and the comparison below then reports a drawn coin as "drew
    // nothing". So the baseline is taken after the count holds for longer than
    // the longest puff of smoke lives (0.68 s, 41 frames).
    const STILL_FRAMES: usize = 45;
    let mut before = particle_count(&mut app);
    let mut held = 0;
    for _ in 0..600 {
        app.update();
        let now = particle_count(&mut app);
        held = if now == before { held + 1 } else { 0 };
        before = now;
        if held >= STILL_FRAMES {
            break;
        }
    }
    assert!(
        held >= STILL_FRAMES,
        "the particle count never held for {STILL_FRAMES} frames (last count {before}), so \
         there is no baseline to compare the coin against"
    );

    app.world_mut().write_message(VfxInRoom { room: None, vfx: VfxMessage::CoinPop {
        pos: ambition_platformer2d::observation::Vec2::new(64.0, 64.0),
    } });
    settle(&mut app);

    // ⚠ THE DIAGNOSTIC IS PART OF THE ASSERTION, added 2026-09-04 after this
    // failed under the workspace feature union and passed at this crate's own
    // feature set — so "it drew nothing" had to say whether the SUBSCRIBER is
    // absent or present-and-silent. Those want opposite fixes.
    // `HostVfxPresentationPlugin` gates its whole chain on `session_world_exists`,
    // so the first thing to know is whether this composition HAS one.
    let session_roots = {
        let mut q = app
            .world_mut()
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<
                ambition_platformer2d::session::SessionRoot,
            >>();
        q.iter(app.world()).count()
    };
    let after = particle_count(&mut app);
    assert!(
        after > before,
        "this composition wrote a `VfxMessage::CoinPop` and drew nothing \
         (particles {before} -> {after}); \
         session roots present: {session_roots}. \
         `HostVfxPresentationPlugin` gates its whole chain on \
         `session_world_exists`, so ZERO roots means the subscriber is \
         installed and skipped rather than absent — a different defect from \
         the original coin-pop report."
    );
}


#[test]
fn the_standalone_session_waits_for_its_first_images_and_music() {
    use ambition_platformer2d::session::SessionRoot;
    use ambition_platformer2d::view::GameAssets;
    use ambition_platformer2d::audio::library::KiraAudioSource;
    let mut app = drawn_demo();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    let mut activated = false;
    for _ in 0..1200 {
        app.update();
        if app.world_mut().query_filtered::<Entity, With<SessionRoot>>().iter(app.world()).next().is_some() {
            activated = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(activated, "the standalone session must finish its asset work");
    let server = app.world().resource::<AssetServer>();
    let assets = app.world().resource::<GameAssets>();
    let sheet = assets.characters.sheet(ambition_demo_mary_o::MARY_O_CHARACTER_ID)
        .expect("the starting character is realized before activation");
    let images = sheet.presentation_images();
    assert!(!images.is_empty());
    for image in images {
        assert!(server.is_loaded_with_dependencies(image.id()), "the first room cannot activate before its images load");
    }
    let catalogs = app.world().resource::<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>();
    let music = catalogs.music_for(ambition_demo_mary_o::MARY_O_EXPERIENCE).unwrap();
    let track = music.track(&music.default_track).unwrap();
    let handle = server.get_handle::<KiraAudioSource>(track.resolved_asset_path())
        .expect("the entry music is demanded before activation");
    assert!(server.is_loaded_with_dependencies(handle.id()), "the entry music is loaded before activation");
}
