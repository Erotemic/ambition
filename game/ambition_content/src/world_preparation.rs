//! Ambition's world, prepared from the asset catalog the host built: its LDtk
//! project, validated against the pack, as the room set a session enters.
//!
//! The provider runs this before it installs anything, so a host that selects
//! Ambition names no part of Ambition's world. The host builds the asset
//! catalog before any plugin (every plugin resolves paths through it), and
//! that is all of the world it builds.

use bevy::prelude::*;
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};

use ambition_platformer2d::ldtk_map as ldtk_world;

/// Programmatic start-room override. Platformer2dSimHarness and other library
/// callers insert this resource before Ambition's provider builds; the
/// provider consumes it (taking precedence over the `--start-room` CLI flag)
/// so callers do not need to manipulate `std::env::args` to pin a starting
/// room.
#[derive(Resource, Clone, Debug)]
pub struct StartRoomOverride(pub String);

/// Treat an unresolvable [`StartRoomOverride`] as FATAL.
///
/// The ordinary behaviour is a warning and the authored start room, which is
/// right for the game: a stale `--start-room` in someone's shell history should
/// not stop them playing. It is wrong for a VERIFICATION TOOL, where quietly
/// photographing a different room is the worst thing the tool can do — Z1 said
/// so when `capture_scene` was first written (*"it should FAIL LOUDLY on an
/// unknown room or route rather than falling back — a capture that silently
/// photographs somewhere else is how a blind agent reports the wrong thing with
/// confidence"*) and then it shipped without this.
///
/// Opt-in, so nothing else changes behaviour.
#[derive(bevy::prelude::Resource, Debug, Clone, Copy, Default)]
pub struct StartRoomMustResolve;

/// Host composition input selecting the character for the next prepared world.
///
/// This resource is consumed during sandbox preparation and never becomes gameplay authority.
#[derive(Resource, Clone, Debug, Default)]
pub struct StartingCharacterOverride(pub ambition_platformer2d_session::initial_body::StartingCharacter);

/// Host composition input: this composition SEATS A MATCH into Ambition's
/// world, so it must not also lower a home avatar.
///
/// Same shape and same lifetime as [`StartingCharacterOverride`] — consumed
/// during preparation, never gameplay authority — and it answers the other half
/// of the same question: that one picks WHICH character the home body wears,
/// this one says whether there is a home body at all.
///
/// not a convenience. A match's local seat and an exploration home avatar
/// both claim the session's control channel, and preparation refuses that
/// combination by name rather than building two bodies that fight over it. A
/// composition that seats fighters into this world — a rollback match fixture,
/// a CPU-vs-CPU bout rig — has to be able to SAY so before the world is built,
/// because by the time the roster is published the avatar already exists.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SeatsAMatchInsteadOfAHomeBody;

/// The LDtk nouns Ambition's world is authored in: the engine's alone.
pub fn ldtk_vocabulary() -> ldtk_world::LdtkVocabulary {
    ldtk_world::LdtkVocabulary::engine()
}

/// Ambition's world, read from its LDtk project at `path` with its catalog,
/// manifest and vocabulary: what a developer world reload publishes.
fn read_ambition_world(
    world: &bevy::prelude::World,
    paths: &[std::path::PathBuf],
    active: &ambition_platformer2d::runtime::PreparedPlatformerSource,
) -> Result<ambition_platformer2d::runtime::PreparedPlatformerSource, Vec<String>> {
    // The primary world comes first; the others (secondary worlds, card
    // files) are read again with it.
    let Some(path) = paths.first() else {
        return Err(vec!["no world file is watched".to_string()]);
    };
    let catalog = world
        .get_resource::<ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog>()
        .ok_or_else(|| vec!["Ambition's asset catalog is not installed".to_string()])?;
    let manifest = world
        .get_resource::<ambition_platformer2d::world::world_manifest::WorldManifest>()
        .ok_or_else(|| vec!["Ambition's world manifest is not installed".to_string()])?;
    let project = ldtk_world::LdtkProject::load_from_disk_at(path, catalog, manifest)
        .map_err(|error| vec![error])?;
    let report = project.validate(&ldtk_vocabulary());
    report.print_to_stderr();
    if !report.is_ok() {
        return Err(report.errors);
    }
    let room_set = project.to_room_set_with_sources(manifest, &ldtk_vocabulary(), crate::hotel::room_sources())?;
    validate_breakable_placements(room_set.rooms().iter(), crate::pack::selected(world))?;
    let geometry = ambition_platformer2d::engine_core::RoomGeometry(room_set.activation_spec().world.clone());
    // `with_world` carries the old index forward, so a format that reloaded
    // its own index states the replacement.
    Ok(active
        .with_world(room_set, geometry)
        .with_installed_ldtk_index(ldtk_world::LdtkRuntimeIndex::from_project(&project)))
}

/// The world did not load or did not validate; the diagnostics are above.
fn preparation_failed() -> ! {
    panic!("Ambition's world failed preparation; see diagnostics above");
}

/// Does every breakable placement name a look and a fracture profile the
/// pack's materials have? Asked at launch, of a reloaded world, and of a
/// content candidate against the running world (the content graph).
pub(crate) fn validate_breakable_placements<'a>(
    rooms: impl IntoIterator<Item = &'a ambition_platformer2d::world::rooms::RoomSpec>,
    pack: Option<&ambition_content_pack::PreparedContentPack>,
) -> Result<(), Vec<String>> {
    use ambition_entity_catalog::placements::PlacementSchema;
    use ambition_vfx::fracture_material::{FractureMaterials, SCHEMA};
    let materials = pack.and_then(|pack| ambition_content_pack::lowered_rules::<FractureMaterials>(pack, SCHEMA));
    let items = pack.and_then(ambition_items::content_schema::lowered_item_catalog);
    let mut errors = Vec::new();
    for room in rooms {
        for placement in &room.placements {
            if let PlacementSchema::Breakable(spec) = &placement.schema {
                let result = ambition_platformer2d::breakables::construction::validate_presentation(spec, materials)
                    .and_then(|()| ambition_platformer2d::breakables::validate_reward(spec, items, false));
                if let Err(error) = result {
                    errors.push(format!("Room '{}' placement '{}'. {error}", room.id, placement.id.as_str()));
                }
            }
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Record what Ambition's world is built from, and declare its reload source:
/// the asset catalog the host built, the world manifest, and its own
/// start-room and seating requests ([`StartRoomOverride`],
/// [`StartingCharacterOverride`], [`SeatsAMatchInsteadOfAHomeBody`]), which are
/// consumed here. The world itself (LDtk load and conversion) is built by
/// [`ensure_ambition_world`] when a session first asks for it, so a title-only
/// or another experience's boot never converts it.
///
/// An App with no asset catalog (a provider declaration test) has no world to
/// load and gets none.
pub(crate) fn prepare_ambition_world(app: &mut App) {
    crate::pack::select(app.world_mut());
    app.init_resource::<ambition_platformer2d::sprite_sheet::SpriteContent>();
    let Some(catalog) = app
        .world()
        .get_resource::<ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog>()
        .cloned()
    else {
        return;
    };
    let world_manifest = crate::worlds::select(app.world_mut());
    #[cfg(feature = "audio")]
    if let Some(path) = catalog
        .path_for(&ambition_platformer2d::asset_manager::platformer_assets::ids::sfx_bank())
    {
        app.insert_resource(ambition_platformer2d::audio::SfxBankAssetPath::new(
            crate::AMBITION_CONTENT_PROVIDER,
            path,
        ));
    }

    // The host states a typed `--start-room` as these two resources, and a
    // programmatic override (Platformer2dSimHarness / library callers) takes
    // precedence over it. If the room does not resolve, the LDtk project's
    // authored start room stays active, unless the request must resolve.
    let strict_start_room = app
        .world_mut()
        .remove_resource::<StartRoomMustResolve>()
        .is_some();
    let resource_override = app
        .world_mut()
        .remove_resource::<StartRoomOverride>()
        .map(|r| r.0);
    // `StartingCharacterOverride` is composition input, not live gameplay
    // authority. Consume it before publishing the session-root
    // `StartingCharacter` component so the title route cannot observe a
    // process-resident character selection.
    let starting_character = app
        .world_mut()
        .remove_resource::<StartingCharacterOverride>()
        .map(|selection| selection.0)
        .unwrap_or_default();
    // Consumed the same way and for the same reason: a composition decision,
    // made before the world exists, that must not survive as process state.
    let builds_a_home_body = app
        .world_mut()
        .remove_resource::<SeatsAMatchInsteadOfAHomeBody>()
        .is_none();
    app.insert_resource(AmbitionWorldRequest {
        catalog: catalog.clone(),
        world_manifest: world_manifest.clone(),
        explicit_room: resource_override.is_some(),
        start_room: resource_override.or_else(|| {
            app.world().get_resource::<crate::start_profile::AppliedStartProfile>()
                .and_then(|applied| applied.profile.entry_room.clone())
        }),
        strict_start_room,
        starting_character,
        builds_a_home_body,
    });

    // The watcher does not resolve its own path: the catalog and the manifest
    // are here. The feature is the app's `dev_hot_reload`, which it forwards to
    // this crate's.
    let hot_reload = match catalog.hot_reload_local_path(&world_manifest.primary().id) {
        Some(path) => {
            let mut state = ambition_platformer2d::dev_tools::WorldSourceHotReload::watching(path);
            if state.last_modified.is_some() {
                state.last_status = if cfg!(feature = "dev_hot_reload") {
                    "LDtk hot reload watching; use Apply Reload or toggle Auto-Apply from the developer controls"
                        .to_string()
                } else {
                    "LDtk hot reload polling; run with --features dev_hot_reload for Bevy file watching too"
                        .to_string()
                };
            }
            state
        }
        None => ambition_platformer2d::dev_tools::WorldSourceHotReload::unavailable(format!(
            "LDtk hot reload inactive: profile {} does not support filesystem watching",
            catalog.profile().label(),
        )),
    };

    let mut hot_reload = hot_reload;
    hot_reload.world_provider = Some(crate::provider::AMBITION_EXPERIENCE.to_string());
    // An agent or a script starts the game taking every saved edit live.
    if std::env::var_os("AMBITION_WORLD_AUTO_APPLY").is_some_and(|value| value == "1") {
        hot_reload.auto_apply = true;
    }
    // Every world file of the manifest and each one's card file are part of
    // the world: a reload reads them all (`load_from_disk_at` merges the
    // secondaries from disk), so an edit to any of them is a change.
    if hot_reload.watch_path.is_some() {
        let secondaries = world_manifest.secondaries().filter_map(|source| catalog.hot_reload_local_path(&source.id));
        let worlds: Vec<std::path::PathBuf> = hot_reload.watch_path.iter().cloned().chain(secondaries).collect();
        hot_reload.also_watched = worlds
            .iter()
            .skip(1)
            .cloned()
            .chain(worlds.iter().filter_map(|world| ambition_platformer2d::ldtk_map::scenery_file::scenery_path(world)))
            .collect();
    }
    // The baseline is the newest watched file, or a card file newer than its
    // world would read as a change at the first poll.
    if hot_reload.last_modified.is_some() {
        hot_reload.last_modified = hot_reload
            .watched()
            .iter()
            .filter_map(|path| std::fs::metadata(path).and_then(|meta| meta.modified()).ok())
            .max();
    }
    ambition_platformer2d::provider::declare_world_reload_source(
        app,
        crate::provider::AMBITION_EXPERIENCE,
        ambition_platformer2d::provider::WorldReloadSource {
            files: hot_reload.watched(),
            read: read_ambition_world,
        },
    );
    // Over the default `DevToolsSimPlugin` initialized.
    app.insert_resource(hot_reload);
}

/// What [`prepare_ambition_world`] recorded for [`ensure_ambition_world`].
#[derive(Resource)]
pub(crate) struct AmbitionWorldRequest {
    catalog: ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog,
    world_manifest: ambition_platformer2d::world::world_manifest::WorldManifest,
    start_room: Option<String>,
    explicit_room: bool,
    strict_start_room: bool,
    starting_character: ambition_platformer2d_session::initial_body::StartingCharacter,
    builds_a_home_body: bool,
}

/// Ambition's world while a background task builds it.
#[derive(Resource)]
pub(crate) struct AmbitionWorldBuild(Task<BuiltAmbitionWorld>);

/// Ambition's world, built and not yet installed.
struct BuiltAmbitionWorld {
    prepared: crate::provider::AmbitionPreparedWorld,
    ldtk_project: ldtk_world::LdtkProject,
}

/// Build Ambition's world once, from what [`prepare_ambition_world`] recorded.
///
/// The build reads every world file, which takes many frames. A host with a
/// window draws its load screen during it, so there the build is a background
/// task and [`finish_ambition_world`] installs it. A host with no window has no
/// frame to keep: it builds in this update, and its updates stay countable.
pub(crate) fn ensure_ambition_world(world: &mut World) {
    let Some(request) = world.remove_resource::<AmbitionWorldRequest>() else {
        return;
    };
    let pack = crate::pack::select(world);
    let draws = world.query_filtered::<(), With<bevy::window::PrimaryWindow>>().iter(world).next().is_some();
    match AsyncComputeTaskPool::try_get().filter(|_| draws) {
        Some(pool) => {
            let task = pool.spawn(async move { build_ambition_world(request, &pack) });
            world.insert_resource(AmbitionWorldBuild(task));
        }
        None => install_ambition_world(world, build_ambition_world(request, &pack)),
    }
}

/// Install the world that the background task built.
pub(crate) fn finish_ambition_world(world: &mut World) {
    let built = world.get_resource_mut::<AmbitionWorldBuild>().and_then(|mut build| check_ready(&mut build.0));
    if let Some(built) = built {
        world.remove_resource::<AmbitionWorldBuild>();
        install_ambition_world(world, built);
    }
}

/// Install the prepared world a session enters and the active LDtk project.
fn install_ambition_world(world: &mut World, built: BuiltAmbitionWorld) {
    let BuiltAmbitionWorld { prepared, mut ldtk_project } = built;
    world.insert_resource(prepared);
    let reloads = world
        .get_resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>()
        .is_some_and(|reload| reload.watch_path.is_some());
    if !reloads {
        ldtk_project.release_cells();
    }
    world.insert_resource(ldtk_world::ActiveLdtkProject(ldtk_project));
}

fn build_ambition_world(
    AmbitionWorldRequest {
        catalog,
        world_manifest,
        start_room: resource_override,
        explicit_room,
        strict_start_room,
        starting_character,
        builds_a_home_body,
    }: AmbitionWorldRequest,
    selected_pack: &ambition_content_pack::PreparedContentPack,
) -> BuiltAmbitionWorld {
    let ldtk_project =
        match ldtk_world::LdtkProject::load_default(&catalog, &world_manifest) {
            Ok(project) => project,
            Err(error) => {
                eprintln!("failed to load sandbox LDtk map: {error}");
                preparation_failed();
            }
        };
    let mut room_set =
        match ldtk_project.to_room_set_with_sources(&world_manifest, &ldtk_vocabulary(), crate::hotel::room_sources()) {
            Ok(room_set) => room_set,
            Err(errors) => {
                eprintln!(
                    "sandbox LDtk world failed validation; fix the configured map before running:"
                );
                for error in &errors {
                    eprintln!("  - {error}");
                }
                preparation_failed();
            }
        };
    if let Err(errors) = validate_breakable_placements(room_set.rooms().iter(), Some(selected_pack)) {
        // One bad object does not stop the game (ADR 0040). The content tests
        // and a reload refuse it.
        for error in errors {
            eprintln!("[ambition] warning: {error}");
        }
    }
    // Room construction checks whether the world can run. The whole-world
    // graph audit is authoring work on unchanged content, so a launch does not
    // run it: `content_validation::validate_embedded_content_graph` and its
    // tests ask it of the shipped world, and a reload asks it of each edit.
    // A FLAG A HUMAN TYPED IS A REQUEST, NOT A PREFERENCE.
    //
    // * a PROGRAMMATIC override comes from a library caller (`Platformer2dSimHarness`, the RL
    //   harness) that may legitimately name a room outside this composition;
    //   falling back is the tolerant, correct answer.
    // * the CLI FLAG was typed, just now, by somebody who wanted that room. The
    //   likeliest mistake is using an LDtk LEVEL name (`central_hub_main`) for a
    //   runtime room id (`central_hub_complex`), which is exactly the error a
    //   silent fallback hides — and the same one that cost the room sweep two
    //   captures before `StartRoomMustResolve` existed.
    //
    // the tolerant case the marker's doc argues for — *"a stale `--start-room`
    // in someone's shell history should not stop them playing"* — is the one this
    // does NOT change its mind about lightly. But a stale flag in history is still
    // a flag the user is passing, and booting a different room without saying so
    // is not playing: it is playing something else. The error lists every valid
    // id, so recovering is reading one line rather than hunting a file.
    if let Some(mut start_room) = resource_override {
        use crate::hotel::source::{authored, floor_address, guest_address, HylbertHotel};
        if start_room == authored::GIRDLE_APARTMENT {
            start_room = guest_address(&HylbertHotel::girdle_room());
        } else if start_room == authored::GROUND_FLOOR {
            start_room = floor_address(&crate::hotel::number::FloorIndex::ground());
        }
        if explicit_room && room_set.override_opening(&start_room) {
            eprintln!("[ambition] explicit start room: {start_room}");
        } else if room_set.set_start_by_id(&start_room) {
            eprintln!("[ambition] start room: {start_room}");
        } else if room_set.set_activation_by_id(&start_room).is_some() {
            // A room a source resolves (a hotel address): the session
            // activates into it. A fresh sandbox's authored start is kept.
            eprintln!("[ambition] start room (resolved address): {start_room}");
        } else if strict_start_room {
            // NAME WHAT IS AVAILABLE. The ids this resolves against are runtime
            // room ids, which are NOT the LDtk level identifiers — reading the
            // `.ldtk` file and using the level names it lists is how the sweep
            // that found this asked for two rooms that do not exist. An error
            // that only says "no" sends the reader back to the wrong file.
            let mut available: Vec<&str> = room_set.rooms().iter().map(|r| r.id.as_str()).collect();
            available.sort_unstable();
            panic!(
                "start-room '{start_room}' did not match any room id/name. Something asked \
                 for a specific room and the boot would otherwise have silently used the \
                 authored start room instead — either `--start-room` on the command line or \
                 `StartRoomMustResolve`.\n\
                 ⚠ these are RUNTIME ROOM IDS, not LDtk level identifiers: `central_hub_main` \
                 is a level, the room is `central_hub_complex`.\n\
                 Available room ids ({}): {}",
                available.len(),
                available.join(", ")
            );
        } else {
            eprintln!(
                "[ambition] warning: start-room '{start_room}' did not match any room id/name"
            );
        }
    }
    let ldtk_index = ldtk_world::LdtkRuntimeIndex::from_project(&ldtk_project);
    BuiltAmbitionWorld {
        prepared: crate::provider::AmbitionPreparedWorld {
            room_set,
            ldtk_index,
            starting_character,
            builds_a_home_body,
        },
        ldtk_project,
    }
}
