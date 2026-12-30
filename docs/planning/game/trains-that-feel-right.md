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

## Open: the engine changes ends where you can see it (Jon, 2026-12-29)

> "When I said the train should switch to the other side, they should transform and use a walking animation in their robot form, or they should use jet shoes to fly over to the other side."

**Status:** Read from the source on 2026-12-29. Nothing was built or run.

**What happens now.** It is built since 2026-12-28 (`09ae61f310`), for Tomas Thomas on the Siding line only: he stands up, goes along the train in the row `robot_walk`, and folds at the other end. But it cannot be seen:

- While he walks he is drawn at `SECOND_TRACK_Z`, on the far side of the coaches and the station (`moving_platforms.rs`). The coaches have closed sides. So he goes behind them for 5 s and comes out at the other end (90%).
- He goes at the speed of the line, 420 px/s. It is a train's speed and not a walk (95%).
- **Check first:** the row `robot_walk` is in the published `frontier_loco_tomas` sheet of the build that Jon plays. With no such row he would slide in one pose.

**The change: jet shoes.** He flies over the train, in front of everybody.

1. **Art,** `frontier_line_locomotives.py`, three rows: `jet_up` (10 frames, 60 ms: he bends his knees, plates open under his boots, two flames, he lifts), `jet_fly` (12, 50 ms, loop: he leans 25 degrees forward, one arm in front, his coat of plates shakes, steam from the chimney),
   and `jet_land` (10, 60 ms: feet first, the flames blow dust, he drops the last 20 px and his knees take it). Flames and steam are the game's effects. In the art are only the plates.
2. **The way.** `FormWalk` gets `over: Option<f32>`, how high he goes over his standing place. With it, the leg is an arch: up for the first 20%, level, down for the last 20%, smooth at both ends. Only the picture rises. The timetable, the path and `is_footing` do not change.
   Use a height that clears the highest roof and a person who stands on it by 60 px. Riders on the roofs see him pass over their heads.
3. **Order of drawing:** in front of the coaches, not `SECOND_TRACK_Z`.
4. **The words.** `stands_up` in `rail_line.turning` gets the rows and the height after `robot_walk <points>`: `over 260 jet_up jet_fly jet_land`. A locomotive with no `over` walks as now.
5. **Sound:** a whistle before he lifts, a roar while he flies, a thump and a hiss at the landing. He says one line now and then ("Mind your hats!", a placeholder).
6. **The light and the smoke** go with him and light again when he is folded. See the note above on the smoke that stays behind.

**The walk stays** for a place where he can be seen the whole way: an open yard, or a train with no coaches. There he goes in **front** of the train at a walk (about 160 px/s). A line whose stop is too short for that flies. `turning` picks: walk if `rest` allows it at that speed and the line says `on_foot`, else jets.

The other two lines have an engine at each end, two people each, so nobody has to change ends. Leave them so.

**Tests:** on a whole turn at both ends of the Siding line he is never behind a coach, he is at his place and folded 0.5 s before he leaves, and a rider on a roof is not touched. The picture is the same after a rewind.

**Done when** a player on the platform sees him get up, fly over the coaches and fold at the other end, with no moment where he is hidden.

## Not in this plan

- One platform that must drop its rider. There is no field for it: add one when a
  level needs it.
- A train as a room of its own ([step 2 of the railway](seamless-railway.md)).
- What a passenger does when the train brakes hard.
- Whether a rising platform adds to a jump.
