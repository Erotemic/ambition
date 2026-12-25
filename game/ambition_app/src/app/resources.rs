use bevy::prelude::*;

use ambition_content::world_preparation::{StartRoomMustResolve, StartRoomOverride};
use ambition_platformer2d::combat::feel::FeelTuning;
use ambition_platformer2d::dev_tools::dev_tools::{
    DeveloperTools, EditableAbilitySet, EditableMovementTuning, EditablePlayerStats,
};
use ambition_platformer2d::ldtk_map as ldtk_world;

use super::cli::{cli_start_milestone_arg, cli_start_profile_arg, cli_start_room_arg};

pub fn init_sandbox_resources(app: &mut App) {
    let sandbox_data = ambition_content::gameplay_defaults::load();
    if !super::hub_games::installs("ambition") {
        init_host_resources_without_ambition(app);
        insert_host_resources(app, sandbox_data);
        return;
    }
    // A flag a human typed is a request, not a preference: it must resolve.
    // A programmatic override, when there is one, names the room.
    if let Some(start_room) = cli_start_room_arg() {
        app.insert_resource(StartRoomMustResolve);
        if !app.world().contains_resource::<StartRoomOverride>() {
            app.insert_resource(StartRoomOverride(start_room));
        }
    }
    // The start profile: a typed `--start-profile` must name one the pack
    // states. A typed `--start-room` (above) keeps its room.
    let mut requested_profile = cli_start_profile_arg();
    // A run that begins inside the story is a story run.
    if let Some(milestone) = cli_start_milestone_arg() {
        if let Err(why) = ambition_content::start_profile::apply_milestone(app, &milestone) {
            panic!("--start-milestone: {why}");
        }
        requested_profile.get_or_insert_with(|| "story".to_owned());
    }
    if let Err(why) = ambition_content::start_profile::apply(app, requested_profile.as_deref()) {
        if requested_profile.is_some() {
            panic!("{why}");
        }
        bevy::log::error!("{why}");
    }
    apply_start_profile_map(app);
    // The map items of the start profile decide which rooms the map draws.
    app.add_systems(Update, hold_map_drawing);
    // Register this provider's authored audio and character fragments into the
    // App-local registries. Boss content is contributed by
    // `AmbitionBossContentPlugin` through the same App-local composition model.
    ambition_content::audio_registries::register(app);
    ambition_content::character_catalog::register(app);
    ambition_content::bosses::register(app);
    // One declaration feeds the catalog, provider preparation, and reload.
    let world_manifest = ambition_content::worlds::select(app.world_mut());

    // Audio lives in its own registries, separate from sandbox tuning and
    // from each other (SFX synthesis vs. generated music pointers).
    let (music_registry, sfx_registry) = {
        let catalogs = app
            .world()
            .resource::<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>();
        (
            // No music fragment when the music is not generated yet.
            catalogs
                .music_for(ambition_content::AMBITION_CONTENT_PROVIDER)
                .cloned()
                .unwrap_or_else(super::setup_systems::no_music),
            catalogs
                .sfx_for(ambition_content::AMBITION_CONTENT_PROVIDER)
                .expect("Ambition SFX fragment registered")
                .clone(),
        )
    };
    // K2b edit 4: the direct-entry AUDIO branch is gone with its host.
    //
    // It selected the active audio authority statically at composition, on the
    // argument that a direct-entry process runs exactly one provider. There is
    // no direct-entry process any more: `select_shell_audio_context`
    // (`game_shell/src/session.rs`) owns selection AND `SfxEmissionContext` on
    // activation, and it did even while this branch existed — the branch simply
    // ran first in a composition the shell never touched.
    //
    // the registries above are still read here, and still needed: they are
    // what the provider's audio fragment is published FROM. Only the static
    // selection went.
    let character_catalog = app
        .world()
        .resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>()
        .clone();
    let boss_catalog = app
        .world()
        .resource::<ambition_platformer2d::boss_encounter::BossCatalog>()
        .clone();
    // Build the singleton Platformer2dAssetCatalog before anything else asks
    // it for a path. Every asset path/source policy in the visible
    // sandbox flows through this — LDtk, SFX bank, fonts, sprites,
    // music. Consumes the music registry so music-track ids land in the
    // catalog.
    let asset_config = app
        .world()
        .get_resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssetConfig>()
        .cloned()
        .unwrap_or_default();
    let sandbox_catalog =
        ambition_platformer2d::assets::platformer_assets::build_platformer2d_asset_catalog(
            &ambition_platformer2d::content::libraries::admitted(app.world())
                .unwrap_or_else(|error| panic!("{error}")),
            &asset_config,
            &character_catalog,
            boss_catalog.sprite_filenames(),
            &music_registry,
            &world_manifest,
        );
    #[cfg(feature = "ldtk_runtime")]
    app.insert_resource(ldtk_world::LdtkRuntimeSpineStats::default())
        .insert_resource(ldtk_world::LdtkRuntimeSpineIndex::default());
    app.insert_resource(music_registry)
        .insert_resource(sfx_registry)
        .insert_resource(sandbox_catalog);
    insert_host_resources(app, sandbox_data);
}

/// The host's own resources: tuning, settings, input and developer state. A
/// hub installs these whatever games it carries.
fn insert_host_resources(
    app: &mut App,
    sandbox_data: ambition_platformer2d::assets::gameplay_defaults::Platformer2dGameplayDefaults,
) {
    let feel: FeelTuning = sandbox_data.feel;
    // The game's crush policy, when it states one.
    if let Some(crush) = sandbox_data.crush.clone() {
        app.insert_resource(crush);
    }
    // The host ceiling permits each game's authored grants.
    let editable_abilities = EditableAbilitySet::default();
    let editable_tuning = EditableMovementTuning::from(sandbox_data.tuning);
    // The simulation's authority, seeded from the same authored value.
    let active_tuning =
        ambition_platformer2d::engine_core::ActiveMovementTuning(sandbox_data.tuning);
    app
        .insert_resource(sandbox_data)
        .insert_resource(DeveloperTools::default())
        .insert_resource(EditablePlayerStats::default())
        // The feel values the defaults file states over the engine's.
        .insert_resource(feel)
        // ⚠ `OwnedItems` IS NOT INSERTED HERE ANY MORE. The reason this line
        // gave — *"headless `Platformer2dSimHarness` runs quest reward systems
        // without loading `add_presentation_plugins`, so the resource must exist
        // before the first Update tick"* — is still true, and it is now answered
        // by `AmbitionContentPlugin`, which Ambition's provider installs in
        // every composition that selects Ambition. Two build-time inserts of the same value is one
        // authority too many; see the note there.
        .insert_resource(editable_abilities)
        // The neutral authority the SIMULATION reads, seeded from authored
        // content. `editable_tuning` beside it is the inspector's reflected
        // mirror; in a developer build `publish_editable_movement_tuning` pushes
        // its edits into this one. Nothing in the sim reads the mirror.
        .insert_resource(active_tuning)
        .insert_resource(editable_tuning);
}

/// A hub without Ambition: no Ambition world, cast, bosses or validation. The
/// asset catalog is built from the catalogs present, with no LDtk world;
/// `setup_host_presentation_system` rebuilds it when the providers have
/// registered.
fn init_host_resources_without_ambition(app: &mut App) {
    let character_catalog = app
        .world()
        .get_resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>()
        .cloned()
        .unwrap_or_else(ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog::empty);
    let boss_catalog = app
        .world()
        .get_resource::<ambition_platformer2d::boss_encounter::BossCatalog>()
        .cloned()
        .unwrap_or_default();
    let asset_config = app
        .world()
        .get_resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssetConfig>()
        .cloned()
        .unwrap_or_default();
    // The frontend (title music, menu sounds) is authored in Ambition's audio
    // catalog, so a hub without Ambition still registers that catalog. It is
    // data: it adds no system.
    ambition_content::audio_registries::register(app);
    let (music_registry, sfx_registry) = {
        let catalogs = app
            .world()
            .resource::<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>();
        (
            // No music fragment when the music is not generated yet.
            catalogs
                .music_for(ambition_content::AMBITION_CONTENT_PROVIDER)
                .cloned()
                .unwrap_or_else(super::setup_systems::no_music),
            catalogs
                .sfx_for(ambition_content::AMBITION_CONTENT_PROVIDER)
                .expect("Ambition SFX fragment registered")
                .clone(),
        )
    };
    let sandbox_catalog =
        ambition_platformer2d::assets::platformer_assets::build_sandbox_catalog_with(
            &ambition_platformer2d::content::libraries::admitted(app.world())
                .unwrap_or_else(|error| panic!("{error}")),
            &asset_config,
            &character_catalog,
            boss_catalog.sprite_filenames(),
            &music_registry,
            &ambition_platformer2d::world::world_manifest::WorldManifest::default(),
            |_| {},
        );
    app.insert_resource(sandbox_catalog)
        .insert_resource(music_registry)
        .insert_resource(sfx_registry);
    #[cfg(feature = "ldtk_runtime")]
    app.insert_resource(ldtk_world::LdtkRuntimeSpineStats::default())
        .insert_resource(ldtk_world::LdtkRuntimeSpineIndex::default());
}

// what replaced it is `shell_host::compose_ambition_gameplay_host`: the shell host booted straight
// to the gameplay route, which is what direct entry was always supposed to be.
//
// `SessionScopeId(0)` went with it. It was a placeholder minted because a
// build-time root has no activation to mint one from, and `session_world_entity`
// panicked with "more than one canonical SessionRoot exists" whenever a
// composition managed to have both.

/// Which rooms the map draws, from the start profile's map items and the
/// bag (story mechanics SM16): no map item shows the current room only, and
/// without the map writer a visit draws nothing. A profile that names
/// neither leaves the map as it is. The developer map (the map page's F
/// key) overrides it.
pub(crate) fn hold_map_drawing(
    applied: Option<Res<ambition_content::start_profile::AppliedStartProfile>>,
    owned: Option<Res<ambition_platformer2d::items::OwnedItems>>,
    items: ambition_platformer2d::items::ItemCatalogRead,
    powers: Option<Res<ambition_platformer2d::engine_core::DeveloperPowers>>,
    map: Option<ResMut<ambition_platformer2d::menu::map::MapMenuState>>,
) {
    use ambition_platformer2d::menu::map::MapDrawing;
    let (Some(applied), Some(mut map)) = (applied, map) else {
        return;
    };
    let profile = &applied.profile;
    if profile.map_item.is_none() && profile.map_writer.is_none() {
        return;
    }
    // God mode's Every Item reads the bag as holding every item.
    let every_item = powers.is_some_and(|powers| powers.every_item);
    let has = |id: &Option<String>| match id {
        None => true,
        Some(_) if every_item => true,
        Some(id) => owned
            .as_deref()
            .zip(items.get().item_by_dialog_id(id))
            .is_some_and(|(owned, item)| owned.has(item)),
    };
    let drawing = if !has(&profile.map_item) {
        MapDrawing::HereOnly
    } else if !has(&profile.map_writer) {
        MapDrawing::Charted
    } else {
        MapDrawing::Explored
    };
    if map.drawing != drawing {
        map.drawing = drawing;
    }
}

/// The map's first view, as the start profile states it: the developer map
/// (every room shown) or the fog of war. The map page's F key still toggles
/// it in a developer build.
fn apply_start_profile_map(app: &mut App) {
    use ambition_platformer2d::menu::map::MapMenuState;
    let Some(reveal) = app
        .world()
        .get_resource::<ambition_content::start_profile::AppliedStartProfile>()
        .and_then(|applied| applied.reveal_map())
    else {
        return;
    };
    match app.world_mut().get_resource_mut::<MapMenuState>() {
        Some(mut map) => map.reveal_all = reveal,
        None => {
            app.insert_resource(MapMenuState { reveal_all: reveal, ..Default::default() });
        }
    }
}
