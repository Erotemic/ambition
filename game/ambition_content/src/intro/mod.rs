//! Intro sequence story content.
//!
//! This submodule layers named story content on top of generic sandbox systems:
//! placeholder NPC sprite registry rows, banter, route state, and the [`plugin::IntroPlugin`] that installs
//! them into live sandbox resources. The intro's cutscene scripts are content
//! (`assets/data/cutscenes/intro.ron`), and each intro room names its own in
//! `fantasy.ldtk`.
//!
//! Keeping intro content isolated here preserves the sandbox/game split: generic
//! machinery stays in `ambition_platformer2d_actor`, while narrative content lives in the game
//! content layer.

pub mod plugin;
pub mod route_state;
pub mod sprites;
mod workshop;

#[cfg(test)]
mod tests;

pub use plugin::IntroPlugin;
