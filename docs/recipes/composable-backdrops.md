---
status: current
last_verified: 2026-12-02
---

# Composable room backdrops

A room's `parallax_theme` still chooses its terrain skin, dressing and motes.
Its `backdrop` chooses the background alone. The backdrop can be a complete
legacy theme or a named recipe in the selected content library's
`data/room_themes.json`. Recipes inherit the five standard slots from their
`base` source and override individual slots. Omitted values inherit; the string
`none` removes a slot. Each override names the source theme of that particular
slot, not another recipe. The five slots are `sky`, `far_backplate`,
`near_background`, `foreground_atmosphere` and `foreground`.

For example, the authored library includes:

```json
"forest_bamboo": {
  "base": "forest",
  "layers": {
    "near_background": "forest_bamboo_culms",
    "foreground_atmosphere": "none"
  }
}
```

In LDtk, set the level's existing `backdrop` field to `forest_bamboo`,
`forest_broadleaf` or `forest_shrine`. Keep `parallax_theme` set to the desired
terrain skin. For finer control, a level can override any of the five slots
using nullable String fields `backdrop_sky`, `backdrop_far_backplate`,
`backdrop_near_background`, `backdrop_foreground_atmosphere`, and
`backdrop_foreground`. Define a new field in the project's LDtk level fields
before setting its value (or use `ambition_ldtk_tools level add-field-def`):

```sh
ambition_ldtk_tools level add-field-def backdrop_near_background --type String path/to/world.ldtk --in-place
ambition_ldtk_tools level set-field --level ROOM --set backdrop_near_background=forest_bamboo_culms --ldtk path/to/world.ldtk --in-place
```

The first nonempty setting for each slot in an active area wins, like the
existing room profile fields. A room's explicit setting overrides its recipe.
No authored levels are changed by adding the recipes. Add ordinary LDtk `Prop`
entities with kinds `forest_torii_backdrop`, `forest_pagoda_backdrop`,
`forest_lantern_backdrop` or `forest_bamboo_backdrop` to position architecture
or individual bamboo at selected locations. These aliases use existing prop
sheets behind gameplay geometry; they do not repeat with the parallax panels.

## Publishing and validation

```sh
./scripts/regen/backgrounds.sh --theme forest --theme forest_bamboo_culms --theme forest_broadleaf_trees --theme forest_ferns --force
```

The three single-slot sources each publish just one full-resolution image and
its normal scaled variants. No flat texture is generated for a recipe. In the
renderer, the existing `ParallaxLayerVisual` cards consume shared image handles
in both presentation modes. A low-quality composed background uses stationary
behind-play cards; a legacy backdrop retains its precomposed flat image. The
quality tier still determines which moving slots are drawn. Prop aliases use
the existing world-space prop depth; this does not add arbitrary-depth props
or an unlimited number of cards per slot.

When adding a new source, register its painter and slot in
`backgrounds/scenes.py` in the sprite renderer, register the image and scaled
variant bindings in the content library catalog, and reference it in a recipe
or room override. The asset preflight resolves actual source paths, not recipe
names. Validate repeat seams, alpha, and the visual composition at different
camera positions. Compile/test the affected Rust crates, then inspect the
chosen rooms with both 2D and 2.5D presentation and the lowest quality profile.

### Coastal scenery

The legacy `cove` and `water` backdrops are unchanged. Select one of these
recipes in `backdrop` while retaining the room's own `parallax_theme`:

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `cove_archipelago` | Offshore islands | Palm-covered rock shelves |
| `cove_mangrove` | Offshore islands | Mangrove wetlands |
| `cove_open_sea` | Open sea | None |
| `water_reef_garden` | Sandy seabed | Coral garden |
| `water_kelp_grove` | Sandy seabed | Tall kelp stands |
| `water_drowned_ruins` | Scattered submerged masonry | Coral garden |
| `water_open_depths` | Sandy seabed | None |

The three coastal recipes share `cove_moonlit_sea`, and the four underwater
recipes share `water_lit_depths`. The foreground sources `cove_shore_grass`
and `water_seagrass` may be selected or removed independently. Light and
waterline shading belong to the relevant sky or solid scenery card, so no
full-screen foreground atmosphere is needed for these recipes. There are no
baked landmark ships, lighthouses or whales in the new cards. The older
complete themes remain available where those landmarks are wanted.

Publish only the reusable sources (the recipes produce no textures):

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme cove_moonlit_sea --theme cove_islands \
    --theme cove_rocky_shelves --theme cove_mangroves --theme cove_shore_grass \
    --theme water_lit_depths --theme water_drowned_reef --theme water_sandy_bed \
    --theme water_coral_garden --theme water_kelp_forest --theme water_seagrass
```
