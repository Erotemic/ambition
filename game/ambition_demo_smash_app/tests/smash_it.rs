//! Aggregated integration-test binary for `ambition_demo_smash_app`.
//!
//! Rust links one integration-test binary per top-level `tests/*.rs`. Collapsing
//! these 2 targets into one removes that many link steps against this crate's
//! engine graph from every `cargo test` of it. Which tests run is unchanged;
//! filter a former target with `--test smash_it -- <module_name>`.
//!
//! `autotests = false` makes a forgotten `mod` line silently skip a whole
//! file — `smash_it_sync` is the guard that turns that into a failure.

mod smash_it_sync;

mod a_move_can_name_art_outside_the_old_five;
mod the_repertoire_gets_used;
mod the_screen_decides;
mod the_ladder_the_demo_runs;
mod the_stage_kills;
mod a_stage_hazard_hits_as_an_attack_does;
mod the_limit_fills_at_the_rate_it_authors;
mod a_match_cleans_up_what_it_created;
mod the_tether_catches_a_ledge;
mod the_portal_recovery_reaches_the_ledge;
mod every_fighter_in_a_match_carries_identity;
mod a_fighter_plans_on_its_own_gates;
mod each_pad_drives_its_own_seat;
mod a_seat_is_drawn_in_its_skin;
mod the_host_omits_only_what_the_game_does_not_use;
mod the_brain_admits_by_the_geometry_that_hits;
mod an_idle_select_screen_writes_nothing;
mod a_training_reset_puts_the_fighters_back;
mod local_hitlag_holds_only_the_struck_bodies;
