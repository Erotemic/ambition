---
status: current
last_verified: 2026-12-18
related_docs:
  - docs/recipes/ldtk-authoring.md
  - docs/recipes/composable-backdrops.md
  - docs/recipes/headless-room-verification.md
  - docs/systems/parallax-backgrounds.md
  - docs/concepts/level-connections.md
---

# Add a room to a world

A room is generated code. You write a room function in the world's generator.
The generator writes the LDtk level. Do not edit the `.ldtk` file by hand.

Read the [level connection rules](../concepts/level-connections.md) first.
Join rooms with edge exits and platforms. Use a door for a threshold only.

## 1. Find the world and its generator

One world file is one dimension. Find the generator that owns the district:

```bash
python scripts/agent_query.py "generator <district or room words>"
ls game/ambition_map_assets/ambition_content/generators/
```

Each generator is `generators/<district>/make_specs.py`. It imports helpers
from `tools/ambition_ldtk_tools/specs/district_kit.py`.

## 2. Write the room function

Copy a nearby room function as your model. Use the district kit helpers:

| Helper | Use |
| --- | --- |
| `room(rid, entities, *, at, size, biome, music, bg, ...)` | The level itself |
| `solid(name, x, y, w, h)` | A collision block |
| `ledge(name, x, y, w)` | A one-way platform |
| `door(zone, name, x, floor, to_room, to_zone, ...)` | A threshold connection |
| `edge(zone, name, x, floor, to_room, to_zone, ...)` | An edge-exit connection |
| `start(rid, x, floor)` | The player start point |
| `resident(character, dialogue, x, floor, ...)` | A character that lives in the room |
| `sign(name, x, y, text, ...)` | A readable sign |
| `prop(name, kind, x, y, w, h, ...)` | Furniture or scenery on the play plane |
| `entity(etype, x, y, w, h, **fields)` | Any other LDtk entity |

Add the room to the world's room list so the generator emits it.

## 3. Choose the look: outdoor or enclosed

Every room sets two look fields: `parallax_theme` and `bg`.

- **An outdoor room** keeps the biome theme (for example `pirates_and_ninjas`).
  It shows the biome sky and ground.
- **An enclosed building** (an interior) sets `parallax_theme` to an interior
  dressing skin and `bg` to a dark fill. The skin gives the floor, walls and
  ceiling interior art. The dark fill shows through any gap.

Read [room scenery](../systems/parallax-backgrounds.md#interior-rooms-and-dressing-skins)
for how a dressing skin resolves and how to make one that reuses published
tile art.

Place furniture as **props** on the play plane. Do not put furniture on a
backdrop card. A backdrop card is deep background art, so furniture on a card
draws far behind the player. See
[composable backdrops](composable-backdrops.md).

Seat a prop on the floor: set `y` to `floor - h`, so the bottom edge of the
prop is on the floor line. Take `w` and `h` from the prop's published body
box, in room units. `tools/ambition_ldtk_tools/specs/district_scenery.py`
reads that box from the published sheet. Props do not collide. An actor walks
through a prop. Set `draw="Structure"` to draw the prop behind the actors'
bodies. The `draw` field is not in every world's `Prop` definition; see
Troubleshooting.

## 4. Add connections

Join the room to its neighbours with edge exits or platforms. A door is for a
threshold, such as a building entry or an overworld entrance. See
[level connections](../concepts/level-connections.md).

## 5. Add characters and dialogue

Use `resident(character, dialogue, x, floor, ...)` for a character who lives in
the room. The `character` name is the character's content id. The `dialogue`
name is the dialogue group. Add the character to the game's character catalog
and author its dialogue as its own modules. See
[dialogue authoring](dialogue-authoring.md) and
[character discovery](character-discovery.md).

## 6. Regenerate the world

Run the generator with `--apply`. Use `--rooms=` to regenerate only the rooms
you changed:

```bash
uv run --project tools/ambition_ldtk_tools python \
  game/ambition_map_assets/ambition_content/generators/<district>/make_specs.py \
  --apply --rooms=<room1>,<room2>
```

Without `--rooms=` the generator rebuilds every room in the world. If the
generator refuses, fix the code. Do not edit the LDtk to work around a refusal.

⚠ **Two generators ignore `--rooms=` and replace every room they make:**
`noodly_temple` and `hall_of_biomes`. They do not use `make_rooms` from
`tools/ambition_ldtk_tools/specs/district_kit.py`, which reads the option.

A generator writes its rooms into the world file one at a time, and the kit
repairs and validates the world after the last room. A failed run can leave
some rooms written. To change one room safely, use `level regenerate`. It runs
the generator on a scratch copy of the worlds and installs nothing if another
room changes:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools \
  level regenerate <room>
```

⚠ Do not use `level regenerate` for a `hall_of_biomes` room. That generator
always writes the real `sandbox.ldtk`, not the scratch copy.

## 7. Verify

Run the checks that cover your change:

```bash
# The authored fields and layout are what you intended:
WORLD=game/ambition_content/assets/worlds/<world>.ldtk
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic \
  HEAD:"$WORLD" "$WORLD"

# Rooms do not overlap and edge exits line up. Give the file name only. Read
# the findings: the exit status is always 0.
python tools/ambition_ldtk_tools/specs/check_flat_map.py <world>.ldtk

# The content pack compiles and validates:
cargo test -p ambition_content --lib content_validation

# Look at the room:
cargo run -p ambition_app_tools --features game --bin capture_scene -- \
  <room id> player <output.png>
```

See [headless room verification](headless-room-verification.md) for gameplay
checks.

## Troubleshooting

- **"level field not defined"** — the field is not in the world's LDtk
  definitions. Not every world defines every field; `darkness` and `ambient`
  are not in every world. Use a field the world defines, or add the definition
  with `ambition_ldtk_tools level add-field-def`.
- **An entity field is not in the world's definition** — entity definitions
  differ between worlds. The `Prop` definitions are a common case: `draw` and
  `scenery_depth` are not in every world. Check the world's definition before
  you author the field. Add it with
  `ambition_ldtk_tools def update-entity <Entity> <world> --add-field name:type:`
  or `--add-enum-field name:Enum:value1|value2:`. A generator that needs the
  field should add it in its own `--apply` step, behind an "already" check, so
  a re-run does not fail. Do not hand-edit the `.ldtk` definitions.
- **A validation error in a room you did not change** — a bad entity in your
  new room can make the validator report other rooms. Check your own room's
  entity bounds first. An entity must sit inside the room rectangle.