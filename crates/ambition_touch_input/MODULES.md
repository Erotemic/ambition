# `ambition_touch_input` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_touch_input** — Touch input adapter and on-screen controls.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`bevy_plugin`](src/bevy_plugin.rs) | Bevy wiring for touch input: the touch HUD's spawn and visibility lifecycle, and the collect step that turns joystick and button UI state into the virtual device's `MobileTouchState`. |
| [`gamepad_toggle`](src/gamepad_toggle.rs) | Q178: the small button that hides and restores the virtual gamepad. |
| [`layout`](src/layout.rs) | Layout values are bound to the visible circle, not to the square `Node` bounds. |
| [`menu_bridge`](src/menu_bridge.rs) | The touch pointer-gesture lane and the touch active-input marker. |
| [`placement`](src/placement.rs) | The touch HUD's resolved on-screen placement. |
| [`state`](src/state.rs) | Raw touch device state is owned by the input crate. |
| [`virtual_device`](src/virtual_device.rs) | The touch HUD collects state for the input crate's virtual device. |

_7 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
