# The Western railway

**State:** LIVE. The belt is one room, and a body keeps the motion of a train.
This page owns the lines, the trains and the insides of the cars. A train that
is a room of its own (step 2) is deferred.
**Related:** [the frame cost of the belt](../engine/belt-frame-cost.md),
[the country beside it](world-composition.md#western-capital).

Jon (2026-12-23): a ride "is amazing, but it doesn't work well with such
frequent loading zones". Jon (2026-12-24): "when I jump off a train I don't
really stay in its reference frame even though I probably should. Getting
trains to work right (at least the illusion of it) will be important."

## The belt is one stage

- **The stage is the room `frontier_belt`,** 57,344 px wide: 14 LDtk levels of
  4,096 px that share one `activeArea` (`rail_belt.STAGE`). Each level is a
  stretch with its own land and far country. No stretch has an edge to another.
- **There is one copy of each train,** on one long path (`rail_line.trains`).
- **The parked Number 9 is three more rooms.** It has its own fight and music,
  and enemies that come back when a player leaves the room.
- **The ring must stay closed at 64,944 px.** The sky needs it. Keep each
  outdoor place open to the sky: the sky finds its openings from the positions
  and the open tops of the rooms.
- A stretch gets its land from a module in `generators/frontier/` that
  `rail_belt.LANDS` lists. The land makes the obstacle: no floating platform
  without a reason. The base kit passes the main way.
- **Four stretches are quiet on purpose:** those of Halfway Siding, Dry Dock,
  the capital and Copper Ward have a station over a flat road.

### What names a part of the stage

The level id of a stretch is the name of that part. It is a zone in the stage
where a visit begins (`rail_line.arrival`).

- A scene sends the players there: `world.travel_players frontier_belt
  frontier_capital_rail_cut`.
- A scene asks if a body is there: `actor.near @scout
  frontier_belt_siding_west 1600`. `starts_in` names the room, so a scene of one
  stretch needs this condition.
- A test begins there: `walk::stand_at_the_arrival`.

### What changes along the way

- **The far country:** each level keeps its scenery cards. The first level
  states the sky for the room.
- **The ground:** a stretch with another skin has a `LookZone`.
- **The music:** a `LookZone` can name one state of a cue
  (`halfway_siding:sprocket`).
- **The foot of the view:** each stretch has a camera zone with bounds of its
  own depth. All the ground goes down to y 2,368, so a view from a deep stretch
  into the next one sees rock.

### What it costs

All 14 stretches are live in one room. [The frame cost of the
belt](../engine/belt-frame-cost.md) owns the numbers and the work. Two copies of
each train cost much more than one: keep one copy.

### Known effects

- A hard line in the ground shows where the skin changes.
- Creatures and loose things come back only after a player leaves the whole stage.
- A player with no checkpoint who dies comes back at Halfway Siding. No stretch
  has a shrine.
- The map lights the whole belt as one room, and one visit shows all of it.
- A stair with `boarding: "up"` is not in the surface graph. A body that finds
  its way by the graph does not go up a station's stair to a platform.
- A companion climbs no ladder and has no way out of water. Put stones or planks
  in a pool on a companion's way.
- Two trains can overlap at a shared station when a scene has slowed one of them.

## The lines and the timetable

- Three lines go round the belt on one timetable and stop at seven stations
  (`rail_line.py`). `python3 rail_line.py` prints the timetable.
- **No train waits beside a track, and no two tracks run side by side** (Jon,
  2026-12-27: "I don't want parallel railways with a lot of overlap"). More
  traffic gets a line at another height. `rail_timetable.check` refuses a
  timetable that puts two trains on one track.
- The High Belt (`high_belt.py`, room `frontier_high_belt`) is such a line. It
  goes round the planet over all of the country, and has the freight for itself.
- A sign shows a countdown with `{train <platform> <east|west>}`. A prop reads
  `world.flag_set train.<platform>.<east|west>.clear` in `present_when`. Both read
  the live train (`rendering/train_times.rs`).
- Each line has a state that a save keeps: `world.set_region rail_<line>`
  `closed`, `degraded` or `open`.
- `world.wait_for_train` passes the time until a train is about to leave its
  first station, and puts all the lines on time. `actor.ride` puts a person on a
  car. `world.change_train` changes what a train does with its riders.

## The locomotives and the crews

- The locomotives are people (`frontier_line_locomotives.py`, names in
  `_locomotive_liveries.py`). One stands up at a stop of 9.5 s or more
  (`stands_up` on its platforms), and a visitor can talk to it
  (`rail_line.voice`). It waits until nobody is on it. `LOCO_RIDERS` in
  `rail_line.py` changes that to `drop` or `crush`.
- Each train has an engine at the front in both directions, or one engine that
  changes ends. The engine in front works and the other is dark. A change of ends
  keeps the timetable and the path of the train, and carries no rider. One walks
  beside the coaches (`rail_line.turning`), and one flies over them
  (`rail_line.FLIES`, `flies` in `platform_looks.ron`).
- A car is not turned round when the train is: its cab and its boiler are floors.
- Each train has a conductor (`rail_line.CONDUCTORS`). The names are puns on
  narrators of stories about engines (Jon, 2026-12-27). Do not use those
  people's faces, voices or lines.

## A body keeps the motion of what it leaves

The rule is in `movement/support_frame.rs` (`keeps_support_motion` in the
platformer defaults). Ambition has it on. Mary-O, Sanic and Smash have it off.

- A body that leaves a support takes its sideways speed. `frame_run` says how
  much of the velocity that is. The stick, the stop assist, a dash, a second jump
  and a hit work on the rest. So a jump on a roof is the jump on still ground.
- A landing makes the velocity relative to the new support. A wall gives the body
  its motion. Water, a ladder, a rope and a ledge end it. A blink keeps it.
- A body that flies keeps it while the train is less than 420 px under it.
- A body over a moving block takes the block's present speed. A train that
  brakes does not leave its rider ahead. A train that stops throws nobody.
- What a body drops, throws or fires starts with the same motion
  (`frame_env::SupportMotion`). So does a piece of what breaks
  (`DebrisMotion::board`).
- **Only sideways.** A lift does not change the height of a jump.

## What makes it look and sound as if it moves

All of it is data in `platform_looks.ron`, for any moving platform:

- `running_gear`: each wheel and rod is a sheet that turns by the place of the
  platform (`RunningGear::at`).
- `engine`: the chimney, the distance between two beats, the sounds, and
  `headlight_px`, the lens of the headlight (`rendering/engines.rs`). The sounds
  of an engine on its feet are `stands`, `folds`, `step` and `jets`.
- The side of a car is the `cover` of a prop sheet. It fades when a player goes
  in. `lamps` shine through its windows at night.

## A car is entered by its door

Jon (2026-12-26): "for the train cars, [...] we don't treat them like one-way
platforms. We keep track of how you entered the interior of the car. Otherwise,
like just dropping down from the top platform, you should fall in front of it.
[...] you only get to the interior of the car if you go in through one of the
side doors is the trick."

A body is **in** a car or it is not. It goes in and out only through a door at an
end of the car.

| Where the body is | Floor of the car | Roof | What is drawn |
|---|---|---|---|
| Not in the car | Not there: it falls past, in front of the car | A one-way platform | The near wall is closed and the body is in front of it |
| In the car | A floor | A ceiling: no jump out through it | The near wall fades |

A portal crossing, a teleport, a death and a respawn clear the passenger state. A
blink inside the car keeps it. Cover, melee, talk, pickup, shots and loose items
read that state. [Author a car with end doors](../../recipes/ldtk-authoring.md#a-car-with-end-doors).

The near wall has a door drawn at each end that faces the player. Those doors do
not work (Jon, 2026-12-26: "there could be cases where those doors work. I don't
think the train cars are one of them."). Another building can have such a door.
`frontier_line_box` stays closed. The `train_lab` rooms use an open wagon.

## Deferred: get on and off a train with no load

Jon (2026-12-23): "the one level is a quick patch", and "the seamless getting
on/off trains would be such an engineering feat." The train is then a room of its
own, for a line that is too long for one stage, and for a ship, a lift or a herd.

- **One place on the ground for each place on the train.** The way off is an
  opening that moves over the rooms of the line.
- **The room under the train is live before the rider leaves.**
- **The rider keeps the speed of the train.**
- **The view shows both rooms at true size** and does not cut at the crossing.
  The sky has the same open part. Do it once, for both.
- **Two players,** one on the roof and one on the road in the same place, must see
  and hit each other, or the page must say that they do not.

First slice: one car, two rooms, one rider who jumps off over the second room.

## Open: seen in play

Jon, 2026-12-26, in an unattended ride from Frontier Siding
(`AMBITION_AUTOPLAY=railway`):

1. **The smoke and the light stay behind** while the train goes on to the end of
   its line.
2. **The train runs backwards.**

One fault that can look like both is corrected: the engine that brought the train
in now works until 4.5 s before it leaves. Do one ride with a log of the places of
the smoke, the lamp and the engine. Correct what it shows, or close the two.
