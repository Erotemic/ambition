# The room editor in the game (F11)

**State:** built (2027-01-01), for layout, scenery and the other tools. Manual tile art is not
built, by decision. Native LDtk 1.5.3 opened maps that this editor saved and saved them again with
the same rooms. How to use it:
[editing a room in the game](../../recipes/editing-a-room-in-the-game.md).

The editor decision is in [LDtk authoring](ldtk-authoring-and-world-tools.md#decisions). The
game, the web editor and agents use the same operations. LDtk owns layout. Do not add a second
room format, a Rust world writer or a model benchmark.

## Rules

### Sources and writers

- Keep generated scenery cards out of the LDtk editor. Scene Composer owns the composition.
- A Save of a room writes one repository, the map submodule
  (`test_a_room_edit_writes_only_the_maps_repository`). `_keep_sky` states the room's present
  sky depth in its row, so that a moved card does not change the file of the skies.
- The panel, the scripts and the web editor use one planner (`dressing.py`, `/api/dress`).
  The fit of scenery is never written again in Rust.
- A new operation needs its preview, its save, its override replay and its Undo together.
- Cards attach by level identifier and local coordinates. A move of a room on the world map keeps
  them. A move of a floor does not carry a card: the fit or a group move does. A rename or a
  change of world needs the [dependency table](ldtk-authoring-and-world-tools.md#move-rooms-between-worlds).
- A shared recipe dresses many rooms. List the rooms before a write. A local drag never becomes
  an edit of the recipe: a moved copy keeps its offset in its own room, and a new card is of that room
  alone (`own_cards`).
- Exits move with their partners, and doors move with their building. These are specific
  relations. Do not infer a recipe or a support from a name. No file states a support:
  **Take what stands on it or holds it** uses contact (`source::touch`).
- A layer with an offset is read-only. Edit the input grid for derived tiles.
- The editor checks direct entity references and exact gameplay keys. It lists the scripts,
  conversations and data that name the ID of an entity (`room_model.mentions`). A string that a
  script builds can still refer to an object, so the list is not complete.
- A `RoomSource` room opens its template. The panel says whether other rooms are made from it
  (`RoomSource::is_sole_copy`).

### Save and unsaved changes

- All edits are a draft until Save, but for a point of a route that is added or taken out. Each
  room keeps its own draft, also when the panel closes (`RoomEditor::enter`).
- A moved part of a room with its ground is one object of the draft (`RoomEditor::select_box`,
  `Kind::Ground`), and the save writes it as strokes.
- Plants, doors, residents, pots, pickups and shrines show the draft at once. Lights, sounds,
  marks and triggers wait in the draft with their fields, and the room is lit and heard with them.
- One writer is in flight. One Save is one edit, and one Undo takes it back, also after a
  restart. A save of several levels of one room is one edit too.
- A failed write leaves no move in the cache of the server and keeps the draft.
- If another program saved the map, the save is refused once. The map is read again, the draft
  stays, and the next Save goes on top. A lost reply is asked again by its request
  (`/api/dress-answer`).
- The panel shows saved, loaded and reload failed separately. A map that the game refuses keeps the
  last playable room, with the reason and **Load it again**.
- A review shows what was out of date before the edit and what the edit changes. A save and
  a review name what art in front now hides, and a body with no floor (`dressing.concerns`).

### The other tools

- Keep the camera, the selection and the room when the author changes tools.
- Show the source file and the scope of each change. List the other users of a shared definition.
- **Lighting.** A new light shows before the save. Medium draws no placed light, and the panel
  says so. The renderer has no shadow switch for one lamp.
- **Atmosphere.** Weather and particle opacity are a preview. The haze scale is of the room.
- **Encounters.** An `EncounterTrigger` has no condition of its own. With no ID it opens the waves
  that have the name of its room.
- **Soundscape.** `SoundSource` instances drive spatial loops. `room_sounds` stops each loop of a
  room that no view is in, and it runs also when the game is left. The writer adds the definition to
  the world, and native LDtk keeps the placement. Two sources were recorded from the output of the
  game on a walk from one to the other: each is silent outside its range, they overlap between,
  and the mix does not clip.
- **Dialogue.** Conditions and commands are read-only. A preview writes nothing to the story.
- **Playtest.** A checkpoint holds every rollback resource, so a wave that is tried again has the
  same mobs. A reload or another room clears the points. A shared session has none. It works
  under the rollback session that the game keeps for one player. A trace has the whole input of
  each tick (`GameplayTraceFrame::input`), and `trace_replay` uses it. Files and effects outside
  the game are not restored.
- **Connections, poses and values** are built too: see
  [exits](../../recipes/editing-a-room-in-the-game.md#follow-an-exit),
  [poses](../../recipes/editing-a-room-in-the-game.md#look-at-a-pose) and
  [values](../../recipes/editing-a-room-in-the-game.md#tune-a-character).

## Where the code is

Start at `crates/ambition_dev_ui/src/room_editor.rs` and its modules. Follow `/api/dress` in
`tools/ambition_editor/asset_index/server.py` to `dressing._plan`, `areas.by_level` and
`room_overrides.apply_level`. Routines, encounters and dialogue use `room_editor/content.rs` and
`asset_index/room_content.py`. Tests: `test_dressing.py`, `test_room_overrides.py`,
`test_scenery_file.py` and `room_editor::playtest`. For changed exits, also run
`python3 scripts/checks/check_world_graph_is_navigable.py`. A trial on a copy of the maps writes no
source file (`scripts/dev/editor_trial.sh`).

## Open

- **Sound sources in rooms.** No map has a `SoundSource` yet. Place loops (a forge, a mill, the sea,
  machines) in the story rooms that need them.
- **Manual tile art** waits for a room that needs one. The renderer already draws `gridTiles` and
  `autoLayerTiles` (`paint.rs`, `painted_tiles.rs`). A brush must first prove that one tile
  survives save, reload, Undo and regeneration, with its flips, offsets and stacking, and that
  collision does not change.
