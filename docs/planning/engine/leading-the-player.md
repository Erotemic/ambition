# A character that leads you keeps your pace

**Status:** The simulation checks pass. The camera checks continue.

Jon (2026-12-26): "when you're trying to follow characters, they often move much, much slower than you do. [...] They need to rubber band somehow."

The rule and its numbers are in `body/lead.rs` (`ambition_platformer2d_actor`), and what it does is in
[character journeys](../../systems/character-journeys.md#a-traveler-who-leads). The walks of the West that went at 40 px/s now go at 150.

## Travel and camera checks

- `bb647cbd30` removes a second stop before a jump. A traveler can start
  a leg while the route is in the queue. The two guide tests check the
  wait, restart and lead. The party uses separate places. See the
  [salt mine trip](../game/salt-mine-trip.md).
- Medium, perspective, player camera. Geppetto stayed in view through the
  first gallery, crossed first and was in view in the storeroom. The view
  extends at least 347 px each way there.
- Bob crossed the well in view. If Scout waits after the well, Bob can
  cross East Farm in view. At a full run, Scout can still leave Bob behind
  on the slopes and enter the Fell alone. Check the speed on changes of
  slope and at the edge of the next room.
- `ba09b1b8a2` gives Scout four seconds to follow Fia before the story
  puts her at the research site. She stayed in view on the way through
  the workshop, market and terminus. She crossed into High Country with
  Scout. The view extends 313 px each way in the workshop and at least
  569 px outside. The shortcut and return to Oiler passed
  `the_outcrop_takes_one_part_of_a_joined_thing`.
- Check the feet at up to 1.75 times the usual stride.
