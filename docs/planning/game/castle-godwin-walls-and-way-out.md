# Castle Godwin: the look of its rooms

**State:** in the game. One agent at a time writes `evil.ldtk`.

Jon, 2026-12-26: "there are lots of posters, but they're not hung up on actual
walls. We need to have like an interior for Godwin inside the castle."

## Rules

- Wall bays (`castle_interior_props.py`) are the near layer of the gatehouse, the
  barracks, the tower and the great hall. **Posters hang only on a plain bay.** No
  poster crosses the edge of a bay, a ledge or a torch.
- A wall is quieter than the actors and the floor: low contrast, no black outline,
  and no lit level top. A lit top is the sign of a thing to stand on.
- Use only the invented mark (`evil_faction_mark.py`).
- The way out has bars, and the scene `castle_godwin_way_out` opens them with
  Morinu or without her. She knows nothing about the gate or its address there.

## Ledges

- No post stands under a ledge. The game draws posts in front of all scenery
  (`STRUCTURE_FRONT_Z`), so a post crosses the props. A stone corbel in the bay
  holds each ledge. In the barracks the bunk bed does.
- Keep one podium and two searchlights in the muster, and nothing else behind the
  galleries.
- A ledge keeps its place and width:
  `autoplay_fights_through_castle_godwin_and_reaches_wolfenstein` goes through
  these rooms.
