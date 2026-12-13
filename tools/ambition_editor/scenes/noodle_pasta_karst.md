# Natural pasta cavern and temple ornaments (V15)

These recipes are independent offline examples, not exported LDtk rooms.
`noodle_natural_pasta_cavern.json` exercises nine distinct procedural geology
cards, including ribbon vaults, bedded sheets, macaroni thickets, fusilli
spires, conchiglie banks and static hanging strands. `noodle_temple_ornament_study.json`
exercises stamped ravioli, a perforated rotelle medallion and farfalle reliefs.
All are head-on single-frame elevations, with physical depth set by placement.
Existing lasagna, liquid animations, static compatibility IDs and Spring Gallery
recipes are not modified. Only liquid cards animate in the natural cavern.

Run from the Ambition checkout root, for example:

```
PYTHONPATH=tools/ambition_editor python -m asset_index.scene_preview \
  tools/ambition_editor/scenes/noodle_natural_pasta_cavern.json \
  --assets source --source-density 2 --yaw 18 --pitch 8 \
  --out .agent/scene_previews/natural_pasta_cavern
```

Use `--loop-ms 960 --step-ms 120` to inspect the liquid motion. For the
ornaments, substitute the second recipe. The stepping shelves and play-plane
height in these examples are authored visual study values, not collision data.
The old artwork is unchanged; use the new prop IDs only where desired.
