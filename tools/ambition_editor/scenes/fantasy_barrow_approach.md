# Barrows V10: moor approach

The entrance study now covers the Moor from the Fell edge to the burial
mound. The three review views are camera crops of one scene, not three
independent placement sets. The canonical entrance camera is unchanged.

The approach uses green upland banks, heath, standing memorials, cairns,
broken retaining walls, and exposed stone courses. All art is in the
frontal XY plane. Plants in the bank and wall sprites share the painted
support contour. Separate trees, scrub, cairns, and memorials have explicit
same-depth support relationships. The exposed retaining courses sit on the
existing entrance hillside face. Do not add a second mound over the door.

The original door, hill profile, and stone row retain their positions.
The new tor, causeway, peat water, and western floor cards are offline
references to the existing room geometry in `intro_moor`. The tor reference
has the two authored shelf heights. Do not export the `reference-geometry`,
`reference-water`, `existing-fixtures`, or `play-plane` cards as scenery.
All new decorative scenery is outside Z=0. The older standing stones on
Z=0 are existing solid geometry and fixture references, not loose scenery.
The alternate camera crops relocate only the preview Scout for scale.

The study does not show every NPC, pickup, sign, enemy, or freight crate.
No LDtk file, room generator, collision, puzzle, or runtime placement code
changes. Use the normal spatial scenery workflow for runtime integration.

Review the saved entrance study with:

```
python scripts/asset_inspector.py scene render fantasy_barrow_entrance_layered --out /tmp/barrow_approach
```

For the other frontal crops, set the camera target and view height in a
Scene Composer draft. Fell edge: `[420,-493]`, height 450; peat crossing
and stone row: `[1090,-492]`, height 465; entrance: `[1740,-490]`, height 520.
The review crops use Scout at X 325, 1215, and 1460 respectively, with feet
at Y -640. These are illustration positions, not new spawn points.
