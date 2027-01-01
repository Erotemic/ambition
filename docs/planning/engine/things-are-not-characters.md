# Things are not characters

**State:** the inspector, the talking props and the Kitchen Arena use these groups. The visual cue is
[open](#5-the-style).
**Jon asked:** a leek, a bell pepper, udon and a message board are in the character list of the asset inspector. They "should definitely not run all the systems that characters
run". Sort props as interactable or static, in the inspector first. "It's going to be important for style too."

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

## Rules

- A loose object shares item motion and reports each blow, also a blow on a pan that does not break.
  The room script reads `props` and uses `object_push`, on the same tick as the push of an actor.
- A board opens a dialogue with no body. Only the listener turns
  ([who looks at whom](../../systems/conversations.md#who-looks-at-whom)). A blow makes it recoil and strike one
  time. It keeps its health and its dialogue. Do not give it an actor body.
- `london_taxicab`, `patrol_car`, `scout_ship_of_the_imagination`, `npc_new_car` and `npc_math_car` are vehicles in the
  inspector. `rescue_chicken` is an animal and stays a character.
- `gram_reaper_basis_*` and `hylbert_basis_crystal*` stay in the role `thing`. Move them only if the boss script
  gets simpler.
- When a row moves, delete the character row, its `pack.ron` line and its stand. A save does not matter (Jon,
  2026-12-28).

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
  `interactable` or `scenery`. See `test_categories.py`.
  Set the role of other props
  when an artist next works on them. The shared pens still need the line and
  colour choices above.
- **A prop that is both** can use the same sheet in both places. Shade the
  copy that does not respond. Keep the copy that a body can use at full
  contrast. A named interaction selects its own prop, even across the room.
  A pickup in front of a picture does not make the picture respond.
  The check is
  `a_remote_control_keeps_its_own_picture_bright`.

The game uses `scenery_tint: (0.90, 0.90, 0.93)` in `data/game_look.ron`.
White turns it off. Keep the tint off terrain, lamps and doors.
Jon accepted this setting for now (2026-12-30).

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
