# Lessons: LDtk, assets, audio and Android

Each entry starts with the symptom. Search for the symptom words first.

## A door does nothing: `LoadingZone.target_room` is valid JSON but fails the lookup

**Root cause:** the field needs the `activeArea` id, not the level identifier.

## A Door zone hangs in mid-air, and nobody can reach the room

**Symptom:** the target resolves, and the room count is correct. Only a warning
says "Door with no walkable surface".

**Root cause:** the door used the height of the SOURCE room.

**Fix:** use `snap_to_surface`, or a slot from `door free-spots`.

**Takeaway:** "the target resolves" is not "the player can reach it".

## Coloured or duplicate squares draw over the IntGrid

**Root cause:** the LDtk plugin renders IntGrid cells by default, with no tileset.

## A staircase smears, or `cWid` is wrong by one

**Root cause:** LDtk calculates `cWid` as `ceil(pxWid / gridSize)`, not floor.
A wrong width shifts each row.

## Diagonal collision gives tall vertical bars

**Root cause:** a greedy row-major rectangle merge gives legal but tall
rectangles. Do not use the shape of the merge as a gameplay fact.

## A level appears far from its strip after `area create --replace-existing`

**Root cause:** the area spec has an old `world_x`. The live LDtk file moved.

**Fix:** compare the spec position with the live level first. The live file is
the authority for layout.

**Takeaway:** change LDtk files with `ambition_ldtk_tools`, never with `sed`.

## Python reads a RON enum as `{}`

**Root cause:** the `python-ron` parser drops the name of a unit variant.

## A character has the wrong size after a sheet changes

**Root cause:** `collision_scale` is relative to the body's part of the frame
(`body_pixel_bbox`). A new crop changes the frame, and the frame is a divisor.

## A character comes back with another character's art

**Root cause:** two sheets declare the same rig target, or a full publish and a
targeted publish give different art. A registry with "last one wins" hides it.

**Takeaway:** a build must know its own inputs. Refuse a shared key; do not pick.

## Lower quality makes memory worse, or a setting "works on next load"

**Root cause:** the new tier loads beside the old one, and bodies keep their old
handles.

**Takeaway:** a quality change must convert what is on screen and release what it
replaces. Compare the resident total before and after.

## A room change flashes squares, then placeholders, then characters

**Root cause:** the cover left when the room was committed, not when it could be
presented.

**Takeaway:** log at BEGIN, not only at the successful end. A load that never
finishes is the case that needs the log.

## Setup says "completed" and the art or the music is wrong

**Root cause:** an optional input was absent, and the tool substituted silently.
In the opposite case, a report whose exit code means "findings exist" stopped
the complete regeneration under `set -euo pipefail`.

**Takeaway:** a degraded result must say so. An exit code answers one question:
branch on it at each call that is not a gate.

## Two sources of music play at the same time after a restart

**Symptom:** the room track and the adaptive layers are both audible.

**Root cause:** the mode changed to "simple track" while the adaptive cue was
still active. The same-cue fast path then skipped the stop.

**Takeaway:** write the invariant down (a simple track is audible only if no
adaptive cue is active). Change the mode when the tail ends, not when it starts.

## The boss music never plays

**Root cause:** a map got a new key, and one read-only `.get()` kept the old key.
It returned `None`, which means "no boss".

**Takeaway:** when you change a map key, examine EVERY `.get`, `.entry` and
`.contains_key`. A wrong read fails silently.

## An SFZ instrument renders but is silent, an octave low, or always the same

**Root cause:** `pitch_keycenter` can be wrong, and keyswitches or startup CC
values are part of the instrument.

**Takeaway:** "rendered" is not "validated". Compare the region metadata, the raw
sample and a rendered probe. Report an octave mismatch; do not transpose to hide
it. An alias that resolves does not prove that this machine has the library.

## Android: the APK installs and then does not start

**Root cause:** each layer fails in turn: Gradle, the manifest activity, the
AppCompat theme, the native library, then
`cannot locate symbol "android_main"`.

**Takeaway:** read `adb logcat` and name the layer before you change anything. Do
not assume that `adb install` flags are portable.

## Android: the file is in the APK, but the loader does not find it

**Root cause:** `std::fs` cannot read APK assets. Host path checks are not valid
on the device.

**Fix:** use the Bevy asset reader, or embed the bytes.

## Android: `Path not found` for assets that work on the desktop

**Root cause:** the package walk skipped symlinks. The asset contract came from
the SAME walk, so "final package matches asset contract" passed.

**Takeaway:** two views from one broken enumeration cannot disagree. Compare the
package with an independent list.

## Android: the world is frozen after suspend and resume, but menus work

**Root cause:** `InsetsChanged` can give a short false suspend. Code that
restored the old mode consumed the saved value before it tested the condition.

**Fix:** a suspend asks for the pause menu, and nothing is restored automatically.

**Takeaway:** a frozen world has two causes, the game mode and the simulation
clock. Use frame numbers, not timestamps, to find the order.

## Android: what an agent cannot verify

An agent with no device must not write "verified on Android". Write "type-checked
for the target" or "predicted from the desktop". GPU preprocessing can fall back
to the CPU on a phone, so draw count costs more there. These log lines are
normal: `InsetsChanged` TODO from winit, `Failed to start Gilrs`, and
`TEXTURE_BINDING_ARRAY is not supported`.
