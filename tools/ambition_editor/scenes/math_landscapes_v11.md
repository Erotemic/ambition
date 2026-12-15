# Math Dimension landscape studies (V11, after V10)

Six editable source-mode studies: Zeno's existing aqueduct room (overview,
deck, valley, reservoir) and two **proposed** landscapes, Surreal Grove and
Affine Escarpments. The latter two do not create LDtk rooms or routes.

The new `math_landscape_layers` module publishes sixteen independent static
XY cards. Gaussian mixtures and windowed Fourier sums define mountain
silhouettes; the colored area beneath the curve is the mountain itself.
Dyadic cliffs have successively halved widths. Voronoi rocks are genuine
finite nearest-site cells clipped to a frontal landform silhouette. The
surreal grove contains blue-red and red-blue stalks of length 2, 3, and 4
(values +/-1/2, +/-1/4, +/-1/8) and mixed red/blue/green game graphs. The
mixed graphs are not asserted to be numbers. The Hackenbush cards are
background specimens, not interactive plants. A future cuttable version
should use actual graph edges and remove components disconnected from ground.

The affine landscape uses sheared slabs, a unit circle and its image under
a symmetric linear map, a sampled linear saddle field, and two projected
planes sharing a line. These are abstract floating forms, not floor planes.
No new 3D runtime geometry, simulation, baked animals, or animated-looking
scenery is introduced. All new vegetation and ordinary landforms attach to
banks at their own depth. The scene generator uses the V10 bank and tile
helpers. The existing Zeno reservoir prop receives only frontal island-rock
strata and a source-preview adapter; the aqueduct publication art is unchanged.
Existing water, boat, architecture, collision and actors remain authoritative.
The preview includes Scout for scale, not the room's NPCs/enemies/labels.

## Preview from the Ambition root

```bash
python scripts/asset_inspector.py scene render math_zeno_aqueduct_deck --out .agent/scene_previews/zeno_deck
python scripts/asset_inspector.py scene render math_zeno_reservoir_layered --out .agent/scene_previews/zeno_reservoir
python scripts/asset_inspector.py scene render math_surreal_grove_study --out .agent/scene_previews/surreal_grove
python scripts/asset_inspector.py scene render math_affine_escarpments_study --out .agent/scene_previews/affine_escarpments
```

Rebuild the six JSON recipes with `python tools/ambition_editor/scenes/build_math_landscape_studies.py`
only when intentionally replacing hand edits. All new targets are bounded
static constructions. No shared registration table or map asset changes.
Runtime placement and sprite publication remain separate; if adopting the
island art, regenerate `math_zeno_reservoir` specifically. Do not transfer
preview-only Scout or existing room props into backdrop registration. The
reservoir's existing water art is not a new liquid animation implementation.
