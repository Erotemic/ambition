# Agent 2: story spine

**In hand:** items 8 and 9 (toothbrush session, sub-agent, 2026-12-28). Item 6 needs a person: watch and hear the recorded run.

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
7. **[A character that leads you keeps your pace](../engine/leading-the-player.md).** Built. Left: play or film three walks and judge the numbers.
8. **[Let any player sit on any chair or couch](../engine/sit-on-any-seat.md).** (Jon, 2026-12-27.) Steps 1 to 3 are done, and six more people have the
   rows. Open: publish the chairs and those people, the garments that break (step 4), and the move into the engine (step 5).
9. **[People who talk look at each other](../engine/people-who-talk-look-at-each-other.md).** (Jon, 2026-12-27.) Done for overheard scenes, tables and
   a resident's lines. Open: the conversation with a player (Jon sees stills first), the cutscene, and the optional seated and lying rows.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
