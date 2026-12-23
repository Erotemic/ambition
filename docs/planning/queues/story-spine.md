# Agent 2: story spine

**In hand:** item 1, milestones as data (2026-12-23).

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

1. **Milestones as data.** A row gives an id, what must be true before it,
   what makes it true and what replaces it. A condition can ask for a
   milestone. Use the first Western item as the first customer.
2. **Checks at load.** Report a fact that is read but that nothing writes, a
   milestone that nothing can reach, and two scenes that can start together.
   Count all the ways to write a flag, `seen_flag` and arrival facts included.
3. **Start at a milestone.** A run and a test can begin at any milestone, with
   its facts, cast places and items. It uses the ordinary save road.
4. **What next.** The journal shows the current lead in the words of a
   character. It comes from the milestones. A player who returns after a month
   can continue.
5. **Outcomes from activities.** A song, a card table or a fight gives a named
   result that a milestone can use.
6. **Close Act Zero.** Start after agent 5's item 3. Make one continuous recorded run, correct what the run
   shows, and close the list in [its owner](../game/act-zero.md).
7. **Then move Act Zero to milestones.** The two recorded orders of the opening
   must give the same scenes before and after.

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

None.
