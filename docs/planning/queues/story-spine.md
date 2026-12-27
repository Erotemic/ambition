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
8. **[Repair the days of residents, then use them in more towns](../engine/resident-days-review.md).** (Jon, 2026-12-26.) Some visits
   cannot happen, beds fail after midnight, and most residents stand still. Do
   the steps in order. Read from source; not run.
9. **[Let any player sit on any chair or couch](../engine/sit-on-any-seat.md).** (Jon, 2026-12-27.) The seat point in the art
   makes the seat, and the rows in the sheet make a body that can sit. Steps 1 and 2 go together. Step 3 needs the art publisher.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
