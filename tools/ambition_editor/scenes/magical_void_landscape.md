# Void Castle and Void region: layered scenery studies

Based on Magic Layers V10 (applied) and the authored room descriptions in
`game/ambition_map_assets/ambition_content/generators/magical/make_specs.py`.

The first four compositions are `magical_void_keep_layered`,
`magical_void_bridge_layered`, `magical_void_rift_layered` and
`magical_void_gallery_layered`. They are frontal XY scenery studies with
independent world-space depths; no baked perspective or top faces. The
castle preserves purple masonry and gilded details, the lava chamber has
warm illumination, and the Void scenery is grayscale. Only the original
Rift's fracture retains its preceding castle colors. Existing occupation
banners, portal, bridge, switch, tea table and outlined exhibits are reused.

The geometry in these recipes is a visual reference, not a map edit. Roof
and floor openings and existing landings use the generator's dimensions.
The lava face is a static art stand-in for the existing animated lava.
The source adapters for existing animated props show their authored rest
composition; their published animation is not changed. No new doors,
collision surfaces, residents, or room connections are added.

Open the scenes in the existing asset inspector / Scene Composer:

```sh
python scripts/asset_inspector.py serve --kill --open
```

Or render an individual source study from the repository root:

```sh
PYTHONPATH=tools/ambition_editor:tools/ambition_sprite2d_renderer \
python -m asset_index.scene_preview \
  tools/ambition_editor/scenes/magical_void_keep_layered.json \
  --assets source --out .agent/scene_previews/magical_void_keep
```

The Falls, Heart, Nursery, and the hostile Unlit are not part of this pass.
