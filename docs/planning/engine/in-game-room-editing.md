# Edit LDtk layout and scenery together with F11

See [the other F11 tools](in-game-authoring.md) for lighting, atmosphere,
routines, encounters, sound, dialogue and playtests.

**Built** (2027-01-01). Native LDtk 1.5.3 opened maps that this editor saved and saved them again with the same rooms. Two sound sources were recorded together from the output of the game. Start with the [current editor](../../recipes/editing-a-room-in-the-game.md).
The editor decision is in [LDtk authoring](ldtk-authoring-and-world-tools.md#decisions).
The game, web editor and agents use the same operations. LDtk owns layout.
Keep generated scenery cards out of the LDtk editor. Do not add a second
room format, a Rust world writer or a model benchmark.

## Resume the F11 work

Start with the [controls and startup procedure](../../recipes/editing-a-room-in-the-game.md).
Read [the other seven tools](in-game-authoring.md#implementation-and-next-checks)
before extending the panel. The numbered tasks below give the acceptance
criteria. They are built and checked in the game, but for what the top of this page names.

| Work | In the repository | Next action |
| --- | --- | --- |
| Layers and paint | `895051a2b` and `1784554ad` expose source boxes, layer values and bounds. The brush uses the selected grid. It shows the cells and stays active. A paint failed in each generated room that had another override. This is corrected. Erase, and Water and Collision at one place, are checked with Undo on a copy of the maps. | Keep layers with offsets read-only. |
| Platform group | `729047afc` moves a ledge with selected props and individual card copies. The binding stores the residual offset after the fit. A shelf that is a prop over painted cells takes the cells along. | A moving platform shows its route and the box at each end. A move takes its path, loop anchors, riders and picture along (`platform_routes.py`). A drag of a cross moves one point of a route, and the points of other routes at that place (`move_point`). **Ctrl+click** adds and removes a point (`RoomEditor::reshape`). **Take what stands on it or holds it** uses contact (`source::touch`): no file states a support. Other props and cards follow by distance. |
| Template rooms | The editor edits the template of a room that a `RoomSource` makes (`RoomSource::template_of`, `RoomSet::authored_room`), so Hylbert's hotel and the shifting wing can be edited in place. | The panel says whether other rooms are made from the template (`RoomSource::is_sole_copy`). The hotel has no last room, so there is no count. |
| Draft | F11 closes the panel and keeps the draft, and each room keeps its own (`RoomEditor::enter`). The words of a sign go with it and are edited on it (`words.rs`, `sign_text.py`). The pointer goes through the camera that draws the view (`view_lens.rs`). **Save all rooms** saves each of them (`rooms.rs`). Moves, depth, removals and copies of any selection are shown in the game and saved as one edit (`room_editor/draft.rs`). The box of a scenery card is where the perspective view shows it. | New props, characters, cards and ledges and the strokes of the brush are in the draft too. A new card is of this room alone (`own_cards`). All entity types but exits move, and residents, pots, pickups, plants, doors and shrines show it at once. A save of three levels of one room, and its Undo, are checked in `central_hub_complex`. A new resident, a copy of one, painted ground and new ledges are drawn by the code of the game (`stills.rs`). Lights, sounds, marks and triggers wait in the draft with their fields, and the room is lit and heard with them (`lamps::drafted`). |
| Review and Undo | `eb2427322` stages a layout and refit together. `0ea0ad96d` checks source revisions and request IDs. | Another program that saves the map between two saves of the panel: the save is refused once, the map is read again, the draft stays, and the next Save goes on top (checked in the game). A lost reply is asked again by its request (`/api/dress-answer`, checked on the server alone). A map that the game refuses is said at the top of the panel with the reason, and **Load it again**. A door that an edit made dead is such a reason (`RoomSet::dead_exits`); the reload looked for words that the warning no longer had. A save and a review name what art in front now hides, and a body with no floor (`dressing.concerns`). |
| Entities | `1784554ad` and `0ea0ad96d` use source IIDs, scalar definitions, size limits and inbound links. | Checked on a copy: clear a nullable field, regenerate an edited room with no change, and move a paired exit from each side. No map has a nonzero pivot. Enum fields are lists. The panel lists the scripts, conversations and data that name the id of an entity (`room_model.mentions`), and a save that renames or removes it says which files still name the old one. |

**The ledge group is checked in play** (2027-01-01, on a copy of the maps). `well_market_canopy` in `fantasy_brackenford` moved 64 px with the stall
that holds it: two objects of the map changed, the player lands on it and jumps up through it, and Undo gives back the same files. `meadow_approach_4` in
`intro_high_meadow` moved 16 px on each axis with its turf, two plants, the hut, its smoke and door, and the dog. The crag and the hill stay, the
player stands at both ends, a fresh fit changes nothing, and Undo gives back the same files. **Select what stands on it** in the Scene tab takes them
(`RoomEditor::standing_on`), for painted ledges too.

**Code locations.** Start at `crates/ambition_dev_ui/src/room_editor.rs`
and its `source`, `layers` and `review` modules. Follow `/api/dress` in
`tools/ambition_editor/asset_index/server.py` to `dressing._plan`,
`areas.by_level` and `room_overrides.apply_level`. Keep the Mara Town
transfer in this writer. Use a private level copy before a change.
The editor checks direct entity references and exact gameplay keys.
A string in a script can still refer to an object. Do not assume a
complete reference graph. Check the cost of scanning worlds on selection.

**Tile decision for task 7.** Defer a manual art brush until a room
needs one. The workshop and lane have no manual Tiles layer.
`ambition_platformer2d_ldtk/src/paint.rs` resolves both `gridTiles` and
`autoLayerTiles` into room paint. The renderer draws the layers in
`ambition_render/src/rendering/painted_tiles.rs`. Edit the input grid
for derived tiles. A manual art brush still needs the round trip below.

## Save and unsaved changes

**Delivered in `1fbef78ea6`.** F11 shows Saved, Unsaved changes
or Saving. Save and Ctrl+S send the current entity fields and room fields
in one request. All edits are a draft until Save, but for a point of a route that is added or taken out.
Keep one writer in flight. A failed write must not leave a move in the
server cache. The paired exit test in `test_dressing.py` retries the same
move after a refusal. Undo checks for external changes first.

See [the editing recipe](../../recipes/editing-a-room-in-the-game.md).
Check keyboard focus, field undo and redo, Cancel, Discard and reopen
in the live editor. If a reply is lost, inspect the source before retry.
Keep the file owner visible when a future selection spans both sources.

## First delivery — tweak one place in play

Keep the same camera, selection and undo stack as the author switches
between terrain, platforms and decorations. LDtk owns the geometry.
Scene Composer owns the composition. Full authoring can stay in the
source tools. A future game editor can reuse these operations.

1. **Qwen4** — Do task 1 for Collision and platform instances first.
   In `survey`, include the source rectangles for `OneWayPlatform` and
   `MovingPlatform`. Use the source IID and start position. A running
   platform can be far from its start. Show its path and distinguish
   fixed carts from ordinary ledges. Inspect its actual path fields
   before enabling a translation. Keep scripted or linked parts that
   lack a safe translation visible and read-only.
2. **Qwen4** — Reuse Collision paint for solid terrain. Add a drag
   tool for a one-way ledge with a visible top and width. Use the
   same entity as `ledge` in `tools/ambition_ldtk_tools/specs/district_kit.py`.
   Use task 5 for moves and the add path in task 6 for this type only.
   Check that a body can jump up through it and land on it. Check that
   a solid stroke stops the same body from below.
3. **Lead** — Extend `Drag`, `preview_move` and `send_move` to build one
   proposal. Let the author select the platform, then include or drop
   individual props and cards from the same view. Show explicit support
   links first. Proximity can suggest a selection but cannot establish
   a link. Distinguish an attached prop, a fitted card and a distant
   object visible through the gap. Apply one room displacement from
   the primary selection. Project each result at its own depth. Do not
   divide the same screen delta by each child's scale. Keep each
   child's depth and paint order. Resolve fitted children once in
   task 3. Do not also give them the parent's manual offset.
4. **Lead** — Use task 4 to save the group. Keep the preview through
   correction, cancellation or confirmation. Test one ledge, its trim,
   a fitted plant and an unrelated hill. Move the ledge one grid step.
   Inspect from both sides and at two zoom levels. Walk it, undo once,
   reopen, and regenerate. The hill stays fixed and the other parts
   retain their contact points. A CLI batch must give the same result.

Stop here for the first delivery. Other grids, the generic field panel,
arbitrary groups of cells and tile art do not block it. The numbered
tasks below specify the shared work and later extensions.

## How large is the job?

| Work | Size | Reason |
|---|---|---|
| Select an existing IntGrid and paint a rectangle | Small | The model already reads the layers. The writer accepts the layer name. The panel selects only Collision. |
| Pick more authored entities and edit their fields | Medium | The writer already edits entities. The game lists a subset of the compiled room. Source identity, references and typed fields need care. |
| Preview a layout edit and refit local scenery safely | Medium to large | Refitting exists. The fast save, preview, overrides, undo and game reload must agree about the affected files. |
| Edit arbitrary LDtk artwork tiles | Separate, possibly large | A tile index is different from a collision value. Verify rendering and persistence before building a palette. |
| Move arbitrary regions of cells, entities and cards | Built | `RoomEditor::select_box`: the cells in the box are one object of the draft (`Kind::Ground`), and the save writes them as strokes. |

Use the first delivery order above. The fourth row starts
with a feasibility check. The first usable editor does not depend on
tile set painting, free rotation, a new renderer or replacing LDtk.

## What moves today?

- The map submodule holds `<world>.ldtk`, `<world>.scenery.json` and the room rows (`room_scenery.json`). A Save of a room
  writes no other repository (`test_a_room_edit_writes_only_the_maps_repository`): `_keep_sky` states the room's present sky depth
  in its row, where a moved card would change the file of the skies.
  [The adapter](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/ldtk/scenery_file.py)
  attaches cards by level identifier and local coordinates. The
  [game loader](../../../crates/ambition_platformer2d_ldtk/src/scenery_file.rs)
  also reads them. Moving a whole room on the world map preserves local
  placement. Moving a floor or entity inside it does not carry a card.
  A rename or change of world needs an [identity review](room-inspection-and-relocation.md).
- [Room bindings](../../../game/ambition_map_assets/ambition_content/room_scenery.json)
  select a recipe and placement rules. The resolver can use an origin,
  a fitted floor, support under individual cards, clipping, exclusions
  and room dimensions. A refit can change the number of cards. A fixed
  origin does not exclude all terrain effects. The resolver decides.
- [F11](../../../crates/ambition_dev_ui/src/room_editor.rs) already
  moves objects, edits fields, duplicates and deletes, adjusts card
  depth, paints Collision and supports undo. Building moves can carry
  doors. Side exits can move their partners. These are specific relations.
  `move_card` edits a recipe, potentially for many rooms. `hide_card`
  uses the local exclusion list. A repeated card's `@n` suffix identifies
  a copy in the room.
- The [server](../../../tools/ambition_editor/asset_index/server.py)
  calls `dressing.fast_apply` for an ordinary save. The CLI, preview and
  [script fallback](../../../scripts/regen/dress.sh) also use
  [dressing.py](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/dressing.py).
  Both preparation paths use `_stage_recipe_ops` to choose rooms to dress.
  Layout alone does not select one. A reload can show the old cards over
  a new floor. A room without a binding can have generator-owned cards,
  ordinary props or both. Never infer a recipe from a prop name.

**Reproduction at `010d3fd2b5`.** In `intro_hobford_lane`, the saved
76 cards differed from the 83 produced by a fresh fit. In a memory copy,
first fit the original room. Paint Collision value 1 in the pixel rectangle
`[1200, 1152, 1600, 128]`. No card moved on paint. After a second fit,
`east-rock-spur` moved from y 846 to 767. A smaller stroke at
`[1600, 1216, 640, 64]` had no effect on the fit. These are observations,
not permanent expected coordinates. Do not apply either stroke to the
shipped room.

## Work order and assignment

Give Qwen4 one bounded assignment at a time. Read the linked implementation
first. Reuse a capability if it has landed since this plan. For each
change report the room, owner, operation, actual files changed, checks
run and remaining limits. Use isolated fixture copies for writes. Place
temporary history and output **outside** the live maps and recipes.
When a task needs a new operation, implement its preview, fast save,
generator replay and undo together before exposing it in the panel.

### 1. Expose the source layers and inspect the gap — Qwen4

1. Start at `room_model.room` in
   [room_model.py](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/room_model.py).
   Reuse `layers.collision` for all IntGrids, `entities`, `labels`,
   `cards`, owner and overrides. Inspect `room_owners.py` and
   `room_relationships.py` before adding queries. Keep large cell
   arrays out of the global palette. Fetch the active layer on demand.
2. Extend `dress_palette` and the game's palette reader. Return source
   layer identity, type, grid, extents, offsets and value names from
   the loaded world. Show the selected layer, owner, room and revision.
   Show which cards have a recipe, how many rooms share it and which
   cards belong to a generator. Keep labels distinct from cards.
3. Verify `intro_wake_room` (fixed wall, valley cards and water loops),
   a room without a recipe,
   `intro_hobford` (origin), `intro_high_meadow` (follow floor)
   and one shared recipe found in the binding table. Compare the list
   with native LDtk and the game. A filtered or hidden layer must
   remain in the source. This task writes no room files.

### 2. Paint the chosen IntGrid — Qwen4

1. In `RoomEditor`, `paint_section`, `grid`, `point`, `paint_rect`
   and the drag overlay, replace the fixed Collision selection with the
   active layer. Keep Collision as the initial selection when present.
   Use each layer's own IDs, grid size, bounds and offsets. Erase is 0.
   Clear the brush on a layer or room change. Show the current value
   under the pointer. Ignore input captured by the panel.
2. Send the existing operation, for example
   `{"op":"paint","layer":"Water","value":0,"rect":[32,48,16,16]}`.
   The rectangle is in room pixels. Convert the origin once. Verify the
   convention in [intgrid.py](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/edit/intgrid.py).
   If offsets are unsupported, show that layer as read-only until the
   shared conversion handles it. Never substitute another layer or
   silently use a default grid for a missing definition.
3. Reuse `_layout` → `cells` →
   [room_overrides.apply_level](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/room_overrides.py).
   Validate the layer and value at the operation boundary. Check how
   each layer reaches the game. Start with Collision and Water. Add
   Climbable and Structure where supported. A gesture gives one
   operation batch and one undo. A canceled or empty stroke writes nothing.
4. Check one click, a reverse drag, a boundary, zoom and pan, erase,
   a second grid size, and two layers at the same spot. Verify the
   untouched CSV, actual footing or water response, undo and regeneration.
   Keep this first change local. Show that the scenery has not been
   evaluated until task 3 is available.

### 3. Resolve dependencies once and preview a refit — lead

1. Factor a common planner from `prepare` and `_fast_apply`. Expand
   exits and building doors, identify all touched rooms and source
   owners, then stage layout before resolving any cards. Reuse
   `dressing.redress` and [scenery.py](../../../tools/ambition_ldtk_tools/ambition_ldtk_tools/scenery.py).
   Use the same fit, ground, exclusion, backdrop and superseded-prop
   rules as `scenery apply`. Never implement the fit in Rust.
2. Compare three versions by placement ID including copy suffixes.
   **A** is the saved sidecar and backdrop. **B** is the current recipe
   on unchanged layout. **C** is the same calculation on staged layout
   and proposed edits. Show A→B as existing drift, B→C as the edit's
   effect, and A→C as the actual write. Include additions, removals,
   movement, depth, crop, coverage, backdrop and changes to LDtk fields
   or props. Preserve unrelated rooms and the source recipe on a local
   refit. Show missing art, orphan references and unchecked cues.
3. Resolve only affected rooms on preview or stroke completion. Cache
   unchanged inputs. Do no fitting per frame, per mouse sample or
   during ordinary play. If A equals B, include necessary local refits
   in the proposed save. If A differs from B, show the difference
   before replacing it. Offer a reviewed refit, keep the layout with
   scenery explicitly pending, or cancel. For a generator-owned card,
   name its generator and show the supported regeneration route.
4. For a shared recipe, list the affected rooms **before** the write.
   A local floor change must not rewrite the shared recipe. For a local
   card move, use an existing per-room transform if one exists. Otherwise
   defer that action until a local transform or recipe fork has explicit
   ownership and undo. Never convert a local drag into a global edit.
5. Offer the same comparison after an external LDtk save and on reopen.
   For an already saved layout, use the last known layout as B only
   when available. Otherwise report saved versus resolved with unknown
   cause. Do not claim the last stroke caused all drift. Check the
   generated-room ownership status before overwriting hand edits.
6. Prove the lane example, a stroke with no effect, an existing drift,
   an excluded copy, an unrelated shared consumer and a room without
   cards. A second refit on unchanged input must produce no changes.

### 4. Save, reload and undo one revision — lead

1. Trace `send`, the worker, `read_replies`, `Fetched`, the server's
   `/api/dress` and `_ask_the_game_to_reload`. Keep the script fallback
   on the same planner. If the source palette is unavailable, show how
   to start the server. Disable edits that need the missing data.
2. Give each request a room, revision and request ID. Include the
   actual inputs to the plan in the revision. Check the map, sidecar,
   overrides, generator record, bindings and recipes. Invalidate
   `dressing._working` and the room model when any relevant input
   changes. An LDtk file stamp alone cannot detect a recipe edit.
   Recheck under the writer lock before publication. If a source changed,
   retain the proposal and ask for a fresh preview. Do not replay a
   relative move automatically after a timeout. Check the saved result.
3. Use one `dressing.Stage` and one history entry for all affected
   files. Prepare and validate all outputs first. Individual file
   replacements can succeed separately. Save recovery data before the
   first replacement. Restore earlier writes on failure, including
   removal of files created by the failed save. Detect an interrupted
   save on reopen. Undo must detect a later external edit before it
   restores a file. Preserve unrelated edits.
4. Coalesce file notifications for the batch. Publish the complete
   room revision to the game only after the last write. Keep the
   previous playable revision until collision, entities and art are
   ready together. Distinguish saved, loaded and reload failed in the
   panel. Allow a retry of the reload alone. A late reply must not
   replace another room's palette or clear newer edits. Discard
   removes the preview without changing the saved room.
5. Exercise one mixed save and undo across a restart. Inject a failure
   on the second replacement. Check all files and live state. Also try
   an external save during preview, a lost reply, a room change and a
   failed reload. Compare the fast path and CLI on identical copies.

### 5. Inspect, move and edit simple entities — Qwen4

1. Start with one existing light or label. Use the source layer and
   entity IID for selection. List authored objects even when the game
   does not draw them. Show the pivot, box, layer, type, optional
   gameplay ID and fields. Use the existing selection cycle for overlaps.
   Check a nonzero pivot and layer offset. Do not treat a runtime spawn
   or a scenery card as a source entity.
2. Extend the panel's `Kind` handling from the source definitions.
   Read the world's field types, defaults, nullability, enum values
   and limits. Start with scalar fields. Keep unsupported data visible
   and read-only. Preserve unknown fields and untouched instances.
3. Reuse `move_prop` and `set_prop` by IID where supported. Trace
   `_layout`, `room_overrides.apply_level` and the LDtk tool's
   `edit/entity_edit.py`, `edit/entity_layer_rules.py` and
   `edit/set_field.py`. Validate against the selected world's definitions
   in Python. Keep reference edits and size changes for task 6.
4. Move one of two identical objects. Set a field, clear a nullable
   field, reject an invalid value and undo. Reopen in LDtk and the
   game. Confirm the other object and its IID did not change. Repeat
   on a generated room after regeneration.

### 6. Extend creation, resize and references — lead, then Qwen4 by type

1. Inventory the existing `AddKind`, `add_prop`, duplicate, remove
   and `move_exit` paths. Add only missing operations to the common
   writer and override replay. Use legal layers, definition defaults,
   size limits, pivot, grid and permitted resize axes. Save dimensions
   as instance dimensions. Keep a stable new IID through replay.
2. Resolve references before clone, ID change or removal. Check both
   LDtk entity references and gameplay IDs across registered worlds.
   Show inbound links and the proposed edits. Generate distinct IDs
   for copies. Remap internal links in a copied group. Keep external
   links explicit. Leave a destructive operation unavailable if its
   reference type cannot yet be resolved.
3. Keep the existing building and door relation and paired exit move.
   Show all affected rooms. Move an explicitly selected door only
   once. Preserve intentional one-way links. Check the
   [connection rules](../../concepts/level-connections.md).
4. Give Qwen4 one supported type per change after the reference rules
   work. Verify create, resize, duplicate, remove, undo and regeneration
   for each applicable action. Run a real crossing both ways for a
   paired exit. Verify the destination and body position.

### 7. Decide whether to paint artwork tiles — separate investigation

The workshop and lane use 16 px IntGrids for Collision, Water, Structure
and Climbable. They also have entity layers. Neither has a manual Tiles
layer. First identify a room that needs individually selected artwork.

1. Trace a manual tile from LDtk through
   `crates/ambition_platformer2d_ldtk/src/project.rs` to a visible
   draw. Reading `gridTiles` does not prove the game draws them.
   The bulk conversion in `edit/tile_paint.py` is not a brush.
   Distinguish manual tiles, derived `autoLayerTiles` and terrain
   drawn by the game from collision. For derived art, edit its input.
2. If needed, prove one manual tile survives save, reload, undo and
   regeneration. Account for tileset UID, atlas spacing and padding,
   source rectangle, flips, offsets, stacking and erase. Verify that
   changing art alone leaves collision intact. If rendering is missing,
   scope that work separately before adding a palette.
3. After independent selection works, consider a group move. Translate
   each selected source once, clear and paste overlapping cells from
   a snapshot, then resolve dependents once. Preview clipping and
   shared edits before publication. Do not shift every card in a room.

## Verification and finish

Use the [editor recipe](../../recipes/editing-a-room-in-the-game.md)
for startup. From the repository root, inspect a room without writes.

```sh
scripts/regen/scenery.sh check --room intro_high_meadow
scripts/regen/scenery.sh plan --room intro_high_meadow
git -C game/ambition_map_assets status --short
```

A check exit of 1 can indicate existing drift. Record it before editing.
Run the tool tests for the changed behavior in the LDtk tool environment
(`tests/test_dressing.py`, `tests/test_room_overrides.py`,
`tests/test_scenery_file.py`). Use the repository target storage check
before Cargo. Run `cargo check -p ambition_app` for panel changes.
For changed exits also run `python3 scripts/checks/check_world_graph_is_navigable.py`.
Check that filtered tests actually ran.

On the isolated map copy, use the LDtk tool's `diff semantic` against
the starting revision. Inspect sidecar, recipe, override and generator
record diffs separately. Open the result in native LDtk. In the game
use the medium quality profile and confirm it in the log. Capture the
same view before preview, after load and after undo. Walk the edited
surface and check support, seams and occlusion while the camera moves.
Record any unavailable check. Do not infer visual success from a file diff.

Close the full extension when tasks 1–6 pass for the supported layers and
entity types, the editor recipe names the limits, and ordinary external
LDtk changes can be reviewed without overwriting scenery. Record the
tile decision separately. No model evaluation or human playtest is
required to start or finish this work.
