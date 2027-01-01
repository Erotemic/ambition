# Doors

**State:** LIVE. The rule holds in all the maps, but for the doors under [Open](#open).

A door is one thing (Jon, 2026-12-26). The game draws it, as a door skin or as a prop, and it opens when a body goes through.
It is not painted into a wall or a building, and nothing is drawn over a painted door. A wall has a doorway, and the door stands in it.

## Check door art and return routes

Run [`doors audit`](../../../tools/ambition_ldtk_tools/README.md).
Check the picture for each room that changes. These eight doors have no
direct return in the maps, and that is correct.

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

## Open

- `hobford_iron`, a village door, is on the zones of the Gate Authority's office and
  barracks in Hobford (`clearing_gate_office`, `clearing_barracks`). Use a steel skin.
- Three ways in the Western capital have the default wooden door, where the others
  have a stair house: `heights_rail_workers`, `rail_workers_heights` and
  `lower_wards_desert`.
