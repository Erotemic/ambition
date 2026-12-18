//! Traversal rules a held item uses through its ports: the mark, which the
//! blink, dive and mark/recall modules use. The blink rule is the core's
//! (`ambition_platformer2d_core::movement::blink_target`).
//!
//! Possession, teleport, trapdoor, and flyline are not here. They share the
//! kernel's `abilities/traversal/` directory, but they are runtime-registered
//! control authority, not wielded verbs. See the crate header.

pub mod mark_recall;
