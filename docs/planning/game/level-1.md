# Level 1: Hobford

**State:** in the game. This page has the brief, the facts, the map and the rules of
the opening valley. The checks are in [Act Zero](act-zero.md), the town and its tone
in [Hobford](hobford-polish.md), and the mine in [the salt mine](salt-mine-trip.md).
The generator is `generators/intro/make_specs.py` in the map repository.

Jon, 2026-11-14: "redesign the entire thing so it feels like a real game", "really
making the lab raid work is included", and "we are basically looking to build level 1
tutorial level, meet some of the cast, learn some mechanics, and start meeting some
challenges". It is not a tutorial: only situations make the player learn the basic
mechanics, with one jump and no ranged items. "For any decisions you need input on,
make a reversible decision with your best judgement."

The brief is a rural region newly joined to the gate network, the robot named Scout,
the raid as an interruption, an escape into open country, Alice as the first friendly
character, and three directions that the player chooses between.

## Rules

- **The place gives the obstacle.** A stream, a hedge bank, a loft, a shut barrier.
  No sign tells the player which button to press.
- **The small kit.** Each room of the level has `withheld_verbs`
  (`SMALL_KIT_WITHHELD`): run, one jump (about 88 px), drop through, the strike and the
  pogo are left. Swimming is not withheld, and water does not kill. The town rooms past
  the gate (the gate stack, the Drain Market, the culvert) keep the whole kit.
- **The public road stays open.** A pass opens the freight lift and both barriers of
  the outpost. The road to the Barrows needs no pass and no gate.
- **Any order.** Each direction can be done first, last or never. Later lines read what
  happened, so a return never contradicts the story.
- **Goblins are only in the far east camp** and in the raid (Jon, 2026-12-22). The
  generator refuses others.
- Checkpoints are written in the talks (`<<checkpoint>>`). Without them one death on the
  way home takes back the rescue.
- During the first day and the raid the charger shows no normal rest menu.
- Keep the workshop floor clear between the crate and the cart, so that the player can
  reach the practice bag from both sides.
- Writing follows the [style guide](../../authoring/anti-llmism-style-guide.md). Garrett
  is a practical engineer: no destiny speech.

### The raid (Jon, 2026-11-24)

- The raiders break the door with an explosion. Nobody opens it for them.
- Garrett fights with ordinary abilities of an actor. No scripted swings.
- The brute wounds him with a real bomb that the player can see. An invisible damage
  event is not an answer.
- The case is on the bench before the raid. The brute takes that object.
- Important actions are visible, and the camera follows the action. See
  [objects in a story scene](../../systems/items-and-custody.md#objects-in-a-story-scene).
- A raid that a reload interrupts starts again at its first wave, with one case on the
  bench. A save inside the arrival plays the arrival again and makes no second raider.

## Opening facts

| Event | Saved fact or item | Owner |
|---|---|---|
| Scout accepts the map errand | `alice_errand_accepted` | `alice_workshop__map` |
| Alice gives Scout the map | `alice_met_scout`, `fieldsurvey` | `alice_workshop` |
| Bob receives a copy and adds his survey | `bob_map_delivered` | `bob_survey_meeting__map` |
| The GA service route opens | `hobford_ga_survey_pass` | `bob_survey_meeting__map` |
| Bob and Widdershins leave the meeting | `hobford_survey_meeting_done` | `intro_survey_meeting_ends` |
| Alice leaves the workshop | `alice_left_workshop` | `intro_close_the_workshop` or `creator_intro__rest` |
| Scout rests | `intro_rest_requested` | charger rest control or Garrett's dialogue |
| The King captures Bob unless Scout defeated him earlier | Bob's whereabouts, `bob_avoided_capture`, `intro_raid_ready` | `intro_nightfall` |
| Garrett dies | `intro_creator_dead` | `creator_final_fragment` |
| Alice reaches the Barrows | `alice_reached_barrow` | `intro_alice_searches_for_bob` journey |
| Bob is met or hears the news | `bob_met_in_crypt`, `knows.npc_bob.dennis` | `bob_crypt` |
| Scout opens the cell | `bob_cage_unlocked`, with `barrowcryptkey` | `bob_crypt__unlock` |
| Bob sets out | `bob_freed` | `intro_bob_freed` |
| The cartographers return to the inn | `alice_back_at_the_plough`, `bob_back_at_the_plough` | their separate journeys |
| They reunite and share what they know | `intro_reunited` | `intro_reunion` |
| Scout postpones or accepts passage | `intro_departure_deferred`, `intro_departure_begun` | passage offer |
| The dial breaks | `hobford_dial_smashed`, `gate.known.SIDING` | `intro_bear_runs` |
| They reach Halfway Siding and the inn | `intro_departed`, `intro_arrived_siding` | arrival scene and Alice's journey |

## Map

The public road goes east from the workshop through the woods and the lower meadow to
Hobford, the East Farm, the bridge and the moor. The King's Barrow is the first way into
the burial hills. The two mounds of the cairnfield open after the King falls. The gate
outpost is on the upper meadow, over the road. A climb joins the two at each end.

```text
Workshop → landing → Pine Ridge → high road → office | gate | freight yard
              ↓                       ↕                            ↕ lift
Mine ← adit ← cliff → woods → cottage slope → ford → ridge → survey tent → Hobford → farm → bridge → moor
                                                                            ↕                 ↕
                                                                        downtown            gorge
                                                                            ↕                 ↕
Western Falls → Narrows ───────────────────────────────────────────────→ mill race ──────→ clam banks
```

| Room | Purpose |
|---|---|
| `intro_wake_room` | The workshop, its yard, the ridge over them, the survey lane and the mine's gallery, in one room. The recharge station has a separate rest control. The mine opens at the foot of the cliff. |
| `intro_woods`, `hobford_lower_meadow` | Woodland brook, canopy route, and the public approach to town. |
| `intro_high_meadow`, `intro_gate_clearing` | The uphill path, Authority barrier, gate terminal, and bear arena. |
| `intro_hobford`, `hobford_plough` | Upper street, smithy, and the Drover's Rest. Alice and Bob use the inn as their meeting place. |
| `hobford_downtown`, `intro_millstream` | Purl's mending stall, town stairs, and riverside mill road. |
| `hobford_east_farm`, `intro_fell` | Farm and fishing pond, bridge, and river shelves. The farm has two roads: under the hay barn and over the pond bridge, or from the hay wagon through the loft and on the hay sling to the wind pump. |
| `intro_moor`, `intro_barrow` | Moor and the first entrance to the Barrows. |
| `intro_barrow_tally_vault`, `intro_barrow_gaol`, `intro_barrow_royal_tomb` | The seals, Bob's cell, and the king's arena and key. |
| `intro_freight_yard`, `hobford_eastern_pass` | The optional eastern raider camp (tents, fire and stakes under the gantry, a lookout with a stash on the crag over it) and the closed pass beyond it. |
| `intro_salt_adit`, `intro_salt_run`, `intro_salt_cavern`, `intro_salt_roots` | [The salt mine](salt-mine-trip.md), the first dungeon. |
| `hobford_iron_mine` | The old iron mine under the meadow's low road, by a grate: a rat's spur, and a flooded stope crossed to a pay box. Optional, one jump. |

### The Barrows

From the fell, the road crosses the peat cut on a stone causeway. The king's
barrow opens off the moor. The road continues to the cairnfield and its two
burial mounds. The entrances open the same dungeon chart from the Fantasy
Dimension map. The chart shows the passages between known rooms.

Scout can reach the King before the raid with the starting kit. The family graves
lead east to the Votive Mound. A breakable stone coffer
sits below the slab in the first pit. The Bronze Ward Key rests on a shelf
above the Votive offerings. Break the fallen masonry to reach the Bone
Choir. The upper gallery leads past the bronze bells. The lower aisle
passes the burial niches. Both routes reach the offerings.
A shaft with stone ledges leads from the family graves to the Tally Vault.
The Watch Mound connects to the west end of the vault by a service passage.
Ledges on both sides of the Watch Mound's fallen lintel lead to its cache.
A pile of skulls on an east ledge holds a health pickup.

Two seals protect the way through the Tally Vault. The Bronze Ward Key
opens the first. A second shaft leads down to the Wheelworks. One wheel
moves the counterweight between the high and low passages. The other
opens the sluice grille. The Wheelworks leads east to the Reliquary.
A service can at the Reliquary entrance restores health before the wardens.
The wardens guard the grille. A haunted refrigerator patrols the chamber
beyond it with the Crown Key, which opens the second seal on the way from
the Tally Vault to the Royal Tomb.

The family graves and the guards predate the gate. A breakable box sits
on the tally shelf above the sorting dais. Discarded appliances and cables
appear below it. One toaster moves on its own.

The Barrow King closes the distance on foot. His claw strikes one side.
The sceptre sends tremors along the ground. Jump onto either plinth to
stay above a tremor. At lower health, the king marks tall areas with his
lamp. Step out of a marked area before it flares. In the last phase, one
sceptre strike sends two tremors in sequence, one on each side. Strike
while the king recovers. When he falls, the grille opens to a chest with
30 coins. His defeat also opens the dry passage from the Bell Cistern back
to the treasury. A shaft with corbels connects the cistern to the Reliquary.
Stone piers across the pool lead to a separate warden's box. The Hall of
Bosses has a practice copy with its own defeat record.

Bob waits in the gaol off the Tally Vault. The king's key ring opens his
cell. Bob walks back to the Drover's Rest and meets Alice there.

### The High Road

Stone steps lead up the west side of Hobford Lane. The last step is 144
units below the road above the workshop. Scout can use the air jump in the
lane. The road continues across the room boundary at the same height.

Beyond the stair, stone terraces climb from the Workshop Ridge to the High
Pass. Scout jumps across the upper shelves to the storm shelter. A ledge
below the east shelves gives Scout a way back up after a fall. The winch
near the shelter opens both shutters of the lower service gallery. On
return visits the gallery gives Scout a route around the upper gaps and
the greater imp. The Alder Descent's terraces lead to Brackenford. The
outfitter, cooperage, and Alder Arms have working doors.
The inn stair leads to a loft door onto the roofwalk. The old watch
road leads to Bellback's pen and an optional toll box. The roads and shelter
have return routes. The Workshop Ridge has a small imp. A gargoyle and
manticore hold separate terraces on the descent.
At the Old Watch, Scout can stop on a low ledge near the entrance before
approaching the Treant on the flat road. Beyond the fallen wall, Bellback
guards the old toll box on a separate shelf. The royal tomb reward is
independent of the High Road.

Scout can meet faeries at the millstream, in the woods, and in the storm
shelter. A gnome lives in Hobford. A tinker and a forager live in Brackenford.
Centaur archers watch the millstream and the Workshop Ridge. Minotaurs live
in Hobford and Brackenford. These residents talk to Scout and defend
themselves when provoked. The Trail Centaur, shelter faerie, and Brackenford
residents warn Scout about the enemies and point out the toll box.
Scout can find oil on the pass lookout, in the storm shelter, and at the
Brackenford trail.

## Choices that hold

Each one can be changed. None of them is canon.

| Choice | How to change it |
|---|---|
| The settlement is **Hobford**, and its name is a placeholder ([rules](hobford-polish.md#names-are-placeholders)). | Change the names table. |
| The development start is the sandbox hub, and the `story` start profile begins in the workshop. Jon confirmed the hub on 2026-11-17. | `worlds.ron` `entry_room`, `start_profiles.ron` |
| Oiler is not in this level: he belongs to the largest town. | Place him. |
| Garrett always dies (Q173). | A ruling by Jon |
| The Hobford gate has the address TILLAGE and posts LEGAL. After the fall the dial keeps only SIDING (`DialsOnlyWhile`). The flag is never cleared in Act Zero. | Clear the flag, or delete the status. |
| The eastern camp is optional. A gantry crosses it, and the fight starts only on the platform. | Full-height triggers |
| The work order names the robot and papers under lock, paid by the pound. | Change the text. |
| A lane shooter goes back to its stand-off place before each volley, because the recoil of its weapon pushes a body on the ground. | A weapon with less recoil |

## Open

- **The release start.** `start_profiles.ron` has `default: "development"`. A release must
  begin with `story`, because the sandbox hub is a Development place.
- **The dyed bow in the menu.** The body takes the colour of the dye press. The icon and
  the portrait stay rose. Publish a white ribbon picture for each, and draw it over the
  first one with the colour. See [costumes](../../systems/costumes.md#dyes).
- **One text conflict.** `gate_network.ron` says that the valley joined the network last
  year. [Hobford](hobford-polish.md) says about six years ago. Jon or the story decides.
