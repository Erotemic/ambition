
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

### Set the resolution from the size on screen

Set the size in world units first. Check the part of the image that
the camera shows. A large frame can contain a small body and a lot of
clear space. The renderer sets the source density in
`authoring/texel_density.py`. Medium uses half the full width and
height. A close camera can still magnify the result.

- For a supersampled fighter, set `standing_height` in the character
  catalog. The sprite producer reads the catalog path from
  `producers.sprites.character_catalog` in the library manifest. The
  path starts at the repository root. Use the largest standing height
  for a shared sheet. For a different scale in an encounter, use the
  height of that body as the reference.
- Pass `part_world_height` and a body measurement function to
  `build_sheet`. The recorder compares the height with the measured
  body box. It retains extra samples from the original paint up to
  the available supersampling factor. It converts the pivot and draw
  scale together. Keep the frame, bones and attack coordinates in
  logical pixels. Compare contact points and attack polygons relative
  to the feet because a crop can change the frame origin.
- For a district prop, give `Piece` the room rectangle. The default
  uses whole samples per world unit. Large rectangles get fewer
  samples per unit. Use `px` for an explicit density. Measure supports
  in room units. Include the outside half of the stroke at an edge.
- For a procedural parallax panel, use the coverage in
  `backgrounds/scenes.py` and a detail fraction for its depth. The
  source grid limits the result. The painter filters the original
  colour and alpha together. The flat image and the separate room
  sky painter have their own sizes.

Rebuild each affected target or theme. A change to the common
renderer can leave an existing bundle in use until the next build.
Use the same quality setting and camera for comparison.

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
  (motes and ground shadows). Published to `assets/room_dressing/`. A look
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
tools/ambition_sprite2d_renderer/.venv/bin/python \
    scripts/measure/render_line_profiles.py \
    tools/ambition_sprite2d_renderer/.profiles/<profile-directory>
```
