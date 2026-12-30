# Notes: point at something in the game and say what is wrong

The room editor and the asset inspector share a note store (`71b05e713b`).
The desktop editor can take notes during play (`52abcc8589`).
See [engine and release](../queues/engine-and-release.md), item 14.

## Mark a location

Press **N** during play or a conversation. The editor opens a note at
the pointer. A local game pauses until the note closes. In a session with
remote players, the game continues.

In the room editor (Shift+F11), use Tab to select a thing under the pointer
and press **N**. Or select **Note** and click a thing or drag over an area.
The editor lists the things in the area.

Enter a tag number before you type, or select a tag with the pointer.
- **Say.** One text box has the focus. Enter saves, Shift+Enter makes a new line, Esc drops it.
- **Tag (optional).** Buttons, each with a number key: `1` looks wrong, `2` in the wrong place, `3` wrong size, `4` drawn in front or behind, `5` moves wrong, `6` wrong words, `7` idea, `8` **Mara Town**.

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

For a single prop, scenery card or resident, select **8** and **Send to
Mara Town**. Select Move or Copy. The first free place on the street starts
at the `mara_arrivals` mark. The interval is 48 px. Use Undo in the source
room to undo both edits (`51604e6eee`,
`test_one_undo_returns_an_arrival_to_its_room`).

If the move fails, the editor saves the reason in a note. For example,
a resident can have a schedule or a conversation. A shared scenery recipe
can put a card in several rooms. Inspect these references before you move
anything by hand. A line or idea always stays in a note. Follow the
[town rules](../game/unfinished-dimension.md#mara-town) for the new text.

## Checks

The Medium perspective build recorded the mine sign, its idle frame,
the view and a second picture with the outline. The test server received
the tag and text. `test_notes.py` covers the store and the HTTP API.
An unstamped development build uses the writer's checkout revision.
Pictures stay local. The capture command reconstructs the room and camera
from the note. It cannot reproduce transient motion or a live conversation.
