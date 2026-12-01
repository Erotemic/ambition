use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use ambition_platformer2d::game_assets as actor_game_assets;

use ambition_platformer2d::persistence::settings::TextureResolutionScale;
use ambition_platformer2d::sprite_sheet::game_assets::{self, GameAssetConfig};

#[cfg(feature = "render")]
use super::scene_setup;

/// App-local authored catalogs consumed together by presentation asset loading.
/// Grouping them keeps Bevy system signatures below the function-parameter
/// implementation limit while preserving explicit authority.
#[derive(SystemParam)]
pub(crate) struct PresentationCatalogs<'w> {
    characters:
        Res<'w, ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>,
    /// Provider-authored sheets (U1). Grouped with the catalogs because it is
    /// the same question — what did this app's providers declare — asked about
    /// art instead of identity.
    sheets: Res<'w, ambition_platformer2d::character::AuthoredSheets>,
    bosses: Res<'w, ambition_platformer2d::boss_encounter::BossCatalog>,
    assets:
        Res<'w, ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog>,
}



/// No music: the index a host has when no linked provider has music.
pub(crate) fn no_music() -> ambition_platformer2d::content::MusicRegistry {
    ambition_platformer2d::content::MusicRegistry { default_track: String::new(), tracks: Vec::new() }
}

/// The host's music index: the tracks of every linked provider.
///
/// Music is generated content. When Ambition's pack has no music registry
/// (the music is not rendered yet), the default track comes from the first
/// provider that has music. When no provider has music, the index is empty
/// and the host plays no music. The content library tells the operator one
/// time that the music is missing.
fn host_music_registry(
    audio_catalog: &ambition_platformer2d::audio::catalog::AudioCatalogRegistry,
) -> ambition_platformer2d::content::MusicRegistry {
    let default_provider = std::iter::once(ambition_content::AMBITION_CONTENT_PROVIDER)
        .chain(audio_catalog.providers())
        .find(|provider| audio_catalog.music_for(provider).is_some());
    match default_provider {
        Some(provider) => audio_catalog
            .combined_music_registry(provider)
            .unwrap_or_else(|error| panic!("host audio composition failed: {error}")),
        None => no_music(),
    }
}

/// HOST-mode presentation startup: cameras, `GameAssets`, and the audio library.
/// No world visuals, no HUD, no player — those are SESSION-owned and spawn per activation
/// (`shell_host::ambition_activate_session_visuals`). The launcher/title route
/// therefore renders over an empty stage with zero gameplay entities.
#[cfg(all(feature = "audio", feature = "render"))]
pub(crate) fn setup_host_presentation_system(sprite_content: bevy::prelude::Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    mut commands: Commands,
    // Absent in a hub without Ambition (`hub_games`).
    prepared_world: Option<Res<ambition_content::provider::AmbitionPreparedWorld>>,
    audio_catalog: Res<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>,
    catalogs: PresentationCatalogs,
    hosted: Option<Res<super::shell_host::AmbitionShellHosted>>,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    libraries: Res<ambition_platformer2d::asset_manager::content_library::ContentLibraries>,
    asset_config: Res<GameAssetConfig>,
    quality: Option<Res<ambition_platformer2d::render::quality::ResolvedVisualQuality>>,
    world_manifest: Option<Res<ambition_platformer2d::world::world_manifest::WorldManifest>>,
) {
    // The host-resident music library must resolve EVERY linked provider's
    // authored tracks — not just Ambition's — so a Sanic or Mary-O session's
    // music plays through the same director in this shared host. Each track
    // keeps its own `asset_path`, so the sandbox-catalog path resolver in
    // `install_audio_library` still blesses Ambition's paths and falls back to
    // the provider-authored path for the others. A duplicate track id across
    // providers is a deterministic composition failure here.
    let music_registry = host_music_registry(&audio_catalog);

    // As the multi-game host, the sandbox asset catalog built at startup
    // (`init_sandbox_resources`) predates the Sanic/Mary-O provider
    // registrations, so it carries only Ambition's character-sprite rows and
    // their actors would fall back to the colored-rectangle placeholder. Rebuild
    // it from the now-fully-merged character catalog so EVERY provider's sprites
    // resolve through the one shared `GameAssets` path — with no per-provider
    // host code. Direct-entry apps register only Ambition, so their frozen
    // catalog is already complete and no rebuild happens.
    let rebuilt_catalog = hosted.is_some().then(|| {
        ambition_platformer2d::assets::platformer_assets::build_platformer2d_asset_catalog(
            &libraries,            &asset_config,
            &catalogs.characters,
            &catalogs.bosses,
            &music_registry,
            &world_manifest.as_deref().cloned().unwrap_or_default(),
        )
    });
    let frozen_catalog: &ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog =
        &catalogs.assets;
    let asset_catalog = rebuilt_catalog.as_ref().unwrap_or(frozen_catalog);

    let game_assets = actor_game_assets::load_game_assets(&sprite_content,
        &asset_config,
        &catalogs.characters,
        &catalogs.sheets,
        &catalogs.bosses,
        asset_catalog,
        &asset_server,
        &mut atlas_layouts,
        // The room whose theme binds the block art: Ambition's start room, or
        // the engine's default theme in a hub without Ambition.
        &prepared_world
            .as_deref()
            .map(|world| world.room_set.activation_spec().metadata.clone())
            .unwrap_or_default(),
        quality.as_deref().map(|q| &q.budget),
        // No prop sheets at boot: a session decodes the ones its rooms in
        // reach show (`game_assets::load_the_prop_sheets_in_reach`).
        &Default::default(),
    );
    scene_setup::host_presentation_scaffold(&mut commands);
    scene_setup::install_audio_library(
        &mut commands,
        asset_catalog,
        &music_registry,
    );
    commands.insert_resource(game_assets);
    // Publish the merged superset catalog so gameplay-time sprite/asset lookups
    // (any provider's actors) resolve against provider rows too.
    if let Some(catalog) = rebuilt_catalog {
        commands.insert_resource(catalog);
    }
}

#[cfg(all(not(feature = "audio"), feature = "render"))]
pub(crate) fn setup_host_presentation_system(
    sprite_content: Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    mut commands: Commands,
    // Absent in a hub without Ambition (`hub_games`).
    prepared_world: Option<Res<ambition_content::provider::AmbitionPreparedWorld>>,
    catalogs: PresentationCatalogs,
    hosted: Option<Res<super::shell_host::AmbitionShellHosted>>,
    audio_catalog: Res<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    libraries: Res<ambition_platformer2d::asset_manager::content_library::ContentLibraries>,
    asset_config: Res<GameAssetConfig>,
    quality: Option<Res<ambition_platformer2d::render::quality::ResolvedVisualQuality>>,
    world_manifest: Option<Res<ambition_platformer2d::world::world_manifest::WorldManifest>>,
) {
    // Same provider-sprite composition as the audio variant: rebuild the sandbox
    // asset catalog from the merged character catalog so host-launched Sanic and
    // Mary-O actors resolve their sheets. The music registry only supplies
    // catalog music-track rows here (no playback in a headless build).
    let music_registry = host_music_registry(&audio_catalog);
    let rebuilt_catalog = hosted.is_some().then(|| {
        ambition_platformer2d::assets::platformer_assets::build_platformer2d_asset_catalog(
            &libraries,            &asset_config,
            &catalogs.characters,
            &catalogs.bosses,
            &music_registry,
            &world_manifest.as_deref().cloned().unwrap_or_default(),
        )
    });
    let frozen_catalog: &ambition_platformer2d::asset_manager::platformer_assets::Platformer2dAssetCatalog =
        &catalogs.assets;
    let asset_catalog = rebuilt_catalog.as_ref().unwrap_or(frozen_catalog);
    let game_assets = actor_game_assets::load_game_assets(
        &sprite_content,
        &asset_config,
        &catalogs.characters,
        &catalogs.sheets,
        &catalogs.bosses,
        asset_catalog,
        &asset_server,
        &mut atlas_layouts,
        // The room whose theme binds the block art: Ambition's start room, or
        // the engine's default theme in a hub without Ambition.
        &prepared_world
            .as_deref()
            .map(|world| world.room_set.activation_spec().metadata.clone())
            .unwrap_or_default(),
        quality.as_deref().map(|q| &q.budget),
        // No prop sheets at boot: a session decodes the ones its rooms in
        // reach show (`game_assets::load_the_prop_sheets_in_reach`).
        &Default::default(),
    );
    scene_setup::host_presentation_scaffold(&mut commands);
    commands.insert_resource(game_assets);
    if let Some(catalog) = rebuilt_catalog {
        commands.insert_resource(catalog);
    }
}

/// Rebuild the asset families that have no residency model of their own —
/// entity sprites, boss sheets, parallax layers — for a confirmed quality change.
///
/// the CHARACTER sheet table is deliberately NOT rebuilt here. It has an
/// owner: the engine's character runtime retires each stale realization back to
/// `Declared` and re-demands it
/// (`character_runtime::converge_character_residency_to_active_quality`), which
/// is what makes a body already on screen converge instead of waiting for a room
/// load. Replacing the table wholesale defeated exactly that — a fresh table has
/// 140 declarations and zero residents, so there is nothing left to *notice* is
/// stale and nothing re-demands anything.
///
/// and it took two other things with it that nobody ever put back: the per-`Prop.kind` sheets
/// and the realizations a host published itself without declaring them.
#[cfg(feature = "render")]
pub(crate) fn reload_visual_quality_assets_on_scale_change(sprite_content: bevy::prelude::Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    quality: Res<ambition_platformer2d::render::quality::ResolvedVisualQuality>,

    asset_config: Res<GameAssetConfig>,
    catalogs: PresentationCatalogs,
    asset_server: Res<AssetServer>,
    // Any number of live rooms (A6): a `Single` here skipped the whole
    // reload while two rooms were live. The rebuild names one room's theme;
    // each live room's parallax converges through the shared renderer
    // (`ensure_active_room_parallax_theme`), which loads a theme again for a
    // new background request.
    rooms: Option<ambition_platformer2d::world::rooms::LiveRoomSpecs>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut game_assets: Option<ResMut<game_assets::GameAssets>>,
    mut last_scales: Local<Option<(TextureResolutionScale, TextureResolutionScale)>>,
) {
    let Some(metadata) = rooms
        .as_ref()
        .and_then(|rooms| rooms.live_rooms().next().map(|(_, definition)| rooms.rooms().spec(definition).metadata.clone()))
    else {
        return;
    };
    let scales = (
        quality.budget.sprites.resolution_scale,
        quality.budget.backgrounds.resolution_scale,
    );
    if last_scales.is_none() {
        *last_scales = Some(scales);
        return;
    }
    if *last_scales == Some(scales) {
        return;
    }
    *last_scales = Some(scales);
    let Some(game_assets) = game_assets.as_deref_mut() else {
        return;
    };
    let rebuilt = actor_game_assets::load_game_assets(&sprite_content,
        &asset_config,
        &catalogs.characters,
        &catalogs.sheets,
        &catalogs.bosses,
        &catalogs.assets,
        &asset_server,
        &mut atlas_layouts,
        &metadata,
        Some(&quality.budget),
        // The props are in `characters`, which is kept below.
        &Default::default(),
    );
    *game_assets = game_assets::GameAssets {
        // Owned by the engine's quality transition; see above.
        characters: std::mem::take(&mut game_assets.characters),
        ..rebuilt
    };
}
