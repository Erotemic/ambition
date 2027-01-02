---
status: current
last_verified: 2026-12-22
related_docs:
  - docs/systems/worn-gear.md
  - docs/planning/game/character-generations.md
---

# Costumes

A costume changes only how a character looks. Scout has four: a bow, a bow
tie, a pirate costume and a ninja costume. A player wears one costume at a time, and
puts it on or takes it off in the Costume box of the Equipment page.

Use a costume when the clothes are drawn for one character. Use
[worn gear](worn-gear.md) when one object goes on the anchor of many bodies.

## The parts

- **The item.** A row of `items.ron` with the category `Costume`. Its `looks`
  give each character that can wear it a look: a character id, then the id of
  a catalog row.
- **The look.** A catalog row with `form_of` and `generation`, so it is a skin:
  art only. The body, the moves and the hurtboxes stay the character's.
- **The record.** `ParticipantCostumes`
  (`ambition_platformer2d_items::costumes`) keeps the costume of each seat, by
  item id. It is rollback state and the save section `items.costumes`. The
  look on the body (`WornSkin`) follows it each tick, so a respawn or a load
  keeps the costume. A skin that is no costume's look is left alone.
- **The art.** `player_robot_v3_costumes.py` in the sprite renderer puts the
  costume's parts on Scout's own rig and paints the shell. The parts are groups
  of `player-robot-v3-costumes.svg`, one for each view. The three-quarter side
  view is the canon view of Scout: draw a piece there first.

## Dialogue

- `costume.wear <item>` and `costume.take_off` dress the players in the room.
  `costume.wear` does not ask the bag; give the item in the same conversation.
- `costume.worn <item>` is true while a player wears it.
- Garrett's first questions set one of `scout_is_boy`, `scout_is_girl` and
  `scout_is_robot`. Use them for a small change of a line. Write Scout as
  "they" in all other lines.

## Dyes

- `data/dyes.ron` lists the colours. A costume in `items.ron` names its first
  colour (`dye`) and the tracks that take a colour (`dyed_parts`). A costume with
  no `dye` cannot be dyed.
- Draw a dyed part in white and light greys. The game multiplies the colour.
- `ParticipantCostumes` keeps one dye for each seat and costume item. `PartDye`
  on the body gives the colour to the named tracks only.
- `costume.dye_for <costume> <dye> <who>` dyes for one player. `costume.dye`
  dyes for all the players in the room. `costume.dyed` is the condition.
- `dyed_icon` in `items.ron` names the menu picture of each colour. `{dye}` stands for the
  dye. The colours of these pictures are in `DYES` of `item_icons.py` in the sprite
  renderer: give a new dye to both, then publish `item_props`.
- A conversation does not show the costume of a player, so its portrait has no colour.

Rules for the bow and the bow tie (Jon, 2026-12-29):

- Garrett gives Scout both for each answer. The answers decide only what Scout
  wears. "You get both each time."
- The bow tie comes out in the same colour as the bow. Almost nothing depends
  on the answer to "boy or girl".
- The dye press in the workshop is free.

## To add a costume

1. Add its groups to the SVG, with a new `data-costume` name, and a row to
   `COSTUMES`. Publish the look with `scripts/regen/sprites.sh --target <look>`.
2. Add the look as a file in `data/characters/` (with its line in `pack.ron`) and the item to `items.ron`.
3. Add the item to the `costumes` group of `inventory_grid.ron`.

## Boxes of the Equipment page

The Costume box is a group of `inventory_grid.ron` (`groups`). A cell that
names a group opens a page of its items, with the way back first. The box shows
what is on. The projectiles, stances, blinks, dashes, powers and weapons are boxes too. Another set of items can
be a group with no change of code.
