# Agent 2: story spine

**In hand:** nothing. Item 6 needs a person: watch and hear the recorded run.

**Result:** authors can write a long story with branches, see its state, and
test any part of it without playing all of it.
**Works in:** `ambition_cutscene`, the quest and content schemas, content
validation, the walk helpers of the app tests.
**Owners:** [story sequences](../engine/story-sequences.md) and
[world facts](../engine/world-facts-observations-and-memory.md).

This work does not add a universal sequencer. Scenes, dialogue and encounters
keep their cursors. A milestone is a declared fact that they share.

## Items

6. **Watch Act Zero.** The continuous run is recorded and what its frames
   showed is corrected ([its owner](../game/act-zero.md)). Gated: a person
   watches and hears it, and judges its feel. The film is not in git; make it with
   `scripts/dev/act_zero_walk.sh`.
7. (Taken 2026-12-26, toothbrush session.) **[A character that leads you keeps your pace](../engine/leading-the-player.md).** (Jon, 2026-12-26.) Fia walks at one fifth of
   Scout's speed. Start with step 1.
8. **[Let any player sit on any chair or couch](../engine/sit-on-any-seat.md).** (Jon, 2026-12-27.) Steps 1 to 3 are done. Open:
   more bodies that can sit (step 4), and the move into the engine (step 5).
9. **[People who talk look at each other](../engine/people-who-talk-look-at-each-other.md).** (Jon, 2026-12-27.) An overheard talk draws text and
   never touches the bodies. Step 1 (Mara Town's placements) and step 2 (draw the `talk` row) are small and show at once.
   The default must be right for each posture (standing, seated, lying), with a warning where the art is missing and an override.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
