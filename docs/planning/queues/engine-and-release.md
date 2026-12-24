# Agent 5: engine and release

**In hand:** item 3, for Act Zero: Bob's rescue that can be lost, and the night
raid test that is red (2026-12-24, a worktree). The Hobford polish that Jon asked
for lands first. Files: `fantasy.ldtk` and its `intro` generator,
`dialogue/sandbox/intro.yarn`, `npc_lives.ron`. Then item 1.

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
3. **Clear the open test failures.** The opening and the crossing tests pass
   (2026-12-23). New failures arrive in the requests below.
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

Defects that the planning cleanup of 2026-12-23 read in source. Each has an
owner page. None has a new failing test yet.

- **A guest builds spawn rows into the room that it leaves.** The notes say the
  `inn-split` case of `scripts/checks/check_hosted_world_link.py` fails. Run it
  first. Owner: [hosted prediction](../engine/hosted-prediction-contract.md).
- **Two peers can differ about a held portal pair and have equal checksums.**
  `HeldPortalPairs::encode_cursor` omits `phase` and `closes_on_use`. In the
  same crate, `despawn_orphaned_portals` compares pair numbers across all rooms.
  Owner: [portal open work](../engine/portal-parts-similarity-and-chirality.md).
- **A script drive can stay on a body after its script entry is gone.**
  `CommandedVelocity` keeps no issuer. Owner:
  [scripted travel](../engine/scripted-travel-and-navigation-execution.md) (TR1).
- **Audio.** `AudioEnvironment::advance` depends on the frame rate, against its
  own comment. `gate_portal_audio.rs` compares ripple counts, so a gate sound is
  lost when one body replaces another. Owner:
  [remaining gameplay work](../engine/remaining-gameplay-and-authoring-work.md).
- **The colorblind setting does nothing.** No renderer reads it. Owner:
  [UI and accessibility](../engine/ui-localization-and-accessibility.md).
- **Defects from the review of Jon's private list, 2026-12-24.** Four are high:
  Bob's rescue can be lost, a provoked NPC is not a foe to player targeting,
  crawlers leave the room, and a provoked flyer toggles flight on each tick.
  Owner: [review findings](../remaining-items-and-review-from-untracked-todo.md#1-code-review-findings).
- **Defects from the static code review, 2026-12-24.** Nobody has reproduced them:
  confirm one before you fix it. Three are high: a second player never dies from a
  fall, a rewind of one hosted room ends the table games in the others, and a
  replayed room loses messages.
  Owner: [static review findings](../static-code-review-2026-12-24.md#3-findings).
- **Tests that are red without a queue's change** (agent 3, 2026-12-24; the
  first two failed on `f8483579b5` too).
  - The same command with `holding_right_climbs_floor_after_floor`: the player
    comes into floor 0 of the hotel off the floor, at (96.5, 453.6). It was red
    on `154aeb09d` too (agent 1).
  - `cargo test -p ambition_app --test app_it one_update_one_tick`: "the match
    never staged".
  - The same command with `scout_defends_the_workshop_at_night -- --ignored`:
    "the raid was not called".
  - `cargo test -p ambition_workspace_policy`: 12 findings in `engine_policies`
    at `a34ab09a4a` (8 on 2026-12-23; merges add more).
  - In the sprite renderer, `tests/test_goblin_fighter.py` (three chair rows
    with no pose) and `tests/test_goblin_locomotion.py` (the forest spear's
    grip).
