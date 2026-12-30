# Agent 5: engine and release

**In hand:** nothing. The toothbrush session paused on 2026-12-28.

**Order.** The numbers of the items are only names.

1. Item 6, the railway: it must hold 100 fps. The last large step is to make only the near stretches live. Jon must say yes or no to it.
2. Item 11, lanes C and D: they help Ambition itself.
3. Item 10, step 1: small, and it makes each test run shorter. It needs a quiet machine.
4. Item 11, lane A: the developer tools, a player for `project.ron`, one package command, then the starter. After them, the movement kernel.
5. Item 7: it needs a machine that can make an optimized build. Then items 3 to 5.

**These need a person:** item 3 (run the APK on a phone), item 6 (a capture on toothbrush with the VM idle), item 8 (ride the three belts).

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
   **Now: 2,363 MiB** (2026-12-25 evening, all 30,629 files checked; not run on a phone). The republish of that
   morning stores the parts of most characters finer, about 100 MiB in the half tier alone, and made it 2,486. Then
   Helmfoot's and Squelch's great forms got the sample limit of the other great forms, and the package leaves out the
   whole-figure sheets of 30 characters that the game draws only from parts (`sheets_drawn_from_parts`, 98 MiB).
   **Built again** 2026-12-26 03:45 (`0b40a26500`): 2,396 MiB, all 31,233 files checked. It is in
   `.agent/android/2026-12-26/` of the shared checkout, not in `target/`. Nothing
   large and safe is left to cut without a new picture format. Next: run it on a phone.
4. **Make the dependency chain shorter.** The longest one is 20 packages, from 23 (2026-12-25, each
   workspace package counted, the tools too). The sprite sheets no longer need the world, and the body seed is a
   module of `ambition_platformer2d_actor_spawn`: nine of its ten users used that crate too. Only three links
   shorten it now (`actor` to `construction` to `actor_spawn` to `combat`), and each joins or cuts a large crate
   for one package. Join two crates when that makes the graph clearer. Do not carve only
   because a crate is large.
5. **Reduce what the VM can count.** See the numbers below. Next: the art of a wide room by distance
   ([stage 6](../engine/belt-frame-cost.md)).
6. **Make the railway room cheap.** (Jon, 2026-12-24: 20 to 30 fps on toothbrush.)
   The [plan](../engine/belt-frame-cost.md) goes on from
   [the frame cost of the belt](#the-frame-cost-of-the-belt). Do it before items 3 to 5.
   Stages 2 to 7 are partly built (2026-12-25). A crossing on the VM has no long tick.
   No route map is built inside a tick now: a map took 0.05 to 15 s in an optimized build, and the longest frame of
   the 22:36Z capture was one. An optimized tick of the belt is 2.5 ms on 4 CPUs of the VM (`hall_bench --cross 600`).
   **Measured on toothbrush, 2026-12-26** (`desktop-railway-4cpu`, 4 CPUs, no Tracy, the unattended belt and back):
   the work of a frame is 10.4 ms in the belt and 10.6 ms in the small room before it, from 14.1 against 10.3 on
   2026-12-24. After the first seconds in the room no frame is longer than 46 ms, from 2.1 s. The few frames
   of 34 to 46 ms (12 in three minutes) slow each phase alike and load no picture: other work on the machine.
   The run read 60 frames a second because its window had no focus. An unattended run now has no such limit.
   **The capture of 2026-12-26 15:56Z** read about 40 fps with the same commit. Another agent's app tests used more than
   5 CPUs of the machine during all of it, and each phase was about 1.8 times slower. No capture counts while
   the VM works. A batch after it saved instructions and almost no time. The time is in the count of systems that
   Bevy starts ([stage 6](../engine/belt-frame-cost.md)). Calculex reads 66 fps on the ride (`18c62780ca`, High).
   Next: a capture on toothbrush with the new code and an idle VM.
7. **Make a rebuild shorter.** (Jon, 2026-12-26.) In the optimized builds of 2026-09-05 the rollback crate ended last and
   held back the rest for about 34 s of 244 s. The [plan](../engine/rollback-composition-and-build-cost.md) starts with one timing, which
   decides if its other steps are worth their cost.
8. **[Conveyor belts that move you](../engine/conveyor-belts.md).** Built, and the map is made again. Left: ride the three belts of `evil_springtime_works`.
9. **[Frame the camera in the game](../engine/camera-framing-in-the-game.md).** Built (Shift+F11, **Camera**). Left: the same zone fields in every map, when no agent writes maps.
10. **[Shorten the test suite: the third pass](../test-suite-rationalization.md#worklist-the-third-audit-pass-2026-12-27).**
   (Jon, 2026-12-27.) 254 new app tests run by default since 2026-12-18, and the list of slow tests that the
   routine run skips has none of them. Do step 1 (time them, write the list again) first: it is small.
11. **[The architecture review](../engine/architecture-review-2026-12-27.md#the-order), lanes A, C and D.** (Jon, 2026-12-27.) Each item has a plan with its
   steps, so follow the plan:
   - **Lane C:** what [held items](../engine/held-items-as-data.md) have left, then C3 and C5 of the review.
   - **Lane D:** [clips by name](../engine/defaults-and-overrides.md#3-clips-by-name), then the rest of its page.
   - **Lane A:** [the public entry point](../engine/public-entry-point.md#steps), steps 8 to 11, then the
     [movement kernel](../engine/own-movement-kernel.md). Step 3 (save) is on hold.

   Lane B is with [agent 4](tables-and-bands.md#items).
12. **[Small demos for the web](../engine/small-demos.md).** (Jon, 2026-12-29.) A build with only Hylbert's Hotel, then one with Roo Badely. Steps 1 to 3 first:
   measure, find what the rooms need, cut the maps. Step 5 is the large gain.
   Do not advertise any of it: Jon decides when it is usable.
13. **[A map that is good without a mouse](../engine/map-for-keys-and-gamepad.md).** (Jon, 2026-12-29.) Fast travel takes 11 presses with keys. Step 1 makes it 2, and is small: it can go before other items.
14. **[Notes in the game](../engine/notes-in-the-game.md).** (Jon, 2026-12-29.) Click a thing or an area, say what is wrong, and an agent can find it. Also: send it to Mara Town. Jon uses this each day, so do it early.
15. **[What a broken thing leaves](../engine/what-a-broken-thing-leaves.md).** (Jon, 2026-12-30.) A suitcase breaks into its packed cubes, and each cube breaks too, by data. Step 1 goes with item 20 of [agent 2](story-spine.md#items). Step 2 needs loose breakables (step 2 of [things are not characters](../engine/things-are-not-characters.md)).

## Story route

| Route | Test | Result |
| --- | --- | --- |
| Cart to the inn | `the_opening_is_played_from_the_cart_to_the_inn` | PASS 2026-12-25, 15 min |
| The Barrows first | `the_opening_is_played_the_barrows_first` | PASS 2026-12-25, 12 min |
| Bob joins the early fight | `bob_joins_the_early_fight_in_the_tomb` | PASS 2026-12-25 |
| Night raid | `scout_defends_the_workshop_at_night` | **FAIL** 2026-12-28 ([item 11](story-spine.md#items)) |
| Start at each milestone, Act Zero and the arrival | `a_run_begins_at_each_milestone_*` | PASS 2026-12-25 |
| The bear, the warrant, the trial and the salt line | `the_cartographers_go_home_by_halfway_siding` | PASS 2026-12-25 |
| The freight party resumes from a save | `the_freight_party_can_resume_between_crossings` | PASS 2026-12-25 |
| Halfway Siding to Dry Dock and back | `the_western_line` (16 tests) | PASS 2026-12-25 |
| The Western fights | `the_western_fights_can_be_won` (2 tests) | PASS 2026-12-25 |

Run one with `cargo test -p ambition_app --test app_it NAME -- --ignored`. Each
process uses about 4 GB.

## Numbers of the VM

At Medium, 1280x720. Measured 2026-12-24; the tick and the pictures again on 2026-12-25.

| Count | Full Western room (`frontier_belt`) | `intro_hobford` |
| --- | --- | --- |
| Instructions for one tick | 6.6 M, from 7.2 M that day | 3.0 M, from 5.1 M |
| Sprites drawn | 41 of 1,423 | 170 of 353 |
| Triangles sent, all quads | 1,576 | 858 |
| Triangles on the screen | 174 | 778 |
| Fragments shaded | 2.3 M | 9.7 M |
| Decoded pictures | 492 MB in 635 images, from 750 MB in 819 | 209 MB in 445 images |

The belt is now one room of 57,344 px. Its numbers of 2026-12-24 (5.5 M, 243 MB) were
for a smaller room.

- Tick: `scripts/measure/sim_tick_instructions.sh`, a `profiling` build. The belt costs
  2.2 times Hobford. Two scans of each body were cut on 2026-12-25: over each block of
  each moving platform, and over each hazard. No one cost is large now.
- Pictures: in a wide room, the prop art of the room behind a door loads when a player
  goes to the door. The belt had the art of nine more rooms.
- Draws and pictures: `AMBITION_PROFILE_CENSUS=1` with `capture_scene`. Read the
  `[census] draws`, `[census] render_pass`, `[census] assets` and
  `[image-census]` lines.
- The Western room sends 1,402 triangles that are off the screen. It is the
  first place to cut draws.
- The start of the game: a debug build draws its first room 4.4 s after the process starts (2026-12-25, warm files, 12 threads).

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

- **The game can use all the memory of the graphics card, and then it stops drawing for good** (Jon, 2026-12-29, 16 minutes into a run).
  The log: `Out of Memory` when a 16.8 MP picture was made. The game held 3,271 pictures (5.4 GB). 1,442 of them (2.7 GB) were
  never drawn, and 918 of the total were character sheets. Not known: what else used the card. Three parts, in order:
  1. A room keeps the sheets of its whole cast and of the casts of the rooms next to it (`RoomResidencyOwners`,
     `crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs`). The halls of characters have hundreds. Find
     the room of the 918, then load the sheets of a wide room by distance, as `far_art.rs` hides them, and load less of a large neighbour.
  2. Before the memory is full, drop what nobody draws. The census of `image_stages.rs` knows it.
  3. `render_recovery.rs` stops the drawing after `OutOfMemory`. Drop the unused art and make the renderer again one time,
     or tell the player and save. Check first that a new renderer gets back the pictures that are only on the card.
- **Three more findings of 2026-12-28.** `engine_policies` fails with four findings (`ambition_entity_catalog`, `furniture.rs`,
  `trains.rs`). `the_generic_presentation_face_places_world_labels` of Mary-O fails (needs `--features visible`). Seven moving
  platforms in Ambition's maps have no picture of their own: six draw the shared one now, and one that is higher than wide is a block.
- **Look at the basic HUD over a white cloud** of the starter art. Its dark plate was seen only on a dark background.
- **Two red tests of 2026-12-28.** `the_prop_sheets_are_the_packs_rows`: the art of the locomotives is not published.
  `art_inspection_reports_missing_music_without_hiding_characters`: the track `gram_reaper_boss` is missing. Nobody has looked into it.
- **The ponytail throw of the Projectile Polygon has no art.** It draws as a plain orange bolt.
- **Click through a save of a room of several levels** in the room editor (S140). Its tests cover only the logic.

Defects that the planning cleanup of 2026-12-23 read in source. Each has an
owner page. None has a new failing test yet.

- **Defects from the review of Jon's private list, 2026-12-24.** The three high
  ones are fixed. Owner:
  [review findings](../remaining-items-and-review-from-untracked-todo.md#1-code-review-findings).
- **A second static review, 2026-12-25.** It read the 2.5D view, the character rigs, the regeneration and package
  scripts, the art publication, the sound renderer and the map tools. Its 14 findings are corrected. Not
  read: the music renderer, the audio backends, `area_authoring.py` in part, the map validation rules, the rig shaders.
- **Some rules take world +y as down.** (Not due: no consumer.) No shipped room turns gravity where they
  run. Correct one before such a room uses it: `rescue_falling_bodies`,
  stand-to-break, `let_go_toward`, `BackLedge`, `bursts_into`,
  `past_the_rise_line`, the sky edge of `detect_room_transition_system`,
  the chest `drop_point` of a boss, `FrameAlongside`, and the speech bubble over
  a head.
- **Arrivals inside a painted wall.** (static review S56, looked at 2026-12-25) Not worth a map change now. The
  game moves the body out. The sealed exit of `orbital_station_tether_terminus` is only the place where the
  lift stops. Most of the others are 1 to 13 px. Two are 16 px: `clearing_from_meadow` and
  `frontier_freight_tail_rail_west`.
