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

A backdrop is background art at depth. Do not place furniture you walk near on
a backdrop card, because it draws far behind the player. Place furniture as a
prop on the play plane. For an enclosed interior room, use an interior dressing
skin with a dark `bg`; see
[room scenery](../systems/parallax-backgrounds.md#interior-rooms-and-dressing-skins).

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
Add an array under the recipe name in `data/backdrop_variants.json` to give
it variants. Each entry uses the same slot names as `layers` and overrides
only the named slots. All entries use the recipe's `spatial` placements.
Set the nullable String level field `backdrop_variant_index` to a nonnegative
decimal index. Index 0 selects the first entry. Indices wrap at the length
of the array. A room with no index uses the recipe's base and `layers`.

The hotel supplies its floor number as the index. Edit the
`hotel_corridor_depth` array in `data/backdrop_variants.json` to change the
combinations and their order. Development builds load this data from the
asset library. Older builds read the base recipe from `data/room_themes.json`.

No authored levels are changed by adding the recipes. Add ordinary LDtk `Prop`
entities with kinds `forest_torii_backdrop`, `forest_pagoda_backdrop`,
`forest_lantern_backdrop` or `forest_bamboo_backdrop` to position architecture
or individual bamboo at selected locations. These aliases use existing prop
sheets behind gameplay geometry; they do not repeat with the parallax panels.

### Capital and Records & Processing

The original `business` and `business_office` painters remain available,
including the Corporate Ladder and landmark-bearing skyline. These single-slot
cards omit unique landmarks, writing, playable ladders, and interactive props.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `capital_financial_district` | `capital_financial_towers` | `none` |
| `capital_commercial_district` | `capital_commercial_roofs` | `none` |
| `capital_plaza_gallery` | `capital_financial_towers` | `capital_plaza_arcades` |
| `capital_college_quarter` | `capital_commercial_roofs` | `capital_college_fronts` |
| `capital_airport_concourse` | `capital_financial_towers` | `capital_airport_terminals` |
| `capital_open_sunset` | `none` | `none` |
| `records_archive_hall` | `records_archive_banks` | `none` |
| `records_dispatch_hall` | `records_archive_banks` | `records_pneumatic_network` |
| `records_open_plan_floor` | `records_window_gallery` | `records_open_plan` |
| `records_executive_floor` | `records_window_gallery` | `records_executive_suites` |
| `records_empty_office` | `records_window_gallery` | `none` |
| `records_plain_wall` | `none` | `none` |

The airport, office and college variants are scenery options, not new rooms.

The Corporate Ladder is opt-in. For an existing Capital recipe, set the room's
`backdrop_sky` override to `capital_ladder_sky` to retain its city and near
scenery with the original Ladder rising behind them. The default
`capital_sunset` is unchanged, including its cloud placement. Alternatively,
`backdrop_far_backplate: capital_corporate_ladder` selects the transparent
landmark alone, with any sky and compatible near card; it occupies the far
slot instead of a separate skyline. The ready-made recipes
`capital_ladder_district`, `capital_ladder_plaza` and
`capital_ladder_overlook` demonstrate these choices.
Use only one of the two Ladder sources at a time. These are decorative
landmarks, not traversable ladders.

Normal rooms draw one panel per slot; rooms with `sky_scroll` wrap and mirror
all their cards. Do not select either Ladder source for scrolling rooms if
only one instance should be visible. A separately anchored landmark at an
arbitrary depth is a room's `SceneryCard` ([spatial scenery cards](../systems/parallax-backgrounds.md#spatial-scenery-cards)).

Publish the fourteen source cards rather than the recipe IDs.

### Fantasy countryside and mountain pass

The legacy `hobford`, `hobford_gateside`, `hobford_woods` and `mountain_pass`
backdrops stay available. The new recipes share a fair-weather sky and open
pastures, or the existing mountain sky with a new repeating snow ridge. Each
card contains its own terrain and the objects on it. Place gates, mills and
other landmarks separately. No foreground atmosphere is necessary.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `hobford_meadowlands` | Rolling meadows | Stone walls and hedgerows |
| `hobford_hamlet_approach` | Cottages and fields | Stone walls and hedgerows |
| `hobford_woodland_edge` | Rolling meadows | Oak woodland edge |
| `hobford_open_pasture` | Rolling meadows | None |
| `mountain_pass_wooded_slopes` | Snowy ridges | Conifer slopes |
| `mountain_pass_high_heath` | Snowy ridges | Exposed rock and heath |
| `mountain_pass_open_ridge` | Snowy ridges | None |

Publish the nine new source cards. Keep the existing `mountain_pass` sky
published for the three mountain recipes.

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme hobford_fair_sky --theme hobford_rolling_meadows \
    --theme hobford_hamlet_roofs --theme hobford_hedgerows \
    --theme hobford_oak_edge --theme hobford_wildflower_edge \
    --theme mountain_pass_snow_ridges --theme mountain_pass_fir_shoulders \
    --theme mountain_pass_rocky_heath
```

### Frontier / Western outdoor scenery

The six legacy `frontier` themes remain unchanged. Choose a new recipe by
its `backdrop` field without changing terrain. The planet sky contains the
existing ringed gas giant, without baked mesas; the separate open sky is
suitable for long scrolling rooms where repeating celestial bodies would
be distracting. Ground and its attached structures share a card. Trestles,
landmarks, trains and interactive mining equipment remain placed props.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `frontier_mesa_flats` | Mesas | Sagebrush flats |
| `frontier_open_badlands` | Low badlands | None |
| `frontier_sandstone_gulch` | Mesas | Canyon shelves |
| `frontier_siding_outskirts` | Low badlands | Timber settlement |
| `frontier_rail_country` | Mesas | Parallel railway corridor |
| `frontier_mining_country` | Low badlands | Mining headframes and yards |
| `frontier_empty_mesa` | Mesas | None |

Publish the ten source cards with `scripts/regen/backgrounds.sh`:

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme frontier_planet_sky --theme frontier_open_sky \
    --theme frontier_mesa_country --theme frontier_badland_ridges \
    --theme frontier_sagebrush_flats --theme frontier_canyon_shelves \
    --theme frontier_rail_corridor --theme frontier_siding_houses \
    --theme frontier_mine_yards --theme frontier_scrub_edge
```

### Art Dimension / literature, music, theatre and making

The original Story Stacks, Resonant Reach, Amphitheatre and Workshop Deeps
scenes remain available. Select the new cards for scenery with fewer fixed
landmarks: bookcase cliffs and open books, organ pipe ranks and keyboard
terraces, stone seating and suspended scenic flats, and bottle kilns, looms
and pottery/carving benches. Keep stage decorations, playable instruments,
interactive books and tools as placed props. Staff glyphs are decorative;
no music playback or gameplay is authored by these textures.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `art_stacks_cliff_walk` | Bookcase cliffs | None |
| `art_stacks_open_book_land` | Open-book hills | None |
| `art_stacks_binding_wood` | Open-book hills | Books and quills |
| `art_resonance_open_cloudsea` | None | None |
| `art_resonance_organ_quarter` | Organ pipes | Staff ribbons |
| `art_resonance_keyboard_hills` | Organ pipes | Keyboard and tuning forks |
| `art_stage_open_amphitheatre` | Stone seating | None |
| `art_stage_scenic_rehearsal` | Stone seating | Painted flats |
| `art_stage_curtain_gallery` | Stone seating | Curtains |
| `art_forge_empty_workshop` | None | None |
| `art_forge_pottery_kilns` | Kilns | Craft benches |
| `art_forge_textile_hall` | None | Looms |
| `art_forge_open_kiln_bank` | Kilns | None |

Publish the sixteen single-slot `art_stacks_*`, `art_resonance_*`,
`art_stage_*` and `art_forge_*` sources registered in `LAYER_SOURCES`,
not the recipe names. Retain each room's existing `parallax_theme`.

### Shared atmospheric and climatic scenery kit

The fourteen dimension-neutral `climate_*` sources separate weather skies,
snow-covered and arid terrain, and transparent background air. Use the sky
or atmosphere alone with existing compositions. For example, set a room's
`backdrop_foreground_atmosphere` to `climate_valley_mist` without changing
its sky, far, near, or placed foreground scenery. `climate_sea_fog` is a
broader cool veil; `climate_windblown_dust` is a warm, low veil. Set the
slot to `none` for clear air. These cards use the existing atmosphere slot
behind gameplay, not the gameplay darkness/lighting effect. Do not use them
as evidence of weather, visibility, precipitation or collision state.

`climatic_landscape.py` provides parameterized `cloud_deck`,
`sea_surface`, `suspended_haze`, `snowy_massifs`, `snowy_woodland`, `snowdrift_banks`,
`dune_sea`, and `dry_scrub` primitives. Cloud and air palettes, coverage,
height and density are separate from terrain material and geometry. The
existing `fir` painter accepts optional `snow` and `snow_cover` arguments;
without those arguments its artwork is unchanged. Alpine faces reuse the
existing mountain-plane painter. All skies are landmark-free. The storm-sea sky preserves the coastal
waterline and uses the same cloud painter as the land sky. Atmosphere
cards deliberately use fractional alpha; the existing solid-card contract
still requires binary alpha before publication. Rain curtains are diffuse
background color, not individual falling rain streaks. Dynamic precipitation,
lightning, and wind-driven movement belong in the engine. No gates or
ladders are baked into the scenery. Existing room definitions are unchanged.

| Recipe | Sky | Far | Near | Atmosphere |
| --- | --- | --- | --- | --- |
| `climate_storm_coast` | `climate_storm_sea` | `cove_islands` | `cove_rocky_shelves` | `none` |
| `climate_foggy_coast` | `climate_storm_sea` | `cove_islands` | `cove_rocky_shelves` | `climate_sea_fog` |
| `climate_rainy_city` | `climate_rain_overcast` | `hub_dense_skyline` | `hub_service_blocks` | `none` |
| `climate_misty_city` | `climate_rain_overcast` | `hub_dense_skyline` | `hub_service_blocks` | `climate_valley_mist` |
| `climate_storm_woodland` | `climate_storm_front` | `forest` | `forest_broadleaf_trees` | `none` |
| `climate_misty_woodland` | `climate_rain_overcast` | `forest` | `forest_broadleaf_trees` | `climate_valley_mist` |
| `climate_high_mountains` | `climate_winter_overcast` | `climate_alpine_massifs` | `climate_snowdrift_banks` | `none` |
| `climate_snow_forest` | `climate_winter_overcast` | `climate_snowy_ridges` | `climate_snow_firs` | `none` |
| `climate_alpine_forest` | `climate_winter_overcast` | `climate_alpine_massifs` | `climate_snow_firs` | `none` |
| `climate_alpine_mist` | `climate_winter_overcast` | `climate_alpine_massifs` | `climate_snow_firs` | `climate_valley_mist` |
| `climate_winter_open` | `climate_winter_overcast` | `climate_snowy_ridges` | `climate_snowdrift_banks` | `none` |
| `climate_open_dunes` | `climate_dust_sky` | `climate_dune_sea` | `none` | `none` |
| `climate_arid_scrub` | `climate_dust_sky` | `climate_dune_sea` | `climate_dry_scrub` | `none` |
| `climate_dusty_frontier` | `climate_dust_sky` | `climate_dune_sea` | `climate_dry_scrub` | `climate_windblown_dust` |
| `climate_cloudsea` | `climate_rain_overcast` | `skybridge` | `none` | `climate_sea_fog` |

Publish the fourteen new `climate_*` source IDs, not recipe IDs.

### City and underground infrastructure

These recipes preserve the complete legacy `hub`, `undertown` and `basement`
backdrops. Select a new recipe using `backdrop`; keep the terrain theme
unchanged. All source cards can be independently selected or disabled.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `hub_metropolitan` | Dense skyline | Transit canopies |
| `hub_lowrise` | Low-rise skyline | Service blocks |
| `hub_service_district` | Dense skyline | Service blocks |
| `undertown_collectors` | Service mains | Stone vaults |
| `undertown_utility_corridor` | Service mains | Stone piers |
| `undertown_open_vault` | None | Stone vaults |
| `undertown_dry_service` | Service mains | Dry wall and stone piers |
| `foundry_refractory_hall` | Service bays | Steel framing |
| `foundry_hot_bays` | Varied furnace recesses | Pipe galleries |
| `foundry_service_gallery` | Service bays | Pipe galleries |
| `foundry_quiet_hall` | None | Steel framing |

The collector wall and its water reflection are on one solid `sky` card;
all of the connected pipe branches and their fittings are on a single
independent card. This avoids alignments that break during parallax. Foundry
brickwork is shared across its recipes. Foreground cards are optional and
contain only solid overhead infrastructure. No ladders, cranes or landmark
machines are baked into these reusable cards.

Publish the eighteen independent sources (not the recipe names):

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme hub_night_sky --theme hub_dense_skyline --theme hub_lowrise_skyline \
    --theme hub_station_canopies --theme hub_service_blocks --theme hub_platform_edge \
    --theme undertown_collector_wall --theme undertown_dry_wall --theme undertown_utility_mains \
    --theme undertown_stone_vaults --theme undertown_stone_piers --theme undertown_overhead_rail \
    --theme foundry_firebrick --theme foundry_service_bays --theme foundry_furnace_recesses \
    --theme foundry_steel_framing --theme foundry_pipe_galleries --theme foundry_overhead_rail
```


### Science / Eureka and laboratory facilities

The legacy `eureka` and `eureka_heights` include the space elevator and its
surroundings. These new campus cards deliberately omit the landmark tether,
climber and station. The legacy `lab` and `alarm` retain their reactor art.
The generic lab shell, emergency shell, instrument benches, optical benches,
cooling banks and specimen chambers are interchangeable. The mineral gallery
is a generic geological backdrop, not a new location in the story. Place
working experiments, reactors, elevator parts and interactive specimens as
props rather than baking them into a repeating card.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `eureka_academic_district` | Institute buildings | None |
| `eureka_instrument_campus` | Institute buildings | Antenna and instrument yards |
| `eureka_glass_annex` | Institute buildings | Glazed research annexes |
| `science_analytical_lab` | Laboratory shell (sky) | Instrument benches |
| `science_optics_lab` | Laboratory shell (sky) | Optical benches |
| `science_specimen_lab` | Laboratory shell (sky) | Specimen chambers |
| `science_cooling_hall` | Cooling vessels | None |
| `science_emergency_hall` | Cooling vessels | None |
| `science_empty_lab` | Laboratory shell (sky) | None |
| `science_mineral_gallery` | Mineral wall (sky) | Crystal outcrops |
| `science_open_geology` | Mineral wall (sky) | None |

Publish the thirteen new cards with `scripts/regen/backgrounds.sh`:

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme eureka_open_day --theme eureka_institute_district \
    --theme eureka_instrument_yards --theme eureka_glass_laboratories \
    --theme science_lab_wall --theme science_alarm_wall \
    --theme science_cooling_banks --theme science_instrument_benches \
    --theme science_optical_bays --theme science_element_chambers \
    --theme science_overhead_services --theme science_mineral_wall \
    --theme science_crystal_outcrops
```

### Temperate and primeval vegetation

The original `forest` and `primeval` themes remain available. The new forest
recipes reuse the existing sky, distant woodland, bamboo and fern cards where
appropriate. The Primeval recipes share a warm volcanic-ridge sky and distant
woodland, but swap the near vegetation between tall tree ferns, low cycads,
whorled conifers and open space. Vegetation is static authored scenery. Place
individual dinosaurs, shrines and other landmarks separately; they are not
part of these repeating cards. The warm sky uses a broad eroded ridge rather
than a single repeated volcano.

| Recipe | Near scenery |
| --- | --- |
| `forest_blossom_walk` | Flowering broadleaf crowns |
| `forest_cedar_wood` | Conifer stands |
| `forest_misty_bamboo` | Existing bamboo card under overcast sky |
| `forest_misty_clearing` | None |
| `primeval_fern_jungle` | Tall tree ferns |
| `primeval_cycad_plains` | Low cycad stands |
| `primeval_conifer_forest` | Whorled conifers |
| `primeval_open_valley` | None |

Publish only the ten new source cards (and ensure the existing forest sources
are already published):

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme forest_overcast --theme forest_flowering_grove \
    --theme forest_conifer_stands --theme forest_mossy_ferns \
    --theme primeval_ash_sky --theme primeval_distant_woodland \
    --theme primeval_tree_ferns --theme primeval_cycad_groves \
    --theme primeval_araucaria_woods --theme primeval_fern_edge
```

### Art Dimension / pigment, gallery, paper and ink

The seven legacy Art painters remain available. The new surface cards use
its established magenta, cyan, yellow, violet, paper and marble palette.
The gallery and studio are optional interiors; paintings are original
small decorative studies, not interactive doors or named landmarks.
The paper region uses ruled paper and graphite lines. Inkstone shelves,
ink falls and receiving pools are painted together at the same depth.
All sources are static; no authored levels or gameplay changes are included.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `art_open_pigment_land` | Pigment mesas | None |
| `art_pigment_grove` | Pigment mesas | Brushes and crayons |
| `art_sculpture_garden` | Pigment mesas | Marble and bronze sculptures |
| `art_painters_quarter` | Pigment town | Brushes and crayons |
| `art_picture_gallery` | Framed paintings | None |
| `art_working_studio` | None | Easels and studio tables |
| `art_empty_gallery` | None | None |
| `art_paper_escarpment` | Folded pages | None |
| `art_sketch_studies` | Folded pages | Graphite construction studies |
| `art_inkstone_chamber` | None | None |
| `art_pigment_channels` | None | Inkstone ledges and pigment channels |

Publish the thirteen single-slot sources, not the recipe names. Keep the
existing `parallax_theme` for terrain, dressing and motes. Use placed props
for individually identifiable artwork and interactive furnishings.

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

### Math Town and Hilbert Hotel

The original `math_town`, `math_interior` and `math_undercroft` painters
remain available. Math Town uses its established limestone, blue roofs and
faceted landscape. The new hotel cards are modular corridor and gallery
scenery for ordinary rooms and the spectral wing; place numbered doors,
interactive entrances and boss-specific effects separately. All cards are
static. No rooms or gameplay layouts are created by these recipes.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `math_open_polyhedra` | Faceted mountain ranges | None |
| `math_academic_district` | Faceted mountain ranges | Academic courtyards |
| `math_terrace_district` | Limestone terraces | Mosaic gardens |
| `math_viaduct_district` | Limestone terraces | Stone viaduct |
| `math_open_terraces` | Limestone terraces | None |
| `math_hotel_corridor` | Unnumbered hotel doors | None |
| `math_hotel_arcade` | Hotel doors | Open gallery |
| `math_hotel_spectral_wing` | Spectral hotel doors | None |
| `math_hotel_spectral_arcade` | Spectral hotel doors | Spectral gallery |
| `math_tiled_undercroft` | Tiled limestone piers | None |

The undercroft recipe reuses the existing `math_undercroft` sky; publish the
thirteen new cards for the other layers. The two hotel palettes share geometry.

### Magical Dimension / Starlight Kingdom and Starless Hollow

The original `starlight`, `stardune`, and `starless` painters remain
available. The new open skies omit repeating moon and sun discs and all
fixed landmarks. Choose rounded hills, star-fruit orchards, distant town
roofs, continuous stone arcades, rolling sand, oases, star-lamp roads or
quiet violet caverns. The star-shaped mineral deposits are scenery, not
interactive sleeping stars. Keep named castles, gardens, the well, shops,
playable platforms and resident stars as placed props or room geometry.
The existing Void-region and Void Keep painters are not changed.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `starlight_open_garden` | Rounded hills | None |
| `starlight_orchard_walk` | Rounded hills | Star-fruit trees |
| `starlight_town_quarters` | Town roofs | None |
| `starlight_moon_gallery` | Town roofs | Moon arcades |
| `stardune_open_sands` | Rolling sand | None |
| `stardune_oasis_road` | Rolling sand | Palm oases |
| `stardune_lamp_road` | Rolling sand | Star lamps |
| `starless_open_hollow` | None | None |
| `starless_ribbed_hollow` | Cavern ribs | None |
| `starless_sleeping_stars` | Cavern ribs | Star deposits |

Publish the twelve new single-slot sources, not the recipe names. Keep
`parallax_theme` unchanged for the room's existing terrain and dressing.

### Godwin and Fascist Dimension scenery

The legacy `evil_forest`, `castle_godwin` and `castle_godwin_lab` painters
remain unchanged. `castle_godwin_throne` paints only the air of its hall: the
hall is three repeated `SceneryCard`s (`castle_throne_wall`,
`castle_throne_arcade`, `castle_throne_chains`), because one panel stretched
over a room ten thousand units wide shows only blur. Castle Godwin is a local
command, not the capital. The civic district recipes are generic scenery,
not new authored locations. The ash sky omits the castle and searchlights;
select `godwin_fortress_landmark` as the far backplate for a local overlook.
The landmark should not be used in rooms with repeating `sky_scroll`.
Institutional walls, colonnades and grilles are decorative; interactive doors,
ladders, and furniture remain independent props.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `godwin_open_moor` | `godwin_dead_ridges` | `none` |
| `godwin_reed_moor` | `godwin_dead_ridges` | `godwin_moor_reeds` |
| `godwin_castle_overlook` | `godwin_fortress_landmark` | `godwin_moor_reeds` |
| `godwin_lower_hamlet` | `godwin_hamlet_roofs` | `none` |
| `godwin_allotment_country` | `godwin_hamlet_roofs` | `godwin_allotment_fences` |
| `fascist_civic_district` | `fascist_civic_blocks` | `none` |
| `fascist_civic_gallery` | `fascist_civic_blocks` | `fascist_civic_arcades` |
| `fascist_empty_hall` | `none` | `none` |
| `fascist_column_hall` | `fascist_hall_colonnade` | `none` |
| `fascist_records_hall` | `fascist_records_grilles` | `none` |
| `fascist_service_hall` | `fascist_hall_colonnade` | `fascist_service_storage` |
| `fascist_storage_room` | `none` | `fascist_service_storage` |

Publish the twelve source cards, not the recipe IDs.

### Neural Dimension: Cortex and Weights

The legacy `neural` and `neural_circuit` painters remain intact. The new
Cortex sky omits the Cathedral; select `cortex_cathedral_landmark` in the
far slot when a local overlook needs its brain-tree and memory ring.
Do not use that landmark in repeating `sky_scroll` rooms. The Weights
cards separate the circuit substrate, network diagrams, racks, processors,
conduits and Echo Chamber screens. The display patterns are static; framed
memories, terminals and interactive logic gates remain independent props.
These recipes are scenery options, not new room layouts.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `cortex_open_indigo` | `none` | `none` |
| `cortex_axon_field` | `cortex_axon_web` | `none` |
| `cortex_membrane_vault` | `cortex_axon_web` | `cortex_membrane_arches` |
| `cortex_dendrite_wood` | `cortex_axon_web` | `cortex_dendrite_grove` |
| `cortex_cathedral_overlook` | `cortex_cathedral_landmark` | `none` |
| `cortex_memory_walk` | `cortex_axon_web` | `cortex_memory_gallery` |
| `weights_open_substrate` | `none` | `none` |
| `weights_network_field` | `weights_layered_networks` | `none` |
| `weights_memory_hall` | `weights_memory_racks` | `none` |
| `weights_compute_bays` | `weights_memory_racks` | `weights_processor_bays` |
| `weights_conduit_hall` | `weights_layered_networks` | `weights_conduit_bridges` |
| `weights_echo_gallery` | `none` | `weights_echo_screens` |

Publish the twelve source cards, not the recipe IDs.

### Noodle Dimension: Brothlehem, temple and Mount Fizzuvius

The legacy `noodly` painter remains intact. The valley sky has neither the
colander nor the volcano baked into it. Select `noodly_colander_ceiling`
for the temple roof, and `fizzuvius_landmark` in the far slot for a local
volcano overlook (not a repeating `sky_scroll` room). Broth paddies,
drying racks, pasta arcades, sugar crust and soda channels are separate
scenery cards. The soda is carbonated liquid, not lava. Bubbles and their
receiving pools share a card; none of the artwork creates liquid physics,
traversable architecture, or new rooms. These options follow the existing
[Noodle Dimension plan](../planning/game/noodle-dimension.md).

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `noodly_open_valley` | `noodly_meatball_hills` | `none` |
| `brothlehem_rooftops` | `noodly_brothlehem_roofs` | `none` |
| `brothlehem_drying_market` | `noodly_brothlehem_roofs` | `noodly_drying_racks` |
| `noodly_durum_terraces` | `noodly_meatball_hills` | `noodly_durum_paddies` |
| `noodly_open_temple` | `noodly_rigatoni_spires` | `none` |
| `noodly_pasta_arcade` | `noodly_rigatoni_spires` | `noodly_macaroni_arcades` |
| `noodly_hanging_pasta` | `noodly_rigatoni_spires` | `noodly_spaghetti_curtains` |
| `noodly_pilgrim_overlook` | `noodly_rigatoni_spires` | `none` |
| `fizzuvius_overlook` | `fizzuvius_landmark` | `none` |
| `fizzuvius_fizzy_flats` | `fizzuvius_sugar_ridges` | `fizzuvius_soda_springs` |
| `fizzuvius_rock_candy_slopes` | `fizzuvius_sugar_ridges` | `fizzuvius_soda_channels` |
| `fizzuvius_spring_overlook` | `fizzuvius_landmark` | `fizzuvius_soda_springs` |

Publish the thirteen source cards, not the recipe IDs.

### Pirates versus Ninjas: harbor and mountain village

The legacy `pirate_port`, `pirate_headland` and `ninja_village` painters
remain intact. The new evening sea contains no unique lighthouse or skyship.
`pirate_lighthouse_landmark` and `ninja_pagoda_landmark` occupy the far slot;
use them for local overlooks, not repeating `sky_scroll` rooms. The landmarks
are new refinements of their existing designs. Harbor ships and reflections,
warehouses and quay walls, and village buildings and their roof details each
share a depth plane. The moored ships are static, not navigable vessels.
Use existing placed props for interactive ships, torii, lanterns, ladders and
other local scenery. `ninja_bamboo_valley` reuses `forest_bamboo_culms` directly.
The existing Cove and Forest recipes remain compatible with their own palettes.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `pirate_open_sea` | `none` | `none` |
| `pirate_island_passage` | `pirate_coastal_islands` | `none` |
| `pirate_lighthouse_overlook` | `pirate_lighthouse_landmark` | `none` |
| `pirate_harbor_town` | `pirate_hillside_town` | `none` |
| `pirate_warehouse_quay` | `pirate_hillside_town` | `pirate_quay_warehouses` |
| `pirate_anchorage` | `pirate_coastal_islands` | `pirate_moored_ships` |
| `ninja_open_mountains` | `none` | `none` |
| `ninja_cedar_valley` | `ninja_cedar_ridges` | `none` |
| `ninja_mountain_hamlet` | `ninja_minka_roofs` | `none` |
| `ninja_lantern_compound` | `ninja_minka_roofs` | `ninja_compound_halls` |
| `ninja_autumn_walk` | `ninja_minka_roofs` | `ninja_maple_walk` |
| `ninja_pagoda_overlook` | `ninja_pagoda_landmark` | `none` |
| `ninja_bamboo_valley` | `ninja_cedar_ridges` | `forest_bamboo_culms` |

Publish the twelve new source cards, not the recipe IDs.

The rooms in the air have a morning sky (`voyage_high_sky`) in place of the
evening sea. `pirate_high_sea` puts the tops of clouds under a ship that flies
(`voyage_cloud_floor`, `voyage_cloud_race`), and it repeats in a `sky_scroll`
room. `pirate_parrot_isle` puts green islands and a lagoon behind the beach
(`voyage_far_isles`, `voyage_lagoon`).

### Gate Authority: civic and transit scenery

The legacy `authority` sky and all composable Authority skies are gate-free.
Gates are placed game objects, not backdrop landmarks. The legacy hall
remains unchanged. The islands include their towers and falling water on one plane.
Bridges have actual transparent arch openings. The viaduct does not bake in
moving trains. The cream wall and transparent window gallery, with an optional city-view sky, support
concourse and administrative rooms. The baggage conveyor, counters and
address cabinets are static background suggestions, not collision geometry
or working mechanisms; use placed props for interactive facilities. The
Authority apex is an open gold triangle on navy; the separate Faction of
Steel's military tower and insignia remain untouched.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `authority_open_day` | `none` | `none` |
| `authority_sky_islands` | `authority_floating_islands` | `none` |
| `authority_ivory_district` | `authority_ivory_towers` | `none` |
| `authority_bridge_district` | `authority_ivory_towers` | `authority_civic_bridges` |
| `authority_transit_country` | `authority_ivory_towers` | `authority_transit_viaduct` |
| `authority_plaza_walk` | `authority_ivory_towers` | `authority_plaza_gardens` |
| `authority_windowed_concourse` | `authority_window_gallery` | `authority_concourse_columns` |
| `authority_empty_hall` | `none` | `none` |
| `authority_column_hall` | `none` | `authority_concourse_columns` |
| `authority_baggage_hall` | `none` | `authority_baggage_conveyor` |
| `authority_manifest_hall` | `none` | `authority_manifest_counters` |
| `authority_address_hall` | `none` | `authority_address_archives` |
| `authority_windowed_office` | `authority_window_gallery` | `authority_manifest_counters` |

Publish the thirteen new source cards, not the recipe IDs.

### History / early natural landscapes

These five sets of repeatable cards extend the existing Rift Valley, Green
Sahara, Ice Age, Sahul and New Guinea Highlands scenes. Each uses the
corresponding `history_origins` palette and flora without the unique camps,
animals, rock paintings or archaeological landmarks. All legacy History
painters remain intact. The new skies omit fixed solar and lunar discs;
use the old scenes for their original landmark compositions. Water and its
banks remain on the same depth card. These are illustrative landscape
alternatives, not new historical sites or claims about archaeological dates.
Keep animals, people, monuments, gates and interactive objects as placed
entities. Retain the existing terrain theme for each room.

| Recipe | Far scenery | Near scenery |
| --- | --- | --- |
| `history_rift_open_valley` | `history_rift_escarpments` | `none` |
| `history_rift_woodland` | `history_rift_escarpments` | `history_rift_thorn_groves` |
| `history_sahara_open_lakes` | `history_sahara_lake_country` | `none` |
| `history_sahara_marshes` | `history_sahara_lake_country` | `history_sahara_reed_shore` |
| `history_glacial_open_valley` | `history_glacial_ridges` | `none` |
| `history_glacial_tundra` | `history_glacial_ridges` | `history_glacial_moraine` |
| `history_sahul_open_redlands` | `history_sahul_red_escarpments` | `none` |
| `history_sahul_woodland` | `history_sahul_red_escarpments` | `history_sahul_gum_woodland` |
| `history_highlands_open_valley` | `history_highlands_forest_ridges` | `none` |
| `history_highlands_fern_country` | `history_highlands_forest_ridges` | `history_highlands_fern_gardens` |

Publish the fifteen new single-slot source cards, not the recipe IDs.

### History / reusable agricultural landscapes

The `history_farm_*` sources are material and landform cards, not fixed
historical sites. `agrarian_landscape.py` separates the `LandPalette`,
`BuildingPalette` and `Crop` specifications from sky, river, cultivated
terrain, cut-bank, settlement and crop painting functions. Register a new
palette/morphology binding in `history_agriculture_cards.py` only when an
existing published source is insufficient. A new recipe can use the same
published source ID with any compatible `base` or `backdrop_*` room override;
there is no need to publish a texture per recipe. Match the horizon, soil,
lighting and crop chronology when mixing. Water and banks, rooted plants,
and roof/wall assemblies stay on their own depth plane. Gates, animals,
monuments and gameplay equipment are placed objects, not painted scenery.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `history_megalith_open_downs` | `history_farm_clouded_sky` | `history_farm_chalk_downs` | `none` |
| `history_megalith_longhouse_country` | `history_farm_clouded_sky` | `history_farm_chalk_downs` | `history_farm_longhouses` |
| `history_megalith_wheat_country` | `history_farm_clouded_sky` | `history_farm_chalk_downs` | `history_farm_wheat_rows` |
| `history_crescent_irrigated_fields` | `history_farm_warm_sky` | `history_farm_irrigation_plain` | `history_farm_wheat_rows` |
| `history_crescent_adobe_village` | `history_farm_warm_sky` | `history_farm_irrigation_plain` | `history_farm_adobe_village` |
| `history_nile_open_floodplain` | `history_farm_warm_sky` | `history_farm_river_floodplain` | `none` |
| `history_nile_date_country` | `history_farm_warm_sky` | `history_farm_river_floodplain` | `history_farm_date_groves` |
| `history_nile_river_village` | `history_farm_warm_sky` | `history_farm_river_floodplain` | `history_farm_adobe_village` |
| `history_indus_open_canals` | `history_farm_warm_sky` | `history_farm_irrigation_plain` | `none` |
| `history_indus_brick_district` | `history_farm_warm_sky` | `history_farm_irrigation_plain` | `history_farm_brick_quarters` |
| `history_yellow_river_millet_country` | `history_farm_clouded_sky` | `history_farm_loess_banks` | `history_farm_millet_rows` |
| `history_yellow_river_earthen_courts` | `history_farm_clouded_sky` | `history_farm_loess_banks` | `history_farm_earthen_courts` |
| `history_maize_open_terraces` | `history_farm_highland_sky` | `history_farm_upland_terraces` | `none` |
| `history_maize_cultivated_uplands` | `history_farm_highland_sky` | `history_farm_upland_terraces` | `history_farm_maize_rows` |

For example, the same `history_farm_adobe_village` is used with both
`history_farm_irrigation_plain` and `history_farm_river_floodplain`; the
wheat card is shared by two different terrain families. Override `backdrop_sky`,
`backdrop_far_backplate`, or `backdrop_near_background` individually. Set
unused slots to `none`. Keep the room's existing terrain theme. These are
illustrative, historically informed alternatives, not exact site reconstructions.
Publish the sixteen single-slot source cards, not recipe IDs.

### Shared architectural backdrop kit (History and other dimensions)

The `architecture_*` sources are deliberately dimension-neutral. History is
one consumer of the kit, not its ownership boundary. Fantasy walled towns,
Math Town terraces and colonnades, Authority civic promenades and pirate
markets can reference exactly the same published cards. Choose a compatible
sky, far card and near card by ID; keep the existing terrain theme. No new
texture is needed for a new combination. Do not introduce gates or traversable
ladders into these cards.

`architectural_landscape.py` provides `Masonry`, `masonry`, `roof`,
`arch_curve`, `opening`, `voussoirs`, `column`, `arcade`, `colonnade`, `house`,
`rooftop_district`, `fortifications` and `market_street`. Material palettes
and structural parameters are independent: e.g. an ivory arcade or a slate
colonnade needs a new binding only if an existing source is insufficient.
The shared primitives can also be used inside new biome-specific painters.
The painters use solid geometry and true alpha openings. Keep connected
architecture and supports on a common depth card. Use independent placed
props for unique landmarks and interactive objects.

The example recipes below reference only the new cards and legacy sources;
optional earlier packs can supply further skies and landscapes. The default
Authority example uses the gate-free `open_sky` source. If the gate-free
Authority expansion is installed, `authority_clear_day` or
`authority_floating_islands` can be selected as room overrides instead.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `history_classical_roof_country` | `history_classical` | `architecture_terracotta_quarters` | `none` |
| `history_classical_arcade` | `history_classical` | `architecture_terracotta_quarters` | `architecture_limestone_arcade` |
| `history_classical_aqueduct_country` | `history_classical` | `architecture_terracotta_quarters` | `architecture_brick_aqueduct` |
| `history_silk_market_quarter` | `history_silk` | `architecture_terracotta_quarters` | `architecture_stucco_market` |
| `history_monsoon_colonnade` | `history_monsoon` | `architecture_terracotta_quarters` | `architecture_limestone_arcade` |
| `history_medieval_walled_town` | `hobford` | `architecture_slate_quarters` | `architecture_rubble_fortifications` |
| `hobford_walled_quarter` | `hobford` | `architecture_slate_quarters` | `architecture_rubble_fortifications` |
| `hobford_market_quarter` | `hobford` | `architecture_slate_quarters` | `architecture_timber_market` |
| `hobford_palisade_country` | `hobford` | `hobford_gateside` | `architecture_timber_palisade` |
| `math_shared_colonnade` | `math_town` | `architecture_ivory_quarters` | `architecture_ivory_colonnade` |
| `math_shared_aqueduct` | `math_town` | `architecture_ivory_quarters` | `architecture_stone_aqueduct` |
| `authority_shared_civic_walk` | `open_sky` | `architecture_ivory_quarters` | `architecture_ivory_colonnade` |
| `authority_shared_arcade` | `open_sky` | `architecture_ivory_quarters` | `architecture_limestone_arcade` |
| `fantasy_shared_cloister` | `hobford` | `architecture_slate_quarters` | `architecture_pointed_cloister` |
| `pirate_shared_market` | `history_classical` | `architecture_terracotta_quarters` | `architecture_stucco_market` |

These are illustrative architectural families, not reconstructions of named
historical sites. For example, use `architecture_stone_aqueduct` over
`mountain_pass_snow_ridges` for an upland Fantasy crossing, or use
`architecture_ivory_colonnade` with the Authority skyline. Select the card at
the corresponding `backdrop_*` override. There is still one source per depth
slot; a new same-depth combination needs a new painter binding or future
runtime support. Publish only the twelve `architecture_*` source IDs.

### Shared maritime and industrial scenery kit

The `maritime_*` and `industry_*` sources can be used in any dimension.
They are generic waterfront, mill, storage, factory and freight elevations,
not extensions of named historical settlements. They work with existing sea,
mountain, city and interior backplates. `maritime_granite_quay` and
`maritime_timber_pier` are separate structures, not complete harbor scenes;
select the water-bearing sky or far layer independently. Use placed props for
interactive platforms, lifts, crates and machinery.

`industrial_landscape.py` builds on `architectural_landscape.py` (the shared
architectural kit must be installed). Its `IndustrialStyle` separates stone,
wood, metal, glass and accent colors from geometry. Individual primitives
include `beam`, `truss`, `glazing`, `cargo_crate`, `warehouse`, `chimney`,
`sawtooth`, `tank`, and `waterwheel`. The assembly painters can change bay,
wheel and post counts or switch material without copying implementation.
The published `industry_cards.py` bindings choose repeatable panel layouts.
Piers, their supports, mill wheels, and gantry loads stay attached on one depth
plane; their openings are transparent. The water and machinery details are
static scenery, not simulated or traversable. No gates, ladder art, or unique
landmarks are included.

These example recipes require the shared architecture code and existing
legacy/coastal/industrial cards, not the other optional expansions. A new
combination of existing IDs needs no new textures. To use earlier optional
cards, for example, swap in `pirate_evening_sea`, `frontier_planet_sky`,
`automaton_works_sky`, `capital_sunset` or `hobford_fair_sky`. Match the water
line, apparent scale and material contrast to the room. One card per depth
slot is supported by the current runtime.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `pirate_shared_stone_quay` | `cove_moonlit_sea` | `maritime_warehouse_roofs` | `maritime_granite_quay` |
| `pirate_shared_timber_pier` | `cove_moonlit_sea` | `cove_islands` | `maritime_timber_pier` |
| `pirate_shared_warehouse_row` | `cove_moonlit_sea` | `maritime_warehouse_roofs` | `maritime_warehouse_fronts` |
| `hobford_shared_watermills` | `hobford` | `hobford` | `industry_watermill_bank` |
| `frontier_shared_bulk_yard` | `frontier` | `industry_bulk_silos` | `industry_loading_gantry` |
| `frontier_shared_freight_yard` | `frontier` | `frontier` | `industry_freight_shelter` |
| `automaton_shared_mill_town` | `automaton` | `industry_brick_mill_skyline` | `industry_sawtooth_works` |
| `automaton_shared_storage_yard` | `automaton` | `industry_bulk_silos` | `industry_loading_gantry` |
| `automaton_shared_pump_hall` | `foundry_firebrick` | `foundry_service_bays` | `industry_pump_gallery` |
| `business_shared_factory_district` | `hub_night_sky` | `industry_sawtooth_skyline` | `industry_sawtooth_works` |
| `business_shared_distribution_yard` | `hub_night_sky` | `hub_lowrise_skyline` | `industry_brick_warehouse_fronts` |
| `business_shared_cargo_terminal` | `hub_night_sky` | `hub_dense_skyline` | `industry_loading_gantry` |
| `undertown_shared_pumping_station` | `undertown_collector_wall` | `undertown_utility_mains` | `industry_pump_gallery` |
| `history_shared_maritime_district` | `cove_moonlit_sea` | `maritime_warehouse_roofs` | `maritime_granite_quay` |
| `history_shared_mill_district` | `history_industrial` | `industry_brick_mill_skyline` | `industry_brick_warehouse_fronts` |
| `history_shared_factory_yard` | `history_industrial` | `industry_sawtooth_skyline` | `industry_freight_shelter` |

Publish the thirteen new `maritime_*` and `industry_*` source IDs, not the recipe IDs.

### Shared geology and ancient wetland kit

The neutral `terrain_*` sources are available to every dimension. Deep-time
History and Primeval are examples, not owners of the library. These cards add
shield volcano slopes, sedimentary escarpments, basalt columns, flooded
lowlands, erosion-shaped mesas, horsetail and lycopsid-inspired wetlands,
loose rock shelves and mineral pools. They complement rather than replace
existing primeval tree-fern, cycad and araucaria sources. Neither sky has a
baked landmark. No fauna, people, gates or playable terrain are painted.

`geologic_landscape.py` separates `RockStyle` and `WetlandStyle` from geometry.
`stratified_face` accepts a profile and bed elevations; `shield_slopes`
accepts a set of peak centres, heights and widths; `basalt_column` and
`basalt_bank` accept sizes, joint counts and group layouts; `flooded_lowlands`
and `marsh` accept water palettes and patch counts/arrangements. The
`horsetail`, `scale_tree` and `fern_understory` plant primitives can be
painted in other assemblies without importing the published card bindings.
`mineral_terraces` and `sediment_shelves` are material-parameterized panels.
`geology_cards.py` chooses presets and registers specific source cards.
Changing the combination of published IDs costs no extra texture storage;
new palette/geometry bindings require publication of only that card.

The registered example recipes below require only the base scenery library
and these new cards. Further combinations can use optional cards such as
`primeval_tree_ferns`, `primeval_cycad_groves`, `primeval_araucaria_woods`,
`hobford_fair_sky`, `frontier_planet_sky`, and `stardune_oasis_groves` if
installed. Match the apparent horizon height and water level, and keep
attached plants, mineral rims and their water patches on one depth plane.
Water and rock surfaces are static, not interactive; use independently
placed gameplay geometry for collision and liquid simulation. The current
runtime allows one source per depth slot. Plant morphology is illustrative,
not an assertion of contemporaneous species in an exact historical era.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `primeval_shared_shield_country` | `terrain_volcanic_haze` | `terrain_shield_ridges` | `terrain_broken_basalt` |
| `primeval_shared_horsetail_marsh` | `terrain_humid_haze` | `terrain_flooded_lowlands` | `terrain_horsetail_marsh` |
| `primeval_shared_scale_wood` | `terrain_humid_haze` | `terrain_flooded_lowlands` | `terrain_scale_tree_swamp` |
| `primeval_shared_stratified_valley` | `terrain_humid_haze` | `terrain_sedimentary_escarpments` | `terrain_horsetail_marsh` |
| `hobford_shared_rocky_valley` | `terrain_humid_haze` | `terrain_sedimentary_escarpments` | `forest_broadleaf_trees` |
| `forest_shared_floodplain` | `terrain_humid_haze` | `terrain_flooded_lowlands` | `forest_bamboo_culms` |
| `forest_shared_mossy_cliffs` | `terrain_humid_haze` | `terrain_basalt_cliffs` | `terrain_sediment_shelves` |
| `mountain_pass_shared_thermal_pools` | `terrain_volcanic_haze` | `terrain_shield_ridges` | `terrain_travertine_pools` |
| `frontier_shared_redstone_valley` | `frontier` | `terrain_sandstone_mesas` | `terrain_redstone_shelves` |
| `stardune_shared_sandstone_country` | `terrain_volcanic_haze` | `terrain_sandstone_mesas` | `terrain_redstone_shelves` |
| `pirate_shared_basalt_headland` | `cove_moonlit_sea` | `terrain_basalt_cliffs` | `cove_rocky_shelves` |
| `cove_shared_columnar_shore` | `terrain_humid_haze` | `cove_islands` | `terrain_broken_basalt` |
| `eureka_shared_geologic_field` | `terrain_humid_haze` | `terrain_sedimentary_escarpments` | `terrain_travertine_pools` |
| `history_shared_volcanic_lake` | `terrain_humid_haze` | `terrain_flooded_lowlands` | `terrain_broken_basalt` |
| `history_shared_ancient_wetland` | `terrain_humid_haze` | `terrain_flooded_lowlands` | `terrain_sediment_shelves` |
| `history_shared_sandstone_country` | `terrain_volcanic_haze` | `terrain_sandstone_mesas` | `terrain_redstone_shelves` |

Publish the thirteen new `terrain_*` source IDs, not the recipe IDs.

### Shared aquatic and intertidal scenery kit

Use the `aquatic_*` sources in any dimension. The existing `water_*` and
`cove_*` sources are unchanged. The new cards add three underwater light
conditions, a daylit sea horizon, underwater escarpments and canyons, kelp,
seagrass, plate and mound coral, pondweed, tidal flats, pools, and reed beds.
Use the shallow or green water sky for the lit seabed. Use the abyssal sky
with the dark canyon, without shallow-water plants or surface shafts.
The tidal day sky, tidal flats, pools, and reeds depict the shore above
water. Do not use the emergent reed card as submerged vegetation.

`aquatic_landscape.py` provides `WaterLight`, `Substrate`, `PlantStyle`, and
`CoralStyle`. Its `water_column` painter controls light penetration, surface
refraction, and suspended particles. `reef_rock` returns its top profile for
attached growth. `sediment_bank` accepts a continuous profile. `blade`,
`ribbon_kelp`, `grass_tuft`, `pondweed`, `plate_coral`, `massive_coral`, and
`salt_reeds` accept independent dimensions and materials. The assembly
functions accept lists of colonies, rocks, plant clusters, or pools.
`aquatic_cards.py` binds particular palettes and geometry to published IDs.
A new combination of published cards does not add texture storage.
A single recipe can serve many dimensions. For example, use the freshwater
recipe in a Fantasy pond or the abyssal recipe in a Science ocean room.
No duplicate recipe is necessary when the art is identical.

Use the room's own `parallax_theme` for terrain, motes, and dressing.
A backdrop recipe sets only background art. The waterline, swimming,
liquid simulation, and collision geometry remain independently authored.
These are static cards. Keep attached plants, rock banks, and pool rims on
the same card so they do not separate with parallax. There is one source
per depth slot. Do not paint gates or ladders into these backgrounds.
No mobile fauna or people are included. Coral is attached reef scenery.
The primeval example uses only the geological cards; the modern reef and
plant forms are not a precise reconstruction of prehistoric ecosystems.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `water_shared_shallow_reef` | `aquatic_shallow_light` | `aquatic_reef_escarpments` | `aquatic_plate_reef` |
| `water_shared_seagrass` | `aquatic_shallow_light` | `water_sandy_bed` | `aquatic_seagrass_meadow` |
| `water_shared_ribbon_forest` | `water_lit_depths` | `aquatic_distant_kelp` | `aquatic_ribbon_kelp` |
| `water_shared_abyss` | `aquatic_abyssal_blue` | `aquatic_submerged_canyon` | `none` |
| `water_shared_reef_wall` | `water_lit_depths` | `aquatic_reef_escarpments` | `water_coral_garden` |
| `water_shared_freshwater` | `aquatic_green_water` | `none` | `aquatic_pondweed_beds` |
| `pirate_shared_drowned_reef` | `aquatic_shallow_light` | `water_drowned_reef` | `aquatic_plate_reef` |
| `pirate_shared_tidal_country` | `aquatic_tidal_day` | `cove_islands` | `aquatic_tidepool_rocks` |
| `cove_shared_estuary` | `aquatic_tidal_day` | `aquatic_estuary_flats` | `aquatic_estuary_reeds` |
| `cove_shared_tidal_rocks` | `aquatic_tidal_day` | `aquatic_estuary_flats` | `aquatic_tidepool_rocks` |
| `primeval_shared_shallow_sea` | `aquatic_shallow_light` | `aquatic_reef_escarpments` | `none` |
| `starlight_shared_blue_depths` | `aquatic_shallow_light` | `aquatic_distant_kelp` | `aquatic_seagrass_meadow` |
| `cove_shared_mangrove_estuary` | `aquatic_tidal_day` | `aquatic_estuary_flats` | `cove_mangroves` |

Publish the fourteen new `aquatic_*` source IDs, not the recipe IDs.

### Shared astronomical and orbital scenery kit

The `space_*` cards are reusable across dimensions. The original `orbital`,
`orbital_truss`, and Frontier painters are unchanged. The new starfield and
nebula contain no large planetary landmarks. `space_ringed_giant` and
`space_rocky_moon` are transparent far-backplate landmarks; choose one with
any compatible sky. `space_ringed_giant_sky` uses the same giant geometry
in the sky so the far slot is free for terrain. `space_planet_horizon` is
an orbital view of a generic ocean-bearing world. These are fictional
worlds, not new canon locations or accurate astronomical maps.

Use the disc-free starfield or nebula for repeating scrolling rooms. Avoid
repeating the giant, moon or orbital horizon when a single fixed body is
intended. A body and its rings belong to the same layer so front/back
occlusion cannot drift with parallax. A room still has one source per slot.
The selectable ringed giant is not a replacement for the established
Western gas giant; the existing `frontier_planet_sky` can also be paired
with airless terrain or other cards if that earlier pack is installed.

`astronomical_landscape.py` contains independent `SpaceStyle`,
`PlanetStyle`, `SurfaceStyle`, and `StationStyle` palettes. `starfield`,
`planet_body`, `planet_horizon`, `crater`, `airless_landscape`, `beam`,
`truss`, `solar_panel`, `pressure_module`, `solar_trusses`, `station_spar`,
`pressure_deck`, `service_trusses`, and `observation_ports` can be reused
by future authors. The planet painter exposes center, radius, illumination,
ring inclination and materials. Solar wings, pressure vessels and frame
bays are parameterized separately from their materials. Observation ports
have real transparent openings. Their view comes from the selected sky
and far backplate, not a painted view inside the window.

These are static background cards, not orbital mechanics, radiation,
lighting simulation, terrain collisions, or new room definitions. No gates,
ladders, people or playable objects are painted in. Use the room's own
`parallax_theme` to choose terrain and motes; the recipes set only art.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `space_open_starfield` | `space_starfield` | `none` | `none` |
| `space_nebula_view` | `space_nebula` | `none` | `none` |
| `space_gas_giant_view` | `space_nebula` | `space_ringed_giant` | `none` |
| `space_moon_view` | `space_starfield` | `space_rocky_moon` | `none` |
| `space_regolith_country` | `space_starfield` | `space_airless_ridges` | `space_regolith_shelves` |
| `space_giant_over_regolith` | `space_ringed_giant_sky` | `space_airless_ridges` | `space_regolith_shelves` |
| `space_ice_country` | `space_nebula` | `space_ice_ridges` | `space_ice_fractures` |
| `space_surface_outpost` | `space_ringed_giant_sky` | `space_airless_ridges` | `space_pressure_modules` |
| `space_orbital_horizon` | `space_planet_horizon` | `none` | `none` |
| `space_orbital_solar_farm` | `space_planet_horizon` | `space_distant_station` | `space_solar_trusses` |
| `space_orbital_service_deck` | `space_planet_horizon` | `space_distant_station` | `space_service_trusses` |
| `space_orbital_observation` | `space_planet_horizon` | `none` | `space_observation_ports` |
| `space_nebula_observation` | `space_nebula` | `none` | `space_observation_ports` |
| `space_gas_giant_observation` | `space_starfield` | `space_ringed_giant` | `space_observation_ports` |
| `space_ice_outpost` | `space_starfield` | `space_ice_ridges` | `space_pressure_modules` |

Publish the fifteen new `space_*` source IDs, not the recipe IDs.

### Shared subterranean scenery kit

The twelve `subterranean_*` cards complement rather than replace the
legacy Cave and earlier calcite, crystal, fractured gorge, and lake cards.
Use them anywhere, including Fantasy, Dinosaur, Western, Science, Magic,
and underground infrastructure. The `base` selects terrain and motes;
these recipe layers change only artwork. Use a single recipe in multiple
regions, or exchange its cards to make new ones without new textures.

`subterranean_landscape.py` provides independent rock, root, river, and
mineral palettes. The `profile`, `strip`, `fracture`, `wall`,
`solution_arches`, `root_branch`, `rooted_ceiling`, `river_channel`,
`riverbank`, `lava_tube`, `lava_shelves`, `ore_vein`, `mineral_ledge`,
`geode`, `geode_faces`, and `flowstone_banks` primitives are separately
usable. Dissolution windows are true transparent openings. River water
and its far bank are painted together; the near riverbank is dry rubble,
not a second separately moving waterline. Geodes and ore seams sit within
host rock. Lava tube cards depict cooled flows, not active lava. Existing
cave artwork and all existing room definitions are unchanged.

These are static illustrative formations, not geological simulations,
playable collision, liquids, or collectible ore. No gates, ladders, people,
or animals are baked in. The current runtime allows one card per slot.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `subterranean_root_hollow` | `subterranean_earth_wall` | `none` | `subterranean_root_canopy` |
| `subterranean_rooted_passages` | `subterranean_earth_wall` | `subterranean_solution_arches` | `subterranean_root_canopy` |
| `subterranean_open_karst` | `subterranean_deep_wall` | `subterranean_solution_arches` | `none` |
| `subterranean_flowstone_passage` | `subterranean_deep_wall` | `subterranean_solution_arches` | `subterranean_flowstone_banks` |
| `subterranean_underground_river` | `subterranean_deep_wall` | `subterranean_river_channel` | `subterranean_riverbank` |
| `subterranean_open_river` | `subterranean_deep_wall` | `subterranean_river_channel` | `none` |
| `subterranean_geode_chamber` | `subterranean_deep_wall` | `none` | `subterranean_geode_faces` |
| `subterranean_river_geodes` | `subterranean_deep_wall` | `subterranean_river_channel` | `subterranean_geode_faces` |
| `subterranean_ore_gallery` | `subterranean_deep_wall` | `none` | `subterranean_ore_seams` |
| `subterranean_cooled_tube` | `subterranean_thermal_wall` | `subterranean_lava_tube` | `subterranean_lava_shelves` |
| `subterranean_basalt_ore` | `subterranean_thermal_wall` | `subterranean_lava_tube` | `subterranean_ore_seams` |
| `subterranean_service_cut` | `subterranean_deep_wall` | `undertown_utility_mains` | `subterranean_riverbank` |
| `subterranean_excavated_foundry` | `subterranean_thermal_wall` | `foundry_service_bays` | `subterranean_lava_shelves` |

Publish the twelve new `subterranean_*` source IDs, not recipe IDs.

### Shared abstract and surreal scenery kit

Fourteen dimension-neutral `abstract_*` cards complement Math, Art, Magic,
Void and Unfinished. The monochrome field, fragments, arcades and folds
retain the Void's achromatic palette; their geometric primitives can also
be bound to new materials. Recipes are example combinations, not new
world locations, and depend only on the original composable backdrop
contract. The `base` controls terrain and motes, not the card geometry.

`abstract_landscape.py` separates `Material` and local transforms from
triangulated ridges, Sierpinski gaskets, broken masonry, suspended arcades,
folded sheets, parametric Mobius bands and interwoven ribbons. The arcs of
`geodesic_sky` depict upper-half-plane hyperbolic geodesics: circles
orthogonal to the ideal boundary. Recursive islands and screens use retained
triangles, so their openings are real transparency. The arcade fragments
reuse the existing lancet profile; rotation applies to the entire structure.
The Mobius band uses a one-half-twist parametric surface with orthographic
projection and approximate segment depth sorting. All crossings or folds
that must stay registered occupy a single depth card. These are static
illustrations; they do not implement hyperbolic physics, gravity, portals,
collision, or animated topology. No gates, ladders, or actors are included.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `abstract_math_geodesics` | `abstract_hyperbolic_field` | `none` | `none` |
| `abstract_math_tessellation` | `abstract_hyperbolic_field` | `abstract_tessellated_ridges` | `none` |
| `abstract_math_recursive_garden` | `abstract_hyperbolic_field` | `abstract_recursive_islands` | `abstract_recursive_screens` |
| `abstract_math_mobius_garden` | `abstract_hyperbolic_field` | `abstract_tessellated_ridges` | `abstract_mobius_bands` |
| `abstract_math_gravity_gallery` | `abstract_hyperbolic_field` | `abstract_suspended_masonry` | `abstract_rotated_arcades` |
| `abstract_art_folded_country` | `abstract_chromatic_field` | `abstract_folded_land` | `none` |
| `abstract_art_woven_land` | `abstract_chromatic_field` | `abstract_folded_land` | `abstract_interwoven_ribbons` |
| `abstract_art_geometric_garden` | `abstract_chromatic_field` | `abstract_recursive_islands` | `abstract_mobius_bands` |
| `abstract_magic_suspended_country` | `abstract_chromatic_field` | `abstract_suspended_masonry` | `none` |
| `abstract_magic_inverted_ruins` | `abstract_chromatic_field` | `abstract_suspended_masonry` | `abstract_rotated_arcades` |
| `abstract_void_open_folds` | `abstract_monochrome_field` | `none` | `abstract_void_folds` |
| `abstract_void_fragment_field` | `abstract_monochrome_field` | `abstract_void_fragments` | `none` |
| `abstract_void_ruined_arcades` | `abstract_monochrome_field` | `abstract_void_fragments` | `abstract_void_arcades` |
| `abstract_unfinished_geometry` | `abstract_hyperbolic_field` | `abstract_recursive_islands` | `abstract_rotated_arcades` |

Publish the fourteen new `abstract_*` source IDs, not recipe IDs.

### Shared interior architecture kit

Fourteen dimension-neutral `interior_*` source cards: four opaque wall
finishes, four open architectural elevations and six furniture groups.
`interior_landscape.py` separates material from geometry and reuses masonry,
arch profiles, voussoirs and columns from `architectural_landscape.py`.
The shared architecture source pack is a dependency. No new scene-specific
geometry or published card is required to reuse these presets in another
dimension. Each example sets every slot explicitly; its base selects the
existing room look, not a new location. No existing rooms are modified.

Sash and lancet window walls have actual alpha apertures and include their
frames, muntins and sills in the same far-backplate card. Select any compatible
sky behind them. To change an entire view, select a sky with a distant vista;
the single far slot cannot simultaneously hold another far-backplate card.
Ceiling cards leave the space below open and are alternatives to window
walls, not a second independent far plane. Furniture is static, background
scale scenery, not a substitute for placeable interactive props. Do not
bake gates, ladders, or traversal geometry into these cards. The furniture
and walls move independently in parallax and are not a collision floor.

| Recipe | Sky | Far | Near |
| --- | --- | --- | --- |
| `interior_empty_plaster` | `interior_plaster_wall` | `none` | `none` |
| `interior_domestic_room` | `interior_plaster_wall` | `none` | `interior_residential_furnishings` |
| `interior_timber_lodging` | `interior_wainscot_wall` | `interior_timber_ceiling` | `interior_residential_furnishings` |
| `interior_library` | `interior_wainscot_wall` | `none` | `interior_bookcases` |
| `interior_vaulted_library` | `interior_ashlar_wall` | `interior_vaulted_bays` | `interior_bookcases` |
| `interior_reading_hall` | `interior_wainscot_wall` | `interior_timber_ceiling` | `interior_reading_desks` |
| `interior_vaulted_hall` | `interior_ashlar_wall` | `interior_vaulted_bays` | `none` |
| `interior_timber_workshop` | `interior_plaster_wall` | `interior_timber_ceiling` | `interior_workbenches` |
| `interior_stone_workshop` | `interior_ashlar_wall` | `none` | `interior_workbenches` |
| `interior_plain_service_room` | `interior_enamel_wall` | `none` | `none` |
| `interior_records_office` | `interior_enamel_wall` | `none` | `interior_cabinet_banks` |
| `interior_waiting_room` | `interior_enamel_wall` | `none` | `interior_waiting_benches` |
| `interior_sash_night_room` | `hub_night_sky` | `interior_sash_windows` | `interior_residential_furnishings` |
| `interior_lancet_reading_room` | `open_sky` | `interior_lancet_windows` | `interior_reading_desks` |
| `interior_coastal_windows` | `cove_moonlit_sea` | `interior_sash_windows` | `none` |
| `interior_lancet_gallery` | `forest` | `interior_lancet_windows` | `none` |

Publish the fourteen new `interior_*` source IDs, not recipe IDs.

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

### Automaton / clockwork and cellular scenery

The four legacy Automaton backdrops remain available, including the particular
clock tower, Life field and arena landmarks. For generic rooms use these
recipes. The clockwork city, aqueduct, workshop facades, machine tools and
factory shell share a restrained brass, iron and lavender masonry palette.
The aqueduct does not include a train. Its arches, piers and rails stay on one
card. The Life field uses orthographic square cell courses, actual Conway
B3/S23 generations, and a Rule 90 panel. The artwork is static; live machines,
cellular platforms, trains and residents belong to gameplay or placed props.

| Recipe | Distant scenery | Near scenery |
| --- | --- | --- |
| `automaton_works_aqueduct` | Clockwork skyline | Aqueduct |
| `automaton_workshop_district` | Clockwork skyline | Workshop facades |
| `automaton_open_works` | Clockwork skyline | None |
| `automaton_manufacturing_hall` | Factory shell (sky) | Machine bays |
| `automaton_machine_yards` | Clockwork skyline | Machine bays |
| `automaton_empty_factory` | Factory shell (sky) | None |
| `automaton_life_city` | Cell terraces | Cell towers |
| `automaton_life_relays` | Cell terraces | Rule displays and traces |
| `automaton_life_lattice` | Etched circuit landscape | None |
| `automaton_life_open_field` | Cell terraces | None |

Publish the thirteen source cards with `scripts/regen/backgrounds.sh`:

```sh
./scripts/regen/backgrounds.sh --jobs 1 \
    --theme automaton_works_sky --theme automaton_clockwork_skyline \
    --theme automaton_aqueduct --theme automaton_workshop_rows \
    --theme automaton_factory_hall --theme automaton_machine_bays \
    --theme automaton_service_gantry --theme automaton_life_sky \
    --theme automaton_cell_terraces --theme automaton_cell_lattice --theme automaton_cell_towers \
    --theme automaton_cell_relays --theme automaton_cell_edge
```
