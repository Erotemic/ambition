# A map for keys and gamepad

The old controls took many presses to reach a nearby room. The Grid and
Cube now use the same [map controls](../../systems/input-control-and-ui.md#map).

- `69bfd168e0` and `2afef4b0d8` give the map its own controls and show
  the bindings of the active device.
- `3ef9a8eaa2` and `c007eb392c` use the distance between edges and the
  distance to the side. Press the opposite direction to go back.
  The room check reached each adjacent room in the Hobford group in
  at most two moves. See the tests in `map::browser`.
- `b5426029c1` moves the free pointer with the stick. Keep mouse and
  touch control. `d0eec9ff7c` gives each room a card. It explains a
  refusal and lets the player look inside.
- `a285cb2368` and `ffa056c929` add recent rooms, search and stars.
  Keep the list closed until the player asks for it. See `the_map_page`.
