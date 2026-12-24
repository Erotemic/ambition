//! ⭐ THESE TEST THE SCHEMA, NOT THE VALIDATOR. `EntityCatalogDoc::validate` has
//! its own probes in `ambition_entity_catalog`; what is asked here is whether a
//! document the TYPE calls broken is one the COMPILER refuses, and whether a pack
//! that compiles hands the runtime the value it validated rather than the bytes
//! again.
//!
//! ⛔ No temp directory. `ContentPackDraft::from_sources` is the same road a
//! shipped pack takes with its embedded text.

use super::*;
use ambition_content_pack::{
    compile, AssetsUnchecked, CompileFailure, ContentPackDraft, ContentPackManifest,
    ModuleNamespace, PackId, PackVersion, SchemaRegistry, SourceDeclaration,
};

/// One character with one real move, authored the way a shipped table is: a
/// verb bound to a move id, a three-phase timeline, and the Active window
/// carrying the volume.
const A_FIGHTER: &str = r#"(
    schema_version: 1,
    entities: [
        (
            id: "test_duelist",
            contracts: (
                moveset: Some((
                    verbs: { "attack": "swat" },
                    moves: [
                        (
                            id: "swat",
                            clip: (clip: "slash"),
                            duration_s: 0.68,
                            windows: [
                                (start_s: 0.0, end_s: 0.28, tag: Startup, volumes: []),
                                (start_s: 0.28, end_s: 0.36, tag: Active, volumes: [
                                    (shape: Rect(offset: (28.0, 0.0), half_extents: (14.0, 10.0)),
                                     damage: 7, knockback: 40.0),
                                ]),
                                (start_s: 0.36, end_s: 0.68, tag: Recovery, volumes: []),
                            ],
                        ),
                    ],
                )),
            ),
        ),
    ],
)"#;

fn registry() -> SchemaRegistry {
    let mut registry = SchemaRegistry::new();
    registry.register(moveset_schema()).expect("fresh registry");
    registry
}

fn draft(files: &[(&str, &str)]) -> ContentPackDraft {
    ContentPackDraft::from_sources(
        ContentPackManifest {
            libraries: Vec::new(),
            id: PackId("test_moves".into()),
            version: PackVersion("1.0.0".into()),
            namespace: ModuleNamespace("test".into()),
            requires: Vec::new(),
            sources: files
                .iter()
                .map(|(path, _)| SourceDeclaration {
                    library: None, path: (*path).to_string(),
                    schema: SchemaId::new(MOVESET_SCHEMA),
                    version: MOVESET_VERSION,
                })
                .collect(),
        },
        files
            .iter()
            .map(|(path, text)| ((*path).to_string(), (*text).to_string())),
    )
    .expect("draft reads")
}

fn accept(files: &[(&str, &str)]) -> ambition_content_pack::PreparedContentPack {
    compile(&draft(files), &registry(), &AssetsUnchecked).expect("this pack must compile")
}

fn refuse(files: &[(&str, &str)]) -> CompileFailure {
    compile(&draft(files), &registry(), &AssetsUnchecked).expect_err("this pack must be refused")
}

/// ⛔ THE VERB SURVIVES, ASSERTED SEPARATELY FROM THE MOVE. A section carrying
/// only the move list would pass every other arm here and deliver a fighter
/// whose buttons are unbound — "the table loaded" being false in exactly the
/// half that matters.
#[test]
fn a_compiled_pack_carries_the_move_table_the_runtime_will_load() {
    let pack = accept(&[("moves/duelist.ron", A_FIGHTER)]);
    let table = lowered_movesets(&pack).expect("a Runtime schema lowers its artifact");
    assert_eq!(table.len(), 1);
    let contract = table
        .get("test_duelist")
        .expect("the table is keyed by the entity the document names");
    assert_eq!(
        contract.verbs.get("attack").map(String::as_str),
        Some("swat"),
        "the moves arrived and the press that plays them did not"
    );
    assert_eq!(contract.moves.len(), 1);
    assert_eq!(contract.moves[0].duration_s, 0.68);
}

/// ⭐ THE ARM THAT MAKES THE ONE ABOVE MEAN SOMETHING: an edited TIMING reaches
/// the runtime value. Without it a handler that lowered a constant would pass.
#[test]
fn an_edited_timing_reaches_the_lowered_table() {
    let edited = A_FIGHTER.replace("duration_s: 0.68", "duration_s: 0.92").replace(
        "(start_s: 0.36, end_s: 0.68, tag: Recovery",
        "(start_s: 0.36, end_s: 0.92, tag: Recovery",
    );
    assert_ne!(edited, A_FIGHTER, "the edit applied to the fixture");
    let pack = accept(&[("moves/duelist.ron", &edited)]);
    assert_eq!(
        lowered_movesets(&pack).expect("lowers")["test_duelist"].moves[0].duration_s,
        0.92,
        "the compiler handed back a value it did not read from this file"
    );
}

/// ⛔⛔ THE REASON THIS HANDLER OWNS NO VALIDATOR. `UnknownVerbMove` is
/// `EntityCatalogDoc::validate`'s, it predates this module, and the only thing
/// added here is a pack that ASKS it. A verb bound to a move that does not exist
/// is a press that plays nothing — which reads in a playtest as "the button is
/// broken" rather than as a line number.
#[test]
fn a_verb_bound_to_a_move_that_does_not_exist_is_refused() {
    let broken = A_FIGHTER.replace(r#""attack": "swat""#, r#""attack": "nothing""#);
    assert_ne!(broken, A_FIGHTER, "the edit applied to the fixture");
    let failure = refuse(&[("moves/duelist.ron", &broken)]);
    let rendered = failure.to_string();
    assert!(
        rendered.contains("nothing"),
        "the refusal does not name the unresolved verb target:\n{rendered}"
    );
}

/// ⛔ AND THE CONTROL: the same file with the verb intact COMPILES. Without this
/// the arm above would pass for a handler that refused every document.
#[test]
fn the_same_file_with_its_verb_intact_compiles() {
    accept(&[("moves/duelist.ron", A_FIGHTER)]);
}

/// ⛔ NOT LAST-WINS. Two files claiming one character is a question with two
/// answers, and picking one silently is how a fighter swings with the values
/// somebody meant to delete.
///
/// ⭐⭐ **AND THE THING THAT REFUSES IT IS THE COMPILER'S CONFLICT-DETECTION
/// STAGE, NOT THIS SCHEMA.** I wrote a collision arm in `aggregate` and the
/// poison left this test GREEN without it: because the handler `define`s a
/// content id per entity, `compile` catches the second claim before aggregation
/// runs, and names both files. ⇒ What this arm guards is that the handler still
/// DEFINES an id per character — remove the `out.define` and the duplicate goes
/// through.
#[test]
fn two_files_claiming_one_character_are_refused() {
    let failure = refuse(&[
        ("moves/duelist.ron", A_FIGHTER),
        ("moves/duelist_copy.ron", A_FIGHTER),
    ]);
    let rendered = failure.to_string();
    assert!(
        rendered.contains("test_duelist") && rendered.contains("duelist_copy"),
        "the refusal does not name both files:\n{rendered}"
    );
}

/// ⭐ AND TWO DIFFERENT CHARACTERS SHARE ONE TABLE — the aggregate runs for one
/// source too, so the artifact's TYPE does not depend on how many files an
/// author happened to write.
#[test]
fn two_characters_share_one_table() {
    let second = A_FIGHTER.replace("test_duelist", "test_gunner");
    let pack = accept(&[
        ("moves/duelist.ron", A_FIGHTER),
        ("moves/gunner.ron", &second),
    ]);
    let table = lowered_movesets(&pack).expect("lowers");
    assert_eq!(table.len(), 2);
    assert!(table.contains_key("test_duelist") && table.contains_key("test_gunner"));
}

/// ⛔⛤ **`schema_version` WAS WRITTEN THIRTEEN TIMES AND READ NOWHERE.**
/// `EntityCatalogDoc::validate` never looked at it and no parse path compared
/// it, so the field could not refuse anything — the silent misread a version
/// number exists to prevent. This arm is its first reader.
#[test]
fn a_document_from_another_schema_version_is_refused() {
    let future = A_FIGHTER.replace("schema_version: 1", "schema_version: 2");
    assert_ne!(future, A_FIGHTER, "the edit applied to the fixture");
    let failure = refuse(&[("moves/duelist.ron", &future)]);
    assert!(
        failure.to_string().contains("schema_version"),
        "the refusal does not say what was wrong:\n{failure}"
    );
}

/// ⛔ A FILE THAT AUTHORS NO MOVE TABLE. It parses and it validates, and it
/// contributes nothing — which reads downstream as "this character has no moves"
/// rather than as "somebody declared the wrong file".
#[test]
fn a_document_with_no_move_contract_at_all_is_refused() {
    const NO_MOVES: &str = r#"(
    schema_version: 1,
    entities: [ ( id: "test_crate", contracts: (body: Some((half_extents: (16.0, 16.0)))) ) ],
)"#;
    let failure = refuse(&[("moves/crate.ron", NO_MOVES)]);
    assert!(
        failure.to_string().contains("no move contract"),
        "the refusal does not say what was wrong:\n{failure}"
    );
}

/// ⛔⛤ **A TYPO THAT DISPLACES A REQUIRED FIELD IS CAUGHT, AND THAT IS NOT THE
/// SAME CLAIM AS "UNKNOWN FIELDS ARE CAUGHT".** `duration_sec` is refused
/// because `duration_s` then went MISSING, not because anything noticed the
/// field nobody consumes. My first version of this arm asserted the second
/// sentence from the first one's evidence.
#[test]
fn a_typo_that_displaces_a_required_field_is_refused() {
    let typo = A_FIGHTER.replace("duration_s: 0.68", "duration_sec: 0.68");
    assert_ne!(typo, A_FIGHTER, "the edit applied to the fixture");
    let failure = refuse(&[("moves/duelist.ron", &typo)]);
    let rendered = failure.to_string();
    assert!(
        rendered.contains("duration_s"),
        "the refusal does not name the field:\n{rendered}"
    );
}

/// ⛔⛔ **AN UNKNOWN FIELD THAT DISPLACES NOTHING IS A REFUSAL.**
/// `ContentSchemaHandler::check` says it in its own words — *"a handler MUST
/// report an authored field it does not consume. Serde's `deny_unknown_fields`
/// is the cheapest way to get this right; rolling your own field walk and
/// forgetting is how a typo becomes a mechanic that silently never fires."*
///
/// ⛔⛤ **AND IT WAS NOT MET WHEN THIS MODULE WAS WRITTEN. MEASURED 2026-09-11:**
/// exactly ONE of the forty `Deserialize` derives in `ambition_entity_catalog`
/// carried `deny_unknown_fields`, and no type on the move timeline was it — so
/// `nonsense_field: 3` beside a correct `duration_s` compiled clean. The twelve
/// types reachable from an `EntityCatalogDoc` carry it now, which is why this
/// arm is a refusal rather than the note recording a gap that it started as.
///
/// ⚠ NOT THE SAME CLAIM AS THE ARM ABOVE, and reading them as one is the error
/// this pair exists to prevent: a typo that DISPLACES a required field is caught
/// by the missing field, whatever any derive says.
#[test]
fn an_unknown_field_that_displaces_nothing_is_refused() {
    let extra = A_FIGHTER.replace(
        "duration_s: 0.68,",
        "duration_s: 0.68,\n                            nonsense_field: 3,",
    );
    assert_ne!(extra, A_FIGHTER, "the edit applied to the fixture");
    let rendered = refuse(&[("moves/duelist.ron", &extra)]).to_string();
    assert!(
        rendered.contains("nonsense_field"),
        "the refusal does not name the field nobody consumes:\n{rendered}"
    );
}

// ---------------------------------------------------------------------------
// ⭐⭐ **CAN THIS TRANSITION BE APPLIED COMPLETELY?** — `dropped_moveset_entities`
//
// One arm per row of the transition table these were derived from. The row that
// matters is the ENTITY DROP: no allow-list row can see it, because `moveset` IS
// the participating domain, and it is reachable by ordinary authoring.
//
// ⛔ A SINGLE FILE CARRYING TWO ENTITIES IS THE SHAPE THAT MATTERS, which is why
// the fixtures below are built that way rather than one-entity-per-file. The
// shipped `player_robot.ron` holds TWO entities, so dropping one does not
// require deleting a file — a fixture whose only drop road was "remove a source"
// would miss the reachable case entirely.
//
// ⚠ SYNTHETIC RATHER THAN SHIPPED CONTENT, AND NOT BY PREFERENCE: the real move
// tables live under `game/ambition_content/assets`, which this crate must not
// depend on — it is the capability, not the game. What is reproduced here is the
// STRUCTURAL property (two entities, one source), which is the half the defect
// turns on. `reload_tests.rs` is where the shipped pack can be reached.
// ---------------------------------------------------------------------------

/// One entity's authored block, so a fixture composes instead of string-editing
/// a document. `duration_s` is what a RETIME moves.
fn entity_block(id: &str, duration_s: f32) -> String {
    format!(
        r#"        (
            id: "{id}",
            contracts: (
                moveset: Some((
                    verbs: {{ "attack": "swat" }},
                    moves: [
                        (
                            id: "swat",
                            clip: (clip: "slash"),
                            duration_s: {duration_s},
                            windows: [
                                (start_s: 0.0, end_s: 0.28, tag: Startup, volumes: []),
                                (start_s: 0.28, end_s: 0.36, tag: Active, volumes: [
                                    (shape: Rect(offset: (28.0, 0.0), half_extents: (14.0, 10.0)),
                                     damage: 7, knockback: 40.0),
                                ]),
                                (start_s: 0.36, end_s: {duration_s}, tag: Recovery, volumes: []),
                            ],
                        ),
                    ],
                )),
            ),
        )"#
    )
}

/// A one-file document carrying `entities`, the `player_robot.ron` shape.
fn doc_of(entities: &[String]) -> String {
    format!(
        "(\n    schema_version: 1,\n    entities: [\n{}\n    ],\n)",
        entities.join(",\n")
    )
}

/// A compiled pack whose single move table authors `ids`, all at the same timing.
fn pack_authoring(ids: &[&str]) -> ambition_content_pack::PreparedContentPack {
    let blocks: Vec<String> = ids.iter().map(|id| entity_block(id, 0.68)).collect();
    accept(&[("moves/table.ron", &doc_of(&blocks))])
}

/// ⛔⛤ **A PACK THAT DECLARES NO MOVE SOURCE AT ALL** — the candidate half of
/// row 1. MEASURED that this compiles rather than assumed: `ambition_demo_smash`
/// ships a pack with no moveset source, so an empty manifest is a real shape and
/// not a test-only curiosity.
fn pack_authoring_nothing() -> ambition_content_pack::PreparedContentPack {
    accept(&[])
}

/// ⛔⛤ **ROW 2 IS UNREACHABLE THROUGH A COMPILED PACK — AND I HAD THE MECHANISM
/// WRONG.** I reported "a move table authoring zero entities is refused" as
/// REASONED, and attributed it to `ambition_content_pack`'s lower-must-define
/// rule. The outcome is right and the attribution was not: the refusal comes
/// from THIS schema's own check (`moveset_content_schema.rs:108-125`), at facet
/// validation, which is earlier — *"declares the `moveset` schema and carries no
/// move contract for any of its 0 entit(ies)"*. This arm asserts the refusal
/// that actually fires. A mechanism that explains an outcome is not evidence for
/// it, and the test is what separated them.
///
/// ⇒ So "the section went empty" cannot arrive as a compiled candidate. The
/// reachable way to lose every entity is to drop them from a table that still
/// authors something, or to remove the source — both covered below.
///
/// ⚠ DISTINCT FROM `a_document_with_no_move_contract_at_all_is_refused`, which
/// feeds a doc whose entity carries a `body` and no `moveset`. This feeds ZERO
/// entities, which reaches the same check because `!iter().any(..)` is vacuously
/// true over an empty list — a different input, one rule, and the vacuous path
/// is the one row 2 would travel.
#[test]
fn a_move_table_authoring_no_entity_is_refused_rather_than_lowering_an_empty_section() {
    let empty = doc_of(&[]);
    assert!(
        !empty.contains("id:"),
        "the fixture still authors an entity, so this arm is not testing an empty table:\n{empty}"
    );
    let rendered = refuse(&[("moves/table.ron", &empty)]).to_string();
    assert!(
        rendered.contains("no move contract"),
        "an empty move table was refused for some other reason, so row 2's \
         unreachability rests on a rule this arm has not identified:\n{rendered}"
    );
    assert!(
        rendered.contains("0 entit"),
        "the refusal does not report the entity COUNT, so it may be firing on a \
         contract-less entity rather than on an empty table:\n{rendered}"
    );
}

/// ⭐⭐ **THE ROW THAT MATTERS: ONE OF TWO ENTITIES IN ONE FILE, DROPPED.**
/// Nothing removes its authored moveset, and the fold republishes the stale one
/// under the new generation.
#[test]
fn dropping_one_of_two_entities_from_a_shared_table_names_exactly_that_entity() {
    let base = pack_authoring(&["test_brawler", "test_duelist"]);
    let candidate = pack_authoring(&["test_duelist"]);

    // ⛔ THE PREMISE, BOTH HALVES. Without the first the fixture is not a drop;
    // without the second it is a drop of something nobody authored.
    let base_section = lowered_movesets(&base).expect("the base authors a section");
    let candidate_section = lowered_movesets(&candidate).expect("the candidate authors one too");
    assert_eq!(base_section.len(), 2, "the base must author TWO entities");
    assert_eq!(candidate_section.len(), 1, "the candidate must author ONE");
    assert!(
        candidate_section.contains_key("test_duelist"),
        "the surviving entity is not the one this arm keeps"
    );

    assert_eq!(
        dropped_moveset_entities(&base, &candidate),
        vec!["test_brawler".to_string()],
        "a candidate that stops naming an entity the live cast is playing was \
         reported as losing nothing"
    );
}

/// ⛔ ROW 1: the candidate declares no move source at all.
#[test]
fn a_candidate_with_no_move_section_drops_every_entity_the_base_named() {
    let base = pack_authoring(&["test_brawler", "test_duelist"]);
    let candidate = pack_authoring_nothing();

    assert_eq!(
        lowered_movesets(&base).map(|s| s.len()),
        Some(2),
        "the premise: the base authors two entities"
    );
    assert!(
        lowered_movesets(&candidate).is_none(),
        "the premise: the candidate must carry NO move section, or this arm is \
         testing a drop rather than a removal"
    );

    assert_eq!(
        dropped_moveset_entities(&base, &candidate),
        vec!["test_brawler".to_string(), "test_duelist".to_string()],
        "a candidate that removed the whole family was not reported as losing \
         every entity"
    );
}

/// ⛔ AND THE OTHER DIRECTION IS NOT A LOSS: a base that authored nothing has
/// nothing for a candidate to take away.
#[test]
fn a_base_with_no_move_section_can_lose_nothing() {
    let base = pack_authoring_nothing();
    let candidate = pack_authoring(&["test_duelist"]);
    assert!(
        lowered_movesets(&base).is_none() && lowered_movesets(&candidate).is_some(),
        "the premise: base authors none, candidate authors one"
    );
    assert!(
        dropped_moveset_entities(&base, &candidate).is_empty(),
        "first authoring of a move family was reported as a loss"
    );
}

/// ⛔⛤ **CONTROL, AND WITHOUT IT "REFUSES EVERYTHING" SATISFIES EVERY ARM
/// ABOVE.** A retimed shared entity is the ordinary reload — the transition the
/// participant exists to apply — and it must report nothing.
#[test]
fn retiming_a_shared_entity_drops_nothing() {
    let base = accept(&[(
        "moves/table.ron",
        &doc_of(&[entity_block("test_duelist", 0.68)]),
    )]);
    let candidate = accept(&[(
        "moves/table.ron",
        &doc_of(&[entity_block("test_duelist", 0.92)]),
    )]);

    // ⛔ THE PREMISE: the packs must actually DIFFER, or this control passes
    // because it compared a pack with itself.
    assert_ne!(
        base.fingerprint, candidate.fingerprint,
        "the retime did not change the pack's identity, so this control has no power"
    );
    assert_eq!(
        lowered_movesets(&base).expect("a section")["test_duelist"].moves[0].duration_s,
        0.68
    );
    assert_eq!(
        lowered_movesets(&candidate).expect("a section")["test_duelist"].moves[0].duration_s,
        0.92,
        "the retime did not reach the lowered section"
    );

    assert!(
        dropped_moveset_entities(&base, &candidate).is_empty(),
        "a retimed entity was reported as dropped, so an ordinary reload would \
         now be refused"
    );
}

/// ⛔ CONTROL: adding an entity is legal authoring. Containment, not equality —
/// a build that cannot host the new one is refused by `UnknownCharacter`, which
/// is a different question asked somewhere else.
#[test]
fn adding_an_entity_drops_nothing() {
    let base = pack_authoring(&["test_duelist"]);
    let candidate = pack_authoring(&["test_brawler", "test_duelist"]);
    assert_eq!(
        lowered_movesets(&candidate).map(|s| s.len()),
        Some(2),
        "the premise: the candidate authors the extra entity"
    );
    assert!(
        dropped_moveset_entities(&base, &candidate).is_empty(),
        "authoring a NEW entity was reported as dropping one — the test is an \
         equality rather than a containment"
    );
}

/// ⚠ SORTED AND UNIQUE AS A PROPERTY, not as a fact about `BTreeMap`. If
/// `MoveSectionData` ever stops being ordered, a diagnostic that reorders
/// between runs is the failure this refuses.
#[test]
fn the_report_is_sorted_and_unique() {
    let base = pack_authoring(&["test_zeta", "test_alpha", "test_mid"]);
    let candidate = pack_authoring(&["test_mid"]);
    let dropped = dropped_moveset_entities(&base, &candidate);
    assert_eq!(dropped.len(), 2, "the premise: two entities were dropped");
    let mut expected = dropped.clone();
    expected.sort();
    expected.dedup();
    assert_eq!(
        dropped, expected,
        "the report is not sorted and deduplicated"
    );
}

/// An archetype with a jab and a special, both named with its prefix.
const AN_ARCHETYPE: &str = r#"(
    schema_version: 1,
    entities: [
        (
            id: "duelist",
            contracts: (
                moveset: Some((
                    verbs: { "attack": "duelist_jab", "special": "duelist_kick" },
                    moves: [
                        (
                            id: "duelist_jab",
                            clip: (clip: "slash"),
                            duration_s: 0.40,
                            windows: [
                                (start_s: 0.0, end_s: 0.1, tag: Startup, volumes: []),
                                (start_s: 0.1, end_s: 0.2, tag: Active, volumes: [
                                    (shape: Rect(offset: (20.0, 0.0), half_extents: (10.0, 8.0)),
                                     damage: 3, knockback: 20.0),
                                ]),
                                (start_s: 0.2, end_s: 0.40, tag: Recovery, volumes: []),
                            ],
                        ),
                        (
                            id: "duelist_kick",
                            clip: (clip: "kick"),
                            duration_s: 0.60,
                            windows: [
                                (start_s: 0.0, end_s: 0.60, tag: Recovery, volumes: []),
                            ],
                        ),
                    ],
                )),
            ),
        ),
    ],
)"#;

/// A borrower that keeps the archetype's jab and replaces its special.
const A_BORROWER: &str = r#"(
    schema_version: 1,
    entities: [
        (
            id: "mimic",
            contracts: (
                borrows: Some((archetype: "duelist", prefixes: ["duelist"])),
                moveset: Some((
                    verbs: { "special": "mimic_trick" },
                    moves: [
                        (
                            id: "mimic_trick",
                            clip: (clip: "trick"),
                            duration_s: 0.30,
                            windows: [
                                (start_s: 0.0, end_s: 0.30, tag: Recovery, volumes: []),
                            ],
                        ),
                    ],
                )),
            ),
        ),
    ],
)"#;

/// A borrower plays the archetype's timings under its own move ids, answers
/// its own special, and loses the special it replaced. The archetype keeps
/// its own table.
#[test]
fn a_borrower_plays_its_archetypes_timings_under_its_own_name() {
    let pack = accept(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/mimic.ron", A_BORROWER)]);
    let table = lowered_movesets(&pack).expect("lowers");
    let mimic = &table["mimic"];
    assert_eq!(mimic.verbs.get("attack").map(String::as_str), Some("mimic_jab"));
    assert_eq!(
        mimic.move_by_id("mimic_jab").map(|jab| jab.duration_s),
        Some(0.40),
        "the borrowed jab does not carry the archetype's timing"
    );
    assert_eq!(mimic.verbs.get("special").map(String::as_str), Some("mimic_trick"));
    assert!(
        mimic.move_by_id("mimic_kick").is_none(),
        "the special the borrower replaced is still in its table"
    );
    let ids: Vec<&str> = mimic.moves.iter().map(|mv| mv.id.as_str()).collect();
    assert_eq!(ids, ["mimic_jab", "mimic_trick"]);
    assert_eq!(
        table["duelist"].verbs.get("special").map(String::as_str),
        Some("duelist_kick"),
        "borrowing changed the archetype's own table"
    );
}

/// Retiming the archetype retimes every borrower. This is why a borrower names
/// its archetype instead of carrying a copy.
#[test]
fn retiming_the_archetype_retimes_its_borrower() {
    let retimed = AN_ARCHETYPE
        .replace("duration_s: 0.40", "duration_s: 0.50")
        .replace("(start_s: 0.2, end_s: 0.40", "(start_s: 0.2, end_s: 0.50");
    assert_ne!(retimed, AN_ARCHETYPE, "the edit applied to the fixture");
    let pack = accept(&[("moves/duelist.ron", &retimed), ("moves/mimic.ron", A_BORROWER)]);
    assert_eq!(
        lowered_movesets(&pack).expect("lowers")["mimic"].move_by_id("mimic_jab").map(|jab| jab.duration_s),
        Some(0.50)
    );
}

/// A borrower from another game states its home damage over the archetype's
/// shape: the jab of a percent fighter deals 1 health on the borrower, and
/// keeps its frames. The archetype's damage does not change.
#[test]
fn a_borrower_states_its_own_games_damage_over_the_archetypes_shape() {
    let borrower = A_BORROWER.replace(
        r#"prefixes: ["duelist"])"#,
        r#"prefixes: ["duelist"], damage: { "mimic_jab": [1] })"#,
    );
    assert_ne!(borrower, A_BORROWER, "the edit applied to the fixture");
    let pack = accept(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/mimic.ron", &borrower)]);
    let table = lowered_movesets(&pack).expect("lowers");
    let damage = |id: &str, mv: &str| -> Vec<i32> {
        let spec = table[id].move_by_id(mv).expect("the move is in the table");
        spec.windows.iter().flat_map(|w| w.volumes.iter()).map(|v| v.damage).collect()
    };
    assert_eq!(damage("mimic", "mimic_jab"), [1], "the borrower's own damage");
    assert_eq!(damage("duelist", "duelist_jab"), [3], "the archetype keeps its damage");
    assert_eq!(table["mimic"].move_by_id("mimic_jab").map(|jab| jab.duration_s), Some(0.40));
    for (why, wrong) in [
        ("a move the table does not have", r#""mimic_nothing": [1]"#),
        ("a list of the wrong length", r#""mimic_jab": [1, 1]"#),
    ] {
        let wrong = borrower.replace(r#""mimic_jab": [1]"#, wrong);
        let text = format!("{:?}", refuse(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/mimic.ron", &wrong)]));
        assert!(text.contains("moves/mimic.ron"), "{why}: the refusal does not name the borrower's file: {text}");
    }
}

/// Each way a borrow can be wrong is refused at compile time, naming the
/// borrower's file.
#[test]
fn a_borrow_that_cannot_resolve_is_refused_and_names_its_file() {
    for (why, borrower) in [
        ("an archetype the pack does not author", A_BORROWER.replace(r#"archetype: "duelist""#, r#"archetype: "nobody""#)),
        ("a prefix that misses a move id", A_BORROWER.replace(r#"prefixes: ["duelist"]"#, r#"prefixes: ["duel_"]"#)),
        ("a verb bound to a move the resolved table lacks", A_BORROWER.replace(r#""special": "mimic_trick""#, r#""special": "mimic_nothing""#)),
        ("no prefixes with moves of its own", A_BORROWER.replace(r#"prefixes: ["duelist"]"#, "prefixes: []")),
    ] {
        assert_ne!(borrower, A_BORROWER, "{why}: the edit applied to the fixture");
        let failure = refuse(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/mimic.ron", &borrower)]);
        let text = format!("{failure:?}");
        assert!(text.contains("moves/mimic.ron"), "{why}: the refusal does not name the borrower's file: {text}");
    }
}

/// A form wears its fighter's whole table, and the fighter can be a borrower.
/// The order of the files does not matter. A form of a form is refused.
#[test]
fn a_form_wears_the_whole_table_of_a_fighter_that_borrows() {
    let form = |id: &str, of: &str| {
        format!(
            r#"(schema_version: 1, entities: [(id: "{id}", contracts: (
                borrows: Some((archetype: "{of}", prefixes: [])),
            ))])"#
        )
    };
    let worn = form("mimic_form", "mimic");
    let pack = accept(&[("moves/a_form.ron", &worn), ("moves/duelist.ron", AN_ARCHETYPE), ("moves/mimic.ron", A_BORROWER)]);
    let table = lowered_movesets(&pack).expect("lowers");
    assert_eq!(table["mimic_form"], table["mimic"]);

    let twice = form("another_form", "mimic_form");
    refuse(&[
        ("moves/a_form.ron", &worn),
        ("moves/b_form.ron", &twice),
        ("moves/duelist.ron", AN_ARCHETYPE),
        ("moves/mimic.ron", A_BORROWER),
    ]);
}

/// A borrower with no prefixes and no moves of its own wears the archetype's
/// table as it is: the same move ids and the same timings.
///
/// Two stand-in fighters that play one table state it once. A copy in each
/// file drifts when one copy is tuned.
#[test]
fn a_borrower_with_no_prefixes_wears_the_archetypes_table_unchanged() {
    const A_TWIN: &str = r#"(
    schema_version: 1,
    entities: [
        (
            id: "twin",
            contracts: (
                borrows: Some((archetype: "duelist", prefixes: [])),
            ),
        ),
    ],
)"#;
    let pack = accept(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/twin.ron", A_TWIN)]);
    let table = lowered_movesets(&pack).expect("lowers");
    assert_eq!(
        table.get("twin"),
        table.get("duelist"),
        "a borrower with no prefixes and no own moves does not wear the archetype's table"
    );
    assert!(table["twin"].move_by_id("duelist_jab").is_some(), "the table is empty");
}

/// A fighter that takes one move from another: its own jab cancels into the
/// duelist's kick, which it takes rather than copies.
const A_TAKER: &str = r#"(
    schema_version: 1,
    entities: [
        (
            id: "brawler",
            contracts: (
                takes: [(from: "duelist", moves: ["duelist_kick"])],
                moveset: Some((
                    verbs: { "attack": "brawler_punch" },
                    moves: [
                        (
                            id: "brawler_punch",
                            clip: (clip: "punch"),
                            duration_s: 0.30,
                            windows: [
                                (start_s: 0.0, end_s: 0.30, tag: Recovery, volumes: []),
                                (start_s: 0.1, end_s: 0.30, tag: Cancelable(into: ["duelist_kick"], condition: Always), volumes: []),
                            ],
                        ),
                    ],
                )),
            ),
        ),
    ],
)"#;

/// A taken move is the owner's move, unchanged and under its own id, and the
/// taker's own table may name it. A copy would drift when the owner is tuned.
#[test]
fn a_taker_plays_the_taken_move_as_its_owner_authors_it() {
    let pack = accept(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/brawler.ron", A_TAKER)]);
    let table = lowered_movesets(&pack).expect("lowers");
    let brawler = &table["brawler"];
    assert_eq!(
        brawler.move_by_id("duelist_kick"),
        table["duelist"].move_by_id("duelist_kick"),
        "the taken move is not the owner's move"
    );
    let ids: Vec<&str> = brawler.moves.iter().map(|mv| mv.id.as_str()).collect();
    assert_eq!(ids, ["brawler_punch", "duelist_kick"], "own moves first, then the taken ones");
    assert!(brawler.move_by_id("duelist_jab").is_none(), "a take is not a borrow of the table");

    let retimed = AN_ARCHETYPE
        .replace("duration_s: 0.60", "duration_s: 0.70")
        .replace("(start_s: 0.0, end_s: 0.60, tag: Recovery", "(start_s: 0.0, end_s: 0.70, tag: Recovery");
    assert_ne!(retimed, AN_ARCHETYPE, "the edit applied to the fixture");
    let pack = accept(&[("moves/duelist.ron", &retimed), ("moves/brawler.ron", A_TAKER)]);
    assert_eq!(
        lowered_movesets(&pack).expect("lowers")["brawler"]
            .move_by_id("duelist_kick")
            .map(|kick| kick.duration_s),
        Some(0.70),
        "retuning the owner did not retune the taker"
    );
}

fn own_kick_again() -> String {
    A_TAKER
        .replace(r#"id: "brawler_punch""#, r#"id: "duelist_kick""#)
        .replace(r#""attack": "brawler_punch""#, r#""attack": "duelist_kick""#)
}

/// Each way a take can be wrong is refused at compile time, naming the taker's
/// file.
#[test]
fn a_take_that_cannot_resolve_is_refused_and_names_its_file() {
    let own_kick = own_kick_again();
    for (why, taker) in [
        ("a source the pack does not author", A_TAKER.replace(r#"from: "duelist""#, r#"from: "nobody""#)),
        ("a move the source does not have", A_TAKER.replace(r#"moves: ["duelist_kick"]"#, r#"moves: ["duelist_nothing"]"#)),
        ("an id the taker already authors", own_kick),
    ] {
        assert_ne!(taker, A_TAKER, "{why}: the edit applied to the fixture");
        let failure = refuse(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/brawler.ron", &taker)]);
        let text = format!("{failure:?}");
        assert!(text.contains("moves/brawler.ron"), "{why}: the refusal does not name the taker's file: {text}");
    }
    // The collision is also a duplicate id to the whole-table validator, which
    // would refuse it anyway. The take's own refusal is asked for by its words,
    // because it tells the author which take to change.
    let failure = refuse(&[("moves/duelist.ron", AN_ARCHETYPE), ("moves/brawler.ron", &own_kick_again())]);
    assert!(
        format!("{failure:?}").contains("already has a move with that"),
        "the collision was refused only as a duplicate id, which does not name the take"
    );
    // The brawler takes the kick. Only the duelist can supply it.
    let second = A_TAKER
        .replace(r#"id: "brawler""#, r#"id: "scrapper""#)
        .replace(r#"from: "duelist""#, r#"from: "brawler""#)
        .replace("brawler_punch", "scrapper_punch");
    refuse(&[
        ("moves/duelist.ron", AN_ARCHETYPE),
        ("moves/brawler.ron", A_TAKER),
        ("moves/scrapper.ron", &second),
    ]);
}

/// An archetype must author its own table: a borrow of a borrower is refused.
#[test]
fn a_chain_of_borrows_is_refused() {
    let second = A_BORROWER
        .replace(r#"id: "mimic""#, r#"id: "echo""#)
        .replace(r#"archetype: "duelist", prefixes: ["duelist"]"#, r#"archetype: "mimic", prefixes: ["mimic"]"#)
        .replace("mimic_trick", "echo_trick");
    refuse(&[
        ("moves/duelist.ron", AN_ARCHETYPE),
        ("moves/mimic.ron", A_BORROWER),
        ("moves/echo.ron", &second),
    ]);
}
