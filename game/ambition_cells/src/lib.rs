//! Cellular automata: a grid of cells, each in one of a few states, and a
//! rule that gives each cell its next state from the cells around it.
//!
//! This crate is the automaton and nothing else. It has no engine, no
//! drawing and no clock. A presenter steps a [`Field`] when it wants a
//! generation and reads its cells; a test does the same.
//!
//! - [`Rule`]: what a cell becomes. Four families: Life-like (`B3/S23`),
//!   Generations (`B2/S/C3`, cells that die through dying states), elementary
//!   one-dimensional rules (`W90`) and cyclic rules (`C14/T1`).
//! - [`Field`]: the grid, its edges (wrapped or dead) and its generation.
//! - [`Pattern`]: cells to seed a field with: run-length encoded (RLE, the
//!   format of the Life community) or named (`glider`, `gosper_gun`).
//! - [`Watch`]: tells when a field has stopped changing, so a presenter can
//!   seed it again.

pub mod field;
pub mod pattern;
pub mod rule;
pub mod watch;

pub use field::{Edges, Field, Growth};
pub use pattern::Pattern;
pub use rule::Rule;
pub use watch::Watch;

/// A number from a seed, the same each time: SplitMix64.
pub(crate) fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
