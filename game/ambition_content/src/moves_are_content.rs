//! Are this provider's move tables content?
//!
//! The files under `assets/data/movesets/` are the source of the fighters'
//! moves. Two claims that fail for different reasons. One: the host takes its
//! table from the file, not from compiled code. Two: every character a file
//! names is one this game builds.
//!
#![cfg(test)]

use ambition_characters::moveset_content_schema::lowered_movesets;

/// Every character a move file names is one this game builds.
///
/// A file names its characters by entity id. A table under a wrong id fails
/// silently: `fold_moveset` gets `None` from `table.get(id)` and leaves
/// the fighter with no authored moves.
#[test]
fn every_character_the_move_section_names_is_one_this_game_builds() {
    let buildable: std::collections::BTreeSet<&str> =
        crate::character_catalog::shipped_buildable_cast().collect();
    assert!(
        buildable.len() >= 20,
        "{} buildable character(s) — the set this compares against is not the \
         cast, so the check below would certify almost anything",
        buildable.len()
    );
    let table =
        lowered_movesets(crate::pack::shipped()).expect("the shipped pack carries a move section");
    assert!(!table.is_empty(), "the move section is empty");
    let strangers: Vec<&str> = table
        .keys()
        .map(String::as_str)
        .filter(|id| !buildable.contains(id))
        .collect();
    assert!(
        strangers.is_empty(),
        "`pack.ron` carries move tables for {strangers:?}, which this game builds \
         no character for. A move file under the wrong key is SILENT."
    );
}

/// The host takes its table from the file.
///
/// This asks the character definition the game builds.
/// `pack_facets::fold_character_facets` is the one seam every buildable
/// character passes through (`register_characters`'s loop calls it), so what
/// it returns is what the cast is registered with.
///
/// It runs over every character the move files name, not a sample.
#[test]
fn every_migrated_fighter_the_game_builds_swings_its_file_s_numbers() {
    let table =
        lowered_movesets(crate::pack::shipped()).expect("the shipped pack carries a move section");
    let mut checked = 0usize;
    for id in table.keys().map(String::as_str) {
        let definition = ambition_characters::pack_facets::fold_character_facets(
            crate::pack::shipped(),
            ambition_platformer2d::character::CharacterDefinition::new(
                id,
                id,
                crate::AMBITION_CONTENT_PROVIDER,
            ),
        );
        let moveset = definition.moveset.as_ref().unwrap_or_else(|| {
            panic!("`{id}` is built with no moveset, so the pack did not reach it")
        });
        let from_content = table
            .get(id)
            .unwrap_or_else(|| panic!("the pack carries no table for `{id}`"));
        assert_eq!(
            moveset, from_content,
            "the definition the game builds for `{id}` is not the table the \
             content file carries — something is still supplying a compiled one"
        );
        // Not vacuous: real moves with real timings, not two equal empty maps.
        // How many moves a file carries is its author's choice (a turret has
        // one volley; a fighter's standing attack can be its action set's
        // melee), and the equality above already says the game builds what
        // the file carries, so a new move file needs no edit here.
        assert!(
            !moveset.moves.is_empty(),
            "`{id}` was built with an empty move table"
        );
        assert!(
            moveset.moves.iter().any(|m| m.duration_s > 0.0),
            "every move `{id}` was built with lasts no time at all"
        );
        checked += 1;
    }
    assert!(
        checked >= 15,
        "only {checked} character(s) were checked, which is not the migrated set"
    );
}
