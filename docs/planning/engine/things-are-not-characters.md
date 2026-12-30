# Things are not characters

**Status:** plan, 2026-12-29. Nothing is built.
**Jon asked:** a leek, a bell pepper, udon and a message board are in the character list of the asset inspector. They "should definitely not run all the systems that characters
run". Sort props as interactable or static, in the inspector first. "It's going to be important for style too."
**Method:** read from source at `a0c10553c5`. Nothing was built or run. A percentage is the confidence in a statement.

## Why they are characters now

A script can make two kinds of thing: an actor (`create_actors`) or a breakable (`create_breakables`). Only an actor can be thrown, so the food of the
Kitchen Arena is an actor (95%). A board that talks is an actor because dialogue hangs on `InteractionKindSpec::Npc` (85%).

The cost: each leek is built by `EnemyActorBundle`. It gets a disposition, a faction, a target, a kit, an aggression record and a motion model. To hide what it is, its row says
"stand still", "peaceful", no nameplate, aggro 0. The Hall of Characters also gives it a stand.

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

`tools/ambition_editor/asset_index/categories.py`:

- Replace `("props", "Props")` by `("interactables", "Interactable props")` and `("scenery", "Scenery")`, and add `("vehicles", "Vehicles")` after Characters.
- **Derive the kind; do not ask an author for it.** A prop is interactable if at least one of these is true:
  1. a placement other than `Prop` or a scenery card names it: the `look` or `sprite` of a `Breakable`, `Chest`, `Hazard`, `Pickup` or `LockWall`, or an `Interactable` with `prop`;
  2. its row in `prop_sheets/*.ron` has `integrated_control`, or its sheet marks a seat or a bed;
  3. a script or a rule file gives it as the `look` of a created breakable.
  Everything else is scenery. The index has the placements and the uses already (`usage.py`, `breakable_sounds.py`).
- Until step 4 moves the rows, a character row with `cast: (roles: {"kind": ["thing"]})` is listed under Interactable props, and with `["vehicle"]` under Vehicles. `cast.roles` exists and takes any
  group, so this needs no schema change. Add it to the rows of the table above.
- **Show a prop that is both.** The same sheet can be a breakable in one room and scenery in another (`noodle_terrain_sugar_crystal_cluster` is a pogo orb in the salt mine). List it under
  Interactable props with the line "Also scenery in: <rooms>". Step 5 needs that list.
- The Characters page, its coverage report ("missing death") and `hall_category` in `cast.py` skip rows with `kind: thing`, so nobody is asked to draw a death for a pan. Take their stands out of
  `hall_of_characters_area.ron` with its generator.
- Update `docs/tools/asset-inspector.md`, and the uses of the key `props` in the page's code, `reviews.py` and `triage.py`. A saved review keys on the asset, so check that no review is lost.

Tests, beside the others in `tests/test_asset_index.py`: a sheet that a breakable names is interactable; the same sheet with only a card is scenery; a sheet with both has the "also" line; `arena_leek` is not in Characters.

### 2. A breakable can be loose

`BreakableNode` (`crates/ambition_world_port/src/breakables.rs`) gets `loose: Option<Loose>`:

```rust
pub struct Loose { pub mass: f32, pub bounce: f32, pub gravity: f32 }   // gravity 1.0 is the room's
```

- With it, the object has `BodyKinematics` and a `SweepSample`, moves by the motion of `GroundItem` (`ambition_held_items/src/motion.rs`: gravity, sweep, rest on the floor), and adds no block to the
  collision world. Move that motion to a shared place and give it to both. Do not write a second one.
- `health: 0` is not valid now. Add `unbreakable: bool`: a blow is counted and does no damage. The dough, the pans, the bell and the bellows use it in place of 9,999 health.
- The motion and the last blow are rollback state. Register them with the breakable's rows.

### 3. Scripts can push it and see it

- A request `object_push {object, velocity}`: the same result as `actor.push`, for the caller's own creation.
- A room script reads `props`, a list beside `bodies`: `key`, `object`, `position`, `size`, `alive`, `on_ground`, `struck_recently`. These are the fields that `kitchen_arena.rhai` reads from a food now.
- A push must act on the tick on which `actor.push` acts, or the arcs of the arena change.

Tests: a loose breakable falls, rests, is cut by one blow, and gives the same path after a rewind; a struck pan sets `struck_recently` and keeps its health; a loose prop never stops a body.

### 4. Move the rows

One commit for each group, in this order:

1. **Food and kitchen things.** In `kitchen_arena.rhai`, `create` asks for `create_breakables` with the food's sheet as `look`, `body_of` reads `props`, and `actor.push` becomes `object_push`. The halves use
   `fracture: "sever"`. Before the change, record one full contest with fixed inputs; after it, the scores must be the same. `dev_checks/the_kitchen_arena.rs` covers the rounds.
   A food is `allegiance: "enemy"` now so that a blow finds it, and it is probably a target for a companion's brain also. As a prop it is not. Look at each round for a cook who was meant to be drawn to food.
2. **Things that talk.** Add `InteractionKindSpec::Talk { dialogue_id }`, with `prop` set to the board. It opens the dialogue with the display name as its speaker and no body: nobody turns, and no talking row plays.
   The rules of [people who talk](people-who-talk-look-at-each-other.md) apply to the player only. The spoken lines (`barks`) of the board go to its dialogue.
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

- **In the art:** each prop target in the sprite renderer states `role: interactable` or `role: scenery`, and the shared draw functions take the line and the range from it. The inspector shows a prop whose stated role and
  derived kind differ. Draw new props by the rule; draw the old ones again only when somebody works on them.
- **A prop that is both** gets the interactable art. Its scenery cards need another sheet, or a player will strike a crystal that does not answer.
- **In the engine, at once and with no new art:** `PropSheets` gets a tint for a card or prop of the kind scenery, from the game's look settings: `scenery_tint: (0.90, 0.90, 0.93)` (**tune**; white turns it off). A sprite's
  colour does this with no shader. Do not tint terrain, lamps or doors.
- First make stills of three rooms, before and after: a Hobford street, the salt mine and Surprise Supplies. Jon chooses. Do not redraw a sheet before that.

## Traps

- A pickup, a chest and a door are interactable props in the inspector, and keep their own placements in the engine. Do not make one dispatcher for them
  ([actor monolith](actor-monolith-decomposition.md)).
- The `look` of a breakable must be a prop sheet. The food's sheets are published as character manifests: publish them as props, or add a row in `prop_sheets/noodle.ron` that names the same record.
- Do not derive the kind from a word in the name: `lampy_rider`, `living_statue` and the toaster of the Barrows are characters.

## Done when

The character list has only characters and mounts. A leek has no brain, no faction and no target. The arena plays as before. An author adds a new thrown food with one prop row.
