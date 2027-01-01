# The art says where a body stands

**State:** OPEN. The ground on the GNU-ton giant now comes from its sheets.
The seat, the slope, the limbs' rest and the room's copies do not yet. The
wart register rows W018, W020, W021 and W022 point to the numbered steps
below, so do not renumber them.

## The rule

The art is the body. A sheet says, in its own pixels, each place on the body
that the game needs. A character says a scale. Nothing else types a number.
When a person copies a place from the drawing into another file, the copy
stays behind when the drawing changes.

| Fact | Owner |
|---|---|
| Body box, seat, standing lines, limb rest, reach of the art | The sheet record, per row, with a frame that differs saying only what differs |
| Scale, mount class, which line is "the back", who conducts the limbs | The character catalog. It has no pixel and no offset |
| Where a body is placed | The room, as a point for the feet |
| Heights in a fight | Distances from the giant's places, with the room as a bound |

[Environmental profiles](environmental-collision-profiles.md) apply the same
rule to a character's contact geometry.

## What exists

- A sheet publishes a standing surface as two anchors in each frame:
  `surface:<name>:a` (left end) and `surface:<name>:b`.
  `ambition_sprite_sheet::surfaces` reads them.
- A mount's `drawn_ledges` names surfaces. The ground is a tilted one-way
  line that moves with the mount's step and with the drawing's. How a body
  rides it is in [movement and collision](../../concepts/movement-collision.md#slopes-and-moving-supports).
- `slope_follows` and `saddle_on` tie the slope and the seat to a drawn part
  while the giant moves. Their rest positions are still typed.
- A rider is carried by the displacement the mount did make, not by its
  velocity. Keep this when a collision stops the mount.

## Open steps

Each step is of use alone.

1. **Seat, back and slope from the sheet.** Three rows still type the saddle,
   the back, the horn ledges and the slope points: `npc_giant_gnu`,
   `npc_giant_gnu2` and `npc_giant_gnu_whole`. The slope is a copy of `giant_art.hump_line_world()`: until this
   step is done, change the two together. The fight test's `SEAT` is one more
   copy. Remove all of them, in the three rows. Check the rollback baselines if `BackLedge`
   changes shape.
2. Done: the carry uses measured displacement.
3. **The room places by feet.** An `EnemySpawn` box copies the body's size,
   and a wrong copy puts the giant in the wrong place. Let a spawn state the
   point of the feet. Let a tool that makes a room read the sheet's `reach`.
   Add a level check that reports a placed body whose `reach` goes through a
   block.
4. **The fight measures from the giant.** `hands.rest` and the choreography's
   heights (`HOVER`, `CEILING`, the pivots, the orbit) are typed. Derive them
   from the seat, the limb rests and the top of the art. Do this with the
   fight's rework, because the numbers change there anyway.
5. **One sheet for each reader.** The fused `gnu_ton_boss` picture and its
   boxes exist only for the hall of characters. Show the giant, its rider and
   its fists there as the fight does, then remove the fused picture.
6. **The giant as an SVG rig.** Python poses the giant, so a person cannot
   open it in Inkscape. Move it to an SVG with parts, bones and clips, with
   the named places as joints. `_svg.py` is a copy of the SVG kit: keep one
   kit, in the package. Start after the fight's rework has said which rows
   and parts the giant needs.
7. Done: a mount's ground is surfaces, not boxes.

**Product choice, not a defect:** the slope between its two ends can differ
from the drawing when the animation stretches the hump. Decide if the inside
of the line must follow the drawing too.

## Acceptance

- A change to the drawing moves the seat, the ground and the limb rests with
  no edit to the catalog, the room or a test.
- A body on the giant rides it through each authored row
  (`a_body_on_a_shoulder_rides_it_through_a_hammer` is the pattern).
- A larger giant that no longer fits its room is found by the level check.

## Not debts

- The body box is authored. It is the beast and its chest, not the horns: a
  body that stands by a wall stands by its flank.
- The fists are bodies of their own.
