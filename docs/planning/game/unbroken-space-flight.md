# From the ground to another planet with no cut

**State:** PLANNED, not started. Each stage can be the last one.
**Direction:** Jon, 2026-12-24: make the "no man's sky transition" seamless "from
Western surface to space to another planet". Before, he accepted a room change at the
boundary "for now" (2026-12-23). This plan replaces that.
**Queue:** [Western, Sky and space](../queues/western.md#sky-and-space), item 18.
**Builds on:** the [space design](../engine/continuous-space-travel-spike.md), which is built:
a sky over each planet, one space, warp and Scout's ship.
**Rule:** another planet is one of **the same dimension**. Do
[item 17](space-by-dimension.md) first, or use the little moon as the second planet here.

**Method:** the causes below were read in the code on 2026-12-24. Nobody flew the trip or
timed it for this page. Stage 1 does that.

## What a player gets now

A trip from the road to the little moon has four room changes: road, sky, space, sky,
moon. At each one:

| What occurs | Where |
|---|---|
| The screen fades to black in 180 ms and back in 260 ms. This is the default, and no game code gives a boundary another look | `RoomTransitionStyle::fade_to_black` |
| The ship stops until the next room is ready | `hold_crossing_bodies` |
| **The next room is not prepared if the ship is fast.** Since 2026-12-24 a room wider than 7,680 px prepares nothing for a player over 450 px/s. The ship flies at 820, and the belt, each big sky and space are all wider than that | `door_is_approached` (90% sure) |
| A burst of particles and a hit flash of 0.24 s, as at any side exit | `commit.rs`, where `continuous` is false |

The two kinds of boundary are not the same problem:

- **Sky to space already agrees.** The planet, the stars and the body are in the same
  places on the two sides (`Planet::to_space`, `to_sky`, `turned`). Only the cover shows.
  One thing does change: the same flight round a planet goes over 3.4 times less of the
  picture in space than at the top of the Western's sky.
- **Ground to sky does not agree.** This is the hard one:

| At the Western's road | In the room | At the bottom of the sky |
|---|---|---|
| How much country the view shows | 1 view | about 32 (the sky is 7.93 times smaller, and its lowest view has a zoom of 4) |
| Height over the road, in px of the country | 1,408, the top of the room | about 7,100 (`BOTTOM` is 900) |
| How fast the ship goes over the country | 820 px/s | about 6,500 px/s |

## Stage 1: fly it, and see each cut

1. Make one scripted flight: road, sky, space, little moon, and back. Start from
   `the_western_sky_leads_to_space_and_back.rs`, with the ship and not with free flight.
2. For each of the four boundaries, record: how long the cover is up, how long the ship is
   held, and if the next room was prepared (`RoomTransitionTimingSample`).
3. Save a frame just before and just after each boundary. Later stages compare them.

## Stage 2: the next room is ready

`door_is_approached` is right for a train that goes past a door, and wrong for a ship that
flies at a boundary.

- For a `Boundary`, ask if the body goes **toward** it, at any speed: the time to it is
  short along its velocity. Keep the rule for doors and side exits.
- Warp makes the ship up to 10 times faster in space. It slows before a planet's
  pull, so use the time to the edge and not a distance.
- The sky takes only what the other neighbours leave of the budget of four rooms
  (`neighbour_prefetch_set`). A body that flies up must have the sky prepared.
- **Test:** fly up from the belt, and up out of the sky, at the ship's speed. Each next room
  has a prepared plan before the body is at the boundary. A train still prepares nothing.

## Stage 3: sky to space with no black

The two pictures agree, so do not hide one of them.

1. Give a `Boundary` between a sky and space its own look: hold the last picture, and mix it into the new
   one in about 100 ms. `RoomTransitionCover` has only a flat colour, so this is a new
   kind of cover. If a held picture costs too much, use the colour of the sky there, not black.
2. No burst and no hit flash: a boundary is a place where the scene goes on, as
   `Continuous` is.
3. The ship keeps its speed and its steering through the change. The view keeps its zoom,
   its place and its turn: compare the frames of stage 1.
4. Correct the speed round the planet: slow the sideways flight as the body climbs, so that it
   is the speed of space at the top.
5. The music and the sound of the ship go on.

**This stage is good alone.** The top half of the trip then has no cut.

## Stage 4: ground to sky

Make the two sides meet. Do this in the order below and look at the frames after each step.

1. **First, the cheap step.** Go through a layer of cloud or dust at the top of the room and
   the bottom of the sky, in the planet's own colour, in place of black. A ship that climbs through cloud is
   a good picture by itself, and it hides what does not match yet. Keep it afterwards if it looks good.
2. **The same height.** Let the body come into the sky at the height that it left the
   ground. The way down over each place then stands at the top of the room under it: about 180
   units over the road, and about 960 over the highest place of the ring. Each is worked out from
   `map_origin`, as the openings are.
3. **The same view.** In the room, pull the view back as the ship nears the open top. In the
   sky, start with the same amount of country in the view, and pull back from there.
4. **The same speed.** Start in the sky at the speed over the country that the ship had, and
   grow to the sky's own speed as it climbs. Warp shows how: a timed effect on `NumericAttribute::Flight`,
   which rewinds.
5. **The same size.** At a near view the ship is too large beside the small country. Draw it
   smaller low down and at its own size higher up. This is only the picture: do not change the body.
6. **The same things.** Low down, draw all of the large things of the room under the ship. The sky now keeps
   18 cards and 12 props of each 4,096 px, which is enough from far away only.

Use the scale of each ring and not the Western's: the little moon is 2.75 times
smaller in its sky and the comet 2.67.

**One thing to settle in step 2:** beside a mountain the sky goes lower than its top. The
default is that a ship which flies at the side of it is stopped as by a wall, and not moved up to its top.

## Stage 5: no change of room to see

After stages 3 and 4 a short hold can remain while the new room is built. To remove it, make the next
room live before the ship is there. A crossing into a live room builds nothing (`Join` in
[live rooms](../../systems/live-rooms.md#crossings)).

- Today only a driven body holds a room (`claims_on`). This needs a second kind of
  claim: a body that comes near. It is part of the simulation, so it must rewind and be the same on each peer.
- [Step 2 of the railway](seamless-railway.md#step-2-deferred-get-on-and-off-a-train-with-no-load)
  needs the same part. Build it once, for both.
- Then a `Boundary` needs no cover. Keep the cover for a room that is not ready.
- Measure two live rooms first. The belt is slow already
  ([its plan](../engine/belt-frame-cost.md)).

## Stage 6: coming down (content, after the rest)

- The way down is the same stages in reverse. Check it by itself: the ship is fast, and the
  ground comes up.
- Small things that sell it: heat on the hull on the way in, wind that starts with the air, and the
  trains seen from above. None is selected.

## Limits

- The simulation stays flat rooms. Only the picture bends. Do not build walking on a curve.
- Keep the ring closed at its size, and write nothing in `frontier.ldtk` for the sky.
- A guest or a second player who stays on the ground sees no cover and no change.
- Another session can own the sky's files: see
  [sessions without a number](../queues/README.md#sessions-without-a-number).

## Done when

- The scripted flight goes from the road to the little moon and back, and no frame is
  black or is a loading screen.
- The ship is never held for more than 2 ticks at a boundary, at flight speed and in warp, on 4 CPUs.
- Across each boundary, no large thing in the view moves by more than a normal frame of flight moves it.
- The same flight under a session that rewinds is the same flight.
- Then put the lasting facts in the space design, and delete this page.
