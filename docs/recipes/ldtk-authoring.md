---
status: current
last_verified: 2026-12-08
related_docs:
  - docs/concepts/ldtk-world-composition.md
  - docs/systems/ldtk-world-composition.md
  - docs/tools/ldtk-tools.md
---

# LDtk authoring

> [!IMPORTANT]
> **Join rooms with edge exits. The Sandbox may use doors between rooms.
> Use platforms for climbs.** Read the
> [level connection rules](../concepts/level-connections.md) before you
> add rooms or loading zones.

LDtk is Ambition's spatial source of truth. Use the editor or
`ambition_ldtk_tools`; do not hand-edit `.ldtk` JSON.

The main provider worlds currently live under
`game/ambition_content/assets/worlds/`. **One world file is one dimension**
(`data/worlds.ron` lists them): `dinosaur.ldtk`, `noodle.ldtk`, `evil.ldtk`,
`math.ldtk`, `science.ldtk`, `pirates_and_ninjas.ldtk` (pirates and ninjas), and so
on. `sandbox.ldtk` is the test bed (the hub, the test rooms, the halls): a new
room of a dimension goes in that dimension's file. Rooms join one room set, so a
`LoadingZone` leads to a room in any file by its id. A standalone demo has its
own files in its own crate.

To move a room, use `world move-levels <src> <dst> --level ROOM --dry-run`.
Repeat `--level` for rooms that must move together. For a new file, add
`--init --uid-base N` with an unused UID range above the source counter.
Remove `--dry-run` to apply. The tool moves the room IDs, scenery, generator
records and overrides together. It refuses cross-file entity references and
incompatible definitions.

Register a new world in the pack with a symlink and a `worlds.ron` entry.
Validate both files from the pack directory. Check the level roster and
update the baseline for the moved rooms. Run `level regenerate ROOM --dry-run`
for each generated room. Check that the generator uses the room's current
world for all writes, including paint and gate edits. Use `find_world` with
`directory=default_worlds_dir()` so these writes also work in a scratch copy.

Localize a room/entity contract before editing:

```bash
python scripts/agent_query.py "LDtk <room or entity type>"
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools --help
```

## Canonical workflows

`L` = `PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools`.
`--level` finds the world file; every command's `--help` lists its flags.

```bash
# Find, inspect, edit, review one entity. The query prints the room's owner
# and the selector the edit commands take; every edit prints its semantic diff.
$L entity query --level pirate_smugglers_tunnel --identifier MovingPlatform
$L entity probe --level pirate_smugglers_tunnel --iid MovingPlatform-901133 [--iid OTHER]
$L room view    --level pirate_smugglers_tunnel --around MovingPlatform-901133
$L entity move  --level pirate_smugglers_tunnel --iid BreakablePlatform-901510 --px 980 464 [--dry-run]
$L entity set-field --level L --iid I --set sweep_dx=400 --set speed=110
$L entity add   --level L --identifier DamageVolume --px X Y --size W H --set look=circular_saw_math
$L entity duplicate --level L --iid I --px X Y --set id=NEW ;  $L entity delete --level L --iid I
$L intgrid paint --level L --layer Climbable --value Ladder --px 112,0 --size 32,576

# Before placing art: is the look registered and published, how big, which anchors?
$L asset describe circular_saw_math      # or: asset describe --find saw

# A generator-made room (the query/describe line says `owner: generator ...`):
# change the generator script, then make that room alone, whole.
$L level regenerate math_mobius_mine [--dry-run]
# ...or take the room over in LDtk, after which its generator skips it.
$L level ownership adopt math_mobius_mine --ldtk game/ambition_content/assets/worlds/math.ldtk
```

`entity probe` and `room view` report facts (boxes, floors, headroom over a
mover's sweep, cells inside a box), never verdicts. A generator room's paint
belongs in its spec (`intgrid: (paint: [...])`, `district_kit.room(paint=...)`)
so `level regenerate` keeps it.

## Discover the vocabulary before you author

Most authored vocabulary in this project is typed `String`, and the legal values
live in a Rust parser. `PickupSpawn.kind`, `Prop.kind`,
`EnemySpawn.character_id` / `respawn`, `MaryOBlock.contents`,
`KinematicPath.mode`, `LoadingZone.activation`, `BreakablePlatform.trigger` —
the entity def tells you the field exists and nothing more. Do not guess and do
not copy `entity query`'s summary column, which truncates.

```bash
WORLD=game/ambition_demo_mary_o/authoring/worlds/mary_o.ldtk
# What can I place, which layers accept it, which fields, which enums —
# and a CENSUS of the values this world already authors for each field.
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools vocabulary list \
  --ldtk "$WORLD" --identifier EnemySpawn --docs
# Find missing fields and invalid enum choices in one level.
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools vocabulary check \
  --ldtk "$WORLD" --level mary_o_1_3
```

The vocabulary command reports what the chosen world actually authors; the
parser and converter remain the authority for accepted values. Schema
`validate` does not cover every converter precondition. For example, a placed
`EnemySpawn` without `character_id` can pass basic LDtk validation but fail
conversion. Use `vocabulary check` when editing authored entity fields.

## A placed actor starts on the ground: `EnemySpawn.grounding`

A placement box is seldom drawn exactly on its floor. The room planner moves
the box before it builds the body, so the body does not fall (and play a
landing sound) when the room starts. `EnemySpawn.grounding` states the rule for
one placement:

| value | where the body starts |
| --- | --- |
| blank or `Auto` | the character decides: a body that walks starts on the ground, a body that flies starts where it is placed |
| `Ground` | on the ground, for a flyer also |
| `Exact` | exactly where it is placed; use this for a body that must drop in |
| `Ceiling` | at the placed box with an adhesive crawler's feet toward the ceiling. Put the box against the underside of a solid surface. |

"On the ground" is the first surface under the box that a body can rest on: a
collision block, a moving platform where it starts, or a breakable platform. A
box whose lower half is in a surface is moved up onto it. The planner keeps the
placement where it is drawn when no surface is under it, when the box touches
a `GravityZone`, and for a rider (`mounted_on`). The search uses the placement
box, so draw the box as wide as the body where a ledge is near.

An `NpcSpawn` follows the `Auto` rule and has no field to override it. The rule
is `RoomSpec::settled_on_ground` and `placed_as_it_starts`
(`crates/ambition_platformer2d_construction/src/lib.rs`).

## A rope is as long as its `Prop` box

A `Prop` whose sheet is a column that tiles fills its box: the sheet's cap is
drawn at the top of the box, its end at the bottom, and its tile as many times
as fill the space between. The width of the box sets the scale of the art, and
the height of the box is the length. So one sheet gives a rope of any length:
make the box taller. The one sheet that tiles now is `cut_rope_rope` (the rope
of the cut-the-rope arena).

A sheet states its tile in its target (`column_tile`, the first row of the tile
and the row after its last), and the art must join itself there. See
`SheetRecord::column_tile` in `crates/ambition_sprite_sheet/src/lib.rs` and
`targets/props/cut_rope_rope.py` in the sprite renderer.

Each other `Prop` is one picture that is fitted inside its box, so a box that
is tall and narrow gives small art, not long art.

## Seat a prop on a slope

Draw a `Prop` box over the intended location. Set `support_surface` to
the `name` of a static surface in the room, or set it to `terrain` to
select a painted floor below the base mark. For example, the Fell uses
`drove_road_lower` for a group of rocks.

The two base points are the points where the art meets the ground. The
default is the bottom edge of the box. To use points inside the box, set
`support_base` to two normalized `x,y` points, left to right. For example,
`0.08,0.97;0.92,0.97` gives a base a short distance above the bottom.
The coordinates increase right and down. Use different y-values for a base
drawn at an angle. A `support_base` without a `support_surface` selects
`terrain`.

Room loading keeps the base midpoint's x-coordinate and fits both points
to one upward-facing segment. Move the box or shorten the base if it
extends past a join. The fitted pose is for scenery. Use separate
authored geometry where a piece of scenery needs collision.

Fantasy has both fields. Add them to a project's existing `Prop` definition
with the LDtk tool when the project needs them.

```sh
ambition-ldtk-tools def update-entity Prop path/to/world.ldtk \
  --add-field support_surface:String --add-field support_base:String --in-place
```

## ⛔ `area create` DROPS the name of a static-collision entity

`Solid`, `OneWayPlatform`, `BlinkWall` and `HazardBlock` in an `area create`
spec are **lowered into IntGrid cells**, and `int_grid_value_to_block` names an
IntGrid-derived block `"ldtk solid"` / `"ldtk one-way"`. The author's `name` is
gone. The command reports `lowered N static-collision entities into M IntGrid
cells`; it does not say a name went with them.

That matters because **names are load-bearing**. Mary-O dresses its flagpole by
name (`goal_pole`, `goal_pole_knob`, `goal_pole_banner` in
`game/ambition_demo_mary_o/src/lib.rs`) and `authored_pole` PANICS on a room
with no `goal_pole` block. (Its cellar masonry is no longer named: a `Solid`
says its colour in its `color` field.) Author those in a **second pass** with
`entity add`, which does not lower:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools area create \
  tools/ambition_ldtk_tools/specs/<area>.ron --ldtk "$WORLD" --replace-existing
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools entity add \
  tools/ambition_ldtk_tools/specs/<area>_named_blocks.yaml --ldtk "$WORLD" --in-place
```

⚠ **order matters and `--replace-existing` is destructive**: regenerating the
area wipes the second pass, so re-run `entity add` after every `area create`.
Worked example: `apply` in `game/ambition_demo_mary_o/tools/mary_o_level.py`,
which runs the two passes for each Mary-O level.

## A built structure is cells, not a prop

A gallery, a stair, a catwalk or a scaffold has two parts:

- Its walks: `OneWayPlatform` or `Solid` cells on the `Collision` layer.
- What holds them up and keeps a body on them: cells of the `Structure`
  IntGrid layer, 1 = Post, 2 = Beam, 3 = Rail. No body touches these cells.
  The room's theme draws each one in its own build (timber, steel, stone,
  cane): `terrain/fixtures.py`, `structure_post`, `structure_beam` and
  `structure_rail`.

Do not draw a structure as a `Prop` over its walks: the picture and the walks
drift apart when a walk moves. `scripts/checks/check_props_over_walks.py`
fails on a new prop kind whose box holds walk tops or ladder cells. Its list,
`scripts/checks/props_over_walks.txt`, gives the class of each kind that
does so now: `scenery` stays a prop (a building whose roof is a walk, a
ship, a rock, a sign), `converted` is cells now and must not come back.

Three ways to author the cells:

- In LDtk, paint the `Structure` layer by hand.
- In an area spec, put a `Supports` box: `area create` gives each one-way walk
  in it, and each solid deck at most two cells thick, posts down to the
  ground, a brace between high posts and a railing along a high walk
  (`ambition_ldtk_tools/area/structure.py`, `derive_supports`). The helper
  is `district_kit.supports(x, y, w, h, rails=True, clip=False)`.
  - A post starts at the top of its deck, behind it, so it meets the deck
    in each skin.
  - A sloped walk is a `SurfaceChain`: a chain in the box gets posts too.
    A chain with `fill: true` is the top of the ground: a post stops on it
    and it gets no posts.
  - With `clip`, only the part of a walk in the box is built: use it for a
    deck that runs on into a roof drawn by a prop.
- For exact placement, put the cells in the spec's
  `intgrid: (structure: [...])` (`area.structure.trestle`, `post`, `beam`,
  `intgrid_ron`). A deck that hangs (a rack from a beam, stalls under a
  vault) has hanger posts from above, not posts down to the ground.
- For a room owned in LDtk, rebuild a prop as cells:
  `python -m ambition_ldtk_tools.structure_migrate --ldtk WORLD --kind KIND`.
  `--show-chains` makes the room draw a chain that the prop drew
  (`visual: "none"`).

A sign, a crane, a lamp or a painting on a structure stays a small prop of
its own: move its drawing into a `Piece` with a tight frame.

Depth: the top of a post, in the walk it holds up, draws behind the room's
blocks, so the deck covers it. The rest of the post, the braces and the
railings draw in front of every prop, as a door does: a house front must not
hide what the player stands on. A walk itself (a block, a chain) draws behind
the props that are not backdrops. A picture of a whole wall in front of a
walk hides it: give the wall `backdrop: true` in its row in `data/prop_sheets/`.

## Paint a room

Paint tiles in LDtk and the game draws them. Collision does not change: the `Collision` cells are the truth.

1. Add a tileset from a PNG in the game's asset folder. The path in the map must stay in that folder.
2. Paint. The place of a layer is from this table:

   | Layer | Drawn |
   | --- | --- |
   | `Collision` with rules, or an `AutoLayer` | The ground, behind bodies |
   | `Tiles` below the entity layer, or in a map with no entity layer | The ground, behind bodies |
   | `Tiles` above the entity layer, or a tag `front` | In front of bodies, fixed in the room |
   | A tag `back` | A wall behind doors and ladders |
   | A parallax factor over 0 | Far away: it moves with the camera of each view, as in the editor |

3. Save. The next start shows it.

- The paint takes the place of the default look of a block, a slope or a ladder when it covers **all** of it. Else the default look stays below the paint, so
  no wall is invisible by accident.
- The level field `painted_ground` changes that: `only` draws no default look of ground in this room, `under` always keeps it below the paint.
- Paint only ground that stays. A tile over a brick that breaks is still there when the brick is gone.
- The tags are on the layer definition in LDtk (`uiFilterTags`). A tag wins over the parallax factor, and that wins over the order. The tag `editor` = never drawn
  in the game. A tag `smooth` on the tileset = a linear filter.
- A layer in front of bodies has no parallax: its factor is not used, and the log says so.
- Only ground takes the place of a default look. A wall or a front layer never does.
- A tileset that does not load is named in the log, and the room keeps its default look. `validate` names a picture that is not there. A package takes the
  picture with it, and a release package refuses a map whose picture is absent.
- LDtk works out auto tiles when a person saves. Our tools do the same for a map that they write (`ldtk/auto_tiles.py`), except for a layer with a rule of chance.

The order of depth in the plane view:

| Place | z | Between |
| --- | --- | --- |
| Far (parallax) | -14.0 | The backdrop of the room, and water and motes |
| `back` | -0.9 | Motes, and the earth of a line |
| Ground | 2.5 | The theme's skin and turf, and the scenery |
| `front` | 26.0 | Bodies, and front scenery, effects and labels |

- Each peer and each guest reads the paint from its own copy of the map. Paint is not in
  the fingerprint of a room.
- Not supported: the alpha of one tile, animated tiles, a front layer that fades when a
  body goes behind it, light maps, and levels in separate files.

For the first map of a new game, with these layers and the rules for its ground:

```sh
python -m ambition_sprite2d_renderer sheet starter_tileset --output-dir /tmp/starter
python -m ambition_ldtk_tools world starter mygame/worlds/cave.ldtk --tileset /tmp/starter/starter_tileset.png
```

The picture is copied beside the map and is yours: draw over it.

## Keys, doors and levers

To place the same group many times, write it one time: [object templates](../sdk/object-templates.md).

A door that a key opens is two entities and no code.

- For a key that goes in the inventory, set the pickup's `kind` or the
  chest's `reward` to `item:<item catalog id>`. Set the door's `gated_by`
  field to `inventory.holds <item catalog id>`.
- The key: a `PickupSpawn` with `kind: "flag:<flag>"` and `respawn: "Never"`.
  `sprite` names the prop sheet that draws it. The player reads "picked up
  <name>".
- The door: a `LockWall` with `gated_by: "<flag>"`. It is solid until the
  flag is set. `look` names the prop sheet that draws it over its box; a
  sheet that is a column that tiles fills a wall of any height. With no
  `look` it is the lock wall tile. A `LockWall` needs an `id`. A wall that
  opens while the player is in the room slides up into its lintel, so put
  solid wall over each door.
- The way into a boss's room: a `LockWall` over the `EdgeExit` zone, in the
  same column, with `gated_by: "boss.at_rest <placement>"`. It is open while
  the boss sleeps and after the boss falls. While a gate stands in an exit,
  no body goes through that exit.
- Do not put a door where it holds water back: water does not flow, so the
  door would open on water that stays where it is. Put a pool in a pit.

A secret wall that the player breaks with hits is a `BreakablePlatform` with
`collision: "Solid"`, `trigger: "OnHit"`, `max_hp` hits and
`respawn: "Persistent"`: it stays broken for good, and the save remembers it.
It needs an `id` that is unique in the world file, because the save keys it by
that id (an LDtk iid changes each time a generator makes the room again).
`look` names the prop sheet that draws it while it stands; it darkens as it
takes hits. The generator kit writes one with
`district_kit.breakable_wall(id, x, y, w, h, look=..., hp=...)`.

A `ChestSpawn` takes a `look` too: the prop sheet that draws it (a crate, a
purse) over its box, opened or not, in place of the generic chest. A world
whose `ChestSpawn` def has no `look` field drops the value on apply: add the
field with `def upsert-entity` (the intro world's def has it).

`gated_by` is a condition line. A bare value is a flag. A first token with a
dot is a condition with its arguments: `world.switch_on <switch id>` (a lever
that is on), `encounter.cleared <encounter id>`, `inventory.holds <item>`.
The first word `not` turns the gate round: `not world.switch_on wheel` is a
wall that stands while the lever is on. One lever can then open one gate and
shut another.

A `Switch` with `action: "ToggleFlag"` is a lever: each press turns it. A
press of any switch also sets the flag `switch_<id>_used` for good, which is
the gate of a thing that stays done (a bell that was rung).

A room has one fight at most (`EncounterTrigger`). Its wall is the room's
`LockWall` that has no `gated_by`. Give the fight a `Switch` with
`target_encounter`: a fight with no switch starts again each time a body
enters its trigger.

The player flies and blinks. A way is shut only by solid wall round the door:
check each way round it. The worked example is the Noodly Temple
(`game/ambition_map_assets/ambition_content/generators/noodly_temple/`): `make_specs.py` writes its
rooms and `check_temple.py` proves that the level can be finished and that no
place in it is a trap.

## A second instance of a room

`level clone` copies a whole room under a new identifier with fresh ids: its
IntGrid, its entities and fields, its level fields, every EntityRef inside it
re-pointed at its copy, and its `activeArea` its own. Then make what must be
unique unique (door ids, a boss's `encounter_id`) with `entity set-field`,
and point doors at it. The Hall of Bosses' practice arenas were made this way
(`hall_mockingbird_arena`, `hall_warden_arena`; level field `practice`).

```bash
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools level clone \
  mockingbird_arena mockingbird_practice --world-x 1984 --world-y 1424 \
  --ldtk game/ambition_map_assets/ambition_content/worlds/pirates_and_ninjas.ldtk --in-place
```

The source room must be in the `--ldtk` file, and the copy goes into the same
file.

## Room music

A level's `music_track` is what plays in it, and its `fight_music_track` is what
plays while a fight is on in it. See [`room-music.md`](room-music.md) for the
priority order and the command that sets either field.

## Room entry cutscene

A level's `entry_cutscene` names the cutscene that plays the first time its
room becomes live. The script must be in the cutscene library, and its seen
flag stops a second play. Only one level of an active area can set it: the area
merge keeps the first value. Content validation refuses an unknown script and
a second value in one area.

The scripts are content too: Ambition's are in
`game/ambition_content/assets/data/cutscenes/*.ron` (schema
`cutscene_library`), which the content compiler checks and merges into one
library.

```bash
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools level set-field \
  --ldtk game/ambition_content/assets/worlds/sandbox.ldtk --in-place \
  --level cutscene_lab --set entry_cutscene=cutscene_lab_intro
```

## A command while the room is live

A level's `while_live` is one authored command line, in the vocabulary a
`Switch`'s `on_activate` uses. It is asked for on each tick while the room is
live, so the verb must do nothing when its work is done. `encounter.start`
is such a verb: it starts an inactive encounter and ignores one in any other
phase. The Noether Chamber (`symmetry_room`) starts its puzzle this way:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python3 -m ambition_ldtk_tools level set-field \
  --ldtk game/ambition_content/assets/worlds/sandbox.ldtk --in-place \
  --level symmetry_room --set "while_live=encounter.start encounter:symmetry_attunement"
```

A line that does not prepare against the composed command catalog is dropped
with a warning that names the room.

## Safe manual edit loop

```bash
WORLD=game/ambition_content/assets/worlds/<world>.ldtk
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools doctor "$WORLD"
# Edit and save in LDtk.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools repair "$WORLD" --in-place --backup
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools roundtrip "$WORLD"
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools validate "$WORLD"
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic HEAD:"$WORLD" "$WORLD"
```

The last command prints a verdict: `noise_only`, `changed` or `ambiguous`.
If the file changed and you do not know why, follow
[the semantic diff recipe](../../tools/ambition_ldtk_tools/README.md#when-an-ldtk-file-changed-and-you-do-not-know-why).

Entity and IntGrid edits write the file unless you pass `--dry-run` or
`--output PATH`; they keep LDtk's cached fields as part of the edit, so no
`repair` is needed after them. The loop above is for edits made in the editor.

## Spec-driven area creation

Specs live under `tools/ambition_ldtk_tools/specs/`.

```bash
SPEC=tools/ambition_ldtk_tools/specs/<area>.yaml

PYTHONPATH=tools/ambition_ldtk_tools \
  python -m ambition_ldtk_tools.area_authoring "$SPEC" --dry-run

# Apply to the spec/default target; make a backup when editing in place.
PYTHONPATH=tools/ambition_ldtk_tools \
  python -m ambition_ldtk_tools.area_authoring "$SPEC" --backup
```

Use `--output /tmp/review.ldtk` for a non-destructive review file and
`--replace-existing` only for a spec-owned generated level.


## Moving platforms and kinematic world objects

Moving platforms are authored in LDtk. The converter lowers position and size,
`speed`, horizontal `sweep_dx`, a referenced `KinematicPath`, and vertical
wrapping fields such as `loop_dy` and `loop_min_y` into `MovingPlatformSpec`.

A `KinematicPath` point can carry a wait: `x,y,seconds`. The platform slows
down to that point, stands there and pulls away. For a train, use the mode
`Timetable` (a loop) or `Shuttle` (out and back): the day clock then says where
it is, so each room that shows the line agrees. Give each car a copy of the
path moved by its place in the train, and the same name in each room: a train
that was stopped or delayed goes on in the next room from where it was
(`TrainsSeen`), and a rider keeps it.

A conveyor belt is a surface, not a moving platform. Give a `Solid` or a
`OneWayPlatform` the Float field `belt_speed`, in px/s, positive to the right.
The surface then stays an entity, and it carries what stands on it
(`Block::drag`). Set the speed that the picture draws: 56 px in 8 frames of
70 ms is 100 px/s. A belt that is seen to move must move a body at the speed
that is seen. A belt that does not move a body must be a still picture.

To put a person on such a car, draw the `NpcSpawn` on the car's box and set
`rides` to the car's id. The body starts on the car, wherever the train is.
`pose` is the row that it holds (a passenger who sits: `chair_sit_idle`) and
`facing` the way that it looks. Put the same character in each room's copy of
the car: a conversation then goes on across the room edge.

Open work is in
[`../planning/engine/ldtk-authoring-and-world-tools.md`](../planning/engine/ldtk-authoring-and-world-tools.md)
and
[`../planning/engine/kinematic-world-objects.md`](../planning/engine/kinematic-world-objects.md).

## A car with end doors

Put a `Cabin` box between the underside of the roof and the top of the
floor. Its left and right edges are the door lines. Give it an `id` and
set `doors` to `Left`, `Right` or `Both`.

For a moving car, set `rides` to the ID of the platform that carries the
picture. Place the box relative to that platform in the editor. Set
`floor` and `roof` to the IDs of the two platforms. Give the roof a
one-way surface. Give each platform a unique name in the room.
Use a separate one-way platform for each gangway. Its top must meet
the floor at the door. A gangway can serve two cars.

For a stationary car, leave `rides` empty. Give the cabin the same ID
as the name of the prop that carries its cover. Leave `floor` empty if
the room floor supports bodies on both sides of the wall. Leave `roof`
empty if the room already has a solid roof.

See `train` in `generators/frontier/rail_line.py` and `tail_cars` in
`generators/frontier/make_specs.py` in the map repository.

## Placement discipline

Read [`../concepts/llm-spatial-authoring-discipline.md`](../concepts/llm-spatial-authoring-discipline.md).
Place an object according to its purpose and the live geometry, not a guessed
coordinate. Useful read-only tools include entity query/check, IntGrid query,
door free-spots, and geometry rendering.

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools entity query --help
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools entity check --help
cargo run -p ambition_app_tools --features game --bin render_room_geometry -- <ROOM_ID>
```

### Hazards

- The `look` of a `DamageVolume` fills its box (`spawn_feature_look`). To correct
  the fit, crop the art or move the volume. Do not resize the box: that
  stretches the picture.
- The path of a moving hazard names centers, not top-left corners. Examine the
  whole area that it sweeps, and leave a refuge.
- The box hurts while it is enabled, whatever the picture shows. A head that
  goes back must hide behind solid ground. Do not use an empty frame to mean
  "safe".
- A turning picture does not turn the box. Wind art exerts no wind.
- Do not give a hazard a box as large as a wave, a cloud or a thin stem.
- Do not block the only route, a door, a spawn or a story stop. A gap beside a
  hazard in a side-view room is not a detour.

## Representation rules

- Static collision/hazards use the canonical IntGrid vocabulary.
- Use entities for authored objects that carry identity, fields, behavior, paths,
  or dynamic lifecycle.
- Loading zones need a valid reciprocal destination and safe arrival geometry.
- Provider-stable IDs, not Bevy `Entity` values, connect authored content.
- A tool-generated diff must remain understandable in LDtk and in semantic diff
  output.

## Validate the changed room

Run `doctor` and inspect the semantic diff for authored geometry changes:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools doctor "$WORLD"
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic HEAD:"$WORLD" "$WORLD"
```

If you changed loader semantics or transition behavior, exercise the affected
room through the real provider/runtime path. See
[`headless-room-verification.md`](headless-room-verification.md). Do not run
unrelated room test families for a content-only edit.

## ⛔ A regenerated `.ldtk` silently drops levels its specs do not know

A world generator script rebuilds the whole world from the specs it knows. A level
authored by another road (`area create` + `entity add`) is not in those specs, so
a regenerate writes a valid world without it. `doctor`, `roundtrip` and the
schema checks all stay green. A dropped level also leaves a dangling `next_room`
successor.

Before you merge any `.ldtk` change, count the levels on both sides. World files
live in the `game/ambition_map_assets` submodule, so run this inside it:

```bash
git -C game/ambition_map_assets show <ref>:ambition_demo_mary_o/worlds/mary_o.ldtk | python3 -c "
import json,sys; print([l['identifier'] for l in json.load(sys.stdin)['levels']])"
```

Prefer re-applying the semantic change over merging the file. Re-author a field
def and its instances onto the current world with `level add-field-def` /
`entity set-field`.
