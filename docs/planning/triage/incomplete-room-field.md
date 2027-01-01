# Save all rooms can discard an unnamed field value

**P1 · Static review at `f2b3c809fe`** (2027-01-01)

Change one existing room field. Type a value for a new field and leave its name blank. Leave the room and select **Save all rooms**. A successful save of the first field removes the unsaved value from the shelf.

## Cause

`save` stops when the name is empty. `enter` bypasses that check when it builds the request. `changed_fields` omits the unnamed value. The existing edit makes the operation list nonempty, so `next_room` sends it. `answered` removes the entire draft on success. With only the unnamed value, the batch skips the room without a reason.

## Correction and check

Use the same decision for a single save and a batch. Keep the incomplete room on the shelf and tell the author which field needs a name. Check that a return to the room restores both edits and that other valid rooms can save.

**Owner** — [room editor](../engine/in-game-authoring.md)

**Trigger to promote** — Before the next change to multi-room saves.

## Evidence from the repository root

```bash
rg -n 'new_room_field|fn (enter|save|changed_fields|request|next_room|answered)|shelf.remove' crates/ambition_dev_ui/src/room_editor{.rs,/rooms.rs}
```
