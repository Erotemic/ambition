# Drawings on the map

Jon (2027-01-01): each place needs "a little bit of custom art in the map
interface beyond just having their names printed", so that it is easy to find
and inspect. Then: "I don't want iconography. I want a more abstract
representation of the same map. It should still look like a map with
connections."

**State:** each visited room shows its own ground, ledges, water and large
scenery in the colour of its area. The game makes the drawing from the room, so
each dimension has it and no art is necessary. See
[the map](../../systems/input-control-and-ui.md#map).

## Next

- Give the areas of the other dimensions a `tint` in `area_cards.ron`. An area
  with none has a colour made from its name.
