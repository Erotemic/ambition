# The country of the Art dimension

**State:** in work (2027-01-01). This page owns the map of the towns and the
roads between them. The [Art dimension](art-dimension.md) page owns the rooms
of the four quarters, the museum and the cast.

**Story source:** the private story repository, `docs/storylines/worlds/art.md`,
section "Towns and wilderness". Keep events there. This page names places only.

## What changes

The first map put all the arts in one city. Each art now has a town of its
own, and there is country between the towns. The old rooms keep their IDs,
contents and local loops. The Story Stacks and the Amphitheatre move as a
pair. Nine towns are on the map: eight here, and one that the story owns.

## The flat map

One row is 1024 units. A room in two rows is a road that changes height.

```
R0            [roofs]──[cliffs]──[reach]──[Chartreuse]
R1 [shore ]──[street]──[plaza]──[garden]  [Alabaster]──[canyon]
R2 [road  ]──[lake  ]──[inkfall caverns]──[deeps]─────[      ]──[Silver   ]
R3 [      ]──[Lawn Green]──[Great ]  [amphitheatre]──[Sad Purple]──[Mountains]
R4           [Yellow  ]───[Lawn  ]──[stacks]──[Press Row]──[Umber ]
R5           [Orchard ]───[Crimson Hills]──[Crimson]──[Black]──[road ]──[Umber]──[Sap Green]
R6                                                      [deep wood]──[Forest   ]
```

## Rules for this map

- Join rooms by side exits. A tall room changes the height of the route.
- A drop is a shortcut down. Each drop has a route back up.
- **Off-White holds the main road.** The wide road from the forest to the
  capital goes through Press Row and the Story Stacks. The caves and the
  mountains are the small routes. Do not add a wide road that avoids the town.
- A building is a climb. Its awnings, balconies and cornice are platforms, 80
  units apart. One jump reaches the next one.
- A door that is drawn has a room behind it.
- Each town has its own colour, ground and roof, so that a player knows the
  town from one screen.
