//! The boss pattern's authoring: validator, seeds and profile.
//!
//! `ambition_characters::brain::boss_pattern` has the pattern vocabulary,
//! the cfg, the state and the tick. The actor kernel's common brain dispatch
//! ticks a pattern brain as it ticks every other brain, so the tick is below
//! the kernel. This crate owns what a boss is: its authored seeds, the
//! validator of its patterns and its encounter.
//!
//! `content_schema.rs` reads `ambition_content_pack::PreparedContentPack`, so
//! this crate has an optional `content_pack` dependency behind a feature of
//! the same name (as `ambition_characters` and `ambition_combat` do): a game
//! that never validates its content must not link a compiler.

/// The `boss_seed_library` and `boss_validator_bands` authored-content schemas
/// this capability owns. Behind `content_pack`: a game that never validates its
/// content must not link a compiler.
#[cfg(feature = "content_pack")]
pub mod content_schema;
pub mod profile;
pub mod seeds;
pub mod validator;
