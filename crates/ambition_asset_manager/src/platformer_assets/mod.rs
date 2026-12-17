//! Sandbox-side aggregator for the [`ambition_asset_manager`] catalog.
//!
//! This module builds the single [`Platformer2dAssetCatalog`] resource used by visible
//! sandbox systems to resolve Bevy asset paths: sprites, parallax, character and
//! boss sheets, fonts, LDtk world/data, SFX bank, and music tracks.
//!
//! Construction starts from a caller-provided image manifest, extends it with
//! caller-provided content rows (worlds, music, sprite registries), and wraps the
//! result with the active [`AssetProfile`]. Consumers ask the catalog for a path
//! and pass it to Bevy's `AssetServer`; the catalog itself performs no IO.

use std::path::PathBuf;

use bevy::prelude::Resource;

use crate::{
    AmbitionAssetCatalog, AssetId, AssetManifest, AssetProfile, AssetResolutionError,
    AssetSourceProfile, ResolvedAsset,
};

mod builders;
mod embedded;
pub mod ids;

use builders::{extend_with_boss_entries, extend_with_character_entries, extend_with_music_entries, extend_with_world_entries};
pub use embedded::{AmbitionAssetSourcePlugin, EmbeddedWorldAsset};

/// Runtime asset-profile/config values needed by the sandbox catalog builder.
#[derive(Clone, Debug)]
pub struct Platformer2dAssetCatalogConfig {
    pub sprite_folder: String,
    pub asset_profile: AssetProfile,
}

/// One optional scaled asset tier registered beside full-resolution images.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetScaleVariant {
    pub asset_id_suffix: &'static str,
    pub sprite_tier: &'static str,
    pub parallax_subdir: &'static str,
}

/// Filename row for a character spritesheet.
///
/// `filename` is a basename under the shared sprite folder, rebuilt as
/// `{sprite_folder}/full/{filename}`.
///
/// `qualified` holds a path that already names its own source (`game://…`,
/// `embedded://…`). It is carried through verbatim and never rebuilt, so a
/// consumer's art keeps its identity from the catalog to the manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterSpriteCatalogRow {
    pub name: String,
    pub filename: String,
    /// `Some(path)` when the catalog named a source-qualified path. When set,
    /// `filename` is only a display echo and the manifest uses this.
    pub qualified: Option<String>,
}

/// Does this authored path name its own asset source?
///
/// Uses Bevy's spelling, `source://path`. This is not a general URL parse:
/// any path with a scheme already says where it lives.
pub fn is_source_qualified(path: &str) -> bool {
    path.split_once("://")
        .is_some_and(|(scheme, rest)| !scheme.is_empty() && !rest.is_empty())
}

/// Join an authored filename to the folder convention, unless the author
/// already said where the file lives.
///
/// Use this function for every such join. An inline join treats
/// `game://sprites/full/x.png` as relative and produces
/// `sprites/full/game://sprites/full/x.png`.
pub fn logical_asset_path(folder: &str, filename: &str) -> String {
    if folder.is_empty() || is_source_qualified(filename) {
        filename.to_owned()
    } else {
        format!("{folder}/{filename}")
    }
}

/// Select a quality sibling in the same asset source.
pub fn scaled_logical_asset_path(
    folder: &str,
    tier: &str,
    filename: &str,
) -> Option<String> {
    if let Some((source, path)) = filename.split_once("://") {
        let marker = format!("/{folder}/full/");
        if let Some((root, tail)) = path.rsplit_once(&marker) {
            return Some(format!("{source}://{root}/{folder}/{tier}/{tail}"));
        }
        return path.strip_prefix(&format!("{folder}/full/"))
            .map(|tail| format!("{source}://{folder}/{tier}/{tail}"));
    }
    Some(format!("{folder}/{tier}/{filename}"))
}

/// Filename row for a boss spritesheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossSpriteCatalogRow {
    pub name: String,
    pub filename: String,
}

/// Music row reduced to the asset-catalog data needed by this crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicCatalogRow {
    pub id: String,
    pub asset_path: String,
}

/// World row reduced to the asset-catalog data needed by this crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldCatalogRow {
    pub id: AssetId,
    pub asset_path: String,
    pub required: bool,
    pub loose_path: Option<PathBuf>,
    pub embedded_bevy_path: Option<&'static str>,
}

/// Caller-provided catalog rows that would otherwise force this foundational
/// crate to import gameplay/session/content modules.
#[derive(Clone, Debug, Default)]
pub struct Platformer2dAssetCatalogInputs {
    pub scale_variants: Vec<AssetScaleVariant>,
    pub character_sprites: Vec<CharacterSpriteCatalogRow>,
    pub boss_sprites: Vec<BossSpriteCatalogRow>,
    pub music_tracks: Vec<MusicCatalogRow>,
    pub worlds: Vec<WorldCatalogRow>,
}

/// Wrapped [`AmbitionAssetCatalog`] + active [`AssetProfile`].
///
/// One instance per app session, installed as a Bevy `Resource` by
/// [`crate::schedule::init_sandbox_resources`]. Every subsystem that loads
/// an asset goes through this; nothing else owns asset-source policy.
///
/// Cheap to clone (the underlying manifest is wrapped in an `Arc`-like
/// shared shape inside [`AmbitionAssetCatalog`]'s `Clone` impl).
#[derive(Resource, Clone, Debug)]
pub struct Platformer2dAssetCatalog {
    catalog: AmbitionAssetCatalog,
    profile: AssetProfile,
    /// The asset tree inside the running program, when it carries one
    /// ([`crate::exe_bundle`]). Then that tree is the only one: the catalog
    /// looks for no asset on the disk. The directory of the checkout is an
    /// absolute path of the machine that built the program, and a file found
    /// there is a file the player does not have.
    exe_bundle: Option<&'static crate::exe_bundle::ExeBundle>,
    library_files: std::sync::Arc<std::collections::BTreeMap<String, crate::content_library::LibraryFile>>,
}

impl Platformer2dAssetCatalog {
    pub fn with_libraries(mut self, libraries: &crate::content_library::ContentLibraries) -> Result<Self, String> {
        self.library_files = libraries.snapshot()?.files;
        Ok(self)
    }

    pub fn with_snapshot(mut self, snapshot: &crate::content_library::LibrarySnapshot) -> Self {
        self.library_files = snapshot.files.clone();
        self
    }

    pub fn library_bytes(&self, path: &str) -> Option<&'static [u8]> {
        match self.library_files.get(path)?.data { crate::content_library::LibraryFileData::Embedded(bytes) => bytes, _ => None }
    }

    /// Construct from a fully-built [`AmbitionAssetCatalog`] + the
    /// active profile. Prefer [`build_platformer2d_asset_catalog`] from
    /// production code; this is the seam for unit tests that author
    /// a partial manifest.
    pub fn new(catalog: AmbitionAssetCatalog, profile: AssetProfile) -> Self {
        Self {
            catalog,
            profile,
            exe_bundle: crate::exe_bundle::ExeBundle::of_running_exe(),
            library_files: Default::default(),
        }
    }

    /// The same catalog with `bundle` as the asset tree of the program, or
    /// with none. [`Self::new`] reads it from the running program; this is
    /// the seam for a test, which cannot be a packaged program.
    pub fn with_exe_bundle(mut self, bundle: Option<&'static crate::exe_bundle::ExeBundle>) -> Self {
        self.exe_bundle = bundle;
        self
    }

    /// The asset tree inside the running program, when it carries one.
    pub fn exe_bundle(&self) -> Option<&'static crate::exe_bundle::ExeBundle> {
        self.exe_bundle
    }

    pub fn catalog(&self) -> &AmbitionAssetCatalog {
        &self.catalog
    }

    pub fn profile(&self) -> AssetProfile {
        self.profile
    }

    pub fn path_for(&self, id: &AssetId) -> Option<String> {
        self.catalog.path_for(id, self.profile)
    }

    pub fn resolve(&self, id: &AssetId) -> Result<ResolvedAsset, AssetResolutionError> {
        self.catalog.resolve(id, self.profile)
    }

    /// Local filesystem path the LDtk hot-reload watcher should poll,
    /// when both the active profile and the resolved location support
    /// it. `None` everywhere else (bundled / web / no-assets).
    pub fn hot_reload_local_path(&self, id: &AssetId) -> Option<PathBuf> {
        let resolved = self.resolve(id).ok()?;
        if !resolved.supports_hot_reload() {
            return None;
        }
        resolved.location.as_local_path().map(|p| p.to_path_buf())
    }

    /// Resolve `id` and apply the per-profile load gate in one call.
    ///
    /// Returns `Some(path)` when the loader should hand the path to
    /// Bevy's `AssetServer::load`; `None` when the loader should fall
    /// back (colored rectangle, silent SFX, Bevy default font, etc.).
    ///
    /// This is the only function loaders need to call — it combines:
    /// - `path_for(id)` (resolver),
    /// - the per-profile "is this asset actually available?" gate
    ///   ([`Self::should_attempt_resolved_load`]).
    ///
    /// Consumers that need the local on-disk path (the SFX bank byte
    /// loader, the LDtk hot-reload watcher) go through
    /// [`Self::resolve_local_file_path`] / [`Self::hot_reload_local_path`].
    pub fn try_path_for_load(&self, id: &AssetId) -> Option<String> {
        let resolved = self.resolve(id).ok()?;
        let path = resolved.bevy_asset_path()?;
        if self.should_attempt_resolved_load(&resolved, &path) {
            Some(path)
        } else {
            None
        }
    }

    /// Apply the active profile to an image path supplied by selected metadata.
    pub fn try_image_path_for_load(&self, path: &str) -> Option<String> {
        self.try_library_path_for_load(path, crate::AssetKind::Image)
    }

    /// Apply the active profile to a library file's path, of any kind: an
    /// image, or a data file published beside it.
    pub fn try_library_path_for_load(&self, path: &str, kind: crate::AssetKind) -> Option<String> {
        // Resolve a selected library alias before the platform checks its bytes.
        let path = if is_source_qualified(path) { path } else {
            self.library_files.get(path).map_or(path, |file| file.asset_path())
        };
        let id = AssetId::new(path);
        let mut entry = crate::AssetEntry::new(id.clone(), kind, path);
        if self.library_bytes(path).is_some() {
            entry = entry.with_location(AssetSourceProfile::EmbeddedBinary,
                crate::AssetLocation::BevyPath(path.to_owned()));
        }
        let mut manifest = AssetManifest::new();
        manifest.insert(entry);
        let resolved = crate::resolve(&manifest, &id, self.profile).ok()?;
        let path = resolved.bevy_asset_path()?;
        self.should_attempt_resolved_load(&resolved, &path).then_some(path)
    }

    /// Resolve a scaled visual variant first, then silently fall back to the
    /// canonical full-resolution asset id. This is the runtime quality-profile
    /// seam for optional images and spritesheets.
    pub fn try_quality_path_for_load(
        &self,
        id: &AssetId,
        scale_asset_id_suffix: Option<&str>,
        prefer_scaled_variant: bool,
    ) -> Option<String> {
        if prefer_scaled_variant {
            if let Some(variant_id) = scaled_asset_id(id, scale_asset_id_suffix) {
                if let Some(path) = self.try_path_for_load(&variant_id) {
                    return Some(path);
                }
            }
        }
        self.try_path_for_load(id)
    }

    /// Per-profile load gate keyed on a fully-resolved entry.
    ///
    /// - Desktop (DevLoose / Installed / SteamDeck): pre-check the host
    ///   filesystem via the candidate-roots walker
    ///   ([`desktop_candidate_roots`]) so missing optional art falls back
    ///   to colored rectangles / Bevy's default font before Bevy logs a
    ///   load failure. Required assets always attempt the load so the
    ///   `MissingAssetPolicy::Error` path can surface a useful error.
    /// - Android bundle: ask the APK (`android_bundle_holds`), as desktop
    ///   asks the disk. An optional image with no file is then a placeholder
    ///   and not a failed load, and a failed load refuses the room that waits
    ///   on it.
    /// - iOS bundle: trust the packager; let Bevy's platform `AssetReader`
    ///   try the load.
    /// - Web / BundledStatic: attempt the load when the entry has an
    ///   authored embedded candidate (the bytes are packaged via
    ///   `embedded_asset!`); skip otherwise to preserve colored-rectangle
    ///   fallback.
    /// - WebHttp: attempt only when the entry has an authored
    ///   `HttpRemote` candidate. Optional images today have none, so they
    ///   fall back to placeholders.
    /// - IpfsGatewayPlaceholder: attempt when an authored `IpfsGateway`
    ///   candidate is present.
    /// - NoAssets / Headless: never attempt (catalog already returned
    ///   None for `path_for`; this is exhaustive-match insurance).
    pub fn should_attempt_resolved_load(&self, resolved: &ResolvedAsset, path: &str) -> bool {
        if path.starts_with("content://") && !resolved.missing_policy.is_required() {
            let Some(file) = self.library_files.get(path) else { return false; };
            let package_path = file.package_path();
            return match self.profile {
                AssetProfile::NoAssets | AssetProfile::Headless => false,
                AssetProfile::DesktopDevLoose | AssetProfile::DesktopInstalled
                | AssetProfile::SteamDeckInstalled => match self.exe_bundle {
                    Some(bundle) => bundle.contains(&package_path),
                    None => self.resolve_local_file_path(path).is_some_and(|path| path.is_file())
                        || self.library_bytes(path).is_some(),
                },
                AssetProfile::AndroidBundle => self.library_bytes(path).is_some()
                    || android_bundle_holds(&package_path),
                AssetProfile::WebStatic | AssetProfile::BundledStatic
                | AssetProfile::WebHttp | AssetProfile::IpfsGatewayPlaceholder => self.library_bytes(path).is_some(),
                AssetProfile::WebServedAssets | AssetProfile::IosBundle => true,
            };
        }
        match self.profile {
            AssetProfile::DesktopDevLoose
            | AssetProfile::DesktopInstalled
            | AssetProfile::SteamDeckInstalled => {
                resolved.missing_policy.is_required()
                    // A source-qualified path belongs to a custom `AssetSource`.
                    // This pre-check walks desktop roots for `<root>/<rel>` and
                    // cannot see inside a source, so let the reader answer, as
                    // the Android/iOS arms do.
                    || is_source_qualified(path)
                    // A packaged game holds its asset tree inside its own
                    // file, and that tree is the whole answer: the walk of
                    // the disk does not run (`resolve_local_file_path`).
                    || match self.exe_bundle {
                        Some(bundle) => bundle.contains(path),
                        None => self.resolve_local_file_path(path).is_some(),
                    }
            }
            AssetProfile::AndroidBundle => {
                resolved.missing_policy.is_required()
                    || is_source_qualified(path)
                    || android_bundle_holds(path)
            }
            AssetProfile::IosBundle => true,
            AssetProfile::WebStatic | AssetProfile::BundledStatic => {
                resolved.authored_candidate
                    && matches!(
                        resolved.source_used,
                        Some(AssetSourceProfile::EmbeddedBinary)
                    )
            }
            // Attempt every resolution that gives a Bevy-pathable URL: an
            // authored `Embedded` candidate or the synthesized `BevyPath`
            // (fetched from `/assets/<path>`). The browser cannot pre-check
            // the host filesystem, so trust Bevy to fetch, as on Android/iOS.
            AssetProfile::WebServedAssets => {
                matches!(
                    resolved.source_used,
                    Some(AssetSourceProfile::EmbeddedBinary)
                        | Some(AssetSourceProfile::InstalledFilesystem)
                )
            }
            AssetProfile::WebHttp => {
                resolved.authored_candidate
                    && matches!(resolved.source_used, Some(AssetSourceProfile::HttpRemote))
            }
            AssetProfile::IpfsGatewayPlaceholder => {
                resolved.authored_candidate
                    && matches!(resolved.source_used, Some(AssetSourceProfile::IpfsGateway))
            }
            AssetProfile::NoAssets | AssetProfile::Headless => false,
        }
    }

    /// Same gate, but for required assets. Required entries with
    /// no host-filesystem precheck always attempt the load; the
    /// resolver's `Disabled` path is what consults
    /// [`MissingAssetPolicy::Error`].
    pub fn should_attempt_required_load(&self, _path: &str) -> bool {
        !matches!(
            self.profile,
            AssetProfile::NoAssets | AssetProfile::Headless
        )
    }

    /// Locate selected library files or files under the desktop asset roots.
    pub fn resolve_local_file_path(&self, rel: &str) -> Option<std::path::PathBuf> {
        if !matches!(
            self.profile,
            AssetProfile::DesktopDevLoose
                | AssetProfile::DesktopInstalled
                | AssetProfile::SteamDeckInstalled
        ) {
            return None;
        }
        // A packaged game has no asset file on the disk. Its assets are in
        // its own file, and a caller that needs bytes reads them from
        // [`Self::exe_bundle`].
        if self.exe_bundle.is_some() {
            return None;
        }
        let installed = match self.library_files.get(rel) {
            Some(file) => match &file.data {
                crate::content_library::LibraryFileData::Native(path) => return Some(path.clone()),
                crate::content_library::LibraryFileData::Embedded(Some(_)) => return None,
                // An embedded index can refer to bytes in the installed tree.
                crate::content_library::LibraryFileData::Embedded(None) => file.package_path(),
            },
            None => std::borrow::Cow::Borrowed(rel),
        };
        desktop_candidate_roots(&installed)
            .into_iter()
            .find(|p| p.exists())
    }
}

pub fn scaled_asset_id(id: &AssetId, scale_asset_id_suffix: Option<&str>) -> Option<AssetId> {
    scale_asset_id_suffix.map(|suffix| AssetId::new(format!("{}.{}", id.as_str(), suffix)))
}

/// Build the ordered candidate roots for `rel_path` on desktop / Steam
/// Deck profiles. The only candidate-roots walker in the sandbox;
/// [`Platformer2dAssetCatalog::resolve_local_file_path`] (and through it
/// `try_path_for_load`) are the sole callers.
fn desktop_candidate_roots(rel_path: &str) -> Vec<std::path::PathBuf> {
    let rel = std::path::Path::new(rel_path);
    let mut candidates = Vec::with_capacity(5);
    if let Some(root) = std::env::var_os("BEVY_ASSET_ROOT") {
        let root = std::path::PathBuf::from(root);
        candidates.push(root.join("assets").join(rel));
        candidates.push(root.join(rel));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join(rel));
        candidates.push(cwd.join(rel));
    }
    candidates
}

/// Whether the APK holds `path`: Android's `AssetManager` is asked, the one
/// Bevy's Android reader loads through, with the same path. Before the
/// activity is set there is nobody to ask, and the answer is "attempt it".
#[cfg(target_os = "android")]
fn android_bundle_holds(path: &str) -> bool {
    let Some(app) = bevy::android::ANDROID_APP.get() else {
        return true;
    };
    let Ok(name) = std::ffi::CString::new(path) else {
        return false;
    };
    app.asset_manager().open(&name).is_some()
}

/// Off Android there is no APK. The Android profile is only chosen by hand
/// there (a test), and the reader answers.
#[cfg(not(target_os = "android"))]
fn android_bundle_holds(_path: &str) -> bool {
    true
}

/// Build the full sandbox catalog: every visible-sandbox asset id +
/// the active profile. Called once during `init_sandbox_resources`.
///
/// `inputs.music_tracks` carries the already-loaded music registry rows so
/// music-track ids land in the catalog at startup; the catalog doesn't depend
/// on disk-resident files for bootstrap.
pub fn build_platformer2d_asset_catalog(
    config: &Platformer2dAssetCatalogConfig,
    image_manifest: AssetManifest,
    inputs: &Platformer2dAssetCatalogInputs,
) -> Platformer2dAssetCatalog {
    build_sandbox_catalog_with(config, image_manifest, inputs, |_| {})
}

/// [`build_platformer2d_asset_catalog`] with a content-extension hook: the app
/// assembly passes the content layer's extra manifest entries (e.g.
/// the intro sprite rows) so this machinery module names no content.
pub fn build_sandbox_catalog_with(
    config: &Platformer2dAssetCatalogConfig,
    image_manifest: AssetManifest,
    inputs: &Platformer2dAssetCatalogInputs,
    extend: impl FnOnce(&mut AssetManifest),
) -> Platformer2dAssetCatalog {
    let mut manifest = image_manifest;
    extend_with_world_entries(
        &mut manifest,
        &inputs.worlds,
        crate::exe_bundle::ExeBundle::of_running_exe().is_some(),
    );
    extend_with_character_entries(
        &mut manifest,
        &config.sprite_folder,
        &inputs.character_sprites,
        &inputs.scale_variants,
    );
    extend_with_boss_entries(
        &mut manifest,
        &config.sprite_folder,
        &inputs.boss_sprites,
        &inputs.scale_variants,
    );
    extend_with_music_entries(&mut manifest, &inputs.music_tracks);
    extend(&mut manifest);
    Platformer2dAssetCatalog::new(AmbitionAssetCatalog::new(manifest), config.asset_profile)
}

#[cfg(test)]
mod authored_path_tests {
    use super::*;

    /// The rule, stated once. A path that names its own source belongs to
    /// whoever authored it; everything else follows the folder convention.
    #[test]
    fn a_source_qualified_path_is_never_rebuilt_under_a_folder() {
        assert_eq!(
            logical_asset_path("sprites/full", "game://sprites/full/mine.png"),
            "game://sprites/full/mine.png",
            "the folder convention was applied to a path that already named its \
             own source — this produced `sprites/full/game://sprites/full/mine.png`, a path \
             to nothing, in three separate seams before it had a name"
        );
        assert_eq!(
            logical_asset_path("sprites/full", "engine_art.png"),
            "sprites/full/engine_art.png",
            "an ordinary filename still follows the convention, or every engine \
             asset breaks"
        );
    }

    /// Quality siblings keep the declared source and library.
    #[test]
    fn quality_siblings_keep_the_source_and_library() {
        assert_eq!(
            scaled_logical_asset_path("sprites", "half", "game://sprites/full/mine.png").as_deref(),
            Some("game://sprites/half/mine.png")
        );
        assert_eq!(scaled_logical_asset_path("sprites", "half", "content://second/sprites/full/body.png").as_deref(),
            Some("content://second/sprites/half/body.png"));
        assert_eq!(scaled_logical_asset_path("sprites", "half", "content://second/icons/body.png"), None);
        assert_eq!(
            scaled_logical_asset_path("sprites", "half", "engine_art.png").as_deref(),
            Some("sprites/half/engine_art.png")
        );
    }

    #[test]
    fn optional_library_images_use_the_selected_inventory_and_profile() {
        use crate::content_library::{ContentLibraries, ContentLibrary, EmbeddedLibrary, EmbeddedLibraryFile};
        static LIBRARY: EmbeddedLibrary = EmbeddedLibrary {
            manifest: r#"{"schema":"ambition.content_library.v1","id":"own","version":"1","asset_roots":{"generated":"runtime"}}"#,
            catalog: r#"{"entries":{}}"#,
            files: &[
                EmbeddedLibraryFile { path: "sprites/full/body.png", address: "sprites/full/body.png", png_digest: None, bytes: Some(b"embedded") },
                EmbeddedLibraryFile { path: "sprites/full/served.png", address: "sprites/full/served.png", png_digest: None, bytes: None },
            ],
        };
        let mut libraries = ContentLibraries::default();
        libraries.insert(ContentLibrary::from_embedded(&LIBRARY).unwrap()).unwrap();
        for profile in [AssetProfile::DesktopDevLoose, AssetProfile::WebStatic, AssetProfile::WebServedAssets, AssetProfile::Headless] {
            let catalog = Platformer2dAssetCatalog::new(AmbitionAssetCatalog::new(Default::default()), profile)
                .with_libraries(&libraries).unwrap();
            assert_eq!(catalog.try_image_path_for_load("content://own/sprites/full/body.png").is_some(), profile != AssetProfile::Headless);
            assert!(catalog.try_image_path_for_load("content://other/sprites/full/body.png").is_none());
            assert_eq!(catalog.try_image_path_for_load("content://own/sprites/full/served.png").is_some(), profile == AssetProfile::WebServedAssets);
        }
    }

    /// Every family that joins a folder to an authored filename is exercised
    /// with a source-qualified path, and the manifest must carry it verbatim.
    /// A new family that re-implements the join fails this test.
    #[test]
    fn every_manifest_family_carries_a_consumers_own_path_verbatim() {
        const OWN: &str = "game://sprites/full/consumer_owned.png";
        let scale_variants = [AssetScaleVariant {
            asset_id_suffix: "0_5x",
            sprite_tier: "half",
            parallax_subdir: "parallax_0_5x",
        }];

        let mut manifest = AssetManifest::default();
        builders::extend_with_character_entries(
            &mut manifest,
            "sprites",
            &[CharacterSpriteCatalogRow {
                name: "consumer_hero".into(),
                filename: OWN.into(),
                qualified: Some(OWN.into()),
            }],
            &scale_variants,
        );
        builders::extend_with_boss_entries(
            &mut manifest,
            "sprites",
            &[BossSpriteCatalogRow {
                name: "consumer_boss".into(),
                filename: OWN.into(),
            }],
            &scale_variants,
        );

        // Audio joins no folder: a music row carries `asset_path` verbatim.
        // Assert it anyway, so this fails if a folder convention is added.
        builders::extend_with_music_entries(
            &mut manifest,
            &[MusicCatalogRow {
                id: "consumer_theme".into(),
                asset_path: OWN.into(),
            }],
        );

        for (family, id) in [
            ("character", ids::character_sprite("consumer_hero")),
            ("boss", ids::boss_sprite("consumer_boss")),
            ("music", ids::music_track("consumer_theme")),
        ] {
            let entry = manifest
                .get(&id)
                .unwrap_or_else(|| panic!("{family} entry is in the manifest"));
            assert_eq!(
                entry.logical_path, OWN,
                "the {family} manifest row mangled a consumer's own path — it \
                 reads `{}`, and the asset it names does not exist",
                entry.logical_path
            );
            let variant = manifest.get(&scaled_asset_id(&id, Some("0_5x")).unwrap());
            if family == "music" { assert!(variant.is_none()); }
            else { assert_eq!(variant.unwrap().logical_path, "game://sprites/half/consumer_owned.png"); }

        }
    }
}

/// A program that carries its asset tree reads no asset from the disk.
///
/// The packager checks the same rule on the real file: it runs the Linux
/// program under strace and refuses it for one open outside itself. These
/// arms hold the rule where a change to the catalog shows it first.
#[cfg(test)]
mod packaged_program_tests {
    use super::*;
    use crate::exe_bundle::{write_bundle, ExeBundle};
    use crate::{AssetEntry, AssetKind};

    /// A tracked file of the engine tree: on the disk of each checkout.
    const ON_THE_DISK: &str = "Cargo.toml";
    /// A path no checkout has.
    const IN_THE_BUNDLE: &str = "sprites/full/only_the_packaged_program_has_this.png";

    fn bundle_with(files: &[(&str, &[u8])]) -> &'static ExeBundle {
        let dir = tempfile::tempdir().expect("a temp dir");
        let exe = dir.path().join("game");
        write_bundle(b"program", files, &exe).expect("the bundle is written");
        let bundle = ExeBundle::open(&exe).expect("the file is read").expect("the file carries a bundle");
        // The catalog holds the bundle of the running program, which lives as
        // long as the program. The index is in memory, so these arms do not
        // read the file again.
        Box::leak(Box::new(bundle))
    }

    fn catalog() -> Platformer2dAssetCatalog {
        let mut manifest = AssetManifest::new();
        manifest.insert(AssetEntry::new("test.on_the_disk", AssetKind::RonData, ON_THE_DISK));
        manifest.insert(AssetEntry::new("test.in_the_bundle", AssetKind::Image, IN_THE_BUNDLE));
        // A smaller quality tier of the bundle's file. The packager leaves
        // the tiers out, and the checkout that built the program has them.
        manifest.insert(AssetEntry::new("test.in_the_bundle.0_5x", AssetKind::RonData, ON_THE_DISK));
        Platformer2dAssetCatalog::new(AmbitionAssetCatalog::new(manifest), AssetProfile::DesktopDevLoose)
    }

    #[test]
    fn a_development_build_finds_its_assets_on_the_disk() {
        let catalog = catalog().with_exe_bundle(None);
        assert_eq!(
            catalog.try_path_for_load(&AssetId::new("test.on_the_disk")).as_deref(),
            Some(ON_THE_DISK),
            "the control: this file is in the checkout, and the arms below \
             prove nothing if a development build does not find it"
        );
        assert!(catalog.resolve_local_file_path(ON_THE_DISK).is_some());
        assert_eq!(catalog.try_path_for_load(&AssetId::new("test.in_the_bundle")), None);
    }

    #[test]
    fn a_packaged_program_loads_what_its_bundle_holds() {
        let catalog = catalog().with_exe_bundle(Some(bundle_with(&[(IN_THE_BUNDLE, b"png")])));
        assert_eq!(
            catalog.try_path_for_load(&AssetId::new("test.in_the_bundle")).as_deref(),
            Some(IN_THE_BUNDLE)
        );
    }

    #[test]
    fn a_packaged_program_does_not_find_a_file_of_the_checkout() {
        let catalog = catalog().with_exe_bundle(Some(bundle_with(&[(IN_THE_BUNDLE, b"png")])));
        assert_eq!(
            catalog.try_path_for_load(&AssetId::new("test.on_the_disk")),
            None,
            "the file is on the disk of the machine that built the program, \
             and the player does not have that disk"
        );
        assert_eq!(catalog.resolve_local_file_path(ON_THE_DISK), None);
    }

    /// The packager leaves the smaller quality tiers out. A player who
    /// selects a lower quality must get the full-resolution file. On the
    /// machine that built the program the tier file is in the checkout: if
    /// the catalog finds it there, it hands the loader a path the bundle
    /// does not hold, and the sprite does not draw.
    #[test]
    fn an_absent_tier_falls_back_to_the_full_resolution_file() {
        let id = AssetId::new("test.in_the_bundle");
        let packaged = catalog().with_exe_bundle(Some(bundle_with(&[(IN_THE_BUNDLE, b"png")])));
        assert_eq!(
            packaged.try_quality_path_for_load(&id, Some("0_5x"), true).as_deref(),
            Some(IN_THE_BUNDLE)
        );
        let with_the_tier = catalog().with_exe_bundle(Some(bundle_with(&[
            (IN_THE_BUNDLE, b"png"),
            (ON_THE_DISK, b"the tier"),
        ])));
        assert_eq!(
            with_the_tier.try_quality_path_for_load(&id, Some("0_5x"), true).as_deref(),
            Some(ON_THE_DISK),
            "a bundle that holds the tier serves the tier"
        );
    }

    fn world_location(row: WorldCatalogRow, program_carries_assets: bool) -> ResolvedAsset {
        let id = row.id.clone();
        let mut manifest = AssetManifest::new();
        extend_with_world_entries(&mut manifest, &[row], program_carries_assets);
        AmbitionAssetCatalog::new(manifest)
            .resolve(&id, AssetProfile::DesktopDevLoose)
            .expect("the world resolves")
    }

    fn world_row(embedded_bevy_path: Option<&'static str>) -> WorldCatalogRow {
        WorldCatalogRow {
            id: AssetId::new("world.test"),
            asset_path: "game://worlds/test.ldtk".to_string(),
            required: true,
            loose_path: Some(PathBuf::from("/the/build/machine/worlds/test.ldtk")),
            embedded_bevy_path,
        }
    }

    #[test]
    fn a_development_build_reads_its_world_from_the_checkout() {
        let resolved = world_location(world_row(Some("game/worlds/test.ldtk")), false);
        assert_eq!(
            resolved.location.as_local_path(),
            Some(std::path::Path::new("/the/build/machine/worlds/test.ldtk"))
        );
    }

    #[test]
    fn a_packaged_program_reads_its_embedded_world_and_not_the_checkout() {
        let resolved = world_location(world_row(Some("game/worlds/test.ldtk")), true);
        assert_eq!(resolved.location.as_local_path(), None);
        assert_eq!(resolved.source_used, Some(AssetSourceProfile::EmbeddedBinary));
    }

    /// With no embedded copy the loose path is the only candidate. To drop
    /// it would make the world resolve to nothing with no message; kept, the
    /// loader says which file it did not find.
    #[test]
    fn a_world_with_no_embedded_copy_keeps_its_loose_path() {
        let resolved = world_location(world_row(None), true);
        assert!(resolved.location.as_local_path().is_some());
    }
}
