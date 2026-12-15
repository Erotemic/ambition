# Stardune Road and Starlight Heights

Two additional saved Scene Composer studies extend the Starlight landscape
family. The garden, square and wooden stool Dell compositions have also received the V4 decorative pass.

- `magical_stardune_road_layered`: three independently placed depth bands of
  rose-gold dunes, dry star vegetation, and the Void Castle on the horizon.
  Existing climbing dunes, the spilled cart, lamp and cargo crates retain
  their authored room-coordinate art. The launch pad has a simplified
  preview-only marker.
- `magical_starlight_heights_layered`: a pale cloud sea, constellations,
  the dormant starlit arch, and the existing west/east cloud walks and
  star-drying rack. The deck retains the three authored holes at
  x=1768..1832, 3440..3536 and 3648..3712. Foreground cloud banks stop short
  of those holes.

The `magical_dunes_and_clouds` family provides 15 static source targets.
All scenery cards are XY elevations; scene placement supplies depth. The
`existing-fixtures`, `reference-geometry` and `play-plane` bands are review
references, not new collision or runtime scenery. No LDtk rooms, gates,
platform positions, or game mechanics change. The far castle is only a
silhouette and has no visible doors.

Open Scene Composer using `python scripts/asset_inspector.py serve --kill --open`
from the repository root. For offline views, with the sprite renderer's
normal dependencies installed:

```sh
export PYTHONPATH="$PWD/tools/ambition_editor:$PWD/tools/ambition_sprite2d_renderer${PYTHONPATH:+:$PYTHONPATH}"
for room in stardune_road starlight_heights; do
    python -m asset_index.scene_preview \
        "tools/ambition_editor/scenes/magical_${room}_layered.json" \
        --assets source --out ".agent/scene_previews/magical_${room}_layered"
done
```

Both full-room previews and straight-on gameplay-scale crops were rendered
from source. The review environment used the same CairoSVG fallback for
Scout and the dialer as the previous pass; no shim is shipped. Runtime room
transfer, sprite publication, and live playtesting remain separate work.

V4 adds the reusable `magical_maximal_layers` family: flowering trees,
ornamental skylines, fungi, crystalline desert vegetation, comets, cloud
turrets and cave reliefs. The `magical_starless_hollow_layered` study adds
a layered cave canopy, minerals and the existing sleeping stars and shafts.
The polished outdoor studies supersede the earlier versions of these recipes.
