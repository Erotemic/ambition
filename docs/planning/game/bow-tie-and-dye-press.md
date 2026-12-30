# The bow tie, and a machine that dyes bows

**Status**  The bow, the tie, and the free press work. Garrett offers the tie if Scout declines the bow. The press changes only the ribbon of the player who uses it. The press test takes a blue tie through a door (`c5d417ca0f`, `f3155fb255`). The flat icon and portrait still show rose. Check the time of the puff.
**Queue:** [story spine](../queues/story-spine.md), item 17. How costumes work: [costumes](../../systems/costumes.md).

Jon, 2026-12-29:

> We also need to have Garrett ask you if you want a Bow Tie if you say no to the Bow. It should be the same bow but worn as a bowtie if you select yes for it. You get both each time.
> Or maybe we could let the player have a blue bowtie if we do want to gender it. We could have them choose the color later if they want to. Garrett might have a machine to re-color bows in his workshop.

## Decisions

- Scout gets **both** items for every answer. The answers decide only what Scout wears.
- The bow tie has the **same colour** as the bow. Jon, 2026-12-29: "we can have it come out the same color." Almost nothing depends on the answer to "boy or girl", and the bow does not either.
- The dye press is **free** (Jon, 2026-12-29).
- One costume at a time, as now. The bow and the bow tie cannot be worn together.

## Step 1. The bow tie

Scout had only a bow. The bow tie now follows the torso when Scout looks up.
The renderer supplies the costume and the icon (`d1be1815`). Keep the tie off the head track.

## Step 2. The question

Garrett now gives Scout both items. If Scout declines the bow, Garrett offers the tie.
Scout can decline both. The inventory keeps both items in all three cases (`e53f42cc0d`).
The app test `garrett_asks_who_scout_is_and_offers_the_bow` checks the three choices,
the worn costume and both inventory counts.

## Step 3. A colour for one part

The present `color_shift` turns the colours of the whole body, so it would dye Scout too. A look for each colour would publish the whole of Scout's art again for each. Do neither.
Each part of a rigged sheet already has its own tint (`PartDraw::color`, a multiply). Use that:

- **Art:** draw the fill of the bow and the tie in white and light greys (`#ffffff` for the light, `#c8c8d0` for the folds), with the ink line as now. The game always gives the colour.
- **Data:** `data/dyes.ron`, a list of `(id, name, color)`: `rose #ff3f74` (the colour now), `blue #3f7dff`, `teal #22b8a8`, `gold #f2b632`, `violet #9a5cff`, `green #4fb84a`, `white #ffffff`, `black #3a3a46` (tune).
  In `items.ron` a costume gets `dye: Some("rose")`, its first colour, and `dyed_parts: ["costume_bow"]`. A costume with no `dye` cannot be dyed.
- **State:** `ParticipantCostumes` also keeps a dye id for each participant and costume item. It is rollback state: put it in the checksum. Do not write a migration for the save section.
- **On the body:** `dress_participants` puts `PartDye { parts, color }` on the body beside `WornSkin`, and takes it off with the look.
- **Drawing:** apply it where the draws of a frame are sampled, by a change of `PartDraw::color` for each named track, and not in `part_color`. The body, the outline, the afterimage, the 2.5D card and the pieces of a fracture all
  read those draws, so all get the colour. A dye that did not change must not write.
- **Icon and portrait** are flat pictures. Publish a second picture with only the bow, in white, and draw it over the first with the colour. Until then they show rose.
- **Commands:** `costume.dye <costume> <dye>` for the players in the room, and the condition `costume.dyed <costume> <dye>`.

**Tests:** a blue tie on player 1 and a rose bow on player 2 in one room; the head and torso keep their colours; the colour stays through a respawn and a rewind.

## Step 4. Garrett's dye press

A bench machine about 72 x 72 in `intro_wake_room`, on the floor (y 1120) under the parts loft at x 318 to 390, between the charger and the last post. Draw it as Garrett's other things: a copper tub, a hand crank,
a row of small jars and a bow on a clip. Rows: `idle`, and `work` (8 frames: the tub shakes and a coloured puff comes out).

Using it opens a talk with no speaker: "Which one?" (only the costumes with a dye that Scout has), then one row for each dye, with "Leave it as it is." first. The press plays `work`, and the colour changes at the puff.

- How the press opens a talk: use an interactable prop from [things are not characters](../engine/things-are-not-characters.md). Do not make the press a character. If that step is not built yet,
  add a row to Garrett's talk at the desk: "Could you dye my bow?" The same node serves both.
- It works from the first morning. Scout can use it again at no cost.
- In co-op it dyes for the player who uses it. `costume.dye` gives the colour to all in the room, so add the `who` argument (`@initiator`) for this.
- When Scout first wears a new colour in front of Garrett, he says one line: "That's a good colour on you." (placeholder)

The floor there changes: see [room to hit the practice bag](workshop-practice-floor.md) for the space that is left.

## Later

The pirate and ninja costumes can be dyed when their cloth is white art too. The list `dyed_parts` is all that they need.

**Done when** each of the three endings of the talk gives what it says, both are in the Costume box, and a blue bow tie from the press stays blue through a room change.
