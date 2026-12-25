# Agent 5: engine and release

**In hand:** the frame cost of the belt (Jon, 2026-12-24, below).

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
3. **Make the package smaller.** *Done 2026-12-25:* a phone no longer gets the
   separate parts of 124 songs that play only as a whole mix
   (`unplayed_music_parts`): 375 files, 265 MiB. The files of the package are 2,217 MiB,
   from 2,482, without the native library. This was read from the packager's own list;
   no APK was built again. Before it, the Android APK set was 2,565 MiB (2026-12-24, a
   debug-signed arm64 build on the VM; 3,181 MiB on 2026-12-20): pictures 1,579,
   music 730, the native library 219. Nobody has run this set on a device. Lossless
   WebP makes the full-size pictures 13% smaller and decodes at the same speed
   (80 sampled, 2026-12-24): about 9% of the set. The loader must read a format
   from the bytes, and the package check compares the hash of each file, so
   convert before the contract is made. The library is 895 MiB before compression, and the
   sprite part tables are 391 MiB of it.
4. **Make the dependency chain shorter.** The longest one is 21 packages. A join
   of `actor_spawn` with construction gives 20, and changes about 70 files. Join two crates when that makes
   the graph clearer. Do not carve only because a crate is large.
5. **Reduce what the VM can count.** See the numbers below.
6. **Make the railway room cheap.** (Jon, 2026-12-24: 20 to 30 fps on toothbrush.)
   The [plan](../engine/belt-frame-cost.md) goes on from
   [the frame cost of the belt](#the-frame-cost-of-the-belt). Do it before items 3 to 5.
   Stages 2 to 7 are partly built (2026-12-25). A crossing on the VM has no long tick.
   Next: Jon's capture of a fast crossing with 4 CPUs, then what it shows.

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
  compile of the Yarn files was the largest part in the profile. The files are now
  parsed on 6 threads (2026-12-24); measure the start again.

## The frame cost of the belt

Jon's capture of 2026-12-24 (RTX 3090, VSync off, VM under load): 10.3 ms a frame
in small rooms, 14.1 ms in `frontier_belt`, 42 ms for 40 s after another agent
published art. Two causes of the 42 ms are fixed: the watch parsed every sprite
again, and it used every core.

- **A slow machine is slowed more than it should be.** The simulation runs 60
  ticks a second whatever the frame rate. So a frame costs `R / (1 - 60 T)`: `R` is
  the work of a frame, `T` the seconds of a tick. The formula gives the
  capture to 7%. In the belt `T` is 5.5 ms and `R` 9.7 ms. A load that makes all
  code 1.9 times slower makes a frame 3 times slower. Less `T` is worth more than
  less `R`.
- **`T` is a fixed cost.** 666 systems run in each tick, in any room. The first
  ones to cut asked the same questions each tick: whole-world scenes and
  `present_when`. The door locks no longer make a map each tick.
- **`R` grows with the room.** The belt has 6,572 transforms and 2,455 meshes; a
  small room has 989 and 722. `Update` is 5.6 ms there against 3.1 ms. See the next items.

Jon's Tracy capture of 2026-12-24 22:36Z, belt against a small frontier room.
Tracy makes all times too large, and a build ran on the VM for part of it: use
the ratios.

- **Catch-up is most of the difference.** A frame ran 3.4 ticks in the belt, 2.2 in
  the small room. The systems of one tick cost 1.5 times as much there.
- **Corrected, not yet measured in a game:** the trace named every block of the
  room each tick (124 us); the gate pictures compared each gate of the world
  with each prop of the room, each frame.
- **Also corrected:** a dormant traveler with no row searched each placement of
  each room each tick, and its system made new query state each tick (481 us, the
  second largest system). `RoomSet::placement` is the index.
- **Largest:** `integrate_sim_bodies`, 566 us a tick for 77 bodies. A resting body
  reuses its last step (`SettledMotion`), but water or a ladder anywhere in the
  room stopped that for each body, and the belt has pools at its east end.
  Corrected: only a region that touches the body stops it.
  `hall_bench --room frontier_belt` (debug build, busy VM): 46 of 76 bodies reuse
  their step, and a tick is 47.4 ms against 52.4 with `--full-steps`.
  Next: `trigger_cutscenes_on_conditions` (145 us), `tick_actor_brains` (124 us).
- **The rest is a long tail:** about 1,140 system runs and 1,440 run conditions
  in each tick. The conditions cost the same in each room.

## Start-up time

From the logs of Jon's captures (profiling build, no Tracy). 2026-12-22, quiet
machine: the window opens at 6.6 s. App construction is 4.3 s of that, and the time to
the first presentation system is 2.0 s. 2026-12-24, with a build on the VM: 9.7 s, 6.5
and 2.8.

- **Timed on the VM** (debug build, warm files, from the pack to the end of
  `init_sandbox_resources`): 2.7 s, with no large part. Libraries 0.55, pack 0.5, sprite
  tables 0.9, the rest of the sprite content 0.65, characters 0.1. With 4 CPUs it is 3.1 s.
  The 5.3 s of `AmbitionGameSimulationPlugin` in the Tracy capture holds these: a
  build ran at the time.
- **Done:** the first launch after an art publish projected the landmarks of the whole
  cast from text, because one cache row held them all. It now takes each table from
  its own row: 3.7 s to 0.31 (debug build, 12 threads). A launch with no change takes
  0.02 s. The rigs and portraits are read in parallel (1.2 s to 1.0).
- **Done:** the index of the library's files is made once and not twice.
- **Next, if it matters:** a cache of the prepared library index, keyed by
  `published.json`. Each other step is under 0.4 s.

## Limits

- No new guard or meta-test, unless it stops a failure that has occurred more
  than once and that a type or an API cannot stop.
- No crate work that has no consumer in another queue or in a second game.

## Requests

Defects that the planning cleanup of 2026-12-23 read in source. Each has an
owner page. None has a new failing test yet.

- **Defects from the review of Jon's private list, 2026-12-24.** The three high
  ones are fixed. Owner:
  [review findings](../remaining-items-and-review-from-untracked-todo.md#1-code-review-findings).
- **Code that the static review of 2026-12-24 did not read.** Its findings are
  settled. Read next: terrain skins, parallax, the 2.5D view, character rigs and the HUD;
  fighter `decision.rs` and `rollout.rs`; `walkable_lines.rs`; the other Python
  tools and the submodules.
- **Some rules take world +y as down.** No shipped room turns gravity where they
  run. Correct one before such a room uses it: `rescue_falling_bodies`,
  stand-to-break, `let_go_toward`, `BackLedge`, `bursts_into`,
  `past_the_rise_line`, the sky edge of `detect_room_transition_system`,
  the chest `drop_point` of a boss, `FrameAlongside`, and the speech bubble over
  a head.
- **A boss's minions are matched by the `SimId` of their parent, not by the
  room** (`aftermath.rs`, `curtain.rs`, `extension.rs`). One definition cannot
  have two live rooms now. Compare the room, as `roster_of` does, before instanced
  rooms come.
- **The Mother Lode check is behind her script.** (2026-12-24) Two checks were old
  and are corrected: she aims her lanes at each warning, and the light over a lane
  goes when its crystal falls. The check now stops at the split: the test's player
  is in the air, 21 px from the middle of the gap, when the blow lands
  ("reach the gap at 978, got 957"). It is the same on each run. Find if the
  warning is too short from there, or if the test starts its walk too late:
  `dev_checks::the_elemental_mine::mother_lode_warns_before_hazards_and_opens_the_sample_chest_after_the_fight`.
- **Arrivals inside a painted wall.** (static review S56) The map validator now warns
  of them: `science.ldtk` (the exit `LoadingZone-409754` of
  `orbital_station_tether_terminus` is all inside the wall, and two arrivals are 11
  and 13 px in), 7 in `sandbox.ldtk` (1 to 9 px) and `clearing_from_meadow` in
  `fantasy.ldtk` (16 px). The game moves the body out, so a door can put it at a
  place that the author did not choose.
- **`ambition_projectile_combat` does not compile alone.** It needs its `portal`
  feature. `cargo test -p` of a set without `ambition_app` stops on it.
- **The policy lane is red.** (2026-12-25) `cargo test -p ambition_workspace_policy`, 9 findings. Correct
  each, or name it in the policy with its reason:
  - `game/ambition_tables/src/fifty_two.rs` reads `dir_at` three times. A card is not a body, so it
    has no resolved frame.
  - `crates/ambition_breakables/src/returning.rs` sets the place and the speed of an item that a
    returning solid moves.
  - `game/ambition_app/examples/hall_bench.rs` sets the place and the speed of its walker.
  - `ambition_durable_sections` is not in the list of what the runtime can depend on.
- **Two unit tests fail on main.** (2026-12-24)
  `items_that_replace_each_other_share_a_box` (the inventory page has no place for
  `gatepart`) and `a_cart_drawn_from_parts_keeps_its_rider_between_its_panels`.
