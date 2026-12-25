# The railway without loading zones

**State:** Step 1 is built (2026-12-24): the belt is one room, `frontier_belt`.
Step 2 is designed here and deferred (Jon, 2026-12-23: "the one level is a
quick patch").

A rider moves with the train: a car carries Scout, and a jump on the roof
lands on the roof. Jon (2026-12-23): this "is amazing, but it doesn't work well
with such frequent loading zones". He gave two ideas, and asked to keep both:

1. One long stage for the track, with ways down to the land under it.
2. The train as a place of its own. Where a rider jumps off, the room that the
   train is over is there, and nothing loads. "The seamless getting on/off
   trains would be such an engineering feat."

## Step 1: the belt is one stage

- **The stage is the room `frontier_belt`,** 57,344 px wide: 14 LDtk levels of
  4,096 px that share one `activeArea` (`rail_belt.STAGE`). Each level is a
  stretch, with its own land and its own far country. No stretch has an edge
  to another. The stairs to the towns are as they were.
- **There is one copy of each train,** on one long path
  (`rail_line.trains`). Before, each room had a copy of each car.
- **The parked Number 9 is still three rooms.** It has its own fight, its own
  music and enemies that come back when a player leaves the room. No train goes
  there, so a ride does not cross its edges.
- **The ring opens at the engine of the Number 9.** The sky needs the ring
  closed at 64,944 px, and one room must be one piece of the map. So Halfway
  Siding and the freight are a turn of the ring to the east on the map, and
  Clinker Flats begins the west end. Nothing else moved.

### What names a part of the stage

The level id of a stretch is the name of that part. It is a zone in the stage
where a visit begins (`rail_line.arrival`).

- A scene sends the players there: `world.travel_players frontier_belt
  frontier_capital_rail_cut`.
- A scene asks if a body is there: `actor.near @scout
  frontier_belt_siding_west 1600`. The condition is new. `starts_in` names the
  room, so a scene of one stretch needs it.
- A test begins there: `walk::stand_at_the_arrival`.

### What changes along the way

- **The far country:** each level keeps its scenery cards. All stretches had
  the same sky, so the first level states it for the room.
- **The ground:** a stretch with another skin has a `LookZone`.
- **The music:** a `LookZone` can name one state of a cue
  (`halfway_siding:sprocket`). The wreckers' yard has it under the rails only,
  so a train that goes over the yard does not change the song.
- **The foot of the view:** each stretch has a camera zone with bounds of its
  own depth. The ground of all of them goes down to y 2,368, so a view from a
  deep stretch into the next one sees rock.

### What it costs

Measured on 2026-12-24 on the development VM (14 cores, no GPU, a build with
no optimization). Other builds ran on it at the time, so read the ratios and
not the times. Two or more runs of each.

| | One belt room before | The stage | |
|---|---|---|---|
| A sim tick, median (`hall_bench`, 600 ticks) | 25 to 27 ms | 34 to 38 ms | 1.5 times |
| A frame at Halfway Siding, median (200 frames) | 58 to 62 ms | 85 to 86 ms | 1.4 times |
| A frame at Sage Basin, median | 86 and 104 ms | 139 and 91 ms | too noisy to use |
| To come in from Main Street, all of it | 0.19 to 0.26 s | 0.43 to 0.57 s | 2.2 times |
| The longest tick of that | 0.08 to 0.11 s | 0.27 to 0.34 s | 3 times |
| Images in memory, medium quality | 290 to 340 MB | 471 MB | 1.4 times |
| The graph that an NPC finds its way by | 21 to 33 ms | 47 ms | once for each kind of body |
| The full graph for autoplay, base kit | 0.5 to 0.8 s | 4.6 s | in the background |
| The same with every ability | 14 to 21 s | 143 s | in the background |

- **More bodies live in one room.** The bench counts 7 bodies in Sage Basin
  before and 70 in the stage: 27 in motion, 28 that keep their last contact, 8
  that are proved at rest and 7 others. This is the probable cause of the
  longer tick, but no profile proves it.
- **More entities exist.** There were 3,021 before and there are 7,412 in the
  stage. Each frame has one tick in it, which is some 10 ms of the 25. The
  entities are the probable cause of the rest, and no profile proves that.
- **The graph with every ability** keeps the same 3,228 links and 1,766 flights
  with a limit on the length of a flight and without one. The build takes 143 s
  with the limit and 1,080 s without it.
- **One copy of each train was needed.** With a copy in each level, as before,
  a tick was 42 to 57 ms.
- **It must be faster** (Jon, 2026-12-24: 20 to 30 frames a second on his
  desktop). The plan is [the frame cost of the belt](../engine/belt-frame-cost.md):
  let far creatures sleep, and hide the cards and props that are far from each view.

### Known effects

- **A hard line in the ground** shows where the skin changes: at both ends of
  Cinder Reach and of the East Dunes. The room edge hid it before.
- **Creatures that come back on a new visit** come back only when a player has
  left the whole stage. The same is so for loose things in the room.
- **A player with no checkpoint** who dies comes back at Halfway Siding, the
  start of the stage. A rest at any shrine is a checkpoint, and no stretch has
  a shrine, so a story player comes back where they rested, as before.
- **The map** lights the whole belt as the room that a player is in, and one
  visit shows all of it.
- **A stair with `boarding: "up"` is not in the surface graph.** Nobody who
  finds a way by the graph goes up a station's stair to a platform. It was so
  in the old rooms.
- **Two trains can overlap at a shared station** when a scene has slowed one of
  them. A slowed train is not on its timetable, and the other line's train does
  not wait for it.

## Step 2, deferred: get on and off a train with no load

The train is a room of its own, and it does not depend on step 1. It is for a
line that is too long for one stage, and for a ship, a lift or a herd as well.

- **One place on the ground for each place on the train.** The day clock gives
  the train's place, so the way off is an opening that moves over the rooms of
  the line. The sky's derived openings are the pattern.
- **The room under the train is live before the rider leaves.** The next one is
  prepared as the train comes near. The step off is then a crossing into a room
  that is there.
- **The rider keeps the speed of the train.** A jump back at 600 px/s lands as
  it does now.
- **The view shows both rooms at true size,** and does not cut at the crossing.
  This is the same open part as the sky's: "no cut at the boundary". Do it once,
  for both.
- **Two players.** One is on the roof and one is on the road, in the same place.
  They must see and hit each other, or the page must say that they do not.

**First slice:** one car, two rooms of the belt, one rider. The rider jumps off
over the second room and lands with the train's speed, and the view does not
cut.
