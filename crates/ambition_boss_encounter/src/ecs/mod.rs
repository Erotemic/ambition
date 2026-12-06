//! Boss encounter-phase projection, the pattern's situation and fire intent,
//! and body integration systems.
//!
//! Phase projection precedes brain decisions; move playback remains attack execution authority.

mod reception;
mod sync;
mod tick;

pub use reception::*;
pub use sync::*;
pub use tick::*;

#[cfg(test)]
mod tests;
