//! The seated characters: the sprite renderer's `poker_seated` target draws
//! each from the character's own rig, and the library publishes the sheet as
//! `sprites/full/poker/<id>.png` and `<id>.puppet.ron` ([`crate::skin`] loads
//! them).
//!
//! A sheet is cut to what shows above the table. The scale here makes the
//! characters agree in size with each other at the table: Scout stays small
//! (it is a small robot), the card shark stays big.

/// Each character's sheet, by presenter key, and its scale (canvas units per
/// sheet pixel).
pub(crate) const SHEETS: [(&str, f32); 7] = [
    ("npc_galwah", 0.99),
    ("npc_fia", 0.97),
    ("player_robot_v3", 1.12),
    ("card_shark", 1.0),
    ("npc_fantasy_knight", 0.97),
    ("npc_hobford_cricket", 0.95),
    ("npc_hobford_duckworth", 1.0),
];
