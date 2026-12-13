# Offline 2.5D scene preview

This is an art-composition tool, not an engine or a new level format. It reads individual logical sprite frames and projects upright, parallel cards through a real perspective or orthographic camera. It has no dependency on a Bevy window. The first authored scene is `noodle_spring_gallery.json`, a Noodle Temple bridge over a soda spring.

## Run

From the Ambition repository root, use a Python environment with Pillow and NumPy (the sprite-renderer environment already supplies the rendering dependencies):

```sh
export PYTHONPATH="$PWD/tools/ambition_editor${PYTHONPATH:+:$PYTHONPATH}"
scene=tools/ambition_editor/scenes/noodle_spring_gallery.json
python -m asset_index.scene_preview "$scene" --assets source --out .agent/scene_previews/spring_front
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/spring_oblique
python -m asset_index.scene_preview "$scene" --assets source --band foreground --out .agent/scene_previews/foreground
python -m asset_index.scene_preview "$scene" --assets source --only bridge-front --out .agent/scene_previews/rail
python -m asset_index.scene_preview "$scene" --assets source --hide near-curtain --out .agent/scene_previews/no_curtain
```

Omit `--assets source` (or use `--assets published`) to read the selected full-tier runtime sprite bundles. This mode uses the selected immutable publication, including trimmed logical frames and, when present, part-first animation frames. It fails if an asset is not published; it does not silently use source art instead. Source mode uses the `ART` authoring API for idle props and explicitly supported `published_frame` character modules. It requires the sprite-renderer dependencies. Source mode does not run a full asset publication. The gallery uses Scout's authored idle pose. The source renderer must have the Noodle scenery depth kit from the preceding overlay.

Each output directory contains:

- `scene.png`: the composited image.
- `depth.png`: diagnostic topmost opaque depth, blue (far) to amber (near); background is dark. The range is relative to the selected cards.
- `pick.png`: lossless RGB card ID buffer. Decode `R + 256*G + 65536*B`, with zero for background, and look up `pick_id` in the report. Only a pixel of alpha >= 128 claims a pick ID; transparent and more translucent scenery still contributes to the color image.
- `report.json`: camera and output dimensions; each rendered card's ID, target, exact source or selected bundle, logical frame size, position, projected quadrilateral, depth, opacity and coverage. `projected_opaque_pixels` counts the card's projected pixels above the alpha threshold; `topmost_opaque_pixels` counts those not covered by another pixel above that threshold. These are inspection heuristics, not exact perceptual visibility.

## Scene recipe (version 1)

World X points right, Y points up, Z points toward the reference camera. The play plane is Z=0. Camera target is on the play plane; view height is the world height framed there by an untilted camera. Perspective uses a vertical FOV (22 degrees by default, matching the reference lens in the current runtime); the eye distance is derived from that height and FOV. Yaw and pitch are degrees. The camera orbits the target without automatically changing the scene's placements. Orthographic mode keeps the same reference plane scale but does not apply perspective size changes.

A card has a stable `id` and `pos: [x,y,z]`, and exactly one of `target` (sprite target name) or `image` (PNG path relative to the recipe). `module` and `category` are explicit source-mode adapters, e.g. `noodle_scenery_layers` in `props`. `row` and `frame` default to `idle`, `0`. `scale` is world units per logical frame pixel; `anchor` is normalized within the original untrimmed image, with Y down (default `[0.5,1]` is bottom center). A flipped card mirrors its X anchor. All cards remain XY-parallel. `band` is an arbitrary label for filtering, not a depth. `paint` breaks same-depth ties; declaration order breaks remaining ties. Optional `tint` multiplies RGB, `opacity` multiplies alpha, and the global `fog_color`, `fog_distance` and `fog_max` control rearward atmospheric blending. These are art-review controls rather than engine lighting parameters.

Example:

```json
{"id":"bridge-front","target":"noodle_layer_bridge_front","module":"noodle_scenery_layers","pos":[0,-144,28],"scale":1.85,"band":"bridge"}
```

Use the same position in XY and the same scale for aligned component cards, changing Z independently. Inspect at a second camera angle instead of merely making layers darker. For truly parallel cards viewed from the front, sorting by Z and then paint order is sufficient, even for an oblique camera. This would not be sufficient for arbitrary intersecting or rotated 3D surfaces; those are not supported. The preview rejects cards crossing the near plane rather than pretending to clip them correctly. The viewer does not load LDtk rooms, author collisions, animate FX, evaluate world lights, reproduce all runtime shaders, or automatically map preview Z to runtime placement policies.

## Asset Inspector follow-up

The renderer is a small library in `asset_index/scene_preview.py`: `load_scene`, `Assets`, `render`, and `write` are separable. The renderer accepts a frame-loading callback and returns the image, depth view, pick buffer, and report. A future Inspector view can hold an `Assets` instance for a fixed publication, render on edits, use the pick ID to select a card, and link its target to the existing asset detail view. The first pass needs no server or browser changes. The CLI reads trusted local recipes; a server endpoint should restrict file paths and source adapters to its allowed assets, enforce resource limits, and not expose unrestricted local file loading.

The gallery is deliberately a preview recipe only; it does not modify the Noodle Temple level or engine renderer. Its explicit depth values are an artistic experiment pending actual per-placement spatial depth authoring in the game. Review scene and depth views together before exporting any real level placements.
