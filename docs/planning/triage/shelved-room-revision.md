# Save all rooms can overwrite a newer field value

**P1** — several authors write maps at the same time, so this can lose work today.

Change a room field in A. Go to B. Let a second editor save a different value for the same field in A. Select **Save all rooms** in B. The writer can replace the second edit without a conflict message.

## Cause

`RoomEditor::enter` stores a request with the operations for A. `request` does not store the source revision. `submit` adds the revision only for the current room. A `set_room` operation alone goes directly to apply. The writer calls `_check_source` only with the supplied value. An empty value disables the comparison. The check for changes during the write starts too late to detect the other edit.

## Correction and check

Keep the source state with the draft. On a conflict, keep both the file and the draft and identify the room. Check the sequence above and also save two independent edits in the same world. The first write of the batch can change the revision of the whole world. Account for that change.

**Owner** — [room editor](../engine/in-game-room-editing.md)

**Queue** — none. The agent of the in-game map editor takes it.

## Evidence from the repository root

```bash
rg -n 'fn (enter|submit|request|next_room|prepared)|body\["source"\]' crates/ambition_dev_ui/src/room_editor{.rs,/{rooms,review}.rs}
rg -n 'def (editor_revision|_check_source|fast_apply)|_check_source\(room|set_room_field' tools/ambition_ldtk_tools/ambition_ldtk_tools/dressing.py
```
