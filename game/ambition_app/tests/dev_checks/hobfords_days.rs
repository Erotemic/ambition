#![cfg(feature = "rl_sim")]
//! The days and the beds of each resident of Hobford, as `npc_lives.ron` gives
//! them.

use crate::hobford_residents_keep_their_days::{keeps, sleeps};

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn gherkin_takes_vegetables_to_the_inn_and_his_cabbage_to_the_commons() {
    keeps("intro_hobford", "npc_hobford_gherkin", 8.0, "opened_stall", "@gherkin_stall");
    keeps("intro_hobford", "npc_hobford_gherkin", 12.0, "delivered_vegetables", "@inn_common_arrival");
    keeps("intro_hobford", "npc_hobford_gherkin", 14.0, "showed_the_cabbage", "@hobford_mayor_commons");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn the_lower_street_and_mill_workers_go_home_after_dark() {
    keeps("hobford_downtown", "npc_hobford_purl", 22.0, "home_at_night", "@tailor_hearth");
    keeps("intro_millstream", "npc_valley_miller", 22.0, "home_at_night", "@mill_kitchen");
    keeps("intro_millstream", "npc_hobford_goose", 22.0, "home_at_night", "@goose_kitchen");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn purl_mends_at_her_stall_thanks_kit_and_sups_at_the_inn() {
    keeps("hobford_downtown", "npc_hobford_purl", 9.0, "opened_stall", "@hobford_tailor_workshop");
    keeps("hobford_downtown", "npc_hobford_purl", 11.0, "thanked_kit", "@kit_repair_pickup");
    keeps("hobford_downtown", "npc_hobford_purl", 18.0, "supper", "@inn_common_arrival");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn tuppence_orders_with_temper_and_rusk_takes_flour_to_the_inn() {
    keeps("intro_hobford", "npc_valley_trader", 8.0, "opened_counter", "@tuppence_counter");
    keeps("intro_hobford", "npc_valley_trader", 11.5, "ordered_with_temper", "@temper_trade_counter");
    keeps("intro_millstream", "npc_valley_miller", 8.0, "milled_morning", "@rusk_mill_door");
    keeps("intro_millstream", "npc_valley_miller", 11.0, "delivered_flour", "@inn_common_arrival");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn mutton_keeps_his_flock_brings_purl_the_wool_and_goes_home_to_his_bothy() {
    keeps("intro_high_meadow", "npc_valley_shepherd", 6.0, "counted_the_flock", "@meadow_flock");
    keeps("intro_high_meadow", "npc_valley_shepherd", 9.0, "wool_to_purl", "@hobford_tailor_workshop");
    keeps("intro_high_meadow", "npc_valley_shepherd", 17.0, "by_the_inn_door", "@inn_common_arrival");
    keeps("intro_high_meadow", "npc_valley_shepherd", 20.2, "home_to_the_bothy", "@bothy_hearth");
    keeps("intro_high_meadow", "npc_valley_shepherd", 22.0, "slept", "@bothy_hearth");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn anvil_sleeps_at_the_forge_home() {
    sleeps("intro_hobford", "hobford_forge_home", "npc_hobford_anvil");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn goose_sleeps_in_his_cottage() {
    sleeps("intro_millstream", "millstream_goose_cottage", "npc_hobford_goose");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn mutton_sleeps_in_the_bothy() {
    sleeps("intro_high_meadow", "meadow_bothy", "npc_valley_shepherd");
}

#[test]
#[ignore = "dev check: run when you change the days of Hobford in `npc_lives.ron`"]
fn the_tailor_the_miller_and_the_smith_sleep_in_their_beds() {
    sleeps("hobford_downtown", "hobford_tailor_home", "npc_hobford_purl");
    sleeps("intro_millstream", "millstream_mill", "npc_valley_miller");
    sleeps("hobford_gate_goods", "hobford_forge_home", "dwarf_smith");
}
