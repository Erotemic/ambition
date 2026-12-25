# UI, localization and accessibility

**State:** OPEN. The ownership of views and participants is urgent. Localization
and accessibility grow when a product needs them.

**Current authority:** [input, control and UI](../../systems/input-control-and-ui.md),
[local multiplayer and views](../../systems/local-multiplayer-and-views.md). The
[open-world page](open-world-runtime-and-residency.md) owns the split of views.

## Rules to keep

- **Settings ownership (Q68).** The shell owns audio, display, input,
  accessibility and language. The game owns difficulty, modifiers, combat, camera
  and access options for its mechanics. Each game selects its pages.
- **Hover is a third state (Q70).** Selected is the active value. Focused is the
  keyboard or pad cursor. Hovered is under the pointer. They must look different.
  Hover never uses the focus color, and it does not move the cursor or the launcher
  selection. A press activates the row.
- **The game owns its shown text.** Each line is a key in a pack file
  (`ambition_content_pack::shown_text`). Admission refuses a missing line, an
  unknown line and an unknown hole. A key names a line, not its words. Do not use a
  displayed string as the key of an entity, technique or provider.
- **The engine's own words stay in Rust for now** (maintainer, 2026-10-18). Labels
  of settings, "Talk" and "HP" are below the pack loader. Do not add a dependency
  between crates only for them. When localization starts, the shell gets a text
  file.
- Use Bevy UI. Do not write a second widget framework.

### Launcher theme, quality and provider composition

A provider names the look of its launcher row with a semantic key
(`with_launcher_look`). The host resolves it, and an unknown key gives the default.
Do not add a route-name test to the shell. The backdrop follows the quality while
the launcher is open. Quality never changes focus, routes or input.

### Tests of menus

`Interaction` is an engine output. In a small crate app, a test must write it. In
the assembled host, Bevy writes it from the pointer in each frame, and your value is
lost before a consumer reads it. In the host, test the wiring instead: the road is
installed, the entities have their markers, and the message moves the state.

## Open work

- **Move the `gameplay` settings to the game (Q68).** Difficulty, assist, player
  damage and portal facing are still in the shell's `UserSettings`. The admission
  road that they need exists.
- **HUD readouts are one for each session.** The declared readouts must follow the
  participant. Two HUDs in one stack must also show whose they are.
- **The colorblind filter does not reach the HUD and the menus.** They are drawn
  after the camera filter. Find each cue there that is a colour alone.
- Text and UI size that the player sets, when a target needs it.
- The Bevy accessibility tree, when menu use without sight has a target.
- Captions for sounds that are not dialogue.
- **Localization** starts with the first translated target. There is no catalog and
  no locale switch. Resolve text at the presentation boundary, and report a missing
  key with its source.

## Open design questions

- What does focus do when two local players use different views and one opens a
  menu?
- Which menus stop the simulation, and which stop only one player?
- What is the source format of a translation?
- Which accessibility features must the first release have?
- Which view shows a dialogue when the views are shared or split?
- Which UI parts can be a public Bevy crate? `ambition_ui_nav` is a candidate if it
  stays independent of the game modes.
