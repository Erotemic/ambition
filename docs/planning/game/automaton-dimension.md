# The Automaton dimension: clockwork and cells

**State:** LIVE. Eleven rooms: the Works, its field and its town, and the Mind west of them.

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

- **Steady State** (`steady_state_street`), east of the arena's ground: the town under
  the tree. Everything in it is made of cells of one size, and each house is a still
  life (a tub, a loaf, a beehive, a boat). The tree goes up out of the room, and its
  branches are a climb to a chest. `steady_state_loaf_house` has the beds. The
  people do what their neighbours do, so each of them counts neighbours. The
  generator is `generators/steady_state/make_specs.py`, and the track is
  `still_life_with_gliders`.

The PCA gives in at a quarter of its health (`automaton_pca_gives_in` in
`cutscenes/sandbox.ron`). The first time, it pays a prize when you talk to it, and
the room's track comes back.

## The Mind

The five rooms of the Mind are in the west of Automaton. The east rack in
the Weights meets the west edge of the Works. The floor of the rack is at
768 in the Weights and at 640 in the Works. Both stand at 640 on the map.
Keep the ids of these rooms. The two halves of Automaton keep their own
music. LATENT and CELLS are separate facilities.

| | |
| --- | --- |
| world file | `automaton.ldtk` |
| biomes | `neural` (the Cortex, living), `neural_circuit` (the Weights, built) |
| gate address | `LATENT`, on the Callosum (`data/gate_network.ron`, posted `LEGAL`) |
| generator | `game/ambition_map_assets/ambition_content/generators/neural/make_specs.py` |
| dialogue | `dialogue/sandbox/neural.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/neural.py`, `targets/props/neural_props.py`, `targets/characters/neural_*.py`, `data/townsfolk/neural_*.chargen.yaml` |
| music | `the_algorithm_knows_youre_lonely` |

The Mind has two halves. The living half grew; the built
half was trained. The gate stands on the bridge between them, the Callosum
(the corpus callosum is the bundle of fibres that joins the two halves of a
brain).

```
                                          door                door
                                  [the Echo Chamber]    [the Register]
                                                  |       |
 [ the Neural Cathedral ] ==== [ the Callosum ] ==== [ the Weights ]
```

- **The Callosum** (`neural_callosum`): the gate and terminal on a bridge of
  fibre over the dark, the signpost (MEMORY west, ATTENTION up, BIASES
  east), and the Grandmother Cell, who recognizes exactly one person.
  The bridge leads to both halves. Three synapse caps lead up to the
  arch from the west. A bundle of fibres gives visitors a way up and
  down at the east end of the arch.
- **The Neural Cathedral** (`neural_cathedral`), west: living arches and
  dendrite branches, synapse caps to climb, a gallery of memories, pools of
  fluid. Intrusive Thoughts drift in. Donna Hebb wires together the
  neurons that fire together. Visitors can cross the pool at floor level
  or go through the gallery above it. The dendrite branches lead to
  the east end of the gallery. A lift beside Donna reaches the west end.
- **The Weights** (`neural_weights`), east: racks of memory and the
  classifier's board. Logic gates cross the training spikes. Ladders at
  both ends lead to a maintenance tunnel under the spikes. The circuit
  walk leads from the OR gate past the classifier to the Echo Chamber
  deck. Attention Heads watch from the air. Percy the Perceptron is on
  the floor.
- **The Echo Chamber** (`neural_echo_chamber`), by a door in the Weights: a
  round room of screens. Echo speaks from the floor. Two sets of steps
  lead to a viewing balcony between the rows of screens.
- **The Register** (`neural_register`), by a second door on the Weights'
  deck: Overflow's room. Eight glass cells on the wall show his count in
  binary. The room is flat and one view wide, with
  four floating ledges.

### Residents and enemies in the Mind

| Id | Name | Where | Note |
| --- | --- | --- | --- |
| `npc_neural_grandmother_cell` | the Grandmother Cell | Callosum | A neuron that fires for one person only. She is sure it is you. |
| `npc_neural_hebb` | Donna Hebb | Cathedral | A matchmaker: cells that fire together, she wires together. |
| `npc_neural_perceptron` | Percy the Perceptron | Weights | An old machine of one layer. It answers yes or no, and it cannot do XOR. |
| `npc_neural_echo` | Echo | Echo Chamber | Says what you said, louder. |
| `intrusive_thought` | Intrusive Thought | Cathedral | A purple cloud of talk that drifts at you and will not leave. |
| `sunk_cost_fallacy` | Sunk Cost Fallacy | Cathedral | A diver beside the pool who swings his salvage chest. |
| `halo_horns_effect` | Halo and Horns Effect | Cathedral | It charges with its horns after the halo splits. |
| `anchoring_bias` | Anchoring Bias | Cathedral | It swings an anchor across the memory gallery. |
| `motor_neuron` | Motor Neuron | Cathedral | It winds up its motor and charges along the floor. |
| `brainstorm` | Brainstorm | Cathedral | It fires lightning near the top dendrite branch. |
| `attention_head` | Attention Head | Weights | An eye on rotors that watches and fires at what it looks at. |
| `overflow_boss` | Overflow | Register | A counter that cannot stop counting ([bosses](bosses.md)). |
| `stereotyping` | Stereotyping | Weights | It types and shoots paper labels beside the classifier's board. |

### Ideas for the Mind

- The Memory Bank (MEMORY BANK A on the concept sheet) and the gallery of
  memories as a place to walk through.
- Biases as rooms: pattern recognition that sees a cat in everything, the
  red herring the classifier is sure of.
- Training: a room where the floor is learned, wrong at first.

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

## Live cells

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

In a split screen each view draws its own backdrop field against its own
camera (`ambition_render::rendering::per_view`); the copies share the one
picture, so the field steps once a frame.
The 2D and 2.5D views use the same texture region for each panel.

## Open

- **More of the country.** The town is one street. Small network towns and a
  comfort zone fit on the Mind's side.
- **The Fourth Leaf and its country.** A meeting place for a crowd of regulars on the living side of the Mind, and five places
  near it where the crowd goes out. Draw it as a club or a cafe, with no alcohol. Story source (private):
  `arcs/fourth-leaf.md`, "the five outings". <!-- cite-ok: ambition_story path --> Build the places first; each one is a thing to play alone:
  1. A builder who puts back each block that is knocked off his work. Try the stair of Busy Beaver first.
  2. A long way round with walls, a fence and a garden that belong to people. A wall that goes leaves a short way, and the
     save keeps it (`world.erase`).
  3. A little-used path of fibre with a small place at its end that two or three people love.
  4. A public sculpture, and a stand where people vote on it. Four choices, one vote each.
  5. A workshop with a marble machine that counts in binary: three or four bits, 12 to 20 parts, discrete steps and not
     free physics. It works as a puzzle with no story. A part that is taken out makes the count wrong in a way that a player can
     find.
- **A resident with branches.** The owner of the machine is a living neuron with a crown of dendrites. They fire
  faster, twitch and click when the resident is excited. It is a funny and friendly look first.
- **Regulars.** Three or more people of the crowd with faces of their own. One of them has stopped going.

Ideas:

- A room-sized Life board whose live cells are platforms. It is simulation, so it
  steps on the sim clock. It can use the `ambition_cells` core.
- Gears as platforms, and the insides of the clock tower.
- Clockwork deer and birds as wildlife. The giant robot as a place.
