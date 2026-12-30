# The Automaton dimension: clockwork and cells (started 2026-11-25)

**State:** BEGUN. Four rooms, three biomes, three new residents, Busy Beaver
redrawn as an automaton, one enemy, glider lifts, the gate, the
Perfect Cellular Automaton's arena with its fight music, and live cells
(the Life field's sky and the Sierpinski panel) are in the game.
What is under "Next" is not built.

Jon (2026-11-24) asked for the beginnings of the Automaton dimension, with
four concept images in the assets submodule, `assets/concept_art/misc/`:
`Automaton Dimension_ Clockwork Cityscape.png`, `Automaton Dimension_ Neon
Cellular Cosmos-2.png`, `Automaton Dimension_ Neon Life City-1.png` and
`Busy Beaver Automaton Concept Sheet.png`. They are a reference for the
look, not a layout.

Two kinds of automaton share the dimension, and the concept art keeps them
apart: the **clockwork** kind (gears, escapements, a water wheel, an
aqueduct with a train, a giant robot, automaton deer and birds, a cafe of
small robots) and the **cellular** kind (a grid in the dark where cells live
and die by a rule: gliders, blinkers, a Sierpinski triangle, a tower of
cubes in a ring). The Perfect Cellular Automaton stands in the art; this
is where its kind comes from. Busy Beaver is the third kind: the Turing
machine, the busy beaver that writes the most ones before it halts.

| | |
| --- | --- |
| world file | `automaton.ldtk` (`data/worlds.ron`: `world.automaton_ldtk`) |
| biomes | `automaton` (the clockwork Works), `automaton_life` (the Life field; also the arena's terrain), `automaton_tower` (inside the clock tower: the Tape Room); the arena's backdrop is a scene of its own, `automaton_arena` |
| gate address | `CELLS`, in the Works (`data/gate_network.ron`, posted `LEGAL`) |
| generator | `game/ambition_map_assets/ambition_content/generators/automaton/make_specs.py` |
| dialogue | `dialogue/sandbox/automaton.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/automaton.py`, `targets/props/automaton_props.py`, `targets/characters/automaton_residents.py`, `targets/characters/automaton_cafe_keeper.py`, `targets/characters/life_spaceship.py`; Busy Beaver's redesign in `targets/characters/busy_beaver.py` |
| music | `busy_beaver` in every room (Jon, 2026-11-25: "busy beaver should be the main theme"); the PCA's fight is `glider_gun` (`dev/compose_glider_gun.py` in the music renderer). Three more in that vein, published but placed nowhere yet (Jon, 2026-12-04: "we almost certainly will change up what goes where"): `still_life_with_gliders` (math rock; gliders on a Life torus), `the_halting_problem` (piano hard rock; the four-state busy beaver), `rule_110` (brass stomp in 7/8; the rule's ether) |

## The shape of it

```
        door
  [the Tape Room]
         |
  [ the Works ] ==== [ the Life field ] ==== [ the Cell-ular Arena ]
```

- **The Works** (`automaton_works`): the gate CELLS; the Escapement Cafe,
  its gear sign, tables and keeper Tilda; the water wheel; Busy Beaver at the stair of
  blocks he is building (64 a step) up to a chest; the clock tower, whose
  door is the Tape Room's. An inspection balcony connects the top block to
  a ladder beside the tower.
- **The Life field** (`automaton_life`), east: you come down off the Works'
  edge onto a floor of cells. Pillars of cubes stand up from it, their tops
  lit with live patterns. **Gliders** carry you: a glider is a moving
  platform that runs on a diagonal, its pattern turning through its four
  phases as it goes. The floor path passes under the central pillar and
  climbs the relay ramp to the east terrace. Neighbour Moore keeps the
  block, a still life. Spaceships fly the field. A Replicator starts above the
  east terrace, near the Sierpinski panel and chest. It splits into copies
  when defeated.
- **The Tape Room** (`automaton_tape_room`), by the clock tower's door: the
  tape along the wall with its ones, the Head on its rail, the table of
  states, and the count. The inspection carriage runs between two raised
  landings. Steps connect both landings to the floor.
- **The Cell-ular Arena** (`automaton_arena`), east of the Life field, where
  the Perfect Cellular Automaton challenges people (Jon, 2026-11-25). You
  come in on a gallery at the terrace's height: the failure log (a row of
  cells per challenger, each ending in a red cell; the bottom row lit and
  empty) and the Imperfect Cellular Automaton, who heckles the log. Steps
  lead to the ground. A jump reaches a viewing deck with a ladder down to
  the ring apron. The ring stands one jump above the ground. Its face shows
  the four generations of rule 150. A post of cubes stands at each corner.
  The PCA waits in the middle. Choose "Let's fight" in `automaton_pca` to
  play `glider_gun` and start the fight. The stands have a crowd of lit
  cells. A screen on chains shows Gosper's glider gun and the two gliders
  it has fired by generation 120.

## Neural moves in (open; Jon, 2026-12-29)

> We need to collapse neural into the automata dimension.

This is a ruling. The [Neural dimension](neural-dimension.md) becomes the west half of this one: five rooms, their people, Overflow and the gate LATENT. No room is cut and no art is redrawn.
Read from source and from the pinned maps (`ae5bae408c`); nothing was built or run.

**The idea:** the clockwork and the cells are machines that follow a rule. The mind is a machine that learned its rule. The built half, the Weights, is next to the Works, and the living half is farthest away.

```
                                  [Echo Chamber] [Register]        [the Tape Room]
                                            |      |                    |
 [Neural Cathedral] == [Callosum: LATENT] == [the Weights] == [the Works: CELLS] == [the Life field] == [the Arena]
```

**Decisions**

1. **Join the Weights to the Works,** with an open edge. Both ends are walls now.
2. **Keep the room ids** (`neural_*`), the biomes, the prop names, the character ids and the tags. A new id changes nothing that a player sees.
3. **Keep the gate LATENT** as a second address of the dimension, as Science and Frontier have. Its facility is its own, so it can dial CELLS.
4. **Keep the music of each half.** `busy_beaver` is the theme of the machine rooms, and `the_algorithm_knows_youre_lonely` stays in the mind.
5. The name is **Automaton**. In the mind the subtitle of the area card is "The Mind".

**Steps**

1. **Move the rooms** (map repository, one commit). In `generators/neural/make_specs.py` set `WORLD` to `automaton.ldtk`. Move each `at`:

   | Room | Now | New |
   |---|---|---|
   | `neural_cathedral` | -2400, -384 | -7200, -128 |
   | `neural_callosum` | 0, 0 | -4800, 256 |
   | `neural_weights` | 2400, -384 | -2400, -128 |
   | `neural_echo_chamber` | 3200, -1104 | -1680, -848 |
   | `neural_register` | 4640, -1168 | -376, -912 |

   These put the floor of the Weights' east end (768) level with the floor of the Works (640), and no two rooms overlap. A plain shift would put the Register over the Tape Room.
   Two generators now write one world file: each must keep the rooms of the other, and `automaton.generated.json` must list all nine. Look at how another world with two generators does it (Fantasy), and copy that.
   Then delete `neural.ldtk` and `neural.generated.json`.
2. **Open the join.** Weights: the east wall ends at 672, with `edge(...)` to `automaton_works` at x 2384, y 672, 16 x 96. The one-way deck at 640 is above it. Works: the west wall ends at `FLOOR - 96`, with an edge to `neural_weights`
   at x 0, y 544, 16 x 96. The gate ring starts at x 96, as in the Callosum, so there is room beside it.
   Put one signpost of the Works' own art there: "WEST: THE WEIGHTS. EAST: THE CELLS."
3. **The game** (one commit with the map pin):
   - `worlds.ron`: remove `world.neural_ldtk`. `worlds.rs`: remove its line in the list near line 528.
   - `gate_network.ron`: the facility `neural_callosum` gets `dimension: "automaton"`.
   - `area_cards.ron`: Callosum "The Mind", Cathedral "The Cortex", Weights "The Mind". Echo Chamber and Register stay "The Weights". Move the five rows below the four of Automaton.
   - `scripts/baselines/authored_levels_baseline.json`: move the five rooms under `automaton.ldtk`.
   - Search for the text "Neural Dimension" in dialogue and in the Hall, and say "the Automaton dimension" where it is the place that is meant. The Neural Link is an item and keeps its name.
4. **The map page:** one card less. The [map of the dimensions](map-of-dimensions.md) has the new table. Do this move first if both are open: then that work has no Neural row.
5. **The documents:** bring the rooms, the people and "Next" of `neural-dimension.md` into this page and delete it. Correct the links, and the row of LATENT in [the gate network](gate-network.md).

**Traps**

- The parallax theme of each half is by room, so the seam changes it at once. The Weights are dark racks and the Works a bright town: look at a frame on each side. If it jars, end the Weights with 200 px of clockwork props.
- An enemy or a thrown thing can cross the new edge. The Weights' last Attention Head is at x 2032: check that it does not fire at people who stand at the gate.
- The Register's door is on the deck over the new exit. A jump from the floor must still reach the deck.
- The story's list of destinations is in the private story repository. It says only that this move is "favored". Jon's note of 2026-12-29 decides it. Its page is for Jon or an agent with the right to write there.

**Tests:** walk from the Arena to the Cathedral and back with the player's inputs; dial CELLS from LATENT and back; the map shows one Automaton card with nine rooms and no Neural card; Overflow still fights and stays beaten.

## The people and the things that fight

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_busy_beaver` | Busy Beaver | the Works | Redrawn to his automaton sheet: beacon, cell grid, panel tail. Still the foreman of Math Town's dam; here he builds. |
| `npc_automaton_cafe_keeper` | Tilda | the Works | Keeps the Escapement Cafe. Patient, practical, and keeps one wall clock seven seconds slow. |
| `npc_automaton_neighbour_moore` | Neighbour Moore | the Life field | Knows his eight neighbours (the Moore neighbourhood) and minds the block, which never changes. |
| `npc_automaton_head` | The Head | the Tape Room | The read/write head of the Busy Beaver's machine: reads, writes, moves one cell, changes state. That is the whole of its education. |
| `perfect_cellular_automaton` | Perfect Cell-ular Automaton | the Cell-ular Arena | Built the arena on the field its kind comes from; challenge it in the ring. Also still in the hub basement's Perfect Cell-ular Arena and the Hall. |
| `imperfect_cellular_automaton` | Imperfect Cellular Automaton | the Cell-ular Arena | On the gallery by the failure log, in which it is the third and fifth rows. Cheers for the challengers. |
| `life_spaceship` | Spaceship | the Life field | The lightweight spaceship of the Game of Life: it crosses the field at half the speed of light (c/2), a cell every two generations. |

## Facts the rooms state

- BB(5) = 47,176,870 steps (the busy beaver for five states, proved by the
  bbchallenge collaboration in 2024); the Tape Room's count. The table on
  its wall is the champion's (Marxen and Buntrock): A0 1RB, A1 1LC, B0 1RC,
  B1 1RB, C0 1RD, C1 0LE, D0 1LA, D1 1LD, E0 1RH (halt), E1 0LA; it halts
  with 4,098 ones.
- A glider moves one cell diagonally every four generations; a lightweight
  spaceship moves two cells every four (c/2).
- Rule 90 draws a Sierpinski triangle from one live cell.
- Rule 150 (each cell the XOR of itself and its two neighbours) on a ring of
  sixteen cells, from two cells eight apart, comes back every four
  generations (the ring's face; the riff of `glider_gun`).
- Gosper's glider gun (1970, the year Conway's rule was published) fires a
  glider every thirty generations.
- In Life a change spreads at most one cell a generation: the rule's speed
  of light, c.
- Conway's Life: a live cell with two or three live neighbours lives; a dead
  cell with exactly three is born.

## Live cells (2026-12-02)

The cellular kind of automaton is live in two places. The Life field's sky
has a soup of Conway's Life between the sky and the floor of cells on the
horizon; it settles and is seeded again. The Sierpinski panel draws rule 90
row by row, holds the triangle, and draws it again.

Three layers, each with one owner:

| layer | where | what it knows |
| --- | --- | --- |
| the automaton | `game/ambition_cells` | Rules (Life-like `B3/S23`, Generations `B2/S/C3`, elementary `W90`, cyclic `C14/T1`), a field with wrapped or dead edges, RLE and named patterns (`glider`, `gosper_gun`, ...), and a watch that tells when a field is still. No engine, no drawing, no clock. |
| the data | `data/cell_fields.ron` (schema `cell_fields`, `ambition_content_schemas::cell_fields`) | Each field's rule, size, seed, rate and renewal; each look's colours per state, birth colour, afterglow, shape and gap; the backdrop rows. The schema refuses a rule, pattern or colour that does not read. |
| the presenter | `ambition_content::presentation::cell_fields` | Steps each shown field on the presentation clock and draws it into one picture. |

Where a field is shown is the room's:

- A `Prop` of kind `cells.<field>` shows it in the prop's box. The engine
  only knows that another presenter draws that kind
  (`PropSheets::present_elsewhere`); it draws no placeholder.
- A backdrop row shows it behind the rooms it names, tiled and moved by its
  parallax.

Nothing in the simulation reads a cell. The same core can drive other
pictures later: a character's cells (the PCA's body, Busy Beaver's grid),
a crowd, a screen.

Not done:

- The arena's glider-gun screen is part of the `automaton_arena` backdrop
  art (its near layer). A live gun needs the screen as a room prop first,
  then `cells.<gun field>` on its face. A live layer behind the arena shows
  almost nothing: the stands and the screen cover its sky.
- A content reload does not restate the fields; a restart does.

In a split screen each view draws its own backdrop field against its own
camera (`ambition_render::rendering::per_view`); the copies share the one
picture, so the field steps once a frame.
The 2D and 2.5D views use the same texture region for each panel.

## Next

- A field whose cells really live: a room-sized Life board stepped by the
  rule, its live cells the platforms (it needs a solid the room can switch).
  The live cells above are presentation only; a board a body stands on is
  simulation, stepped on the sim clock, and can use the same `ambition_cells`
  core.
- Gears as platforms (a turning gear's teeth) and the clock tower's
  insides.
- The clockwork deer and birds of the concept art as wildlife; the giant
  robot as a place.
- The Perfect Cellular Automaton's link to the field: where its kind came
  from.
- The challenge starts `glider_gun` (`<<music "glider_gun">>`); whether
  `busy_beaver` comes back after the fight has not been checked.
- A boss practice room and a reward for beating the PCA in its arena.
