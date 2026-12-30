# Agent 2: story spine

**In hand:** nothing.

**Order:** 13 steps 1 and 6 (small), 12, the rest of 13, 10, 9, 8, then the people who must watch: 6 and 7.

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
10. **A person who is sent somewhere starts at once and does not stop at a ramp.** Found 2026-12-28 with Garrett at
   the cart. He waits about 1.6 s, because the route map of the room is asked for only when he is sent. Then he stops
   at the ramp, because a slope is handled like a jump. The change is for everyone who walks.
11. **`scout_defends_the_workshop_at_night` fails** (2026-12-28, also without the changes of that day). It passed on
   2026-12-25. Find the change that broke it.
12. **[The salt mine trip](../game/salt-mine-trip.md).** (Jon, 2026-12-28.) The party keeps the player's pace, comes through doors with them, goes in when
   they go in, and fights as five people. Also the slug that turns too fast, and who can double jump. Built. Open: [the slug comes first](../game/salt-mine-trip.md#open-the-slug-comes-first-jon-2026-12-29), and the way out is shut until it is beaten.
   **Start with [the mine is the first dungeon](../game/salt-mine-trip.md#open-the-mine-is-the-first-dungeon-jon-2026-12-29)** (Jon, 2026-12-29): a key in a big chest, a chained door, a drop, three carrots for the slug, and bars before the prize. It moves the rooms that the rest needs.
   Then [three salt elementals before it](../game/salt-mine-trip.md#open-salt-elementals-before-the-slug-jon-2026-12-29) (small), [it calms down and can be petted](../game/salt-mine-trip.md#open-the-slug-calms-down-jon-2026-12-29), and [polish its fight](../game/salt-mine-trip.md#open-polish-the-slugs-fight-jon-2026-12-29).
13. **[Alice and Garrett at the desk](../game/alice-and-garrett-at-the-desk.md).** (Jon, 2026-12-29.) A script poses them both, so neither turns to the player, and Alice snaps, is stiff and does not speak.
   Seat them on their stools. Put the one who speaks into the talk. Alice's chair rows need a machine that publishes art.
14. **[The house that moves, in Mara Town](../game/unfinished-dimension.md#the-house-that-moves-next-small).** (Jon, 2026-12-29.) Place `npc_smart_house` in the gap by the Works, on a short patrol. Small.
15. **[Jem and Dill, the second and third player](../game/jem-and-dill-co-op.md).** (Jon, 2026-12-29.) A second player is a copy of Scout now. Steps 1 to 3 need no art: the seat's robot, `{player()}` in the lines, and the resident who steps out.
16. **[Badely's ship flies](../game/badelys-ship-flies.md).** (Jon, 2026-12-29.) From the sea to the clouds to the stars, and both ships of a raid in one room with a plank. Step 1 first.
17. **[The bow tie, and a machine that dyes bows](../game/bow-tie-and-dye-press.md).** (Jon, 2026-12-29.) Garrett offers a bow tie after a no to the bow, and Scout gets both. Steps 1 and 2 are small. The dye press comes after.
18. **[The workshop charger](../game/workshop-charger.md).** (Jon, 2026-12-29.) One press ends the first day with no question. It must charge and save, then ask, and be a normal station after the raid.
19. **[Room to hit the practice bag](../game/workshop-practice-floor.md).** (Jon, 2026-12-29.) The bag stands in a pit between two blocks. Clear the floor. Small; one map change with items 17 and 18.
20. **[Packed suitcases in the spectral wing](../game/hylberts-hotel.md#packed-suitcases-in-the-spectral-wing-open-jon-2026-12-30).** (Jon, 2026-12-30.) Small: the cases are drawn, and stand in four rooms. They break, and the squares fly out: do it with step 1 of [what a broken thing leaves](../engine/what-a-broken-thing-leaves.md).

## Acceptance

- The Western route uses milestones, and no scene there needs a negative list
  of other scenes.
- A broken link in the story fails the content check and names the row.
- The route test can start at each milestone.

## Requests

- **Jon:** may `capital_bookseller`, `capital_vendor` and `port_brine` be published again with sleep rows? Their faces
  change slightly.
