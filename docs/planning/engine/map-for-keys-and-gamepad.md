# A map that is good without a mouse

**Status:** OPEN. (Jon, 2026-12-29.) Read from source; nothing was run.

> Selecting map spots to fast travel should be much easier with keyboard only (no mouse) or with gamepad. We need a redesign of the map interface.

**The present rules:** [input and UI, Map](../../systems/input-control-and-ui.md#map). **Code:** `MapBrowser` in `crates/ambition_menu/src/map/browser.rs` (engine), `game/ambition_app/src/menu/map_page.rs` and `map_page/presentation.rs` (Ambition), used by the Grid and the Cube.

## Why it is bad

**When the right room is already selected, travel takes 11 presses** (counted in the source, 95%): Confirm opens the room's own page. Up goes to the row of tools. Then **eight** times Right, past Back, −, Fit, +, and the four arrows, to *Fast travel* at the end. Then Confirm.

- The tools in that row are for a mouse. For a stick they are only in the way.
- You reach the row only when no room is over the selected one, and Down leaves it.
- Rooms that lie over one another, or outside the picture, need *Prev* and *Next*, in the same row.
- The stick is read as four buttons. `MenuControlFrame` has an `analog` value, and the map does not use it.
- To another dimension: Back, Back, find the card, Confirm, find the group, Confirm, find the room, and then the 11.

## The design

**Point at a place, press once to choose it, press again to go.**

```
 ┌ MAP · Fantasy ─────────────────────────────── Day 4, 14:20 ┐
 │ ┌ Places ────────┐                                         │
 │ │ RECENT         │        [ ]──[ ]                         │
 │ │ > Hobford inn  │         │  ╔═══╗                        │
 │ │   Central Hub  │   [ ]──[ ]─║ ◎ ║──[ ]                   │
 │ │ HOBFORD        │            ╚═╤═╝                        │
 │ │   The Narrows  │       ┌──────┴─────────┐                │
 │ │   Mill Race    │       │ The Smithy     │                │
 │ │ THE WOODS      │       │ > Travel here  │                │
 │ │   ...          │       │   Look inside  │                │
 │ └────────────────┘       └────────────────┘                │
 │ Move  A Choose  B Back  X Places  LT/RT Zoom  Y Here       │
 └────────────────────────────────────────────────────────────┘
```

| | Gamepad | Keyboard | Result |
|---|---|---|---|
| Next room that way | D-pad | arrows / WASD | The selection jumps. The picture follows by itself |
| Free pointer | left stick | – | A ring moves over the map, and holds on to the nearest room within 40 px |
| Choose | A | Enter / Space | A small card opens at the room. **Travel here** is selected already |
| Go | A again | Enter again | Travel |
| List of places | X | Tab | See below |
| Zoom | triggers | + and − | Out far enough goes up one level; in on a card opens it |
| Back to where I am | Y | Home | Selects your room |
| Back | B | Esc | Closes the card, then up one level, then the menu |

- **The row of tools is drawn only for a mouse or a finger:** when the last input came from one. No button of a pad can go there.
- **The line at the bottom** shows the right names for the device in use. The input system has the glyphs.
- **If you cannot travel** (a shipped build, no local timeline, a pending change), the card says why in grey, and *Look inside* is selected.

**The list of places** is the fast way over a long distance.

- **Recent:** the last six rooms that you went into, newest first, without the present one. Then the present dimension by group, then the other dimensions, closed.
- Up and down move, and hold runs faster. Left and right close and open a group. The map behind shows the selected place at once.
- **Typing finds:** on the keyboard, `/` or a click in the title opens a search. Letters are only read there, because W, A, S and D move.
- A star marks a favourite: hold X, or F2. Stars are above Recent. Keep them in the settings, not in the save of the game.

**Choosing the next room in a direction.** Score each room by the distance along the direction plus 2.5 times the distance across it. Look only within 60° of the direction. Measure from edge to edge, not from the middle: the rooms are long. The way back always works: Right and then Left gives the first
room again. If rooms lie over one another, A on a pile opens a small list.

## Steps, one commit each

1. **Travel in two presses.** In `MapBrowser`: `Confirm` on a room opens the card (`card: Option<MapEntryId>`), with `MapCardChoice::{Travel, LookInside}`; a second `Confirm` gives `TravelTo`. *Look inside* is the room page of today. Draw it in both menus. **This step alone gives most of the gain: 11 presses become 2.**
2. **No tool row for keys.** `focused_tool` goes. Up at the top edge does nothing. Remove the tests that walk along the row.
3. **Zoom, Here and Places buttons.** `MenuControlFrame` gets `zoom: f32`, `jump_home: bool` and `list: bool`, with a binding on each preset. The shoulders stay for the pages of the menu.
4. **Better jumps** with the score above. Test on the real maps: from each room of Hobford, each neighbour that has a door is reached in at most 2 presses.
5. **The free pointer** with `analog`. It takes over when the stick moves and gives way when the D-pad is pressed.
6. **The list,** Recent first, then groups. It reads `MapAtlas`; the recent rooms come from the visits, which need a time: add a counter.
7. **Search and stars.**
8. Update the Map section of the systems page. The small developer map screen (`handle_map_menu_hotkeys`) uses left and right for zoom: give it the same keys.

A pad must do all of it, in the Grid **and** in the Cube. The mouse and touch keep what they have.

## Tests

- Presses from opening the map: to a neighbour room 3; to any of the last six 4 at most (X, down, A, A); to a named room in another dimension 8 at most with the list.
- Right then Left returns, for each room of the four largest groups.
- A pad only, a keyboard only, and a change of device in the middle.
- Overlapping rooms, a room with several pieces, an unvisited room, and a place where travel is refused.

**Wants Jon's eye:** the size of the card, how strongly the ring holds, and if the list should be open at the start. By default it is closed.
