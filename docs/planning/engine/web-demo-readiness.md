# Web demos that are ready to play

**Proposed work.** Use [Hylbert's Hotel and Roo Badely](small-demos.md)
to improve the shared browser host. Allow a short wait before play so the
first room has its scenery, sound and controls. Show what is loading.
A player must be able to continue if the browser cannot play sound.

## P0 — Recover control after talking to the Homing Pigeon

A player reported a lock after talking to the pigeon in Hotel room
`25521`. The demo report includes the character, portraits and
[dialogue](../../../game/ambition_content/assets/dialogue/sandbox/math.yarn#L611).
The cause is open.

1. Enter the generated room through the lift and corridor. Start the
   conversation with the normal interaction control. Repeat from the same
   starting state for each of the three replies.
2. Trace the room instance, speaker, participant, dialogue node, available
   choices and input owner. Compare the simulation with the visible panel
   and focused choice. Check whether a pending portrait blocks the panel.
3. Fix the first point of failure in the shared dialogue, presentation or
   input system. Keep the generated room on the normal conversation path.

**Check.** Drive all branches in a headless session. After each last line,
verify that the participant can move, interact again and leave the room.
In Chromium, check that choices and the keys to select and confirm them
remain visible. Repeat with a delayed portrait to isolate presentation.

## P0 — Account for missing scenery and lift sounds

In the inspected checkout, the Hotel report named 17 background layers
that the published library lacked. These included the square's sky and
spire. The full sound bank lacked all five authored `world.lift.*` cues.
These observations apply to that checkout. A browser can report zero
HTTP errors when the game never requests a missing product.

- Compare required logical assets with the published library **before**
  the finder filters files. Compare required cue IDs with the contents
  of the bank. Include the lift motor, departure, chime and both door cues.
  Let the feature that requests a sound declare it. Use that declaration
  for selection and packaging.
- Report the room or feature, missing product and producer command.
  Distinguish deliberate omissions, optional media and missing required
  products. Warn in local previews. Stop a release package if required
  media is absent. Keep unrelated full-game assets outside the check.
- Check adaptive music descriptions and the texture tiers the browser
  will use. Use the same selection for embedded metadata and served files.

Use these commands to inspect the publication without changing it.

```bash
./scripts/regen/backgrounds.sh --plan --only-missing
./scripts/regen/sfx.sh --plan
```

If the products are missing, run the background and SFX producers, update
quality variants and [rebuild the demo](../../recipes/web-build.md#small-ambition-demos).
An existing bank can lack new cues. Use `./scripts/regen/sfx.sh` to repack it.

**Check.** Confirm that an absent required layer or cue names its owner.
After generation, inspect the square, lobby, corridor and spectral wing
in the default perspective view at Medium. Check a complete lift trip,
including the start and stop of the motor and one arrival chime.

## P1 — Prepare the sound that the room will play

One Chromium run reported an 11.6 s music gap. The loading code requested
the day track before playback selected the morning track. The trace also
reported a silent backend. It does not establish the cause of fuzzy audio.

1. Use one selection of the room, time phase and music state for
   [preparation](../../../crates/ambition_platformer2d/src/world_flow/music_preparation.rs)
   and playback. Keep prepared handles through the handoff. Reuse the
   [first-room loading check](../../../crates/ambition_platformer2d/src/world_flow/first_room_art.rs).
2. Fetch the effects bank and opening music at the title screen. Use the
   Start gesture to resume browser audio. Wait for the bank, decoded
   opening audio and a running audio context. Do not wait for playback
   that can start only after the room opens.
3. Show progress. On failure or timeout, offer retry and continue muted.
   Respect an existing mute setting. Prepare the next track before a
   room or phase change. Keep the current track until its replacement
   is ready when the score calls for continuous music.
4. Compare network completion, decode time, backend state and output gaps
   with long frames. Repeat with cached audio under rendering load.
   If distortion persists, investigate audio scheduling and buffer
   underruns before increasing preload or changing the audio backend.

**Check.** Run the [browser audio checks](../../recipes/web-audio-manual-test.md)
with cold and warm caches. Include blocked audio, slow downloads, a lift
trip and a room change. Measure time to control and time to audible output
separately. Check output continuity after startup as well as the first sound.

## P1 — Show the controls that work now

The desktop browser capture reported `NoControls`. The demo feature set
also omits `mobile_touch`. Keyboard hints and touch buttons serve different
needs. Both can read the existing
[control prompt](../../../crates/ambition_sim_view/src/control_prompt.rs).

- Show a compact action strip by default in demos. Follow the current
  participant, bindings, controlled body and last active device. Use key
  names or gamepad glyphs. Offer a setting to hide the strip.
- Replace movement and action hints with the applicable lift, dialogue
  or menu controls when that interface has input. Show a text label if a
  glyph is unavailable.
- Enable the existing touch overlay for web touch input. Keep taps on
  the same action bindings. Reserve space for controls so they do not
  cover dialogue choices or the lift keypad.

**Check.** Switch between keyboard, gamepad and touch during play. Rebind
an action. Verify the displayed action and the actual input together at
the lift, in the pigeon conversation and after returning to play.

## P2 — Offer optional audio preload

After the automatic path works, compare it with **Preload all demo audio**
in the web menu. Limit downloads to the selected demo. Show progress and
allow cancellation. Measure transfer, peak memory, time to play and gaps
on a later room change. Keep automatic preparation as the default.
Retain the option only if it improves playback at an acceptable cost.

## Check both demos

Use the [web build recipe](../../recipes/web-build.md) for a fresh build
and cold and warm browser visits. Repeat the shared checks on Roo's docks,
in the tavern film and on the voyage. Check the picture, audio and input
after the first room opens. Record the renderer, quality, device and
cache state with the results.
