//! Ambition's Bevy presentation layer: the sandbox's default renderer.
//!
//! Everything here is downstream of the sim; nothing on the gameplay critical
//! path lives in this crate. It reads lower read-model crates
//! (`ambition_sim_view`, `ambition_platformer2d_world`, `ambition_sprite_sheet`,
//! `ambition_platformer2d_shared_tangle`) and mirrors them into Bevy sprites
//! and UI; it never mutates the sim. The sim/render seam is a crate boundary
//! in both directions: render does not depend on actor machinery, and actor
//! machinery cannot import render (enforced by `architecture_boundaries`).

pub mod asset_census;
#[cfg(feature = "capture")]
pub mod capture;
pub mod control_glyphs;
pub mod cutscene;
/// Provider-selectable dialogue presentation: one shared lifecycle / ordering
/// seam plus a plain opt-in default renderer over `ambition_sim_view::DialogView`.
pub mod dialog_ui;
pub mod folded_mesh;
pub mod fx;
pub mod gizmos_on_demand;
pub mod gameplay_surround;
/// The last picture of a view, held while its room changes.
pub mod held_frame;
/// The in-world HUD overlay: health/mana bars, ability pips, banner text.
pub mod hud;
pub mod lines;
mod attack_marks;
mod late_mesh_specialization;
pub mod render_executors;
pub mod panel_ui;
/// The presentation face a demo can add. See its module docs.
pub mod platformer_presentation;
pub mod quality;
pub mod reading_layout;
pub mod rendering;
/// Profiling-only presentation census: cameras/views, offscreen targets, portal
/// capture rigs, the draw population, and Bevy's render-pass diagnostics.
pub mod runtime_census;
pub mod screen_effects;
mod screen_pass;
pub mod ui_fonts;
pub mod ui_surface;
mod texture_mips;
/// The field of the void: a whole-screen pass that takes the colour out of
/// the picture near each visual with a `VoidAura`.
pub mod bubble_shield_fx;
pub mod gate_portal_fx;
pub mod spirit_field;
pub mod void_field;
pub mod themed;
