# Spatial white-lasagna terrain (V4)

The `spatial_noodle_lasagna` authoring module provides camera-independent,
closed textured triangle meshes. Local coordinates are X right, Y up, Z
near the reference eye. All walking surfaces are horizontal. The scene
renderer, not the art, determines the visibility and illumination of faces.

| Model | Local envelope (X, Y, Z) | Registration |
|---|---|---|
| `lasagna_landing` | 360 x 270 x 216 | walking surface at Y=0 |
| `white_lasagna_cliff` | 360 x 270 x 216 | walking surface at Y=0 |
| `white_lasagna_ledge` | 360 x 90 x 216 | walking surface at Y=0 |
| `lasagna_platform` | 152 x 36 x 88 | walking surface at Y=0 |
| `lasagna_staircase` | 216 x 84 x 116 | tread heights 0, 30, 60 |

Pasta sheets protrude from the recessed ricotta and spinach filling. The
surface is a connected exterior: layer boundaries and stepped transitions
share vertices, and there are no duplicate buried caps. Erosion is kept
within the authored envelope. The top lip, bottom, and exposed treads keep
exact rectangular footprints; these constraints preserve contacts with the
bridge and the surrounding scenery. Ingredient-specific albedo atlases are
sampled in local material coordinates and contain no directional lighting or
preprojected faces. Texture density changes texture resolution only.

The old sprite targets and V1–V3 scene recipes remain available. V4 adds
`noodle_spring_gallery_lasagna.json`, changing only the five `lasagna_landing`
model references to use the new authoring module. All camera parameters,
positions, scales, tints, and other models remain unchanged. A separate
`noodle_spatial_lasagna_study.json` previews the cliff, ledge, platform and
stairs. These are preview models, not runtime mesh assets, collision shapes,
or replacements for the existing static sprite catalog.

Run from the Ambition checkout:

```bash
export PYTHONPATH="$PWD/tools/ambition_editor${PYTHONPATH:+:$PYTHONPATH}"
scene=tools/ambition_editor/scenes/noodle_spring_gallery_lasagna.json
python -m asset_index.scene_preview "$scene" --assets source --yaw 18 --pitch 8 --out .agent/scene_previews/lasagna_oblique
python -m asset_index.scene_preview "$scene" --assets source --yaw -22 --pitch 15 --out .agent/scene_previews/lasagna_reverse
```

The current software renderer rasterizes all individual triangles. The
layered cliff is substantially more detailed than the old painted-strata
model, so rendering full galleries is more expensive. The geometric layer
resolution and texture density are separate; a future publication path can
select mesh LODs and batch material surfaces. Fine texture filtering and
lighting remain renderer concerns.
