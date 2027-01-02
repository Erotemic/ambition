# Composing regions (dense, interconnected, LDtk-tweakable)

**State:** LIVE. The rules for the shape of a world, the plan of each region, and the
open work of the dimensions that have no page of their own.

Jon, 2026-10-30:
- "focus on compositions of levels, rather than having levels continue out in flat zones, think of how hollow knight / silk song do it. There are large interconnected regions with paths between them and the world is dense, it doesn't go on horizontally or vertically forever. It mixes between them, and has winding and secret passages."
- "I need [it] to be laid out in a way where it's pretty good by default, but I can also go in and manually tweak and reposition the levels / shift the world around in ldtk."
- "It needs to feel like a connected world, not a series of disconnected doors."

## Rules

Read the [level connection rules](../../concepts/level-connections.md)
before you lay out rooms.

- **A region is a 2D cluster of rooms that touch on the flat map** and join by side or vertical edge exits. Use doors to enter buildings or separate places. The Sandbox may use doors between rooms.
- Give each visible passage door a destination. Use a side loading zone
  where adjacent rooms share a walk.
- **Loops, not corridors.** A room has more than one way in where it can. Every region has at least one loop.
- **Shortcuts are opened from the far side.** A shortcut is a lock that is shut until found from beyond it. Example: a lever behind a cracked floor (`LockWall` gated by `world.switch_on <lever>`).
- **Secrets are hidden on the map.** An edge exit whose zone id starts `secret_` joins the region, but the map shows the room behind it only once it is visited. Mark both sides `secret_`. A false wall is a gap in a wall solid at the floor; the room's art covers it.
- **Verticality without feeling underground:** stack floors in buildings and dungeons; outdoors, prefer climbs, towers and drops over cellars.
- **Don't append flat zones.** Don't add another room east or west of a region's last room.

## Kinds of dimension and layers

- **Planet-like** (Dinosaur, Evil, Pirates and Ninjas, Science, Magical): a ground with
  things under it and over it. It has layers: surface, underground, sky and, where the
  story reaches it, space.
- **Topological** (Math, Noodle): the layout follows the idea, and owes the layers
  nothing.

The rules of a layer:

1. A layer is one or more dense regions, each about as tall as it is wide. It is never
   a row of rooms from east to west.
2. Layers stack on the flat map. A well in the surface opens into the room under it.
3. Each layer joins the next in at least two places that are far apart.
4. A world about 3 times as wide as it is tall, or less, is a good sign. This is an aid
   for review, not a check, and it rejects no good topology.
5. Each layer has its own look, so the player knows the layer.

## Travel: walk, portal, gate

| Tier | Goes | Rule |
| --- | --- | --- |
| **walk** | in a region and between neighbours | Every place can be reached on foot |
| **portal** | in ONE dimension, as far as its reach | A portal folds a world onto itself |
| **gate** | between dimensions, at any distance | A gate is a door between worlds |

[The gate network](gate-network.md#local-arches) owns the arches and their reach.

## Placement: LDtk owns it

- `area create --replace-existing --keep-position` regenerates a room where the LDtk editor has it. The spec's `world_x`/`world_y` place only a new room.
- Generators that follow this keep positions by default and take `--relayout` to put every room back where the generator says. See `castle_godwin/make_specs.py`. `district_kit.make_rooms(..., keep_position=True)` gives the same to any district generator.
- After moving rooms in the editor, `python specs/check_flat_map.py <world>.ldtk` lists every edge exit whose two sides no longer meet: the edges don't touch, the walk lines differ, or a vertical join doesn't overlap.

## Contents: one owner per room

Jon, 2026-11-04: "we need to make sure we know what data is the truth... What happens if I edit ldtk and then the spec clobbers the ldtk?"

- A generated room's truth is its generator, until someone edits the room in LDtk. `area create --replace-existing` builds the whole level again, so an edit inside a room would be lost.
- The record `<world>.generated.json`, beside the world in the map submodule, holds a fingerprint of each room as its generator last wrote it (`ambition_ldtk_tools/generated_record.py`). The fingerprint leaves out placement, uids and iids.
- `area create --replace-existing` refuses to replace a room that changed since then. `district_kit.make_rooms` checks every room before it writes any of them, and records them after the last one (and again after the generator's own later paint and entity steps).
- `python -m ambition_ldtk_tools level ownership status --ldtk <world>` lists each room: `generated`, `HAND-EDITED`, `ldtk-owned` or `unrecorded`.
- To keep an edit: `level ownership adopt <room>`. The room is then LDtk-owned and its generator skips it; the LDtk file is its truth from then on. To discard the edit: run the generator with `--overwrite-hand-edits`.
- Generators are for the first pass and fast worldbuilding. A room that is polished by hand graduates to LDtk by `adopt`.

After a change of the geometry, run `check_flat_map.py` on the world and read the LDtk
diff.

## The dimensions as a stage

Counted in the map files on 2027-01-01. "Speakers" are the different characters with a
dialogue in the map. People that a scene brings in are not counted.

| Dimension | Rooms | Speakers | Something to do | Largest hole |
|---|---|---|---|---|
| [Administration](administration-dimension.md#open) | 6 | 21 | talk, guards and a cell | No city round the port |
| Fantasy | 74 | 65 | Act Zero, the Barrows, the salt mine | Some Hobford interiors are empty |
| [Frontier](#western-capital) | 65, with the moon and the comet 69 | 64 | the first act, trains, jobs, 2 bosses | The streets of the capital are empty |
| [Math](#the-math-town-the-seventh) | 59 | 60 | the hotel, the game show, a coin climb | The country east of the town is empty |
| Science | 34 | 36 | the mine, the gravity trail, the station | No ordinary town |
| [Art](art-country.md#open) | 38, with the museum 48 | 22 | pigments, two fights, tours | No people in the new towns |
| [Business](business-dimension.md#next) | 21 | 35 | two fights, 19 chests | No tall place. One track |
| [Automaton](automaton-dimension.md#open) | 9 | 10 | the PCA, Overflow | No settlement |
| [Magical](#the-woods-of-magical) | 17 | 25 | 24 enemies, arches, one quest | |
| [Noodle](noodle-dimension.md) | 16 | 10 | the temple, the cook contest | |
| Pirates and Ninjas | 27, with the voyage 30 | 45 | the voyage, raids, three quests | No country inland |
| [Dinosaur](#the-primeval-trail-the-fifth) | 16 | 7 | 69 enemies, the T-Rex, arches | No town |
| [Evil](#the-capital-of-evil) | 30 | 27 | Castle Godwin, Springtime | One way into the capital |
| [Unfinished](unfinished-dimension.md#open) | 6 | 16 | one quest | Its idea is not in play |
| [Boss](final-boss.md) | 3 | 4 | the final boss | None |

The Development worlds are not in this table. They have low priority
([the map of the dimensions](map-of-dimensions.md)).

## Castle Godwin (the first composed region)

```
                                   [great hall]──door──▶ throne room (one room: the boss)
[forest]─door─▶[gatehouse][barracks]─▶[tower]──┘
                  │stair      ┊trapdoor (lever)  │ the tower is the spine
[guild room]┄secret┄[kitchens][complaints][cells]─┘└─[workshop]
```

- **The whole castle is a loop.** The upper floor is the gatehouse, the barracks and the
  lab tower, side by side. The tower is the spine: the barracks join it partway up (y
  704), its top joins the great hall and its foot joins the workshop. A stair goes down
  from the gatehouse to the kitchens, and the lower floor goes east into the tower (y
  1344).
- The lever in the cells opens the cracked trapdoor from both sides.
- **Secret:** the kitchens' west wall is false at the floor. The Guild's room is behind it.
- **Doors left:** the front door, and the great hall to the throne room. The throne room
  is one room under the castle, because a boss cannot cross rooms. The practice arena in
  the Hall of Bosses uses the same steps and bench.
- **Tests:** `game/ambition_app/tests/dev_checks/the_castle_kitchens.rs`.

## The Evil outdoors (the second)

```
 [Gallows Hill]══bridge══[Searchlight Ridge]─────────────┐
   │bell tower             ┊gap (drop)        │watchtower
 [Lower Godwin]──[allotments]──────────────[moor]──[gate forest]
                   │plot 13                   │crypt stair
                 [catacombs]────────────────[crypt]
```

- **Surface row:** the hamlet, the allotments and the moor join at the floor. The moor
  joins the gate forest and the castle.
- **Under:** the crypt stair in the moor, west through the catacombs, and up the shaft
  under plot 13 into the allotments.
- **Over:** the moor's watchtower up to the ridge, west over the plank bridge to Gallows
  Hill, and down the hamlet's bell tower. A drop through the bridge lands on the
  allotments' greenhouse.
- **Tests:** `game/ambition_app/tests/dev_checks/the_searchlight_moor.rs`.

### The capital of Evil

[Springtime](springtime.md), west of Lower Godwin: an avenue, gardens, a gallery, an academy and a
ministry. Its second way in, under the ground, is not built: the catacombs could reach the Flower Works.

## The Pirate Port (the third)

```
 [plaza]═high/low═[waterfront]═high/low═[docks]──[reef]──[lighthouse point]
   │well             │drain (grate: lever below)
 [cellars]──arch──[smugglers' tunnel]┄planks┄[hoard]
```

- **Two roads over:** the low road (street, pier) and the high road (galleries, roofs,
  gantry) join the plaza, the waterfront and the docks.
- **Under:** down the plaza's well into the cellars, east into the smugglers' tunnel, and
  up the drain into the street. The grate is shut until the lever under it is pulled.
- **Secret:** the plank wall at the tunnel's east end, with the hoard behind it.
- The lighthouse here stays (Jon, 2027-01-01). Put no new one outside Mara Town.
- **Tests:** `game/ambition_app/tests/dev_checks/the_wreckers_reef.rs`.

## The Ninja Village (the fourth)

```
 [shrine]═terrace/roofs═[street]═roofs/branches═[forest]──[bamboo pass]
   │slab (lever below)    ┊loose board (secret)
 [────── the hidden way ──────]
```

- **Two roads over:** the floor, and the roofs from the shrine's terrace to the forest's
  branches.
- **Under:** a loose board in the street (a one-way floor, `secret_`) into the hidden way,
  west to a stone slab in the shrine's floor. The slab is shut until the lever under it is
  pulled.
- **Tests:** `game/ambition_app/tests/dev_checks/the_ninja_village.rs`.

## The ghost ship

Not built. Story source (private): `worlds/pirate-ninja.md`, "The Bourne Again ghost pirates". <!-- cite-ok: ambition_story path -->

- A ship of sheet ghosts lies off the reef. Board it from the reef or the docks. The decks, the rigging and the hold are a
  loop. It is not Roo's ship, and its crew is hostile.
- The crew come back each time: the look is a sheet ghost (`sheet_ghost` has art; the platform fighter has George
  Booul with a full set of moves). The fight never ends their story.
- Their god has [a fight of his own](bosses.md#the-god-of-the-shell) at another place on the coast. After it their
  lines change, and they stay hostile.

## The primeval trail (the fifth)

```
                 [treetops]─────────────gap (drop)┐
                   │great tree                    ▼
 [trailhead]──[run]──────────────────[rookery]──[ridge]──[canopy]──[tar pits]──[smoking mountain]
                                                   │sinkhole
                                               [fossil beds]
```

- **Over:** the rope ladder up the great tree into the treetops. A gap in the leaves at
  the east end drops into the rookery. The canopy is over the ridge's east end, up a vine.
- **Under:** the ridge road's sinkhole down to the fossil beds, east to the tar pits, and
  up the seep to the ridge. This is a loop with no portal.
- **Truth:** `dinosaur.ldtk`. Every room is LDtk-owned (`dinosaur.generated.json`).
- **Tests:** `game/ambition_app/tests/dev_checks/the_tar_pits.rs`.

### A town for Dinosaur

Not built. Jean's house and garden are the only home here. The stories need Monroeville:
an ordinary town where every resident is a different size.

- First slice: one street with a fence and a gate, three houses with doors of very
  different sizes, and the town park.
- Join it to Jean's garden by a side exit. The wild country stays outside the fence.
- The park is ordinary and dull on purpose. The town is not a retirement home.
- Write new rooms with a new generator. Do not generate the LDtk-owned rooms again.

## The woods of Magical

```
 [Lily Pad Dell] ==== [Gate Garden]
      | root               | hatch
 [Under the Pond] == [the Low Wood] == [Starless Hollow]
      '== [the Old Oak] ---' root
```

Three rooms under the garden and the dell (`generators/magical/woods.py`). The first quest
of the dimension is here: `fallen_stars`. Three stars fell in the pond and went on falling.
Fred asks for them, and each star that wakes goes up to a lily pad.

- The trees block out the sky, so the woods can lie under other areas and not be a cave.
- No toadstools or mushrooms in Magical: not in art, decor, names, signs or talk (Jon,
  2026-12-22). A dome on a thin stalk reads as one.
- The heights over the square join it at the beanstalk, and join the road at the star
  spring and the gap. Keep the spring 128 px over the road.

## Eureka (the sixth)

```
 [test range]──[gate court]═walk/street═[quad]──────────────[ground station]──tether up
                                          │manhole   ↑stair
                    [Lab 0]┄bricked┄[steam plant]──[collider]
```

- The walk and the street both lead from the gate court to the quad. The elevator goes up
  from the ground station to the orbital station.
- **Under:** down the manhole in the quad's street into the steam plant, east into the
  collider, and up its stair to the quad: a loop.
- **Secret:** a bricked door at the plant's west end, with Lab 0 behind it.
- **Tests:** `the_eureka_tether.rs`, `the_orbital_station.rs`, and
  `the_gnu_ton_handle.rs` in `game/ambition_app/tests/`.

## The math town (the seventh)

```
 [Zeno's Aqueduct]──[Gate Aqueduct]──[Hotel Square, upper walk]──[Euclid Street, upper walk]
                                                                         │
 [Gate Hall]────────────────────────[Hotel Square]─────────────[Euclid Street]
      │
 [Tower of Hanoi]── west to [Downtown]

 [Euclid Street]──[Tessellation Commons]──[Counting Gardens]──[Fractal Woods]──[Fibonacci Meadow]
                                                                │           │
                                                             [Roots]────[Mobius Mine]
```

- **Arrival.** The Gate Hall opens east into Hotel Square. The Tower of Hanoi is under the
  hall, and its west edge opens onto the Doubling Exchange: each coin there is worth twice
  the one before it.
- **Over.** The stairs on Euclid Street lead to the aqueduct's deck. It goes west across
  the square and the hall's roof to Zeno's Aqueduct.
- **Under.** Down the mine shaft from the woods, west into the roots of the great fractal
  tree, and up through a knot of them (shut until the lever under it is pulled).
- **Tests:** `game/ambition_app/tests/dev_checks/the_zeno_aqueduct.rs`,
  `math_town_interiors.rs`.

### Eastern mountains

```
 Fractal Woods — Fibonacci Meadow — Takagi ascent — Takagi saddle — Cantor Gorge
```

The Meadow road meets the Takagi ascent at the same height. The Takagi
rooms meet on the summit plateau. The saddle has a route over the bridge
and a route under it. The Takagi approach leads directly to the west
tunnel of Cantor Gorge. This approach takes the place of the study's
outside apron.
The curtain and crown have the same world position in the rooms on both
sides of the tunnel exit. The gorge keeps both climbs to the Cantor knot
in one room.

The [V22 collision proposal](../../../tools/ambition_editor/authoring/math_mountains_v12_collision.json)
supplies the rectangles. The Math generator clips them at the room bounds
and writes the LDtk Collision cells. The
[scenery transfer table](../../../game/ambition_map_assets/ambition_content/room_scenery.json)
uses the same origins for art. Its `extra_recipes` entry uses selected
Cantor cards in the saddle room. The two card exceptions let the curtain
and crown cover the exit. The transfer keeps the height of the floating
cards and omits the preview character.

To regenerate the three rooms, run the commands below from the repository
root. Open `math_takagi_ascent` for the west approach or
`math_cantor_gorge` for the gorge tunnel.

```sh
python3 game/ambition_map_assets/ambition_content/generators/math_town/make_specs.py \
  --apply --rooms=math_takagi_ascent,math_takagi_saddle,math_cantor_gorge
./scripts/regen/scenery.sh apply --room math_takagi_ascent \
  --room math_takagi_saddle --room math_cantor_gorge
```

### The country east of Math Town

Tessellation Commons, the Counting Gardens, the two Takagi rooms and Cantor Gorge have a
resident or an enemy and a find each. The two tops of the Cantor knot are the reward of the
climb. The gorge has no exit to the east.

- Then the Cantor Archipelago, from a low bank east of the gorge. Use the lower islands
  for the main crossing.
- Later: the Affine Highlands east of the islands, and the Recursive Caverns under the
  gorge and the highlands, with a second way up.
- Keep the two ends of the surface route free for a wrap from east to west. Check the
  floor heights before such a link goes into LDtk.

## Western capital

The Iron Road wraps around the Frontier. The [railway](seamless-railway.md) and the desert
road share each room: the train is on the upper route, and a fall between cars lands on the
road below. `rail_belt.py` assigns the rail and road links from the same room order. The
full loop covers 64,944 units. New town spokes can use either route at a station.

- The capital extends east from its terminus through Terrace Market, the salvage yard, the
  Waterworks, the Civic Concourse and Copper Ward. The Civic Concourse has the gate
  `SIDELINE` and a stair to Civic Heights. `capital.py` has the layout.
- **The wards** are under and over the market (`capital_wards.py`): the Lower Wards, the
  East Ward, the South Ward and the Rail Workers' Terrace. They are one city with no cut.
  Roof ladders, a lift and a service way go up. Each street door has a place behind it
  (`capital_lobbies.py`).
- The plan of the wards is `western_capital_urban_routes.json`. The entrances are in
  `western_capital_street_entrances.json`. The rest of the collision is traced from the
  art (`capital_wards.trace_command()` writes
  `western_capital_traced_collision.json`).
- A drawn stair can stop up to 40 px off its street. `capital_wards.meet` moves the walked
  line onto it. The route finder joins a stair and a floor only where they meet.
- Oiler's workshop has a front door on the market and a loading bay in the salvage yard.
- The high country (`high_country.py`) joins Dry Dock to the capital on foot, and the brine
  mills (`brine_mills.py`) join the capital to Halfway Siding. The base kit passes both.

### The streets of the Western capital

The three lower wards, the Terrace, Copper Ward, the Heights and the Waterworks have no
placed person and two chests in all. 12 of 19 lobbies and all 7 flats are empty.

- First slice: the Lower Wards. Give the street six to eight people with posts, homes in
  the empty flats, and talk between them. Put one thing to find on each way up.
- Look first at which residents already walk here (`npc_lives.ron`).
- Then the East and South wards, the Terrace, and Copper Ward.
- One agent at a time writes `frontier.ldtk`.

## Authoring notes

- **A hit-breakable wall** (`district_kit.breakable_wall`) stays broken in the save. It
  draws UNDER the room's scenery, so the room's art leaves a window over it.
- **Ladders** draw over the room's scenery and under the cast (`CLIMBABLE_Z`). The room's
  art does not draw them.

## Open

- The sections above with "Not built" or an empty place: Evil's capital, Dinosaur's town,
  the woods of Magical, the country east of Math Town, the streets of the Western capital.
- More secrets with breakable walls.
- An ordinary town for Science, and a road inland in Pirates and Ninjas.
