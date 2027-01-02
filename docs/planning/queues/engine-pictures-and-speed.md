# Agent 4: engine, pictures, sound and speed

**In hand:** items 3, 7 to 11 and 14 to 16. Strike surfaces in `frontier.ldtk`. Sound sources in `frontier.ldtk`, `automaton.ldtk`, `fantasy.ldtk` and `pirates_and_ninjas.ldtk`.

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

3. **Tell a usable thing from scenery** (P1, M; Jon 2026-12-29). Tint is not enough.
   Build one cue that works without colour, in one room with look-alike props.
   Capture it and let Jon judge. See
   [things are not characters](../engine/things-are-not-characters.md).
7. **Weather for more places** (P2, M): the moor, the coves, and dry wind with dust in
   the West. Add the `in_rain` rows of the residents.
8. **Background people from a seed** (P2, L), for one town first. See
   [runtime equipment](../engine/runtime-equipment-and-character-composition.md).

## Sound

9. **Sounds that come from places** (P2, M). No map has a `SoundSource`, and the
   editor and the game support it. Put loops of a forge, a mill, the sea and machines
   in 8 to 12 rooms. Ask the writer of a map that is not yours.
10. **A struck wall sounds like its material** (P2, M; Jon 2026-12-15).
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
