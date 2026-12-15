# Math Dimension mountains (V12, after V11)

V22 changes the terrain and replaces the V12 collision proposal. See
[the V22 route description](math_mountains_v22.md) for the current design.

Two proposed outdoor regions with vertical routes. They do not add LDtk
rooms or change the existing Math Dimension topology. The eight Scene
Composer views use the same positions for each region.

## Takagi Mountains

A piecewise linear envelope has a finite four-term Takagi sum on each
nonflat interval. Sample it on 48-unit intervals and round the heights to
the 16-unit collision grid. The main peak is 1,152 units above the approach.
The secondary peak is 1,056 units high. Broad flat terraces interrupt the
climb; the ridge has a saddle between the peaks. Each change in height is
at most 64 units. The player can approach the ridge from either side.

## Cantor Gorge

The two walls rise to 1,088 units. Sixteen alternating 32-unit-thick rock
shelves rise 64 units at a time, with a 48- to 64-unit gap between adjacent
shelf edges. The last shelf is 64 units below the right rim. A continuous
144-unit-high tunnel beneath each wall opens into the gorge. The tunnel
has a rear rock wall but no collision in its passage. Three generations
of Cantor intervals form mineral veins in the cliff faces. The veins are
not holes in the collision geometry.

## Art and collision

`math_mountain_layers.py` defines the terrain rectangles and paints the
same frontal profiles. The new static cards have transparent margins.
They use half-resolution source art at scale 2 to limit raster size.
The rock facets and strata use world coordinates across the ridge chunks.
Far mountains use finite Takagi sums; the floating Pascal crystal shows
the odd coefficients of Pascal's triangle. Existing sky objects and
rooted vegetation remain independent cards. No baked actors or runtime
mesh generation. Only the abstract sky objects float without support.

`tools/ambition_editor/authoring/math_mountains_v12_collision.json` contains
proposed solid rectangles on the 16-unit grid, in world coordinates
(X right, Y up). It is not a runtime map. It uses the same definitions as
the visible play-terrain cards. Do not transfer rear or foreground cards,
cutaway rock, or the Scout preview into collision. The movement estimate
uses the default jump speed, gravity and run speed; it does not model
actor extents, acceleration or collision. Check the routes in the game
when the new rooms are placed and connected. Use edge exits, not doors,
for outdoor connections. The map location and wrap circumference remain
open decisions.

## Preview

From the Ambition root:

```sh
python scripts/asset_inspector.py scene render math_takagi_mountains_overview --out .agent/scene_previews/takagi_overview
python scripts/asset_inspector.py scene render math_takagi_mountains_ascent --out .agent/scene_previews/takagi_ascent
python scripts/asset_inspector.py scene render math_takagi_mountains_summit --out .agent/scene_previews/takagi_summit
python scripts/asset_inspector.py scene render math_cantor_gorge_overview --out .agent/scene_previews/cantor_overview
python scripts/asset_inspector.py scene render math_cantor_gorge_climb --out .agent/scene_previews/cantor_climb
python scripts/asset_inspector.py scene render math_cantor_gorge_tunnel --out .agent/scene_previews/cantor_tunnel
```

Rebuild all eight JSON views and the collision proposal with
`python tools/ambition_editor/scenes/build_math_mountain_studies.py` only
when you intend to replace hand edits. No shared registration table or
existing room is changed. Sprite publication and runtime integration
remain separate. Scout source preview uses the CairoSVG fallback here.
