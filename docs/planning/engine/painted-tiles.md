# Draw the tiles that LDtk paints

**State:** built (2026-12-28): each layer that LDtk paints is drawn, in both views and in each half of a split screen, and `world starter` writes a first map.
Left: the two things in [What is left](#what-is-left).
**Asked by:** Jon, 2026-12-27: "make it easy to author a game … that's distinct from exactly what I'm doing".
**Scope:** `Tiles` layers, `AutoLayer` layers and the auto tiles of `IntGrid` layers, drawn in the 2D view and in the card view. Collision does not change.
**Owner of the problem:** the [architecture review](architecture-review-2026-12-27.md). The rule "tiles are pictures, IntGrid is the truth" is [ADR 0015](../../adr/0015-ldtk-tileset-rendering.md).
**Beside it:** [public entry point](public-entry-point.md) (the starter), [defaults and overrides](defaults-and-overrides.md) (`Part::Terrain`), [object templates](object-templates.md) (the LDtk `Object` entity).

How an author paints a room now: [the LDtk recipe](../../recipes/ldtk-authoring.md#paint-a-room).

## What the author does

1. In LDtk, add a tileset from a PNG in the game's folder.
2. Paint: on a `Tiles` layer by hand, or with auto-layer rules on the `Collision` layer.
3. Save. The game shows it: at the next start, or at once with the map reload key (Shift+F11).

No line of RON or Rust. The defaults:

| The author has | The game draws |
| --- | --- |
| Auto tiles on `Collision`, or an `AutoLayer` | The ground, behind bodies |
| A `Tiles` layer with an entity layer above it, or in a map with no entity layer | The ground, behind bodies |
| A `Tiles` layer with no entity layer above it | In front of bodies |
| A layer with a parallax factor over 0 | Far away, and it moves with the camera |
| A layer with a factor under 0 | In front of bodies. It is **fixed in the room** (Jon): the factor is not used, and the log says so |
| A ground cell with no tile on it | The look it has today: theme skin or flat block. So a wall is never invisible by accident |

**Overrides, cheap to deep**

| Rung | How |
| --- | --- |
| Value | A tag on the layer definition in LDtk (field `uiFilterTags`): `back` = a wall behind doors and ladders; `front`; `editor` = never drawn in the game. A tag on the tileset: `smooth` = linear filter in place of nearest |
| Value | Level field `painted_ground`: `auto` (default), `only` = draw no default look for ground in this room, `under` = always draw the default look below the paint |
| Row | The room's `parallax_theme` still gives the backdrop, the skin of cells with no tile, and doors |
| Part | `module.replace(Part::Terrain, MyTerrain)`. `MyTerrain` reads `RoomSpec::paint`, which is public |

## What is built

| Part | Where |
| --- | --- |
| The record of a room: `RoomPaint`, `PaintedLayer`, `PaintedTile`. Not serialized, so not in the fingerprint of the rooms or in a snapshot | `ambition_platformer2d_world::rooms::room_paint` |
| Reading: definitions, tags, place, picture path. `LdtkProject::resolve_paint` runs for each file before the merge; a map from text needs `in_folder("game://worlds/")` | `ambition_platformer2d_ldtk::paint` |
| Drawing, the hand-over from the default look, and the place of a far layer for each view (`PaintedParallax`) | `ambition_render::rendering::painted_tiles` |
| The picture in a package | `package_asset_guard.py` reads `relPath` from the map's own folder; `project_export` copies the pictures that a map names outside its world directory; the one-file and web builds take the guard's tree |
| The auto tiles of a map that our tools write; the rules and the first map; the warning for an absent picture | `ambition_ldtk_tools`: `ldtk/auto_tiles.py`, `starter_tiles.py` and `world_starter.py`, `validate.missing_pictures` |
| The starter's picture (47 earth tiles, planks, a ladder, a wall, decor) | The renderer's target `starter_tileset`. No game publishes it: `world starter` copies it beside the map, and the author owns it |
| The tag `editor` on the palettes of Mary-O and Sanic, and in the tools that write them | `ambition_ldtk_tools.ldtk.paint_tags` |

- Our maps hold about 151,000 tiles that are only for the person who edits. The default is still **draw**: a stranger must not have to find a switch.
- Auto tiles are ground, always: in Mary-O `CollisionArt` is above the entity layer. Only a `Tiles` layer takes its place from the order.
- Checked in the source of LDtk (`LayerInstance.hx`, `LayerRender.hx`, 2026-12-28): in both lists the first tile is beneath, `f` bit 0 flips x and bit 1 flips y, and a
  tile is at `px + offset - (tile - grid) * pivot`. **Not checked:** a picture of our game beside one that LDtk exports.
- Painted ground is at z 2.5: over the block, the theme's skin (to 0.04) and turf (2.0). Doors and ladders are in front of all scenery, so an uncovered one shows over the paint.
- A tileset is copied into an atlas with a border of 1 pixel that repeats each tile's edge. Measured in captures at 1.14, 1.33 and 2.25 pixels a unit: no line between tiles and no colour of a neighbour.

## The order of the layers

| Place | z in 2D | Between |
| --- | --- | --- |
| Far (parallax) | -14.0 | The room's backdrop (-18 to -15) and water, motes |
| `Back` | -0.9 | Motes, and the earth of a line (-0.5) with structures (-0.25) |
| `Ground` | 2.5 | The theme's skin and turf, and the scenery |
| `Front` | 26.0 | Bodies, and front scenery (28), effects and labels |

The card view uses `depths.scenery` of the same z. A front layer goes with the front of the cast, so its card is placed again when that moves.
A far layer is one mesh for each view, by LDtk's own rule (`Camera.getParallaxOffsetX`, `LayerDef.getScale`): in a room of one level it is where the editor draws
it. In a room of several levels the game uses the middle of the room, and the editor the middle of each level.

## Hosted play, guests, reload, possession

| Case | What happens |
| --- | --- |
| A guest | It builds the room from its own copy of the map (`ambition_hosted_world`: "Both Apps build a room's bodies themselves"). So it reads the paint and the PNG itself. Nothing goes over the wire. A guest with no PNG sees blocks and plays the same |
| Two peers, one with newer paint | They play: paint is not in the fingerprint. If the collision differs, admission refuses, as now |
| Several live rooms | One root for each room instance, with its stamp. The atlas is shared |
| A possessed body, a remote player | Nothing: paint reads no body |
| Map reload (Shift+F11) | A published room is a new instance, and `present_live_room_visuals` builds it again. **Check:** an edit of paint only gives the same content fingerprint. `prepare_world_reload_transaction` handles equal fingerprints, and I saw no "nothing changed" exit, but I did not run it |
| Hosted Sanic with its own `game://` | `asset_path` has the source of the world file, so the path is right for each provider |
| Portals | The portal views draw world layers, as they do for the skin. A far layer is where the camera of the player has it, and not where an eye at the far portal would: as a crossing ends it can jump. Not looked at |

## What is left

1. **The starter project** ([public entry point](public-entry-point.md), step 11): make `examples/starter/worlds/cave.ldtk` with `world starter`, open it in LDtk 1.5.3,
   paint, save, and see that the game shows the same. Our maps pass the official schema; no person opened one of these in the editor yet. `fixtures/external_consumer/assets/worlds/cave.ldtk`
   is a map of this type in a game of another repository, with a test.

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

When `PartSet(Part::Terrain)` exists, the plugin goes into it.
