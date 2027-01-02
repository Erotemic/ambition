# Drawings on the map

Jon (2027-01-01): each place needs "a little bit of custom art in the map
interface beyond just having their names printed", so that it is easy to find
and inspect. Icons are for the dimensions: "those can have more iconography
rather than the maps of the dimensions, which need to be considerably more
spatially oriented and presented."

**State:**

- The page of the dimensions shows an emblem on each card.
- The map of a dimension shows each visited room as a drawing of its own
  terrain, in the colour of its area, on a landscape of that dimension. The game
  makes the drawing of a room from the room, so no art is necessary for it.

See [the map](../../systems/input-control-and-ui.md#map).

- Each release area states its `tint` in `area_cards.ron`. The map uses the
  name to select a colour for an area without a tint.

## Next

- A new dimension needs an emblem and a land: see
  `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/icons/map_dimensions.py`.
