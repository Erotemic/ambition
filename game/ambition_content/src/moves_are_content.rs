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
        // v2's table is the theorem chain alone, by design (see
        // `the_theorem_chain_is_two_hits_on_one_timeline`), and the Shock
        // Warden's file carries only his shield counter: his baton is his
        // action set's melee (`movesets/shock_warden.ron`). The attack hound's
        // the failed prototype's and the raptor's carry only the attack they
        // make from a run (lunge, lurch, pounce): their standing attack is their
        // action set's melee (`movesets/evil_attack_hound.ron`,
        // `evil_failed_prototype.ron`, `raptor_stalker.ron`). The freight
        // bandits and Stereotyping are turrets: one volley each, and nothing
        // else to swing (`freight_bandits.ron`, `stereotyping.ron`).
        // The dragon family carries the one strike each creature's art draws
        // (`dragon_family.ron`); the dragon's and the sea serpent's fire is
        // their action set's ranged.
        let floor = match id {
            "player_robot_v2"
            | "npc_shock_warden"
            | "npc_lab_raider"
            | "treant"
            | "npc_evil_attack_hound"
            | "npc_evil_failed_prototype"
            | "npc_raptor_stalker"
            | "one_armed_bandit"
            | "multi_armed_bandit"
            | "stereotyping"
            | "dangling_pointer"
            | "barrow_vacuum"
            | "barrow_blender"
            | "barrow_hair_dryer"
            | "barrow_sewing_machine"
            | "barrow_table_lamp"
            | "barrow_ceramic_lamp"
            | "barrow_washing_machine"
            | "barrow_refrigerator"
            | "barrow_microwave"
            | "drake"
            | "dragon"
            | "wyvern"
            | "hydra"
            | "sea_serpent" => 1,
            _ => 20,
        };
        assert!(
            moveset.moves.len() >= floor,
            "`{id}` was built with {} move(s) — a table nobody would notice \
             losing",
            moveset.moves.len()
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
