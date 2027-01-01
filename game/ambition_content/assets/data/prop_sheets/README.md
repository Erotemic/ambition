# Prop sheets

One file for each family: the file has the first word of the kind (`hill_mill_wheel` is in
`hill.ron`). A family with fewer than four kinds is in `various.ron`. A new file needs a line in
`pack.ron`. A kind that two files state is refused.

The prop sheets this game draws (schema `prop_sheets`, owned by the sprite
capability), by the `kind` a room's prop names. A row draws the sheet
record `sheet` (default: the record of its kind) from that record's page,
with the rest of the art. `scale` multiplies the prop's box to give the
size it is drawn at (default 1.0); `frame_sample_inset` trims that many
pixels from each frame's edges (default 0); `packed: true` draws it from
the shared sprite pack first, at the quality tier of the game. A prop whose
kind has no row is not drawn from a sheet. `sways` is for a plant: how far it
leans in a full wind, as a part of its height (grass 0.06, a tree 0.01). A
scenery card with it bends from its foot in the 2.5D view. `light` is for a lamp: `(at: (x, y), radius,
intensity, color)`, with `at` a part of the prop's box. It goes out when the prop breaks or is
hidden. An edit here is drawn at the next
start or content reload, with no Rust build.

## A thing with an inside

`cover` is for a thing that a body can go into: a railway car, a hut, a tent. The
row's own sheet is the view from inside, with the near wall cut away. The cover is
the outside:

```ron
"frontier_box_car_1": (cover: Some((sheet: "frontier_box_car_1_outside", inside: ((0.0247, 0.1040), (0.8728, 0.5520))))),
"frontier_box_car_1_outside": (),
```

- The outside is seen until a player goes in. Then it fades, for that one thing only.
  It comes back when no player is in it.
- `lamps` in the cover lists the lights inside, as `light` states one. They shine at night
  while the thing is closed (a lit window, a fire behind a door) and light the inside when
  it is open.
- A home on the ground: `history_longhouse` in `history.ron`. The fire in it needs a hole
  in the roof for its smoke, in both pictures.
- An actor in the closed thing is hidden behind the outside. A body beside the thing or
  on its roof is in front of it.
- `inside` is the space a body stands in: the top left and the bottom right, as parts of
  the frame. The bottom is the floor. Leave out a ladder or a bridge at the end.
- Draw both pictures with the same frame. The outside needs only the parts that change:
  the wheels, the roof and the bridge show through from the row's own sheet.
- It works for a room prop and for a moving platform that draws the sheet. A room needs
  no change.

Set `sign_ink: Some(Chalk)`, `Some(DarkPaint)` or `Some(LightPaint)` to
draw text on a board without an outline. Put the centre of the LDtk
`DebugLabel` inside the prop. A sign keeps its position and opacity when
a body passes in front of it.

## Chalk pictures

Use a `Structure` prop with a vertical front face. Set `sheet` to the
existing frame and `chalk` to the drawing. For example, this row draws
a gold chevron on a slate.

```ron
"chalk_arrow": (
    sheet: Some("workshop_slate_96"),
    chalk: Some((
        size: (96.0, 32.0),
        lines: [
            ((255, 195, 72), 2.0, [(44, 8), (53, 16), (44, 24)]),
        ],
    )),
),
```

Each line gives an sRGB colour in bytes, the width and a list of points.
Measure from the upper left, with positive Y down. The picture fits the
placement box. Leave space for the frame. Give a separate prop kind to
a different drawing on the same frame.

Use `glass: true` to keep the image dry. Use `redraw_when_dry: true`
for a repeatable demonstration. Otherwise the wash pauses in dry weather.
Loss of colour lasts for this visit only. The drawing assumes exposure
to the room's rain. Use the two examples in `various.ron` in the Rain Lab.
