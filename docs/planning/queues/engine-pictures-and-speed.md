# Agent 4: engine, pictures, sound and speed

**In hand:** items 1 to 4, graphics memory, railway, interaction cue and power field (no map file).

**Result:** the game never stops drawing, each place has its own sky and sound, and
the build and the tests are quick.
**Writes:** the render, asset, audio and map-drawing crates, `game_look.ron`, weather
rows, measurements and the test suite.
**Owners:** [asset preparation](../engine/asset-preparation-and-residency.md),
[belt frame cost](../engine/belt-frame-cost.md),
[music programs](../engine/music-programs-and-playback.md) and
[test suite](../test-suite-rationalization.md).

Sizes: S is hours, M is a day, L is more than a day.

## Memory and speed

1. **Graphics memory fills, and then the game stops drawing** (P1, L; Jon
   2026-12-29). The game held 3,271 pictures (5.4 GB) and never drew half of them.
   Three separate parts:
   - Load the characters of a wide room, and of a large neighbour, by distance
     (`room_transition_assets.rs`).
   - Drop pictures that nobody draws, and name who asked for each one
     (`image_stages.rs`).
   - After `OutOfMemory`, drop unused art and try one new renderer
     (`render_recovery.rs`).
2. **The railway room** (P1, M to L; Jon 2026-12-24). Do not write platforms that are
   out of view, load the pictures of a wide room by distance (with item 1), and start
   fewer systems in each tick. Do not patch Bevy. The split of the stage waits for Jon.

## Look

3. **Tell a usable thing from scenery** (P1, M; Jon 2026-12-29). Tint is not enough.
   Build one cue that works without colour, in one room with look-alike props.
   Capture it and let Jon judge. See
   [things are not characters](../engine/things-are-not-characters.md).
4. **A powered Mallory in another colour loses her energy field** (P2, S).
   `power_field.rs` finds the field by the sheet's `target`, and a colour sheet has
   a different target. Find it by the base sheet.
5. **Depth and edges of scenery** (P2, L; Jon 2026-12-15). First a blur value for each
   far layer (M). Then dressed edges on walls. See
   [silksong notes](../game/silksong-notes.md).
6. **Colours for the areas on the other maps** (P2, S; Jon 2027-01-01). Only Art has
   `tint` rows in `area_cards.ron`. Choose colours for the areas of each released
   dimension. Put no icons of places on a map. See
   [map drawings](../engine/map-drawings.md).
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
12. **The underwater mix follows the wrong body** (P2, S) when a player rides, possesses a
    body or has a second view.

## Tests and builds

13. **A content check fails on a missing track** (P1, S).
    `art_inspection_reports_missing_music_without_hiding_characters` in
    `ambition_content_cli` is red: `--inspect-art` stops where it must give a warning.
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
