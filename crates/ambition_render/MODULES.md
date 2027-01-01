# `ambition_render` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_render** — Ambition's Bevy presentation layer: the sandbox's default renderer.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`asset_census`](src/asset_census.rs) | Text census of texture decoding, in the style of the `[startup]` and `[schedule-census]` loggers in `ambition_dev_tools::profiling`. |
| [`attack_marks`](src/attack_marks.rs) | Draw the attack marks modules submit, as light in their rooms. |
| [`bubble_shield_fx`](src/bubble_shield_fx.rs) | The live layer of the bubble shield. |
| [`capture`](src/capture.rs) | Generic offscreen capture plumbing for composed apps. |
| [`control_glyphs`](src/control_glyphs.rs) | Load published control pictures through the selected sprite content. |
| [`cutscene`](src/cutscene/mod.rs) | Sandbox cutscene presentation overlay. |
| [`dialog_ui`](src/dialog_ui.rs) | Provider-selectable dialogue presentation. |
| [`folded_mesh`](src/folded_mesh.rs) | The one road for a mesh built on the CPU: lightning, lasers, any line or ribbon an effect lays out as triangles. |
| [`fx`](src/fx.rs) | Procedural visual effects for the sandbox. |
| [`gameplay_surround`](src/gameplay_surround.rs) | Fills the display area that the gameplay camera does not cover. |
| [`gate_portal_fx`](src/gate_portal_fx.rs) | The wormhole of a gate, at Ultra. |
| [`gizmos_on_demand`](src/gizmos_on_demand.rs) | Bevy's gizmos, asleep while nothing draws with them. |
| [`held_frame`](src/held_frame.rs) | Hold the last picture of a view while the world under it changes. |
| [`hud`](src/hud.rs) | Always-on player HUD: health, mana, and money meters (visible build). |
| [`late_mesh_specialization`](src/late_mesh_specialization.rs) | Request specialization when the GPU receives a delayed mesh. |
| [`lines`](src/lines/mod.rs) | Line effects: lightning, lasers, any look drawn along a line or round a body. |
| [`panel_ui`](src/panel_ui.rs) | The engine's drawer of open panels (`ambition_platformer2d_world::panels`). |
| [`platformer_presentation`](src/platformer_presentation.rs) | Generic platformer room presentation. |
| [`quality`](src/quality.rs) | Live resolved visual-quality resource. |
| [`reading_layout`](src/reading_layout.rs) | Where a block of text goes, for every overlay that shows one. |
| [`render_executors`](src/render_executors.rs) | The render sub-app's schedules run on the single-threaded executor. |
| [`rendering`](src/rendering/mod.rs) | Bevy presentation systems that project simulation/view state into visuals. |
| [`runtime_census`](src/runtime_census.rs) | Profiling-only presentation census: the views, targets and draw population Ambition hands the renderer. |
| [`screen_effects`](src/screen_effects.rs) | Whole-screen post-processing effects for presentation cameras. |
| [`screen_pass`](src/screen_pass.rs) | Camera post-processing with a separate pipeline and bindings for each effect. |
| [`spirit_field`](src/spirit_field.rs) | The field of a spirit: near each spirit the picture ripples, as air over a fire does, and takes the spirit's colour. |
| [`texture_mips`](src/texture_mips.rs) | Prepare repeating RGBA textures for filtered minification. |
| [`themed`](src/themed.rs) | Nodes that take their colours from the theme of the game on the screen. |
| [`ui_fonts`](src/ui_fonts.rs) | UI font loading for the presentation layer. |
| [`ui_surface`](src/ui_surface.rs) | Participant-owned UI regions resolved from the live view layout. |
| [`void_field`](src/void_field.rs) | The field of the void: the picture loses its colour, and a part of its light, near each void thing. |

_31 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
