# Agent 4: engine, pictures, sound and speed

**In hand:** items 8, 11 and 14 to 16. No map file.

**Result:** the game never stops drawing, each place has its own sky and sound, and
the build and the tests are quick.
**Writes:** the render, asset, audio and map-drawing crates, `game_look.ron`, weather
rows, measurements and the test suite.
**Owners:** [asset preparation](../engine/asset-preparation-and-residency.md),
[belt frame cost](../engine/belt-frame-cost.md),
[music programs](../engine/music-programs-and-playback.md) and
[test suite](../test-suite-rationalization.md).

Sizes: S is hours, M is a day, L is more than a day.

## Look

8. **Background people from a seed** (P2, L), for one town first. See
   [runtime equipment](../engine/runtime-equipment-and-character-composition.md).

## Sound

11. **A scene asks for a music cue and its state** (P2, M), not only for a track
    name. See [music programs](../engine/music-programs-and-playback.md).

## Tests and builds

14. **Delete or join 312 crate tests** (P2, L; Jon 2026-12-27). One commit for each crate,
    rows with 85% first. See
    [the worklist](../test-consolidation-worklist.md).
15. **Time the newer app tests, and write the routine skip lists again** (P2, M). Use a
    quiet machine.
16. **Time the optimized build, and a script call in it** (P2, S to M). The first result
    decides the [rollback crate](../engine/rollback-composition-and-build-cost.md). The
    second lets agent 5 start its item 8.

## Requests

None.
