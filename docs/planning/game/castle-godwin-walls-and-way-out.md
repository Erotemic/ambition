# Castle Godwin: the look of its rooms

**State:** the walls inside and the way out are in the game. The posts and the
depth of the muster are open. One agent at a time writes `evil.ldtk`.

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

## Part 3: the look of the castle

Jon (2026-12-27), on the fight before Wolfenstein: "there's a lot of Z ordering
problems on the props, and like the platforms have all these scaffolds, and it
just makes the scene kind of look noisy. The Wolfenstein encounter has much better
backgrounds than the rest of Castle Godwin, and I think we need to pass at that
too."

The scaffolds and the bad order are one problem. The game draws posts in front of
all scenery (`STRUCTURE_FRONT_Z`), so that a house front cannot hide what you stand
on. In these rooms the posts cross the props.

| Room | Props with a post across them |
|---|---|
| great hall | the rally podium, both searchlights |
| barracks | all three bunk beds, the mess table |
| tower | all three specimen vats, a coil, the operating table |

## Open

1. **Remove the posts:** the `supports(...)` calls of the barracks, the tower and
   the great hall, and the `trestle(...)` list of the gatehouse, in
   `generators/castle_godwin/make_specs.py`. See that the old cells of the
   `Structure` layer go. Do not change `STRUCTURE_FRONT_Z`: other places need it.
2. **Show what holds each ledge.** Draw a stone corbel under each end as part of the
   bay behind it, in the low contrast of the wall. In the barracks the bunk bed is
   the support.
3. **Clear the picture of the muster.** The soldiers and the player are the darkest
   and sharpest things in it. Keep one podium and two searchlights, and nothing else
   behind the galleries.
4. **Compare the great hall with the throne room.** The throne has three cards at
   three depths (`castle_throne_wall`, `castle_throne_arcade`,
   `castle_throne_chains`). If the hall's bays look flat beside them, give it the
   cards in the way that `throne_course.py` writes them.

Every ledge keeps its place and width, because `autoplay_fights_through_castle_godwin_and_reaches_wolfenstein` goes through
these rooms.

**Done when** no `Prop` of the castle has a cell of the `Structure` layer across it,
and stills of the four rooms and the throne room look like one castle, in the 2D
and the perspective view.
