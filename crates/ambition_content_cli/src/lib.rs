//! The registry one composition installs, and the CLI's argument handling.
//!
//! Both live in the lib rather than the bin so a test can call them without
//! spawning a process — and so the CLI provably runs the SAME registry and the
//! SAME `compile` a standard test runs. One validator implementation is the
//! rule; two would disagree, and the disagreement is worse than either being
//! wrong.

use std::path::PathBuf;
pub mod art;
mod asset_scope;
mod library_assets;

use ambition_content_pack::{
    AdvisoryAssets, AssetSource, AssetsUnchecked, CapabilityId, CompileFailure,
    CompileStage, DirectoryAssets, PreparedContentPack, SchemaRegistration, SchemaRegistry,
};

/// The schemas and capabilities this tool composes.
///
/// Adding a capability here is what makes its authored content validatable —
/// which is the same act, in the same vocabulary, as installing it in an app.
///
/// ⛔⛤ IT USED TO BE A SECOND HAND-KEPT COPY OF `engine_schemas()`. Twelve
/// registrations, in a different order, in a different crate, with
/// `content_pack_registry::the_tools_composition_and_the_games_composition_are_the_same_set` <!-- cite-ok: records the test that held two copies equal before the duplicate was removed -->
/// holding the two equal and this comment stating the rule that test enforced:
/// *"A schema added to one belongs in the other in the same commit."* A rule
/// about keeping two lists identical is a rule that should not need stating.
///
/// ⭐ THE LIST IS NOW `ambition_engine_schemas`, which this crate can link
/// because it is NOT the facade. Routing through `ambition_platformer2d` was the
/// obvious collapse and the wrong one: this is a lightweight validator and the
/// facade is precisely what it must not pull in. MEASURED before moving
/// anything — the facade is absent from this crate's 324-crate closure, and the
/// six capability crates the shared list depends on were all already in it, so
/// nothing here grew.
///
/// ⚠ THE COMPOSITION CLAIM IS UNCHANGED. Which schemas this binary links IS the
/// composition it validates against, and it is still exactly the engine's own
/// set — now by construction rather than by agreement.
pub fn default_registry() -> SchemaRegistry {
    ambition_engine_schemas::engine_schemas()
}

/// What the CLI was asked to do.
#[derive(Debug)]
pub struct Invocation {
    pub pack_root: Option<PathBuf>,
    pub asset_roots: Vec<PathBuf>,
    /// Capabilities installed beyond the ones the linked schemas bring. Lets a
    /// caller validate a pack against a LARGER composition than this binary
    /// links, which is how a game with its own capabilities uses this tool
    /// before it has its own.
    pub extra_capabilities: Vec<CapabilityId>,
    /// Content capabilities the composition does not install: the pack is
    /// checked against what a reduced engine profile admits
    /// (`EngineProfile::omitted_content_capabilities`), so a pack that requires
    /// one is refused here as the game refuses it at composition.
    pub without_capabilities: Vec<String>,
    pub asset_check: AssetCheck,
    pub report: Report,
    pub sheet_roots: Vec<PathBuf>,
    /// The schemas the game owns, beside the engine's: what its
    /// `content_pack! { schemas: [..] }` names. A game's check binary passes
    /// them through [`main_with`]; this binary has none.
    pub game_schemas: fn() -> Vec<SchemaRegistration>,
}

/// What a missing asset does to the pack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssetCheck {
    /// It refuses the pack: the packaging and release answer.
    #[default]
    Required,
    /// It is a warning, and the pack still compiles: for authoring on a
    /// checkout whose git-ignored art was never generated.
    Advisory,
    /// Nothing looks. The prepared pack makes no claim about its assets.
    Skipped,
}

/// The one thing an invocation prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Report {
    /// The compiled pack's summary.
    #[default]
    Summary,
    /// Only the fingerprint, for a build script or a cache key.
    Fingerprint,
    /// Only the files a package needs (`PreparedContentPack::package_inputs`).
    PackageInputs,
    Art,
    Music,
    /// The installed schemas. It reads no pack.
    Schemas,
    /// Only the installed schema set's identity (`SchemaRegistry::identity`):
    /// the value a runtime built with the same schemas reports. It reads no
    /// pack.
    SchemaIdentity,
}

/// Set an option that has one value: `flag` asks for `value`, and an earlier
/// flag that asked for another one is a conflict.
fn choose<T: Copy + PartialEq>(chosen: &mut Option<(String, T)>, flag: &str, value: T) -> Result<(), ArgError> {
    match chosen {
        Some((earlier, other)) if *other != value => Err(ArgError::Conflict(earlier.clone(), flag.to_owned())),
        _ => {
            *chosen = Some((flag.to_owned(), value));
            Ok(())
        }
    }
}

/// No game schemas: the engine's composition only.
fn no_game_schemas() -> Vec<SchemaRegistration> {
    Vec::new()
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArgError {
    MissingPackRoot,
    MissingValue(String),
    Unknown(String),
    /// Two options that ask for different values of one thing.
    Conflict(String, String),
    /// A file an option names could not be read: the option, then why.
    Unreadable(String, String),
}

impl std::fmt::Display for ArgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingPackRoot => f.write_str("no pack directory given"),
            Self::MissingValue(flag) => write!(f, "{flag} needs a value"),
            Self::Unknown(flag) => write!(f, "unknown option {flag}"),
            Self::Conflict(first, second) => write!(f, "{first} and {second} cannot be used together"),
            Self::Unreadable(path, why) => write!(f, "cannot read {path}: {why}"),
        }
    }
}

pub const USAGE: &str = "\
ambition_content — validate a content pack

USAGE:
    ambition_content <pack-dir> [options]

OPTIONS:
    --asset-root <dir>    Look for authored assets under <dir>. Repeatable;
                          roots are tried in order and the winner is recorded
                          as the asset's provenance.
    --no-asset-check      Do not check that assets exist. The prepared pack
                          records `<unchecked>` provenance so it is visibly not
                          claiming they are present.
    --advisory-assets     Report a missing asset as a warning instead of
                          refusing. Use it while authoring on a checkout whose
                          git-ignored art was never generated; the default
                          refuses, which is what packaging wants.
    --capability <id>     Treat <id> as installed. Use it to validate against a
                          composition larger than this binary links.
    --without <id>        Do not install the engine capability <id> or its
                          schemas. Repeatable. Use it to validate a pack for
                          a game that composes a reduced engine profile.
    --fingerprint         Print only the content fingerprint.
    --package-inputs      Print only the files a package must hold for this
                          pack, tab-separated: a `source <path>` line per
                          listed source and an `asset <path> <content id>...`
                          line per asset a schema required. The package asset
                          guard reads this.
    --list-schemas        List the installed schemas and exit.
    --schema-identity     Print the installed schema set's identity and exit.
                          A runtime built with the same schemas prints the
                          same value (`ambition_game_bin --schema-identity`).
    --inspect-music       Export prepared music policy and selected product facts as JSON.
    --inspect-art         Export prepared art identities and dependencies as JSON.
                          Report missing music track references as warnings.
    --sheet-root <dir>    Inspect published RON sheets through their runtime owner.
    --sheet-roots-file <file>
                          Read --sheet-root directories from <file>, one per
                          line. A publication of thousands of bundles names
                          more roots than a command line can carry.
    -h, --help            This text.

EXIT CODE:
    0  the pack compiled
    1  the pack was refused (every problem the failing stage could see is
       printed, along with the checks that did not run)
    2  the invocation itself was wrong
";

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Invocation, ArgError> {
    let mut pack_root = None;
    let mut asset_roots = Vec::new();
    let mut extra_capabilities = Vec::new();
    let mut without_capabilities = Vec::new();
    let mut asset_check = None;
    let mut report = None;
    let mut sheet_roots = Vec::new();

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--asset-root" => asset_roots
                .push(PathBuf::from(args.next().ok_or_else(|| {
                    ArgError::MissingValue("--asset-root".into())
                })?)),
            "--capability" => extra_capabilities
                .push(CapabilityId::new(args.next().ok_or_else(|| {
                    ArgError::MissingValue("--capability".into())
                })?)),
            "--without" => without_capabilities.push(
                args.next().ok_or_else(|| ArgError::MissingValue("--without".into()))?,
            ),
            "--no-asset-check" => choose(&mut asset_check, &arg, AssetCheck::Skipped)?,
            "--advisory-assets" => choose(&mut asset_check, &arg, AssetCheck::Advisory)?,
            "--list-schemas" => choose(&mut report, &arg, Report::Schemas)?,
            "--schema-identity" => choose(&mut report, &arg, Report::SchemaIdentity)?,
            "--fingerprint" => choose(&mut report, &arg, Report::Fingerprint)?,
            "--package-inputs" => choose(&mut report, &arg, Report::PackageInputs)?,
            "--inspect-art" => choose(&mut report, &arg, Report::Art)?,
            "--inspect-music" => choose(&mut report, &arg, Report::Music)?,
            "--sheet-root" => sheet_roots.push(PathBuf::from(args.next().ok_or_else(|| ArgError::MissingValue("--sheet-root".into()))?)),
            "--sheet-roots-file" => {
                let file = args.next().ok_or_else(|| ArgError::MissingValue("--sheet-roots-file".into()))?;
                let text = std::fs::read_to_string(&file).map_err(|error| ArgError::Unreadable(file.clone(), error.to_string()))?;
                sheet_roots.extend(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(PathBuf::from));
            }
            other if other.starts_with('-') => return Err(ArgError::Unknown(other.to_string())),
            other => pack_root = Some(PathBuf::from(other)),
        }
    }

    let asset_check = asset_check.map_or_else(AssetCheck::default, |(_, value)| value);
    let report = report.map_or_else(Report::default, |(_, value)| value);
    let needs_pack = match report {
        Report::Schemas | Report::SchemaIdentity => false,
        Report::Art => sheet_roots.is_empty(),
        Report::Summary | Report::Fingerprint | Report::PackageInputs | Report::Music => true,
    };
    if pack_root.is_none() && needs_pack { return Err(ArgError::MissingPackRoot); }
    Ok(Invocation {
        pack_root,
        asset_roots,
        extra_capabilities,
        without_capabilities,
        asset_check,
        report,
        sheet_roots,
        game_schemas: no_game_schemas,
    })
}

impl Invocation {
    /// The composition this invocation names: the engine's schemas without
    /// `--without`, the game's schemas, plus each `--capability`. A game schema
    /// with an engine schema's id is refused, as the game's own compile
    /// refuses it.
    pub fn registry(&self) -> Result<SchemaRegistry, CompileFailure> {
        let without: Vec<&str> = self.without_capabilities.iter().map(String::as_str).collect();
        let mut registry = ambition_engine_schemas::engine_schemas_without(&without);
        let refused: Vec<_> = (self.game_schemas)()
            .into_iter()
            .filter_map(|schema| registry.register(schema).err())
            .collect();
        if !refused.is_empty() {
            return Err(CompileFailure::new(CompileStage::SchemaResolution, refused));
        }
        for capability in &self.extra_capabilities {
            registry.install_capability(capability.clone());
        }
        Ok(registry)
    }

    /// Run it. The registry is built here, so the capabilities named on the
    /// command line and the ones the binary links go through one path.
    pub fn run(&self) -> Result<PreparedContentPack, CompileFailure> {
        let registry = self.registry()?;
        let pack_root = self.pack_root.as_ref().expect("pack validation needs a pack root");
        let mut assets: Box<dyn AssetSource> = if self.asset_check == AssetCheck::Skipped {
            Box::new(AssetsUnchecked)
        } else {
            // No `--asset-root` means the pack's own directory, which is the right default: a
            // pack's assets live in the pack.
            let roots = if self.asset_roots.is_empty() {
                vec![pack_root.clone()]
            } else {
                self.asset_roots.clone()
            };
            if self.asset_check == AssetCheck::Advisory {
                Box::new(AdvisoryAssets::new(roots))
            } else {
                Box::new(DirectoryAssets::new(roots))
            }
        };
        let draft = ambition_content_pack::ContentPackDraft::read_from_dir(pack_root)?;
        if self.asset_check != AssetCheck::Skipped {
            let mut libraries = ambition_asset_manager::content_library::ContentLibraries::default();
            let selected = (|| -> Result<(), String> {
                for path in &draft.manifest.libraries {
                    libraries.insert(ambition_asset_manager::content_library::ContentLibrary::read(pack_root.join(path))?)?;
                }
                Ok(())
            })();
            let failure = |error: String| CompileFailure::new(CompileStage::Parse, vec![
                ambition_content_pack::Diagnostic::error(ambition_content_pack::DiagnosticCode::MalformedSource,
                    CompileStage::Parse, error),
            ]);
            selected.map_err(failure)?;
            assets = Box::new(library_assets::LibraryAssetSource::new(assets, &libraries, self.asset_check == AssetCheck::Advisory).map_err(failure)?);
        }
        if self.report == Report::Art {
            ambition_content_pack::compile_for_inspection(
                &draft, &registry, assets.as_ref(), &[ambition_audio::content_schema::MUSIC_TRACK_SCHEMA],
            )
        } else {
            ambition_content_pack::compile(&draft, &registry, assets.as_ref())
        }
    }
}

/// The CLI, with `game_schemas` beside the engine's. A game whose pack names
/// its own schemas has a binary that calls this with them, so its pack is
/// checked by this one CLI and not by a copy.
pub fn main_with(game_schemas: fn() -> Vec<SchemaRegistration>) -> std::process::ExitCode {
    main_with_args(std::env::args().skip(1).collect(), game_schemas)
}

/// [`main_with`] over `raw` instead of the process arguments: for a binary
/// that carries this CLI as one of its commands (`ambition_game_bin content`).
pub fn main_with_args(raw: Vec<String>, game_schemas: fn() -> Vec<SchemaRegistration>) -> std::process::ExitCode {
    if raw.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        return std::process::ExitCode::SUCCESS;
    }

    let mut invocation = match parse_args(raw) {
        Ok(invocation) => invocation,
        Err(error) => {
            eprintln!("ambition_content: {error}\n\n{USAGE}");
            return std::process::ExitCode::from(2);
        }
    };
    invocation.game_schemas = game_schemas;

    if matches!(invocation.report, Report::Schemas | Report::SchemaIdentity) {
        let registry = match invocation.registry() {
            Ok(registry) => registry,
            Err(failure) => {
                eprint!("{}", failure.render());
                return std::process::ExitCode::from(1);
            }
        };
        if invocation.report == Report::SchemaIdentity {
            println!("{}", registry.identity());
            return std::process::ExitCode::SUCCESS;
        }
        println!("installed schemas:");
        for schema in registry.schemas() {
            println!(
                "  {} {}  (capability `{}`, {:?})\n      {}",
                schema.id, schema.version, schema.capability, schema.disposition, schema.doc
            );
        }
        println!("\ninstalled capabilities:");
        for capability in registry.capabilities() {
            println!("  {capability}");
        }
        println!("\nidentity: {}", registry.identity());
        return std::process::ExitCode::SUCCESS;
    }

    if invocation.report == Report::Art && invocation.pack_root.is_none() {
        println!("{}", art::describe(None, &invocation.sheet_roots));
        return std::process::ExitCode::SUCCESS;
    }
    match invocation.run() {
        Ok(pack) => {
            match invocation.report {
                Report::Art => println!("{}", art::describe(Some(&pack), &invocation.sheet_roots)),
                Report::Music => {
                    let cues = ambition_audio::content_schema::lowered_music_cues(&pack).map(|cues| cues.inspect());
                    let tracks = ambition_audio::content_schema::lowered_music_registry(&pack);
                    println!("{}", serde_json::json!({"programs": cues, "tracks": tracks}));
                }
                Report::Fingerprint => println!("{}", pack.fingerprint),
                Report::PackageInputs => match library_assets::sheet_package_inputs(&pack) {
                    Ok(sheets) => print!("{}{sheets}", pack.package_inputs()),
                    Err(error) => {
                        eprintln!("{error}");
                        return std::process::ExitCode::FAILURE;
                    }
                },
                Report::Summary => {
                    print!("{}", pack.summary());
                    // The game says the same when it starts.
                    for id in ambition_items::content_schema::held_item_art::held_items_without_art(&pack) {
                        eprintln!("warning: the held item `{id}` has no `held_item_art` row; it draws as a plain bundle");
                    }
                }
                Report::Schemas | Report::SchemaIdentity => unreachable!("answered before the pack is read"),
            }
            std::process::ExitCode::SUCCESS
        }
        Err(failure) => {
            eprint!("{}", failure.render());
            std::process::ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_default_registry_installs_the_character_capability() {
        let registry = default_registry();
        assert!(registry.has_capability(&CapabilityId::new("characters")));
        assert!(registry
            .get(&ambition_content_pack::SchemaId::new("character_catalog"))
            .is_some());
    }

    #[test]
    fn arguments_parse_into_one_invocation() {
        let invocation = parse_args(args(&[
            "packs/cast",
            "--asset-root",
            "assets",
            "--asset-root",
            "shared",
            "--capability",
            "combat",
        ]))
        .expect("parses");
        assert_eq!(invocation.pack_root, Some(PathBuf::from("packs/cast")));
        assert_eq!(invocation.asset_roots.len(), 2);
        assert_eq!(
            invocation.extra_capabilities,
            vec![CapabilityId::new("combat")]
        );
        assert_eq!((invocation.asset_check, invocation.report), (AssetCheck::Required, Report::Summary));
    }

    #[test]
    fn a_bad_invocation_is_refused_rather_than_defaulted() {
        assert_eq!(
            parse_args(args(&[])).unwrap_err(),
            ArgError::MissingPackRoot
        );
        assert_eq!(
            parse_args(args(&["pack", "--asset-root"])).unwrap_err(),
            ArgError::MissingValue("--asset-root".into())
        );
        assert_eq!(
            parse_args(args(&["pack", "--verify-everything"])).unwrap_err(),
            ArgError::Unknown("--verify-everything".into())
        );
        assert_eq!(
            parse_args(args(&["pack", "--fingerprint", "--inspect-art"])).unwrap_err(),
            ArgError::Conflict("--fingerprint".into(), "--inspect-art".into())
        );
        assert!(matches!(
            parse_args(args(&["pack", "--sheet-roots-file", "/no/such/roots.txt"])).unwrap_err(),
            ArgError::Unreadable(..)
        ));
    }

    /// The roots a file names join the ones the command line names, so a
    /// publication too large for argv still reaches the art inspection.
    #[test]
    fn sheet_roots_can_come_from_a_file() {
        let dir = std::env::temp_dir().join(format!("sheet_roots_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("roots.txt");
        std::fs::write(&file, "bundles/a/sprites/full\n\n  bundles/b/sprites/full  \n").unwrap();
        let invocation = parse_args(args(&[
            "--inspect-art",
            "--sheet-root",
            "loose",
            "--sheet-roots-file",
            file.to_str().unwrap(),
        ]))
        .expect("parses without a pack: the roots are enough to inspect art");
        assert_eq!(
            invocation.sheet_roots,
            vec![
                PathBuf::from("loose"),
                PathBuf::from("bundles/a/sprites/full"),
                PathBuf::from("bundles/b/sprites/full"),
            ]
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
