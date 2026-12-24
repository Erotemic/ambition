# The railway without loading zones

**State:** Step 1 is next: item 15 in [the Western queue](../queues/western.md).
Step 2 is designed here and deferred (Jon, 2026-12-23: "the one level is a
quick patch").

A rider moves with the train: a car carries Scout, and a jump on the roof
lands on the roof. Jon (2026-12-23): this "is amazing, but it doesn't work well
with such frequent loading zones". He gave two ideas, and asked to keep both:

1. One long stage for the track, with ways down to the land under it.
2. The train as a place of its own. Where a rider jumps off, the room that the
   train is over is there, and nothing loads. "The seamless getting on/off
   trains would be such an engineering feat."

## What is there now

- The belt has 16 rooms of 4,096 px, side by side in `frontier.ldtk`: 64,944 px
  round. A train at 420 to 600 px/s changes room each 7 to 10 seconds.
- Each room has its own copy of each car. The day clock gives the place of
  all the copies, so the rooms agree (`rail_line.py`). A crossing keeps the
  rider on the car. The room change is what shows.
- Several LDtk levels with one `activeArea` are one runtime room, with no edge
  between them. `central_hub_complex` uses this for 3 levels, 3,056 px wide.
- The sky over the Western is a room that opens into each room under it, at the
  place where the map puts that room
  ([space travel](../engine/continuous-space-travel-spike.md#s2-the-sky-over-the-whole-ring)).
  The openings are derived (`RoomSource::openings`). The room still changes there.

## Step 1: the belt is one stage

Give the belt's levels one `activeArea`. The land stays under the track, so a
rider can jump off at any place, and get on again. The doors and stairs to the
towns stay as they are.

To find out, in this order:

1. **The cost of a tick and of a frame** with the whole belt in one room, against
   one belt room now. If all of it costs too much, try the stretch between two
   stations, which is one line.
2. **What names a belt room.** Scenes (`starts_in`), milestones, saves, the map
   page, region cards, music, backdrops and tests name the rooms that go away.
   Each needs a name for a part of a room, or a new address.
3. **The seam of the ring.** The two ends of the stage still meet at one place.
   Put it where a ride does not go, which is the parked Number 9 now.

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
