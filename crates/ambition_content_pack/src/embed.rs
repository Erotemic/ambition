//! A pack's embedded texts, for a crate's `build.rs`.
//!
//! A build that has no source tree (web, Android, a bundled build) embeds its
//! pack with `include_str!`. The list of what to embed is the pack's own
//! manifest: [`embed_pack`] reads `pack.ron` and writes one `include_str!` for
//! it and for each source it declares. A hand list in Rust beside the manifest
//! was a second statement of the pack, and a Rust build for each new file even
//! in a build that reads every file off disk.
//!
//! The generated file is one expression of type
//! `(&'static str, &'static [(&'static str, &'static str)])`: the manifest and
//! each `(declared path, text)`. The caller includes it only under its own
//! `static_content` feature.

use std::path::{Path, PathBuf};

/// Where [`embed_pack`] writes the texts of the pack at `root`, relative to
/// `OUT_DIR`. The caller includes `concat!(env!("OUT_DIR"), "/", <this>)`.
pub fn embedded_file(root: &str) -> String {
    format!("content_pack/{root}/embedded.rs")
}

/// An owner can supply a compiled metadata product beside its source identity.
pub type MetadataCompiler = fn(&str, &[u8]) -> Result<Option<(String, Vec<u8>)>, String>;

/// Call from `build.rs`. `root` is relative to the crate's directory and holds
/// `pack.ron`.
///
/// Without the crate's `static_content` feature it writes nothing and watches
/// only `build.rs`: the game reads the pack off disk when it compiles it, so
/// an edit to a source or to the manifest is no Rust build. With the feature it
/// writes the embedded texts and watches `pack.ron` (each `include_str!`
/// watches its own source).
///
/// # Panics
///
/// When the manifest is not readable or does not parse: a build that embeds a
/// pack it cannot read would ship no content.

pub fn embed_pack(root: &str, compilers: &[MetadataCompiler], linked: &[LibraryLink<'_>]) {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_STATIC_CONTENT").is_none() {
        return;
    }
    let crate_dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let manifest_path = Path::new(&crate_dir).join(root).join("pack.ron");
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    let text = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|error| panic!("{} is not readable: {error}", manifest_path.display()));
    let manifest: crate::ContentPackManifest = ron::from_str(&text)
        .unwrap_or_else(|error| panic!("{} does not parse: {error}", manifest_path.display()));
    embed_libraries(
        root,
        &manifest,
        manifest_path.parent().expect("pack root"),
        compilers,
        linked,
    );
    let include = |path: &str| {
        format!(
            "include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?}))",
            format!("/{root}/{path}")
        )
    };
    let mut code = format!("({}, &[\n", include("pack.ron"));
    for source in &manifest.sources {
        code.push_str(&format!("    ({:?}, {}),\n", source.path, {
            let path = source
                .resolve_path(manifest_path.parent().unwrap(), &manifest)
                .unwrap_or_else(|error| panic!("{error}"));
            format!("include_str!({:?})", path)
        }));
    }
    code.push_str("] as &[(&str, &str)])\n");
    write_code(&output_root().join(embedded_file(root)), &code);
}

/// The source paths `manifest_ron` declares, in its order; none when it does
/// not parse (the compiler says why).
pub fn declared_paths(manifest_ron: &str) -> Vec<String> {
    ron::from_str::<crate::ContentPackManifest>(manifest_ron)
        .map(|manifest| {
            manifest
                .sources
                .into_iter()
                .map(|source| source.path)
                .collect()
        })
        .unwrap_or_default()
}

/// A manifest whose bytes belong to another crate. The symbol names an
/// `EmbeddedLibrary` static. Match on the source path to preserve overrides.
pub struct LibraryLink<'a> {
    pub manifest: &'a Path,
    pub symbol: &'a str,
}

fn output_root() -> PathBuf {
    PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"))
}

fn write_code(path: &Path, text: &str) {
    let directory = path.parent().expect("generated output directory");
    std::fs::create_dir_all(directory)
        .unwrap_or_else(|error| panic!("{} is not writable: {error}", directory.display()));
    std::fs::write(path, text)
        .unwrap_or_else(|error| panic!("{} is not writable: {error}", path.display()));
}

fn embed_libraries(
    root: &str,
    manifest: &crate::ContentPackManifest,
    pack_root: &Path,
    compilers: &[MetadataCompiler],
    linked: &[LibraryLink<'_>],
) {
    let served = std::env::var_os("CARGO_FEATURE_SERVED_CONTENT").is_some();
    let output = output_root().join("content_pack").join(root);
    let linked: Vec<_> = linked
        .iter()
        .map(|link| {
            (
                link.manifest
                    .canonicalize()
                    .expect("linked library manifest path"),
                link.symbol,
            )
        })
        .collect();
    let mut code = String::from("&[\n");
    for path in &manifest.libraries {
        let path = pack_root
            .join(path)
            .canonicalize()
            .expect("library manifest path");
        if let Some((_, symbol)) = linked.iter().find(|(source, _)| source == &path) {
            code.push_str(&format!("&{symbol},\n"));
        } else {
            let library = LibrarySource::prepare(&path, &output.join("prepared"), compilers, None);
            code.push('&');
            library.render(
                &mut code,
                "ambition_platformer2d::asset_manager",
                |_, file| file.embedded_path(served).map(include_bytes),
            );
            code.push_str(",\n");
        }
    }
    code.push_str("]\n");
    write_code(&output.join("libraries.rs"), &code);
}

/// Generate the native and served views of one library under `OUT_DIR`.
/// Each payload has one static allocation. Both views use that allocation
/// for metadata. The native view can also embed the declared media files.
pub fn embed_library(manifest: &Path, compilers: &[MetadataCompiler]) {
    embed_library_selection(manifest, compilers, None);
}

/// Select logical files before the metadata compilers read their bytes.
pub fn embed_library_selection(
    manifest: &Path,
    compilers: &[MetadataCompiler],
    files: Option<&std::collections::BTreeSet<String>>,
) {
    let output = output_root();
    let library = LibrarySource::prepare(manifest, &output.join("prepared"), compilers, files);
    let mut code = String::new();
    for (index, file) in library.files.iter().enumerate() {
        if let Some(path) = file.embedded_path(false) {
            code.push_str(&format!(
                "static PAYLOAD_{index}: &[u8] = {};\n",
                include_bytes(path)
            ));
        }
    }
    for (symbol, served) in [("EMBEDDED", false), ("SERVED", true)] {
        code.push_str(&format!(
            "pub static {symbol}: ambition_asset_manager::content_library::EmbeddedLibrary = "
        ));
        library.render(&mut code, "ambition_asset_manager", |index, file| {
            file.embedded_path(served)
                .map(|_| format!("PAYLOAD_{index}"))
        });
        code.push_str(";\n");
    }
    write_code(&output.join("embedded_library.rs"), &code);
}

struct LibrarySource {
    manifest: PathBuf,
    catalog: String,
    files: Vec<FileSource>,
}

struct FileSource {
    logical: String,
    address: String,
    png_digest: Option<String>,
    payload: Option<PathBuf>,
    metadata: bool,
}

impl FileSource {
    fn embedded_path(&self, served: bool) -> Option<&Path> {
        if served && !self.metadata {
            None
        } else {
            self.payload.as_deref()
        }
    }
}

fn include_bytes(path: &Path) -> String {
    format!(
        "include_bytes!({:?}) as &[u8]",
        path.to_str().expect("embedded payload path")
    )
}

impl LibrarySource {
    fn prepare(
        manifest: &Path,
        prepared: &Path,
        compilers: &[MetadataCompiler],
        selection: Option<&std::collections::BTreeSet<String>>,
    ) -> Self {
        use ambition_asset_manager::content_library::{ContentLibrary, LibraryFileData};

        let target = std::env::var("CARGO_CFG_TARGET_OS").ok();
        let profile = (target.as_deref() == Some("android")).then_some("android");
        let library = ContentLibrary::read_for_profile(manifest, profile).unwrap_or_else(|error| panic!("{error}"));
        println!("cargo:rerun-if-changed={}", manifest.display());
        if let Some(store) = library.publication_root() {
            let selection = store.join("published.json");
            println!("cargo:rerun-if-changed={}", selection.display());
            assert!(
                selection.is_file(),
                "{} is absent, so this build cannot embed the generated content of library `{}`. \
                 Run scripts/setup/generated_content.sh (query: python3 scripts/content_status.py)",
                selection.display(),
                library.manifest.id
            );
        }
        let catalog = serde_json::to_string(&library.catalog).expect("library catalog");
        if let Some(catalog) = &library.manifest.catalog {
            println!(
                "cargo:rerun-if-changed={}",
                library.root.join(catalog).display()
            );
        }
        let prefix = format!("content://{}/", library.manifest.id);
        let mut files = Vec::new();
        for (logical, file) in library.files().unwrap_or_else(|error| panic!("{error}")) {
            if selection.is_some_and(|keep| !keep.contains(&logical)) {
                continue;
            }
            let address = file
                .asset_path()
                .strip_prefix(&prefix)
                .expect("a file belongs to its library")
                .to_owned();
            let png_digest = file.png_payload_digest().map(str::to_owned);
            let LibraryFileData::Native(physical) = file.data else {
                unreachable!()
            };
            let metadata = logical.ends_with(".ron") || logical.ends_with(".json");
            if metadata && !compilers.is_empty() {
                let source = std::fs::read(&physical).expect("library metadata");
                if let Some((name, bytes)) = prepare_metadata(compilers, &logical, &source) {
                    println!("cargo:rerun-if-changed={}", physical.display());
                    let payload = prepared.join(&library.manifest.id).join(&name);
                    std::fs::create_dir_all(payload.parent().unwrap())
                        .expect("compiled metadata directory");
                    std::fs::write(&payload, bytes).expect("compiled metadata output");
                    files.push(FileSource {
                        logical,
                        address,
                        png_digest: None,
                        payload: None,
                        metadata,
                    });
                    files.push(FileSource {
                        logical: name.clone(),
                        address: name,
                        png_digest: None,
                        payload: Some(payload),
                        metadata,
                    });
                    continue;
                }
            }
            let payload =
                (metadata || is_embedded(&library.manifest.embedded, &logical)).then_some(physical);
            files.push(FileSource {
                logical,
                address,
                png_digest,
                payload,
                metadata,
            });
        }
        let manifest = if selection.is_some() {
            let mut subset = library.manifest;
            subset.partial = true;
            let path = prepared.join(&subset.id).join("library.json");
            std::fs::create_dir_all(path.parent().unwrap()).expect("library output directory");
            std::fs::write(&path, serde_json::to_vec(&subset).unwrap()).expect("library selection");
            path
        } else {
            manifest.to_owned()
        };
        Self {
            manifest,
            catalog,
            files,
        }
    }

    fn render(
        &self,
        code: &mut String,
        asset_manager: &str,
        mut payload: impl FnMut(usize, &FileSource) -> Option<String>,
    ) {
        let manifest = self.manifest.to_str().expect("library manifest path");
        code.push_str(&format!("{asset_manager}::content_library::EmbeddedLibrary {{ manifest: include_str!({manifest:?}), catalog: {:?}, files: &[\n", self.catalog));
        for (index, file) in self.files.iter().enumerate() {
            let bytes = payload(index, file)
                .map_or_else(|| "None".to_owned(), |expr| format!("Some({expr})"));
            let FileSource {
                logical,
                address,
                png_digest,
                ..
            } = file;
            code.push_str(&format!("{asset_manager}::content_library::EmbeddedLibraryFile {{ path: {logical:?}, address: {address:?}, png_digest: {png_digest:?}, bytes: {bytes} }},\n"));
        }
        code.push_str("] }");
    }
}

/// If the list `embedded` of a library names the file, or a folder of it.
fn is_embedded(embedded: &[String], logical: &str) -> bool {
    embedded.iter().any(|name| logical.strip_prefix(name.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')))
}

fn prepare_metadata(
    compilers: &[MetadataCompiler],
    logical: &str,
    source: &[u8],
) -> Option<(String, Vec<u8>)> {
    let mut compiled = None;
    for compiler in compilers {
        if let Some(product) = compiler(logical, source).unwrap_or_else(|error| panic!("{error}")) {
            assert!(compiled.is_none(), "Two metadata compilers own {logical}");
            compiled = Some(product);
        }
    }
    compiled
}

/// The physical sources selected by a pack manifest.
pub fn source_paths(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let text = std::fs::read_to_string(root.join("pack.ron")).map_err(|error| error.to_string())?;
    let manifest: crate::ContentPackManifest =
        ron::from_str(&text).map_err(|error| error.to_string())?;
    manifest
        .sources
        .iter()
        .map(|source| source.resolve_path(root, &manifest))
        .collect()
}
