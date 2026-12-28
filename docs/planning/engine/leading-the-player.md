# A character that leads you keeps your pace

**Status:** built and tested without a picture. Someone must follow a leader through each walk below and judge the numbers.

Jon (2026-12-26): "when you're trying to follow characters, they often move much, much slower than you do. [...] They need to rubber band somehow."

The rule and its numbers are in `body/lead.rs` (`ambition_platformer2d_actor`), and what it does is in
[character journeys](../../systems/character-journeys.md#a-traveler-who-leads). The walks of the West that went at 40 px/s now go at 150.

## Left

- **Play or film, at the player's camera:** Bob from the meadow to the barrow, Geppetto's west wing, and Fia through the capital. The leader stays on
  the screen for all of each walk. Check that `WAIT_AT` (300 px) is inside the view at each zoom there.
- **Feet:** a body with short legs goes up to 1.4 times its own top speed while it leads. If that looks like a slide, check `gait_cycle_px`.
- **After a door** the leader does not wait in the next room by a rule of its own. It waits at the door before it crosses, so the player is near.
- **A party** (a journey with a `commitment`) does not lead yet. That is step 2 of [the salt mine trip](../game/salt-mine-trip.md).
