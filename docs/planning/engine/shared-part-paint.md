# Shared parts in each character's own paint

Jon, 2026-12-27: share the parts of the locomotives to save texture memory, and let
the engine recolour them. More characters could use it.

**Status:** designed, not started.

## What it costs now

The four locomotives of the Frontier (`frontier_line_locomotives.py`) each publish a
part page of about 1855 × 1640, which is 11.6 MiB of RGBA. That is 46 MiB for one body
in four paints. Most parts have the same shape in all four. The chimney, the tender's
load, the badge and the hat are each one's own. The outlaw's two sheets have the same
parts again.

`part_page_sharing.py` puts parts that two forms share on one page, and the game reads
such pages. It compares pixels, so another paint is another part.

## The paint

- A painted part is drawn once. Pure red, green and blue are its three paint slots, and
  grey is what no one paints: steel, ink and light.
- A look gives a colour for each slot. The shader computes
  `low + (r - low) * A + (g - low) * B + (b - low) * C`, where `low` is the least of the
  three channels.
- With red, green and blue as the paints, the result is the picture itself. An unpainted
  part is thus the same draw with those paints, and there is one shader.
- The sum is linear in the pixel only where one slot is lowest throughout. Ink and shade
  over one slot blend correctly. An edge between two slots needs a look at each quality
  tier.
- The paint is data of the look, beside `color_shift`, which turns the hue of all of a
  picture and cannot paint two parts of it apart.

## Work

1. The renderer draws a painted part in the slots, and proves that the mix gives the
   directly painted part, within the tolerance that `part_flipbook` has.
2. `part_page_sharing.py` takes more than two forms.
3. The draw table says which parts are painted, and the rigged material takes the paints.
   The direct road and the composed road (`impostor_unpremultiply.wgsl`) read one function.
   Bodies in different paint must still go in one batch: the paint is per instance.
4. The four locomotives use it. Record page bytes, draw calls and frame time before and
   after, on High and on Potato.
5. Then find who else has the most to give: families that are one rig in other colours
   (villagers, soldiers, the machine fighters). Count identical shapes before a choice.

A look that is one shape in one other hue needs none of this. `color_shift` does it now.
