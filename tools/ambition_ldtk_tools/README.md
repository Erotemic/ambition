# Ambition LDtk Tools

> [!IMPORTANT]
> **Use edge exits between adjacent rooms. The Sandbox may use doors between
> rooms. Use platforms for climbs.** Read the
> [level connection rules](../../docs/concepts/level-connections.md) before
> you lay out a level or add a loading zone.

Modal CLI for editing, validating, and repairing the Ambition `sandbox.ldtk` world. Agents should not hand-edit LDtk JSON; use this package so mutations are repaired and validated before write.

Run commands from the repository root with the package directory on `PYTHONPATH`:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools <subcommand> ...
```

## Common commands

Routine room work (find, probe, edit, regenerate one room, describe a look):
[canonical workflows](../../docs/recipes/ldtk-authoring.md#canonical-workflows).

```bash
# Validate gameplay/editor contracts without mutating the file.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools validate \
  game/ambition_content/assets/worlds/sandbox.ldtk

# Check whether the package repair pass would change the file.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools roundtrip \
  game/ambition_content/assets/worlds/sandbox.ldtk

# Run roundtrip + validate.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools doctor \
  game/ambition_content/assets/worlds/sandbox.ldtk

# Repair in place, then inspect the diff before committing.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools repair \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --in-place
git diff -- game/ambition_content/assets/worlds/sandbox.ldtk

# Schema helpers.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools schema fetch
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools schema validate \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --schema tools/ambition_ldtk_tools/schemas/ldtk/JSON_SCHEMA.json \
  --require-schema

# Authoring helpers.
# An area spec is RON; `specs/dark_room_area.ron` is an example.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools area create \
  <new_area>.ron --dry-run
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools area create \
  <new_area>.ron
# Regenerate an existing spec-owned level in place (remove --dry-run to write).
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools area create \
  tools/ambition_ldtk_tools/specs/dark_room_area.ron \
  --replace-existing --dry-run
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools entity add \
  tools/ambition_ldtk_tools/specs/examples/companion_dog_central_hub_basement.yaml \
  --dry-run   # a batch spec; or --level/--identifier/--px flags
# `specs/examples/moving_platform_def.yaml` shows the format of a definition spec.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools def register-entity \
  <new_entities>.yaml \
  --in-place

# Once a noun EXISTS, `register-entity` refuses it — that refusal is what stops
# an accidental clobber. To make its definition match a spec again (new field,
# moved default, wider box) use `upsert-entity`: it keeps the entity's uid and
# each field's uid, which is what every placement in every level points at, so
# the authored values survive. Retiring or retyping a field the level still
# uses is refused until you name it with --drop-instance-values ENTITY.FIELD.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools def upsert-entity \
  game/ambition_demo_mary_o/authoring/worlds/mary_o.entities.json \
  --ldtk game/ambition_demo_mary_o/authoring/worlds/mary_o.ldtk \
  --game-owned --dry-run

# Author a LINKED portal pair in one command. Two ends share a `link` id (the
# explicit pairing model); a link that is not exactly two members is closed in
# game. NORMAL = the surface the portal sits ON: up=floor, down=ceiling,
# left=right-wall, right=left-wall (world y is down). The box SIZE sets the
# opening length; a mismatched pair opens the MINIMUM, centered (no scaling).
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools portal pair \
  --level portal_lab --link demo_door \
  --a 300 891 up --b 600 700 left \
  --id demo --name "demo gate" --size 120 18 --in-place


# Auto-format Free-layout worlds by LoadingZone graph. This preserves activeArea
# groups as rigid clusters, anchors central_hub_main at 0,0, and places linked
# rooms near the door/edge that reaches them. Compare strategies with dry-run
# SVG reports before writing.
for strategy in greedy layered clustered; do
  PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools world auto-layout \
    game/ambition_content/assets/worlds/sandbox.ldtk \
    --start central_hub_main --origin 0,0 --dry-run \
    --strategy "$strategy" --svg-report "/tmp/sandbox-layout-$strategy.svg"
done
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools world auto-layout \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --start central_hub_main --origin 0,0 --strategy layered --padding 128 \
  --report /tmp/sandbox-layout.txt --svg-report /tmp/sandbox-layout.svg --in-place
# Strategies: greedy = legacy door-near packing, layered = Sugiyama-style ranks,
# clustered = low-degree linkage merging, then packing the merged room islands.
# Use --lock LEVEL_OR_AREA for one-off pinned placements. Persistent locks are
# duck-typed from a truthy level field named layoutLocked if the project defines it.

# Room-level sandbox helpers: summarize, render, and bundle room context without LDtk/the game.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools room describe \
  --level symmetry_room
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools room render \
  --level symmetry_room --out /tmp/symmetry_room.svg
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools room bundle-debug \
  --level symmetry_room --out /tmp/symmetry_room_debug.tar.gz

# Read-only spatial queries (answer placement questions before editing;
# see docs/concepts/llm-spatial-authoring-discipline.md).
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools intgrid query \
  --level goblin_encounter --px 480,400 --size 224,208   # what collision is here?
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools entity measure \
  --level goblin_encounter --identifier Switch            # size + center + nearest solids
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools doors audit
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools gates audit \
  --level goblin_encounter                                # switches / lock walls / triggers / breakables
```

The door report groups levels by active area. It skips arrival pads.
Use `--worlds DIR` to select the worlds of one game. Use `--all` to
include each `SceneArt` door with a prop over its center. The report
lists signs separately. A sign must span the center of the trigger
and end in the trigger or up to one trigger height above it.
Use the [door preview](../../docs/planning/game/doors.md) to check the
art. A large background prop can cover the center too.

## Scenery cards, labels and editor pictures

A world's `SceneryCard`s are not in its LDtk file. They live in
`<world>.scenery.json` beside it, written by `scenery apply` (Scene Composer
recipes) and by room generators. `load_project` attaches them to their rooms
and `write_project` moves them back out (`ldtk/scenery_file.py`); the game's
loader attaches them the same way. Edit cards through Scene Composer, never in
the card file.

`DebugLabel`s are on the `AmbitionLabels` layer and camera zones on
`AmbitionCameras`: hide those layers in the LDtk editor to see the room.

`scripts/regen/editor_pictures.sh rooms` draws each room's look (backdrop and
cards, one camera at the room's centre; foreground cards left out) and sets it
as the room's LDtk background. `... entities` draws an icon per entity kind and
gives NpcSpawn, EnemySpawn, BossSpawn, Prop and ChestSpawn an editor-only
`picture` of their published art. The pictures go to the map repository's
`ambition_content/editor_art/` (untracked); run both again after art or cards
change. The game reads none of it.

## Painted terrain (`Terrain` and `Track` layers)

Ground with slopes is painted, not typed in as coordinates. Two IntGrid layers
share one palette (`ambition_ldtk_tools/terrain.py`, mirrored by the loader in
`crates/ambition_platformer2d_ldtk/src/terrain.rs`):

- `Ground` (full cell), floor slopes at 45° (`Up45`/`Down45`, one cell), 22.5°
  (`Up22a`+`Up22b`, a two-cell run) and about 11° (`Up11a`..`d`, a four-cell
  run), plus the same shapes hanging from above (`Ceil…`).
- **`Terrain`** is solid all round: the loader traces the painted outline into
  rideable surface chains. Paint earth down to wherever the ground should end.
- **`Track`** lowers only the top: a road you can jump up through (bridges,
  high roads). One cell thick is enough.

The layers' auto-rules draw each value as its shape, so what the editor shows
is what the player rides. A flat must sit on a cell line (the palette has no
half-height flat), and a slope run must finish before a flat starts.

A `SurfaceLoop`'s box IS its circle: draw a bigger square for a bigger loop,
where the loop should be. With `attach_to: terrain` it joins the painted floor
under its bottom, the ramp climbing from that floor to the circle. Loops live on
the `AmbitionLoops` layer (the `Ambition` layer refuses them), drawn hollow
under everything else, so a loop's box never hides the rings inside it.

The palette is an editor limitation only: a `SurfaceChain` entity still
authors any polyline the engine can ride.

```bash
# Add the layers (and palette tileset) if missing, then replace a level's cells:
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools terrain paint \
  cells.json --ldtk <world.ldtk>     # {"level_id": ..., "layers": {"Terrain": [[cx, cy, value], ...]}}
# Only write the palette tileset image (terrain_palette.png) beside the world:
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools terrain palette --ldtk <world.ldtk>
```

`terrain_palette.png` is the image the editor draws the painted layers with.
The game does not read it, and Git does not keep it: `terrain paint` writes
it, and `terrain palette` writes it alone.

Scripts that draw a level from key points use `terrain.ground` / `band` /
`ceiling` (a rasterizer that picks the nearest palette staircase) and
`terrain.surface` to stand things on the ground actually painted
(`game/ambition_demo_sanic/tools/author_darkness_ldtk.py` is the example).

## Specs

Current specs live directly under `tools/ambition_ldtk_tools/specs/`. Prefer copying an existing spec and changing IDs/coordinates instead of inventing a new schema shape.

## Retired entry points

Older docs may mention top-level scripts such as the retired validate_ambition_ldtk.py script, the retired repair_ambition_ldtk.py script, the retired check_ldtk_editor_roundtrip.py script, or the retired author_ldtk_area.py script. Those entry points are retired. Use `python -m ambition_ldtk_tools` instead.

## Agent rules

- Do not hand-edit `sandbox.ldtk` JSON.
- Run `doctor` before committing LDtk changes.
- Use `repair --in-place` and inspect the diff when the editor/tooling format changes.
- Keep `docs/recipes/ldtk-authoring.md` and `docs/tools/ldtk-tools.md` aligned with this README.

### Entity layer hygiene

Use dedicated Entities layers for large editor-only volumes such as camera
zones. The runtime loader reads every Entities layer, so moving `CameraZone`
instances out of `Ambition` and into `AmbitionCameras` keeps gameplay behavior
unchanged while making LDtk editing saner.

```bash
# Move CameraZones in one room.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools entity change-layer \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --level symmetry_room --identifier CameraZone \
  --from-layer Ambition --to-layer AmbitionCameras --in-place

# Make LDtk enforce the convention via entity tags and layer filters.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools layer apply-entity-rules \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --type CameraZone --to-layer AmbitionCameras --from-layer Ambition \
  --tag Camera --in-place

# Check placement convention in CI/agent preflight.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools layer check-entity-rules \
  game/ambition_content/assets/worlds/sandbox.ldtk
```

Layer relocation writes editor-style JSON directly and does not run full
LoadingZone validation as a post-pass. This keeps the commands safe for sandbox
worlds that intentionally link to rooms in other LDtk files. Use
`repair --in-place` separately when you specifically want full validation.

## Agent toolbox additions

These commands are intended for chat-sandbox authoring and CI preflight. They are
mostly read-only, emit compact reports, and avoid noisy raw LDtk JSON diffs.

### Semantic diff

`diff semantic` compares two LDtk projects by meaning. It reports authored
changes apart from editor and serializer noise. Use it whenever an `.ldtk` file
changes, and before you keep, discard or review a large LDtk diff.

```bash
# Each side is a file or REV:PATH. PATH is relative to the current directory.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic \
  HEAD:game/ambition_content/assets/worlds/sandbox.ldtk \
  game/ambition_content/assets/worlds/sandbox.ldtk

# Every .ldtk file that changed in a commit range of one repository.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff range \
  e41e554~1..e41e554 --repo game/ambition_map_assets

# The id-free canonical form, for a plain text diff of two versions.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff normalize \
  game/ambition_content/assets/worlds/sandbox.ldtk --level symmetry_room --out /tmp/a.json
```

`REV:PATH` follows symlinks. The world files under
`game/ambition_content/assets/worlds/` are symlinks into the
`game/ambition_map_assets` submodule, so REV is a commit of that submodule.

Add `--format json` for the machine-readable report (schema
`ambition-ldtk-semantic-diff/1`). The report is deterministic: the same inputs
give the same bytes. Add `--kind KIND` (repeatable) to keep only some change
kinds.

**Exit status.** `0`: no authored change (the files are identical, or they
differ only in noise). `1`: an authored change or an ambiguity. `2`: a usage
error. `normalize` exits `0`, and it refuses an `--out` path that ends in
`.ldtk`. No `diff` command writes an LDtk file.

**Verdicts.**

| Verdict | Meaning |
| --- | --- |
| `identical` | No difference, and no noise. |
| `noise_only` | Only noise changed. No level, entity, field, tile or definition changed. |
| `changed` | At least one authored change. Read the change list. |
| `ambiguous` | No proven change, but the diff cannot prove the files equal. Check the listed objects by hand. |

**Authored changes** (content tier): `level_added`, `level_removed`,
`level_renamed` (same content, new name), `level_moved`, `level_resized`,
`level_prop`, `level_field`, `layer_added`, `layer_removed`, `layer_prop`,
`intgrid` (changed cells, with a bounding box and value transitions), `tiles`
(`gridTiles`), `auto_tiles` (`autoLayerTiles`; `bevy_ecs_ldtk` can draw both),
`entity_added`, `entity_removed`, `entity_moved`, `entity_resized`,
`entity_layer`, `entity_pivot`, `entity_field`, `entity_unpaired`,
`world_added`, `world_removed`, `world_setting`, `unknown_key`.

**Definition changes** (definition tier): `layer_def_*`, `layer_order` (draw
order), `entity_def_*`, `entity_def_visual` (editor icon), `tileset`,
`enum_def_*`, `level_field_def_*`, `project_setting`.

**Noise** (counted, never a change): `uid_renumbered`, `iid_renumbered`,
`reordered`, `derived_cache` (`__` values), `editor_metadata` (`appBuildId`,
`toc`, `seed`, `realEditorValues`, editor settings), `editor_display` (colors,
docs, opacity, `editor*` field options), `null_field_omitted` (a null field
instance written or left out), `tile_rule_cache` (tile `t`/`d`).

How the diff decides what is the same object:

- Levels, layers and definitions match by identifier. A uid reference becomes
  `kind:identifier` before comparison.
- Entities match by content first (type, layer, position, size, pivot, fields;
  the iid is ignored). The rest pair by a key that is unique on both sides, in
  this order: the authored `id`, `character_id` or `name` field; the iid, only
  when the iids of the content-matched entities did not change; the position;
  the configuration; the only remaining entity of its type. Each change line
  says which key paired it.
- Entities that no key pairs safely are an `entity_unpaired` change plus an
  ambiguity that lists both sides. The diff does not guess.
- An `EntityRef` value is compared through the pairing. A ref to an entity
  that only moved is unchanged.
- A missing field instance equals a null one. A missing instance and an
  instance that holds the definition default are different: the runtime does
  not read definition defaults.
- A raw key that the diff does not know is reported as `unknown_key`. A new
  LDtk key can cause a false alarm, but it cannot hide a change.

The report also gives a warning when entities without an `id` field changed
iid. The runtime uses the iid as the id of such an entity (placements, props,
debug labels), so state saved against the old id does not carry over. This is
noise for the map and a possible problem for saves.

#### When an LDtk file changed and you do not know why

1. Compare it with the last commit. Read the verdict first.

   ```bash
   WORLD=game/ambition_content/assets/worlds/hall_of_characters.ldtk
   PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff semantic HEAD:"$WORLD" "$WORLD"
   ```

2. `noise_only`: no authored content changed. Find the writer that rewrote
   the file (a generator, `repair`, a sprite regeneration) instead of keeping
   the churn. To discard it, restore the file in its own repository:
   `git -C game/ambition_map_assets restore <path>`.
3. `changed`: read the level summary and the change list. Each change must
   come from the edit you intended. An unexpected change (a moved exhibit, a
   renamed door, cells you did not paint) means a tool rewrote more than you
   asked. Fix the tool or its input; do not edit the generated JSON by hand.
4. `ambiguous` or `entity_unpaired`: compare the listed addresses in LDtk or
   with `diff normalize` on both sides.
5. For a commit that is already in history, use `diff range`:

   ```bash
   PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff range \
     576a8fd~1..576a8fd --repo game/ambition_map_assets
   ```

   That commit changes 96,567 raw lines. The diff reports two moved
   `OneWayPlatform` entities and 14 new one-way cells; the rest is
   `tile_rule_cache`, iid and uid noise.

To compare the canonical forms with a text diff:

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff normalize HEAD:"$WORLD" --out /tmp/before.json
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools diff normalize "$WORLD" --out /tmp/after.json
diff -u /tmp/before.json /tmp/after.json | less
```

The canonical form has no uids, no iids and no `__` caches. Entities are
sorted. An `EntityRef` is written as the target's address
(`level/layer/Type@x,y`). IntGrid rows are strings, one row per line.

### Policy checks and safe fixes

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools policy check \
  game/ambition_content/assets/worlds/sandbox.ldtk
```

Default policy includes `CameraZone=AmbitionCameras`. Add project-specific rules
with repeated `--rule Entity=Layer`. Use `policy fix --in-place` for safe entity
layer moves.

### Camera helpers

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools camera audit \
  game/ambition_content/assets/worlds/sandbox.ldtk --level symmetry_room

PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools camera auto-cover \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --level symmetry_room --margin 64 --create --in-place
```

`auto-cover` creates or updates a `CameraZone` on `AmbitionCameras` using the
collision play envelope, expanded by `--margin`.

### Asset and editor-sprite helpers

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset catalog \
  game/ambition_content/assets/worlds/sandbox.ldtk

PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset link-entity-tile \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --entity PlayerStart --tileset my_tiles --tile 0,0,16,16 --in-place
```

`asset catalog` lists registered LDtk tilesets, entity definitions that already
have editor tile art, PNGs under the game asset tree, and PNGs that are not yet
registered as LDtk tilesets. `link-entity-tile` points an entity definition at a
registered tileset tile so humans see useful editor art instead of abstract
rectangles.

`tileset add <ldtk> <png> <grid-size> --dry-run` shows the change and runs
validation. `--in-place` or `--output` writes the same prepared edit after
validation passes.

`tileset rebind <ldtk> <identifier> <relative-png> --dry-run` checks an image
move before an edit. Use `--in-place` to update the definition and the paths
in its layer instances. The replacement image must have the same dimensions.
The command checks for other changes to the world before it writes.

### Compact room specs

```bash
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools room compile-spec \
  specs/my_room_patch.json --ldtk game/ambition_content/assets/worlds/sandbox.ldtk \
  --dry-run
```

JSON specs can paint IntGrid rectangles, add common entities, and request camera
auto-cover. RON specs are supported when `python-ron` is installed.

### Visual manifest scaffolding

The sprite/tileset refactor owns runtime art metadata. The LDtk tools only own
editor integration: registering LDtk tilesets, assigning entity editor icons,
validating those refs, and making visual changes reviewable. Use a small visual
manifest as an adapter boundary until the final generator metadata lands.

```bash
# Generate a placeholder editor icon sheet that is independent of production art.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset generate-editor-icons \
  --out game/ambition_content_library/generated/runtime/sprites/editor_icons.png \
  --tile-size 32

# Draft a manifest that maps common editor entities to that sheet.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset suggest-manifest \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  --icons game/ambition_content_library/generated/runtime/sprites/editor_icons.png \
  --out tools/ambition_ldtk_tools/manifests/sandbox_visuals.json

# Apply or validate LDtk-side visual refs. This mutates only LDtk defs: tilesets
# and entity editor tileRect/uiTileRect references.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset apply-manifest \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  tools/ambition_ldtk_tools/manifests/sandbox_visuals.json \
  --in-place
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset validate-manifest \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  tools/ambition_ldtk_tools/manifests/sandbox_visuals.json

# Generate a compact HTML preview for human review.
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools asset preview-manifest \
  game/ambition_content/assets/worlds/sandbox.ldtk \
  tools/ambition_ldtk_tools/manifests/sandbox_visuals.json \
  --out /tmp/sandbox_visuals.html
```

The manifest is intentionally simple and generator-agnostic:

```json
{
  "editor_icons": {
    "identifier": "EditorIcons",
    "path": "game/ambition_content_library/generated/runtime/sprites/editor_icons.png",
    "tile_width": 32,
    "tile_height": 32
  },
  "entity_icons": {
    "CameraZone": {"tileset": "EditorIcons", "index": 0},
    "LoadingZone": {"tileset": "EditorIcons", "index": 1}
  }
}
```

When the sprite refactor settles, add an adapter that generates this manifest
from the canonical RON/YAML sprite metadata. Do not hand-maintain LDtk JSON rects.

## Internal helper layout

Low-level LDtk JSON mechanics live under `ambition_ldtk_tools.ldtk`:

- `io.py`: load/write editor-style projects.
- `ids.py`: `nextUid` allocation.
- `paths.py`: repo-relative and LDtk-relative paths plus PNG dimensions.
- `query.py`: definitions, levels, layers, tilesets, and entity iteration.
- `fields.py`: entity/default field helpers.
- `layers.py`: shared Entities-layer definition/instance creation.

New commands should use those helpers instead of creating local copies of
`load_project`, `write_project`, `alloc_uid`, `find_*`, or `png_dimensions`.
The CLI should remain a thin parser/dispatcher; command modules should express
intent and delegate raw LDtk mechanics to the shared core.

### Transaction and patch helpers

Mutating commands should use `ambition_ldtk_tools.ldtk.LdtkTransaction` plus
small patch operations from `ambition_ldtk_tools.ldtk.patch` instead of open-coding
writeback.  This keeps dry-run, no-op, backup, output, and editor-style JSON
behavior consistent across commands.

Current shared patch operations cover entity layer moves and LDtk tag-based
entity/layer placement rules.  Future refactors should move area authoring,
visual refs, IntGrid painting, and world layout writeback behind the same patch
boundary so commands become:

```text
parse CLI intent -> build patch ops -> transaction applies/writes
```

### Structured issues

Diagnostics should use `ambition_ldtk_tools.ldtk.Issue` instead of command-local
issue dataclasses. `Issue.as_dict()` is the stable JSON shape for agents and CI;
text output should pass through `format_issue_lines(...)` so severity, code,
location, fixability, and fix hints stay consistent across commands.

Commands already using the shared issue model include policy checks, camera
audits, and visual-manifest validation. Future validation, room-inspection, and
asset commands should emit the same shape instead of prose-only messages.

### Refactor seams added in v12-v15

The historical public modules remain importable and keep the CLI stable, but new
code should prefer these package seams:

- `ambition_ldtk_tools.validate.validate_issues(...)`: compatibility adapter that
  returns shared `Issue` objects while the long validator is split into rule
  modules.
- `ambition_ldtk_tools.room_support.issues.room_issues(...)`: structured room
  review notes used by `room describe` summaries.
- `ambition_ldtk_tools.edit.layout.model`: layout dataclasses shared by future
  graph, strategy, SVG, and writeback modules.
- `ambition_ldtk_tools.area.spec.load_spec(...)`: area spec loading extracted
  from the monolithic authoring command.
- `ambition_ldtk_tools.area.plan.AreaPatchPlan`: placeholder seam for the future
  `AreaSpec -> patch ops -> LdtkTransaction` compiler.

Because overlay ZIPs do not delete stale files, avoid converting existing
`room.py`-style modules directly into same-named packages unless the final
instructions include an explicit cleanup command.

## Internal refactor seams

The tool package is intentionally moving toward thin CLIs over shared internals:

- `ldtk/` for IO, queries, fields, patch ops, transactions, and shared issues.
- `validate_rules/` for validation rule helpers and first-class issue codes.
- `edit/layout/` for graph construction, layout strategies, SVG previews, and writeback.
- `room_support/` for room inspect/render/bundle helpers.
- `area/` for area spec loading and patch-plan compilation.

Keep new commands on these seams instead of re-implementing raw LDtk JSON access,
writeback, no-op handling, or diagnostic formatting locally.

### Refactor note: transactions and first-class validation issues

Recent LDtk-tool refactors established shared seams for future commands:

- Mutating commands should prefer `ambition_ldtk_tools.ldtk.transaction.LdtkTransaction` for dry-run/no-op/backup/writeback behavior.
- Commands that run repair + validate after writing should use `ambition_ldtk_tools.edit.postprocess.run_repair_and_validate`.
- Validation rule modules should emit `ambition_ldtk_tools.ldtk.issues.Issue` directly when possible; legacy string diagnostics are compatibility-only.
- Area-authoring create now compiles to `AreaPatchPlan` operations before applying them, which is the migration path toward fully typed LDtk patch ops.
