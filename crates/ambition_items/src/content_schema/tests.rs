//! Probes for the `item_catalog` schema.

use super::*;
use ambition_content_pack::{
    compile, AssetsUnchecked, ContentPackDraft, ContentPackManifest, ModuleNamespace, PackId,
    PackVersion, SchemaRegistry, SourceDeclaration,
};

/// One well-formed row. `slot` only varies the ids so rows stay distinguishable.
fn row(slot: usize) -> String {
    format!(
        r#"(
            display_name: "Item {slot}",
            description: "The {slot}th thing.",
            category: Held,
            held_item_id: Some("held_{slot}"),
            id: "item{slot}",
        )"#
    )
}

/// The row count the probes use. The catalog has no fixed size.
const ITEM_COUNT: usize = 24;

/// A full, valid catalog.
fn full_grid() -> String {
    let rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    format!("[{}]", rows.join(","))
}

fn registry() -> SchemaRegistry {
    let mut registry = SchemaRegistry::new();
    registry
        .register(item_catalog_schema())
        .expect("fresh registry");
    registry
        .register(ambition_characters::held_items::content_schema::held_items_schema())
        .expect("fresh registry");
    registry
}

fn draft(name: &str, items: &str) -> ContentPackDraft {
    let root = std::env::temp_dir().join(format!("ambition_item_schema_test/{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp dir");
    std::fs::write(root.join("items.ron"), items).expect("write items");
    // The held items that the rows of these tests name.
    let held: Vec<String> =
        (0..=ITEM_COUNT + 9).map(|slot| format!("\"held_{slot}\": ()")).chain(["\"bomb\": ()".to_owned()]).collect();
    std::fs::write(root.join("held_items.ron"), format!("{{{}}}", held.join(", "))).expect("write held items");
    ContentPackDraft::read_manifest(
        root,
        ContentPackManifest {
            libraries: Vec::new(),
            id: PackId("test_items".into()),
            version: PackVersion("1.0.0".into()),
            namespace: ModuleNamespace("test".into()),
            requires: Vec::new(),
            sources: vec![SourceDeclaration {
                library: None, path: "items.ron".into(),
                schema: SchemaId::new(ITEM_CATALOG_SCHEMA),
                version: ITEM_CATALOG_VERSION,
            }, SourceDeclaration {
                library: None, path: "held_items.ron".into(),
                schema: SchemaId::new(ambition_characters::held_items::content_schema::HELD_ITEMS_SCHEMA),
                version: SchemaVersion(1),
            }],
        },
    )
    .expect("draft reads")
}

fn refuse(name: &str, items: &str) -> ambition_content_pack::CompileFailure {
    compile(&draft(name, items), &registry(), &AssetsUnchecked)
        .expect_err("this catalog must be refused")
}

#[test]
fn a_compiled_pack_carries_the_item_catalog_the_runtime_will_load() {
    let pack = compile(
        &draft("lowering", &full_grid()),
        &registry(),
        &AssetsUnchecked,
    )
    .expect("a full grid compiles");
    let catalog = lowered_item_catalog(&pack).expect("a Runtime schema lowers its artifact");
    assert_eq!(catalog.items().count(), ITEM_COUNT);
    assert_eq!(
        catalog.meta(crate::Item::from_index(0)).unwrap().display_name,
        "Item 0",
        "the runtime value is the one the compiler validated, not a re-parse"
    );
}

/// The catalog has no fixed size: a short or a long catalog compiles, and
/// each row is the item its id names.
#[test]
fn a_catalog_of_any_length_compiles() {
    for count in [1, ITEM_COUNT - 1, ITEM_COUNT + 9] {
        let rows: Vec<String> = (0..count).map(row).collect();
        let pack = compile(&draft(&format!("length_{count}"), &format!("[{}]", rows.join(","))), &registry(), &AssetsUnchecked)
            .expect("a catalog of any length compiles");
        let catalog = lowered_item_catalog(&pack).expect("lowered");
        assert_eq!(catalog.items().count(), count);
        let last = catalog.item(&format!("item{}", count - 1)).expect("the last row is named by its id");
        assert_eq!(catalog.display_name(last), Some(format!("Item {}", count - 1).as_str()));
    }
}

/// This is what `deny_unknown_fields` on `ItemMeta` buys.
#[test]
fn an_unknown_authored_field_is_an_error_and_not_a_shrug() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[3] = r#"(
        display_name: "Typo",
        description: "Has a field nothing reads.",
        category: Held,
        held_item_id: None,
        id: "typo",
        stack_limit: 99,
    )"#
    .to_string();
    let failure = refuse("unknown_field", &format!("[{}]", rows.join(",")));
    assert!(
        failure.has(DiagnosticCode::UnknownField),
        "an unconsumed field must be named as such, not folded into a parse error: {:?}",
        failure.codes()
    );
}

/// Two rows answering one `inventory.holds(...)` is an authority conflict: every
/// script asking the question gets whichever the lookup reaches first.
#[test]
fn two_rows_sharing_a_dialog_id_are_a_conflict() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[5] = rows[4].clone();
    let failure = refuse("duplicate_dialog_id", &format!("[{}]", rows.join(",")));
    assert!(
        failure.has(DiagnosticCode::ConflictingModuleContribution),
        "{:?}",
        failure.codes()
    );
}

/// `None` means "not equippable" and is a decision.
#[test]
fn a_half_wired_held_item_is_refused() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[7] = r#"(
        display_name: "Half Wired",
        description: "Somebody started wiring this and stopped.",
        category: Held,
        held_item_id: Some(""),
        id: "halfwired",
    )"#
    .to_string();
    let failure = refuse("empty_held_item", &format!("[{}]", rows.join(",")));
    assert!(
        failure.has(DiagnosticCode::MalformedProviderBinding),
        "{:?}",
        failure.codes()
    );
}

/// A stack of 0 is an item the bag can never hold; a stack above 1 is a
/// stack, and compiles.
#[test]
fn a_stack_of_none_is_refused_and_a_stack_of_many_compiles() {
    let with_stack = |stack: u32| {
        let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
        rows[11] = format!(
            r#"(
            display_name: "Bombs",
            description: "A stock of bombs.",
            category: Held,
            held_item_id: Some("bomb"),
            id: "stacked",
            stack: {stack},
        )"#
        );
        format!("[{}]", rows.join(","))
    };
    let failure = refuse("empty_stack", &with_stack(0));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "{:?}", failure.codes());
    let pack = compile(&draft("nine_stack", &with_stack(9)), &registry(), &AssetsUnchecked)
        .expect("a stack of nine compiles");
    let catalog = lowered_item_catalog(&pack).expect("the catalog lowers");
    assert_eq!(catalog.meta(crate::Item::from_index(11)).unwrap().stack, 9);
    assert_eq!(catalog.meta(crate::Item::from_index(0)).unwrap().stack, 1, "a row with no stack is unique");
}

/// A row nothing can name is unreachable content.
#[test]
fn an_empty_dialog_id_is_refused() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[9] = r#"(
        display_name: "Nameless",
        description: "No script can ask for this.",
        category: Held,
        held_item_id: None,
        id: "",
    )"#
    .to_string();
    let failure = refuse("empty_dialog_id", &format!("[{}]", rows.join(",")));
    assert!(
        failure.has(DiagnosticCode::MalformedProviderBinding),
        "{:?}",
        failure.codes()
    );
}

/// A caller must never receive a runtime value out of a pack that was refused —
/// a half-valid catalog reaching the game is worse than no catalog.
#[test]
fn a_refused_pack_hands_out_no_runtime_value() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[1] = row(0);
    let failure = compile(
        &draft("no_value_on_refusal", &format!("[{}]", rows.join(","))),
        &registry(),
        &AssetsUnchecked,
    );
    assert!(failure.is_err(), "two rows with one id are refused");
}

/// Swapping two rows changes which metadata belongs to which `Item`, so it
/// must change the fingerprint.
///
/// The pack fingerprint sorts definitions by content id, so a canonical form
/// keyed only by `dialog_id` made a full row swap invisible — the same set of
/// `(dialog_id, row)` pairs, a different game. Exactly the hole the music track
/// ORDER had.
#[test]
fn swapping_two_item_rows_moves_the_fingerprint() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    let base = compile(
        &draft("slot_base", &format!("[{}]", rows.join(","))),
        &registry(),
        &AssetsUnchecked,
    )
    .expect("compiles")
    .fingerprint
    .0;

    rows.swap(3, 9);
    let swapped = compile(
        &draft("slot_swapped", &format!("[{}]", rows.join(","))),
        &registry(),
        &AssetsUnchecked,
    )
    .expect("compiles")
    .fingerprint
    .0;

    assert_ne!(
        base, swapped,
        "the grid is positional: moving a row re-authors two different items"
    );
}

/// The complement — the fingerprint must still be about CONTENT, not layout.
#[test]
fn reformatting_the_item_grid_does_not_move_the_fingerprint() {
    let rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    let plain = format!("[{}]", rows.join(","));
    let reflowed = format!("[\n  // a comment nobody reads\n{}\n]", rows.join(",\n"));
    let at = |name: &str, text: &str| {
        compile(&draft(name, text), &registry(), &AssetsUnchecked)
            .expect("compiles")
            .fingerprint
            .0
    };
    assert_eq!(at("reflow_base", &plain), at("reflow_moved", &reflowed));
}

/// An id no script can reach is unreachable content. `ItemCatalog::item_by_dialog_id`
/// normalizes the QUERY (lowercase, alphanumerics only) and compares it to the
/// stored spelling verbatim, so an un-normalized authored id silently never
/// resolves.
#[test]
fn a_dialog_id_the_runtime_lookup_can_never_resolve_is_refused() {
    // Include leading/trailing whitespace because normalization must reject it.
    for spelling in [
        "PortalGun",
        "portal_gun",
        "portal gun",
        "portal-gun",
        " portalgun ",
        "portalgun ",
        " portalgun",
    ] {
        let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
        rows[2] = format!(
            r#"(
                display_name: "Unreachable",
                description: "No script can ask for this.",
                category: Held,
                held_item_id: None,
                id: "{spelling}",
            )"#
        );
        let failure = refuse("unreachable_id", &format!("[{}]", rows.join(",")));
        assert!(
            failure.has(DiagnosticCode::MalformedProviderBinding),
            "`{spelling}` normalizes to something else at lookup, so it must be refused: {:?}",
            failure.codes()
        );
    }
}

/// The shipped ids are already canonical — the contract above must not be a
/// change to what ships, only a guard on what can be authored next.
#[test]
fn an_already_normalized_dialog_id_is_accepted() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[2] = r#"(
        display_name: "Fine",
        description: "Canonical id.",
        category: Held,
        held_item_id: None,
        id: "portalgun2",
    )"#
    .to_string();
    compile(
        &draft("normalized_ok", &format!("[{}]", rows.join(","))),
        &registry(),
        &AssetsUnchecked,
    )
    .expect("a lowercase alphanumeric id is exactly what the lookup resolves");
}

/// An ability row with `id` and its worn row.
fn ability(slot: usize, worn_id: &str) -> String {
    format!(
        r#"(
            display_name: "Ability {slot}",
            description: "A variant.",
            category: Ability,
            held_item_id: None,
            id: "ability{slot}",
            wears: Some((id: "{worn_id}", exclusive_slot: Some("projectile"))),
        )"#
    )
}

/// A worn ability compiles, and a placeholder ability with no row compiles.
#[test]
fn abilities_with_and_without_a_row_compile() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[0] = ability(0, "first");
    rows[1] = ability(1, "second");
    rows[2] = r#"(
        display_name: "Placeholder",
        description: "Not yet found.",
        category: Ability,
        held_item_id: None,
        id: "placeholder",
    )"#
    .to_string();
    let pack = compile(&draft("abilities", &format!("[{}]", rows.join(","))), &registry(), &AssetsUnchecked)
        .expect("worn abilities and a placeholder compile");
    let catalog = lowered_item_catalog(&pack).expect("lowered");
    assert_eq!(catalog.meta(crate::Item::from_index(1)).unwrap().wears.as_ref().map(|row| row.id.as_str()), Some("second"));
}

/// Only an ability is worn: a held item that names a row is refused.
#[test]
fn a_held_item_that_wears_a_row_is_refused() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[4] = r#"(
        display_name: "Confused",
        description: "Held and worn at once.",
        category: Held,
        held_item_id: Some("held_4"),
        id: "confused",
        wears: Some((id: "confused")),
    )"#
    .to_string();
    let failure = refuse("held_wears", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "{:?}", failure.codes());
}

/// An ability is worn, not held.
#[test]
fn an_ability_that_names_a_held_item_is_refused() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[4] = r#"(
        display_name: "Confused",
        description: "Worn and held at once.",
        category: Ability,
        held_item_id: Some("held_4"),
        id: "confused",
        wears: Some((id: "confused")),
    )"#
    .to_string();
    let failure = refuse("ability_held", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "{:?}", failure.codes());
}

/// One worn row id is one ability: two cells that wear it are a conflict.
#[test]
fn two_abilities_wearing_one_row_are_a_conflict() {
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[0] = ability(0, "same");
    rows[1] = ability(1, "same");
    let failure = refuse("shared_worn_row", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::ConflictingModuleContribution), "{:?}", failure.codes());
}

/// An ability with levels: every level's row takes the first's slot, and the
/// bag can hold the top level (the level is the bag's count).
#[test]
fn an_ability_with_levels_compiles_and_an_unreachable_level_is_refused() {
    let leveled = |stack: u32, slot: &str| {
        format!(
            r#"(
                display_name: "Blink",
                description: "Levels.",
                category: Ability,
                held_item_id: None,
                id: "blink",
                wears: Some((id: "blink_1", exclusive_slot: Some("blink"))),
                levels: [(id: "blink_2", exclusive_slot: Some("{slot}")), (id: "blink_3", exclusive_slot: Some("{slot}"))],
                stack: {stack},
            )"#
        )
    };
    let mut rows: Vec<String> = (0..ITEM_COUNT).map(row).collect();
    rows[0] = leveled(3, "blink");
    let pack = compile(&draft("levels", &format!("[{}]", rows.join(","))), &registry(), &AssetsUnchecked)
        .expect("an ability with levels compiles");
    let catalog = lowered_item_catalog(&pack).expect("lowered");
    let first = crate::Item::from_index(0);
    let at = |count| catalog.wears_at(first, count).map(|row| row.id.clone());
    assert_eq!((at(1), at(2), at(3), at(9)), (Some("blink_1".into()), Some("blink_2".into()), Some("blink_3".into()), Some("blink_3".into())));

    rows[0] = leveled(2, "blink");
    let failure = refuse("unreachable_level", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "a top level the bag cannot hold: {:?}", failure.codes());

    rows[0] = leveled(3, "elsewhere");
    let failure = refuse("level_in_another_slot", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "a level in another slot: {:?}", failure.codes());

    // A level-1 row withholds a verb of the kit; one that names no verb is refused.
    let withholding = |verb: &str| {
        leveled(3, "blink").replace(
            r#"(id: "blink_1", exclusive_slot: Some("blink"))"#,
            &format!(r#"(id: "blink_1", exclusive_slot: Some("blink"), withholds: ["{verb}"])"#),
        )
    };
    rows[0] = withholding("precision_blink");
    let pack = compile(&draft("withholds", &format!("[{}]", rows.join(","))), &registry(), &AssetsUnchecked)
        .expect("a row that withholds a verb compiles");
    let catalog = lowered_item_catalog(&pack).expect("lowered");
    assert_eq!(catalog.wears_at(first, 1).map(|row| row.withholds.clone()), Some(vec!["precision_blink".into()]));
    rows[0] = withholding("aimed_blink");
    let failure = refuse("withholds_no_verb", &format!("[{}]", rows.join(",")));
    assert!(failure.has(DiagnosticCode::MalformedProviderBinding), "a withheld name that is no verb: {:?}", failure.codes());
}
