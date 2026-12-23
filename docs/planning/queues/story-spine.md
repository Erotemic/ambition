# Agent 2: story spine

**In hand:** item 6. Agent 2 also does the item that it waits for: item 3 of
the engine and release page.

**Result:** authors can write a long story with branches, see its state, and
test any part of it without playing all of it.
**Works in:** `ambition_cutscene`, the quest and content schemas, content
validation, the walk helpers of the app tests.
**Owners:** [story sequences](../engine/story-sequences.md) and
[world facts](../engine/world-facts-observations-and-memory.md).

This work does not add a universal sequencer. Scenes, dialogue and encounters
keep their cursors. A milestone is a declared fact that they share.

## Items

6. **Close Act Zero.** Start after agent 5's item 3, on a checkout with the
   generated art: a recorded run without it shows placeholders, and bodies and
   attacks can have the wrong size. Make one continuous recorded run, correct
   what the run shows, and close the list in [its owner](../game/act-zero.md).

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
