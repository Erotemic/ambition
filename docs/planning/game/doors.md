# Doors

A door is one thing (Jon, 2026-12-26). The game draws it, as a door skin or as a prop, and it opens when a body goes through.
It is not painted into a wall or a building, and nothing is drawn over a painted door. A wall has a doorway, and the door stands in it.

## Check door art and return routes

Run [`doors audit`](../../../tools/ambition_ldtk_tools/README.md).
The Ambition maps have 574 usable doors. All 119 `SceneArt` doors
have a prop over the trigger center. Check the picture for each room
that changes. These eight doors have no direct return in the maps.

| Door | Where the return goes |
|---|---|
| `intro_wake_door` | The hub starts the story at the workshop arrival point. |
| `ministry_window` | The window leads to a landing on the avenue roof. |
| `shoulders_home_door` | The hub starts the climb again at the orchard. |
| `hall_wolfenstein_arena_exit` | The Hall portal sends the fighter to the arena entrance. |
| `fort_door_of_no_return` | The crossing ends at the landing in Haiti. |
| `math_hotel_lift_door` | The Hotel generates the floor landing. The lift serves the selected floor. |
| `math_hotel_spectral_treasury_return` | The treasury lets the visitor out at the staff landing in the lobby. |
| `scroll_lab_door` | The hub connects to the west edge of the lab. |

## Inspect the wall behind a door

Run `scripts/regen/scenery.sh doors --world museum --room museum_first_gallery`.
Omit `--room` to see all door zones in the world, including arrival pads.
The left picture shows the scenery cards. The right picture adds the props.
The yellow box shows the trigger. Magenta shows where there is no art in these layers.
The preview omits the game door skin, portal effects and the distant backdrop.

For a door with a skin, check that the wall and the props leave space for the frame.
For a prop door, check that the prop covers the centre of the trigger and the zone uses `SceneArt`.
If the wall contains a closed door, use `split_door` to separate it before publication.

## How a door opens

- The passage (`rooms/passage.rs`) says how far each door is open. It holds the time, and the pictures only follow it.
- **A door skin** plays its `<door>_opening` strip (`sync_door_openings`).
- **A door that is a prop** plays its row `door_open` (`open_door_props`). The zone has the presentation `SceneArt`, and the prop covers the middle of the zone.
- In the sprite generator, `Piece(leaves=...)` gives a prop that row. `split_door` makes a door that is drawn in a wall a piece of its own and leaves a doorway.
  Place the new piece in the room at its frame, and add it to `prop_sheets/<world>.ron`.

- **The street doors of the Western wards** stand in fronts that are scenery cards, and a card has no opening. A front shows its door shut, also far from the
  walk. Where a body can go in, the room puts the same door over it, in the same picture (`street_doors` in `frontier_capital_street_scale.py`).
- A zone with a door prop has no `door_skin`: the game refuses a skin on it, and so does `validate`.

## Census (2026-12-26, `LoadingZone` entities with the activation `Door`; edge exits are not in it)

| How it is drawn | Doors | Opens |
|---|---|---|
| A door skin of the game | 474 | yes |
| A prop | 95 | yes |
| A gate or an arch portal | 36 | not a door |
| The scene, with no door prop | 23 | not doors: arrival points of the belt, ladders, cave mouths, the open gate of Castle Godwin, two open arches of the hotel |
| **All** | **628** | |

One door of each kind was photographed, not each door.

## Repaired

- **Jean's house:** a new small door, outside and in. The painted one is out of the kitchen wall.
- **Cut out of the wall, and it opens:** Fred and Theo's cottage, the Iron Bastion, the Military Tower's two doors, QED-TV, Tesseract Laboratories, the Eureka
  lecture hall, Oiler's workshop, Hylbert's Grand Hotel, and the 8 fronts of Business.
- **The 19 street doors of the Western wards** open.
- **A still prop that opens now:** the Western street, barn and stair-house doors, the haunted hotel's room doors, the pond cottage's inner door.
- **The painted door behind the real one is gone:** two cottages and the bakery in Lower Godwin, the tavern of the pirate port.
- **The door fits its building:** the ranger hut and the chapel's mound at the ferry are higher than their doors, the arches of the hotel's ballroom and guest
  rooms are as wide as theirs, boards shut the rest of the cave mouth at the shelters, and the Lie-Down Inn's doorway is at its door.
- **A wall behind the door:** the pit stair in the mine yard has a hut. Three doors in front of shop glass and pipes in the Western capital are stair houses.
- **The Gate Authority's lift** has steel doors that slide.
- The road board of Brackenford does not cover the cooperage's door.

## To do

- `hobford_iron`, a village door, is on the zones of the Gate Authority's office and barracks in Hobford. A steel skin would fit them.
- Two stairs of the Western capital still have the wooden door of the default skin, where the others have a stair house: `heights_rail_workers`, and the way
  down to the desert road in the lower wards, which stands at the end of a wall.
