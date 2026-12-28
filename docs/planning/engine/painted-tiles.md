# Draw the tiles that LDtk paints

**State:** design, not started (2026-12-27). Read from the code; nothing was built or run.
**Asked by:** Jon, 2026-12-27: "make it easy to author a game … that's distinct from exactly what I'm doing".
**Scope:** `Tiles` layers, `AutoLayer` layers and the auto tiles of `IntGrid` layers, drawn in the 2D view and in the card view. Collision does not change.
**Owner of the problem:** [G2](architecture-review-2026-12-27.md#g2--draw-the-tiles-that-ldtk-paints). The rule "tiles are pictures, IntGrid is the truth" is [ADR 0015](../../adr/0015-ldtk-tileset-rendering.md).
**Beside it:** [public entry point](public-entry-point.md) (the starter), [defaults and overrides](defaults-and-overrides.md) (`Part::Terrain`), [object templates](object-templates.md) (the LDtk `Object` entity).

LDtk is the editor that most people know, and its main act is to paint tiles. Today the engine reads the file and drops every tile. A stranger paints a cave, runs the game and sees grey blocks.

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

## The trap that decides the design

The review says that no existing room changes, because no room has painted tiles. **That is wrong.** I counted all our maps:

| Map | Tiles in the file | What they are |
| --- | --- | --- |
| `mary_o.ldtk` | 28,236 in the `AutoLayer` `CollisionArt` | Colours for the person who edits |
| `sanic_speedway`, `sanic_highway`, `sanic_darkness` | 3,722 / 23,438 / 96,137 auto tiles on `Terrain` and `Track` | The same, from `terrain_palette.png` |
| all others | 0 | – |

To draw every tile would paint an editor palette over Sanic and Mary-O. So:

- The default is still **draw**. A stranger must not have to find a switch.
- Our editor-only layers get the tag `editor`, in the file and in the two tools that write them, in the same commit that starts to read.

**Rejected:** "draw only layers with a tag `game`": each new author would see nothing and not know why. **Rejected:** a list of layer names in the engine: names belong to a game.

Second trap from the same files: in Mary-O the order is `Collision`, `CollisionArt`, then the entity layer `Ambition`. So ground art stands **above** the entities. "Above the entities is in front" is right for hand-painted `Tiles` and wrong for auto tiles.
The rule is therefore: auto tiles are ground, always; only a `Tiles` layer takes its place from the order. A tag `back` or `front` wins over both, and a parallax factor wins over the order.

## The record of a room

New file `crates/ambition_platformer2d_world/src/rooms/room_paint.rs`.

```rust
/// What the map paints in a room. Pictures only: collision never reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomPaint { pub ground: PaintedGround, pub layers: Arc<[PaintedLayer]> }

pub enum PaintedGround { Auto, Only, Under }          // Auto is the default

pub struct PaintedLayer {                              // in paint order: the first is beneath
    pub name: String,
    pub sheet: TileSheet,
    pub place: PaintPlace,                             // Back, Ground, Front
    pub parallax: Option<PaintParallax>,               // { factor: Vec2, scales: bool }
    pub opacity: f32,
    pub tiles: Arc<[PaintedTile]>,                     // in the file's order
}
pub struct TileSheet { pub image: String, pub tile: u16, pub spacing: u16, pub padding: u16, pub smooth: bool }
pub struct PaintedTile { pub at: [i32; 2], pub src: [u16; 2], pub flip: u8 }   // room pixels, y down; 16 bytes
```

`RoomSpec` (`rooms/room_graph.rs`) gets `#[serde(skip)] pub paint: RoomPaint`. **Skip it in both directions:**

- `canonical_rooms` (`crates/ambition_platformer2d_provider/src/world_identity.rs`) writes the RON of each room at each session start and hashes it. 96,000 tiles there would cost much, and two players with another picture could not play together. Paint is not simulation.
- The rooms sit behind `SharedRooms` (an `Arc`) for rollback, with a checksum of identity only. So paint adds nothing to a snapshot.
- A room written to RON and read back has no paint. Only tools do that.

Add the field in `RoomSpec::new`, in the literal at the end of `compose_runtime_area`, and in the exhaustive pattern of `reinstatable_authored_requests` (`crates/ambition_platformer2d_construction/src/lib.rs`), where it is ignored.

## Reading the file

In `crates/ambition_platformer2d_ldtk/src/project.rs`:

```rust
pub struct LdtkTile { pub px: [i32; 2], pub src: [i32; 2], #[serde(default)] pub f: u8, #[serde(default = "one")] pub a: f32 }

pub struct LdtkProject { .., #[serde(default)] pub defs: LdtkDefs }
pub struct LdtkDefs { pub layers: Vec<LdtkLayerDef>, pub tilesets: Vec<LdtkTilesetDef> }    // all fields serde(default)
```

- `LdtkLayerDef`: `uid`, `parallaxFactorX`, `parallaxFactorY`, `parallaxScaling`, `tilePivotX`, `tilePivotY`, `uiFilterTags`. `LdtkTilesetDef`: `uid`, `relPath: Option`, `tileGridSize`, `spacing`, `padding`, `tags`.
- `LdtkLayerInstance`: `grid_tiles` changes from `Vec<serde_json::Value>` to `Vec<LdtkTile>` (only `release_cells` touches it today); new `auto_layer_tiles`, `layer_def_uid`, `tileset_def_uid` (`__tilesetDefUid`), `opacity`, `px_total_offset_x/y`.
  Derive `Default` for the struct and use `..Default::default()` where code builds one: `project.rs` tests, `conversion/mod.rs` (2), `terrain_tests.rs`, `scenery_file.rs`, `intgrid.rs` tests, and the tests of authored switches and gated walls in `ambition_platformer2d_runtime`.
- **Resolve before the merge.** `append_levels` puts the levels of many files in one project, and two files can use one uid for two tilesets. New `LdtkProject::resolve_paint(&mut self, folder: &str)` runs for each file: it finds each layer's definition and tileset, and puts
  `resolved: Option<ResolvedPaint { order, place, sheet, parallax, opacity }>` (serde skip) on the layer instance. It empties the tile lists of layers with the tag `editor`, so the 96,000 tiles of Sanic go at once. Then it drops `defs`.
- Find the tileset by `__tilesetDefUid`. Do **not** use `__tilesetRelPath`: Mary-O's is null while the uid is set.
- `folder` is the folder of `WorldSource.asset_path` (`game://worlds/`). `load_default` and `load_secondary` have the source and call `resolve_paint` before `append_levels`. `load_from_path` has none: it returns the raw project, also from its cache.
  `from_json_str` has none either: its callers (Mary-O, Sanic, a game with `content_text!`) call `project.in_folder("game://worlds/")`, which is `resolve_paint` by value. Painted layers that reach the conversion with no folder give one warning and no paint.
- The image is `folder` + `relPath` with `..` resolved. A path that leaves the asset source is a conversion **warning** that names the layer and the file. So is a tileset with no file (LDtk's built-in icons have `relPath: null`).
- Do not use `world_bevy_asset_path` for this. For a build with an embedded map it answers `embedded://…`, and no picture is there. It has no caller: delete it, with `world_bevy_asset_path_in` and their tests.
- `release_cells` clears `auto_layer_tiles` too.

`compose_runtime_area` (`conversion/mod.rs`) has `offset` for each level. A layer of the room is all layer instances of its levels with the same `layerDefUid`. Tile place: `px + __pxTotalOffset + offset`, less `(tile - grid) * tilePivot`.
`painted_ground` is a level field; read it beside `visual_theme` in `level_fields.rs`, but put it in `RoomPaint`, not in `RoomMetadata`, which is hashed. An unknown value is an error that lists the three. More than 8 `Ground` layers in one room is an error.

**From memory of the LDtk format, not checked:** in both lists the first tile is beneath; `f` bit 0 flips x and bit 1 flips y; the pivot formula. Check them once against a picture that LDtk exports. The layer's eye button (`visible`) is not read: an author uses it while editing.

## Drawing

New file `crates/ambition_render/src/rendering/painted_tiles.rs`, `PaintedTilesPlugin`, added in `SessionRoomVisualsPlugin` and later in `PartSet(Part::Terrain)`. The pattern is `RoomTerrain` + `lay_room_terrain` + `skin_mesh` in `terrain_skin.rs`.

1. `spawn_room_visuals` spawns one root for a room with paint: `RoomPaintVisual`, `RoomVisual`, `Transform`, `Visibility`, session-scoped with the room's stamp. So it leaves with the room, and `isolate_live_rooms` masks it for split screen.
2. `lay_painted_tiles` waits for the images, then makes **chunks** of `SKIN_CHUNK` (512 units), one mesh for each layer and square, as children: `PreparedPlanarMesh<ColorMaterial>`, `Transform::from_xyz(0, 0, z)`, `PaintedMesh`. A tile belongs to the square of its middle.
   Within a mesh the tiles keep the file's order, so overlaps are right. One material for each layer; `opacity` is its alpha; `AlphaMode2d::Blend`.
3. `hold_for_the_renderer` (`presentation_settling.rs`) gets one more query: a `RoomPaintVisual` that is not ready holds the cover, `painted tiles <image>`. A failed image does **not** hold.

**Order**

| Place | z in 2D | Card view |
| --- | --- | --- |
| Parallax, factor over 0 | `-14.0 + 0.01 * i`: in front of the theme's backdrop (-18 to -15) | `depths.scenery` (z under 0: the backdrop plane). No change |
| `Back` | `-0.9 + 0.01 * i`: behind chain earth (-0.5), structures (-0.25), doors, ladders | The same |
| `Ground` | `0.0005 * (i + 1)`: over the block, under the theme skin's fill (0.005), doors (0.01) and ladders (0.02) | `CardDepth::on_plane(TERRAIN_DEPTH + z)`, the rule that `TerrainSkinMesh` has: add `Has<PaintedMesh>` with `z >= 0` to that branch of `realize_color_meshes` |
| `Front`, and parallax under 0 | `26.0 + 0.01 * i`: over bodies, under front scenery (28) and labels | `depths.scenery` (z over 20: the front plane). No change |

`realize_color_meshes` already draws each `PreparedPlanarMesh<ColorMaterial>`, so the card view needs no new material and no second mesh.

**Seams.** The usual fault: a thin line between two tiles, or a colour of the neighbour in the tileset. The cause here is MSAA (the 2D cameras have 4 samples in some quality levels): at the edge of a quad the texture place goes a little outside the tile.
Do not use the review's half-texel inset: it makes the outer pixels of pixel art half as wide. Instead, **copy the tileset into an atlas where each tile has a border of 1 pixel that repeats its edge**, and point the UVs at the inner square. That is right for nearest and linear, at each zoom, with no shader.

- `PaintedTilesets` (resource): by `TileSheet`, `{ source: Handle<Image>, atlas: Handle<Image>, state: Loading | Ready | Failed }`. Rooms and layers share it. An entry with no room for 60 s goes away.
- The source image is loaded with `RenderAssetUsages::MAIN_WORLD`, so it takes no GPU memory. The atlas is `(tile + 2)` for each cell: 27% more than the source for tiles of 16, and it is the only copy on the GPU.
- Neighbour tiles of a layer use the **same** computed corner positions, not a centre and a half size, so there is no gap.
- Atlas sampler: nearest, or linear for `smooth`. No mip levels. A tileset with a side over 4096 pixels is refused with a warning.
- `AssetEvent::Modified` on the source writes the atlas again in place. So a saved PNG shows at once where Bevy watches files.

**Cost** (computed, not measured): 4 corners × 20 bytes + 6 indices × 4 = 104 bytes a tile. A room of 10,000 tiles is 1 MB; one of 96,000 is 10 MB in about 100 meshes, and the camera draws the few that it sees. The record is 16 bytes a tile. Meshes are built once, behind the cover.

## What must not be drawn twice

Three owners can draw one piece of ground: the block's flat look or tile (`spawn_block`), the theme skin (`lay_room_terrain`), and the paint. The rule:

> The default look comes first and is always there. Paint takes a thing over when the paint is on the screen and covers all of it.

So a missing tileset needs no code: the room keeps the look that it has today, and the log names the file.

1. `spawn_room_visuals` puts `PaintFootprint` on each visual that paint can replace: a `Solid` or `OneWay` block with no `art_color` and no lock wall (`is_lock_wall_block`), the earth and turf of a surface chain, a ladder. It is `Rect { min, size }` or `Line(Vec<Vec2>)`, in room pixels.
2. When a room's paint becomes ready, `take_painted_ground` makes one bit for each cell of the finest grid that a `Ground` tile covers. A footprint is covered if each of its cells is. For a line, test the cells 4 px below the line, each 8 px.
3. A covered visual gets `PaintedOver { surface: Option<TerrainSurface> }`, `Visibility::Hidden`, and its `TerrainSurface.kind` becomes `TerrainSurfaceKind::Cover`. That kind means "a wall that is drawn its own way": the theme skin draws nothing on it and puts no trim on its neighbours. The room's skin is laid again by its own change detection.
4. `Only`: each footprint is taken, covered or not. `Under`: none is. `Back`, `Front` and parallax layers never take anything.
5. A thing with `EntityArt` keeps its art.

This is the method of `RemovedBlockVisual` in `sync_removed_block_visuals`, and the two work together: a block that breaks and comes back is still painted over.
**Not taken:** water (it moves; paint its bed on a `back` layer), doors, structures, hazards, props and actors.
**Rule for authors:** paint only ground that stays. A tile over a brick that breaks stays when the brick is gone. Give such a thing its own picture (`Object`, or an entity's art).

`DebugVizPlugin` (F1) draws the collision over all of it, so a person sees where paint and truth differ. LDtk's own grid view does the same in the editor.

## Parallax layers

A layer with a factor is placed for each camera, so it cannot be shared by two views. The pattern is `ParallaxLayerVisual`: `app.follow_each_view::<PaintedParallax>()`, and a system beside `sync_parallax_layers` that reads `ViewSights`.

- One entity and **one mesh** for the layer, with no chunks. The per-view copy copies one entity, not its children, and both use one mesh handle.
- In render space, from the middle of the room: `offset = (camera - room_middle) * factor`. Factor 0 moves with the world, 1 stands still on the screen. With `scales`, the size about the middle is `1 - factor`.
- **From memory of LDtk, not checked:** the sign, and that LDtk scales by `1 - factor`. Compare one room with the editor before the commit.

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

### 1. Read and record

`LdtkTile`, `LdtkDefs`, `resolve_paint`, `RoomPaint`, conversion, `painted_ground`. In the same commit:

- Put `"uiFilterTags": ["editor"]` on `CollisionArt`, `WaterArt`, `ClimbableArt` in `mary_o.ldtk` and on `Terrain`, `Track` in the three Sanic maps (`game/ambition_map_assets`, a submodule: commit there and move the pointer), with the canonical writer `edit/ldtk_canonical.py`.
- Make `edit/editor_art.py` and `terrain.py` in `tools/ambition_ldtk_tools/ambition_ldtk_tools/` write that tag, else the next run of the generator takes it away.

**Test** in the tests of `conversion/mod.rs`: a map of two levels in one area with a `Tiles` layer above the entities, an auto layer with a flip and a layer offset, and an `editor` layer. Expect 2 layers, the right `place`, and one tile at its exact room pixel.
**Done when** each of our rooms has an empty `RoomPaint`.

### 2. Draw the ground

`painted_tiles.rs` with `Ground`, the atlas, the chunks, the hold and the card view branch. Until step 3 a painted room draws the block below the paint; that is already right for full tiles.
**Test:** a unit test of the atlas (2 tiles of 2 × 2 pixels: the border repeats the edge) and of one chunk (corners of two neighbours are equal). In `fixtures/external_consumer`: its `build.rs` writes a tileset PNG, one room is a small LDtk text, and the test finds `PaintedMesh`.
**Done when** a capture of that room in both views shows the tiles with no line between them, also at zoom 1.37.

### 3. Paint takes over the default look

`PaintFootprint`, `take_painted_ground`, the three values of `painted_ground`.
**Test:** the same room: a covered block is hidden, a block with one bare cell is not, and with a wrong image name no block is hidden and no cover stays up.

### 4. Behind, in front, parallax

`Back` and `Front`; then parallax as a second commit. **Test:** a unit test of the place from the order and the tags. In the fixture with two views, a parallax layer has two places.

### 5. The starter map and the tools

Needs step 6 of the [public entry point](public-entry-point.md) (the library). This step adds only the map; the rest of `examples/starter` is step 11 there.

1. `tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/targets/tiles/starter_tileset.py`, like `town_tileset.py`: 16 px, one earth set with 47 blob tiles, one-way planks, a ladder, a back wall, 12 decor tiles. It goes to the library `ambition_starter` of the [public entry point](public-entry-point.md). No PNG in Git.
2. `python -m ambition_ldtk_tools world starter OUT.ldtk --tileset PATH` (in `world_init.py`): definitions only, one empty room of 40 × 23 cells. Layers from the top:
   `Foreground` (Tiles, tag `front`), the entity layers, `Decor` (Tiles, below them), `Collision` (IntGrid with auto rules), `Water`, `Climbable`, `Background` (Tiles, tag `back`). No entity definition of Ambition: only those of the engine's vocabulary and `Object`.
3. A map made by our tools has no auto tiles until LDtk saves it. `editor_art.py` already works them out for a layer; let `world starter` and `room` commands call the same function for each layer that has rules and no tag `editor`.
4. `world validate`: a warning for a tileset file that is absent. No warning for a tile on an empty cell: decor is normal.

**Done when** `examples/starter/worlds/cave.ldtk` is made by the command, opened in LDtk 1.5.3, painted, saved, and looks the same in the game.

### 6. Words

ADR 0015: status "implemented", the place rule and the four tags. `docs/recipes/ldtk-authoring.md`: half a page, "Paint a room". Delete the sentence there, if any, that tiles are not drawn.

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

In sequence: 1 (M), 2 (M), 3 (S), 4 (S + M), 5 (M), 6 (S). After step 2 a painted map already shows in a game. Steps 1 to 3 are what the starter needs.
Nothing here waits for `Part`; when `PartSet(Part::Terrain)` exists, the plugin goes into it.
