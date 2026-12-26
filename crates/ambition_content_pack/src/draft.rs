//! `ContentPackDraft` — the authored side, read but not yet meaningful.
//!
//! A draft is inert on purpose (the same posture `ModuleDraft` takes one layer
//! up): reading it installs nothing and proves nothing. Only [`crate::compile`]
//! turns one into a [`crate::PreparedContentPack`], and only a prepared pack is
//! allowed to reach a runtime.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::diagnostic::{CompileFailure, CompileStage, Diagnostic, DiagnosticCode};
use crate::identity::{CapabilityId, ModuleNamespace, PackId, PackVersion, SchemaId, SchemaVersion};

/// `pack.ron` — the pack's identity and its EXPLICIT source manifest.
///
/// Explicit rather than a directory glob, deliberately: a glob makes the pack's
/// contents depend on filesystem enumeration order and on whatever a tool
/// happened to leave in the tree, which is the opposite of a fingerprint that
/// means something. Adding content is one line here, and that line is also
/// where the file's schema is declared — so a content file never has to carry a
/// header, and its existing shape survives migration unchanged.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct ContentPackManifest {
    pub id: PackId,
    pub version: PackVersion,
    pub namespace: ModuleNamespace,
    /// Library manifest locations. Relative paths start at the pack root.
    #[serde(default)]
    pub libraries: Vec<String>,
    /// Capabilities this pack's content cannot work without. The schemas' own
    /// owners are added automatically; this is for the ones a schema needs but
    /// does not own.
    #[serde(default)]
    pub requires: Vec<CapabilityId>,
    pub sources: Vec<SourceDeclaration>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct SourceDeclaration {
    /// Relative to the selected library, or to the pack root.
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    pub schema: SchemaId,
    pub version: SchemaVersion,
}

/// One authored file, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    pub declared_path: String,
    /// Symlinks and `..` resolved. Two declarations reaching the same file are
    /// the same source, whatever they were spelled as.
    pub canonical_path: PathBuf,
    pub schema: SchemaId,
    pub version: SchemaVersion,
    pub text: String,
    /// A producer makes this library file, so it can be older than the
    /// sources that name what it defines.
    pub generated: bool,
}

/// The authored pack, read off disk and deduplicated. Nothing here is valid yet.
#[derive(Clone, Debug)]
pub struct ContentPackDraft {
    pub root: PathBuf,
    pub manifest: ContentPackManifest,
    pub sources: Vec<SourceFile>,
    /// Aliases collapsed during reading, kept so a prepared pack can say what
    /// it merged rather than quietly reporting fewer sources than the manifest
    /// declares.
    pub collapsed_aliases: Vec<(String, String)>,
    /// Findings from reading that do not refuse the pack: each generated
    /// library source that is absent ([`ContentPackManifest::take_ungenerated`]).
    /// [`crate::compile`] puts them on the prepared pack.
    pub warnings: Vec<Diagnostic>,
    /// Files admitted together for schema preparation.
    pub selected_libraries: Option<ambition_asset_manager::content_library::LibrarySnapshot>,
}

impl ContentPackDraft {
    /// Read `pack.ron` and every source it declares.
    ///
    /// ## Aliases and symlinks
    ///
    /// Two declarations resolving to one file is not an error by itself — a
    /// pack may legitimately reach the same catalog through a symlinked shared
    /// directory, and this repo already ships sprite trees that do exactly
    /// that. The rule:
    ///
    /// * same canonical file, same schema → deterministic dedup, first
    ///   declaration wins (it is first in a hand-written manifest, so it is
    ///   stable), and the collapse is RECORDED;
    /// * same canonical file, different schema → hard error, because
    ///   deduplication would have to pick a meaning for the file and either
    ///   choice is a guess.
    pub fn read_from_dir(root: impl AsRef<Path>) -> Result<Self, CompileFailure> {
        let root = root.as_ref().to_path_buf();
        let manifest_path = root.join("pack.ron");
        let manifest_text = std::fs::read_to_string(&manifest_path).map_err(|error| {
            CompileFailure::new(
                CompileStage::Parse,
                vec![
                    Diagnostic::error(
                        DiagnosticCode::MalformedSource,
                        CompileStage::Parse,
                        format!("cannot read {}: {error}", manifest_path.display()),
                    )
                    .fix("a content pack is a directory containing `pack.ron`"),
                ],
            )
        })?;
        let manifest: ContentPackManifest = ron::from_str(&manifest_text).map_err(|error| {
            CompileFailure::new(
                CompileStage::Parse,
                vec![
                    Diagnostic::error(
                        DiagnosticCode::MalformedSource,
                        CompileStage::Parse,
                        format!("{} is not a valid pack manifest: {error}", "pack.ron"),
                    )
                    .in_source("pack.ron"),
                ],
            )
        })?;
        Self::read_manifest(root, manifest)
    }

    /// Build a draft from in-memory sources such as embedded content, editor
    /// buffers, or test literals. These sources enter the same compiler as
    /// filesystem content. No filesystem canonicalization or alias collapsing
    /// occurs on this path.
    pub fn from_sources(
        manifest: ContentPackManifest,
        sources: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, CompileFailure> {
        let texts: BTreeMap<String, String> = sources.into_iter().collect();
        let mut diagnostics = Vec::new();
        let mut read = Vec::new();
        for declaration in &manifest.sources {
            match texts.get(&declaration.path) {
                Some(text) => read.push(SourceFile {
                    declared_path: declaration.path.clone(),
                    canonical_path: PathBuf::from(&declaration.path),
                    schema: declaration.schema.clone(),
                    version: declaration.version,
                    text: text.clone(),
                    generated: false,
                }),
                None => diagnostics.push(
                    Diagnostic::error(
                        DiagnosticCode::MalformedSource,
                        CompileStage::Parse,
                        format!(
                            "the manifest declares `{}` but no source was supplied for it",
                            declaration.path
                        ),
                    )
                    .in_source(&declaration.path)
                    .fix("embed it beside the others, or remove its line from the manifest"),
                ),
            }
        }
        if !diagnostics.is_empty() {
            return Err(CompileFailure::new(CompileStage::Parse, diagnostics));
        }
        Ok(Self {
            root: PathBuf::new(),
            manifest,
            sources: read,
            collapsed_aliases: Vec::new(),
            warnings: Vec::new(),
            selected_libraries: None,
        })
    }

    /// Parse an embedded manifest and build a draft from the supplied source
    /// texts, reporting malformed manifests through normal compiler diagnostics.
    pub fn from_manifest_ron(
        manifest_ron: &str,
        sources: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, CompileFailure> {
        Self::from_sources(ContentPackManifest::from_ron(manifest_ron)?, sources)
    }

    /// The same reading, from a manifest already in hand. Used by tests and by
    /// a future editor that holds an unsaved manifest.
    ///
    /// A generated library source that is absent does not stop the read. It
    /// becomes a warning, and the draft does not have that source.
    pub fn read_manifest(
        root: PathBuf,
        manifest: ContentPackManifest,
    ) -> Result<Self, CompileFailure> {
        let libraries = Self::read_libraries(&root, &manifest)?;
        Self::read_manifest_with_libraries(root, manifest, libraries)
    }

    /// Read sources and bind metadata from the same selected files.
    pub fn read_manifest_with_libraries(
        root: PathBuf,
        mut manifest: ContentPackManifest,
        libraries: ambition_asset_manager::content_library::LibrarySnapshot,
    ) -> Result<Self, CompileFailure> {
        let warnings = manifest.take_ungenerated_in(&libraries);
        let mut draft = Self::read_located(root, manifest, libraries, None)?;
        draft.warnings = warnings;
        Ok(draft)
    }

    /// Read local source buffers and selected library sources in one context.
    pub fn from_sources_with_libraries(
        mut manifest: ContentPackManifest,
        sources: impl IntoIterator<Item = (String, String)>,
        libraries: ambition_asset_manager::content_library::LibrarySnapshot,
    ) -> Result<Self, CompileFailure> {
        let warnings = manifest.take_ungenerated_in(&libraries);
        let mut draft = Self::read_located(PathBuf::new(), manifest, libraries, Some(sources.into_iter().collect()))?;
        draft.warnings = warnings;
        Ok(draft)
    }

    fn read_located(
        root: PathBuf,
        manifest: ContentPackManifest,
        selected_libraries: ambition_asset_manager::content_library::LibrarySnapshot,
        supplied: Option<BTreeMap<String, String>>,
    ) -> Result<Self, CompileFailure> {
        let mut diagnostics = Vec::new();
        let mut sources: Vec<SourceFile> = Vec::new();
        let mut collapsed_aliases = Vec::new();
        let mut by_canonical: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for declaration in &manifest.sources {
            let selected = declaration.library.as_ref().and_then(|library| {
                selected_libraries.files.get(&format!("content://{library}/{}", declaration.path))
            });
            let located = match &declaration.library {
                Some(library) => selected
                    .map(|file| file.native_path().map_or_else(|| PathBuf::from(file.asset_path()), Path::to_path_buf))
                    .ok_or_else(|| {
                        format!(
                            "selected library {library:?} does not supply source {:?}",
                            declaration.path
                        )
                    }),
                None => Ok(root.join(&declaration.path)),
            };
            let path = match located {
                Ok(path) => path,
                Err(error) => {
                    diagnostics.push(
                        Diagnostic::error(
                            DiagnosticCode::MalformedSource,
                            CompileStage::Parse,
                            error,
                        )
                        .in_source(&declaration.path),
                    );
                    continue;
                }
            };
            let canonical = match if selected.is_some_and(|file| file.native_path().is_none())
                || (declaration.library.is_none() && supplied.is_some()) {
                Ok(path.clone())
            } else { std::fs::canonicalize(&path) } {
                Ok(canonical) => canonical,
                Err(error) => {
                    diagnostics.push(
                        Diagnostic::error(
                            DiagnosticCode::MalformedSource,
                            CompileStage::Parse,
                            format!("declared source is not readable: {error}"),
                        )
                        .in_source(&declaration.path)
                        .fix(format!(
                            "create {}, or remove its line from pack.ron",
                            path.display()
                        )),
                    );
                    continue;
                }
            };

            if let Some(&first) = by_canonical.get(&canonical) {
                let first_source = &sources[first];
                if first_source.schema == declaration.schema {
                    collapsed_aliases
                        .push((declaration.path.clone(), first_source.declared_path.clone()));
                } else {
                    diagnostics.push(
                        Diagnostic::error(
                            DiagnosticCode::ConflictingSourceAlias,
                            CompileStage::Parse,
                            format!(
                                "`{}` and `{}` are the same file ({}) but declare different \
                                 schemas (`{}` and `{}`)",
                                declaration.path,
                                first_source.declared_path,
                                canonical.display(),
                                declaration.schema,
                                first_source.schema,
                            ),
                        )
                        .in_source(&declaration.path)
                        .fix(
                            "one file has one meaning: drop one declaration, or split the file so \
                             each schema has its own",
                        ),
                    );
                }
                continue;
            }

            let text = match if let Some(file) = selected {
                file.read().and_then(|bytes| String::from_utf8(bytes).map_err(|error| error.to_string()))
            } else if let Some(supplied) = &supplied {
                supplied.get(&declaration.path).cloned().ok_or_else(|| "no local source buffer was supplied".to_owned())
            } else {
                std::fs::read_to_string(&canonical).map_err(|error| error.to_string())
            } {
                Ok(text) => text,
                Err(error) => {
                    diagnostics.push(
                        Diagnostic::error(
                            DiagnosticCode::MalformedSource,
                            CompileStage::Parse,
                            format!("cannot read declared source: {error}"),
                        )
                        .in_source(&declaration.path),
                    );
                    continue;
                }
            };

            by_canonical.insert(canonical.clone(), sources.len());
            sources.push(SourceFile {
                declared_path: declaration.path.clone(),
                canonical_path: canonical,
                schema: declaration.schema.clone(),
                version: declaration.version,
                text,
                generated: declaration.library.as_ref()
                    .and_then(|id| selected_libraries.libraries.get(id))
                    .is_some_and(|library| library.producer_of(&declaration.path).is_some()),
            });
        }

        if diagnostics.iter().any(Diagnostic::is_error) {
            return Err(CompileFailure::new(CompileStage::Parse, diagnostics));
        }

        Ok(Self {
            root,
            manifest,
            sources,
            collapsed_aliases,
            warnings: Vec::new(),
            selected_libraries: Some(selected_libraries),
        })
    }

    fn read_libraries(
        root: &Path,
        manifest: &ContentPackManifest,
    ) -> Result<ambition_asset_manager::content_library::LibrarySnapshot, CompileFailure> {
        use ambition_asset_manager::content_library::{ContentLibraries, ContentLibrary};
        let read = || -> Result<_, String> {
            let mut libraries = ContentLibraries::default();
            let profile = std::env::var("AMBITION_PACKAGE_ASSET_PROFILE").ok();
            for path in &manifest.libraries {
                libraries.insert(ContentLibrary::read_for_profile(root.join(path), profile.as_deref())?)?;
            }
            libraries.snapshot()
        };
        read().map_err(|error| {
            CompileFailure::new(
                CompileStage::Parse,
                vec![Diagnostic::error(
                    DiagnosticCode::MalformedSource,
                    CompileStage::Parse,
                    error,
                )
                .in_source("pack.ron")],
            )
        })
    }
}

impl ContentPackManifest {
    fn take_ungenerated_in(&mut self, snapshot: &ambition_asset_manager::content_library::LibrarySnapshot) -> Vec<Diagnostic> {
        let mut warnings = Vec::new();
        self.sources.retain(|source| {
            let Some(id) = &source.library else { return true };
            let Some(library) = snapshot.libraries.get(id) else { return true };
            if snapshot.files.contains_key(&format!("content://{id}/{}", source.path)) { return true; }
            let Some(producer) = library.producer_of(&source.path) else { return true };
            if library.is_embedded() { return true; }
            warnings.push(ungenerated_source(source, id, producer));
            false
        });
        warnings
    }

    /// Parse `pack.ron` text. A manifest that does not parse is a compiler
    /// diagnostic, not a panic.
    pub fn from_ron(manifest_ron: &str) -> Result<Self, CompileFailure> {
        ron::from_str(manifest_ron).map_err(|error| {
            CompileFailure::new(
                CompileStage::Parse,
                vec![Diagnostic::error(
                    DiagnosticCode::MalformedSource,
                    CompileStage::Parse,
                    format!("the pack manifest does not parse: {error}"),
                )
                .in_source("pack.ron")
                .fix(
                    "a manifest is `(id: …, version: …, namespace: …, requires: [], sources: [])`",
                )],
            )
        })
    }

    /// Remove each library source that its producer did not make yet, and
    /// give one warning for each.
    ///
    /// Generated content is not in the repository and is absent on a fresh
    /// checkout. A pack without it must still compile and run. Thus its
    /// absence is LOUD (a [`DiagnosticCode::UngeneratedSource`] warning on
    /// the prepared pack) but not fatal. An authored source that is absent
    /// stays an error: this function keeps those declarations, and the read
    /// reports them as before.
    ///
    /// A build that embeds its sources (`embed_pack`) does not call this. It
    /// cannot embed a file that is absent, so it stays strict.
    pub fn take_ungenerated(&mut self, root: &Path) -> Vec<Diagnostic> {
        let mut warnings = Vec::new();
        let manifest = self.clone();
        self.sources.retain(|declaration| match declaration.locate(root, &manifest) {
            Ok(SourceLocation::Ungenerated { library, producer }) => {
                warnings.push(ungenerated_source(declaration, &library, &producer));
                false
            }
            _ => true,
        });
        warnings
    }
}

fn ungenerated_source(source: &SourceDeclaration, library: &str, producer: &str) -> Diagnostic {
    Diagnostic::warning(DiagnosticCode::UngeneratedSource, CompileStage::Parse,
        format!("library `{library}` has no generated `{}`: its `{producer}` producer did not make it. The pack compiles without its `{}` content.", source.path, source.schema))
        .in_source(&source.path)
        .fix("make it: scripts/setup/generated_content.sh")
        .fix("see what is absent: python3 scripts/content_status.py")
}

/// Where a declared source is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceLocation {
    /// The file to read. For an authored source, the file can be absent; the
    /// read then reports it.
    File(PathBuf),
    /// A library product that its producer did not make yet.
    Ungenerated { library: String, producer: String },
}

impl SourceDeclaration {
    /// Find a source through the pack's explicit imports.
    pub fn locate(&self, root: &Path, manifest: &ContentPackManifest) -> Result<SourceLocation, String> {
        let Some(id) = &self.library else { return Ok(SourceLocation::File(root.join(&self.path))); };
        use ambition_asset_manager::content_library::{ContentLibraries, ContentLibrary};
        let mut libraries = ContentLibraries::default();
        for path in &manifest.libraries { libraries.insert(ContentLibrary::read(root.join(path))?)?; }
        let library = libraries.get(id).ok_or_else(|| format!("Source {} selects undeclared library {id:?}", self.path))?;
        let files = library.files()?;
        if let Some(path) = files.get(&self.path).and_then(|file| file.native_path()) {
            return Ok(SourceLocation::File(path.to_path_buf()));
        }
        match library.producer_of(&self.path) {
            Some(producer) => Ok(SourceLocation::Ungenerated { library: id.clone(), producer: producer.to_owned() }),
            None => Err(format!("Library {id:?} has no source {:?}", self.path)),
        }
    }

    /// Resolve a source to the file to read. An ungenerated source is an
    /// error here: a caller that must have every file (a build that embeds
    /// its sources) uses this. [`ContentPackManifest::take_ungenerated`] is
    /// the road that continues without it.
    pub fn resolve_path(&self, root: &Path, manifest: &ContentPackManifest) -> Result<PathBuf, String> {
        match self.locate(root, manifest)? {
            SourceLocation::File(path) => Ok(path),
            SourceLocation::Ungenerated { library, producer } => Err(format!(
                "Library {library:?} has no source {:?}: its `{producer}` producer did not make it. \
                 Run scripts/setup/generated_content.sh (query: python3 scripts/content_status.py)",
                self.path
            )),
        }
    }
}
