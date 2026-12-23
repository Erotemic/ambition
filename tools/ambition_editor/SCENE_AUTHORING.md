# Scene Composer: one authoring workflow

Run from the repository root. Use registered **target IDs**, not source filenames.
The tool resolves renderer modules, dimensions, depth roles, anchors and animation
defaults. No index build or Cargo build is needed. Start here rather than looking
through individual generator implementations.

## Discover and inspect

```sh
python scripts/asset_inspector.py scene help
python scripts/asset_inspector.py scene list
python scripts/asset_inspector.py scene assets 'noodle water'
python scripts/asset_inspector.py scene asset noodle_water_wave_cap --out .agent/scene_previews/asset
```

Successful CLI results are JSON. The last command also writes `asset.png`.
Search results cover source-ready flat targets, not every published asset. Use
`asset` for exact dimensions when a search result has a null size. Registry
import failures are reported in search results. Do not guess unavailable IDs.

## Compose in one batch

Save this example as `/tmp/scene-batch.json`:

```json
{
  "create": true,
  "settings": {"camera": {"target": [0, 0], "view_height": 400}},
  "operations": [
    {"op":"tile_rect","id":"floor","target":"noodle_cistern_masonry_tile","pos":[-192,-128,0],"size":[384,64]},
    {"op":"place","id":"column","target":"noodle_sanctuary_rigatoni_column","pos":[-96,0,0],"scale":0.5},
    {"op":"snap","id":"column","support":"floor"},
    {"op":"liquid","id":"pool","material":"water","pos":[80,-64,20],"size":[128,64]}
  ],
  "preview": {"resolution":[960,540]},
  "write": false
}
```

```sh
python scripts/asset_inspector.py scene compose my_study --input /tmp/scene-batch.json --out .agent/scene_previews/my_study
```

Inspect `scene.png`, `depth.png`, `pick.png`, `report.json`, and `draft.json`
in the output directory. Fix the operations and rerun. Once satisfied, change
`write` to `true` and rerun. This saves the canonical recipe in
`tools/ambition_editor/scenes/my_study.json` after successful preview and support
validation. To edit a saved scene, use `create:false` and operations on its
existing card IDs. Do not recreate a saved scene by mistake.

Coordinates: X right, Y up, Z toward camera. Paint only breaks same-depth ties.
Default anchor is bottom center of the untrimmed sprite. Cards use `plane: "xy"` by default. Use `"xz"` for floors or ceilings, and
`"zy"` for side walls. Texture right and up are +X/-Z for XZ, and +Z/+Y for
ZY. The camera projects the plane. It does not rotate to face the camera.
`tile_rect` accepts the same `plane` field. It uses a texture-local
bottom-left anchor and exact multiples of the scaled logical tile size.
`liquid` uses center X and mean waterline Y, with exact width and depth. It
creates synchronized cap/body cards and clips the final tile. `snap` works on XY cards only. It uses
opaque pixels, sets the child's depth to the support depth, and records the
relationship. Moving a support moves its attached children. Detach before
setting an independent depth. Use `set` for ordinary edits, `remove` to delete,
and `settings` for the camera or light. `scene help` returns the exact operation
contract. Reported gaps and coverage apply to declared visual contacts only.

## Browser and advanced requests

```sh
python scripts/asset_inspector.py serve --kill --open
python scripts/asset_inspector.py scene render noodle_temple_cistern --out .agent/scene_previews/cistern
```

Open **Scene Composer** in the inspector, or link a scene directly:
`scene.html?scene=NAME`. A study lists the rooms it dresses.
`scene.html?room=WORLD/ROOM` shows a room's scenery as the game places it,
read from the room's SceneryCards (`room_geometry`), with the room's collision
outlined; it is read-only, since `scenery.sh apply` writes it. A world's map in
the inspector links to both. Select **Edit scenery with room collision** to
open the study with the room bounds and authored collision on the study's
play plane. Green lines mark the tops of one-way cell runs and platform
entities. The overlay stays with the draft as you move cards. Saves change the study, and the scenery command
applies the study to the room. **As placed** shows the result of the last
application, including any placement rules configured for that room.
Choose a saved scene, then Open. The browser draws
the scene itself (WebGL) from the server's `geometry`: each card's world
corners and frame, sent once per frame. Orbit (drag empty space or
Alt-drag), pan (Shift- or right-drag) and zoom (wheel) cost no round trip;
**Reset view** returns to the scene's camera. **Depth colours** tint each card
by its depth, blue far to amber near. **Flag unsupported feet** marks a card
whose foot rests on nothing at its depth: red when nothing behind it holds
the foot, orange (outline) when only ground more than 60 units behind it
does; it stands only for the authored camera. The list under the view
selects them. **Reference render** asks the server for the exact preview.
The server loads each frame once per process: restart it after source art
changes.
Search assets, place cards, select actual visible cards by clicking opaque
pixels (or select from the list), edit coordinates/depth, snap to support, hide
bands, rotate the camera, scrub animation time, and save explicitly. Undo edits
before save. The Agent operations panel accepts the same operation arrays as the
CLI; Copy draft JSON exports the draft. Front-view drag on XY cards changes X/Y, not Z. Use the position fields
for other planes.
Asset inspection shows a thumbnail, resolved properties and source link.
Restart the server after source changes.

For finer control, `scene request FILE` (or `scene request -` for stdin) accepts
one JSON request with `action` and arguments as listed by `scene help`. `open`
returns a document and revision; `edit` returns an updated draft without writes;
`render` is read-only; `save` writes the provided document if the revision still
matches (null only for a new scene). Browser requests are serialized within
the server; do not concurrently save from independent CLI processes. The CLI
batch is the recommended starting point for smaller models.

## Collision traced from a composition

A room built from a composition collides where its art says it does.
`python3 -m asset_index.scene_collision SCENE --plane Z --out FILE.json`
(from `tools/ambition_editor`) reads the cards of a plane and writes, in the
composition's coordinates: the opaque silhouette of each `--solid PATTERN`
card, the tread tops of each `--stair PATTERN` card, and the floor of each
`--deck PATTERN` card (`PATTERN:thickest` for a floor under a thinner bar).
A room generator lays its collision from the file; the Western capital's
wards are the example (`capital_wards.py`).

## Example and limits

`noodle_temple_cistern` follows the authored cistern bounds, four water pits,
three wheel positions, plumbing, upper gallery and Pesto Key recess. The editor
uses the `dry-gates` and `fixtures` bands to show the initial gate positions,
pipes and key. Exclude both bands from the room. The game supplies these
objects and moves the gates when a player turns a wheel.
This is a source-rendered **visual** editor: no collision editing,
simulation, or asset publication. A saved composition reaches a room as its
`SceneryCard`s through `room_scenery.json` and `scripts/regen/scenery.sh`
([room scenery](../../docs/systems/parallax-backgrounds.md#spatial-scenery-cards)). Solid meshes and arbitrary image
paths belong to the existing offline preview tool, not this interface.
The inspector reports missing adapters instead of guessing. To expose a custom
prop generator, declare `SCENE_ASSETS = {target_id: {'size': (w,h)}}` and
`source_frame(target, row, index, density=1)` returning `(PIL_image, logical_size)`;
optional `idle_frames`, `frame_ms`, `auto_loop` metadata control idle animation.
Ordinary registered PropArt and supported animation specs need no new adapter.
