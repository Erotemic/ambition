# Make the railway room cheap

**State:** PLANNED. Agent 5 has corrected some causes already; see
[the frame cost of the belt](../queues/engine-and-release.md#the-frame-cost-of-the-belt).
**Direction:** Jon, 2026-12-24: on the railway "my framerate drops dramatically
from over 100 fps on toothbrush to 20-30." Write it as a plan for later.
**Queue:** [engine and release](../queues/engine-and-release.md#items), item 7.
**Evidence:** two captures of 2026-12-24 and a read of the code. This plan
measured nothing new.

## What happens

**Nothing loads on the way.** The railway is one room, `frontier_belt`: 14
stretches, 57,344 px wide. All of it is live wherever the player stands. A view shows
a small part of it.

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

**The captures do not show 20 to 30 fps in steady play.** The formula gives it
when all code runs 1.6 to 1.9 times slower, for example with builds on the same
machine. The 42 ms of the capture came from art that was published, and that is
corrected. So Jon's case is one of these, and stage 1 finds which:

1. his build is older than the corrections of 2026-12-24;
2. other work on the machine slows it, and the formula does the rest;
3. a cause that no capture has, for example on a moving train.

What a cut is worth when the code runs 1.75 times slower:

| | `T` 5.5 ms | `T` 4 ms |
|---|---|---|
| **`R` 9.7 ms** | 40 ms (25 fps) | 29 ms (34 fps) |
| **`R` 7 ms** | 29 ms (34 fps) | 21 ms (47 fps) |

## Stage 1: see it

On toothbrush, with the present `main` and `scripts/measure/profile_desktop.sh --no-tracy`:

- a small Western room, then the belt: at Halfway Siding, in Sage Basin, on a
  train that moves, and in East Dunes;
- once with no build on the machine, and once with one.

Record the frame time, the ticks in each frame, and the commit. If 20 to 30 fps does
not come back, say so here and go on: the room still costs more than it must.
An agent on a VM can not do this stage. It can do stages 2 and 3 with
`hall_bench --room frontier_belt` and `scripts/measure/sim_tick_instructions.sh`, as ratios.

## Stage 2: far bodies sleep (less `T`)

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

## Stage 3: still floors are not platforms (less `T`)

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

## Stage 4: far pictures cost nothing (less `R`)

- The belt has 6,572 transforms and 2,455 meshes; a small room has 989 and 722.
  `Update` takes 5.6 ms against 3.1 ms.
- **Build:** put the cards, props and labels of a wide room in bands by x. A band
  far from each view is hidden, and the per-frame systems skip it. Bring a
  band back before it can be seen: a train goes 600 px/s, and a body that flies
  or a ship is faster.
- More than one view can look at the room: split screen, a portal, the map.
  Ask each view, not the player.
- `sync_moving_platform_visuals` writes a transform and advances a sheet for each
  drawn platform each frame, on screen or not. Skip the ones out of view, and
  write only a change.

## Stage 5: a hitch does not make a second one

Bevy gives at most 250 ms to one frame, and nothing here sets another limit. So one
long frame can cause 15 ticks in the next one. For a local game, limit it to about 4
ticks: a hitch then loses a moment of game time and ends. **This does not help
20 to 30 fps,** where a frame needs only 2 or 3 ticks. Do not limit hosted or networked
play in this way: a peer that drops time falls behind.

## If it is not enough

Then the stage must not be live all at once:
[step 2 of the railway](../game/seamless-railway.md), which Jon deferred.

## Done when

- On toothbrush with nothing else running, a frame in each place of stage 1 takes
  at most 1.2 times the frame of a small Western room (1.4 times now).
- With a build on the machine, the belt stays over 60 fps where the small room does.
- `the_western_line` passes, and a rewind across a body that wakes gives the same state.
- The table in [the railway](../game/seamless-railway.md#what-it-costs) has the new numbers.
