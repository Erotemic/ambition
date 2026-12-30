# The bow tie, and a machine that dyes bows

**Status:** Plan. It comes from reading the source on 2026-12-29. Nothing was built or run.
**Queue:** [story spine](../queues/story-spine.md), item 17. How costumes work: [costumes](../../systems/costumes.md).

Jon, 2026-12-29:

> We also need to have Garrett ask you if you want a Bow Tie if you say no to the Bow. It should be the same bow but worn as a bowtie if you select yes for it. You get both each time.
> Or maybe we could let the player have a blue bowtie if we do want to gender it. We could have them choose the color later if they want to. Garrett might have a machine to re-color bows in his workshop.

## Decisions

- Scout gets **both** items for every answer. The answers decide only what Scout wears.
- The bow tie has the **same colour** as the bow. Jon, 2026-12-29: "we can have it come out the same color." Almost nothing depends on the answer to "boy or girl", and the bow does not either.
- The dye press is **free** (Jon, 2026-12-29).
- One costume at a time, as now. The bow and the bow tie cannot be worn together.

## Step 1. The bow tie (art; needs a machine that publishes)

In the sprite renderer, beside the bow:

- `player-robot-v3-costumes.svg`: four groups `bowtie-side`, `bowtie-pure`, `bowtie-back`, `bowtie-front` with `data-costume="bow_tie"`, `data-rig-part="costume_bow_tie"` and `data-rig-bone` the torso bone of the rig.
  Clone the drawing of `bow-side`: the same loops and knot, at 0.55 of the size (tune), level, on the collar line under the chin.
  From the back, only the ends show at each side of the neck. `data-rig-z`: over the torso and under the head and the near arm.
- `COSTUMES["bow_tie"] = Costume("player_robot_v3_bow_tie", "Scout (Bow Tie)")`, and an icon row `scoutbowtie` in `item_icons.py`, as `scoutbow` has.
- The part must stay on the torso when Scout looks up. `is_head_track` (`rigged.rs`) matches `costume_bow` by its whole name, so `costume_bow_tie` is not a head part. Do not add it to that list.

In the game: `data/characters/player_robot_v3_bow_tie.ron` (copy the bow's file; `era: "costume_bow_tie"`) with its line in `pack.ron`; an item `scoutbowtie` in `items.ron` after `scoutbow`, "Bow Tie",
"The same bow, worn lower down. Garrett says it is the engineer's way." (placeholder); and `scoutbowtie` second in the `costumes` group of `inventory_grid.ron`.

## Step 2. The question

In `creator_intro__first_questions` (`intro.yarn`). The lines are placeholders. Give both items before the question, so no answer can miss one:

```
<<give_item "scoutbow" 1>>
<<give_item "scoutbowtie" 1>>
Garrett: Do you want a bow?
-> Yes.
    <<command "costume.wear" "scoutbow">>
    Garrett: There. That suits you. It also makes a bow tie. I'll put one with your things.
-> No.
    Garrett: A bow tie, then?
    -> Yes.
        <<command "costume.wear" "scoutbowtie">>
        Garrett: Very smart. The bow is with your things, in case you change your mind.
    -> No.
        Garrett: All right. I'll put them both with your things, in case you change your mind.
<<command "world.set_flag" "intro_first_questions_done" true>>
<<jump creator_intro__invite>>
```

A player who leaves the talk early must be asked again, with no second copy of the items: check that `give_item` of a costume that is owned changes nothing. If it adds one, give them in the branches in place of the top.
Correct the comment at the top of the node ("The bow is Scout's either way").

**Test:** `the_creator_answers_each_confirm.rs`. `answer_the_first_questions` asserts two questions: after "No." to the bow it is three. Give it a third answer. Cases: bow yes; bow no and tie yes (look `player_robot_v3_bow_tie`);
both no (no look). In each case the bag has both items. Step 6 of [the desk plan](alice-and-garrett-at-the-desk.md) changes the order of the first question in the same assertion: do them together.

**Steps 1 and 2 are the small part. They do not need the rest.**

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
