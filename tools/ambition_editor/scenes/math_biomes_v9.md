# Math Dimension biomes — V9 (after Math Town V8)

New static source targets in `math_biome_layers.py` and six editable Scene
Composer studies. V8's approved town, floating sky objects and source assets
are unchanged. The outdoor recipes preserve the existing room-coordinate
Great Tree, curiosities, farm, sequence plots and rabbit field. The old
painted far-tree strips are omitted from the Woods studies in favor of
independently placed recursive trees. Source-only adapters for the existing
Woods and Meadow props draw at 1 px/world unit by default while preserving
their original 2 px/world-unit logical frame and unchanged publication.

- `math_fractal_woods_layered`, `math_fractal_woods_east_layered`: three forest
  depth bands, binary branching trees, Pythagoras square trees, Koch shrubs,
  Sierpinski rocks, fern undergrowth, and soil cutaway. Both existing floor
  shafts are left open; the shaft-back cards are scenic rear walls only.
- `math_fibonacci_meadow_layered`, `math_fibonacci_meadow_east_layered`:
  sequence-scaled land parcels, golden-angle sunflower seeds and rosettes,
  separate distant hills and near flower fields. The existing square plot
  platforms remain the authority for traversal.
- `math_fractal_roots_layered_study`, `math_mobius_mine_layered_study`: proposed
  layered replacements for the current opaque room-wide art. Floor/ceiling
  heights and shaft positions follow the current rooms. The mine half-twist
  track follows the existing geometry; the switch, carts, lamps, ladder and
  other interactive/room details still need integration. The current mine
  gravity behavior is untouched. Do not transfer these studies as a full
  room replacement.

All new assets are static frontal XY cards. The only projected solids are
reused V8 sky assets. The recursion is explicitly bounded; the new assets
avoid escape-time fractal rasterization and have no runtime mesh dependency.
No new actual doors, collision, map topology or runtime behavior are authored.

## Preview

From the repository root:

```sh
python scripts/asset_inspector.py scene render math_fractal_woods_layered --out .agent/scene_previews/fractal_woods
python scripts/asset_inspector.py scene render math_fibonacci_meadow_layered --out .agent/scene_previews/fibonacci_meadow
python scripts/asset_inspector.py scene render math_fractal_roots_layered_study --out .agent/scene_previews/fractal_roots
python scripts/asset_inspector.py scene render math_mobius_mine_layered_study --out .agent/scene_previews/mobius_mine
```

The companion east recipes share the same placements as their west views.
The source generator `build_math_biome_studies.py` recreates the recipes;
rerun only when deliberately replacing hand edits. Source preview and
clipping checks were performed; publication, runtime transfer, and in-game
playtesting are deferred. Scout preview used the CairoSVG fallback.

No shared registration tables, LDtk files, backdrop configuration, or V8
source files are modified. For runtime integration, exclude the `room-props`,
`play-plane`, and `ground` bands from scenery transfer; reconcile the old
forest backdrop props and the new land-cutaway/shaft-back bands with the
actual room bounds before enabling them. The underground studies require
an explicit split of their old combined room art before transfer.
