
# Generated visual tools

The [sprite publication guide](sprite-publication.md) describes the accepted
bundle store, source snapshots, exact membership, and publication queries.

Generated character art, terrain and backgrounds are produced from authored
sources, then selected for runtime use through the library's publication and
generated-content contracts. Edit source definitions and invoke the existing
producer; never treat generated images or metadata as authored source.

> Audio (music/SFX) lives in the same `scripts/regen/assets.sh` pipeline but is
> documented separately — see
> [generated-music-workflow.md](../recipes/generated-music-workflow.md) and the
> SFX bank notes.

## Character views in Ambition and Smash

Use the same drawings in both games. For new characters use the front
three-quarter view for standing, walking and ordinary actions on the
ground. Keep a clear profile for a sprint, dash, dash attack, pivot or
roll. Start with a profile for jumps and falls. Keep a specific drawing
when it shows the action better. For example, Bob turns toward the
camera in the air. Alice stays in profile. Keep the turn track of an
attack. A move with `geometry: Sprite` gets its reach from the art.
Check its contact in play after a change to the drawing.

For a resident, set `walk_view` and `run_view` separately in the
character recipe. Each accepts `front_3q` or `side`. Each stop uses
the view of its gait. An omitted field selects `side`. See
`hobford_cricket.chargen.yaml` for both fields. Check both directions.
The foot on the ground must move back as the body goes forward.
Keep the same hand on a tool and the same side for a scar or bag.

List the source views without a sheet build. Omit the names for all
supported targets.

```bash
cd tools/ambition_sprite2d_renderer
.venv/bin/python -m ambition_sprite2d_renderer.chargen views hobford_cricket bob_v2
```

The CSV gives the target, row and set of drawings. A turn can use
several drawings. The list gives no timing or order. It covers the
residents, the band agents, Alice, Bob, Oiler, Eve, Floyd, Fia and
Mallory. Scout and the costumes have separate rows for each facing.
Scout uses `front_3q` for ordinary movement, `side` for the wall climb
and `back` to walk away. A turn also uses `front`.

For the polygons in both forms, Director, Performer, Medic and both
Officers, the report gives the view ID from the SVG binding. The ID
`side` can include a turn of the chest or face toward the camera.
Inspect the parts below to see the angle of each part.

## Inspect the parts of a character (exploded view)

Use the published drawing to check the parts that other layers cover.
Draw the complete shape of a garment or limb under the layers that can move.
Keep the outline and the fill separate if the joint needs both layers.
A seam, a button or a highlight can have its own layer.

```bash
PY=~/.cache/ambition-tool-venvs/ambition_sprite2d_renderer/bin/python
"$PY" scripts/dev/cast_parts.py npc_eve npc_bob --clip idle turnaround walk jab --out /tmp/parts.html
```

Open the HTML file in a browser. It contains the images and poses.
Use character IDs, sprite targets or `--smash`. The default clip is `idle`.
Use `--clip all` for all clips with parts. This can make a large file.
The tool reports a missing clip. A baked frame has no separate layers.

1. Select a tile. **Isolate** shows the complete part. **Reveal** hides the
   layers in front of it. The tiles show the original orientation of each part.
2. Clear a checkbox to remove a layer. Drag a visible part on the character
   to move it. To move a covered part, select its tile and drag on empty space.
   **Link ink** moves or hides a fill and its matching `_ink` outline together.
   Clear it to examine the outline independently.
3. Turn on **Pivots**. Move the slider or select **Play**. Check both ends
   of each joint and all sides of the garment. Check the other views.
4. Use **Save part** to get the selected image. **Reset pose** restores the
   layer positions and visibility. These controls change only the preview.

### Review the whole figure in one picture

An `--out` file with the suffix `.png` is a picture for a reviewer that cannot
click, for example an agent. Use it before you correct small details.

```bash
"$PY" scripts/dev/cast_parts.py npc_sybil --clip front:0 turnaround:4 \
    --ref sheet.webp@128,18,235,810 sheet.webp@430,12,300,815 --out /tmp/review.png
```

- Each row is one pose: the figure, its silhouette, its layers in different
  colours, and the figure at a small size, as in play. `walk:2` is frame 2.
- `--ref` gives the reference figure for each pose, as `FILE@x,y,w,h`. The
  overlay shows what is missing (red) and what is extra (blue). The command
  also prints the widths of both figures at the same heights.
- `--hide` removes layers, for example a garment. The body below it must be whole.

Correct the largest difference in the silhouette first. Then correct the parts.

The viewer uses the full published part images and the authored frames.
It does not simulate the game camera, lighting or interpolation.
After a correction, publish the affected targets and make a new HTML file.
Use `scripts/dev/cast_lineup.py` to compare the characters at game scale.

## The publish pipeline (start here)

`scripts/regen/assets.sh` orchestrates the categories declared by the selected
content library and records per-category timing under `target/regen_assets/`.
Use a scoped category or target for routine iteration:

```bash
./scripts/regen/assets.sh                 # all declared producers; can be expensive
./scripts/regen/assets.sh sprites         # just one (or several) categories, in order
./scripts/regen/backgrounds.sh --help     # per-category options live on each script
./scripts/regen/sprites.sh --help
./scripts/regen/quality_variants.sh --help
```

Category scripts use the producing tool's environment from
`run_developer_setup.sh`, with documented `AMBITION_*_PYTHON` overrides. The
library's `library.json` declares its generated runtime and publication roots;
visual and audio outputs do not belong in an actor crate's authored asset tree.
Current products can be reused; `--force` rebuilds selected products.

## Sprite renderer — `tools/ambition_sprite2d_renderer/`

Registered targets define products. The selected library's
`game/ambition_content_library/authored/sprites.yaml` publishes every registered
target except the few it names with a reason; the renderer contains the producing definitions and generators.
Targets can use Python, rigs, SVG parts, config generators or scene graphs.

```bash
./scripts/regen/sprites.sh --plan --json
./scripts/regen/sprites.sh --target patent_clerk
./scripts/regen/sprites.sh --check
./scripts/regen/sprites.sh --audit --json
```

The [sprite publication guide](sprite-publication.md) describes source snapshots,
exact membership, immutable bundles, and atomic publication. Sprite sheets,
parts, portraits, static props, quality tiers, and shared atlases use one
publisher. Runtime loading, embedding, packaging, and inspection read its
selection.

To move an older sprite publication to named tiers, run
`python3 scripts/regen/migrate_art_tier_paths.py sprites --apply`. If the old
loose directories `half/sprites_0_5x`, `quarter/sprites_0_25x`, or
`potato/sprites_potato` exist below `game/ambition_content_library/generated/runtime/`,
move them outside that runtime directory. Their metadata can conflict with the
selected sprite sheets.

Quality variants resize isolated frames and pack new pages. Config targets can
render from source at the requested quality. Potato uses a safe source scale,
then a final reduction with the nearest-neighbour filter. Do not resize a packed
actor page to make a quality variant.

For character authoring, see [adding a character](../recipes/adding-a-character.md).
The Hall of Characters is the visual review surface for the roster.

### Authoring families and renderer rules

There are several ways to author a character, and one published contract. No way
is removed until a replacement that Jon prefers exists.

- A family can be Python drawing, configuration, a rig document, SVG parts or a
  scene graph. A rig is optional. Do not move a procedural character to a rig only
  so that all characters agree.
- Share anatomy, palettes and pose code between related characters only.
- The small core (`core/`) uses Pillow and the standard library. The editor
  packages stay in the GUI and the CLI.
- The renderer measures the `body` and `feet` of each frame and publishes them. The
  game reads this data and does not guess.
- A parity run compares pictures with their accepted baseline. A difference is a
  question for Jon, not a failure. `--strict` makes it a failure.

These rules prevent known faults (paths are in the submodule):

- `ImageDraw.Draw` on a transparent image replaces the alpha that is there. Use
  `core/draw.blending_draw` for translucent paint and `overlay_draw` for a separate
  layer. A deliberate raw draw has a `# raw-draw-ok:` comment with its reason.
- The `*_spritesheet.yaml` file beside a sheet is necessary for discovery, install
  and tests.
- The two sheet assemblers crop differently. One crops all frames together, and the
  other centers each frame. Do not merge them.
- A larger requested size does not always give new detail. Some sources only resize
  a picture. A portrait needs a target that can draw at that size.
- A missing sheet can look like a code fault. Run
  `scripts/checks/check_published_sheets_are_present.py` first.

### Portraits

Each registered character publishes a portrait sheet with a `default` clip. The
portrait is drawn from the source at portrait size, not cut from a gameplay sheet. If
the gameplay frames contain an effect, the portrait must contain it too. A still of
an animated clip is its first frame, unless the manifest names a `still_clip`. The
speaker id selects the portrait; do not search for it from the displayed name. See
[dialogue authoring](../recipes/dialogue-authoring.md).

### Set the resolution from the size on screen

Set the size in world units first. Check the part of the image that
the camera shows. A large frame can contain a small body and a lot of
clear space. The renderer sets the source density in
`authoring/texel_density.py`. Medium normally uses half the full
width and height. A close camera can still magnify the result.

- Set `standing_height` in the character catalog. List each catalog
  under `producers.sprites.character_catalogs` in the library manifest.
  Paths start at the repository root. For a larger encounter, set
  `encounter_heights` by sheet name in the same section. The largest
  height sets the texture budget for a shared sheet. A standard body
  without an explicit height uses 48 world units.
- For a part-first character, use `build_sheet(parts=True)`. The
  renderer measures the idle body before it sets the texture size.
  The measurement uses the union of body parts, the idle hurtbox, or
  the static body box, in that order. The logical pass owns contact
  points and hurtboxes. The texture pass can request more detail from
  a scalable rig. It limits each raster to the largest draw of that
  part and adjusts the pivot and scale together.
- For a foreground district prop, use `Piece.foreground(frame, draw)`.
  Give the frame in room units. Include the outside half of each
  edge stroke. For a scalable tile, pass `foreground={name: paint}`
  to `_incidental_prop_art.targets`. The painter takes an integer
  density. Draw the tile at that density on both axes.
- The foreground budget is four samples per world unit. Large frames
  can use fewer samples to stay within 4092 pixels per axis and
  8 megapixels per frame. The minimum of two samples takes priority.
  Split larger designs into pieces if they exceed the page size.
  The standard `Piece` constructor keeps its own size limits.
  Use `px` for an explicit density.
- District props report their source density to the publisher.
  Medium keeps at least two samples per world unit when available.
  Quarter keeps at least one. The publisher never enlarges a source.
- Set `enlarged` in `Piece.foreground` when a room draws the frame
  larger than its size. Set `ink=INK` for the contour of a foreground
  object. A backdrop or a tile has no contour.
- A district prop publishes its density as the `unit` anchor of its
  sheet. `district_scenery.piece` reads it, so a new density does not
  move a prop. Publish the prop before you regenerate its room.
- For flat scenery close to the walk, give its name in `near` to
  `_incidental_prop_art.targets`. Medium then keeps two samples per unit.
- For a procedural parallax panel, use the coverage in
  `backgrounds/scenes.py` and a detail fraction for its depth. The
  source grid limits the result. The painter filters the original
  colour and alpha together. The flat image and the separate room
  sky painter have their own sizes.

Rebuild each affected target or theme. A change to the common
renderer can leave an existing bundle in use until the next build.
Use the same quality setting and camera for comparison.

### Audit prop texture sizes

Divide the viewport height in pixels by the visible height in world
units. This gives the sample density for a one-to-one display.
Use the camera values from the scene capture. For example, check
the Medium tier in the cistern with this command. It needs the sprite
renderer's interpreter; the path below is the default one.

```bash
~/.cache/ambition-tool-venvs/ambition_sprite2d_renderer/bin/python \
    scripts/prop_density.py --room noodly_cistern --tier half \
    --screen-height 720 --view-height 368 --csv /tmp/cistern.csv
```

Omit `--room` to check all main game maps. It also takes a pattern,
such as `'hobford_*'`. `--near 140` adds the scenery cards at most 140
units before or behind the walk, at their size in perspective. The report reads the
current publication, LDtk props and XY cards at zero depth. It uses
the fitted body for decorations and one cell for repeated art.
Magnification above 1 means that the camera enlarges the texture.
Allow one percent for rounding. For `source`, draw more samples.
For `tier`, check the source density that the painter reports.
`unmeasured` includes missing sheets and part rigs. Check the room
before you change an asset. A backdrop can be soft by design.

### Audit character texture sizes

Run the report from the repository root. It reads one publication
and does not change the assets.

```bash
./scripts/regen/sprites.sh --density-report /tmp/character-density.csv
```

Each tier column gives the ratio of available samples to the
close-view budget. A value of 1 meets that budget. Full uses 3.4
samples per world unit at normal zoom and 5.1 at close zoom. The
other tiers use their nominal fractions of this count. The report
uses a baked sheet's body height or the first idle frame of a rig
(first clip if idle is absent). For each draw it checks both axes
against the actual tier rectangle. It takes the median of the lower
ratios, weighted by draw area. This estimate cannot detect a blurred
source or guarantee the detail of a small feature.

| Status | Action |
| --- | --- |
| `low` | Check first. The sheet supplies less than 95% of the normal budget. |
| `close-only` | Inspect at close zoom. The sheet meets the normal tolerance but supplies less than 90% of the close budget. |
| `high` | Check for a larger encounter before reducing detail. The sheet exceeds 110% of the close budget. |
| `ok` | Full is within 10% of the close budget. |
| `placement` | Supply a reference height if the placement sets the size. |
| `missing`, `no-body`, `check-parts` | Check the publication, body metrics or part tables before sizing. |

Check `tier_drift` for tiers that differ from the full ratio by
more than 10%. Small rectangles round to whole pixels. The lowest
tier also has a minimum size.

Use the `producer` column to rebuild a group. Run the report again.

```bash
./scripts/regen/sprites.sh --target patent_clerk golden_eagle --force
./scripts/regen/sprites.sh --density-report /tmp/after.csv
```

If a sheet stays low, check for a fixed raster, an explicit sampling
limit, or a baked sheet. Increase source detail or convert the
producer to reusable parts. Upscaling a finished bitmap adds no
detail. Check texture memory and compare the same pose at Medium.
Keep world size, contacts and attack geometry fixed.

### Prepare a chargen fighter

1. Use the character's catalog row. Give it a locomotion preset so the
   provider prepares its body. Keep its home brain and action set in that
   row. Put stage-specific body settings in the fighter facet.
2. In the renderer, start with the chargen motion library. Give a signature
   strike its own stance, load, contact, follow-through, and recovery.
   Use `Kit` for targets in the body's own arm and leg lengths and
   `strike_keys` for the order and timing of the poses. Fia uses the same
   functions as Alice and sets her own hand and foot targets.
3. Add the move source and fighter facet to the content pack. Use existing
   moves through the pack's borrow or take fields where they fit. Bind
   a distinct move where the fighter needs one. Add the existing character
   ID to the Smash roster.
4. Regenerate the sprite target and its quality variants. Use
   `moveset_takes` to check the accepted move and its hit from known
   offsets. Use `moveset_render` at Medium to check that the contact
   pose agrees with the hit. Check that a recovery reaches stage support.

To review a cosmetic Smash skin, give both tools the base fighter ID and
`--skin ID`. The match uses the fighter's move bindings and draws the
specified skin. For example, use `--characters goblin --skin goblin_raider`
with `moveset_takes`.

### Hand-drawn art over a chargen character

"3D places, 2D draws" (Jon, 2026-10-25). The model gives the place of a feature,
and the drawing gives its look. An overlay is optional for each character.

- `overlay: <name>` in the record names `data/overlays/<name>.overlay.svg`. The
  file has one `<g data-view>` cell for each view.
- Each group in a cell draws one rig part. `data-overlay-part` names the part.
  `data-overlay-mode` is `replace` or `over`. `data-overlay-anchor` names a joint,
  and `data-overlay-scale` names the measures that size the art.
  `data-overlay-gear="true"` marks the gear of a target.
- Use paths only, with no arcs. A part that the view does not draw is an error.
- For an eye or a mouth, draw over the face channel (`face_eyes__<emotion>`,
  `face_mouth__<emotion>__<viseme>`).
- **Mirror only what is symmetric.** A detail on one side needs
  `data-figure="mirrored"` cells. The sheet then has a `<row>~mirrored` for each
  row, and the detail stays on its side when the character turns. An item in a hand
  does not need this.
- **Seed order.** `generate()` draws each field in a fixed order. Draw a new field
  after all the others. If not, each saved seed changes.

## Maintained character lineage variants

Important old looks are authored values or assets rendered by the current
framework. Normal rendering does not fetch Git history or require an archive.

```bash
./scripts/regen/lineages.sh --plan --json
./scripts/regen/lineages.sh --all --jobs 2
./scripts/regen/lineages.sh alice --jobs 2
python3 scripts/asset_inspector.py build
```

The source catalog is
`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/data/lineage_variants.yaml`.
A variant selects a current registered target or a current config. For a
target, use `source.name`. Set `source.module` if the target name differs
from the filename or package name under `targets/characters/`. For a
config, set `source.path` relative to the renderer package. Studio and
maintained review use the same loader for a named module. A reference
revision records the source of comparison art.

A target can declare named review looks in `CANONICAL_LOOKS`. Use `source.look`
to select one in a maintained recipe. Run `./scripts/regen/lineages.sh pirate_admiral`
to draw the human and wallaroo looks through the same target.

For one pose, use `pirate_admiral.render_frame` with the row and
frame index. Pass `look="human"` to select the human costume.
Run this from the sprite renderer directory with Pillow available.

```bash
python - <<'PY'
from ambition_sprite2d_renderer.targets.characters import pirate_admiral

frame = pirate_admiral.render_frame("walk", 4, look="human")
frame.save("/tmp/admiral-walk.png")
PY
python equivalence_harness.py compare --ref /path/to/reference.png \
  --cand /tmp/admiral-walk.png --label admiral-walk
```

The comparison keeps the PNG canvas coordinates. It writes the pixel
report and a side-by-side image under `tmp/sprite-drift/admiral-walk/`
at the repository root.

The initial catalog covers retained current-source variants and a normalized
early Alice config. It does not cover every old major design yet. The
[character generations plan](../planning/game/character-generations.md) owns
visual review and the remaining conversions. An archive image is a reference,
not evidence that a maintained source or playable skin already exists.

Outputs and the manifest are under the renderer's
`generated/review/lineage_variants/`, or `--out PATH`. These are review images.
The inspector shows them under **Maintained variants**, separate from archive
references. Before a selected variant ships, register its source through normal
target discovery and publish it through the normal sprite publisher. Skin
selection must not change the character's simulation state.

Archive replay remains an explicit research operation:

```bash
./scripts/regen/lineages.sh --archive-reference --plan --json
./scripts/regen/lineages.sh --archive-reference --all --jobs 2
```

`AMBITION_HISTORY_STORE` can name the archive, including
`/home/joncrall/code/ambition-history` where that path is available. The
[archive viewer guide](../../tools/ambition_sprite2d_renderer/design_history/README.md)
describes its source refs, caches, failures, retries, and pixel comparisons.
Model labels describe session evidence, not pixel authorship. They do not
select maintained sources or gate rendering.

## Background and parallax renderers

- `tools/ambition_background_renderer/`: background profile generator.
- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/backgrounds/`:
  the parallax scenes, one for each biome. They are art, so they are in the
  authoring submodule. `scenes.py` has the table and says what a view shows of
  a panel; `artkit.py` is the paint box.
- `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/terrain/`: what
  the game lays on the blocks of a room and stands on them. `skins.py` (fill
  and trims), `decor.py` (things on the ground, and their light), `doors.py`,
  `fixtures.py` (ladders, water, blink walls, hazard spikes), `water_backdrops.py`
  (opaque scenes behind authored water volumes), `motes.py`
  (motes and ground shadows). The publication serves
  them as `room_dressing/...`. A look
  without the game: `python -m ambition_sprite2d_renderer.terrain preview OUT.png lab cave`.

`./scripts/regen/backgrounds.sh` publishes generated profile backgrounds,
parallax layers, sky parts and room dressing into the selected library's
runtime paths (`generated/runtime/full/backgrounds/` and
`generated/runtime/full/room_dressing/` in the default library).
`./scripts/regen/sprites.sh` does not produce those assets. The quality-variant
producer supplies smaller tiers where applicable.

For a new backdrop, the scene registry and the runtime catalog need the
same layer and tier names. Lighthouse Point needed 24 catalog rows after
the scene was published. Consider generating the standard catalog
bindings from the scene's layer and tier declarations. Keep support for
explicit catalog entries where a scene needs a different binding.

To look at a scene without the game:

```bash
cd tools/ambition_sprite2d_renderer
python -m ambition_sprite2d_renderer.backgrounds preview /tmp/scenes.png lab cove --cameras -1,0,1
```

It draws what a 16:9 view shows with the camera at the top, the middle and the
bottom of its room.

## Promo / vanity tools

`tools/vanity_card_prep/` prepares promotional card material. Its sequence
manifest stays in the tool directory. The exporter writes its frames to
`assets/vanity_card/`. The asset pipeline reads the live startup card's
prepared character parts from the content library.

## Experimental visual tools

`tools/experimental/` holds reference or in-progress work (3D sprite
experiments, procedural-fit experiments, component-extraction prototypes).
Promote a tool out of `experimental/` and document its workflow here before
using it as a runtime asset source.

## Extending a generator

Keep new assets reproducible from tracked source definitions and the shared
producer pipeline:

- New character/entity art → register a target through the authoring family
  that best fits the asset, then run `scripts/regen/sprites.sh`. Use a YAML config only
  when the character genuinely belongs to a config-driven generator family.
  Do not fork a render script inline without registering the result.
- Never hand-edit a published `*_spritesheet.png` / `.ron` / `.yaml`,
  `*_portraits.png`, or `*_portraits.ron` under `assets/`; they are outputs and
  will be overwritten on the next regen.
- A refactor that breaks `scripts/regen/sprites.sh` / `scripts/regen/backgrounds.sh` /
  `scripts/regen/assets.sh` on a clean checkout is a regression, even if the committed
  assets still look fine.

### Sprite regeneration progress and profiling

A sprite request reports its target count and each accepted target. Current
accepted bundles can be reused, including bundles from an unpublished request.
`LINE_PROFILE=1 ./scripts/regen/sprites.sh --force` writes worker `.lprof`
databases under the renderer's `.profiles/regen-*` directory. Use
`scripts/measure/render_line_profiles.py` to make text reports.

### Fast sprite profiling and readable reports

A forced full regeneration is intentionally not the optimization inner loop.
Profile one target's sheet instead:

```bash
./profile_sprites.sh --target oiler
./profile_sprites.sh --target ninja_heavy
./profile_sprites.sh --suite representative
```

The targeted script writes `.lprof`, `.txt`, `.log`, and `profile-index.txt`
files under `tools/ambition_sprite2d_renderer/.profiles/`. It renders sheets by
default, avoiding portraits, runtime installation, review galleries, factions,
LDtk work, and unrelated postconditions. Use `--product portraits` or
`--product publish` when those paths are the subject of the profile.

For an existing profile directory:

```bash
~/.cache/ambition-tool-venvs/ambition_sprite2d_renderer/bin/python \
    scripts/measure/render_line_profiles.py \
    tools/ambition_sprite2d_renderer/.profiles/<profile-directory>
```
