# Queue: engine and release

**Result:** agents can work side by side, and there is always a build of the
story that we can trust.
**Works in:** crate boundaries, shared catalogs, the test runner, packaging.
**Owners:** [architecture](../engine/architecture.md),
[build and distribution](../engine/project-build-and-distribution.md) and
[test-suite rationalization](../test-suite-rationalization.md).

## Items

1. **Split the shared catalogs.** `character_catalog.ron` has 24,681 lines,
   and 376 commits changed it in 30 days. `prop_sheets.ron` had 264. Use one
   file for each character and one for each prop family. The compiled content
   must have the same meaning before and after.
2. **Run the story route.** The opening playthrough is ignored by default. Run
   it at each milestone of the story and record PASS, FAIL or NOT RUN. Add the
   Western route as it grows. Start it with the story profile.
3. **Clear the open test failures** that `queue.md` lists. First run them
   again: some are old.
4. **Make the package smaller.** The Android set was 3,181 MiB on 2026-12-20,
   with 1,059 MiB of music. About half of the music has no declaration in the
   Ambition pack. Check the other providers before a removal.
5. **Move NPC daily life out of the actor kernel.** Its seams are cut. Do the
   move when the Hobford work is quiet.
6. **Break up `ambition_platformer2d_shared_tangle`.** Construction and
   authored logic are the first two owners to name.
7. **Make the dependency chain shorter.** It is up to 25 packages deep, with
   optional dependencies counted. Join two crates when that makes the graph
   clearer. Do not carve only because a crate is large.
8. **Close the rows that wait for a device or a person.** `queue.md` has them
   for portals, the 2.5D view, the gate at startup, the giant's walk, the shark
   ride, the corral and two-pad play. Do the part that the VM can check, choose
   a default, and close the row.
9. **Reduce what the VM can count:** simulation time for a tick in a full
   Western room, draw counts, and bytes loaded when a room opens.

## Limits

- No new guard or meta-test, unless it stops a failure that has occurred more
  than once and that a type or an API cannot stop.
- No crate work that has no consumer in another queue or in a second game.
