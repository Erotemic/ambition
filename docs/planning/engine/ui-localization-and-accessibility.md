# UI, localization and accessibility

**State:** OPEN. Localization and wider accessibility start when a product needs them.

**Current authority:** [input, control and UI](../../systems/input-control-and-ui.md),
[local multiplayer and views](../../systems/local-multiplayer-and-views.md).

## Rules to keep

- **Settings ownership (Q68).** The shell owns audio, display, input, accessibility and
  language. The game owns difficulty, modifiers, combat, camera and access options for its
  mechanics. Each game selects its pages.
- **Hover is a third state (Q70).** Selected is the active value. Focused is the keyboard or
  pad cursor. Hovered is under the pointer. They must look different. Hover never uses the
  focus color, and it does not move the cursor. A press activates the row.
- **The game owns its shown text.** Each line is a key in a pack file
  (`ambition_content_pack::shown_text`). Admission refuses a missing line, an unknown line
  and an unknown hole. Do not use a displayed string as the key of an entity, technique or
  provider.
- **The engine's own words stay in Rust for now** (maintainer, 2026-10-18). Do not add a
  dependency between crates only for them.
- Use Bevy UI. Do not write a second widget framework.
- A provider names the look of its launcher row with a semantic key (`with_launcher_look`).
  Do not add a route-name test to the shell. Quality never changes focus, routes or input.
- `Interaction` is an engine output. In a small crate app, a test writes it. In the
  assembled host, Bevy writes it in each frame, so test the wiring there.

## Open

- **Move the `gameplay` settings to the game (Q68).** `GameplaySettings` is still a part of
  the shell's `UserSettings`.
- **The colorblind filter does not reach the HUD and the menus.** They are drawn after the
  camera filter. Find each cue there that is a colour alone, and add a shape or a word.
- **Captions for sounds that are not speech.**
- **The launcher content appears at once.** Fade it from transparent to its authored
  opacity, and keep the backdrop opaque. Reuse the card fade in
  `crates/ambition_game_shell/src/basic_presentation.rs`. Input works during the fade.

Localization starts with the first translated target. Resolve text at the presentation
boundary, and report a missing key with its source. The size of text that a player sets and
the Bevy accessibility tree also wait for a target.
