# The Neural dimension: the Cortex and the Weights (started 2026-11-24)

**State:** BEGUN. Five rooms, two biomes, four residents, one boss, the gate,
and the enemies listed below are in the game. What is under "Next" is not built.

**It goes into Automaton** (Jon, 2026-12-29). The plan is in [the Automaton dimension](automaton-dimension.md#neural-moves-in-open-jon-2026-12-29). Until it is built, this page states what is in the game.

Jon (2026-11-24): "The Neural Dimension (both biological and artificial)".
The roster note (the story repo's `story_and_world_directions_2026-11-18.md`)
puts Neural with the worlds that emphasize encounters while still holding a
society.

The concept art (2026-11-22) is in the assets submodule,
`assets/concept_art/misc/`: `Neural Cathedral_ Memory and Bias-1.png` (the
living half: flesh-pink arches full of holes, dendrite trees, synapse caps
that spark, a signpost to MEMORY, ATTENTION and BIASES, memories as framed
pictures and film) and `Neural Dimension_ Cognitive Circuitry-2.png` (the
artificial half: memory banks, logic gates, a classifier sure that a rabbit
is a RED HERRING at 99.7 %, an echo chamber of screens, eye drones). They
are a reference for the look, not a layout.

| | |
| --- | --- |
| world file | `neural.ldtk` (`data/worlds.ron`: `world.neural_ldtk`) |
| biomes | `neural` (the Cortex, living), `neural_circuit` (the Weights, built) |
| gate address | `LATENT`, on the Callosum (`data/gate_network.ron`, posted `LEGAL`) |
| generator | `game/ambition_map_assets/ambition_content/generators/neural/make_specs.py` |
| dialogue | `dialogue/sandbox/neural.yarn`; the Hall's nodes in `hall.yarn` |
| art | renderer `backgrounds/neural.py`, `targets/props/neural_props.py`, `targets/characters/neural_*.py`, `data/townsfolk/neural_*.chargen.yaml` |
| music | `the_algorithm_knows_youre_lonely` |

## The shape of it

The dimension is one mind in two halves. The living half grew; the built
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
  binary. The room is flat and one view wide, with four
  floating ledges. It joins the
  dimension by one door only, so it can move if Neural and Automaton
  become one dimension (Jon, 2026-12-23: "we may merge neural with
  automaton").

## The people and the things that fight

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

## Next

- The Memory Bank (MEMORY BANK A on the concept sheet) and the gallery of
  memories as a place to walk through.
- Biases as rooms: pattern recognition that sees a cat in everything, the
  red herring the classifier is sure of.
- Training: a room where the floor is learned, wrong at first.
- Its own music.
