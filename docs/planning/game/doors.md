# Doors

A door is one thing (Jon, 2026-12-26). The game draws it, as a door skin or as a prop, and it opens when a body goes through.
It is not painted into a wall or a building, and nothing is drawn over a painted door. A wall has a doorway, and the door stands in it.

## How a door opens

- The passage (`rooms/passage.rs`) says how far each door is open. It holds the time, and the pictures only follow it.
- **A door skin** plays its `<door>_opening` strip (`sync_door_openings`).
- **A door that is a prop** plays its row `door_open` (`open_door_props`). The zone has the presentation `SceneArt`, and the prop covers the middle of the zone.
- In the sprite generator, `Piece(leaves=...)` gives a prop that row. `split_door` makes a door that is drawn in a wall a piece of its own and leaves a doorway.
  Place the new piece in the room at its frame, and add it to `prop_sheets/<world>.ron`.

## Census (2026-12-26, `LoadingZone` entities with the activation `Door`; edge exits are not in it)

| How it is drawn | Doors | Opens |
|---|---|---|
| A door skin of the game | 478 | yes |
| A prop | 63 | yes |
| A gate or an arch portal | 36 | not a door |
| The scene, with no door prop | 51 | see below |
| **All** | **628** | |

Of the 478, 172 stood on a building, a room or a cave when the count started. One door of each kind was photographed.

## Repaired

- Jean's house: a new small door, outside and in. The painted one is out of the kitchen wall.
- Cut out of the wall, and it opens: Fred and Theo's cottage, the Iron Bastion, the Military Tower's two doors, QED-TV, Tesseract Laboratories, Oiler's workshop.
- It was a still prop, and it opens: the Western street, barn and stair-house doors, the haunted hotel's room doors, the pond cottage's inner door.
- The painted door under the game's door is gone: the two cottages and the bakery in Lower Godwin.
- The door fits its building: the ranger hut is as tall as its door, and the hotel's ballroom and guest arches are as wide as theirs.
- Three doors that stood in front of shop glass and pipes in the Western capital are now stair houses, as the other stairs are.
- The road board of Brackenford does not cover the cooperage's door.

## To do

1. **19 street doors of the Western wards** are painted in the block buildings and do not open: `rail_workers` 3, `lower_wards` 9, `east_ward` 5,
   `south_ward` 2. Cut one leaf out of the building kit, and one prop serves all of them.
2. **Hylbert's Grand Hotel** (`math_hotel_lobby_street`): the front door is painted in the portico.
3. **Business**, painted and still: `lane_loop_door`, `supply_roof_door`, `supply_shop_door`, `campus_front_door`, `exchange_floor_door`,
   `exchange_patent_door`, `exchange_summit_door`, `write_off_pawn_door`.
4. **Doors that stand in the open, with no wall behind them**: the pit stair in the mine yard (`yard_to_shaft`), and the chapel at the ferry, whose mound is
   lower than its door (`ferry_to_chapel`).
5. **A wooden door where a lift door belongs**: `meadow_lift_up`. The bars of the shaft are drawn over it.
6. **A doorway wider than its door**: the Lie-Down Inn, the shelter on the High Pass, the Eureka lecture hall.

These are not doors and stay as they are: the arrival points on the belt, ladders, cave mouths, the open gate of Castle Godwin, the staff and spectral arches.
