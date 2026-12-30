# Notes: point at something in the game and say what is wrong

**Status:** Plan. Read from the source on 2026-12-29. Nothing was built or run.
**Queue:** [engine and release](../queues/engine-and-release.md), item 14. It extends [the room editor](in-game-room-editing.md) (Shift+F11).

Jon, 2026-12-29:

> We need to work on the in-game authoring tools. I need a way to annotate something about an object. Probably need an easy way to send something straight to maratown.
> I would also like to click on something and mark something visually wrong with an area for an agent to correct.

## What exists

- Shift+F11 already names what is under the pointer, selects it and lists its owner (`survey`, `point`, `room_editor.rs`). It cannot take a remark.
- The editor server saves reviews of assets (`reviews.py`, `/api/asset-reviews`), with a score for each published version. A remark about one place in one room is a different record.
- `frame_step.rs` already saves a picture of the window.

## The tool

**N** (keyboard) or a new **Note** button in the room editor. A second way in: hold N in play, with the editor closed. The game pauses, the note opens at the pointer, and play goes on when it closes. A note must cost less than ten seconds.

1. **Pick.** Click a thing: it gets an outline and its name. Or drag a rectangle: it is a note about an area, with each thing in it listed. Tab steps through what lies under the pointer, as now.
2. **Say.** One text box has the focus. Enter saves, Shift+Enter makes a new line, Esc drops it.
3. **Tag (optional).** Buttons, each with a number key: `1` looks wrong, `2` in the wrong place, `3` wrong size, `4` drawn in front or behind, `5` moves wrong, `6` wrong words, `7` idea, `8` **Mara Town**.

A saved note shows a small numbered pin in the room while the editor is open. Click a pin to read, change or close it.

### What the note keeps

The agent must be able to find the thing with no question to Jon. The game fills in all but the words:

| Field | Content |
|---|---|
| `id`, `at`, `commit`, `map_pin` | the time, the commit of the build, and the pin of the map repository |
| `room`, `rect` or `point` | room pixels |
| `things` | for each: kind, id, name, character or prop kind, art file, owner and edit route (`/api/room-owners` has them), depth, and the row and frame that it shows |
| `player` | place, character, and what it does |
| `camera`, `quality`, `clock`, `flags` | to make the same view again: `--start-room`, zoom, tier, hour, weather |
| `tag`, `text`, `state` | `open`, `fixed` with a commit, or `declined` with a reason |
| `pictures` | the window as it is, and the same with the outline |

### Where notes live

- One YAML file for each note, in `docs/planning/notes/` : small, checked in, and good to search. Name: `<date>-<room>-<n>.yaml`.
- **Pictures are not checked in.** They go to `untracked/notes/` with the note's id. A note without its picture must still be clear, so the fields above come first.
- The server writes it (`POST /api/notes`), as it writes a review: the game itself writes nothing. With no server, the game writes the same file with a log line that names it.
- New command: `python3 scripts/notes.py list|show|close`. `list` groups the open notes by room. `show` prints the note with the commands that open that room at that view.
- An agent that starts a room's work reads its open notes. The queue has **one** row for all notes, not one row for each. An agent closes a note with the commit that fixes it. Jon does not have to confirm.

## Send to Mara Town

[Mara Town](../game/unfinished-dimension.md#mara-town) is the home of what is too generic for a real place. The tag has two forms:

- **A prop, a card or a resident with no story:** the button **Send to Mara Town** asks "Move it, or copy it?" Move is the default. It is one group of `dress` operations: remove from this room, add to `mara_town` at the first free
  place of its row (a new mark `mara_arrivals`, 48 px apart). One Undo takes it back in both rooms. It is refused, with the names, when a script, a scene, a schedule or a door uses the id. Then it becomes a note.
- **A line, a name or an idea:** always a note with the tag `mara_town`. In a conversation, N takes the line on the screen, its speaker and its node. An agent moves the words, gives the old speaker a better line, and follows the town's rules.

## Steps

1. The record, `scripts/notes.py`, and `POST /api/notes`, with a test that writes and reads one note.
2. Pick a thing, write, save, pins. This is already of use: stop here if needed.
3. Areas, pictures, and N in play and in a conversation.
4. Send to Mara Town.
5. The same **Note** button on the pages of the asset inspector, for the art itself. A review with a score stays what it is.

Traps:

- Keep the editor out of the simulation: no rollback state, and the player is held while a note is open. In a hosted game the pause is refused: take the picture first and let the world go on.
- N must not write an "n" in the text box, or fire while a text field has the focus.
- The name of the art file can be private to the build. Write the source path that `room_owners` gives.
- An id that a generator makes can change. Keep the place and the kind too.

**Done when** Jon can mark three wrong things in a room in a minute, and an agent on another machine can open each one from its note alone.
