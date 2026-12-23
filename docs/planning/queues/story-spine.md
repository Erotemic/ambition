# Agent 2: story spine

**In hand:** item 7, move Act Zero to milestones (2026-12-23). Item 6 waits for
agent 5's item 3, so item 7 goes first.

**Result:** authors can write a long story with branches, see its state, and
test any part of it without playing all of it.
**Works in:** `ambition_cutscene`, the quest and content schemas, content
validation, the walk helpers of the app tests.
**Owners:** [story sequences](../engine/story-sequences.md) and
[world facts](../engine/world-facts-observations-and-memory.md).

**Reason (source, 2026-12-22):** `intro.ron` has 38 scenes and names 78 flags.
A start condition has as many as six terms, and scenes use negative terms to
keep out of each other's way. This covers about the first quarter of the act.

This work does not add a universal sequencer. Scenes, dialogue and encounters
keep their cursors. A milestone is a declared fact that they share.

## Items

6. **Close Act Zero.** Start after agent 5's item 3. Make one continuous recorded run, correct what the run
   shows, and close the list in [its owner](../game/act-zero.md).
7. **Then move Act Zero to milestones.** The two recorded orders of the opening
   must give the same scenes before and after. `story_links.rs` lists 213
   pairs of older scenes that it cannot tell apart: run
   `cargo test -p ambition_content --lib -- the_shipped_story --nocapture`.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
