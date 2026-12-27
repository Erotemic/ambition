# Make the railway room cheap

**State:** PLANNED. Agent 5 has corrected some causes already; see
[the frame cost of the belt](../queues/engine-and-release.md#the-frame-cost-of-the-belt).
**Direction:** Jon, 2026-12-24: on the railway "my framerate drops dramatically
from over 100 fps on toothbrush to 20-30." The game had 4 CPUs of its own, which no
agent could use. "They're loading too much. Especially because I was moving fast
across the desert." Write it as a plan for later.
**Queue:** [engine and release](../queues/engine-and-release.md#items), item 6.
**Evidence:** two captures of 2026-12-24 and a read of the code. This plan
measured nothing new.

## What happens

The railway is one room, `frontier_belt`: 14 stretches, 57,344 px wide. All of it is
live wherever the player stands. Two costs come from that: work that a player **sets off
by crossing it**, and work that every frame pays.

### Crossing it sets off large pieces of work

| Cause | Evidence | Sure |
|---|---|---|
| **A creature that needs a route builds a map of the whole room, inside the tick** | In the capture of 22:36Z, the worst frame in the belt took 1.96 s. The longest call of `advise_navigation` in that run took 1.89 s. Tracy makes both times too large | 85% |
| **Passing a door prepares the room behind it** | `NEIGHBOR_PREFETCH_ROOM_BUDGET` keeps the four nearest rooms ready. A crossing changes them about five times | 80% that it is seen as a hitch |
| **The same art is decoded again** | The capture of 21:01Z decoded the parts of the camel, the sodium elemental and the snake eyes three times each. All three live in the belt | 95% that it happens; its share is not known |

- **The maps.** `RoomNavigation` keeps one for each kind of body, and builds it whole
  when it is first asked for. The belt has 79 placed creatures of 33 characters, and it
  keeps 16 spare maps. A hostile sleeps until a player is within 2,560 px, so a fast
  player wakes one kind after another. Waking is not enough: a map is built when
  a creature wants a place that it cannot walk straight to, such as a player on the
  rails over it. The default method (`SimulationBacked`) tries each jump with the movement kernel.
- **Few CPUs make it worse.** The build is shared between Bevy's compute threads: 8 on a
  machine with 16 CPUs, and **2 with 4 CPUs**. The captures had 16. Pictures are decoded by 4 threads there, and by 1 here.
- **One long frame makes more.** The next frame runs up to 15 ticks to catch up (stage 7).

### Every frame pays for the whole room

| Count | In the room | In view, or needed |
|---|---|---|
| Sprites (VM count) | 1,423 | 41 |
| Triangles sent (VM count) | 1,576 | 174 |
| Bodies that step each tick | 77 | those near a player |
| Moving platforms | 183 | 54 move; 129 have a speed of 0, and 122 of those are hidden floors |
| Props | 637 | those near a view |

**A slow tick is paid more than once.** The simulation runs 60 ticks a second at
any frame rate, so a frame costs `R / (1 - 60 T)`. `T` is the time of a tick and `R` is the
rest of the frame. In the belt `T` is 5.5 ms and `R` is 9.7 ms: 14.5 ms, or 69 fps.

**That alone is not Jon's case.** It gives 20 to 30 fps only when all code runs 1.6 to
1.9 times slower than in the capture. Four CPUs can do some of that, and the pieces of
work above come on top. Stage 1 measures the shares.

What a cut is worth when the code runs 1.75 times slower:

| | `T` 5.5 ms | `T` 4 ms |
|---|---|---|
| **`R` 9.7 ms** | 40 ms (25 fps) | 29 ms (34 fps) |
| **`R` 7 ms** | 29 ms (34 fps) | 21 ms (47 fps) |

## Stage 1: see it

On toothbrush, with the present `main` and `scripts/measure/profile_desktop.sh --no-tracy`.
**Give the game 4 CPUs** (`taskset -c 0-3`), as Jon had, and then all of them:

- a small Western room;
- the belt, standing in Sage Basin;
- **the belt, crossed fast from one end to the other**, by the road and on a train.

Record the frame time along the way, the ticks in each frame, each build of a route map
(which body, how long), each room that the prefetch prepares, and the commit.
An agent on a VM can count the builds and the prepared rooms with no picture:
`RoomNavigation::builds` and `prefetch_preparations` exist. It can compare the times of
one body with `hall_bench --room frontier_belt`, which also selects the method.

## Stage 2: no route map of the whole room in a tick

**A crossing does not build them (measured 2026-12-24).** `hall_bench --room
frontier_belt --cross 600` carries a player from one end to the other: no tick took
over 100 ms in a debug build, and no map was made with the movement kernel. No sleeping
hostile of the belt has a brain that navigates. The people who roam use the
estimated method. So the first row of the table above is wrong about the cause. The
capture has one long call, 45 s after the player came in, and does not say whose. A
visit or an errand is the likely one: both always use the movement kernel. The bench
prints who was on the way when such a map is made.

**First part BUILT, 2026-12-24.** In a room wider than 7,680 px a map has links only
in the band of 2,560 px that the body is in and the band on each side
(`NavBand`). A goal past them still asks for the whole room. Work for one map in the
belt, `hall_bench --room frontier_belt --route-maps` (debug build, one thread; trials of
the movement kernel, then time):

| Body | Whole room | Band |
|---|---|---|
| camel | 13,649, 50 s | 2,338, 10 s |
| salt elemental | 6,960, 28 s | 790, 2.9 s |
| crow | 18,149, 52 s | 603, 1.9 s |
| wrecker | 21,136, 63 s | 88, 0.6 s |

**No map is built in a tick (BUILT 2026-12-25).** In a room wider than three bands a body waits for a
map that needs the movement kernel, and another thread builds it. The map is used a fixed time after the
first question (`map_ticks`: 4 s for a band, 15 s for the whole room), so each peer uses it on the same tick, and
a rewind restores the time of the question (`AwaitedMaps`, a rollback row). A machine that is late waits in that tick.
`a_body_of_a_wide_room_waits_a_fixed_time_for_its_map` checks the tick.

Timed in an optimized build, one thread, all 33 kinds of the belt (`hall_bench --route-maps`, 4 CPUs of the VM): a
band takes 0.05 to 1.5 s, the vulture's 3.9 s; the whole room takes 2 to 15 s. Each was one tick before.
A crossing at 600 px/s then has a median tick of 2.5 ms, with no map asked for.
The estimated method takes 0.1 s for the whole room
and finds a quarter or less of the links, because it refuses the slopes.
**Not done:** a trip out of the band still asks for the whole room, so that body waits 15 s once.

Do this first after stage 1. The largest single stop comes from here.

- **Build a map of a part.** A creature of Sage Basin needs the ground near it, not the
  57,344 px. Limit a map to a band of the room around the body, with fixed edges, so
  that bodies in one band share it. A trip out of the band goes from band to band.
- **Use the cheap method for a chase.** `Approximate` and `Hybrid` exist and estimate the jumps.
  Check that the creatures of the belt still reach what they reached.
- **Do not move the build to a background thread as it is.** The advice is part of the
  simulation: if it arrives on another tick on another machine, the peers differ, and
  so does a rewind. Do a fixed amount of work in each tick, or build while the room is prepared.
- **Test:** cross the belt with a body that wakes each kind. No tick builds more than a
  fixed number of surfaces, and the result is the same under a rewind.

## Stage 3: a door that you only pass prepares nothing

**First part BUILT, 2026-12-24** (`door_is_approached`). In a room longer than 7,680 px,
the room behind a door is prepared only when a player is within 1,280 px of the door
and not faster than 450 px/s. What is prepared stays while the door is one of the
four nearest. A door taken at speed uses the covered transition. Unit tested; not
counted in a crossing of the belt.

A passenger of a train is as fast as the train (`speed_through_the_room`).

**Why art is decoded again (read 2026-12-24).** It does not occur inside the belt. The
belt's cast loads as a neighbour of `frontier_freight_tail`, leaves in
`frontier_freight_cars` (the belt is not its neighbour) and loads again in
`frontier_rustler_head`: 10 pictures. `RoomResidencyOwners` does this on purpose, and
it lets the hall's 129 characters leave a phone. In the 21:01Z capture an art publish
caused the third load. Not worth a new rule.

- `prefetch_neighbor_room_preparation_system` takes the four nearest doors at any
  distance. In a wide room, that is every door on the way. The next room can be
  heavy: `frontier_high_country` has 90 props and a cast.
- Its own note says 10 ms and more on the main thread for a room with a cast. It also
  asks for the art of all of the room, which is then decoded and sent to the GPU.
- **Build:** take a door only when a player is near it, and not when they go past it at
  speed. Keep a prepared room until another one is needed, so that a turn back costs nothing.
- **Then find why art is decoded again.** A room change drops the characters that it
  does not need (`retire_realizations_except`). A way in and out of the belt can drop its
  cast and load it again. Keep the last room's cast for a while.
- **Test:** cross the belt and count `prefetch_preparations`: it is 0 between the doors.

## Stage 4: far bodies sleep (less `T`)

**First part BUILT, 2026-12-25.** Of the 76 bodies, 34 took a whole step each tick:
19 were herd animals that walked where nobody was, and 10 stood near a still floor
of the railway, which is added to the walls again each tick.

- A body that only wanders sleeps when each player is over 7,680 px away
  (`wanderer_wake_radius` in `room_rules.ron`, `only_wanders`). A room of ordinary
  length is not changed. One that is sent, ridden or keeps near somebody stays awake.
- A resting body reuses its step when the platforms near it are equal to those of the
  last tick (`ReadLayer`), and not only when there are none.

11 bodies now take a whole step. On 4 cores (`hall_bench`, debug build, 8 pairs in turn)
the best window is 22.3 ms a tick against 23.3 (4%), and faster in each pair. The VM was
not quiet, so the median (23.2 against 26.3) says less. Not timed in a game.

**The passengers are settled (2026-12-25).** Four bodies change their `kinematics` at each
step while they sit: they ride on cars, and a car that moves carries them. That is
work to do, and not a waste. The other five that take a whole step are the player and four strandbeests
that walk. So 67 of 76 bodies reuse their step, and more of this stage gives little.
`hall_bench` names each body that takes a whole step, and the part of it that changed.

- **Now** only a brain sleeps, and only the brain of a hostile
  (`crates/ambition_platformer2d_actor/src/body/dormancy.rs`; 2,560 px in Ambition).
  An NPC never sleeps. The physics of each body always runs. The largest system of
  a tick is `integrate_sim_bodies`. A resting body can reuse its last step
  (`SettledMotion`); 46 of 76 did.
- **Build:** a body that is far from each player, at rest on still ground, and
  that no encounter, scene, mount or train needs, is not visited at all. A placed
  NPC can sleep in the same way when the room is wide.
- **Keep it the same on each peer.** Take the choice from simulation state only
  (the players' bodies, never a camera), as `assess_dormancy` does.
- **A passenger is not at rest.** Its train carries it, so it stays awake or goes
  back to its seat (`rides`) when it wakes.
- **People with hours and journeys** must keep their time. `journey_dormancy.rs`
  moves a traveler with no live body. Look at it before you add another way.

**Scenes that are not due (BUILT 2026-12-25).** 16 scenes can start in the belt. Each tick searched the
bodies of the room for the roles of each one, and then asked its story flags. Now the questions of the
line that come before its first role are asked first (`PreparedCondition::opening`). CPU time for a tick
(`headless --bench`, debug build, 4 pairs): median 17.8 ms against 18.1. That is within the noise.

**The tick measured with no picture (2026-12-25).** `headless 2500 --start-room frontier_belt`, profiling
build with Tracy, 4 cores of the VM: the systems of a frame take 4.2 ms in the belt and 3.1 in
`frontier_saddle_lookout`, 1.35 times (1.5 in the capture). Most of the difference: `integrate_sim_bodies` 268 us against
79, `offer_seats` 58 / 15, `select_actor_targets` 33 / 2, `apply_hazard_contacts` 27 / 0, `keep_timetables`
25 / 3, `tick_actor_brains` 29 / 6. The scene check is now 26 us. Then 1,100 small systems, the same in both rooms.
**BUILT:** the largest one was not of the simulation: the watch of content files, 320 us a frame on the main
thread. It now looks on its own thread, 3 us. To repeat: plain `headless` (not `--bench`: it has no log plugin),
`TRACY_NO_INVARIANT_CHECK=1` and `tracy-capture`.

## Stage 5: still floors are not platforms (less `T`)

122 of the 183 platforms are hidden floors with a speed of 0: tracks, decks and
steps (`rail_line.hidden`, `rail_belt.hidden_deck`). Each tick treats them as if they could move:

- `hold_rail_sections` (`trains.rs`) reads all the save's flags and writes to each platform;
- `RoomCollision` adds each platform to the room's shapes again
  (`crates/ambition_platformer2d_world/src/collision.rs`).

**Build:** make them part of the authored ground when the room is prepared, one
way or solid as they are now. Do it in the engine for each platform that can
never move, so no map changes. `hold_rail_sections` then visits only platforms on
a path, and writes only a changed limit. How much time this saves is not known:
measure before and after.

**First part BUILT, 2026-12-24.** The still floors stay platforms, but the train
timetable and the obstruction list pass them by. Hazards ask once which bodies can
be hurt, and breakables that no weight breaks are left alone. `hall_bench --room
frontier_belt`, debug build, three runs each in turn: the median tick is 20.4 ms
against 20.9 (3%; the old build is from 22:05, so it lacks other small changes too).

## Stage 6: far pictures cost nothing (less `R`)

**Ranked from the 22:36Z capture:** about two thirds of what a belt frame costs more
is catch-up ticks. The rest is no single system: about 40 take 0.05 to 0.3 ms each,
and many run at the same time. So this stage is worth less than stage 4.

**First part BUILT, 2026-12-24.** The five gate systems no longer look at each prop
each frame (`GateProps`), a prop with one picture is drawn once (`animate_props`), and
the autosave compares the save only after a write. Not timed in a game.

**What the 2.5D view costs (2026-12-25, the 22:36Z capture, Tracy times).** Little: its own
systems take 1.1 ms of a 45 ms frame, the systems of its 26 shader materials 0.7, and an unseen
body is not sampled. The largest part of it was the GPU's sorting of lights into clusters, for a view
with no light: about 0.75 ms a frame in buffers and passes. **BUILT:** lights are now
sorted on the CPU (`cluster_lights_on_the_cpu`). Two rooms draw the same, pixel for pixel. Not
timed on toothbrush. So look for the rest of `R` elsewhere.

**The motes prepared materials (2026-12-25).** In the 22:36Z capture the renderer prepared plain card
materials for 0.32 ms a frame (Tracy time), against 1 us when none changes. In the belt the cause was the
18 motes of the air: each twinkle was a new alpha, so a new material. **BUILT:** a twinkle has
32 steps, and motes at one step share a material. In 180 frames of the belt: 3 materials, not 2,204
changes. The time is not measured again.

- The belt has 6,572 transforms and 2,455 meshes; a small room has 989 and 722.
  `Update` takes 5.6 ms against 3.1 ms.
- **Build:** put the cards, props and labels of a wide room in bands by x. A band
  far from each view is hidden, and the per-frame systems skip it. Bring a
  band back before it can be seen: a train goes 600 px/s, and a body that flies
  or a ship is faster.
- **The art too (measured 2026-12-25).** The belt's own props are 65 MP of pictures at the half
  tier, and four times that at full. The part within 4,000 px of a place needs 6 to 23 MP.
  To load by distance, the presenters must not ask for each prop when the room starts:
  `prop_asset_for_kind` asks for what it misses. The art of a train stays loaded.
- More than one view can look at the room: split screen, a portal, the map.
  Ask each view, not the player.
- `sync_moving_platform_visuals` writes a transform and advances a sheet for each
  drawn platform each frame, on screen or not. Skip the ones out of view, and
  write only a change.

**Second part BUILT, 2026-12-26.** Ranked by instructions of the main thread, because frame times on the
shared VM change by 30% from run to run. The belt start on the VM, four alternating pairs: 24.7 to 19.5 million
instructions a frame (21% less). A small room needs about 9 million. **It saved almost no time:** on a quiet VM the
best runs were 10.16 ms before and 10.08 ms after, and calculex saw no change on its autoplay route. Do not rank by
instructions again; rank by cycles.

- `far_art.rs` hides art that no view reaches in a room wider than 7,680 px.
- The drawing crates used Rust's default hash. Fifteen systems build or read maps of all of the room's things
  each frame, so it was about 10% of the work. They use Bevy's hash now.
- Ten save sections were read from their text two times a tick. Their text is compared now.
- `refresh_prop_sprites_on_game_assets_change` runs only after a change.
- 212 marker systems a tick are 2, and 94 conditions a frame are 2. Card tables and the note highway cost nothing
  when there is none.

**Tried and left out:** 2 MB pages for the code (250 MB). Address lookups fell by 60% and the frame time did not
change (20.7 against 20.8 ms, eight pairs).

**What is left** in the belt, share of instructions: the bodies' movement 4.4%, visibility 4.8%,
`realize_color_meshes` 2.9%, `sync_moving_platform_visuals` 2.1%, `isolate_cards` 1.9%, ignition 1.7%. The main thread
runs 0.2 to 0.3 instructions a cycle: it waits for memory. To touch fewer things matters more than fewer instructions.
CalculexOptimizer has the render sub-app, and the loading of pictures by distance.

**Ranked by cycles, on a quiet VM (2026-12-26).** About 40% of the main thread is Bevy starting systems, and it is
the same in a small room: `QueryState::update_archetypes` 11 to 14%, the executor and `System::run` about 10%, reads of
resources 6%, `system_type` 3%. Each start waits for memory. So the count of systems that start is the cost, and the
belt itself is the smaller part. Two trials in one binary of a patched `bevy_ecs`, switched at run time, six rounds in
rotating order at the belt start:

| | Main thread, median | Paired change |
|---|---|---|
| Bevy 0.19.1 | 8.36 ms | |
| Compare the archetype generation first | 7.88 ms | -5.4% |
| Ask for the memory of the next systems | 8.42 ms | -0.7% (nothing) |
| Both | 7.85 ms | -4.2% |

The first is two lines in `QueryState::update_archetypes_unsafe_world_cell`, after the two `update_archetypes` calls:
`if self.archetype_generation == world.archetypes().generation() { return; }`. Bevy reads `component_access.required`
first, which is in another block of memory. **Not in the game, and it stays out:** Jon, 2026-12-26 (told
to CalculexOptimizer): we do not touch Bevy. No fork, no pinned revision, no vendored copy, and no pull request or issue
to Bevy. The change stays on file here.
Next without a patch: start fewer systems each tick and each frame.

## Stage 7: a hitch does not make a second one

**BUILT 2026-12-24** (`limit_local_catch_up`): 4 ticks, for a game with no other
machine in it. In the 22:36Z capture the stop of 1.96 s was followed by 8 frames of
about 300 ms, so it was more than 4 s to the player. Unit tested, not seen in a game.

Bevy gives at most 250 ms to one frame, and nothing here sets another limit. So one
long frame can cause 15 ticks in the next one. For a local game, limit it to about 4
ticks: a hitch then loses a moment of game time and ends. **This does not help
20 to 30 fps,** where a frame needs only 2 or 3 ticks. Do not limit hosted or networked
play in this way: a peer that drops time falls behind.

## If it is not enough

Then the stage must not be live all at once:
[step 2 of the railway](../game/seamless-railway.md), which Jon deferred.

## Done when

- **On 4 CPUs of toothbrush, a fast crossing of the belt has no frame over 33 ms,** and
  stays over 60 fps where a small Western room does.
- Standing in it, a frame takes at most 1.2 times the frame of a small Western room
  (1.4 times in the capture).
- `the_western_line` passes, and a rewind across a body that wakes gives the same state.
- The table in [the railway](../game/seamless-railway.md#what-it-costs) has the new numbers.
