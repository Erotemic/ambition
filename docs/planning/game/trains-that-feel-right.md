# Trains that feel right

**State:** the three stages are built (2026-12-25). Each has a short list of what is
open.
**Direction:** Jon, 2026-12-24: "when I jump off a train I don't really stay in
its reference frame even though I probably should. Getting trains to work right
(at least the illusion of it) will be important." And: "the train also moves
backwards."
**Queue:** [Western, Railway](../queues/western.md#railway), item 15.
**Related:** [the railway](seamless-railway.md) owns the lines and the timetable;
[the frame cost of the belt](../engine/belt-frame-cost.md) is a plan of its own.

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

**Built 2026-12-25.** An engine is at each end (`rail_line.SURFACES`). The one in
front works, and the other is dark. The x of a train is that of its first coach,
so the coaches stand at each platform as before. At Halfway Siding, which is at the
west edge of the room, the train stands 640 px further east.

A car is not turned round when the train is: its cab and its boiler are floors.

## Stage 3: it looks and sounds as if it moves

**Built 2026-12-25.** All of it is data in `platform_looks.ron`, for any moving
platform:

- `running_gear`: each wheel and rod is a sheet of its own, and the game turns it
  by the place of the platform (`RunningGear::at`). So the wheels of a slow train
  are slow, and they stop with it.
- `engine`: the chimney, the distance between two beats, and the sounds. Each beat
  is a puff that stays where it was made (`chimney_puff`), and a sound. The whistle
  comes 2.4 s before the train leaves, and the brakes just before it stops
  (`rendering/engines.rs`). Sound gets quieter with distance and stays in its room.
  `headlight_px` is the lens of the headlight: at night the engine in front lights
  the line ahead of it.

**Open:**

- The Number 9 and the outlaw engine of the freight still have fixed wheels.

## Not in this plan

- A train as a room of its own ([step 2 of the railway](seamless-railway.md)).
- What a passenger does when the train brakes hard.
- Whether a rising platform adds to a jump.
