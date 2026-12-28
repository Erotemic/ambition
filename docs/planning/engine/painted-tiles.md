# Draw the tiles that LDtk paints

**State:** steps 1 to 3 are built (2026-12-28): painted ground shows in both views and takes over the default look. Left: steps 4 to 6.
**Asked by:** Jon, 2026-12-27: "make it easy to author a game … that's distinct from exactly what I'm doing".
**Scope:** `Tiles` layers, `AutoLayer` layers and the auto tiles of `IntGrid` layers, drawn in the 2D view and in the card view. Collision does not change.
**Owner of the problem:** [G2](architecture-review-2026-12-27.md#g2--draw-the-tiles-that-ldtk-paints). The rule "tiles are pictures, IntGrid is the truth" is [ADR 0015](../../adr/0015-ldtk-tileset-rendering.md).
**Beside it:** [public entry point](public-entry-point.md) (the starter), [defaults and overrides](defaults-and-overrides.md) (`Part::Terrain`), [object templates](object-templates.md) (the LDtk `Object` entity).

How an author paints a room now: [the LDtk recipe](../../recipes/ldtk-authoring.md#paint-a-room).

## What the author does

1. In LDtk, add a tileset from a PNG in the game's folder.
2. Paint: on a `Tiles` layer by hand, or with auto-layer rules on the `Collision` layer.
3. Save. The game shows it: at the next start, or at once with the map reload key (F11).

No line of RON or Rust. The defaults:

| The author has | The game draws |
| --- | --- |
| Auto tiles on `Collision`, or an `AutoLayer` | The ground, behind bodies |
| A `Tiles` layer with an entity layer above it, or in a map with no entity layer | The ground, behind bodies |
| A `Tiles` layer with no entity layer above it | In front of bodies |
| A layer with a parallax factor | Behind (factor over 0) or in front (under 0), and it moves with the camera |
| A ground cell with no tile on it | The look it has today: theme skin or flat block. So a wall is never invisible by accident |

**Overrides, cheap to deep**

| Rung | How |
| --- | --- |
| Value | A tag on the layer definition in LDtk (field `uiFilterTags`): `back` = a wall behind doors and ladders; `front`; `editor` = never drawn in the game. A tag on the tileset: `smooth` = linear filter in place of nearest |
| Value | Level field `painted_ground`: `auto` (default), `only` = draw no default look for ground in this room, `under` = always draw the default look below the paint |
| Row | The room's `visual_theme` still gives the backdrop, the skin of cells with no tile, and doors |
| Part | `module.replace(Part::Terrain, MyTerrain)`. `MyTerrain` reads `RoomSpec::paint`, which is public |

## What is built

| Part | Where |
| --- | --- |
| The record of a room: `RoomPaint`, `PaintedLayer`, `PaintedTile`. Not serialized, so not in the fingerprint of the rooms or in a snapshot | `ambition_platformer2d_world::rooms::room_paint` |
| Reading: definitions, tags, place, picture path. `LdtkProject::resolve_paint` runs for each file before the merge; a map from text needs `in_folder("game://worlds/")` | `ambition_platformer2d_ldtk::paint` |
| Drawing the ground, and the hand-over from the default look | `ambition_render::rendering::painted_tiles` |
| The tag `editor` on the palettes of Mary-O and Sanic, and in the tools that write them | `ambition_ldtk_tools.ldtk.paint_tags` |

- Our maps hold about 151,000 tiles that are only for the person who edits. The default is still **draw**: a stranger must not have to find a switch.
- Auto tiles are ground, always: in Mary-O `CollisionArt` is above the entity layer. Only a `Tiles` layer takes its place from the order.
- Checked in the source of LDtk (`LayerInstance.hx`, `LayerRender.hx`, 2026-12-28): in both lists the first tile is beneath, `f` bit 0 flips x and bit 1 flips y, and a
  tile is at `px + offset - (tile - grid) * pivot`. **Not checked:** a picture of our game beside one that LDtk exports.
- Painted ground is at z 2.5: over the block, the theme's skin (to 0.04) and turf (2.0). Doors and ladders are in front of all scenery, so an uncovered one shows over the paint.
- A tileset is copied into an atlas with a border of 1 pixel that repeats each tile's edge. Measured in captures at 1.14, 1.33 and 2.25 pixels a unit: no line between tiles and no colour of a neighbour.

## Drawing what is left

| Place | z in 2D | Card view |
| --- | --- | --- |
| Parallax, factor over 0 | `-14.0 + 0.01 * i`: in front of the theme's backdrop (-18 to -15) | `depths.scenery` (z under 0: the backdrop plane) |
| `Back` | `-0.9 + 0.01 * i`: behind chain earth (-0.5) and structures (-0.25) | The same |
| `Front`, and parallax under 0 | `26.0 + 0.01 * i`: over bodies, under front scenery (28) and labels | `depths.scenery` (z over 20: the front plane) |

Check each z against the constants in `rendering/world.rs` and take a picture in a room with a theme: the first table of this plan had the ground under the theme's skin.
`RoomPaintVisual` lays only `Ground` layers now (`is_ground`). `Back`, `Front` and parallax layers never take anything over.
**Not taken:** water (it moves; paint its bed on a `back` layer), doors, structures, hazards, props and actors.

## Parallax layers

A layer with a factor is placed for each camera, so it cannot be shared by two views. The pattern is `ParallaxLayerVisual`: `app.follow_each_view::<PaintedParallax>()`, and a system beside `sync_parallax_layers` that reads `ViewSights`.

- One entity and **one mesh** for the layer, with no chunks. The per-view copy copies one entity, not its children, and both use one mesh handle.
- In render space, from the middle of the room: `offset = (camera - room_middle) * factor`. Factor 0 moves with the world, 1 stands still on the screen. With `scales`, the size about the middle is `1 - factor`.
- LDtk scales by `max(0.01, 1 - factorX)` (`LayerDef.getScale`). **Not checked:** the sign of the offset (`Camera.getParallaxOffsetX`). Compare one room with the editor before the commit.

## Hosted play, guests, reload, possession

| Case | What happens |
| --- | --- |
| A guest | It builds the room from its own copy of the map (`ambition_hosted_world`: "Both Apps build a room's bodies themselves"). So it reads the paint and the PNG itself. Nothing goes over the wire. A guest with no PNG sees blocks and plays the same |
| Two peers, one with newer paint | They play: paint is not in the fingerprint. If the collision differs, admission refuses, as now |
| Several live rooms | One root for each room instance, with its stamp. The atlas is shared |
| A possessed body, a remote player | Nothing: paint reads no body |
| Map reload (F11) | A published room is a new instance, and `present_live_room_visuals` builds it again. **Check:** an edit of paint only gives the same content fingerprint. `prepare_world_reload_transaction` handles equal fingerprints, and I saw no "nothing changed" exit, but I did not run it |
| Hosted Sanic with its own `game://` | `asset_path` has the source of the world file, so the path is right for each provider |
| Portals | The portal views draw world layers, as they do for the skin. Not checked |

## Steps

### 4. Behind, in front, parallax

`Back` and `Front`; then parallax as a second commit. **Test:** a unit test of the place from the order and the tags. In a composition with two views, a parallax layer has two places.

### 5. The starter map and the tools

Needs step 6 of the [public entry point](public-entry-point.md) (the library). This step adds only the map; the rest of `examples/starter` is step 11 there.

1. `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/tiles/starter_tileset.py`, like `town_tileset.py`: 16 px, one earth set with 47 blob tiles, one-way planks, a ladder, a back wall, 12 decor tiles. It goes to the library `ambition_starter` of the [public entry point](public-entry-point.md). No PNG in Git.
2. `python -m ambition_ldtk_tools world starter OUT.ldtk --tileset PATH` (in `world_init.py`): definitions only, one empty room of 40 × 23 cells. Layers from the top:
   `Foreground` (Tiles, tag `front`), the entity layers, `Decor` (Tiles, below them), `Collision` (IntGrid with auto rules), `Water`, `Climbable`, `Background` (Tiles, tag `back`). No entity definition of Ambition: only those of the engine's vocabulary and `Object`.
3. A map made by our tools has no auto tiles until LDtk saves it. `editor_art.py` already works them out for a layer; let `world starter` and `room` commands call the same function for each layer that has rules and no tag `editor`.
4. `world validate`: a warning for a tileset file that is absent. No warning for a tile on an empty cell: decor is normal.

**Done when** `examples/starter/worlds/cave.ldtk` is made by the command, opened in LDtk 1.5.3, painted, saved, and looks the same in the game.

### 6. Words

ADR 0015: status "implemented", the place rule and the four tags. Complete "Paint a room" in `docs/recipes/ldtk-authoring.md` with the layers of step 4.

## Left out

| What | Why |
| --- | --- |
| Alpha for each tile (`a`) | Rare: a random alpha in an auto rule. One warning. It needs a vertex colour in both views |
| Animated tiles | LDtk has no field for them; people use custom data. Use a prop or a water look now. Later: a row `tile_anims` by tileset and tile id, drawn as a second mesh |
| A front layer that fades when the player goes behind it (secret rooms) | Wanted soon, and it needs its own rule for several players. `PaintPlace::Front` is one mesh for each square, so a fade by region is possible |
| Light and normal maps of tiles | No other ground has them |
| Collision from tile data | ADR 0015: IntGrid is the truth |
| Tiled (`.tmx`) files | One editor. `RoomPaint` has no LDtk word in it, so another reader can fill it |
| LDtk "save levels to separate files" | No map of ours uses it. Refuse it with a clear message if the levels are absent |
| Quality tiers of a tileset | It is the game's own small file |

## Order and size

In sequence: 4 (S + M), 5 (M), 6 (S). The starter needs no more than what is built.
Also left: one painted room in `fixtures/external_consumer`, which nobody built for this yet.
Nothing here waits for `Part`; when `PartSet(Part::Terrain)` exists, the plugin goes into it.
