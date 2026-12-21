---
status: current
last_verified: 2026-12-19
---

# Editing a room in the game

Dress and lay out a room where it looks right: in the running game, with its
art, parallax, backdrop and draw order. Every edit is a `dress` operation, the
same one agents send, written to the object's owner (the world, the overrides
its generator keeps, or a card's Scene Composer recipe).

## Start

```bash
python3 scripts/asset_inspector.py serve          # the editor server (port 8767)
AMBITION_WORLD_AUTO_APPLY=1 ./run_game.sh hot -- --start-room intro_hobford
```

In the game press **Shift+F11** (or start it with `AMBITION_ROOM_EDITOR=1`).
The player is held while the editor is open.

## Look

- Hover names what is under the pointer; Tab steps through everything there.
- Right-drag pans the camera, the wheel zooms, Home follows the player again.
- The panel lists every object (filter with Find) and hides depth bands: far
  cards, cards behind the play plane, props and placements, cards in front.
- The panel shows the pointer's room coordinates.

## Change

| Do | How |
|---|---|
| Move | Drag it, or arrows (Shift: 16 px). A prop rests on the floor when "Props rest on the floor" is on. A side exit moves with its pair in the next room, along the seam only (`move_exit`); validation warns when a pair no longer meets. A building takes its doors with it: each Door zone inside the moved prop moves by what the prop moved. |
| Nearer / deeper (cards) | PgUp / PgDn, or the panel's buttons. |
| Remove | Delete, or the panel's Remove. A card is hidden in this room only ("Hide here"; its row's `exclude_ids`): its recipe dresses other rooms. "Remove from recipe" takes it out of all of them. |
| Edit fields | Select the object. Edit the LDtk fields. Select **Save** or press Ctrl+S. |
| Add | "Add a prop, character, card or mark": pick one, click where its feet go. A new prop or character gets the usual size of its kind in the world. A mark is a named place on the floor that a resident's routine sends them to (`"@name"` in `npc_lives.ron`). |
| Paint collision | "Paint collision": pick a value (Erase for none), drag a rectangle. |
| Duplicate | Ctrl+D or Duplicate: a copy a little to the right. |
| Room fields | Open **Room fields**. Change a value or add a field. Select **Save**. |
| Undo | Ctrl+Z or Undo last edit: the room's last revision. |

**Unsaved changes** means that an edit needs a write. **Save** sends
the room fields and entity fields together. Moves, paint and Scene
Composer edits start a write when you finish the operation. Wait for
**Saving** to change to **Saved**. The game then reloads the world.

If a write fails, correct the field or the cause of the error and select
**Save** again. **Discard** drops the local edit. It does not undo an
edit that is already in the source. If you close with a draft, select
**Cancel** to continue work on that draft.
Without the editor server the game runs `scripts/regen/dress.sh` (slower).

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

Cards use room coordinates in `<world>.scenery.json`. Moving a floor
or entity in LDtk or painting collision in the game leaves the saved
cards in place. Compare the fit before and after a layout change.

```sh
scripts/regen/scenery.sh check --room intro_hobford_lane
scripts/regen/scenery.sh plan --room intro_hobford_lane
```

Replace the room name with a room that has a scenery recipe. A difference
can predate your edit. Review the proposed cards, backdrop and prop
removals before you apply a fit. A recipe edit can affect several rooms.
See the [editor plan](../planning/engine/in-game-room-editing.md).

## Check

- `git -C game/ambition_map_assets diff --stat` names the files an edit wrote.
- A generator room keeps the edit through `level regenerate` (it is an
  override); `level ownership status` still reads it as generated.
