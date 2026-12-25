# Trains that feel right

**State:** stage 1 is built (2026-12-24). Stages 2 and 3
are not started.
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
| The train runs backwards for half of each trip | A line is a `Shuttle`: it goes out and comes back, and the engine is always the east end | 99% |
| The wheels do not turn, and the smoke always blows west | Each car's sheet is one still frame, with the smoke painted in it | 97% |
| The train is silent | No sound for a moving platform was found | 80% |

## Stage 1: a body keeps the motion of what it leaves

**Built 2026-12-24** (`movement/support_frame.rs`; `keeps_support_motion` in the
platformer defaults). Ambition has it on. Mary-O, Sanic and Smash have it off.

- A body that stands keeps the sideways speed of its support in
  `BodyFlightState::support_run`. When it leaves, that speed goes into its
  velocity, and `frame_run` says how much of the velocity it is.
- The stick, the stop assist, a dash, a second jump and a hit work on the
  velocity without `frame_run`. So a jump on a roof is the jump on still ground.
- At a landing the velocity becomes relative to the new support. A wall gives the
  body the wall's motion. Water, a ladder, a rope, flight and a ledge end it. A
  blink keeps it.
- A body in the air over a moving block takes the block's present speed, so a
  train that brakes does not leave its rider ahead.
- What a body drops, throws or fires starts with the same motion
  (`frame_env::SupportMotion`, one rule for items and shots). A shot that another
  shot makes does not get it twice.
- **Only sideways.** A lift does not change the height of a jump.

**Open in this stage:**

- **Pieces of a thing that breaks** on a train start at rest in the room.
  `DebrisBurstMessage` needs the motion of what broke.
- **A walk from a train to a floor beside it** keeps no speed: only a body that
  leaves the ground does.
- **One platform that must drop its rider** has no field for it. Add it when a
  level needs it.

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
