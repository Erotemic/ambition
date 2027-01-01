---
status: current
last_verified: 2026-12-31
---

# Editing a room in the game

Dress and lay out a room where it looks right: in the running game, with its
art, parallax, backdrop and draw order. Every edit is a `dress` operation, the
same one agents send, written to the object's owner (the world, the overrides
its generator keeps, or a card's Scene Composer recipe).

## Start

```bash
./run_game.sh hot -- --start-room intro_hobford
```

In the game press **F11** (or start it with `AMBITION_ROOM_EDITOR=1`).
The game starts the editor server when none answers on port 8767, and stops it
at the end. Its log is `.agent/editor_server.log`. To keep one server for
several games, run `python3 scripts/asset_inspector.py serve`.
The player is held while the editor is open. Press F11 again to play on: what
is not saved stays on the screen. Collision and platforms change only when you
save. If you leave the room, its edits wait there, and the panel names each room
that has some. They are lost when the game ends.

## Look

- Hover names what is under the pointer; Tab steps through everything there.
- Right-drag pans the camera, the wheel zooms, Home follows the player again.
  Middle-drag turns the view and a double middle click puts it straight. The
  pointer finds what you see in a turned view too, also outside the room.
- Click a resident where they stand now. A line goes from there to their place in the
  map, which is the place that a drag moves.
- Select a row of the list to bring that object into view. **F** looks at what
  is selected.
- The panel lists every object (filter with Find) and hides depth bands: far
  cards, cards behind the play plane, props and placements, cards in front.
- The panel shows the pointer's room coordinates.

## Arrange, look, then save

A move, a change of depth and a removal are a **draft**. The game shows them at
once, and no file changes. The panel says how many things are not saved.

1. Select. A click takes one object. **Shift+click** takes one more, or one
   less. **Shift+drag** takes all the scenery and props inside a box.
   **Alt+Shift+drag**, or **Take the ground in the box too**, also takes the painted cells of each
   layer, and the doors, zones and lights in the box. Then you can move, copy or remove that part of
   the room. The box cuts a ledge that goes on past it. Type in
   **Find**, then use **Select all that Find shows**.
2. Drag one of them, or use the arrows. All that is selected moves by the same
   distance in the room. A far card thus moves less on the screen.
   When you open a room or save it, the panel reads the ground again. A drag of a prop
   waits for that, and the panel says so.
3. Judge it. Pan and zoom. Press Esc to take the outlines away. Hold **B** to
   see the room as saved.
4. **Ctrl+Z** takes back one step and **Ctrl+Y** does it again.
5. **Save** (Ctrl+S) writes all of it as one edit, and one Undo takes that
   back. **Discard** puts everything back.

**Ctrl+D** copies all that is selected and selects the copies. Residents,
pots, pickups, shrines and most other LDtk entities can be moved, copied and
removed in the draft. A copy does not keep the `id`. A door, a moving platform, its path and
the player start have no copy. The save refuses to remove an object that another
object names. Residents, pots, pickups and shrines show their new place at once.
A portal and other objects without a live picture show a box.
A charging station is a picture and a `ShrineSpawn`: they move together.
A new resident, a copy of one and painted ground show as the game draws them.
New lights and sounds light and sound at once, and their fields can be changed
before the save. Ground that you erase keeps its picture until the save.

## Change

| Do | How |
|---|---|
| Move | Drag what is selected, or arrows (Shift: 16 px). A prop that stands on a floor stays on it ("Standing props stay on the floor"). A prop in the air stays at its height. A shelf takes the painted ground inside it along, on the grid ("Take its ground along"). **Select what stands on it** adds the plants, the residents, the house and its door that stand there. You can press it after the move too: they come to the shelf. A side exit moves with its pair in the next room, along the seam only (`move_exit`); validation warns when a pair no longer meets. A building takes its doors with it: each Door zone inside the moved prop moves by what the prop moved. |
| Change the words | Select the sign, or words that are on no sign, and write in **Text**. The screen shows them as you type. Empty the box to remove them. A sign takes its words along when you move, copy or remove it. **Write on it** adds words to a prop that has none. |
| Nearer / deeper (cards) | PgUp / PgDn, or the panel's buttons. |
| Remove | Delete, or the panel's Remove. Delete again puts it back until you save. A card is hidden in this room only ("Hide here"; its row's `exclude_ids`): its recipe dresses other rooms. "Remove from recipe" takes it out of all of them. |
| Edit fields | Select the object. Edit the LDtk fields. Select **Save** or press Ctrl+S. |
| Change a platform's route | Open **Platforms**. Drag a cross of the route, or the end of a sweep or a lift (16 px; Alt: 1 px). Routes that have a point at the same place, as the trays of one track, change together; hold Shift for one route only. **Ctrl+click** on the line of a `KinematicPath` adds a point there, and on a cross takes it out. This is written at once, and **Undo last edit** takes it back. |
| Add | "Add a prop, character, card or mark": pick one, click where its feet go, and click again for the next one. Escape ends. Props, characters and cards wait for **Save**, so you can move, copy and undo them first. A new prop or character gets the usual size of its kind in the world, and the first of its kind the size of its picture. A card belongs to this room alone (`own_cards` of its row), stands where you put it, and takes the haze of the nearest card in depth. A mark is a named place on the floor that a routine sends a resident to. |
| Paint a grid | Open **Source layers and paint**. Select the level and grid. Choose a value or **Erase**. Select **Drag a rectangle to paint**. Drag in the room. The brush stays active. Ctrl+Z takes back a stroke. The strokes wait for **Save**, and a body stands on them after it. Press Escape to put the brush down. |
| Duplicate | Ctrl+D or Duplicate: copies a little to the right, in the draft. A copy of a card belongs to this room alone. |
| Room fields | Open **Room fields**. Change a value or add a field. Select **Save**. |
| Undo | Ctrl+Z or Undo last edit: the room's last revision. |

**Save** sends the draft, the room fields and the entity fields together. **Save all rooms**
saves what you left in other rooms too; a room whose save moves other scenery stays, and the
panel names it. A save that would move other scenery asks for a review first. **Cancel** there keeps the draft. You can
pan and zoom during the review. Wait for
**Saving** to change to **Saved**. The game then reloads the world.

A save says what it hides or leaves in the air: a door or a resident that art in
front now covers when a player goes past, and a body with no floor under it.
The review shows the same.

If a write fails, correct the field or the cause of the error and select
**Save** again. **Discard** drops the local edit. It does not undo an
edit that is already in the source.
If another program saved the map, **Save** is refused once. The panel reads the
map again and the room shows it, with your changes on it. Select **Save** again.
Without the editor server the game runs `scripts/regen/dress.sh` (slower).

The brush stops at the edge of the selected grid. Layers with an offset
are read-only. Use the editor server to read layer definitions and cells.
The panel shows the value under the pointer. The brush shows the cells of the
layer in the colour of each value. **Show the cells with every tool** keeps
them on the screen.

Open **Playtest** in one local room. Select **Set checkpoint**, close
the panel and play. Open the panel again and select **Retry tick**, at the top.
Enable the snapshot option to keep up to 12 points at intervals of
30 simulation ticks. **Rewind** takes the latest point. A change of room
or an incompatible reload clears the points. These controls restore
the room, the clock, the encounters and the story in memory, as a rewind does.
They cannot reverse a file that was written or an effect outside the game.

Use the same panel to advance the day clock, toggle slow motion, inspect
combat or save a trace. A clock change affects the saved game. See
[developer controls](../systems/developer-hotkeys.md) for session limits.

## Conditions

`present_when`, `wakes_when`, `prompt_when`, `gated_by` and `requires` hold a condition line. The
panel shows a row for each question: **not**, the question, and what it asks
about. It lists the flags that the content names as you type, and warns of a name that the
content does not have. The game answers each question while you look, so you see
why a resident is not there or a gate is shut. `present_when` and `wakes_when` know
only `world.flag_set` and `party.has`. A line in `gated_by` or `requires` joins its questions with
`and` or with `or`, not with both.

## Rooms that are made from a template

A room of Hylbert's hotel or of the shifting wing is a copy of a room of the map. The editor opens
that template, and the panel names the address that you are at. It says whether
other rooms are made from it too. A save changes each copy of the template: each corridor, or each guest room of one sort.
Girdle's apartment and the rooms of the known numbers (`RESIDENTS` in
`hotel/source.rs`) have a template each, so an edit there is of that room alone.

The hotel chooses furniture, guests and luggage for each room number. **Scene** shows
what this room has, and **All LDtk entities** shows each choice. The hotel also
writes the room numbers on the signs, and says where the doors go. A source
without a template (`sky/`) has nothing to edit here.

## Select the source objects

Use **Scene** for the game view. **All LDtk entities** shows source boxes,
including labels and things without a picture. Select a box to see its
layer, pivot and size. **Scene** also has the shrines, switches, chests,
portals, platforms and lock walls. Move a door or an exit in **Scene**.
Change **W** or **H** on a supported object and select **Save**.

- **Platforms** shows each moving platform, its route and the box at each
  end. A move of a platform takes its path, its riders and its picture along.
  The picture of a linked platform moves when you save. Drag the top
  of a new one-way ledge in either direction. The first point sets its height.
- **Lighting** lets you place a light. Select its box to change its radius,
  intensity and color. The ring shows its reach: drag it. The High quality profile and
  above draw the light of each lamp. Medium draws only the light around the player.
- **Atmosphere** previews the darkness and ambient tint of the room.
  Save those fields to keep them. Each row says whether the value is of this
  room or comes from the theme. Weather controls preview the sky in rooms
  that use weather. Weather and particle opacity reset on exit.
  **Scenery haze** changes the scale of distance fog in a bound room.
  Select **Save** to review the refit before you write the changes.
- **Soundscape** lets you select a loop or enter its bank ID. Select
  **Place a sound source**, then click in the room. The first placement
  adds the SoundSource definition to the world if necessary. Select the
  box to change the cue, gain or the full and silent radii, or drag a ring. Select
  **Listen at the pointer** to audition the room sources. Clear it to
  listen at the followed body again. The sound bank must contain the loop.
- **NPCs and marks** shows residents and their named stops.
- **Encounters** lets you place an enemy or a trigger. Select it to set
  its fields.

**Scenery sources** shows the recipe and number of rooms that use it.
Hover over the count to see their names.

## Follow an exit

**Exits** lists each exit of the room when nothing is selected. An exit with a
defect is first: it leads to no room or zone, or its two sides do not meet on
the map.

Select an exit to see the room and the zone that it leads to, and where the way
back comes out. A deliberate one-way link says so and is not a defect.

- **Show both rooms** draws the ground of the next room in lines, beside this
  room. Solid ground is blue and ledges are pink. Drag the exit to move the seam
  in the two rooms. The view goes past the sides of the room. Home returns it.
- **Go through** sends the player to the other side and selects the exit there.
  Press it again to come back. Edits that are not saved wait in their room. It
  opens locked doors, so use the keys to test a lock.

## Look at a pose

Open **Poses** and set **Hold … on a picture**. It holds the resident that is
selected, or else the player. The game waits and the view goes near the body.

- Choose a clip and step through its frames, or set **Play** and a speed.
- **into** plays a second clip after the first, so you see the change of action.
- **Turn round** shows the other side of the body.
- Orange circles are the joints of the body rig, and pink crosses are its
  attachments. Green crosses are the points that the art publishes: hands, feet,
  head, eye, seat and saddle. Point at a name to see its way over the clip.

This tool looks only. Change a clip in the sprite renderer. A boss with a sheet
of its own is not held.

## Tune a character

Select a resident or an enemy and press **Values** under **NPC routines ·
Dialogue · Encounter waves · Values**, or type the ID of a character. **Player
values** opens the movement of the player (`platformer_defaults.ron`).

- The panel has each number and switch of the file, and the rooms and encounters
  that use the character. A change is for all of them.
- The room shows one run and jump with the values of now (blue) and with the draft
  (yellow). Both use the movement code of the game, the same input and the ground
  of the room. The table compares speed, height, length and time.
- **was** puts one value back. Save writes the file and Undo puts it back. Enable
  F12 to load it into the game.

A value that the file does not state is not in the list. Add it with **Open the
file**. Only a body that walks and jumps has a comparison. A change of damage or
health shows as a number.

## Frame the camera

Turn on **Camera** in the panel. The pointer then finds only the camera zones (blue) and the **stand-in**, a cross that is a player.

- Drag the cross through the room. The white rectangle is what a player there sees, by the game's own rule. **V** looks through it.
- Drag a zone by its edge. Drag a handle of the selected zone to resize it. The grid is 16 px; hold Alt for 1 px.
- Or pan and zoom to a view that looks right, select a zone, and press a button: **Use this zoom**, **Hold this view** (the camera stands still),
  **Follow, framed like this** (the player at the cross is where they are on the screen), **Keep the view inside this**.
- **New zone** makes one round the middle of the screen.

The rectangle shows a change at once. Nothing is written before **Save**, and one Undo takes a save back. A button is off when the map does not define its fields.

## Leave a note

Press **N** during play or a conversation to write a note about the thing under
the pointer. A local game waits until the note closes. A session with remote
players goes on. In the room editor, select a thing with Tab and press **N**, or
select **Note** and click a thing or drag over an area.

- Enter saves, Shift+Enter makes a new line, and Esc drops the note.
- Before you type, press a number for a tag: `1` looks wrong, `2` in the wrong
  place, `3` wrong size, `4` drawn in front or behind, `5` moves wrong, `6` wrong
  words, `7` idea, `8` Mara Town.
- A pin shows each saved note while the editor is open. Click it to read, change
  or close the note.

The game adds the build, the room, the things with their files, the player, the
camera, the hour and the story flags. Each note is one YAML file in
`docs/planning/notes/`. Its pictures stay in `untracked/notes/` and are not
checked in, so the words and the fields must be clear without them.

```sh
python3 scripts/notes.py list          # open notes, by room
python3 scripts/notes.py show <id>     # one note, and how to open that view
python3 scripts/notes.py close --help
```

Read the open notes of a room before you change it. Close a note with the commit
that fixes it, or decline it with a reason.

**Send to Mara Town** (tag 8) moves or copies one prop, card or resident to the
first free place of the town's street. One Undo in the source room takes both
edits back. If the thing has a schedule, a conversation or a shared recipe, the
editor writes a note with the reason. Look at those references before you move it
by hand.

## Try the editor without a window

`capture_scene` can open the editor, use its mouse and keys, and take a picture
of the result. `scripts/dev/editor_trial.sh` runs it on a copy of the maps, so
a trial writes no source file.

```bash
cargo build -p ambition_app_tools --features capture --bin capture_scene
scripts/dev/editor_trial.sh /tmp/trial $PWD/target/debug/capture_scene \
  intro_high_meadow player /tmp/editor.png 1600x900 --include-ui \
  --press 'key:f11,until:Saved,click:Platforms,wait:20'
```

A step names a text of the panel (`click:Platforms`), a place in the room
(`pull:@440x1225>@472x1193`) or a pixel. `/tmp/editor.panel.txt` holds the text
of the panel. A place must be on the screen: pan or zoom first. Remove the copy
to start again from the checkout. See `capture_scene --help`.

## From an agent

The same operations, without the game:

```bash
env PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools room edit \
  --level intro_hobford --dry-run --ops '{"op":"move_prop","kind":"well","dx":32}'
env PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools room view \
  --level intro_salt_run --rect 3980 0 640 480     # a text picture of a region
python3 scripts/dev/room_tour.py --launch intro_hobford   # photographs as played
```

## Check scenery after a layout edit

Select **Review scenery** to compare the saved room with its current recipe.
A save with a paint stroke, a ledge or a shelf asks nothing when it moves no other scenery.
If it does, the panel shows **Scenery that this edit changes** first.
**Scenery that was out of date before** is the difference between the saved
cards and a new fit on the original layout.

Check the affected rooms and files. Select **Save with the scenery**,
**Save and leave the scenery** when available, or **Cancel**. The second
leaves all the cards in place. Use **Refresh preview** after an external edit.
**Reload saved world** requests another load without another write.
If a save stops between files, the editor uses the room history on reopen
to restore the previous revision. It refuses to replace an external change.

Compare the fit before and after a layout change.

```sh
scripts/regen/scenery.sh check --room intro_high_meadow
scripts/regen/scenery.sh plan --room intro_high_meadow
```

Replace the room name with a room that has a scenery recipe. A difference
can predate your edit. Review the proposed cards, backdrop and prop
removals before you apply a fit. A recipe edit can affect several rooms.
See the [editor plan](../planning/engine/in-game-room-editing.md).

## Check

- **A Save of a room writes one repository, `game/ambition_map_assets`**: the world, its cards and the room's row in
  `ambition_content/room_scenery.json`. One commit there has the whole edit, and `git restore .` there discards all of it.
  `git -C game/ambition_map_assets diff --stat` names the files.
- Three other things are files of the engine's repository, each with its own button: **Remove from recipe** (a recipe dresses
  many rooms), the base and depth of a sky, and what the content panels edit (conversations, routines, encounters).
- A generator room keeps the edit through `level regenerate` (it is an
  override); `level ownership status` still reads it as generated.

## Edit a schedule, a conversation or a wave

Open **NPC routines · Dialogue · Encounter waves**. Select an NPC or an
encounter trigger to see its links. You can also enter a character ID,
a Yarn node title or an encounter ID. Choose the applicable button.

- **Routine** shows local roles, the marks in the current room, integer
  schedule hours and authored hour facts. Blue lines connect the selected
  resident to marks in this room. They show destinations. The simulation
  chooses the route. Check the list of residents that use the same schedule.
  The panel says which room has each place. A stop that no room has is red.
- **What they do now** is in the panel of a selected resident: the step of
  their schedule, where they go, and why a plan stopped. Select **Keep the way
  they walk** and **Advance one hour**, press F11 and play. Press F11 again: the
  orange line is the way that they walked, and the list has each step with its time.
- **Dialogue** shows the lines and choices in source order. **Follow**
  opens a jump target. Save or discard a draft before you follow a link.
  Edit commands, tags and substitutions in the Yarn source.
- **Open the Yarn file** (or **Open the file**) opens the source at this place in
  VS Code, or in the program that your system has for it. Set
  `AMBITION_TEXT_EDITOR` to a command for another program. What you save there
  is shown in the panel again.
  **Read it in the game** shows the conversation in the game's box. You
  answer each condition, so you can read each branch. Commands are named and
  do not run, and the story does not change. Change the words in the bar
  under the box. **Back to the editor** keeps them, not saved.
- **Waves** shows each wave and its mobs. A box in the room shows where a mob
  appears, in the color of its wave, with one line over it for each wave.
  Drag the box, or select **Look** to bring it into view. Change the name of
  a wave, who a mob is, and the delay in seconds. **Copy** and **Remove** work
  on a wave or a mob and write at once. Comments in the file go with their
  row. Use the LDtk enemy markers for an encounter without a wave file.

These controls edit the Ambition pack. Check the source path above the
fields. **Save** writes the content and any pending room fields in one
room revision. **Undo last edit** restores the files. Enable reload with
F12 to take content changes. A save alone does not confirm a reload.

## Move objects with a ledge

Select **Platforms** and click a one-way ledge. Open **Move with the
platform**. **Take what stands on it or holds it** selects the props that touch
the ledge, such as a stall whose canopy it is. Check other props and cards to
include: what touches the ledge is first, then what is near. Drag the ledge or use Shift and an arrow
key for 16 pixels. The blue-green boxes show the group.

Review the fit before you save. For a selected card, the room stores
only the offset that remains after the fit. A drag of a repeated card
changes that copy in that room. Other rooms can use the same recipe.
Undo once to restore the group.
