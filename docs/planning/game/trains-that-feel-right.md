# Trains that feel right

**State:** PLANNED, not started. Found by reading the code on 2026-12-24;
nothing was run.
**Direction:** Jon, 2026-12-24: "when I jump off a train I don't really stay in
its reference frame even though I probably should. Getting trains to work right
(at least the illusion of it) will be important." And: "the train also moves
backwards."
**Queue:** [Western, Railway](../queues/western.md#railway), item 15. The stages
are independent. Do stage 1 first.
**Related:** [the railway](seamless-railway.md) owns the lines and the timetable;
[the frame cost of the belt](../engine/belt-frame-cost.md) is a plan of its own.

## What is wrong

| Seen | Cause | Sure |
|---|---|---|
| A jump leaves the rider behind | The train carries a body by moving its position. The body's own velocity does not have the train's speed in it, and nothing adds it at take-off | 97% |
| The train runs backwards for half of each trip | A line is a `Shuttle`: it goes out and comes back, and the engine is always the east end | 99% |
| The wheels do not turn, and the smoke always blows west | Each car's sheet is one still frame, with the smoke painted in it | 97% |
| The train is silent | No sound for a moving platform was found | 80% |

**The size of the first one.** A jump lasts 0.56 s (`jump_speed` 630, `gravity`
2250). On a line at 600 px/s the train goes 336 px in that time, more than half
of a coach; at 420 px/s it goes 235 px. The top speed in the air is 270 px/s, so
a rider who holds the stick forward still falls behind.

## Stage 1: a body keeps the motion of what it leaves

**The rule.** A body that leaves a moving support keeps the support's sideways
velocity. In the air, the stick works relative to that velocity. On landing, the
body's velocity becomes relative to the new support.

**Where it is now**

- The carry: `update_body_simulation_inner` and `carry_frozen_rider`
  (`crates/ambition_platformer2d_core/src/movement/integration.rs`, `mod.rs`)
  read `Contact::surface_velocity`, which is px for each **tick**, not each second.
- The take-off: `launch_ground_jump` (`movement/simulation.rs`) and
  `set_jump_velocity` keep the body's own sideways velocity and add nothing.
- The air law: `integrate_normal_spine`. With no stick it brakes to
  `BodyFlightState::carried_run`, which is 0 after a jump.
- **The other movement model does this already.** `surface_momentum` adds the
  surface's velocity in `shed` and takes it off at the landing. Copy that rule.

**`carried_run` alone is not enough.** It holds a speed while the stick is loose.
But a stick held back then brakes toward -270 px/s in the world, which is -870
from the train, and a stick held forward adds nothing.

**Build**

1. Add the frame's velocity to `BodyFlightState`. It is rollback state, so it
   also goes in `snapshot_impls.rs`.
2. Set it in the one place where a body goes from supported to not supported: a
   jump, a walk off the edge, a drop through a floor, a launch. Add it to the
   body's velocity there. A teleport or a room arrival does not set it.
3. In `integrate_normal_spine`, take the frame's velocity off at the start and
   add it back at the end. Then the stick, the stop assist, `carried_run` and
   `launch_decay` all work relative to the train.
4. At a landing, take the new support's velocity off and clear the frame. On
   still ground the rider lands at the train's speed, and friction stops it in
   about 24 px.
5. Clear the frame at a wall (on that axis), in water, and at a ledge, ladder,
   rope or mount. A portal turns it, as it turns the velocity.
6. Look at each move that **sets** a sideways velocity in the air: dash, blink,
   wall jump, recovery moves. Each must add the frame.
7. **Follow the train while over it.** A train brakes at 160 px/s², which is a
   drift of 25 px in one jump and more in a double jump. While a moving platform
   with almost the same velocity is under the body, the frame takes that
   platform's present velocity.

**Only sideways.** A lift must not change the height of a jump:
`a_jump_leaves_a_platform_that_goes_down_and_a_platform_that_goes_up_is_as_it_was`
pins that, and shipped levels depend on it.

**Each game chooses.** Put the choice in the platformer defaults: keep the
motion, or drop it. Ambition keeps it. Mary-O, Sanic and Smash stay as they are.
Let one platform override it, for a level that needs the old jump.

**Then the loose things.** An item that a rider drops starts at zero velocity
(`release_carried_item`), so it also falls behind (70%: the callers were not all
read). Give a dropped or thrown item, a shot and a piece of debris the holder's
frame. This can be a commit of its own.

**First tests** (they fail now), beside `the_player_rides_a_horizontally_moving_platform`:

- A body on a block that moves 10 px a tick jumps with no stick and lands on the
  same place of the block.
- The same body holds the stick forward, then back: it moves on the block as it
  does on still ground.
- A body jumps off the end of the block to still ground: it goes on at the
  block's speed, then stops.
- The same three under a session that rewinds.

**Check the ride after it.** `rail_line.TRACKSIDE` was made with the old jump.
The mail bags, the low bridges and the gaps between the cars all change. Before,
a jump hung in place while the train passed under it; now the rider goes past
the bag at the train's speed.

**Done when** a rider can jump on the roofs and in a coach at full speed and at a
stop, and lands where the same jump lands on still ground, to 8 px. The route
tests of the levels with moving platforms pass (`the_western_line` and the
others that use `MovingPlatform`).

## Stage 2: an engine at the front in both directions

`rail_line.SURFACES` puts the engine at x 2248 to 2938, the east end. The lines
run west to east and back, so on the way west it is last and pushes.

**Do not turn the pictures round.** `velocity_x()` gives nothing for a platform on
a path, so `sheet_flipped` never mirrors a car. That is right. If it did, each car would be
mirrored in its own place: the engine would still be last, and its cab and
boiler would no longer be on the surfaces that a body stands on.

| Way | Result | Cost |
|---|---|---|
| **An engine at each end (take this one)** | The front is always an engine. The rear one is dark and has no smoke | New surfaces and a mirrored look; the train is 690 px longer |
| A driver's cab in the west end of coach 1 | Nothing else changes: same length, same stops | Looks like a modern train, not a Western one |
| The engine goes round to the other end at the last station | The most real | Track, a scene for each end, and time in the timetable |
| All trains go one way round | No return trip | The Number 9 closes the ring, and nobody can ride west |

What to look at with an engine at each end:

- **Halfway Siding is at the west edge of the room.** A train stands there with
  its west end at x 150, so a second engine would be outside the room. Move that
  stop east, and check that one coach still stands at the platform.
- At the other stations, move the stop so that the coaches stand where they do now.
- Two lines share Dry Dock and the Capital. `Line.places` does not know the
  length of the train: check that the longer trains do not touch.
- The scenes put people on a car by its name (`actor.ride`), so they do not
  change. Check `generators/frontier/mary_ride.py`.

**Done when** the front of each train has an engine that faces the way it goes, in
both directions, and `the_western_line` passes.

## Stage 3: it looks and sounds as if it moves

- **Wheels and rods turn by distance,** not by time. A driver has a radius of
  35 px, so one turn is 220 px. Then they stop with the train, and a slow train
  has slow wheels. `platform_looks.ron` needs a field for the distance of one
  loop of the row; `frontier_line_train.py` draws only `idle` frame 0 now.
- **Smoke leaves the chimney as an effect,** and trails behind the train in both
  directions. It goes straight up at a station. Take the painted smoke out of the engine.
- **Sound:** a beat that follows the distance, brakes into a station, and a
  whistle before it leaves. It must get quieter with distance, and be heard only
  in its own room.

**Done when** a captured strip of a train that leaves, runs and stops shows the
wheels and the smoke agree with its motion, and Jon has looked at it in the game.

## Not in this plan

- A train as a room of its own ([step 2 of the railway](seamless-railway.md)).
- What a passenger does when the train brakes hard.
- Whether a rising platform adds to a jump.
