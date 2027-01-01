# A refresh from the panel file can send a false exit

**P2 · Static review at `f2b3c809fe`** (2027-01-01)

Open a panel from `panels.ron` through `OpenPanelPort`. Move the cursor to the second row. Send the same panel id again with an empty list of rows. The cursor returns to the start. The script receives `left` and the game records an end even though the player stayed at the panel.

## Cause

The port specifies that the same name keeps the cursor and that an empty list selects the file. `open_given` returns through `open_panel` for an empty list before it checks the current name. `seat_at_panel` closes the existing panel and installs a new one. The path for explicit rows updates the open panel in place.

## Correction and check

Resolve the source of the rows first. For a refresh of the same panel through the port, keep the seat, cursor and last choice. Check a refresh from explicit rows back to the file. Only an actual exit or a switch to another panel should send `left`.

**Owner** — [Panels](../engine/declared-panels-and-looks.md)

**Trigger to promote** — When a script refreshes an open panel with rows from the file.

## Evidence from the repository root

```bash
rg -n 'same name|no `rows`|cursor stays' crates/ambition_world_port/src/panel.rs
rg -n 'fn (open_given|open_panel|seat_at_panel|close_panel)|given.rows.is_empty|tell\(world, body, &open.panel' crates/ambition_platformer2d_runtime/src/panels.rs
```
