# A character that leads you keeps your pace

**Status:** Bob, Geppetto and Fia passed the route and sprint checks.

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
- `24b5cb7b7d` and `83c0f40d1a` keep a stride through a slope and
  onto the flat ground beyond it. In the headless run, Scout waited
  107 ticks after the well. Bob reached the East Farm exit first.
  They entered the Fell 5 px apart. Bob led again and reached the moor.
- Without the wait, Bob lost the lead at the East Farm exit.
  `ccf1a9d527` keeps the pace and the lead for one crossing. With
  Scout at a full run, the gap at tick 740 was 263 px. At tick 1440
  it was 5 px. Bob took the lead again and reached the moor.
  Scout can still pass Bob at the well.
- `ba09b1b8a2` gives Scout four seconds to follow Fia before the story
  puts her at the research site. She stayed in view on the way through
  the workshop, market and terminus. She crossed into High Country with
  Scout. The view extends 313 px each way in the workshop and at least
  569 px outside. The shortcut and return to Oiler passed
  `the_outcrop_takes_one_part_of_a_joined_thing`.
- Bob ran faster than his feet could move. Renderer `4164df54` gives
  him a longer sprint. The Medium perspective capture in Lower Meadow
  shows a full cycle at 310 px/s. Both boots leave the ground between
  contacts. The 38 frames start at tick 614.
- Geppetto used the sprint at 310 px/s in the gallery. Fia had no
  sprint. Renderer `9b9b2739` adds one to all six forms and gives
  the distance per cycle. The Medium perspective capture in the
  workshop used all 12 poses from ticks 522 to 559 at 274 to 286 px/s.
  A market stall hid part of her stride.
