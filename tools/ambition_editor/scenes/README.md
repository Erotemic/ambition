# Offline 2.5D scene preview

This is an art-composition tool, not an engine or a new level format. It reads individual logical sprite frames and camera-independent textured spatial props through the same perspective or orthographic camera. Upright sprite cards and solid faces share per-pixel eye-depth composition. It has no dependency on a Bevy window. The first authored scene is `noodle_spring_gallery.json`, a Noodle Temple bridge over a soda spring.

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
- `depth.png`: diagnostic topmost opaque depth, blue (far) to amber (near); background is dark. The range is the actual eye-depth range of the selected opaque pixels, not the center Z of each object.
- `pick.png`: lossless RGB object ID buffer. Decode `R + 256*G + 65536*B`, with zero for background, and look up `pick_id` in either `cards` or `solids` in the report. Only a pixel of alpha >= 128 claims a pick ID; transparent and more translucent scenery still contributes to the color image.
- `report.json`: camera and output dimensions; each rendered card's ID, target, exact source or selected bundle, logical frame size, position, projected quadrilateral, depth, opacity and coverage. `projected_opaque_pixels` counts the card's projected pixels above the alpha threshold; `topmost_opaque_pixels` counts those not covered by another pixel above that threshold. For solids the report also records the model, local bounds, face count and each projected front-facing face. These are inspection heuristics, not exact perceptual visibility. The report schema is version 3. Solid face records use `screen_polygon` for both triangles and quads. Card records still use `screen_quad`.

## Scene recipes (versions 1 and 2)

World X points right, Y points up, Z points toward the reference camera. The play plane is Z=0. Camera target is on the play plane; view height is the world height framed there by an untilted camera. Perspective uses a vertical FOV (22 degrees by default, matching the reference lens in the current runtime); the eye distance is derived from that height and FOV. Yaw and pitch are degrees. The camera orbits the target without automatically changing the scene's placements. Orthographic mode keeps the same reference plane scale but does not apply perspective size changes.

A card has a stable `id` and `pos: [x,y,z]`, and exactly one of `target` (sprite target name) or `image` (PNG path relative to the recipe). `module` and `category` are explicit source-mode adapters, e.g. `noodle_scenery_layers` in `props`. `row` and `frame` default to `idle`, `0`. `scale` is world units per logical frame pixel; `anchor` is normalized within the original untrimmed image, with Y down (default `[0.5,1]` is bottom center). A flipped card mirrors its X anchor. All cards remain XY-parallel. `band` is an arbitrary label for filtering, not a depth. `paint` breaks same-depth ties; declaration order breaks remaining ties. Optional `tint` multiplies RGB, `opacity` multiplies alpha, and the global `fog_color`, `fog_distance` and `fog_max` control rearward atmospheric blending. These are art-review controls rather than engine lighting parameters.

Example:

```json
{"id":"bridge-front","target":"noodle_layer_bridge_front","module":"noodle_scenery_layers","pos":[0,-144,28],"scale":1.85,"band":"bridge"}
```

Use the same position in XY and the same scale for aligned component cards, changing Z independently. Inspect at a second camera angle instead of merely making layers darker. The renderer resolves intersecting cards and solid faces by eye depth at each pixel, using perspective-correct inverse depth or linear depth for orthographic projection. Paint order and declaration order resolve ties only. The preview rejects surfaces crossing the near plane rather than attempting clipping. The viewer does not load LDtk rooms, author collisions, animate FX, evaluate world lights, reproduce all runtime shaders, or automatically map preview Z to runtime placement policies.

### Spatial props (version 2)

Version 1 card-only recipes remain supported. A version 2 recipe can add a `solids` list alongside `cards`:

```json
{"id":"spatial-bridge","model":"spaghetti_bridge","pos":[0,-76,0],"scale":1,"density":2,"band":"bridge"}
```

A solid references a named procedural model rather than a pre-projected sprite. The `module` field defaults to `spatial_noodle`; `Assets.model` resolves a source model from `ambition_sprite2d_renderer.authoring.<module>.build(model, density)`. The local origin of the three initial models is the center of the base walking surface. `scale` multiplies all three world axes. `density` (1–4) changes texture sampling, never geometry. `band`, `paint`, `tint`, and `opacity` work for both representation types. Source mode is required for solids: they do not yet have a runtime publication format, and published mode must not silently load source geometry instead.

The Noodle source models are `spaghetti_bridge`, `lasagna_landing`, and `lasagna_staircase`. Their reusable primitives live in `authoring/spatial_prop.py`, and their geometry/material recipes live in `authoring/spatial_noodle.py`. `Surface` specifies four local XYZ corners in texture order, an RGBA image, and optional two-sided visibility. The surfaces are nondegenerate parallelograms with outward normals; UVs map the entire image to the surface. A fixed world light shades faces in the preview, independent of camera angle. The source textures do not contain illustrated top or side faces. `Triangle` provides three corners, explicit normalized UV coordinates, and optional unit vertex normals. `sweep_tube` builds continuous rings along a sampled path, with optional caps and variable radii. It uses a transported frame to avoid abrupt turns in the cross section. The preview interpolates UVs and normals with perspective correction and uses a half-open edge rule for triangles. The model is presentation geometry, not a collision volume.

Compare the original and revised galleries without deleting either recipe:

```sh
scene=tools/ambition_editor/scenes/noodle_spring_gallery_spatial.json
python -m asset_index.scene_preview "$scene" --assets source --out .agent/scene_previews/spatial_front
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/spatial_oblique
python -m asset_index.scene_preview "$scene" --assets source --yaw -22 --pitch 15 --out .agent/scene_previews/spatial_reverse
python -m asset_index.scene_preview tools/ambition_editor/scenes/noodle_spatial_study.json --assets source --out .agent/scene_previews/spatial_study
```

Use `--only spatial-bridge` to inspect the bridge, or `--hide near-curtain` to remove a foreground card. The revised scene has 53 cards and five solid instances, including three deck/landing components that meet at the same walk height. Both original and revised scenes use ordinary cards for characters and remaining scenery.

### Runtime boundary

This change intentionally stops at the offline renderer and authoring representation. It does not introduce gameplay geometry or a new LDtk entity type. The next runtime step should publish a prepared spatial representation from the same authored surfaces (triangulated geometry, normals, UVs, textures and stable model origin). Integrate that into the existing 2.5D mesh presentation path, rather than adding a second camera or physics scene. Prepared assets should share meshes and materials across instances; use texture atlases or suitable material batches rather than creating one draw call per face. Keep the existing sprite representation for 2D, and keep physics and level collisions independently authored in their normal 2D system. Verify perspective occlusion against the offline crossing-surface test and an actual game capture. Do not convert existing props globally or replace their sprite assets until this path is working.

The preview accepts textured parallelograms and triangles. It does not yet accept arbitrary polygonal faces, arbitrary instance rotations, near-plane clipping, shadows or physically based material shaders. Its fixed-light, per-pixel compositing is a geometry and art-review oracle, not a claim about runtime performance.

## Asset Inspector follow-up

The renderer is a small library in `asset_index/scene_preview.py`: `load_scene`, `Assets`, `render`, and `write` are separable. The renderer accepts frame- and model-loading callbacks and returns the image, depth view, pick buffer, and report. A future Inspector view can hold an `Assets` instance for a fixed publication, render on edits, use the pick ID to select a card or solid, and link its target or model to the existing asset detail view. The first pass needs no server or browser changes. The CLI reads trusted local recipes; a server endpoint should restrict file paths and source adapters to its allowed assets, enforce resource limits, and not expose unrestricted local file loading.

The gallery is deliberately a preview recipe only; it does not modify the Noodle Temple level or engine renderer. Its explicit depth values are an artistic experiment pending actual per-placement spatial depth authoring in the game. Review scene and depth views together before exporting any real level placements.

## Spring Gallery refinement

`noodle_spring_gallery_refined.json` replaces the near curtains and central
painted arch with solid noodle sweeps. The scene also uses a horizontal soda
lake, revised rail geometry and recessed lasagna faces. The earlier scene
recipe remains available for comparison. The solid models for the bridge,
landing and stairs use the revised materials in both recipes. This is not a
pixel-identical archive of the earlier renders.

The walk planes and placement bounds of the bridge deck and landing remain
unchanged. The new landing uses a world-space texture field and recessed
triangulated side panels. Texture density controls sampling, not geometry.
The noodle sweeps have explicit depth, radius, lengthwise UVs and continuous
side normals. They do not fix intersections between distinct strands.

Use the same render command as before with the new recipe.

```sh
scene=tools/ambition_editor/scenes/noodle_spring_gallery_refined.json
python -m asset_index.scene_preview "$scene" --assets source --out .agent/scene_previews/refined_front
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/refined_oblique
python -m asset_index.scene_preview "$scene" --assets source --yaw -22 --pitch 15 --out .agent/scene_previews/refined_reverse
python -m asset_index.scene_preview tools/ambition_editor/scenes/noodle_spatial_study_refined.json --assets source --out .agent/scene_previews/refined_study
```

The renderer depth-tests opaque pixels first. It sorts partial-alpha
fragments only when they can contribute in front of the opaque result.
This retains the original paint-order tie rule and avoids sorting all of
the triangles for each pixel. The color image and pick image still come
from the same composition. This is an offline renderer; do not infer
runtime draw-call or frame-time costs from this implementation.

## Preferred Noodle scenery: flat elevations (V5)

`noodle_spring_gallery_flat.json` is the current composition reference.
Every placement in this scene is an upright flat sprite card. Depth is
provided by independently authored positions, parallax, and occlusion;
artwork must not paint a receding top, side, arch interior or stair plane.
`noodle_flat_elevation_study.json` isolates the new front-readable artwork.

The shared `_noodle_flat_art.py` authoring helpers revise 21 existing targets
without renaming them or changing their logical frames. Nine additional
`noodle_flat_scenery` targets provide cavern masks, curtains, water banks,
and larger lasagna banks. The existing prop catalog remains additive.
Individual surfaces may have decorative shading, but their drawings must
not encode a camera angle. Review existing level placements after refreshing
artwork, especially where older silhouettes were used as a visual walk edge.

The earlier V2-V4 spatial mesh experiments remain optional authoring tools
and comparison recipes, not the preferred representation of Noodle scenery.
They still reference the current sprite library and are not frozen renders.

```sh
scene=tools/ambition_editor/scenes/noodle_spring_gallery_flat.json
python -m asset_index.scene_preview "$scene" --assets source --out .agent/scene_previews/flat_front
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/flat_oblique
python -m asset_index.scene_preview "$scene" --assets source --yaw -22 --pitch 15 --out .agent/scene_previews/flat_reverse
python -m asset_index.scene_preview tools/ambition_editor/scenes/noodle_flat_elevation_study.json --assets source --out .agent/scene_previews/flat_study
```

These recipes are offline artistic studies, not exported level placements.
They need no runtime mesh support. Authored physical depth per placement
and in-game review are still necessary to reproduce this composition.

### Noodle Spring Gallery V6: flat material and composition polish

`noodle_spring_gallery_polished.json` is the current preferred scene. It uses
only upright flat cards at independent depth coordinates. It keeps the V5
Scout position and bridge attachment line, adds separate recessed cavern,
buttress, hanging tangle and root-fringe cards, and deliberately lowers
foreground railings and background contrast. The former flat and mesh scene
recipes remain useful historical composition layouts; because they reference
shared targets, their art will reflect the current source revision.

`noodle_flat_polished_study.json` isolates the revised architectural elevations.
No mesh, LDtk placement, collision, or Bevy runtime changes are required.

### Noodle Spring Gallery V7: woven pasta and lantern light

`noodle_spring_gallery_lanterns.json` is the preferred flat composition.
It uses separate upright cards for woven bridge ribbons, forked willow
silhouettes, hanging boughs and scalloped cave overhangs. The bridge walk
edge, three bridge placements and Scout placement remain unchanged.
`noodle_flat_woven_study.json` shows the bridge and three willow variants.

Optional `card_ambient` and `card_lights` fields control preview-only RGB
illumination of cards. Each light has a world position, positive radius,
RGB color and strength in [0,2]. Its contribution is zero outside its
radius. The field is sampled on the card before projection and fog. It
changes neither alpha nor depth/picking, and does not cast shadows or
illuminate solids. Existing recipes without these fields retain their
appearance. Use `--no-card-lighting` to compare the same recipe without it.

Use `--source-density 2` or `3` to repaint supported flat procedural cards
at higher raster density without changing logical dimensions, anchors or
publication sizes. Other source assets use their usual frames. This option
requires `--assets source`. The report gives both logical `frame_size` and
`raster_size`. It does not change runtime publication or memory budgets.

### Noodle Spring Gallery V8: sugar and shoreline geology

`noodle_spring_gallery_shoreline.json` is the preferred flat composition.
It keeps the V7 bridge and Scout placements, revises existing crystal and
arch targets in their logical frames, and adds separate broken and
overhanging lasagna bank cards. The new bank silhouettes are decorative
formations, not replacement collision surfaces. Vegetation is registered
to their visible crowns. The foam crest shares the front water card's
logical frame, XY, scale and physical depth; a later paint order keeps
the foam attached to the waterline from either camera direction. Bubble
plumes are separate cards, not painted top-view ripples.

`noodle_flat_shoreline_study.json` isolates the new geology with a neutral
front camera. Use `--assets source --source-density 2` for both scenes.
These remain offline art studies, not runtime placement changes.

### Noodle Spring Gallery V9: recognizable lasagna

`noodle_spring_gallery_lasagna_readability.json` preserves all 77 V8
card placements, depths, sizes, lighting, and all non-lasagna cards.
Lasagna now uses red tomato ragu, distinct ricotta, pale pasta sheets and
browned cheese crust. All shapes remain frontal elevations; the existing
legacy white_lasagna target IDs are retained for compatibility. Only the
lasagna tint values were neutralized slightly to preserve the warm filling
colors behind the cool fog. No collision or runtime geometry changes.

`noodle_flat_lasagna_readability_study.json` shows all eight affected
lasagna silhouettes head-on, without tinted scenery or atmospheric fog.
Use `--assets source --source-density 2` for both recipes.

### V10 material polish (same V9 scene recipes)

The eight lasagna elevations now use shared pasta course boundaries, localized
compression of fillings, irregular folded pasta edges, and thicker toasted
cheese crowns. `noodle_spring_gallery_lasagna_readability.json` and
`noodle_flat_lasagna_readability_study.json` are unchanged: all 77 gallery
cards, their depth registration, and the terrain's original profile/anchors
are retained. Preview with `--assets source --source-density 2`.

### V11: Cavern composition (flat elevations)

`noodle_spring_gallery_cavern.json` builds on the V10 lasagna artwork and
V9 gallery recipe. It is the preferred cavern composition study: 84
independent XY cards, including 17 new cavern placements at separate
world depths. Ten flat source targets in `noodle_cavern_layers` provide
irregular aperture rims, quiet recess silhouettes, mineral shelf/needle
banks, and hanging pasta drapery. Earlier gallery recipes remain unchanged.
The walk line, Scout, all lasagna, bridge, water/foam, architecture and
lantern placements are preserved. Only competing cavern masks/fringes are
removed, with two distant webs and the rear curtain reduced in opacity.
Fog/background values are composition-specific. No shadows are baked into
any artwork. The foreground rim and rear hollow are separate cards, not
painted tunnel walls or solid geometry. `noodle_cavern_layer_study.json`
exercises the ten new targets separately at multiple depths.

```bash
PYTHONPATH=tools/ambition_editor python -m asset_index.scene_preview \
    tools/ambition_editor/scenes/noodle_spring_gallery_cavern.json \
    --assets source --source-density 2 --yaw 18 --pitch 8 \
    --out .agent/scene_previews/cavern_oblique
```

These are authored preview placements, not runtime level edits.

### V12: Short liquid flipbooks, tile repetition and time sampling

The `noodle_spring_gallery_fizz.json` recipe builds on the V11 cavern. Dry
scenery, the route, lantern lights and mean waterline elevations are unchanged.
It replaces the static water cards and foam/bubble decorations with animated
flat cards. `noodle_soda_loop_study.json` shows the same pieces in isolation.

`noodle_liquid_loops.py` follows `super_mary_o_construction.py`'s castle lava:
a fixed-canvas wave cap sits above a separately repeatable body. The foam is
another transparent cap-sized card, on the same plane with higher paint order.
All three repeat every 128 logical pixels horizontally. The 32-pixel cap has a
mean waterline at row 18; its bottom pixel row exactly matches the top and
bottom rows of the 64-pixel body. Body tiles can be stacked without a seam.
The five new targets publish eight-frame looping `idle` rows at 120 ms/frame
(960 ms total). The 428,032 logical RGBA texels across all 40 frames are about
1.63 MiB before packing, tiering and compression. Repeating the lake does not
increase the sprite-sheet texel budget. The material palette and wave painter
can be reused for additional liquids; no fluid solver or collision changes.

The preview supports `repeat: [nx, ny]` (default `[1,1]`, each count 1–32),
which repeats the image at native logical scale before projection, and optional
`loop_frames` and `frame_ms` fields. `frame` is the starting phase offset.
`--time-ms` samples a deterministic elapsed time; no wall clock or game state
is involved. A source prop module may expose `source_frame(target,row,index,
density) -> (RGBA image, logical_size)`. Published mode still reads the exact
selected sheet. `--loop-ms` writes an optional `loop.gif` in the output folder;
choose a duration that is a common multiple of the card loop periods, and a
step in multiples of 10 ms. Preview timing is specified in the recipe, not
inferred from the published animation metadata. The new recipe uses the same
clock as the authored sheets. Repeated images are rasterized into one preview
card; this is not a statement about runtime batching.

```sh
scene=tools/ambition_editor/scenes/noodle_spring_gallery_fizz.json
python -m asset_index.scene_preview "$scene" --assets source --source-density 2 --time-ms 360 --out .agent/scene_previews/fizz_phase3
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --size 960 540 --loop-ms 960 --step-ms 120 --out .agent/scene_previews/fizz_loop
python -m asset_index.scene_preview tools/ambition_editor/scenes/noodle_soda_loop_study.json --assets source --source-density 2 --loop-ms 960 --step-ms 120 --out .agent/scene_previews/fizz_study
```

Runtime placement: the three horizontally repeating targets register
`repeat_width: Some(128.0)`. Use the existing Structure prop draw mode and
128-world-unit period (at nominal scale), align the cap's bottom with the
body's top, place foam at the cap with matching size and X origin, and order
foam after cap. Stack separate body rows where a deeper pool is needed.
Keep cap/foam on the same idle clock. Plumes and foam patches are ordinary
nonrepeating props. The existing prop animator plays `idle` rows. The gallery
has independent preview phase offsets for variety; these are not new runtime
placement fields. Tiled cap/body have deliberately occupied frame edges, so
publication's generic clipped-edge diagnostic can report them. Do not shrink
or trim these frames to silence it: the exact edge rows are construction seams.
Runtime level placement, actual animation playback, and GPU cost are not yet
verified. Static cascades and terrace architecture remain unchanged.

### V13: Ambient liquid and vegetation flipbooks

`noodle_spring_gallery_ambient.json` preserves all V12 card positions, scales,
depths, and lighting. Fifteen existing placements select animated replacements:
the two soda cascades, central terraces, four willows/saplings, and eight
hanging curtain/tangle/drapery placements. The V12 lake is unchanged. No solid
models, runtime room or collision edits. Existing static target IDs remain
available; the 25 new targets are opt-in.

`noodle_ambient_loops` shares the V12 128x32 wave cap and 128x64 body seam for
broth, butter, oil, lava and water. Each has a material-specific body painter:
thermal currents and sparse simmer bubbles, slow broad golden ribbons,
traveling oil glints, glowing lava crust seams, or blue ripples. The new
112x128 broth steam is an independent transparent overlay. Vertical water and
soda sheets use a 64x128 periodic falling pattern. Stack identical-width
vertical cards at 128-unit intervals (nominal scale); the runtime repeat_width
facility only repeats horizontally. Cascade, terrace, fountain and vent
variants are complete frontal props with fixed nominal dimensions. Sway
variants use the existing elevation artwork and small horizontal displacements
with top or root attachment regions pinned; these are not physics objects.

All targets have an 8-frame looping idle row. Liquids and fountains use 120ms
per frame; butter, oil, steam and foliage use 240ms. Common preview period:
1920ms. Repeating liquid tiles adds no authored texture pixels. Full-sheet
sway flipbooks do cost more atlas space: the 25 targets together comprise
26.76 MiB of logical RGBA texels before packing and tiering (about 19.50 MiB
for foliage). This is a low-compute authoring choice, not a measured runtime
performance improvement; a shared displacement/part-animation path may be
preferable for large quantities of animated foliage. Static alternatives
remain available. Preserve equal clocks and X registration on adjacent
liquid pieces. Use Structure draw boxes to align fixed logical dimensions;
for hanging assets position the top edge at the attachment. Preview-only
phase offsets are not a runtime authoring field.

```sh
scene=tools/ambition_editor/scenes/noodle_spring_gallery_ambient.json
PYTHONPATH=tools/ambition_editor python -m asset_index.scene_preview "$scene" \
    --assets source --yaw 18 --pitch 8 --size 960 540 \
    --loop-ms 1920 --step-ms 120 --out .agent/scene_previews/ambient_loop
```

`noodle_ambient_material_study.json` compares liquids, steam and falling sheets.
`noodle_ambient_architecture_study.json` shows animated fountains and vegetation.
All animation is visual; no new fluid solver, damage, buoyancy, or moving
collision. Actual in-game placement/playback and memory or GPU profiling are
not verified. Runtime vertical stacking is manual, not a new repeat-height
schema. Generic publication edge warnings are expected for intentionally
tileable liquid faces.
