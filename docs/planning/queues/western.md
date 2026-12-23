# Agent 1: Western

**In hand:** items 1 and 2, station stops and the first real line (2026-12-23,
the main checkout). Files: `kinematic_path.rs`, `trains.rs`, `frontier.ldtk`,
`sandbox.ldtk`.

**Result:** the Frontier is a good place to run, jump and ride with no story
at all. Its trains take you somewhere. The first act then plays through it,
and its sky leads to space.
**Works in:** `frontier.ldtk`, its generator, Western dialogue, scenes and
resident lives, `KinematicPath` and the train code.
**Read first:** [level design guide](../../authoring/level-design-guide.md),
[level connections](../../concepts/level-connections.md),
[world composition](../game/world-composition.md#western-capital), and
`docs/storylines/worlds/western.md` in the private story repository.

## Now (measured from the map data, 2026-12-23)

- **The belt is one room, 14 times.** The 14 rooms that `rail_belt.py` makes
  have identical collision: a flat road and six coach roofs. They cover 57,344
  of the 64,944 units round the world.
- **The belt train does not move.** Its coaches are platforms with speed 0.
  Only the freight below the trestle moves, on a loop in one room.
- **There is little to do.** For each 10,000 units of room width the Frontier
  has 0.6 enemies and 0.4 pickups. Fantasy has 4.5 and 4.8. The Frontier has no
  breakable secret, and an average of 3.5 ledge heights in a room against 8.0.
  (Rooms 1,400 units wide or more. Ledges are collision cells: ramps and coach
  roofs are not counted.) These are references, not quotas.
- **The ring closes.** The road and the rails join at the salt plains. Keep it.
- **The engine can carry a rider** across a room edge on a timetabled car (the
  sandbox's train lab). A path has one constant speed, so a train cannot stop
  at a station.

## Railway

1. **Station stops.** A timetable can hold a train at a point for a time, and
   slow down and start again. All rooms that show the train agree.
2. **One real line.** Halfway Siding, Cinder Reach, Dry Dock. Lay a track deck
   that a body can walk on, and run a train of several cars on it. Board at one
   platform and get off at the other. A fall lands on the road in that room.
3. **The whole belt.** Remove the fixed coaches. Run trains both ways, with
   passing places. At 240 units each second, Siding to Capital takes about two
   minutes: choose the speed and the stops so that the ride is worth taking.
4. **The ride is a level.** Roofs, gaps, couplings, low bridges, signals and
   cargo. Inside a passenger car, people sit and talk.
5. **The line has a state.** A closed section stops its trains and the road
   becomes the way round. The state survives a save.

## The place

Give each stretch its own land and its own problem. The land makes the
obstacle: no floating platforms without a reason. The base kit (run, one jump,
sword) passes the main way. Better abilities find more.

6. **Cinder Reach and Red Mesa first,** as the standard for the others. For
   example: a burnt cut with a broken trestle to cross, and a mesa to climb,
   with a mine through it.
7. **The other stretches,** one at a time: Sage Basin (herds to ride or avoid),
   Glass Flats, the dunes, the salt plains, the freight yard. No two share
   their collision. Quiet stretches are good when they are a choice.
8. **Ways between the levels.** Mesas, bridges, caves and mines join the road,
   the rails and the towns. Today four station stairs do most of this work.
   Travel on the ground stays on a flat map.
9. **Reasons to look:** enemies that belong here, hidden places, finds, a
   parkour course, and a shortcut that opens from the far side.
10. **The capital as a climb.** Join its wards so that a player can go from the
    rails to the top by more than one way.

## Story, on top of the place

The order is in `arcs/first-act-closure.md` in the story repository. Each part
waits only for the items named here.

| Part | Needs | Leaves behind |
|---|---|---|
| Bridge, train, fall and repair | 1, 2, 4 | A yard and a workshop to come back to |
| A home in the capital | 10 | Neighbors who keep hours |
| The saloon outing | [tables and bands](tables-and-bands.md) | A table and a stage in regular use |
| Local politics and the crisis | 5 | A capital that reacts |
| The research and the trip for help | 8 | A field site, and Math Town as a real visit |
| The gate operation and its result | the parts above | Two gate towns that stay changed |

The outlaw in today's train rooms is not the story's outlaw. Keep the rooms
and correct the cast.

## Sky and space

Another session has items 11 to 13 now
([sessions without a number](README.md#sessions-without-a-number)); the
[space design](../engine/continuous-space-travel-spike.md) is the owner. The
land must not block it: keep the ring closed at its present size, and give each
outdoor place an open sky. The sky finds its openings from the rooms'
positions and open tops, so it needs no change to `frontier.ldtk`.

11. **Up from one stretch.** Fly up from the road until the sky becomes space,
    turn, and come down on another part of the same stretch, with no cut.
    **Built 2026-12-23** as a trial of two stretches, the room
    `sky_trial/western`.
12. **A band of sky** over the whole ring, so that where you fall decides where
    you land. The capital's lower wards stand high above the streets that
    they join on the map, and need a position that agrees with the sky.
13. **The seam to a second world,** then the ship.

## Order

Do 1 and 2, then 6. Then alternate: one railway or place item, one story part.

## Acceptance

- A headless run boards at Halfway Siding, rides, gets off at Dry Dock and
  walks back by the road, with the player's own inputs.
- A run with the base kit passes each stretch both ways, and each stretch has
  something that this run did not reach.
- Frames of each stretch from its entry, its middle and its high point look
  different from the other stretches.

## Requests

None.
