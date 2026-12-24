//! Playing cards without Bevy: the card, the deck, and chance from a seed.
//!
//! The rules crate of each card game uses this one, and no other game's.

pub mod cards;
pub mod dice;

pub use cards::{Card, Rank, Suit};
