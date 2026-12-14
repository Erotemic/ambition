# Fantasy Barrows: first layered scenery studies

These offline scene recipes reference the Fantasy LDtk room layout in the
46a29038 source snapshot. They are art studies, not new runtime placement
or collision authority. Source coordinates are room-local X, negative
room-local Y, and continuous Z toward the camera. The play plane is Z=0.

- `fantasy_barrow_entrance_layered`: the existing moor entrance at the west
  foot of the King's mound. Terrain reference includes the existing 96-unit
  rise, summit, and descent, and the stone-row knoll. A continuous scenic
  entrance hillside sits behind a single continuous reference ground
  profile (flat approach, rise, summit and descent); the embedded portal
  reuses the original arch and threshold at the original fixture coordinates
  without the competing standalone mound. These are preview replacements,
  not additional geometry or a runtime substitution. Standing stones in the
  rear landscape are scenery only, not traversal destinations.
- `fantasy_barrow_family_graves_layered`: the existing descending steps,
  pit, ledge and deep passage. The solid and one-way grid rectangles are
  reconstructed from the LDtk collision cells for the preview, not exported.
- `fantasy_barrow_royal_tomb_layered`: existing arena geometry and royal
  canopy, sarcophagus and salvaged electronics. The ancient stonework and
  later scavenged technology deliberately have distinct materials.

All three recipes contain actual reusable target IDs, independent of the
legacy draw-order buckets. `reference-geometry`, `existing-fixtures` and
`play-plane` cards are visual stand-ins, not additional room placements.
Do not export them alongside existing runtime geometry or props. Existing
fixtures use uniform source-frame scaling and a bottom-center anchor, so
some differ slightly from the runtime entity's exact rectangular extent.
Not every interactable, actor, door skin or trap is reproduced; this pass
makes no story or encounter changes. Lighting is a preview study, not a
runtime lighting specification. Foreground rock shelves are visual only;
keep their upper contours out of the actual walking and platforming space.

Source-ready adapters expose the existing country burial architecture and
Barrow stonework without changing their publication recipes. The moor
standing-stone reference also uses the hill village source adapter shipped
with Hobford V1 and later. New assets live in `fantasy_barrow_layers.py`.
The full-bleed tiles and terrain reference are intentional exceptions to the
transparent-margin convention for independent silhouette cards. All other
cards are frontal elevations. Explicit support relationships use the same
physical depth, with the existing Scene Composer contact model.

Render via `python scripts/asset_inspector.py scene render
fantasy_barrow_family_graves_layered --out .agent/scene_previews/barrows`
(or substitute one of the other scene names). Continue with the Watch
Mound, Votive Mound, and connecting vaults after establishing the visual
language. Do not prescribe Bob's final confinement location in scenery art.

## V3 burial interiors

The V2 entrance is unchanged. The family graves and Royal Tomb retain all
V2 reference geometry, existing fixtures and Scout positions. The new
`fantasy_barrow_vaults.py` library adds frontal round, broad and ceremonial
arcades with truly transparent openings, sealed loculi, carved stone
memorials, candle recesses and narrow pier sconces, friezes and broken
foreground masonry. Rear wall monuments occupy Z=-410, the intermediate
arcade Z=-245, and near vaults Z=-78; foreground masonry and rock edges
occupy independent positive depths. No baked perspective or solid meshes
are used. Use the explicit support relationships for floor contacts and
wall-mounted details at the same physical depth as their wall or jamb.
Candle light is a preview-only spatial light, not a baked projected glow.
All architecture added here is scenery: it must not add collision or
compete with the original room's interactive graves and routes. The
reference geometry and fixtures are not additional export placements.
