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

## Open: under the castle, after the fight

Story source (private): `arcs/castle-godwin.md`. <!-- cite-ok: ambition_story path -->

- **A holding room for a prisoner.** The castle has one row of cells (`castle_godwin_cells`), reached from the
  Complaints Department, and nothing is behind the last hall. Put a second, larger enclosure on the way
  out: bars, straw, a bench, a board with mathematics on it, and a litter of live puppies. The puppies are characters that walk
  and sleep, and not a picture. A stack of worksheets is a thing to pick up.
- **The way out takes company.** The prisoner can walk and does not fight. He, Morinu and the puppies go the
  way that the player goes. It is not an escort: nobody can be lost on it.
- **Morinu stays and talks.** Now she opens the drain and goes. After the fight a player can talk to her. Later she is at home with
  one or two more dogs.
- **One puppy gets a home** after the castle. The private page says where. It has no name yet.
- **Home by a call from the other end.** At the forest gate a message-only call comes in, and then a full one from the
  West. See [the passport and the routes](gate-network.md#open-the-passport-and-the-routes).
- **Lower Godwin is friendly.** Alice and Bob are there on survey work in this part of the story, with a map to sell. One or two
  residents have seen who was taken up to the castle.
