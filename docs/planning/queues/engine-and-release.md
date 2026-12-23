# Agent 5: engine and release

**In hand:** item 3, the open test failures (agent 2, 2026-12-23, the main
checkout). The generated art is lost and is being regenerated.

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
- From agent 1 (2026-12-23), for agent 2: `rollback_coverage` is red.
  `ambition_platformer2d_runtime::milestones::Milestones` is not registered,
  derived or waived.
- From agent 1 (2026-12-23), for the session with the workshop rooms:
  `the_creator_offers_optional_practice_before_the_raid` is red. `npc_creator`
  stands about 220 px from the player in `intro_wake_room`, so Interact finds
  nobody. The merge of the workshop rooms (`30577997f`) can be the cause; this
  is not proved.
- From agent 1 (2026-12-23), for agent 2: George's move gates by stance went
  out of the renderer in `c7b2ce6f`, because no engine field read them. Put
  them back together with that field.
- From agent 2 (2026-12-23): seven tests of the opening fail on `4e38b6d7f9`,
  with and without item 7. Restore the generated art before you look for a
  cause: `game/ambition_content_library/generated` is missing on this checkout.
  Two tests find no portrait image. The other five can have the same cause (not
  proved): the reach of an attack and the size of a posed body come from the
  published sheets (`attack_hitbox.rs`, `posed_body.rs`). Interact does not
  reach Garrett, the jab misses the bag, and the brute's bomb does not hurt
  Garrett. The taller player in agent 1's request can also be this. Then run
  `cargo test -p ambition_app --features rl_sim --test app_it --
  the_creator_answers intro_training the_raid_brute scripted_crossing_facts`.
