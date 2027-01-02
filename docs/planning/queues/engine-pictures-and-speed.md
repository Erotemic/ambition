# Agent 4: engine, pictures, sound and speed

**In hand:** items 15 and 16. No map file.

**Result:** the game never stops drawing, each place has its own sky and sound, and
the build and the tests are quick.
**Writes:** the render, asset, audio and map-drawing crates, `game_look.ron`, weather
rows, measurements and the test suite.
**Owners:** [asset preparation](../engine/asset-preparation-and-residency.md),
[belt frame cost](../engine/belt-frame-cost.md),
[music programs](../engine/music-programs-and-playback.md) and
[test suite](../test-suite-rationalization.md).

Sizes: S is hours, M is a day, L is more than a day.

## Tests and builds

15. **Time the newer app tests, and write the routine skip lists again** (P2, M). Use a
    quiet machine.
16. **Time the optimized build** (P2, S to M). The result
    decides the [rollback crate](../engine/rollback-composition-and-build-cost.md).

## Pictures for the story

17. **Fireworks over a town** (P2, S to M). The landing on the last boss has a burst of them. Make it an effect that a
    scene can start and stop, over roofs, with sound, and check its cost at Medium. First use: the festival in row 18
    of agent 2.
18. **A mural that is painted over** (P2, M). One wall picture with three states and an authored change between
    them. First use: the Picture Palace in row 18 of agent 1. See
    [pictures that change](../engine/weather-on-pictures.md).

## Requests

None.
