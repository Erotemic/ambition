# Code smell backlog

Defects and forks that you saw while you did other work. Do not follow a smell
during a large task. Add it here, and fix it inline only when the fix is clear
and safe. `docs/concepts/one-body-one-path.md` sends unfinished merges here;
start such an entry with `BIFURCATION:`.

When you fix an entry, delete it. Git keeps the history. If its cause is a
lesson, put that in a topic page (see [`index.md`](index.md)).

Entry format: a title that names the defect, then **Where**, **Smell** and
**Fix**.

## The LDtk editor text recommends a spelling that the converter refuses

- **Where:** the `EnemySpawn` definition in the world files; `convert_enemy_spawn`.
- **Smell:** the definition says "brain examples: Passive, Patrol:<path>". The
  converter refuses `Patrol:` and asks for `path_ref`.
- **Fix:** update the entity definition with `ambition_ldtk_tools` (map submodule).

## Two LDtk fields are authored and never read

- **Where:** `CameraZone.mode` and `EnemySpawn.path_id`.
- **Smell:** `convert_camera_zone` and `convert_enemy_spawn` do not read them.
- **Fix:** delete the field definitions, or give them a reader.

## A sprite part with a missing SVG draws nothing and reports nothing

- **Where:** `sprite_raster` in `authoring/rigdoc.py` of the sprite renderer.
- **Smell:** it returns `None` when the file does not exist, and
  `alpha_bbox_metrics` accepts an empty frame as a zero-size body.
- **Fix:** raise when a source path is set and the file is absent (renderer submodule).

## The reusable renderer names one game's body effects

- **Where:** `crates/ambition_render/src/rendering/morph_ball.rs`.
- **Smell:** a named mechanic has an engine module, because the sheet has no row
  for it.
- **Fix:** author the sheet row, or register it through one body-attachment seam.
  `docs/planning/tracks.md` ("Player-facing authored-art repairs") names the art.

## `ProjectileView.visual_id` copies a `String` for each projectile on each tick

- **Where:** `crates/ambition_sim_view/src/facts.rs`.
- **Fix:** use a shared or interned id. Measure first.

## The two demo shells have near-copies of one acceptance test

- **Where:** `tests/ov1_draws_the_world.rs` in the Mary-O and Sanic demo apps.
- **Smell:** the shared part is an ENGINE rule, and both files need the `visible`
  feature. A fix to one copy left the other red.
- **Fix:** one acceptance helper that each shell calls with its own numbers.

## No script fetches the assets that the `.ipfs` files name

- **Where:** `assets/*.ipfs`. Only the package guard names them, to exclude them.
- **Fix:** add a fetch script, or delete the files.
