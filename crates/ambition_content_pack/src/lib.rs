//! Content-pack compiler.
//!
//! [`compile`] is the single parse/resolve/validate/canonicalize/fingerprint path
//! used by tests, CI, reload, packaging, and CLI tooling. This crate stays free
//! of Bevy and game-domain types; capability owners register their schemas via
//! [`SchemaRegistry`]. Ordinary content changes therefore do not rebuild Rust.

/// The loadable content envelope (fast-iteration I2): versioned, sectioned, and
/// opaque to every domain it carries.
pub mod artifact;
/// A prepared-but-unpublished complete content generation (fast-iteration I3).
pub mod candidate;
mod content_domain;
pub mod embed;
mod diagnostic;
mod draft;
mod identity;
mod prepared;
mod refs;
mod rules_schema;
mod shown_text;
mod schema;

pub use candidate::{changed_domains, CandidateGeneration, CandidateVerdict};
pub use content_domain::ContentDomain;
pub use rules_schema::{lowered_rules, rules_schema, rules_schema_of_rows, rules_schema_with_refs};
pub use shown_text::{hole, lowered_shown_text, shown_text_schema, ShownText, TextKey, TextKeys};
pub use diagnostic::{CompileFailure, CompileStage, Diagnostic, DiagnosticCode, Severity};
pub use draft::{ContentPackDraft, ContentPackManifest, SourceDeclaration, SourceFile, SourceLocation};
pub use identity::{
    CapabilityId, ContentId, ModuleNamespace, PackId, PackVersion, SchemaId, SchemaVersion,
};
pub use prepared::{
    ContentFingerprint, PreparedContent, PreparedContentPack, PreparedSource, ResolvedReference,
};
pub use refs::{
    AdvisoryAssets, AssetProvenance, AssetRequirement, AssetSource, AssetsUnchecked, ContentKind,
    DirectoryAssets, FixedAssets, NoAssets, PendingRef, ResolvedContentRef, UnresolvedContentRef,
};
pub use schema::{
    lenient_unknown_fields, take_dropped_fields, with_lenient_unknown_fields, AggregateOutcome,
    Aggregation, ContentSchemaHandler, DefinedContent, FacetOutcome, FacetSource, LoweredFragment,
    RuntimeDisposition, SchemaRegistration, SchemaRegistry, SchemaSetIdentity,
};

use std::collections::{BTreeMap, BTreeSet};

use prepared::{PreparedContent as Entry, PreparedSource as Source};

/// Compile a draft against one composition's installed schemas.
///
/// Every stage runs to completion before the next one is judged, so a refusal
/// names every problem that stage could see rather than the first. Stages
/// cannot be merged past a dependency: reference resolution needs every
/// definition, and facet validation needs the handler, so a pack that fails
/// schema resolution genuinely cannot be asked whether its references resolve.
/// [`CompileFailure::stopped_before`] reports exactly that instead of letting a
/// partial list look complete.
pub fn compile(
    draft: &ContentPackDraft,
    registry: &SchemaRegistry,
    assets: &dyn AssetSource,
) -> Result<PreparedContentPack, CompileFailure> {
    compile_for_inspection(draft, registry, assets, &[])
}

/// An inspector can list the kinds of external references that it does not
/// use. If a name of that kind is missing, report it and omit the link.
pub fn compile_for_inspection(
    draft: &ContentPackDraft,
    registry: &SchemaRegistry,
    assets: &dyn AssetSource,
    advisory_kinds: &[&str],
) -> Result<PreparedContentPack, CompileFailure> {
    let namespace = &draft.manifest.namespace;

    // ── schema resolution ────────────────────────────────────────────────
    let mut diagnostics = Vec::new();
    let mut schemas: BTreeMap<SchemaId, SchemaVersion> = BTreeMap::new();
    for source in &draft.sources {
        let Some(registration) = registry.get(&source.schema) else {
            let known = registry.known_schema_ids();
            let mut diagnostic = Diagnostic::error(
                DiagnosticCode::UnknownSchema,
                CompileStage::SchemaResolution,
                format!(
                    "no installed capability owns schema `{}`",
                    source.schema
                ),
            )
            .in_source(&source.declared_path);
            if let Some(near) = refs::nearest(&source.schema.0, &known) {
                diagnostic = diagnostic.fix(format!("did you mean `{near}`?"));
            }
            diagnostics.push(diagnostic.fix(format!(
                "installed schemas: {}",
                if known.is_empty() {
                    "<none>".to_string()
                } else {
                    known.join(", ")
                }
            )));
            continue;
        };
        if registration.version != source.version {
            diagnostics.push(
                Diagnostic::error(
                    DiagnosticCode::SchemaVersionMismatch,
                    CompileStage::SchemaResolution,
                    format!(
                        "`{}` declares schema `{}` {} but the installed handler is {}",
                        source.declared_path, source.schema, source.version, registration.version
                    ),
                )
                .in_source(&source.declared_path)
                .fix(
                    "migrate the source to the installed version — a handler reading a different \
                     version reads different fields, so there is no safe fallback",
                ),
            );
            continue;
        }
        schemas.insert(source.schema.clone(), registration.version);
    }
    if diagnostics.iter().any(Diagnostic::is_error) {
        return Err(CompileFailure::new(
            CompileStage::SchemaResolution,
            diagnostics,
        ));
    }

    // ── capability validation ────────────────────────────────────────────
    let mut required: BTreeSet<CapabilityId> = draft.manifest.requires.iter().cloned().collect();
    for schema in schemas.keys() {
        if let Some(registration) = registry.get(schema) {
            required.insert(registration.capability.clone());
        }
    }
    let mut missing: Vec<&CapabilityId> = required
        .iter()
        .filter(|capability| !registry.has_capability(capability))
        .collect();
    missing.sort();
    if !missing.is_empty() {
        let installed: Vec<_> = registry.capabilities().map(|c| c.0.as_str()).collect();
        let diagnostics = missing
            .into_iter()
            .map(|capability| {
                Diagnostic::error(
                    DiagnosticCode::MissingCapability,
                    CompileStage::CapabilityValidation,
                    format!(
                        "this pack requires capability `{capability}`, which this composition \
                         does not install"
                    ),
                )
                .in_source("pack.ron")
                .fix(format!(
                    "install `{capability}` in the composition, or remove the content that \
                     needs it"
                ))
                .fix(format!(
                    "installed capabilities: {}",
                    if installed.is_empty() {
                        "<none>".to_string()
                    } else {
                        installed.join(", ")
                    }
                ))
            })
            .collect();
        return Err(CompileFailure::new(
            CompileStage::CapabilityValidation,
            diagnostics,
        ));
    }

    // ── facet validation ─────────────────────────────────────────────────
    // The read's warnings (an ungenerated library source) go on the prepared
    // pack with the compiler's own.
    let mut diagnostics = draft.warnings.clone();
    let mut defined: BTreeMap<ContentId, Entry> = BTreeMap::new();
    let mut duplicates: Vec<Diagnostic> = Vec::new();
    let mut pending_refs: Vec<PendingRef> = Vec::new();
    // The kinds that an authored source defines. The others come from
    // generated files alone.
    let mut authored_kinds: BTreeSet<SchemaId> = BTreeSet::new();
    let mut asset_needs: Vec<AssetRequirement> = Vec::new();
    let mut prepared_sources: Vec<Source> = Vec::new();
    let mut facet_requirements: BTreeSet<CapabilityId> = BTreeSet::new();
    let mut defining_schemas: BTreeSet<SchemaId> = BTreeSet::new();
    // Keep every fragment, in declared order. The aggregation stage decides
    // which becomes the runtime artifact, after all sources are read.
    let mut fragments: BTreeMap<
        SchemaId,
        Vec<(String, std::sync::Arc<dyn std::any::Any + Send + Sync>)>,
    > = BTreeMap::new();

    for source in &draft.sources {
        let registration = registry
            .get(&source.schema)
            .expect("schema resolution proved every source has one");
        let facet = FacetSource {
            declared_path: &source.declared_path,
            text: &source.text,
            schema: &source.schema,
            namespace,
            libraries: draft.selected_libraries.as_ref(),
        };
        let mut outcome = FacetOutcome::default();
        take_dropped_fields();
        registration.handler.check(&facet, &mut outcome);

        diagnostics.extend(take_dropped_fields());
        diagnostics.extend(outcome.diagnostics);
        if let Some(artifact) = outcome.lowered {
            fragments
                .entry(source.schema.clone())
                .or_default()
                .push((source.declared_path.clone(), artifact));
        }
        pending_refs.extend(outcome.references);
        asset_needs.extend(outcome.assets);
        facet_requirements.extend(outcome.requires);

        let mut source_canonical = String::new();
        if !outcome.defines.is_empty() {
            defining_schemas.insert(source.schema.clone());
        }
        for entry in outcome.defines {
            if !source.generated {
                authored_kinds.insert(entry.id.schema.clone());
            }
            source_canonical.push_str(&entry.id.to_string());
            source_canonical.push('\n');
            source_canonical.push_str(&entry.canonical);
            source_canonical.push('\n');
            match defined.get(&entry.id) {
                // Same identity twice. Reported even when the two definitions
                // are byte-identical: two sources both claiming to own a name
                // means an edit to one of them silently does nothing.
                Some(existing) => duplicates.push(
                    Diagnostic::error(
                        DiagnosticCode::DuplicateIdentity,
                        CompileStage::ConflictDetection,
                        format!(
                            "`{}` is defined twice: in `{}` and in `{}`",
                            entry.id, existing.source, source.declared_path
                        ),
                    )
                    .about(entry.id.clone())
                    .in_source(&source.declared_path)
                    .fix("rename one of them, or delete the duplicate definition"),
                ),
                None => {
                    defined.insert(
                        entry.id.clone(),
                        Entry {
                            id: entry.id,
                            source: source.declared_path.clone(),
                            canonical: entry.canonical,
                        },
                    );
                }
            }
        }

        prepared_sources.push(Source {
            library: draft.manifest.sources.iter().find(|entry| entry.path == source.declared_path).and_then(|entry| entry.library.clone()),
            declared_path: source.declared_path.clone(),
            canonical_path: source.canonical_path.display().to_string(),
            schema: source.schema.clone(),
            version: source.version,
            content_fingerprint: ContentFingerprint::of(source_canonical.as_bytes()).0,
        });
    }

    //  A `Runtime` schema must PRODUCE a runtime artifact.
    //
    // Otherwise a pack compiles while carrying authored runtime content that
    // has no runtime representation — "validated and then ignored", which is the
    // one thing a content compiler must not certify. `AuthoringOnly` is the way
    // to say a schema deliberately reaches no runtime, and saying it explicitly
    // is the point.
    for schema in schemas.keys() {
        let Some(registration) = registry.get(schema) else {
            continue;
        };
        if registration.disposition == RuntimeDisposition::Runtime
            && !fragments.contains_key(schema)
            // Only meaningful when the handler otherwise succeeded: a facet that
            // failed validation is already refused, and demanding an artifact
            // from it would bury the real diagnostic under a consequence.
            && !diagnostics.iter().any(Diagnostic::is_error)
        {
            diagnostics.push(
                Diagnostic::error(
                    DiagnosticCode::MalformedProviderBinding,
                    CompileStage::FacetValidation,
                    format!(
                        "schema `{schema}` is registered `Runtime` but lowered no runtime                          artifact, so its authored content would validate and then be ignored"
                    ),
                )
                .fix("call `FacetOutcome::lower` with the value the runtime will consume")
                .fix(
                    "or register the schema `AuthoringOnly`, if reaching no runtime is what it                      means",
                ),
            );
        }
    }

    // A schema that lowers must also define, or it is invisible to the pack's
    // identity. `canonical_bytes` is built from `define`d rows, so a lowering
    // schema with no content would not move the fingerprint, which breaks cache
    // invalidation, packaging, session compatibility and peer comparison.
    //
    // This checks the link, not the canonical form. A handler can still define a
    // row whose canonical string omits a lowered field.
    for schema in fragments.keys() {
        if !defining_schemas.contains(schema) && !diagnostics.iter().any(Diagnostic::is_error) {
            diagnostics.push(
                Diagnostic::error(
                    DiagnosticCode::MalformedProviderBinding,
                    CompileStage::FacetValidation,
                    format!(
                        "schema `{schema}` lowers a runtime artifact and defines no content, so \
                         its authored values reach the game without reaching the pack's identity"
                    ),
                )
                .fix(
                    "call `FacetOutcome::define` with a canonical form covering what was \
                     lowered — one row per authored thing is the usual shape",
                )
                .fix(
                    "the fingerprint is built from defined rows; a schema absent from them can \
                     change the running game without changing the pack",
                ),
            );
        }
    }

    if diagnostics.iter().any(Diagnostic::is_error) {
        return Err(CompileFailure::new(
            CompileStage::FacetValidation,
            diagnostics.into_iter().filter(Diagnostic::is_error).collect(),
        ));
    }

    // A facet may need a capability the manifest never declared — that is a
    // finding about the MANIFEST, and it is checked here rather than at the
    // capability stage because only the handler knows.
    let mut facet_missing: Vec<&CapabilityId> = facet_requirements
        .iter()
        .filter(|capability| !registry.has_capability(capability))
        .collect();
    facet_missing.sort();
    if !facet_missing.is_empty() {
        let diagnostics = facet_missing
            .into_iter()
            .map(|capability| {
                Diagnostic::error(
                    DiagnosticCode::MissingCapability,
                    CompileStage::CapabilityValidation,
                    format!(
                        "authored content needs capability `{capability}`, which this \
                         composition does not install"
                    ),
                )
                .fix(format!(
                    "install `{capability}`, or remove the authored field that needs it"
                ))
                .fix(format!(
                    "declare it in pack.ron's `requires` so this is caught before any facet is \
                     read"
                ))
            })
            .collect();
        return Err(CompileFailure::new(
            CompileStage::CapabilityValidation,
            diagnostics,
        ));
    }
    required.extend(facet_requirements);

    // ── aggregation ──────────────────────────────────────────────────────
    //
    //  NEVER last-wins. Overwriting silently means the content INDEX knows
    // about both sources while the runtime artifact holds only the last one —
    // validation and the running game seeing different content.
    //
    // A schema lowered by several sources must define how its fragments combine,
    // because only it knows whether they union, override, or conflict. A generic
    // merge here would make the compiler guess.
    let mut lowered: BTreeMap<SchemaId, std::sync::Arc<dyn std::any::Any + Send + Sync>> =
        BTreeMap::new();
    let mut aggregation_failures: Vec<Diagnostic> = Vec::new();
    for (schema, parts) in fragments {
        let registration = registry
            .get(&schema)
            .expect("schema resolution proved every source has one");
        let borrowed: Vec<schema::LoweredFragment<'_>> = parts
            .iter()
            .map(|(declared_path, value)| schema::LoweredFragment {
                declared_path,
                value,
            })
            .collect();
        let mut outcome = schema::AggregateOutcome::default();
        match registration.handler.aggregate(&borrowed, &mut outcome) {
            schema::Aggregation::Defined => {
                //  ask THIS handler whether it refused, before its diagnostics
                // join the pile — `aggregation_failures` already holds every
                // earlier schema's, so testing that would let one schema's
                // refusal hide the next one's missing artifact.
                let refused = outcome.failed();
                aggregation_failures.extend(outcome.diagnostics);
                match outcome.lowered {
                    Some(artifact) => {
                        lowered.insert(schema, artifact);
                    }
                    None if refused => {}
                    // Distinct from the `Runtime`-lowered nothing check above — there, no
                    // source lowered at all.
                    None => aggregation_failures.push(
                        Diagnostic::error(
                            DiagnosticCode::MalformedProviderBinding,
                            CompileStage::Aggregation,
                            format!(
                                "schema `{schema}` defines an aggregation that reported no \
                                 problems and published no artifact"
                            ),
                        )
                        .fix("call `AggregateOutcome::lower` with the merged runtime value"),
                    ),
                }
            }
            // No merge rule. One fragment is the artifact; two is the refusal
            // this stage was carved out of.
            schema::Aggregation::Undefined => {
                let mut parts = parts.into_iter();
                let (first_path, first) = parts.next().expect("a schema with no fragments is absent");
                lowered.insert(schema.clone(), first);
                for (declared_path, _) in parts {
                    aggregation_failures.push(
                        Diagnostic::error(
                            DiagnosticCode::ConflictingModuleContribution,
                            CompileStage::Aggregation,
                            format!(
                                "schema `{schema}` is lowered by `{first_path}` and by \
                                 `{declared_path}`, and it has not defined how two of its \
                                 artifacts combine"
                            ),
                        )
                        .in_source(&declared_path)
                        .fix("put this schema's content in ONE source")
                        .fix(
                            "or implement `ContentSchemaHandler::aggregate`: merge the schema's \
                             own fragments, validate the aggregate, lower once",
                        ),
                    );
                }
            }
        }
    }
    if aggregation_failures.iter().any(Diagnostic::is_error) {
        return Err(CompileFailure::new(
            CompileStage::Aggregation,
            aggregation_failures
                .into_iter()
                .filter(Diagnostic::is_error)
                .collect(),
        ));
    }
    diagnostics.extend(aggregation_failures);

    // ── reference resolution ─────────────────────────────────────────────
    let mut resolved_references = Vec::new();
    let mut reference_failures = Vec::new();
    // The generated sources that the read did not find. A reference to a kind
    // that no source defines can point into one of them (a boss names a music
    // track before the music is rendered). Such a reference is not an
    // authoring bug, so it is not checked: one warning for each kind says so.
    let ungenerated: Vec<&str> = draft
        .warnings
        .iter()
        .filter(|warning| warning.code == DiagnosticCode::UngeneratedSource)
        .filter_map(|warning| warning.source.as_deref())
        .collect();
    let mut unchecked: BTreeMap<SchemaId, usize> = BTreeMap::new();
    for pending in &pending_refs {
        let target = pending.target_in(namespace);
        if defined.contains_key(&target) {
            resolved_references.push(ResolvedReference {
                declared_by: pending.declared_by.clone(),
                field: pending.field.to_string(),
                target,
            });
        } else {
            let available: Vec<String> = defined
                .keys()
                .filter(|id| id.schema == pending.schema)
                .map(|id| id.name.clone())
                .collect();
            if available.is_empty() && !ungenerated.is_empty() {
                *unchecked.entry(pending.schema.clone()).or_default() += 1;
                continue;
            }
            let mut diagnostic = pending.unresolved(&available);
            // A name that a generated file does not have can be a typo, or the
            // file can be older than the source that names it. A pack must
            // compile on a checkout that has not made its content again.
            if (!available.is_empty() && !authored_kinds.contains(&pending.schema))
                || (!pending.local && advisory_kinds.contains(&pending.schema.0.as_str()))
            {
                diagnostic.severity = Severity::Warning;
                diagnostics.push(diagnostic);
            } else {
                reference_failures.push(diagnostic);
            }
        }
    }
    for (kind, count) in unchecked {
        diagnostics.push(
            Diagnostic::warning(
                DiagnosticCode::UngeneratedSource,
                CompileStage::ReferenceResolution,
                format!(
                    "{count} reference(s) to `{kind}` are not checked: no source defines a \
                     `{kind}`, and generated sources are absent ({})",
                    ungenerated.join(", ")
                ),
            )
            .fix("make the generated content: scripts/setup/generated_content.sh"),
        );
    }

    // ── asset resolution ─────────────────────────────────────────────────
    let mut prepared_assets: BTreeMap<String, AssetProvenance> = BTreeMap::new();
    for need in &asset_needs {
        let library_file = draft
            .selected_libraries
            .as_ref()
            .and_then(|snapshot| snapshot.files.get(&need.path));
        let library_present = library_file.is_some_and(|file| match &file.data {
            ambition_asset_manager::content_library::LibraryFileData::Native(path) => {
                path.is_file()
            }
            ambition_asset_manager::content_library::LibraryFileData::Embedded(_) => true,
        });
        if library_present || assets.contains(&need.path) {
            let provenance = prepared_assets
                .entry(need.path.clone())
                .or_insert_with(|| AssetProvenance {
                    path: need.path.clone(),
                    root: library_file.filter(|_| library_present).map_or_else(
                        || assets.label(),
                        |file| format!("content://{}", file.library),
                    ),
                    required_by: Vec::new(),
                    dependencies_resolved: false,
                });
            provenance.dependencies_resolved |= need.dependencies_resolved;
            provenance.required_by.push(need.declared_by.clone());
        } else {
            let finding = Diagnostic {
                severity: assets.severity(),
                ..Diagnostic::error(
                    DiagnosticCode::MissingAsset,
                    CompileStage::ReferenceResolution,
                    format!(
                        "`{}` names asset `{}`, which is not present under {}",
                        need.declared_by,
                        need.path,
                        assets.label()
                    ),
                )
            }
            .about(need.declared_by.clone())
            .at_field(need.field)
            .fix(format!("add the file at `{}`", need.path))
            .fix("or point the field at an asset that exists");
            // A warning still travels — on the prepared pack, where a packaging
            // step or a release gate can refuse it later. What it must never do
            // is vanish.
            match finding.severity {
                Severity::Error => reference_failures.push(finding),
                Severity::Warning => diagnostics.push(finding),
            }
        }
    }
    for provenance in prepared_assets.values_mut() {
        provenance.required_by.sort();
        provenance.required_by.dedup();
    }

    if !reference_failures.is_empty() {
        return Err(CompileFailure::new(
            CompileStage::ReferenceResolution,
            reference_failures,
        ));
    }

    // ── conflict detection ───────────────────────────────────────────────
    if !duplicates.is_empty() {
        return Err(CompileFailure::new(
            CompileStage::ConflictDetection,
            duplicates,
        ));
    }
    resolved_references.sort();

    // ── canonical ordering + fingerprint ─────────────────────────────────
    let mut pack = PreparedContentPack {
        id: draft.manifest.id.clone(),
        version: draft.manifest.version.clone(),
        namespace: namespace.clone(),
        libraries: draft.manifest.libraries.clone(),
        root: draft.root.clone(),
        selected_libraries: draft.selected_libraries.clone(),
        sources: prepared_sources,
        collapsed_aliases: draft.collapsed_aliases.clone(),
        required_capabilities: required,
        schemas,
        content: defined,
        assets: prepared_assets,
        resolved_references,
        diagnostics,
        lowered,
        fingerprint: ContentFingerprint(0),
    };
    pack.fingerprint = ContentFingerprint::of(pack.canonical_bytes().as_bytes());
    Ok(pack)
}

/// Read a pack directory and compile it. The whole front door, for the CLI and
/// for a standard test that owns a pack path.
pub fn compile_dir(
    root: impl AsRef<std::path::Path>,
    registry: &SchemaRegistry,
    assets: &dyn AssetSource,
) -> Result<PreparedContentPack, CompileFailure> {
    let draft = ContentPackDraft::read_from_dir(root)?;
    compile(&draft, registry, assets)
}

#[cfg(test)]
mod tests;
