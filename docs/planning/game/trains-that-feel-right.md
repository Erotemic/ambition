# Trains that feel right

**State:** the four stages are built (2026-12-26). [Two reports from play](#open-seen-in-play) are open.
**Direction:** Jon, 2026-12-24: "when I jump off a train I don't really stay in
its reference frame even though I probably should. Getting trains to work right
(at least the illusion of it) will be important." And: "the train also moves
backwards."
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
  body the wall's motion. Water, a ladder, a rope and a ledge end it. A
  blink keeps it. A body that flies keeps it while the train is less than 420 px
  under it, over a low car and a gap also.
- A body in the air over a moving block takes the block's present speed, so a
  train that brakes does not leave its rider ahead.
- A walk from a train that goes on to a floor beside it keeps the speed also. A
  train that stops throws nobody.
- What a body drops, throws or fires starts with the same motion
  (`frame_env::SupportMotion`, one rule for items and shots). A shot that another
  shot makes does not get it twice.
- A piece of what breaks starts with the motion of the first surface under it
  (`DebrisMotion::board`), in each game.
- **Only sideways.** A lift does not change the height of a jump.

## Stage 2: an engine at the front in both directions

**Built 2026-12-25.** An engine is at each end (`rail_line.SURFACES`). The one in
front works, and the other is dark. At the end of the line the other
one takes over 4.5 s before the train leaves. The x of a train is that of its first coach,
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

An engine on its feet is heard also (`stands`, `folds`, `step`, `jets` of `engine`): the change of form, each step of
its walk, and the jets of one that flies. The change follows the reference that Jon gave, and its blows are at the
times when the feet, the arms and the hat land (`scripts/author_train_form_cues.py` in the SFX renderer).

The Number 9 is parked, so its wheels and those of its engine are part of its
picture.

## Stage 4: a car has an outside

**Built 2026-12-26.** The passenger coaches and the Number 9's three loading cars show
their closed sides. The side of a car fades when a player goes into that car, and comes
back when the player leaves. It is the `cover` of a prop sheet, so any thing with an
inside can have one (`assets/data/prop_sheets/README.md`). At night the lamps of a closed car
shine through its windows (`lamps`).

## Open: seen in play

Jon, 2026-12-26, on calculex, in an unattended ride of 150 s from Frontier Siding
(`AMBITION_AUTOPLAY=railway`, `18c62780ca`). He did not watch closely, so make each
one happen again before you change code. No cause is known.

1. **The smoke and the light stay behind.** They stopped in one place while the train
   went on to the end of its line.
2. **The train runs backwards.**

The same ride (9,600 ticks, both ways, 2026-12-26) showed one fault that can look like
both: the smoke and the headlight went to the engine at the other end just before the
train stopped. The engine that brought the train in now works until 4.5 s before it
leaves. In that ride each car was drawn at its place, and the light was with the leading
engine. If one of the two is seen again, write down the line, the station and the way
the train went.

## The engine changes ends

The Siding engine went behind the coaches. `9f94abcb00` puts him in
front and uses jet shoes to clear the roofs. The platform look gives
the height and the poses. Keep the timetable and the path of the train.
The engine cannot carry a rider during the change. See
`the_siding_engine_clears_the_roofs_and_folds_before_both_departures`.
Keep both engines on a line that has one at each end.

## Not in this plan

- One platform that must drop its rider. There is no field for it: add one when a
  level needs it.
- A train as a room of its own ([step 2 of the railway](seamless-railway.md)).
- What a passenger does when the train brakes hard.
- Whether a rising platform adds to a jump.
