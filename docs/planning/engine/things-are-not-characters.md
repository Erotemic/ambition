# Things are not characters

**Status**  The inspector, talking props and Kitchen Arena use the new groups. The visual cue needs more work.
**Jon asked:** a leek, a bell pepper, udon and a message board are in the character list of the asset inspector. They "should definitely not run all the systems that characters
run". Sort props as interactable or static, in the inspector first. "It's going to be important for style too."
The initial survey used `a0c10553c5`.

## The four kinds

The question is what the simulation does with it, not how it looks.

| Kind | Test | Examples |
|---|---|---|
| **Character** | it decides, or a player can be it | Scout, Percy the Perceptron, MAL-9000, the locomotives with faces |
| **Interactable prop** | the simulation reads it: it can be hit, thrown, opened, used, sat on, read or talked to | a leek, a pan, a chest, a switch, a stool, a news board |
| **Held item** | a body carries it | sword, umbrella |
| **Scenery** | nothing reads it | a tree, a wall poster |

A face or a voice does not make a character. A thing that only answers with a dialogue is a prop. A mount stays a character in the rules, because it uses the actor's movement;
the inspector lists it as a vehicle.

**Composition, not a class.** A prop is a look and a box. Each thing it can do is one part that it has or has not: `Breakable`, `Loose` (new, step 2), a
dialogue, a seat, a switch, a script binding. No part needs a brain.

## Which rows move

| Rows | New kind |
|---|---|
| `arena_carrot`, `_daikon`, `_eggplant`, `_leek`, `_onion`, `_pepper`, `_cabbage`, `_cucumber`, `_dough`, `_udon_nest` | loose, breakable prop |
| `arena_pan_1` to `_3`, `arena_bell`, `arena_bellows` | prop that can be struck and does not break |
| `npc_news_board`, `npc_tavern_television`, `help_wanted_sign` | prop with a dialogue |
| `gram_reaper_basis_*` (4), `hylbert_basis_crystal*` (4) | prop that a script moves. Do these last, one boss at a time: read first how the boss script finds them |
| `london_taxicab`, `patrol_car`, `scout_ship_of_the_imagination`, `npc_new_car`, `npc_math_car` | stay; "Vehicles" in the inspector. `rescue_chicken` is an animal and stays in Characters |

`prop_like` is on two real characters also (`npc_art_mal9000`, `npc_neural_perceptron`). Remove the tag there. Do not sort by it.

## Steps

Each step is one commit. Step 1 needs no Rust and answers the confusion in the inspector.

### 1. The inspector sorts them

The character list included objects and vehicles. `340131f4d1` separates
26 objects and five vehicles from the cast. Only characters get a stand in
the Hall. The inspector tests check the groups and the review IDs. The Hall
tests check the generated rooms.

### 2–4. Loose objects, scripts and the Kitchen Arena

The Kitchen used a full actor for each ingredient. Loose objects now share
item motion and report each blow, including a blow on an unbreakable pan
(`935efb70f1`, `an_unbreakable_pan_reports_a_blow_without_spending_health`).
The room script reads `props` and uses `object_push`. Keep the push on the
same tick as the actor push.

1. **Kitchen.** `17df08e790` moved 15 rows to prop sheets. It kept the
   recoil, the pause on a hit and the last blow. The same 6,916 inputs
   gave the same four scores and verdict at tick 6,915 on both paths.
   The contest ended 36.9 to 19.0. See `dev_checks/the_kitchen_arena.rs`.
2. **Talking props.** `c714652948` lets a board open a dialogue without
   a body. Only the listener turns. See [conversation facing](people-who-talk-look-at-each-other.md).
   The market board (T314, maps `f41ec0b`) uses the prop hit system. A blow
   makes it recoil and strike once. The attacker can move clear. The board
   keeps its health and dialogue. Do not give it an actor body.
3. **The crystals and the basis nodes.** Only if the boss script gets simpler. Otherwise keep the `thing` role and write the reason in the row.

Delete each character row, its `pack.ron` line and its stand. A save does not matter (Jon, 2026-12-28).

### 5. The style

An interactable thing must be seen as one before the player touches it. The default, for Jon to look at:

| | Interactable | Scenery |
|---|---|---|
| Outline | the full ink line of the characters | no outer line, or a thin line in a darker tone of the fill |
| Contrast | full range, one bright accent | the middle of the range; no pure black or white |
| Colour | full saturation | about 80% (**tune**) |
| Motion | may move at rest: a glint, a sway | only wind |

- **Art role.** The inspector shows a difference between a declared role and
  use in a room. Set `PROP_ROLE` on a module or `prop_role` on a target to
  `interactable` or `scenery`. See renderer `e72eda31` and `test_categories.py`.
  Flat scenery and selected fixtures have roles. Set the role of other props
  when an artist next works on them. The shared pens still need the line and
  colour choices above.
- **A prop that is both** can use the same sheet in both places. Shade the
  copy that does not respond. Keep the copy that a body can use at full
  contrast. A named interaction selects its own prop, even across the room.
  A pickup in front of a picture does not make the picture respond.
  `3f2edc80da` checks this with two bells in
  `a_remote_control_keeps_its_own_picture_bright`.

The game uses `scenery_tint: (0.90, 0.90, 0.93)` in `data/game_look.ron`
(`09eba5c8b4`). White turns it off. Keep the tint off terrain, lamps and doors.
Jon accepted this setting for now after the Medium 2.5D comparison of Hobford,
the salt mine and Surprise Supplies (2026-12-30).

**Open.** Players must be able to tell which objects respond before they try
an action. The tint alone does not show this. Compare a cue that works without
colour, such as a distinct silhouette or a small movement at the point of use.
Check a room where similar objects have different uses. Jon has not selected
the next treatment.

## Traps

- A pickup, a chest and a door are interactable props in the inspector, and keep their own placements in the engine. Do not make one dispatcher for them
  ([actor monolith](actor-monolith-decomposition.md)).
- The `look` of a breakable must be a prop sheet. The food's sheets are published as character manifests: publish them as props, or add a row in `prop_sheets/noodle.ron` that names the same record.
- Do not derive the kind from a word in the name: `lampy_rider`, `living_statue` and the toaster of the Barrows are characters.

## Done when

The character list has only characters and mounts. A leek has no brain, no faction and no target. The arena plays as before. An author adds a new thrown food with one prop row.
