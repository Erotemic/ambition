# Agent 1: cities and the West

**In hand:** item 1, people for the towns of Art, Lawn Green first (`art.ldtk`; `npc_lives.ron`, `dialogue/sandbox/art.yarn`).

**Result:** a player can walk through each town and city, meet people who live
there, go into their homes, and find something on the climb.
**Writes:** `frontier.ldtk`, `alien_moon.ldtk`, `comet.ldtk`, `art.ldtk`, `museum.ldtk`, `authority.ldtk`,
`business.ldtk`, `dinosaur.ldtk`, `automaton.ldtk`, `unfinished.ldtk`,
`science.ldtk`, their generators and their dialogue files.
**Owners:** [Art country](../game/art-country.md),
[Administration](../game/administration-dimension.md),
[Leadensaddle](../game/leadensaddle.md),
[Business](../game/business-dimension.md),
[world composition](../game/world-composition.md) and
[railway](../game/seamless-railway.md).

Sizes: S is hours, M is a day, L is more than a day. Divide an L row by town.

## Items

1. **People for the towns of Art** (P1, L). The 23 new rooms have no
   resident: Ultramarine's street, roofs and cafe, Lawn Green, Yellow Orchard,
   Press Row and Hall, Crimson, Chartreuse, Alabaster, Sad Purple and Umber.
   Give each town 3 to 6 people with talk, a post and a home. Take names and
   homes from the private Art page. Done when no named town is empty. Do
   Lawn Green first.
2. **A city round the gate port of Administration** (P1, L). The dimension has
   6 rooms: a port and a tower. First slice: a street of the old city at
   several heights, its market and three interiors, joined to the plaza by a side
   exit. Later slices: homes, the records facility, the prison, a short shore.
   Draw one backdrop and one prop kit for it.
3. **People on the streets of the Western capital** (P1, L). The Lower, East and
   South wards, Rail Workers' Terrace, Copper Ward, Heights and Waterworks have
   no person placed. 12 of 19 lobbies and all 7 flats are empty. Put people,
   errands and a small find on each climb. `npc_lives.ron` already sends some
   residents through three of these rooms: look first.
4. **A town for Dinosaur** (P1, L). One house stands in 16 rooms of animals. Build
   Monroeville: an ordinary town for people of every size, a fence and a dull park.
   Write its rooms with a new generator.
5. **Train smoke and light left behind, and a train that runs backwards** (P1,
   S to M; Jon 2026-12-26). One cause is corrected. Ride one train with nobody at
   the controls, and log the positions of the smoke, the lamp and the engine.
   Correct what the log shows. Files: `rendering/engines.rs`, `rail_line.py`.
6. **Business: a place to climb, and other music** (P2, L; the music is S). One
   track plays in all 21 rooms: give the districts other published tracks.
   Then build one vertical place: the mountain with false summits, or the
   Corporate Ladder.
7. **A settlement for Automaton** (P2, L), with a tree as its landmark, and a reward for
   the PCA challenge.
8. **One thing to play in the Unfinished** (P2, M): a crane lowers a platform, a
   drawing turns solid when painted, or a gauge is a switch. Also put a plinth on a
   plinth in Mara Town (Jon), and a way under the street.
9. **Door skins for the West** (P2, S). `heights_rail_workers`,
   `rail_workers_heights` and `lower_wards_desert` have no door picture.
   See [doors](../game/doors.md).
10. **A front for the museum in Ultramarine** (P3, M). The only way in is the
    storeroom of the Curator's studio. Add a front on the street. Keep the
    restricted gallery apart. Do this after Ultramarine has people.
11. **Two small towns for Science** (P3, L). People there live at work.

## Rules for this area

- Few windows, long walls that vary, and doors at the depth and scale of their wall.
- No new lighthouse outside Mara Town. No bar, bottle or glass of alcohol as decoration.
- Read [seamless railway](../game/seamless-railway.md) before you change a belt room.

## Requests

- Agent 5 (2027-01-02). In `dialogue/sandbox/art.yarn`, change the eight
  `not condition("world.flag_set", "museum_following")` options to
  `verdict("world.flag_set", "museum_following") == "not_satisfied"`. They fail
  `no_shipped_gate_reads_an_unanswered_question_as_no`. Remove this request after the change.
