# Spring Gallery: spatial architecture pass

This pass extends the V2 spatial preview. It adds source models and scene
recipes, not a runtime mesh publication path or a level format.

## Representation rule

- Use sprite cards for characters, particles, distant planar silhouettes and
  foliage where the image itself does not imply a fixed viewing direction.
- Use multiple cards for foliage, curtains and decorative compositions when
  their spatial separation is important and each image represents a plane.
- Use spatial geometry for objects whose depth affects their silhouette,
  support, openings or occlusion. Examples include columns, arches, bridge
  decks, stairs, substantial terrain, basins, and buildings.

Keep material patterns in local surface coordinates. Do not draw a side face,
foreshortened top, or projected shadow into an upright architecture card.
Use the same camera and physical depth compositor for the two representations.

## Authoring models

`authoring/spatial_architecture.py` supplies a convex profile extrusion with
shared planar cap UVs, and a lathe for ordered radius-height profiles with
closed ends. A profile must be authored without self-intersections. These
primitives build visual surfaces, not collision or physics volumes.

`authoring/spatial_noodle_architecture.py` supplies eight model IDs:

- `natural_macaroni_arch`: annular extrusion with raised pasta ribs.
- `temple_column` and `temple_column_lit`: stepped plinth, lathed tapered
  shaft, narrow flutes, gold collars, capital and optional attached lantern.
- `grand_gateway`: two columns support an extruded masonry arch. Both sides
  have raised trim and a keystone emblem. The central opening is empty space.
- `bread_bank`: extruded bread-crust foundation.
- `soda_spring_terraces`: three supported hollow bowls, horizontal water
  surfaces below their rims and inclined transparent water sheets.
- `soda_cascade`: raised source and catchment basin.
- `arch_pedestal`: support for the earlier spatial pasta arch.

Use the explicit solid `module` field (`spatial_noodle_architecture`) in
scene recipes. This does not require changes to `scene_preview.py`.
Texture density changes the raster sampling, not the geometry. Column and
basin anchors are local ground Y=0. The bank anchor is its upper surface.

## Inspect the scene

From the repository root:

```sh
export PYTHONPATH="$PWD/tools/ambition_editor${PYTHONPATH:+:$PYTHONPATH}"
scene=tools/ambition_editor/scenes/noodle_spring_gallery_architecture.json
python -m asset_index.scene_preview "$scene" --assets source --out .agent/scene_previews/arch_front
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/arch_oblique
python -m asset_index.scene_preview "$scene" --assets source --yaw -22 --pitch 15 --out .agent/scene_previews/arch_reverse
python -m asset_index.scene_preview tools/ambition_editor/scenes/noodle_spatial_architecture_study.json --assets source --out .agent/scene_previews/arch_study
```

The V2 scene remains unchanged for comparison. The new scene retains Scout,
the bridge and the play-plane placements. All major painted arch, column,
lantern, bread-bank, and soda-terrace placements have been replaced. The
arch supports, gateway foundation and two repositioned distant crystal cards
are deliberate composition adjustments. The scene-specific test prevents the
removed painted structural cards from returning to this recipe.

The distant noodle webs, curtains, willows, crystal clusters, reeds and
flowers still use existing sprite artwork. Some of these sprites have baked
volume cues and need a later review. The cave enclosure, contact shadows,
surface lighting, liquid animation, runtime mesh publication, and LDtk
placement are not implemented here. The columns, water and stone materials
are first-pass spatial art, not final art. The authored colors are albedo;
lighting comes from the preview's existing world-fixed lighting.
