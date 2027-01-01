---
status: current
last_verified: 2027-01-01
---

# Gameplay presentation profiles

A profile says where the gameplay camera renders on the display, and where important subjects stay in that
picture. The type docs of
[`gameplay_presentation`](../../crates/ambition_platformer2d_shared_tangle/src/gameplay_presentation/mod.rs)
give the axes: viewport, framing, screen occupancy and activation.

## How it resolves

1. A provider declares its profiles. The host selects one for the environment.
2. `resolve_host_gameplay_presentation` (`ambition_platformer2d_host`) resolves the layout one time for each frame.
   It reads the window, the safe-area insets, the controls and the HUD.
3. Each consumer reads `ResolvedGameplayPresentation`. A camera, HUD, touch control or pointer does not compute its
   own margins.
4. `ambition_render::gameplay_surround` draws the area outside the viewport. The player HUD can use a region of it.

## Limits

- `DisplaySafeAreaInsets` has a producer on Android only (`read_window_insets` in
  `game/ambition_app/src/host/platform/android.rs`). Other targets use zero insets. A target with a notch or rounded
  corners needs its own producer.
- `GameAuthored` and `DecorativeWorldExtension` have a base fill and no authored picture.
- Move a contextual control, or fade a presentation near the subject, only for an overlap that someone sees in the
  game. Do not build one manager for all HUD surfaces.
