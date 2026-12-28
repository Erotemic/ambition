# Agent 2: story spine

**In hand:** items 8 and 9 (toothbrush session, sub-agent, 2026-12-28): the dialogue box beside the buttons, and
sleep rows for the townspeople. The session takes nothing after them: the usage is held low for a time.

**Order:** 9, 8, then the people who must watch: 6 and 7.

Item 6 needs a person: watch and hear the recorded run.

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
8. **[Let any player sit on any chair or couch](../engine/sit-on-any-seat.md).** (Jon, 2026-12-27.) Built. Open: the skirts of the two dwarfs and the kimono, and the
   main cast, who have a rig of their own.
9. **[People who talk look at each other](../engine/people-who-talk-look-at-each-other.md).** (Jon, 2026-12-27.) Built, cutscenes too. Open: optional talk rows for seated
   and lying people.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
