# Agent 5: engine and release

**In hand:** nobody.

**Result:** agents can work side by side, and there is always a build of the
story that we can trust.
**Works in:** crate boundaries, shared catalogs, the test runner, packaging.
**Owners:** [architecture](../engine/architecture.md),
[build and distribution](../engine/project-build-and-distribution.md) and
[test-suite rationalization](../test-suite-rationalization.md).

## Items

1. **Run the story route.** Run it at each milestone of the story and record the
   result in the table below. The long tests are ignored by default. Add the
   Western route as it grows.
2. **Clear the open test failures.** New failures arrive in the requests below.
3. **Make the package smaller.** The Android APK is about 2.4 GiB by an estimate
   from the file list (2026-12-24): art 1.4 GiB, music 0.7 GiB. Confirm it with a
   real build. Lossless WebP makes the art about 18% smaller, but the image
   loader and the publication must learn it.
4. **Make the dependency chain shorter.** The longest one is 23 packages. A join
   of `actor_spawn` with construction gives 22. Join two crates when that makes
   the graph clearer. Do not carve only because a crate is large.
5. **Reduce what the VM can count.** See the numbers below.

## Story route

| Route | Test | Result |
| --- | --- | --- |
| Cart to the inn | `the_opening_is_played_from_the_cart_to_the_inn` | PASS 2026-12-24, 21 min |
| The Barrows first | `the_opening_is_played_the_barrows_first` | PASS 2026-12-24, 18 min |
| Bob joins the early fight | `bob_joins_the_early_fight_in_the_tomb` | @TOMB@ |
| Night raid | `scout_defends_the_workshop_at_night` | PASS 2026-12-24 |
| Start at each milestone, Act Zero and the arrival | `a_run_begins_at_each_milestone_*` | PASS 2026-12-24 |
| The bear, the warrant, the trial and the salt line | `the_cartographers_go_home_by_halfway_siding` | PASS 2026-12-24 |
| The freight party resumes from a save | `the_freight_party_can_resume_between_crossings` | @FREIGHT@ |
| Halfway Siding to Dry Dock and back | `the_western_line` (10 tests) | PASS 2026-12-24 |
| The Western fights | `the_western_fights_can_be_won` (2 tests) | PASS 2026-12-24 |

Run one with `cargo test -p ambition_app --test app_it NAME -- --ignored`. Each
process uses about 4 GB.

## Numbers of the VM

Measured 2026-12-24, at Medium, 1280x720.

| Count | Full Western room (`frontier_belt_east_dunes`) | `intro_hobford` |
| --- | --- | --- |
| Instructions for one tick | 5.5 M | 5.1 M |
| Visible sprites | 41 of 250 | 170 of 353 |
| Fragments shaded | 3.0 M | 9.7 M |
| Decoded pictures | @MEM@ | @MEMH@ |

- Tick: `scripts/measure/sim_tick_instructions.sh`. The rooms cost almost the
  same, so the cost is the fixed cost of the systems, not of the bodies.
- Draws and pictures: `AMBITION_PROFILE_CENSUS=1` with `capture_scene`. Read the
  `[census] draws`, `[census] assets` and `[image-census]` lines.
- Not reduced yet: five aura sheets and the flame tongues load at full size at
  start (27 MB, `rendering/ignition.rs`), and no room drew them.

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
- **A generator keeps the portals of another room open.**
  `despawn_orphaned_portals` compares pair numbers across all rooms.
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
