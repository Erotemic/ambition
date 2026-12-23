# Agent 1: Western

**In hand:** item 4, then the bridge, train, fall and repair (2026-12-23, the
main checkout). Files: `generators/frontier/`, `frontier.ldtk`,
`frontier_line_train.py`.

**Result:** the Frontier is a good place to run, jump and ride with no story
at all. Its trains take you somewhere. The first act then plays through it,
and its sky leads to space.
**Works in:** `frontier.ldtk`, its generator, Western dialogue, scenes and
resident lives, `KinematicPath` and the train code.
**Read first:** [level design guide](../../authoring/level-design-guide.md),
[level connections](../../concepts/level-connections.md),
[world composition](../game/world-composition.md#western-capital), and
`docs/storylines/worlds/western.md` in the private story repository.

## Now (2026-12-23)

- **Three train lines go round the belt** on one timetable, and stop at seven
  stations (`rail_line.py`): Halfway Siding to Dry Dock, Dry Dock to the
  Capital, and the Capital to the dunes behind Halfway Siding. A rider can go
  the whole way. The parked Number 9 closes the ring between the two ends.
- **Two stretches have their own land:** Cinder Reach (a burnt cut, a hill with
  a crater, a lava tube) and Red Mesa (a mine through a mountain, a halt in the
  rail tunnel, a climb to its top). The base kit goes each way through both
  (`the_western_line.rs`).
- **Twelve belt rooms are still one flat road** under an empty viaduct, and three
  more hold the freight. A stretch gets its land from a module in
  `generators/frontier/` that `rail_belt.LANDS` lists.
- **A scene can go on through the side of a room:** a body that crosses a
  `Continuous` side exit keeps its place, so a car carries its rider over the
  edge with no jump.

## Railway

4. **The ride is a level.** Roofs, gaps, couplings, low bridges, signals and
   cargo. Inside a passenger car, people sit and talk.
5. **The line has a state.** A closed section stops its trains and the road
   becomes the way round. The state survives a save.

## The place

Give each stretch its own land and its own problem. The land makes the
obstacle: no floating platforms without a reason. The base kit (run, one jump,
sword) passes the main way. Better abilities find more.

7. **The other stretches,** one at a time, to the standard of Cinder Reach and
   Red Mesa: Sage Basin (herds to ride or avoid),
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
| Bridge, train, fall and repair | 4 | A yard and a workshop to come back to |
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

Alternate: one railway or place item, one story part.

## Acceptance

- A headless run boards at Halfway Siding, rides, gets off at Dry Dock and
  walks back by the road, with the player's own inputs.
- A run with the base kit passes each stretch both ways, and each stretch has
  something that this run did not reach.
- Frames of each stretch from its entry, its middle and its high point look
  different from the other stretches.

## Requests

None.
