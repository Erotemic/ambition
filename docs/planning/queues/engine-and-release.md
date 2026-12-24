# Agent 5: engine and release

**In hand:** the requests at the end of this page, then item 4 (2026-12-24, the main
checkout). The sprite publication there is in use: do not start a second one.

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
3. **Make the package smaller.** The Android APK set is 2,565 MiB (2026-12-24, a
   debug-signed arm64 build on the VM; 3,181 MiB on 2026-12-20): pictures 1,579,
   music 730, the native library 219. Nobody has run this set on a device. Lossless
   WebP makes the pictures about 18% smaller, but the image loader and the
   publication must learn it. The library is 895 MiB before compression, and the
   sprite part tables are 391 MiB of it.
4. **Make the dependency chain shorter.** The longest one is 23 packages. A join
   of `actor_spawn` with construction gives 22. Join two crates when that makes
   the graph clearer. Do not carve only because a crate is large.
5. **Reduce what the VM can count.** See the numbers below.

## Story route

| Route | Test | Result |
| --- | --- | --- |
| Cart to the inn | `the_opening_is_played_from_the_cart_to_the_inn` | PASS 2026-12-24, 21 min |
| The Barrows first | `the_opening_is_played_the_barrows_first` | PASS 2026-12-24, 18 min |
| Bob joins the early fight | `bob_joins_the_early_fight_in_the_tomb` | PASS 2026-12-24 |
| Night raid | `scout_defends_the_workshop_at_night` | PASS 2026-12-24 |
| Start at each milestone, Act Zero and the arrival | `a_run_begins_at_each_milestone_*` | PASS 2026-12-24 |
| The bear, the warrant, the trial and the salt line | `the_cartographers_go_home_by_halfway_siding` | PASS 2026-12-24 |
| The freight party resumes from a save | `the_freight_party_can_resume_between_crossings` | PASS 2026-12-24 |
| Halfway Siding to Dry Dock and back | `the_western_line` (10 tests) | PASS 2026-12-24 |
| The Western fights | `the_western_fights_can_be_won` (2 tests) | PASS 2026-12-24 |

Run one with `cargo test -p ambition_app --test app_it NAME -- --ignored`. Each
process uses about 4 GB.

## Numbers of the VM

Measured 2026-12-24, at Medium, 1280x720.

| Count | Full Western room (`frontier_belt`) | `intro_hobford` |
| --- | --- | --- |
| Instructions for one tick | 5.5 M (its East Dunes part) | 5.1 M |
| Sprites drawn | 41 of 1,423 | 170 of 353 |
| Triangles sent, all quads | 1,576 | 858 |
| Triangles on the screen | 174 | 778 |
| Fragments shaded | 2.3 M | 9.7 M |
| Decoded pictures | 243 MB in 442 images | 197 MB in 425 images |

Before props loaded on demand, the East Dunes alone held 300 MB in 1,941 images
and Hobford 362 MB in 2,017.

- Tick: `scripts/measure/sim_tick_instructions.sh`. The rooms cost almost the
  same, so the cost is the fixed cost of the systems, not of the bodies.
- Draws and pictures: `AMBITION_PROFILE_CENSUS=1` with `capture_scene`. Read the
  `[census] draws`, `[census] render_pass`, `[census] assets` and
  `[image-census]` lines.
- The Western room sends 1,402 triangles that are off the screen. It is the
  first place to cut draws.
- Next: the start of the game. It takes about 65,000 M instructions, and the
  compile of the Yarn files is the largest part in the profile.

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
- **Defects from the review of Jon's private list, 2026-12-24.** The three high
  ones are fixed. Owner:
  [review findings](../remaining-items-and-review-from-untracked-todo.md#1-code-review-findings).
- **Code that the static review of 2026-12-24 did not read.** Its findings are
  settled. Read next: `movement/authority.rs` (second half) and the movement
  `kernel.rs`; room `construction` and `publication`; fighter `recovery`,
  `reeling`, `charge` and `ladder`; `actors/update.rs`; audio and camera files;
  the drawing code; the Python tools and the submodules.
- **Some rules take world +y as down.** No shipped room turns gravity where they
  run. Correct one before such a room uses it: `rescue_falling_bodies`,
  stand-to-break, `let_go_toward`, `BackLedge`, `bursts_into`,
  `past_the_rise_line`, and the sky edge of `detect_room_transition_system`.
