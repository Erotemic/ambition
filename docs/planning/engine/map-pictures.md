# Pictures on the map

Jon (2027-01-01): each place needs "a little bit of custom art in the map
interface beyond just having their names printed", so that it is easy to find
and inspect. He also asked for one reliable drawing order on the cube.

**State:** the 38 rooms of the Art dimension have pictures and colours. See
[the map](../../systems/input-control-and-ui.md#map) for the data and for the
rule of the drawing order.

## Next

- Give the other dimensions their pictures, one dimension at a time. Draw a new
  picture for each place in
  `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/icons/map_pictures.py`.
  It must read at a height of 60 pixels.
- Give the cards of the dimensions a picture. A group has no area, so this
  needs a field on the world's row in `worlds.ron`.
