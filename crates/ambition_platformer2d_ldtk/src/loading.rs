//! LDtk file-loading policy for worlds declared by a `WorldManifest`.
//!
//! Asset profile selects loose/installed paths, embedded text, HTTP candidates,
//! or disabled/headless behavior; validation and runtime conversion live
//! elsewhere. Secondary projects share the primary project definitions, so their
//! level arrays can be appended without uid remapping while retaining level iids
//! and cross-file room targets.

use std::fs;
use std::path::Path;

use ambition_asset_manager::platformer_assets::{
    build_platformer2d_asset_catalog, Platformer2dAssetCatalog, Platformer2dAssetCatalogConfig, Platformer2dAssetCatalogInputs,
    WorldCatalogRow,
};
use ambition_asset_manager::{AssetManifest, AssetProfile};

use ambition_platformer2d_world::world_manifest::{WorldManifest, WorldSource};
use bevy::tasks::AsyncComputeTaskPool;
use super::project::LdtkProject;

impl LdtkProject {
    /// Load the manifest's primary LDtk world through the asset catalog and
    /// merge every secondary world onto it.
    ///
    /// - Filesystem-resident location: reads the file at the catalog's
    ///   `LocalPath` candidate, falling back to the row's embedded text if
    ///   disk IO fails. Hot reload remains armed via
    ///   `ambition_dev_tools::WorldSourceHotReload`.
    /// - Embedded / Bevy-path-only locations (Android, iOS, web, bundled):
    ///   parses the row's `embedded_text`.
    /// - `NoAssets` / `Headless`: returns the required-asset error
    ///   (matches [`ambition_asset_manager::MissingAssetPolicy::Error`]).
    pub fn load_default(
        catalog: &Platformer2dAssetCatalog,
        manifest: &WorldManifest,
    ) -> Result<Self, String> {
        let primary = manifest.primary();
        let resolved = catalog
            .resolve(&primary.id)
            .map_err(|err| format!("LDtk resolve failed: {err}"))?;

        // Disabled under NoAssets / Headless — the primary world is required
        // (MissingAssetPolicy::Error) so the catalog tolerance check
        // controls whether this is fatal.
        if resolved.location.is_disabled() {
            return Err(format!(
                "primary LDtk world '{}' is disabled under the active asset profile; \
                 this is fatal (MissingAssetPolicy::Error). Pick a profile that \
                 ships the LDtk world or build the world-owning crate with its \
                 static-embed feature.",
                primary.id
            ));
        }

        // Filesystem-resident location: read from disk; on IO failure,
        // fall back to the row's embedded copy when one is compiled in.
        if let Some(local) = resolved.location.as_local_path() {
            match Self::load_from_path(local) {
                Ok(mut project) => {
                    merge_secondary_worlds(&mut project, catalog, manifest);
                    return Ok(project);
                }
                Err(error) => {
                    let Some(text) = primary.embedded_text else {
                        return Err(format!(
                            "{error}. No statically embedded fallback is available in this \
                             build; restore the LDtk asset or build the world-owning crate \
                             with its static-embed feature."
                        ));
                    };
                    eprintln!(
                        "LDtk warning: {error}; falling back to the statically embedded '{}'",
                        primary.id
                    );
                    let mut project =
                        parse_world_text(text, primary).map_err(|fallback_error| {
                            format!("{error}; the embedded copy also failed: {fallback_error}")
                        })?;
                    merge_secondary_worlds(&mut project, catalog, manifest);
                    return Ok(project);
                }
            }
        }

        // Embedded / Bevy-path-only locations (Android, web, bundled).
        let Some(text) = primary.embedded_text else {
            return Err(format!(
                "primary LDtk world '{}' resolved to {:?} under {} profile, but the \
                 build embeds no world text. Either build the world-owning crate with \
                 its static-embed feature or pick a profile that resolves to a LocalPath.",
                primary.id,
                resolved.location,
                resolved.profile.label(),
            ));
        };
        let mut project = parse_world_text(text, primary)?;
        merge_secondary_worlds(&mut project, catalog, manifest);
        Ok(project)
    }

    /// Test / headless / RL shortcut: build a desktop-dev catalog and
    /// load the LDtk world through it. Production startup builds the
    /// catalog from the live `GameAssetConfig` resource and threads it
    /// in via [`Self::load_default`]; this helper is the equivalent
    /// for entry points that don't have a Bevy `World` yet.
    pub fn load_default_for_dev(manifest: &WorldManifest) -> Result<Self, String> {
        let config = Platformer2dAssetCatalogConfig {
            sprite_folder: "sprites".to_string(),
            asset_profile: AssetProfile::DesktopDevLoose,
        };
        let inputs = Platformer2dAssetCatalogInputs {
            worlds: manifest
                .worlds
                .iter()
                .map(|source| WorldCatalogRow {
                    id: source.id.clone(),
                    asset_path: source.asset_path.clone(),
                    required: source.required,
                    loose_path: source.loose_path.clone(),
                    embedded_bevy_path: source.embedded_bevy_path,
                })
                .collect(),
            ..Default::default()
        };
        let catalog = build_platformer2d_asset_catalog(&config, AssetManifest::new(), &inputs);
        Self::load_default(&catalog, manifest)
    }

    /// Hot-reload re-parse helper: read the LDtk file the watcher
    /// discovered at startup, then re-merge secondary worlds via the
    /// shared catalog. Catalog and manifest are passed by the caller because
    /// the hot-reload system has both in hand.
    pub fn load_from_disk_at(
        path: &Path,
        catalog: &Platformer2dAssetCatalog,
        manifest: &WorldManifest,
    ) -> Result<Self, String> {
        let mut project = Self::load_from_path(path)?;
        merge_secondary_worlds(&mut project, catalog, manifest);
        Ok(project)
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        // A parse costs most of a second in a debug build, and one boot reads
        // the same world twice (the room set, then the provider's
        // preparation); a test process boots hundreds. A file whose size and
        // time are unchanged is not parsed again.
        // The world's card file is part of the world: its change is one too.
        let scenery = super::scenery_file::scenery_path(path);
        let stamp_of = |path: &Path| fs::metadata(path).ok().and_then(|meta| Some((meta.len(), meta.modified().ok()?)));
        let stamp = stamp_of(path);
        let scenery_stamp = scenery.as_deref().and_then(stamp_of);
        let key = stamp.map(|(len, modified)| (path.to_path_buf(), len, modified, scenery_stamp));
        if let Some(key) = &key {
            if let Some(project) = parsed().get(key) {
                return Ok(project.clone());
            }
        }
        let text = fs::read_to_string(path)
            .map_err(|error| format!("could not read LDtk project {}: {error}", path.display()))?;
        let mut project: Self = serde_json::from_str(&text)
            .map_err(|error| format!("could not parse LDtk project {}: {error}", path.display()))?;
        if let Some(scenery) = &scenery {
            let text = fs::read_to_string(scenery)
                .map_err(|error| format!("could not read the card file {}: {error}", scenery.display()))?;
            project.attach_scenery(&text).map_err(|error| format!("{}: {error}", scenery.display()))?;
        }
        if let Some(key) = key {
            let mut parsed = parsed();
            parsed.retain(|(held, ..), _| held != &key.0);
            parsed.insert(key, project.clone());
        }
        Ok(project)
    }

    /// Parse an in-memory LDtk project JSON string — the entry point for a
    /// GAME crate that ships its own `include_str!`-embedded world instead of
    /// registering a row in the engine's world manifest (a demo's standalone
    /// level file). No secondary-world merging: the caller owns exactly one
    /// file. Its painted tiles need the folder of the file: call
    /// [`Self::in_folder`].
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        serde_json::from_str(text)
            .map_err(|error| format!("could not parse LDtk project JSON: {error}"))
    }
}

type ParsedKey = (std::path::PathBuf, u64, std::time::SystemTime, Option<(u64, std::time::SystemTime)>);

fn parsed() -> std::sync::MutexGuard<'static, std::collections::HashMap<ParsedKey, LdtkProject>> {
    static PARSED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<ParsedKey, LdtkProject>>> =
        std::sync::LazyLock::new(Default::default);
    PARSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn parse_world_text(text: &str, source: &WorldSource) -> Result<LdtkProject, String> {
    let mut project: LdtkProject = serde_json::from_str(text).map_err(|error| {
        format!(
            "could not parse statically embedded LDtk world '{}': {error}",
            source.id
        )
    })?;
    if let Some(scenery) = source.embedded_scenery {
        project
            .attach_scenery(scenery)
            .map_err(|error| format!("the embedded card file of world '{}': {error}", source.id))?;
    }
    Ok(project)
}

/// Tag `project` (the primary world) with the primary's id, then walk the
/// manifest's secondary worlds and append each resolvable one's levels,
/// tagged with that secondary's id ([`LdtkLevel::world_source`]). Per row:
/// prefer the catalog's on-disk copy; fall back to the row's embedded text;
/// skip (secondaries are optional) when neither is available. Malformed
/// files log a warning and the primary keeps booting. The files are read side
/// by side and appended in manifest order.
///
/// [`LdtkLevel::world_source`]: super::project::LdtkLevel::world_source
fn merge_secondary_worlds(
    project: &mut LdtkProject,
    catalog: &Platformer2dAssetCatalog,
    manifest: &WorldManifest,
) {
    tag_world_source(project, manifest.primary().id.as_str());
    project.resolve_paint(manifest.primary().folder());
    let sources: Vec<&WorldSource> = manifest.secondaries().collect();
    let loaded: Vec<Option<Result<LdtkProject, String>>> = match AsyncComputeTaskPool::try_get() {
        Some(pool) => pool.scope(|scope| {
            for &source in &sources {
                scope.spawn(async move { load_secondary(source, catalog) });
            }
        }),
        None => sources.iter().map(|source| load_secondary(source, catalog)).collect(),
    };
    for (source, secondary) in sources.into_iter().zip(loaded) {
        match secondary {
            Some(Ok(secondary)) => append_levels(project, secondary.in_folder(source.folder()), source.id.as_str()),
            Some(Err(error)) => eprintln!("LDtk warning: {error}; continuing without it"),
            None => {}
        }
    }
    // Last: a slot can name a thing of any level.
    project.place_objects(&manifest.object_templates);
}

/// One secondary world: its on-disk copy, else its embedded text, else `None`.
fn load_secondary(source: &WorldSource, catalog: &Platformer2dAssetCatalog) -> Option<Result<LdtkProject, String>> {
    if let Ok(resolved) = catalog.resolve(&source.id) {
        if let Some(local) = resolved.location.as_local_path().filter(|local| local.exists()) {
            return Some(LdtkProject::load_from_path(local).map_err(|error| {
                format!("could not load secondary world '{}' from {}: {error}", source.id, local.display())
            }));
        }
    }
    Some(parse_world_text(source.embedded_text?, source))
}

fn tag_world_source(project: &mut LdtkProject, source_id: &str) {
    for level in &mut project.levels {
        level.world_source = source_id.to_string();
    }
}

fn append_levels(project: &mut LdtkProject, mut secondary: LdtkProject, source_label: &str) {
    tag_world_source(&mut secondary, source_label);
    let added = secondary.levels.len();
    project.levels.extend(secondary.levels);
    eprintln!("LDtk: merged {added} level(s) from secondary world '{source_label}'");
}
