//! Boss encounter-phase projection, brain tick, and body integration systems.
//!
//! Phase projection precedes brain decisions; move playback remains attack execution authority.

mod hurt;
mod sync;
mod tick;

pub use hurt::*;
pub use sync::*;
pub use tick::*;

#[cfg(test)]
mod tests;
