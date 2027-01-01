//! The schemas Ambition's own pack names beside the engine's.
//!
//! The engine's schemas are a capability's rules for any game. These are
//! Ambition's own: tuning that only its code reads (`rules`), and its Yarn
//! dialogue files (`yarn_dialogue`). The game
//! compiles its pack against them (`pack::pack_schemas`), and the check
//! binary of this crate gives them to the content CLI, so one list is read by
//! both.

pub mod developer_triggers;
pub mod area_cards;
pub mod break_remains;
pub mod autoplay;
pub mod cell_fields;
pub mod flag_chains;
pub mod gate_directory;
pub mod gate_network;
pub mod hotel_lift;
pub mod inventory_grid;
pub mod npc_lives;
pub mod rules;
pub mod slice;
pub mod slice_worlds;
pub mod start_profiles;
pub mod text;
pub mod vanity_gifts;
pub mod yarn_dialogue;

use ambition_content_pack::SchemaRegistration;

/// The capability that owns Ambition's own schemas.
pub const AMBITION_CAPABILITY: &str = "ambition";

/// Every schema Ambition's pack names beside the engine's.
pub fn ambition_schemas() -> Vec<SchemaRegistration> {
    vec![
        area_cards::area_cards_schema(),
        break_remains::schema(),
        autoplay::autoplay_schema(),
        cell_fields::cell_fields_schema(),
        rules::ambition_rules_schema(),
        text::ambition_text_schema(),
        flag_chains::flag_chains_schema(),
        gate_directory::gate_directory_schema(),
        developer_triggers::schema(),
        gate_network::gate_network_schema(),
        inventory_grid::inventory_grid_schema(),
        npc_lives::npc_lives_schema(),
        start_profiles::start_profiles_schema(),
        vanity_gifts::vanity_gifts_schema(),
        yarn_dialogue::yarn_dialogue_schema(),
    ]
}
