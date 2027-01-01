# Web demos that are ready to play

**In progress.** Use [Hylbert's Hotel and Roo Badely](small-demos.md)
to improve the shared browser host. Allow a short wait before play so the
first room has its scenery, sound and controls. Show what is loading.
A player must be able to continue if the browser cannot play sound.

## P0 — Recover control after talking to the Homing Pigeon

A player reported a lock after talking to the pigeon in Hotel room
`25521`. The demo report includes the character, portraits and
[dialogue](../../../game/ambition_content/assets/dialogue/sandbox/math.yarn#L611).
The cause is open.

**Headless check passed** (`664d45fd05`). The test
`the_pigeon_gives_control_back_after_each_reply` takes the lift, enters
the room, selects each reply and checks movement, a second conversation
and the exit. The browser report remains open.

1. Trace the room instance, speaker, participant, dialogue node, available
   choices and input owner. Compare the simulation with the visible panel
   and focused choice. Check whether a pending portrait blocks the panel.
2. Fix the first point of failure in the shared dialogue, presentation or
   input system. Keep the generated room on the normal conversation path.

**Check.** In Chromium, check that choices and the keys to select and confirm them
remain visible. Repeat with a delayed portrait to isolate presentation.

## P0 — Account for missing scenery and lift sounds

**Publication check added** (`e14dd1a0ad`). The release check compares
required scenery, texture sizes, music files and lift cues with the library
before the finder can drop missing files. A local preview gives a warning.
`scripts/tests/test_package_publication.py` covers missing media. Both
demo selections passed the media check here. The Hotel bank has all five
lift cues. A browser can report zero HTTP errors if it never requests
a missing file. Keep the visual and sound checks below.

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

**Startup changes** (`2a406e1e33`). Title preparation, the room barrier
and playback use the day cycle's start hour before the clock starts.
The browser reports device state. It offers retry and mute if sound
fails or takes eight seconds. The room prepares the next phase track.
The four `music_preparation` tests passed. The browser panel alone passed
checks with a live device, a blocked device and no device.

**Open.** Check the complete game. Confirm that the current track
continues until its replacement is ready where the score requires it.
Compare network completion, decode time, backend state and output gaps
   with long frames. Repeat with cached audio under rendering load.
   If distortion persists, investigate audio scheduling and buffer
   underruns before increasing preload or changing the audio backend.

**Check.** Run the [browser audio checks](../../recipes/web-audio-manual-test.md)
with cold and warm caches. Include blocked audio, slow downloads, a lift
trip and a room change. Measure time to control and time to audible output
separately. Check output continuity after startup as well as the first sound.

## P1 — Show the controls that work now

**Controls added** (`fba6e6d11e`). The browser enables touch input and
shows a control strip for keyboard and gamepad. The Controls menu can
hide it. Dialogue shows the bound keys for choices. The lift has its own
controls. The focused checks cover dialogue, the menu and the touch
toggle. Check the layout and device changes in a browser.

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
