# `ambition_input` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_input** — Device -> engine-owned `ControlFrame` input adapter layer for the sandbox.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`actions`](src/actions.rs) | The `InputAction` leafwing action enum. |
| [`active_input`](src/active_input.rs) | Most recent genuine input device per seat and across the machine. |
| [`axis`](src/axis.rs) | Physical axis sources. |
| [`bindings`](src/bindings.rs) | One authority for "which physical control is this action on". |
| [`channels`](src/channels.rs) | Mapping between local input sources and dense session control channels. |
| [`contextual`](src/contextual.rs) | Contextual button sampling and physical press history. |
| [`control`](src/control.rs) | Device adapters that build the engine-owned `ControlFrame` resource. |
| [`cues`](src/cues.rs) | Resolved UI cues: what the submit controls do now, in the owning surface's words. |
| [`game_controls`](src/game_controls.rs) | The controls of one game: the verbs it speaks, and the rows it places itself. |
| [`glyphs`](src/glyphs.rs) | Device-conditional glyph rendering for a seat's bindings. |
| [`local_seats`](src/local_seats.rs) | Which controller each participant seat hears. |
| [`menu`](src/menu.rs) | Menu-side input vocabulary: the `MenuInputFrame`, `MenuControlFrame`, and `MenuInputState` resources and the `MenuDir` / `analog_to_dir` helpers. |
| [`motion_input`](src/motion_input.rs) | Motion-input gesture recognition: a rolling directional buffer, a generic ordered-subsequence matcher ([`MotionInputBuffer::detect_sequence`]), and an open, content-owned [`MotionTechniqueCatalog`] of named techniques. |
| [`participant`](src/participant.rs) | The persistent input participant — the person in front of a controller. |
| [`presets`](src/presets.rs) | Device key labels and preset data types. |
| [`press_all_action_update`](src/press_all_action_update.rs) | Leafwing's `update_action_state`, without the clash pass where it does nothing. |
| [`rebind`](src/rebind.rs) | Pure capture of physical input into persisted binding overrides. |
| [`rebind_capture`](src/rebind_capture.rs) | Capture state for menus that assign a physical control to an action. |
| [`seating`](src/seating.rs) | Where a session's local seats come from, and who decides. |
| [`semantic`](src/semantic.rs) | Open semantic action vocabulary between physical bindings and consumers. |
| [`settings`](src/settings.rs) | Controls / input settings. |
| [`sources`](src/sources.rs) | Physical input-source identity and participant assignment policy. |
| [`table`](src/table.rs) | Compose the declared policy into an effective contextual binding table. |
| [`touch_device`](src/touch_device.rs) | Leafwing input kinds for the raw virtual touch device. |
| [`touch_state`](src/touch_state.rs) | Raw state and identities of the virtual touch device. |
| [`verbs`](src/verbs.rs) | The verbs of a platformer body, declared as any game declares its own. |

_26 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
