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

## Next

- Give the areas of the other dimensions a `tint` in `area_cards.ron`. An area
  with none has a colour made from its name. Only the Art dimension has tints now.
- A new dimension needs an emblem and a land: see
  `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/icons/map_dimensions.py`.
