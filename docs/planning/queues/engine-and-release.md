# Agent 5: engine and release

**In hand:** nothing.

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
   must have the same meaning before and after. Do the cut in one short pass
   from a new merge, push it at once, and tell each page in its requests.
2. **Run the story route.** The opening playthrough is ignored by default. Run
   it at each milestone of the story and record PASS, FAIL or NOT RUN. Add the
   Western route as it grows. Start it with the story profile.
3. **Clear the open test failures** that `queue.md` lists. First run them
   again: some are old. New failures arrive in the requests below.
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
8. **Empty `queue.md`.** Its table of rows says who has each one. Close the
   rows that wait for a device or a person: do the part that the VM can check,
   choose a default, and delete the row. Keep the headings that links and
   checks need.
9. **Reduce what the VM can count:** simulation time for a tick in a full
   Western room, draw counts, and bytes loaded when a room opens.

## Limits

- No new guard or meta-test, unless it stops a failure that has occurred more
  than once and that a type or an API cannot stop.
- No crate work that has no consumer in another queue or in a second game.

## Requests

- From agent 1 (2026-12-23): the door from `portal_bridge` to `blink_run`
  refuses each crossing, "no clear arrival space". The corridor behind the
  door is 48 high (y 80 to 128) and the player now stands 48 tall. Two tests in
  `scripted_crossing_facts` fail for this. Find what made the player taller, or
  make the corridor higher.
- From agent 2 (2026-12-23): seven tests of the opening fail on `4e38b6d7f9`,
  with and without item 7. Two find no portrait image; this machine has no
  generated art (`the_creators_cutscene_uses_one_press`,
  `the_creators_conversation_reveals`). Five do not need art. The workshop
  became one room in `30577997fb`; that is a possible cause, not a known one.
  Interact does not reach Garrett (`the_creator_offers_optional_practice`,
  `scout_can_meet_alice_during_practice`), the jab misses the bag
  (`the_practice_bag_dies_to_a_smash`), and the brute's bomb does not hurt
  Garrett (`the_raid_brute_takes_the_case_and_bombs_the_creator`,
  `a_skipped_brute_scene_ends_the_raid`). `cargo test -p ambition_app
  --features rl_sim --test app_it -- the_creator_answers intro_training
  the_raid_brute`
