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
3. **Make the package smaller.** The Android APK set is 2,289 MiB (2026-12-25 05:35, a
   debug-signed arm64 build on the VM, all 31,011 files checked), from 2,390 MiB that morning, 2,565 MiB on 2026-12-24 and 3,181 MiB on
   2026-12-20: pictures 1,663, music and sound 483, the native library 212. A phone no
   longer gets the separate parts of 124 songs that play only as a whole mix
   (`unplayed_music_parts`, 265 MiB). The build script now clears the native libraries of
   each other ABI: an old emulator library had put 183 MiB into the phone's APK. The
   packager checked all 30,524 files. **Nobody has run this set on a phone.** The same code built
   for x86_64 runs on the Android 15 emulator of the VM (2026-12-25): the menu, the hub, the HUD and the touch
   controls. The arm64 set stops there at its first Java call, most likely a fault of the emulator's
   ARM translation. Next:
   lossless WebP makes the full-size pictures 13% smaller and decodes at the same speed
   (80 sampled, 2026-12-24): about 9% of the set. The loader must read a format
   from the bytes, and the package check compares the hash of each file, so
   convert before the contract is made. The library is 866 MiB before compression, and the
   sprite part tables are 391 MiB of it (2026-12-24).
   **WebP costs more than it seemed (2026-12-25):** it saves 15% of a picture with its clear pixels kept
   exact, but it needs a new decoder in 11 lock files and a loader in the place of Bevy's. A tighter PNG saves 0.7%.
   Look first at the largest art. **Done:** three great forms (Fan Belly, Belle Bloom, Nettle Cap) kept a
   new picture of each petal for each small bend. Their parts now fill 987 MiB of video memory at full
   size, from 1,757, and about 70 MiB less of the APK set. GNU-ton's two whole-figure
   sheets (14,762 px wide) are never loaded by the game, so the package leaves them out (37 MiB). The middle
   forms of the three fill 238 MiB of video memory, from 414. Do not drop a sheet because no file names it:
   wardrobes, effects and stages make their names at run time.
4. **Make the dependency chain shorter.** The longest one is 22 packages, from 23 (2026-12-25, each
   workspace package counted, the tools too). `ProjectileCollisionWorld` moved to
   `ambition_projectile_combat`, its only user, so `ambition_projectiles` needs neither the world
   nor the portals. No other link of the chain is one file: the next is the join of `actor_spawn`
   with construction, about 70 files. Join two crates when that makes the graph clearer. Do not
   carve only because a crate is large.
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

- **The art store holds 1.7 million files, and 83,000 are in use.** (2026-12-25, for Jon) A walk of it fills
  the file handles of the shared folder: `Too many open files` then stops a first build for a new target, the
  packager, and git. `sprites.sh --gc --dry-run --grace-days 2` finds 40,215 old bundles and
  17,768 pictures to remove, 109 GB. It must run with each game and tool closed, so Jon decides. Until
  then, `echo 2 > /proc/sys/vm/drop_caches` each 20 seconds gets a build through.

Defects that the planning cleanup of 2026-12-23 read in source. Each has an
owner page. None has a new failing test yet.

- **Defects from the review of Jon's private list, 2026-12-24.** The three high
  ones are fixed. Owner:
  [review findings](../remaining-items-and-review-from-untracked-todo.md#1-code-review-findings).
- **Code that the static review of 2026-12-24 did not read.** Its findings are
  settled. Read next: the 2.5D view and character rigs; the other Python
  tools and the submodules.
- **The foreground art is as large as the room.** (2026-12-25, for Jon) Its pictures frame a
  view: things hang into the top and stand in the bottom, and the middle is empty. Since
  2026-12-11 a foreground with no authored place is stretched over the whole room, so a view of a wide
  room shows its empty middle. 324 rooms have a real picture. The
  old way still works for a panel with no `SceneryLayout`. The pictures are plain
  silhouettes, so Jon says first if he wants them back, redrawn, or gone.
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
- **Arrivals inside a painted wall.** (static review S56, looked at 2026-12-25) Not worth a map change now. The
  game moves the body out. The sealed exit of `orbital_station_tether_terminus` is only the place where the
  lift stops. Most of the others are 1 to 13 px. Two are 16 px: `clearing_from_meadow` and
  `frontier_freight_tail_rail_west`.
- **A gate shows its plain door before its art.** (2026-12-25) The first frames of the hub draw the plain door
  of `hub_public_gate_zone`. The cause is not known:
  `the_visible_app_builds_its_update_schedule_with_the_gate_network` fails on it.
- **A room does not open when its entry music is missing.** (2026-12-25) `scripts/content_status.py` says that the
  game runs without the music. But the load of the first room fails, and the game stays on the
  launcher (`crates/ambition_platformer2d/src/world_flow/first_room_art.rs`). Decide if music can stop a room.
- **The peer input payload has a new value and no new identity.** (2026-12-25) `AttackStrengthHint::NoSmash` came with
  `eb85b905d0`, and `test_the_input_payload_ratchet_holds_against_the_live_tree` is red on it: the identity is
  still 12.
