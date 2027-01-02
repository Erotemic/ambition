# The country of the Art dimension

**State:** LIVE. Twenty outdoor rooms and eleven interiors. Each town has three
to five residents with talk, a post and a bed. This page owns the map of the
towns, the roads between them and who lives where. The [Art dimension](art-dimension.md) page owns the rooms
of the four quarters, the museum and the cast.

**Story source:** the page of the Art world in the private story repository,
section "Towns and wilderness". Keep events there. This page names places only.

## What changes

The first map put all the arts in one city. Each art now has a town of its
own, and there is country between the towns. The old rooms keep their IDs,
contents and local loops. The Story Stacks and the Amphitheatre move as a
pair. Nine towns are on the map: eight here, and one that the story owns.

## The flat map

One row is 1024 units. A room in two rows is a road that changes height.

```
R0            [roofs]──[cliffs]──[reach]──[Chartreuse]
R1 [shore ]──[street]──[plaza]──[garden]  [Alabaster]──[canyon]
R2 [road  ]──[lake  ]──[caverns]──[deeps]─────────────[      ]──[Silver   ]
R3 [      ]──[Lawn Green]──[Great ] [amphitheatre]──[Sad Purple]──[Mountains]
R4           [Yellow ]────[Lawn  ]──[stacks]──[Press Row]──[Umber road]
R5           [Orchard]────[Crimson Hills]──[Crimson]──[Black caves]──[road]──[Umber]──[Sap Green]
R6                                                     [deep wood]───[Forest   ]
```

## Rules for this map

- Join rooms by side exits. A tall room changes the height of the route.
- A drop is a shortcut down. Each drop has a route back up.
- **Off-White holds the main road.** The wide road from the forest to the
  capital goes through Press Row and the Story Stacks. The caves and the
  mountains are the small routes. Do not add a wide road that avoids the town.
- A building is a climb. Its awnings, balconies and cornice are platforms, 80
  units apart. One jump reaches the next one.
- A door that is drawn has a room behind it.
- A climb in the country is a thing of the country: a hill, a shaft in the
  rock, or a tree. Do not hang a column of equal planks in the air.
- Each town has its own colour, ground and roof, so that a player knows the
  town from one screen.

## The places

| place | rooms | its art |
| --- | --- | --- |
| Ultramarine, the capital | `art_ultramarine_street`, `_roofs`, `_cafe`; the plaza and its loop | painting |
| Lawn Green, Yellow Orchard | `art_lawn_green`, `art_yellow_orchard` | painting out of doors |
| Off-White | `art_press_row`, `art_press_hall`, the stacks, the amphitheatre | print and the stage |
| Crimson | `art_crimson`, the Picture Palace | film |
| Chartreuse | `art_chartreuse` | music, and the same picture many times |
| Alabaster | `art_alabaster` | sculpture |
| Sad Purple | `art_sad_purple`, `_clinic` | mourning and philosophy |
| Umber | `art_umber` | frames and pigments |
| the country | `art_phthalo_shore`, `_lake`, `art_great_lawn`, `art_crimson_hills`, `art_marble_canyon`, `art_silver_mountains`, `art_umber_road`, `art_midnight_black`, `art_sap_green_forest`, `_deep` | |

Drops: roofs to street, reach to Alabaster, Chartreuse to the canyon, Lawn
Green to the orchard, the Great Lawn to the Crimson Hills. A ladder joins
Press Row and the Amphitheatre.

## Who lives where

| town | home | residents |
| --- | --- | --- |
| Ultramarine | `art_ultramarine_salon`; the cafe | Basketch, Salvador Dolly, Gertrude Stain, Piet Mondriangle (by day in the sculpture garden); Remy |
| Lawn Green | `art_lawn_green_house` | Frida Collage, Fanny Rabble, Rob Boss, T-71, Drew |
| Yellow Orchard | `art_orchard_farmhouse` | Vincent van Goat, Fran Millet, Clementine |
| Off-White | `art_press_books` | Ada Paren, Ann Abel, Quentin Leaf, Scoop |
| Crimson | `art_crimson_stage` | Tommy Wiseowl, Wanda Drobe, Rhubarb |
| Chartreuse | `art_chartreuse_factory` | Andy Warhorse, Who Reed, John Kale, Josephine Barker |
| Alabaster | `art_alabaster_cathedral`; a cave in the canyon | Antoni Gaudy, Chip Ashlar, Marge Inal; Playdough |
| Sad Purple | `art_sad_purple_clinic` | Friedrich Niche, Immanuel Can't, Mort Tise, Ella Gee |
| Umber | `art_umber_shop` | Matt Bevel, Sienna Rawlings, Char Cole |

Their days are in `npc_lives.ron`: `post_day` and `early_post_day` for most,
`late_show_day` for the clubs, `easel_day` for the two robots, who have no bed,
and `three_o_clock_walk_day` for the clinic's desk. In a generator, `lives`
places a resident with the marks of the round, `beds` and `evenings` the home.

## Where the parts are

- Rooms: `game/ambition_map_assets/ambition_content/generators/art_country/make_specs.py`.
  It makes the new rooms. Edit the older rooms in LDtk.
- Houses and trees: `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/props/art_town_props.py`.
  Its `WALKS` are the platforms of a drawn house. After a change, run
  `export_pieces.py`, publish the sprites, and make the rooms again.
- Ground: six skins (`art_city`, `art_lawn`, `art_marble`, `art_violet`,
  `art_crimson`, `art_umber`). Backdrops: the `art_country_*` recipes in
  `room_themes.json`.

## Open
Story source (private): `arcs/art-colonization.md`, `arcs/art-invasion.md`, `worlds/art.md`. <!-- cite-ok: ambition_story path -->
Lawn Green has no exhibition room or school.

- **An exhibition room in Lawn Green** for two painters, with Rob Boss on one wall and T-71 on the other. T-71's part
  has a large picture of a storm over a mesa. Each picture of T-71 is a placement of its own, so that it can be
  absent. The room can also hold an installation.
- **Frida's school:** one teaching room, and a courtyard where the same lesson can be given outdoors. She has four or five
  students. The sign, the teachers and the students each have their own `present_when`.
- **The wall of the Picture Palace** in Crimson: one large mural with small things hidden in it, by Fanny and Basketch. It
  needs three states of the picture. Use [pictures that change](../engine/weather-on-pictures.md).
- **Two people who are not in the game:** Oscar Wildebeest, who keeps a room for artists in Ultramarine with talk, music and
  drawings on the walls, and Rosa Luxemboar, who meets people there. Make it a cafe or a salon with no bar, bottle or glass.
