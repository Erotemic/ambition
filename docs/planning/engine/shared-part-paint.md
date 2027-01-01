# Shared parts in each character's own paint

Jon, 2026-12-27: share the parts of the locomotives to save texture memory, and let
the engine recolour them. More characters could use it.

**Status:** built 2026-12-27. The four locomotives draw from `wardrobe_frontier_loco`.

## What it cost before

The four locomotives of the Frontier (`frontier_line_locomotives.py`) each publish a
part page of about 1855 × 1640, which is 11.6 MiB of RGBA. That is 46 MiB for one body
in four paints. Most parts have the same shape in all four. The chimney, the tender's
load, the badge and the hat are each one's own. The outlaw's two sheets have the same
parts again.

`part_page_sharing.py` puts parts that two forms share on one page, and the game reads
such pages. It compares pixels, so another paint is another part.

## The paint

Jon chose the usual form of 3D games: normal art, and a second picture that says where the paint is.

- The **neutral** picture has what no one paints: ink, steel, brass, glass and light, in their own colours.
- The **mask** picture has three paint slots, in its red, green and blue. Each is how much of that slot's paint a pixel has.
- A character gives a colour for each slot of each track. The shader adds them:
  `art = neutral + mask.r * A + mask.g * B + mask.b * C`, on premultiplied values in the space of the art (sRGB).
- A part without paint has no mask and draws as it does now.

## What was measured

- The four locomotives have identical draw tables. 73 of 77 parts have one shape in all four, which is 96% of the texels.
  Only 11 parts are also identical in paint, so a wardrobe (`part_wardrobe.py`) alone saves almost nothing (46 to 44 MiB).
- The masks do not need a change to the painters. `N` and the masks come from the finished pictures: find the neutral, the
  masks and the colours that give all the characters back with the least error. The four take 18 s.
- One or two slots are not sufficient: dark, middle and light paint are each a slot. With three, the four locomotives go from
  38 to 21 MiB of tight texels, and by eye they are the same.
- The tinted layers of the residents (`chargen/dye.py`) need a picture for each slot. At three slots that is as much memory as
  four painted locomotives, and more draws. They stay correct for cloth of one colour.
- Different drawings in one place blend into each other: the badge on the tender's panel, and the eye. The publisher refuses a
  picture that does not come back within its bounds (`part_paint.py`), and that picture stays with its character.
- The published pages are 32.8 MiB against 46.3 at full quality. In the game no pixel of Anthony Thracite is more than 24/255
  from the picture he had.

## How it is built

- `PAINTED_BODIES` in `wardrobes.py` names the characters of one body. The wardrobe stage finds the paint
  (`authoring/part_paint.py`), then shares the pictures and the movements as for the residents.
- Part schema 11: a part can have a `mask` rectangle, and a table has `paints`, by track.
- `part_paint.wgsl` puts the art together. The part slots of a body (in the world and in a composed cell) draw it with
  `PaintedPartMaterial`, and the card view with `FlatCardMaterial`.

## Looks in other colours

Jon, 2027-01-01: a look that is only other colours must not be drawn and stored as its own pictures. Use the colours that the
drawing names, and recolour in the engine.

- A character of the cast is drawn from a table of named colours, and a look is another set of values for some of them. The
  renderer draws each distinct part once more with a mark in the place of each of these colours (`authoring/recolour.py`). So the
  drawing says how much of each colour a texel has. Nothing is searched or fitted.
- A look publishes masks and a short list of colours. Each mask slot adds the DIFFERENCE from the colour in the art:
  `art' = art + mask * (new - old)`. The character keeps his art and does not load the masks.
- Part schema 13: a table has `recolour` in place of draws, and its parts are the masks. `Published::recoloured` joins it with
  its base when it is decoded. A part can have two masks, which is six colours.
- The copies of a dash and of a star KO have the paint too (`PartColours` on the copy).
- `RECOLOURED` in `_cast/swaps.py` names the characters that publish in this way. Keep a look with other clothes, and an older
  form of a character, as its own pictures.
- Portraits are still pictures of their own.
- Eve is the first, 2027-01-01. Her six palettes were pictures of their own, and are now 9.6 MB of masks that all of them
  read, and 0.4 MB of tables for each. In a match she is the same, and sharper: the palettes were published at a lower texel
  density. Four Eves in four palettes take no more time for a frame than four plain Eves (software rendering, 2 runs each).
- Alice, Bob, Fia, Galwah, the two Oilers and the three Mallorys followed on the same day. Their 40 looks went from 379 MB
  to 71 MB, in all quality sizes and without the portraits. Names that have one colour in every look share a mask slot.
- The shader paints the four texels round a point and then blends them. It first blended the art and the masks and then painted.
  Where two colours meet, that gave a line that was too bright, such as a ring round the light in Alice's white hair. The
  renderer's own test cannot see this, because it does not draw with the GPU: look at a capture. The frame time did not go up
  (four recoloured Eves 60 to 63 ms, four plain ones 70 ms, software rendering, 2 runs each).

## What is left

1. The largest picture that is not shared is the tender, because the load is drawn in it. A load that is a part of its own is one
   more draw, and the locomotives are at the limit of 96 (`REALIZE_CEILING_DRAWS`).
2. Each paint of a part is a material, so painted parts batch less than sprites. Measure draw calls and frame time on High and on
   Potato before a crowd uses this; per-instance paint is the next step if it costs.
3. The player robot and its two colour versions: 52.9 to 41.9 MiB of tight texels with this paint.

Counted 2026-12-27 on the published tables: no other family with more than 3 MiB to give. The Bobs (46 to 13 MiB) and the Maras
have identical pictures and share them without paint (`SHARED_BODIES`). The 147 residents of the wardrobes take 288 MiB in
place of 667 after they are published again. A machine that last published them before 2026-12-23 has the old art.

A look that is one shape in one other hue needs none of this. `color_shift` does it now.
