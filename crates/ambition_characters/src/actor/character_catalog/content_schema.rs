//! The character capability's authored-content SCHEMA registration.
//!
//! This is what "a capability contributes authored schemas" means concretely:
//! `ambition_characters` owns the character catalog, so it — not a central
//! content enum, not the compiler — says how a `character_catalog.ron` is read,
//! what identities it mints, which references it needs resolved, and which
//! assets it depends on.
//!
//! ## One file, five identity kinds
//!
//! A catalog file's SCHEMA is `character_catalog`; the identities it defines are
//! `character`, `brain_preset`, `action_set_preset`, `axis_tuning_preset` and
//! `locomotion_preset`.
//! Those are different
//! questions and the distinction earns its keep immediately: a character naming
//! a missing `default_brain` is an [`DiagnosticCode::UnknownPreset`] pointing at
//! a preset kind, so the refusal can list the presets that DO exist rather than
//! the characters.
//!
//! ## One cast, several files
//!
//! A pack states its cast in one file or in several: the shared presets in one,
//! and a file for each character. Each file has the shape of the whole catalog
//! and leaves out the tables it does not add to. The files merge into one
//! [`CharacterCatalogData`], and a name that two files state is refused.
//!
//! ## Presets stay load-bearing
//!
//! `peaceful`, `striker_swipe` and the rest are shared across many rows and are
//! the reason the catalog is not one blob per character. Nothing here flattens
//! them: a preset is content with its own identity, and a character holds a
//! reference to one.

use std::sync::Arc;

use ambition_content_pack::{
    AggregateOutcome, Aggregation, AssetRequirement, CapabilityId, ContentId, ContentKind,
    ContentSchemaHandler, Diagnostic, DiagnosticCode, FacetOutcome, FacetSource, LoweredFragment, PendingRef, RuntimeDisposition, SchemaId, SchemaRegistration,
    SchemaVersion, UnresolvedContentRef,
};

use super::entry::CharacterCatalogData;
use crate::held_items::content_schema::{shot_looks, ProjectileVisualRef};
use super::validator::{findings, Finding, FindingKind, PresetTable};

/// The capability that owns every schema in this module.
pub const CHARACTERS_CAPABILITY: &str = "characters";

/// The authored FILE kind.
pub const CHARACTER_CATALOG_SCHEMA: &str = "character_catalog";
/// One playable/spawnable character.
pub const CHARACTER_SCHEMA: &str = "character";
/// A named brain preset a character's `default_brain` points at.
pub const BRAIN_PRESET_SCHEMA: &str = "brain_preset";
/// A named action-set preset a character's `default_action_set` points at.
pub const ACTION_SET_PRESET_SCHEMA: &str = "action_set_preset";
/// A named movement feel a character's `axis_tuning_preset` points at.
pub const AXIS_TUNING_PRESET_SCHEMA: &str = "axis_tuning_preset";
/// A named gait a character's `locomotion_preset` points at.
pub const LOCOMOTION_PRESET_SCHEMA: &str = "locomotion_preset";

/// The schema version this handler reads. Bump it when the authored shape
/// changes meaning, never when a field is merely added with a default.
pub const CHARACTER_CATALOG_VERSION: SchemaVersion = SchemaVersion(2);

/// Typed reference markers, for shipped Rust consumers.
///
/// Both were silent.
pub struct Character;
impl ContentKind for Character {
    const SCHEMA: &'static str = CHARACTER_SCHEMA;
    const NOUN: &'static str = "character";
}

/// Zero-sized schema marker used by content-pack validation to resolve brain
/// preset references. `Facet` distinguishes this checker from authored reference
/// value types.
pub struct BrainPresetRefFacet;
impl ContentKind for BrainPresetRefFacet {
    const SCHEMA: &'static str = BRAIN_PRESET_SCHEMA;
    const NOUN: &'static str = "brain preset";
}

pub struct ActionSetPresetRef;
impl ContentKind for ActionSetPresetRef {
    const SCHEMA: &'static str = ACTION_SET_PRESET_SCHEMA;
    const NOUN: &'static str = "action-set preset";
}

struct CharacterCatalogSchema;

impl ContentSchemaHandler for CharacterCatalogSchema {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let catalog = match facet.parse::<CharacterCatalogData>() {
            Ok(catalog) => catalog,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };
        declare(facet, &catalog, out);
        // LOWER: the runtime reads this instead of parsing the same bytes a
        // second time. Only published when the facet is clean — a caller must
        // never receive a runtime value out of a pack that was refused.
        if !out.failed() {
            out.lower(catalog);
        }
    }

    fn aggregate(&self, fragments: &[LoweredFragment<'_>], out: &mut AggregateOutcome) -> Aggregation {
        aggregate(fragments, out);
        Aggregation::Defined
    }
}

fn preset_id(facet: &FacetSource<'_>, schema: &str, name: &str) -> ContentId {
    ContentId::new(facet.namespace, &SchemaId::new(schema), name)
}

fn declare(facet: &FacetSource<'_>, catalog: &CharacterCatalogData, out: &mut FacetOutcome) {
    for (name, preset) in &catalog.brain_presets {
        out.define(
            preset_id(facet, BRAIN_PRESET_SCHEMA, name),
            canonical(preset),
        );
    }
    for (name, preset) in &catalog.action_set_presets {
        let id = preset_id(facet, ACTION_SET_PRESET_SCHEMA, name);
        out.define(id.clone(), canonical(preset));
        if let Some(super::entry::RangedPreset::Weapon(shot)) = &preset.ranged {
            for look in shot_looks(shot.visual.as_deref(), shot.charge.as_ref(), &id) {
                out.refer(look);
            }
        }
    }
    for (name, preset) in &catalog.axis_tuning_presets {
        out.define(
            preset_id(facet, AXIS_TUNING_PRESET_SCHEMA, name),
            canonical(preset),
        );
    }
    for (name, preset) in &catalog.locomotion_presets {
        out.define(
            preset_id(facet, LOCOMOTION_PRESET_SCHEMA, name),
            canonical(preset),
        );
    }

    for (name, entry) in &catalog.characters {
        let id = preset_id(facet, CHARACTER_SCHEMA, name);
        if let Some(motion) = &entry.motion {
            let mut diagnostic = facet.diagnostic(DiagnosticCode::MalformedSource,
                format!("character {name}, kernel {}: choose either motion or momentum", motion.kernel));
            if entry.momentum.is_none() {
                diagnostic.message = format!("character {name}, kernel {}: checked when the game starts", motion.kernel);
                diagnostic.severity = ambition_content_pack::Severity::Warning;
            }
            out.report(diagnostic.about(id.clone()).at_field("motion"));
        }
        out.define(id.clone(), canonical(entry));
        if let Some(held) = &entry.held_item {
            out.refer(crate::held_items::content_schema::held_item_ref(held, id.clone(), "held_item"));
        }
        if let Some(look) = entry.ranged_vfx.as_deref().filter(|look| !look.is_empty()) {
            out.refer(UnresolvedContentRef::<ProjectileVisualRef>::new(look).pending(id.clone(), "ranged_vfx"));
        }

        // A row with no sheet can have the default one of its game. An empty
        // path is not asked of the asset
        // resolver: "" resolves to the asset root itself on most filesystems,
        // so a missing-asset check would pass on the one value that is
        // certainly wrong.
        let portrait = entry.portrait.as_ref();
        for (field, path) in [
            ("manifest", Some(&entry.manifest)),
            ("portrait.image", portrait.map(|portrait| &portrait.image)),
            ("portrait.manifest", portrait.map(|portrait| &portrait.manifest)),
        ] {
            if let Some(path) = path.filter(|path| !path.trim().is_empty()) {
                out.need_asset(AssetRequirement::new(path, id.clone(), field));
            }
        }
    }

    // The row rules are the validator's; this shows each one as a pack
    // diagnostic, and a preset reference as a pack reference. A rule that reads
    // more than its own row waits for the merged cast ([`aggregate`]).
    for finding in findings(catalog) {
        if needs_the_whole_cast(&finding.kind) {
            continue;
        }
        let id = preset_id(facet, CHARACTER_SCHEMA, finding.character);
        if let FindingKind::Reference { table, name } = finding.kind {
            // LOCAL: the preset is authored in this same pack, so an unknown one
            // is a typo, not a missing dependency, and the fix line says "define
            // it here", not "install another pack".
            if let Some((schema, noun)) = preset_schema(table) {
                out.refer(PendingRef::new(SchemaId::new(schema), name, noun, id, finding.field).local());
            }
            continue;
        }
        let field = finding.field;
        out.report(refusal(finding, &|code, message| facet.diagnostic(code, message)).about(id).at_field(field));
    }
}

/// Whether a rule reads facts that another file of the cast can state: another
/// row's name, a shared policy, or the fragments and hit tags of a death tree.
fn needs_the_whole_cast(kind: &FindingKind<'_>) -> bool {
    match kind {
        FindingKind::SharedDisplayName { .. } | FindingKind::Tree { .. } => true,
        FindingKind::Reference { table, .. } => preset_schema(*table).is_none(),
        FindingKind::Empty
        | FindingKind::BothStated { .. }
        | FindingKind::Needs { .. }
        | FindingKind::OutOfRange { .. } => false,
    }
}

/// The diagnostic that shows `finding`; `make` starts it at the reader's stage.
fn refusal(finding: Finding<'_>, make: &dyn Fn(DiagnosticCode, String) -> Diagnostic) -> Diagnostic {
    let Finding { character, field, kind } = finding;
    match kind {
        // A shared policy is not a content identity of its own, so an unknown
        // name is refused here and not by the pack's reference resolution.
        FindingKind::Reference { table, name } => make(
            DiagnosticCode::UnknownPreset,
            format!(
                "character `{character}` names `{name}` in `{field}`, which `{}` does not state",
                table.field()
            ),
        )
        .fix(format!("state it in `{}`, or name one that is there", table.field())),
        FindingKind::Needs { needed, why } => make(
            DiagnosticCode::MalformedSource,
            format!("character `{character}` states `{field}` without `{needed}`"),
        )
        .fix(format!("state `{needed}` too, or drop `{field}`: {why}")),
        FindingKind::OutOfRange { rule } => make(
            DiagnosticCode::MalformedSource,
            format!("character `{character}` states a `{field}` that cannot be built"),
        )
        .fix(rule.to_string()),
        FindingKind::Tree { problem } => make(
            DiagnosticCode::MalformedSource,
            format!("character `{character}` states a `{field}` tree that cannot be evaluated"),
        )
        .fix(problem),
        FindingKind::BothStated { inline_field, what } => make(
            DiagnosticCode::MalformedSource,
            format!("character `{character}` states both `{inline_field}` and `{field}`"),
        )
        .fix(format!("state one {what}: the named one, or the row's own `{inline_field}`")),
        FindingKind::Empty => {
            let diagnostic = make(
                DiagnosticCode::MalformedProviderBinding,
                format!("character `{character}` has an empty `{field}`"),
            );
            match field {
                "manifest" => diagnostic.fix("point it at a sheet, or remove the character"),
                "display_name" => diagnostic,
                _ => diagnostic.fix("fill all three portrait fields, or drop `portrait` entirely"),
            }
        }
        // One display name owned by two ids is an authority conflict: every
        // surface that shows a name has to pick, and they will not all pick the
        // same one.
        FindingKind::SharedDisplayName { first, display } => make(
            DiagnosticCode::ConflictingModuleContribution,
            format!("characters `{first}` and `{character}` share display_name `{display}`"),
        )
        .fix(
            "give one of them its own name — a display name is how a player identifies a \
             character, so two owners is a conflict, not a duplicate",
        ),
    }
}

/// One cast from every file, in manifest order, and the rules that read all of it.
fn aggregate(fragments: &[LoweredFragment<'_>], out: &mut AggregateOutcome) {
    let mut cast = CharacterCatalogData::default();
    let mut stated_in = std::collections::BTreeMap::new();
    for fragment in fragments {
        let Some(part) = fragment.get::<CharacterCatalogData>() else { continue };
        for id in part.characters.keys() {
            stated_in.entry(id.clone()).or_insert(fragment.declared_path);
        }
        for name in cast.merge(part.clone()) {
            out.report(
                AggregateOutcome::refusal(
                    DiagnosticCode::DuplicateIdentity,
                    format!("`{name}` is stated by this file and by an earlier file of the cast"),
                )
                .in_source(fragment.declared_path)
                .fix("state it in one file"),
            );
        }
    }
    for (id, problem) in cast.resolve_heights() {
        out.report(
            AggregateOutcome::refusal(DiagnosticCode::MalformedSource, format!("character `{id}`: {problem}"))
                .in_source(stated_in.get(&id).copied().unwrap_or_default())
                .at_field("height_cm"),
        );
    }
    for finding in findings(&cast) {
        if !needs_the_whole_cast(&finding.kind) {
            continue;
        }
        if let FindingKind::Reference { table, name } = finding.kind {
            if table.contains(&cast, name) {
                continue;
            }
        }
        let field = finding.field;
        let source = stated_in.get(finding.character).copied().unwrap_or_default();
        out.report(refusal(finding, &|code, message| AggregateOutcome::refusal(code, message)).in_source(source).at_field(field));
    }
    if !out.failed() {
        out.lower(cast);
    }
}

/// The content identity kind a preset table mints, with its noun, or `None`
/// for a table whose entries are not content identities of their own.
fn preset_schema(table: PresetTable) -> Option<(&'static str, &'static str)> {
    match table {
        PresetTable::Character => Some((CHARACTER_SCHEMA, "character")),
        PresetTable::Brain => Some((BRAIN_PRESET_SCHEMA, "brain preset")),
        PresetTable::ActionSet => Some((ACTION_SET_PRESET_SCHEMA, "action-set preset")),
        PresetTable::AxisTuning => Some((AXIS_TUNING_PRESET_SCHEMA, "axis-tuning preset")),
        PresetTable::Locomotion => Some((LOCOMOTION_PRESET_SCHEMA, "locomotion preset")),
        PresetTable::AutonomousProfile => None,
    }
}

/// The canonical form an entry contributes to the pack fingerprint.
///
/// Round-tripped through RON rather than hashing the authored bytes: reflowing
/// a comment or reordering two fields must NOT move the fingerprint, and
/// changing a value must. Only the type knows which differences are semantic.
fn canonical<T: serde::Serialize>(value: &T) -> String {
    ron::ser::to_string(value).unwrap_or_else(|error| format!("<uncanonicalizable: {error}>"))
}

/// The catalog a prepared pack lowered to, if it carries one.
///
/// This is the runtime's load path. `ambition_content` composes its cast from
/// here rather than from its own `parse_catalog`, so the bytes the compiler
/// validated and the bytes the game runs are the same read.
pub fn lowered_catalog(
    pack: &ambition_content_pack::PreparedContentPack,
) -> Option<&CharacterCatalogData> {
    pack.lowered::<CharacterCatalogData>(&SchemaId::new(CHARACTER_CATALOG_SCHEMA))
}

/// The character capability's registration, for a composition to install.
pub fn character_catalog_schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(CHARACTER_CATALOG_SCHEMA),
        version: CHARACTER_CATALOG_VERSION,
        capability: CapabilityId::new(CHARACTERS_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "A character roster with its shared brain and action-set presets. Defines \
              `character`, `brain_preset` and `action_set_preset` identities.",
        handler: Arc::new(CharacterCatalogSchema),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_content_pack::{
        compile, AssetsUnchecked, CompileStage, ContentPackDraft, ContentPackManifest, FixedAssets,
        ModuleNamespace, PackId, PackVersion, SchemaRegistry, SourceDeclaration,
    };

    const SMALL_CATALOG: &str = r#"(
        brain_presets: { "peaceful": StandStill },
        action_set_presets: { "striker_swipe": (move_style: Walk) },
        characters: {
            "mole": (
                display_name: "Mole",
                manifest: "mole.ron",
                tier: MainHall,
                body_kind: Standard,
                composition: None,
                default_brain: "peaceful",
                default_action_set: "striker_swipe",
                tags: [],
            ),
        },
    )"#;

    fn registry() -> SchemaRegistry {
        let mut registry = SchemaRegistry::new();
        registry
            .register(character_catalog_schema())
            .expect("fresh registry");
        registry
    }

    fn draft(name: &str, catalog: &str) -> ContentPackDraft {
        let root = std::env::temp_dir().join(format!("ambition_character_schema_test/{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp dir");
        std::fs::write(root.join("catalog.ron"), catalog).expect("write catalog");
        ContentPackDraft::read_manifest(
            root,
            ContentPackManifest {
            libraries: Vec::new(),
                id: PackId("test_cast".into()),
                version: PackVersion("1.0.0".into()),
                namespace: ModuleNamespace("test".into()),
                requires: Vec::new(),
                sources: vec![SourceDeclaration {
                    library: None, path: "catalog.ron".into(),
                    schema: SchemaId::new(CHARACTER_CATALOG_SCHEMA),
                    version: CHARACTER_CATALOG_VERSION,
                }],
            },
        )
        .expect("draft reads")
    }

    /// Each row rule, broken once, is refused by both readers, at the field the
    /// rule names. The rules are one list (`validator::findings`); this holds
    /// each reader to showing every kind of finding in it.
    #[test]
    fn every_row_rule_is_refused_by_both_readers_at_its_field() {
        const ROWS: &str = r#"(
            autonomous_profiles: { "striker": (template: Smash) },
            axis_tuning_presets: { "classic": () },
            locomotion_presets: { "hall_walk": (run_speed: 210.0, move_style: Walk) },
            brain_presets: { "peaceful": StandStill },
            action_set_presets: { "striker_swipe": (move_style: Walk) },
            characters: {
                "mole": (
                    display_name: "Mole", manifest: "mole.ron",
                    tier: MainHall, body_kind: Standard, composition: None,
                    default_brain: "peaceful", default_action_set: "striker_swipe", tags: [],
                    MORE
                ),
                "vole": (
                    display_name: "Vole", manifest: "vole.ron",
                    tier: MainHall, body_kind: Standard, composition: None,
                    default_brain: "peaceful", default_action_set: "striker_swipe", tags: [],
                ),
            },
        )"#;
        // (case, the mole row's text replaced, its replacement, the field refused)
        let cases: &[(&str, &str, &str, &str)] = &[
            ("empty_name", r#""Mole""#, r#""""#, "display_name"),
            ("shared_name", r#""Mole""#, r#""Vole""#, "display_name"),
            ("manifest_not_ron", r#""mole.ron""#, r#""mole.json""#, "manifest"),
            (
                "partial_portrait",
                "MORE",
                r#"portrait: Some((image: "", manifest: "p.ron", default_clip: "idle")),"#,
                "portrait.image",
            ),
            (
                "unknown_brain",
                r#"default_brain: "peaceful""#,
                r#"default_brain: "peacful""#,
                "default_brain",
            ),
            (
                "unknown_action_set",
                r#"default_action_set: "striker_swipe""#,
                r#"default_action_set: "striker_swip""#,
                "default_action_set",
            ),
            (
                "unknown_feel",
                "MORE",
                r#"axis_tuning_preset: Some("modern"),"#,
                "axis_tuning_preset",
            ),
            (
                "two_feels",
                "MORE",
                r#"axis_tuning_preset: Some("classic"), axis_tuning: Some(()),"#,
                "axis_tuning_preset",
            ),
            (
                "unknown_gait",
                "MORE",
                r#"locomotion_preset: Some("run"),"#,
                "locomotion_preset",
            ),
            (
                "two_gaits",
                "MORE",
                r#"locomotion_preset: Some("hall_walk"), locomotion: Some((run_speed: 1.0, move_style: Walk)),"#,
                "locomotion_preset",
            ),
            (
                "swims_and_drowns",
                "MORE",
                "abilities: Some([Walk, Swim]), in_water: Some(Drowns),",
                "in_water",
            ),
            (
                // With no brain beside it: that is refused first, and at another field.
                "unknown_policy",
                r#"default_brain: "peaceful""#,
                r#"default_brain: "", named_autonomous_profile: Some("brute")"#,
                "named_autonomous_profile",
            ),
            (
                "two_policies",
                "MORE",
                r#"named_autonomous_profile: Some("striker"), autonomous_profile: Some((template: Smash)),"#,
                "named_autonomous_profile",
            ),
            (
                "unknown_provoked",
                "MORE",
                r#"provoked_profile: Some("brute"),"#,
                "provoked_profile",
            ),
            (
                "unknown_ancestor",
                "MORE",
                r#"derived_from: Some("shrew"),"#,
                "derived_from",
            ),
            (
                "two_hurtboxes",
                "MORE",
                r#"posed_body: Some(OwnHeight), hurtboxes: Some((default: None)), hurtbox_insets: Some((left: 0.1, right: 0.1, top: 0.1, bottom: 0.1)),"#,
                "hurtbox_insets",
            ),
            (
                "insets_without_a_body",
                "MORE",
                r#"hurtbox_insets: Some((left: 0.1, right: 0.1, top: 0.1, bottom: 0.1)),"#,
                "hurtbox_insets",
            ),
            (
                "insets_leave_no_box",
                "MORE",
                r#"posed_body: Some(OwnHeight), hurtbox_insets: Some((left: 0.6, right: 0.4, top: 0.1, bottom: 0.1)),"#,
                "hurtbox_insets",
            ),
            (
                "negative_inset",
                "MORE",
                r#"posed_body: Some(OwnHeight), hurtbox_insets: Some((left: -0.1, right: 0.1, top: 0.1, bottom: 0.1)),"#,
                "hurtbox_insets",
            ),
        ];

        // The control: the rows as written break no rule in either reader.
        let clean = ROWS.replace("MORE", "");
        assert_eq!(
            super::super::validator::validate(&super::super::loader::try_parse_catalog(&clean).expect("parses")),
            Vec::<String>::new()
        );
        compile(&draft("rule_control", &clean), &registry(), &AssetsUnchecked)
            .expect("the control compiles");

        for (case, from, to, field) in cases {
            let text = ROWS.replacen(from, to, 1).replace("MORE", "");
            assert_ne!(text, clean, "case `{case}` changed nothing");
            let lines = super::super::validator::validate(&super::super::loader::try_parse_catalog(&text).expect("parses"));
            assert!(
                lines.iter().any(|line| line.contains(field)),
                "the RON reader did not refuse `{case}` at `{field}`: {lines:?}"
            );
            let failure = compile(&draft(&format!("rule_{case}"), &text), &registry(), &AssetsUnchecked)
                .expect_err(case);
            assert!(
                failure
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.field.as_deref() == Some(*field)),
                "the pack compiler did not refuse `{case}` at `{field}`:\n{}",
                failure.render()
            );
        }
    }

    #[test]
    fn a_compiled_pack_carries_the_catalog_the_runtime_will_load() {
        // The row this closes: before it, the compiler proved the content
        // correct and the game parsed the same file again through a different
        // function. Two readers of one file, with nothing guaranteeing they
        // agreed.
        let draft = draft("lowering", SMALL_CATALOG);
        let pack = compile(&draft, &registry(), &AssetsUnchecked).expect("compiles");
        let catalog = lowered_catalog(&pack).expect("a Runtime schema lowers its artifact");
        assert!(catalog.characters.contains_key("mole"));
        assert!(catalog.brain_presets.contains_key("peaceful"));
        assert_eq!(
            catalog.characters["mole"].display_name, "Mole",
            "the runtime value is the one the compiler validated, not a re-parse"
        );
    }

    #[test]
    fn a_refused_pack_hands_out_no_runtime_value() {
        //  the direction that matters. A caller must never get a usable
        // catalog out of a pack that failed — that is how invalid content
        // reaches a running game while a validator says it refused.
        let draft = draft(
            "refused_lowering",
            &SMALL_CATALOG.replace(r#"tags: [],"#, r#"tags: [], favourite_snack: "worms","#),
        );
        assert!(compile(&draft, &registry(), &AssetsUnchecked).is_err());
    }

    #[test]
    fn one_catalog_file_mints_three_kinds_of_identity() {
        let draft = draft("three_kinds", SMALL_CATALOG);
        let pack = compile(
            &draft,
            &registry(),
            &FixedAssets::new(["mole.png", "mole.ron"]),
        )
        .expect("a well-formed catalog compiles");

        let ids: Vec<String> = pack.content.keys().map(ToString::to_string).collect();
        assert_eq!(
            ids,
            vec![
                "test:action_set_preset/striker_swipe",
                "test:brain_preset/peaceful",
                "test:character/mole",
            ],
            "a character, and the two shared presets it points at, are three identities"
        );
        // Both preset references resolved, and they are recorded so an
        // inspector can answer "which authored value supplied this".
        assert_eq!(pack.resolved_references.len(), 2);
        assert!(
            pack.resolve::<Character>("mole").is_some()
                && pack.resolve::<BrainPresetRefFacet>("peaceful").is_some()
        );
        assert!(
            pack.resolve::<Character>("peaceful").is_none(),
            "a preset is not a character — the typed ref is what stops that being a runtime \
             lookup that silently misses"
        );
    }

    #[test]
    fn a_character_naming_a_preset_that_does_not_exist_is_refused_as_a_preset() {
        let draft = draft(
            "missing_preset",
            &SMALL_CATALOG.replace(
                r#"default_brain: "peaceful""#,
                r#"default_brain: "peacful""#,
            ),
        );
        let failure = compile(&draft, &registry(), &AssetsUnchecked).expect_err("refused");
        assert_eq!(failure.stage, CompileStage::ReferenceResolution);
        assert!(failure.has(DiagnosticCode::UnknownPreset));
        assert!(
            failure.render().contains("did you mean `peaceful`?"),
            "the refusal answers the typo:\n{}",
            failure.render()
        );
    }

    #[test]
    fn a_missing_sprite_manifest_is_refused_and_names_the_character() {
        let draft = draft("missing_sheet", SMALL_CATALOG);
        compile(&draft, &registry(), &FixedAssets::new(["mole.ron"]))
            .expect("the manifest owns its image paths");
        let failure = compile(&draft, &registry(), &FixedAssets::new([] as [&str; 0]))
            .expect_err("mole.ron is absent");
        assert_eq!(failure.stage, CompileStage::ReferenceResolution);
        let diagnostic = failure.diagnostics.iter()
            .find(|d| d.code == DiagnosticCode::MissingAsset).expect("the asset failure");
        assert!(diagnostic.message.contains("mole.ron"));
        assert_eq!(diagnostic.subject.as_ref().map(ToString::to_string),
            Some("test:character/mole".to_string()));
        assert_eq!(diagnostic.field.as_deref(), Some("manifest"));
    }

    /// A row states its sheet one time, as `manifest`. A row that also states
    /// the image path is refused at that field, so a pack written for the
    /// old schema hears about it at admission.
    #[test]
    fn a_row_that_states_its_sheet_image_too_is_refused() {
        let draft = draft(
            "stated_sheet",
            &SMALL_CATALOG.replace(
                r#"manifest: "mole.ron","#,
                r#"spritesheet: "mole.png", manifest: "mole.ron","#,
            ),
        );
        let failure = compile(&draft, &registry(), &AssetsUnchecked).expect_err("refused");
        assert!(failure.has(DiagnosticCode::UnknownField), "{:?}", failure.codes());
        assert!(failure.render().contains("spritesheet"), "{}", failure.render());
    }

    #[test]
    fn two_characters_sharing_one_display_name_is_an_authority_conflict() {
        let two = SMALL_CATALOG.replace(
            r#""mole": ("#,
            r#""vole": (
                display_name: "Mole",
                manifest: "mole.ron",
                tier: MainHall,
                body_kind: Standard,
                composition: None,
                default_brain: "peaceful",
                default_action_set: "striker_swipe",
                tags: [],
            ),
            "mole": ("#,
        );
        let draft = draft("shared_display_name", &two);
        let failure = compile(&draft, &registry(), &AssetsUnchecked).expect_err("refused");
        // The cast is one file for each character, so a shared name shows where
        // the files come together.
        assert_eq!(failure.stage, CompileStage::Aggregation);
        assert!(failure.has(DiagnosticCode::ConflictingModuleContribution));
    }

    #[test]
    fn an_authored_field_the_schema_does_not_consume_is_refused() {
        let draft = draft(
            "unknown_field",
            &SMALL_CATALOG.replace(r#"tags: [],"#, r#"tags: [], favourite_snack: "worms","#),
        );
        let failure = compile(&draft, &registry(), &AssetsUnchecked).expect_err("refused");
        assert_eq!(failure.stage, CompileStage::FacetValidation);
        assert!(
            failure.has(DiagnosticCode::UnknownField),
            "an unconsumed field is the most expensive content bug there is — everything looks \
             authored and nothing happens: {:?}",
            failure.codes()
        );
    }
}
