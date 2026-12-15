# Starlight landscape studies

Source baseline: Ambition `77525f8245a5`, sprite renderer `cf8740b0e86b`.

Open the saved compositions in Scene Composer:

- `magical_starlight_square_layered`: two town roof bands, star orchards,
  hedges and flower verges around the original square fixtures.
- `magical_gate_garden_layered`: rounded hills, orchards, distant town,
  original gate, garden steps, hatch, star tree and pipe.
- `magical_toadstool_dell_layered`: mushroom groves, reeds, original pond
  banks, lily pads, Fred and Theo's wooden stool cottage and stepping mushrooms.
- `magical_toadstool_house_study`: original close-up exterior study, with
  the five independent cottage/garden targets.

The `magical_landscape_layers` target family supplies reusable elevations.
All cards use plane XY. The sky, distant hills, settlement and vegetation
have independent positions and depths. All vegetation is static. There are
no added collision surfaces, cast shadows, or baked perspective faces.
The `existing-fixtures`, `room-doors`, `play-plane`, `reference-geometry`
and `reference-water` bands stand in for current room content. The earth
section, dormant gate and pond-water face are preview references; the
runtime terrain, gate state and water remain owned by the room. The lower
foreground bank has its own depth and a gap at each real shaft or pond.

The Dell study substitutes the literal wooden stool cottage at the existing
entrance (room x=1000, floor y=640), at its original nominal scale of 1/3
world units per logical pixel. Cottage furnishings sit behind the play plane.
The mushroom-shaped house remains in the actual LDtk room until the site and
scenery are transferred; the study does not change the door, collision or interior.

The current room geometry and interactable prop positions are unchanged.
These are studies, not room replacements. No room scenery mapping, LDtk
entity changes, or backdrop replacement is made in this pass. When the art
is approved, use `room_scenery.json` and the existing scenery transfer to
place the appropriate background and foreground bands in the real rooms.
Review camera coverage, shaft visibility, and shared sky continuity then.

From the Ambition root, with the sprite renderer's normal dependencies:

```sh
python scripts/asset_inspector.py serve --kill --open
```

Or use the source preview CLI:

```sh
export PYTHONPATH="$PWD/tools/ambition_editor:$PWD/tools/ambition_sprite2d_renderer${PYTHONPATH:+:$PYTHONPATH}"
for room in starlight_square gate_garden toadstool_dell; do
    python -m asset_index.scene_preview \
        "tools/ambition_editor/scenes/magical_${room}_layered.json" \
        --assets source --out ".agent/scene_previews/magical_${room}_layered"
done
```

The three studies were rendered offline. The review environment lacked
native resvg-py; the gate glyphs and Scout used a local CairoSVG fallback.
No fallback implementation is in this change. Live game rendering and
runtime asset publication were not exercised.

V4 adds the reusable `magical_maximal_layers` family: flowering trees,
ornamental skylines, fungi, crystalline desert vegetation, comets, cloud
turrets and cave reliefs. The `magical_starless_hollow_layered` study adds
a layered cave canopy, minerals and the existing sleeping stars and shafts.
The polished outdoor studies supersede the earlier versions of these recipes.
