//! Explicit content libraries and their immutable runtime file selections.

use std::{collections::BTreeMap, path::{Component, Path, PathBuf}};
use serde::{Deserialize, Serialize};

use crate::art_publication::Selection;

pub const SCHEMA: &str = "ambition.content_library.v1";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryManifest {
    pub schema: String,
    pub id: String,
    pub version: String,
    pub asset_roots: BTreeMap<String, String>,
    #[serde(default)]
    pub provenance: Option<String>,
    #[serde(default)]
    pub catalog: Option<String>,
    #[serde(default)]
    pub embedded: Vec<String>,
    #[serde(default)]
    pub publication: Option<String>,
    #[serde(default)]
    pub producers: BTreeMap<String, serde_json::Value>,
    /// A distribution can omit generated products outside its selection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    /// This library gives defaults: where another selected library declares
    /// the same asset role, the other one has it.
    #[serde(default)]
    pub yields: bool,
    /// The command that makes the generated content of this library.
    #[serde(default)]
    pub make: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ContentLibrary {
    pub manifest: LibraryManifest,
    pub root: PathBuf,
    pub catalog: crate::AssetManifest,
    embedded: Option<&'static [EmbeddedLibraryFile]>,
    publication_profile: Option<String>,
}

pub struct EmbeddedLibrary {
    pub manifest: &'static str,
    pub catalog: &'static str,
    pub files: &'static [EmbeddedLibraryFile],
}

#[derive(Debug, PartialEq)]
pub struct EmbeddedLibraryFile {
    /// The logical name of this file below its library.
    pub path: &'static str,
    /// The file's address below its library.
    pub address: &'static str,
    pub png_digest: Option<&'static str>,
    pub bytes: Option<&'static [u8]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryFileData {
    Native(PathBuf),
    Embedded(Option<&'static [u8]>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryFile {
    pub library: String,
    pub logical: String,
    pub data: LibraryFileData,
    pub generation: Option<String>,
    /// The digest recorded by the accepted publication.
    pub sha256: Option<String>,
    address: String,
}

impl LibraryFile {
    /// The address that keeps this file's admitted bytes.
    pub fn asset_path(&self) -> &str { &self.address }

    pub fn png_payload_digest(&self) -> Option<&str> {
        self.sha256.as_deref().filter(|digest| {
            self.logical.ends_with(".png") && digest.len() == 64
                && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
    }

    /// The stored file within an installed asset tree.
    pub fn package_path(&self) -> std::borrow::Cow<'_, str> {
        match self.png_payload_digest() {
            Some(digest) => format!("__libraries/{}/__art/objects/{digest}.png", self.library).into(),
            None => package_path(self.asset_path()),
        }
    }

    pub fn read(&self) -> Result<Vec<u8>, String> {
        match &self.data {
            LibraryFileData::Native(path) => std::fs::read(path).map_err(|error| format!("{}: {error}", path.display())),
            LibraryFileData::Embedded(Some(bytes)) => Ok(bytes.to_vec()),
            LibraryFileData::Embedded(None) => Err(format!("Asset requires the platform reader: content://{}/{}", self.library, self.logical)),
        }
    }

    pub fn native_path(&self) -> Option<&Path> {
        match &self.data { LibraryFileData::Native(path) => Some(path), _ => None }
    }
}

/// The libraries one composition selected. An empty set is valid.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "bevy", derive(bevy::prelude::Resource))]
pub struct ContentLibraries {
    libraries: BTreeMap<String, ContentLibrary>,
}

/// The files admitted together from one set of library publications.
#[derive(Clone, Debug, Default)]
pub struct LibrarySnapshot {
    pub libraries: ContentLibraries,
    pub files: std::sync::Arc<BTreeMap<String, LibraryFile>>,
}

impl LibrarySnapshot {
    /// Point each catalog entry this snapshot supplies at its library file.
    pub fn bind_catalog(&self, catalog: &mut crate::AssetManifest) {
        let files = self.files.as_ref();
        let replacements = catalog.iter().map(|(_, entry)| {
            let mut entry = entry.clone();
            let file = files.get(&entry.logical_path);
            if let Some(file) = file {
                entry.logical_path = format!("content://{}/{}", file.library, file.logical);
                if matches!(file.data, LibraryFileData::Embedded(Some(_))) {
                    let path = entry.logical_path.clone();
                    entry = entry.with_location(crate::AssetSourceProfile::EmbeddedBinary,
                        crate::AssetLocation::BevyPath(path));
                }
            }
            entry
        }).collect::<Vec<_>>();
        for entry in replacements { catalog.insert(entry); }
    }

    /// Import a default only when its identity has no selected library.
    pub fn import_native(&mut self, path: &Path) -> Result<(), String> {
        let declaration = LibraryManifest::read(path)?;
        if self.libraries.get(&declaration.id).is_none() {
            self.insert(ContentLibrary::read(path)?)?;
        }
        Ok(())
    }

    pub fn import_embedded(&mut self, embedded: &'static EmbeddedLibrary) -> Result<(), String> {
        let declaration = LibraryManifest::from_json(embedded.manifest)?;
        if self.libraries.get(&declaration.id).is_none() {
            self.insert(ContentLibrary::from_embedded(embedded)?)?;
        }
        Ok(())
    }

    /// Select a library without changing the files of existing choices.
    pub fn insert(&mut self, library: ContentLibrary) -> Result<(), String> {
        let mut libraries = self.libraries.clone();
        libraries.insert(library.clone())?;
        if self.libraries.get(&library.manifest.id).is_some() { return Ok(()); }
        let files = library.files()?;
        let mut selected = ContentLibraries::default();
        selected.insert(library)?;
        self.merge(&Self { libraries: selected, files: std::sync::Arc::new(index_files(files.into_values())) })
    }

    /// Keep library choices. For shared choices, use the incoming selected files.
    pub fn merge(&mut self, incoming: &Self) -> Result<(), String> {
        // Nothing to join: the index of every file is made already.
        if self.libraries.iter().next().is_none() && self.files.is_empty() {
            *self = incoming.clone();
            return Ok(());
        }
        let mut libraries = self.libraries.clone();
        for library in incoming.libraries.iter() {
            libraries.insert(library.clone())?;
        }
        let members = self.files.iter().filter(|(key, file)| {
            incoming.libraries.get(&file.library).is_none()
                && **key == format!("content://{}/{}", file.library, file.logical)
        }).map(|(_, file)| file.clone()).chain(incoming.files.iter().filter(|(key, file)| {
            **key == format!("content://{}/{}", file.library, file.logical)
        }).map(|(_, file)| file.clone()));
        let files = std::sync::Arc::new(index_files(members));
        self.libraries = libraries;
        self.files = files;
        Ok(())
    }
}

fn index_files(members: impl IntoIterator<Item = LibraryFile>) -> BTreeMap<String, LibraryFile> {
    let mut files = BTreeMap::new();
    let mut aliases = BTreeMap::new();
    let mut ambiguous = std::collections::BTreeSet::new();
    for file in members {
        files.insert(format!("content://{}/{}", file.library, file.logical), file.clone());
        files.insert(file.asset_path().to_owned(), file.clone());
        if aliases.insert(file.logical.clone(), file.clone()).is_some() {
            ambiguous.insert(file.logical.clone());
        }
    }
    files.extend(aliases.into_iter().filter(|(logical, _)| !ambiguous.contains(logical)));
    files
}

fn relative(value: &str) -> bool {
    !value.is_empty() && !value.contains('\\') && Path::new(value).components()
        .all(|part| matches!(part, Component::Normal(_)))
}

fn validate(manifest: &LibraryManifest) -> Result<(), String> {
    if manifest.schema != SCHEMA || manifest.id.is_empty()
            || !manifest.id.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
            || manifest.version.is_empty()
            || manifest.asset_roots.values().any(|root| !relative(root))
            || manifest.provenance.as_ref().is_some_and(|root| !relative(root))
            || manifest.catalog.as_ref().is_some_and(|path| !relative(path))
            || manifest.embedded.iter().any(|path| !relative(path))
            || manifest.publication.as_ref().is_some_and(|root| !relative(root)) {
            return Err(format!("Invalid content library: {}", manifest.id));
        }
    Ok(())
}

impl LibraryManifest {
    /// Parse and validate a library declaration without reading its products.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let manifest = serde_json::from_str(text).map_err(|error| error.to_string())?;
        validate(&manifest)?;
        Ok(manifest)
    }

    /// Read a declaration without loading its catalog or selected files.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Self::from_json(&text).map_err(|error| format!("{}: {error}", path.display()))
    }
}

impl ContentLibrary {
    /// The same choice: one declaration, read from one root.
    pub fn same_choice(&self, other: &Self) -> bool {
        self.root == other.root && self.manifest == other.manifest
            && self.catalog == other.catalog && self.embedded == other.embedded
            && self.publication_profile == other.publication_profile
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Self, String> {
        Self::read_for_profile(path, None)
    }

    pub fn read_for_profile(path: impl AsRef<Path>, profile: Option<&str>) -> Result<Self, String> {
        let path = path.as_ref();
        let manifest = LibraryManifest::read(path)?;
        let root = path.parent().unwrap_or(Path::new(".")).canonicalize()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let catalog = match &manifest.catalog {
            Some(path) => serde_json::from_str(&std::fs::read_to_string(root.join(path))
                .map_err(|error| format!("{}: {error}", root.join(path).display()))?)
                .map_err(|error| format!("{}: {error}", root.join(path).display()))?,
            None => crate::AssetManifest::default(),
        };
        let library = Self { manifest, root, catalog, embedded: None, publication_profile: profile.map(str::to_owned) };
        library.warn_once_if_ungenerated();
        Ok(library)
    }

    pub fn from_embedded(library: &'static EmbeddedLibrary) -> Result<Self, String> {
        let manifest = LibraryManifest::from_json(library.manifest)?;
        let catalog = serde_json::from_str(library.catalog).map_err(|error| error.to_string())?;
        let mut paths = std::collections::BTreeSet::new();
        for file in library.files {
            if !relative(file.path) || !paths.insert(file.path) {
                return Err(format!("Invalid or duplicate embedded library path: {}", file.path));
            }
        }
        Ok(Self { manifest, root: PathBuf::new(), catalog, embedded: Some(library.files), publication_profile: None })
    }

    pub fn is_embedded(&self) -> bool { self.embedded.is_some() }

    pub fn publication_root(&self) -> Option<PathBuf> {
        self.manifest.publication.as_ref().map(|path| self.root.join(path))
    }

    /// The accepted publication. A library with a store that published
    /// nothing has an empty selection, not an error.
    pub fn selection(&self) -> Result<Option<Selection>, String> {
        if self.embedded.is_some() { return Ok(None); }
        self.publication_root().map(|root| Selection::read(&root)).transpose()
    }

    /// The producer family that makes `logical`, when a producer declares it
    /// in its `roots` or as its `registry`. A file that no producer makes is
    /// authored.
    pub fn producer_of(&self, logical: &str) -> Option<&str> {
        self.manifest.producers.iter().find(|(_, config)| declared_roots(config)
            .any(|root| logical == root || logical.starts_with(&format!("{root}/"))))
            .map(|(family, _)| family.as_str())
    }

    /// The producer families that have no product in this library: no
    /// accepted publication unit, and no loose copy of each declared root
    /// under a generated asset root. An embedded library has all its products.
    ///
    /// `python3 scripts/content_status.py` gives the same answer, and more
    /// detail, without a game build.
    pub fn missing_families(&self) -> Vec<String> {
        if self.embedded.is_some() { return Vec::new(); }
        let selection = self.selection().ok().flatten();
        let generated: Vec<PathBuf> = self.manifest.asset_roots.iter()
            .filter(|(role, _)| role.as_str() != "authored")
            .map(|(_, root)| self.root.join(root)).collect();
        self.manifest.producers.iter().filter(|(family, config)| {
            let published = selection.as_ref().is_some_and(|selection| selection.bundles.keys()
                .any(|unit| publishes(family, unit)));
            let mut roots = declared_roots(config).peekable();
            let loose = roots.peek().is_some()
                && roots.all(|root| generated.iter().any(|base| base.join(root).exists()));
            !published && !loose
        }).map(|(family, _)| family.clone()).collect()
    }

    /// Tell the operator ONE time per process that generated content is
    /// absent. The game continues without it.
    fn warn_once_if_ungenerated(&self) {
        static WARNED: std::sync::Mutex<std::collections::BTreeSet<PathBuf>> =
            std::sync::Mutex::new(std::collections::BTreeSet::new());
        let Ok(mut warned) = WARNED.lock() else { return };
        if warned.contains(&self.root) { return; }
        warned.insert(self.root.clone());
        let missing = self.missing_families();
        if missing.is_empty() { return; }
        if let Some(make) = &self.manifest.make {
            eprintln!("WARNING: content library `{}` has no {} yet, so the game shows plain shapes. Make them: {make}",
                self.manifest.id, missing.join(", "));
            return;
        }
        let store = self.publication_root().map(|root| root.join("published.json"));
        let store = match store {
            Some(path) if path.is_file() => format!("{} (partial)", path.display()),
            Some(path) => format!("{} (absent)", path.display()),
            None => "none declared".to_owned(),
        };
        eprintln!(
            "WARNING: content library `{}` has {} generated famil{} missing ({}).\n  \
             The game runs without them: art shows as placeholders, and missing audio is silent.\n  \
             store: {store}\n  \
             query: python3 scripts/content_status.py\n  \
             make:  scripts/setup/generated_content.sh",
            self.manifest.id, missing.len(), if missing.len() == 1 { "y" } else { "ies" },
            missing.join(", "));
    }

    /// Published products own their declared roots. Loose copies have no authority.
    pub fn files(&self) -> Result<BTreeMap<String, LibraryFile>, String> {
        if let Some(files) = self.embedded {
            return Ok(files.iter().map(|file| (file.path.to_string(), LibraryFile {
                library: self.manifest.id.clone(), logical: file.path.to_string(),
                data: LibraryFileData::Embedded(file.bytes), generation: None,
                sha256: file.png_digest.map(str::to_owned),
                address: format!("content://{}/{}", self.manifest.id, file.address),
            })).collect());
        }
        let selected = self.selection()?;
        let mut files = self.loose_files(selected.as_ref())?;
        if let Some(selected) = selected {
            let profile_prefix = self.publication_profile.as_ref().map(|name| format!("profiles/{name}/"));
            for (logical, mut physical) in selected.entries() {
                if logical.starts_with("profiles/") { continue; }
                if files.contains_key(logical) { return Err(format!("Authored asset {logical:?} collides with its published product")); }
                let mut member = &selected.files[logical];
                if let Some(variant) = profile_prefix.as_ref()
                    .and_then(|prefix| selected.files.get(&format!("{prefix}{logical}")))
                {
                    member = variant;
                    physical = self.publication_root().expect("selected publication").join(&member.path);
                }
                files.insert(logical.to_owned(), LibraryFile { library: self.manifest.id.clone(),
                    logical: logical.to_owned(), data: LibraryFileData::Native(physical), generation: selected.generation.clone(),
                    sha256: Some(member.sha256.clone()),
                    address: format!("content://{}/__art/{}", self.manifest.id, member.path) });
            }
        }
        Ok(files)
    }
    /// Loose files outside the products owned by `selected`.
    pub fn loose_files(&self, selected: Option<&Selection>) -> Result<BTreeMap<String, LibraryFile>, String> {
        if self.is_embedded() { return Ok(BTreeMap::new()); }
        let mut files = BTreeMap::new();
        for (role, relative) in &self.manifest.asset_roots {
            let root = self.root.join(relative);
            if !root.is_dir() { continue; }
            for (logical, physical) in regular_files(&root, if role == "authored" { None } else { selected })? {
                if role != "authored" && selected.is_some_and(|selection| selection.manages(Path::new(&logical))) {
                    continue;
                }
                let file = LibraryFile { library: self.manifest.id.clone(), logical: logical.clone(),
                    data: LibraryFileData::Native(physical), generation: None, sha256: None,
                    address: format!("content://{}/{logical}", self.manifest.id) };
                if let Some(previous) = files.insert(logical.clone(), file) {
                    return Err(format!("Library `{}` declares `{logical}` twice: {:?} and {:?}",
                        self.manifest.id, previous.native_path(), files[&logical].native_path()));
                }
            }
        }
        Ok(files)
    }

}

impl ContentLibraries {
    pub fn snapshot(&self) -> Result<LibrarySnapshot, String> {
        Ok(LibrarySnapshot { libraries: self.clone(), files: std::sync::Arc::new(self.files()?) })
    }

    pub fn insert(&mut self, library: ContentLibrary) -> Result<(), String> {
        if let Some(previous) = self.libraries.get(&library.manifest.id) {
            if previous.same_choice(&library) {
                return Ok(());
            }
            return Err(format!("Library `{}` has two selections: {} and {}", library.manifest.id,
                previous.root.display(), library.root.display()));
        }
        self.libraries.insert(library.manifest.id.clone(), library);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &ContentLibrary> { self.libraries.values() }

    pub fn get(&self, id: &str) -> Option<&ContentLibrary> { self.libraries.get(id) }

    pub fn asset_manifest(&self) -> Result<crate::AssetManifest, String> {
        let mut catalog = crate::AssetManifest::default();
        let mut owners: BTreeMap<_, &LibraryManifest> = BTreeMap::new();
        for library in self.iter() {
            for (id, entry) in library.catalog.iter() {
                match owners.get(id) {
                    Some(previous) if previous.yields == library.manifest.yields => {
                        return Err(format!("Asset role `{id}` is declared by `{}` and `{}`", previous.id, library.manifest.id));
                    }
                    Some(_) if library.manifest.yields => continue,
                    _ => { owners.insert(id.clone(), &library.manifest); }
                }
                let mut entry = entry.clone();
                if !entry.logical_path.contains("://") {
                    entry.logical_path = format!("content://{}/{}", library.manifest.id, entry.logical_path);
                }
                catalog.insert(entry);
            }
        }
        Ok(catalog)
    }

    pub fn bind_catalog(&self, catalog: &mut crate::AssetManifest) -> Result<(), String> {
        self.snapshot()?.bind_catalog(catalog);
        Ok(())
    }

    /// The same selection: the same libraries, read from the same roots.
    pub fn same_selection(&self, other: &Self) -> bool {
        self.libraries.len() == other.libraries.len()
            && self.libraries.iter().zip(&other.libraries)
                .all(|((id, mine), (other_id, theirs))| id == other_id && mine.same_choice(theirs))
    }

    /// Resolve qualified identities. Unqualified references must have one owner.
    pub fn files(&self) -> Result<BTreeMap<String, LibraryFile>, String> {
        let mut members = Vec::new();
        for library in self.iter() {
            members.extend(library.files()?.into_values());
        }
        Ok(index_files(members))
    }

    pub fn resolve(&self, name: &str) -> Result<LibraryFile, String> {
        let files = self.files()?;
        if let Some(file) = files.get(name) { return Ok(file.clone()); }
        let owners: Vec<_> = files.values().filter(|file| file.logical == name)
            .map(|file| file.library.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        if owners.len() > 1 {
            Err(format!("Unqualified asset `{name}` has multiple owners: {}. Use an explicit library source.", owners.join(", ")))
        } else { Err(format!("No selected library supplies `{name}`")) }
    }
}

/// The logical roots a producer declares: its `roots` and its `registry`.
fn declared_roots(config: &serde_json::Value) -> impl Iterator<Item = &str> {
    config.get("roots").and_then(serde_json::Value::as_array).into_iter().flatten()
        .chain(config.get("registry"))
        .filter_map(serde_json::Value::as_str)
}

/// True when the publication unit `unit` is a product of `family`. The sprite
/// renderer publishes the `sprites` family as `target:`, `atlas:` and
/// `wardrobe:` units, and one scene, skin or sky part of `backgrounds` as
/// `theme:`, `skin:` or `sky:`.
fn publishes(family: &str, unit: &str) -> bool {
    let producer = format!("producer:{family}");
    unit == producer || unit.starts_with(&format!("{producer}:"))
        || (family == "backgrounds" && (unit.starts_with("theme:") || unit.starts_with("skin:") || unit.starts_with("sky:")))
        || (family == "sprites" && (unit.starts_with("target:") || unit.starts_with("atlas:") || unit.starts_with("wardrobe:")))
}

fn regular_files(root: &Path, selected: Option<&Selection>) -> Result<Vec<(String, PathBuf)>, String> {
    fn visit(root: &Path, directory: &Path, files: &mut Vec<(String, PathBuf)>, selected: Option<&Selection>) -> Result<(), String> {
        for entry in std::fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))? {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') { continue; }
            if selected.is_some_and(|selection| selection.manages(path.strip_prefix(root).unwrap())) { continue; }
            if entry.file_type().map_err(|error| error.to_string())?.is_dir() {
                visit(root, &path, files, selected)?;
            } else if path.is_file() {
                files.push((path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), path));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    visit(root, root, &mut files, selected)?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(root: &Path, id: &str, path: &str) -> ContentLibrary {
        let root = root.join(id);
        std::fs::create_dir_all(root.join("authored")).unwrap();
        std::fs::write(root.join("authored").join(path), id).unwrap();
        std::fs::write(root.join("library.json"), serde_json::json!({
            "schema": SCHEMA, "id": id, "version": "1", "asset_roots":{"generated":"authored"}
        }).to_string()).unwrap();
        ContentLibrary::read(root.join("library.json")).unwrap()
    }

    /// The first library is taken with its index as it is. It is the index that a
    /// join makes: the second library alone gives the same names either way.
    #[test]
    fn a_first_library_has_the_names_that_a_join_gives_it() {
        let root = tempfile::tempdir().unwrap();
        let mut first = LibrarySnapshot::default();
        first.insert(library(root.path(), "first", "body.ron")).unwrap();
        let names: Vec<_> = first.files.keys().cloned().collect();
        let joined = index_files(first.files.iter()
            .filter(|(key, file)| **key == format!("content://{}/{}", file.library, file.logical))
            .map(|(_, file)| file.clone()));
        assert_eq!(names, joined.keys().cloned().collect::<Vec<_>>());
        assert!(first.libraries.get("first").is_some() && names.contains(&"body.ron".to_owned()));
        first.insert(library(root.path(), "second", "body.ron")).unwrap();
        assert!(!first.files.contains_key("body.ron"), "control: two libraries make the short name ambiguous");
    }

    #[test]
    fn independent_compositions_select_only_their_own_library_files() {
        let root = tempfile::tempdir().unwrap();
        let mut first = ContentLibraries::default();
        first.insert(library(root.path(), "first", "body.ron")).unwrap();
        let mut second = ContentLibraries::default();
        second.insert(library(root.path(), "second", "body.ron")).unwrap();
        assert_eq!(std::fs::read_to_string(first.files().unwrap()["body.ron"].native_path().unwrap()).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(second.files().unwrap()["body.ron"].native_path().unwrap()).unwrap(), "second");
        assert!(ContentLibraries::default().files().unwrap().is_empty());
        assert!(!first.files().unwrap().contains_key("content://second/body.ron"));
    }

    #[test]
    fn profile_replaces_published_music_and_keeps_other_cues() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let manifest = root.join("library.json");
        let store = root.join("publication");
        std::fs::create_dir(&store).unwrap();
        std::fs::write(&manifest, serde_json::json!({
            "schema": SCHEMA, "id": "shared", "version": "1",
            "asset_roots": {}, "publication": "publication"
        }).to_string()).unwrap();

        let mut members = serde_json::Map::new();
        for (logical, payload) in [
            ("audio/music/cue/full.ogg", "desktop"),
            ("audio/music/cue/cue.adaptive_manifest.json", "desktop description"),
            ("profiles/android/audio/music/cue/full.ogg", "android"),
            ("profiles/android/audio/music/cue/cue.adaptive_manifest.json", "android description"),
            ("audio/music/old/full.ogg", "old cue"),
        ] {
            let path = format!("bundles/cue/runtime/full/{logical}");
            let physical = store.join(&path);
            std::fs::create_dir_all(physical.parent().unwrap()).unwrap();
            std::fs::write(&physical, payload).unwrap();
            members.insert(logical.into(), serde_json::json!({
                "path": path, "sha256": "0".repeat(64), "role": "runtime", "tier": "full"
            }));
        }
        std::fs::write(store.join("published.json"), serde_json::json!({
            "schema": crate::art_publication::SCHEMA, "generation": "one", "files": members,
        }).to_string()).unwrap();

        let desktop = ContentLibrary::read(&manifest).unwrap().files().unwrap();
        let android = ContentLibrary::read_for_profile(&manifest, Some("android")).unwrap().files().unwrap();
        assert_eq!(desktop.keys().collect::<Vec<_>>(), android.keys().collect::<Vec<_>>());
        assert_eq!(android.len(), 3);
        assert_eq!(desktop["audio/music/cue/full.ogg"].read().unwrap(), b"desktop");
        assert_eq!(android["audio/music/cue/full.ogg"].read().unwrap(), b"android");
        assert_eq!(android["audio/music/cue/cue.adaptive_manifest.json"].read().unwrap(), b"android description");
        assert_eq!(android["audio/music/old/full.ogg"].read().unwrap(), b"old cue");
        assert!(android["audio/music/cue/full.ogg"].package_path().contains("/profiles/android/"));
    }

    #[test]
    fn two_libraries_cannot_silently_replace_an_unqualified_asset() {
        let root = tempfile::tempdir().unwrap();
        let mut selected = ContentLibraries::default();
        selected.insert(library(root.path(), "first", "body.ron")).unwrap();
        selected.insert(library(root.path(), "second", "body.ron")).unwrap();
        assert!(selected.resolve("content://first/body.ron").is_ok());
        assert!(selected.resolve("content://second/body.ron").is_ok());
        let error = selected.resolve("body.ron").unwrap_err();
        assert!(error.contains("first") && error.contains("second") && error.contains("body.ron"));
    }

    /// A library of defaults gives a role only where no other library has it,
    /// in each order of the names. Two that do not yield cannot share a role.
    #[test]
    fn a_role_of_a_library_that_yields_goes_to_the_other_library() {
        let root = tempfile::tempdir().unwrap();
        let with_roles = |id: &str, yields: bool, roles: &[&str]| {
            let mut library = library(root.path(), id, "body.ron");
            library.manifest.yields = yields;
            let entries: serde_json::Map<_, _> = roles.iter().map(|role| (role.to_string(), serde_json::json!({
                "id": role, "kind": "Image", "logical_path": format!("{role}.png"), "preload_group": "Zone",
                "cache_policy": "Refcounted", "missing_policy": "SilentPlaceholder",
            }))).collect();
            library.catalog = serde_json::from_value(serde_json::json!({"entries": entries})).unwrap();
            library
        };
        for game in ["a_game", "z_game"] {
            let mut selected = ContentLibraries::default();
            selected.insert(with_roles("starter", true, &["coin", "door"])).unwrap();
            selected.insert(with_roles(game, false, &["coin"])).unwrap();
            let catalog = selected.asset_manifest().unwrap();
            let path = |role: &'static str| catalog.get(&crate::AssetId::new(role)).unwrap().logical_path.clone();
            assert_eq!(path("coin"), format!("content://{game}/coin.png"));
            assert_eq!(path("door"), "content://starter/door.png");
            selected.insert(with_roles("other", false, &["coin"])).unwrap();
            assert!(selected.asset_manifest().unwrap_err().contains("coin"));
        }
    }

    /// A store that published nothing is an empty selection, not an error,
    /// and each producer family without a product is named as missing.
    #[test]
    fn an_unpublished_store_is_an_empty_selection_and_its_families_are_missing() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("authored/audio")).unwrap();
        std::fs::write(root.path().join("authored/audio/cues.ron"), "authored").unwrap();
        std::fs::write(root.path().join("library.json"), serde_json::json!({
            "schema": SCHEMA, "id": "shared", "version": "1",
            "asset_roots": {"authored": "authored", "generated": "generated"},
            "publication": "publication",
            "producers": {
                "music": {"roots": ["audio/music"], "registry": "audio/registry.ron"},
                "sprites": {"policy": "authored/sprites.yaml"},
            },
        }).to_string()).unwrap();
        let library = ContentLibrary::read(root.path().join("library.json")).expect("no store is not an error");
        let selection = library.selection().unwrap().expect("the library declares a store");
        assert!(selection.is_empty());
        assert_eq!(library.files().unwrap().keys().collect::<Vec<_>>(), ["audio/cues.ron"]);
        assert_eq!(library.missing_families(), ["music", "sprites"]);
        assert_eq!(library.producer_of("audio/registry.ron"), Some("music"));
        assert_eq!(library.producer_of("audio/music/theme.ogg"), Some("music"));
        assert_eq!(library.producer_of("audio/cues.ron"), None, "a file no producer makes is authored");

        // A loose copy of each declared root is a product.
        std::fs::create_dir_all(root.path().join("generated/audio/music")).unwrap();
        std::fs::write(root.path().join("generated/audio/registry.ron"), "generated").unwrap();
        assert_eq!(library.missing_families(), ["sprites"]);
        // An accepted publication unit is a product too.
        std::fs::create_dir_all(root.path().join("publication")).unwrap();
        std::fs::write(root.path().join("publication/published.json"), serde_json::json!({
            "schema": crate::art_publication::SCHEMA, "generation": "one", "files": {},
            "bundles": {"target:hand_saint": "key"},
        }).to_string()).unwrap();
        assert!(library.missing_families().is_empty());
    }
}

/// The package stores each library under its own identity.
pub fn package_path(path: &str) -> std::borrow::Cow<'_, str> {
    match path.strip_prefix("content://") {
        Some(path) => std::borrow::Cow::Owned(format!("__libraries/{path}")),
        None => std::borrow::Cow::Borrowed(path),
    }
}
