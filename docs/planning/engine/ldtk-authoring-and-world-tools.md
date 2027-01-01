# LDtk authoring and world tools

**State:** the tools are in use. Small items are [open](#open-work). **Scope:** LDtk as a spatial backend that an agent can operate,
and the tools that edit rooms. LDtk lowers to the backend-neutral world IR
([ADR 0021](../../adr/0021-authoring-backend-agnostic-world-ir.md)). It is not
the runtime model. The [work queues](../queues/README.md) select work. The
in-game editor has [its own page](in-game-room-editing.md).

## Current authority

| Need | Owner |
| --- | --- |
| Lower editor data to world IR; read one world for all callers | `ambition_platformer2d_ldtk` |
| Commands: rooms, entities, cells, validation, diff | `tools/ambition_ldtk_tools` ([README](../../../tools/ambition_ldtk_tools/README.md)) |
| One read-only room model for the tools | `room_model.py` (`room show`) |
| Owner and edit route of each object | `room owners` (`room_owners.py`) |
| A batch of edits with validation, render and diff | `room edit`; `dress` in the web editor ([Scene Composer](../../../tools/ambition_editor/SCENE_AUTHORING.md)) and F11 in the game |
| Edits that survive the regeneration of a generated room | `<world>.overrides.json` (`room_overrides.py`) |
| Field contract between the editor and the converters | `ldtk_entity_contract.json`, pinned in both directions |
| Level roster survival | `scripts/checks/check_authored_levels_survive.py` |
| Meaning of a moving platform | `AuthoredPlatformMotion::classify` |

The `.ldtk` file is the truth. A spec in `tools/ambition_ldtk_tools/specs` is
only the input that first authored a level.

### One owner for each object

| Object | Owner | Edit route |
| --- | --- | --- |
| Room shell, cells, doors, entities, props, labels, camera zones | The room's generator, or LDtk when the room is adopted or was never generated | The generator and `level regenerate`, an override, or an LDtk edit |
| Scenery cards | The room's Scene Composer recipe, or its generator when no recipe dresses it | `scene` operations, then `scenery apply` |
| Backdrop | The room field, or the recipe for a derived `scenery_<room>` backdrop | As the room or the recipe |
| Editor pictures | Derived | `scripts/regen/editor_pictures.sh` |

## Decisions

- **No new editor** (2026-12-18). Use LDtk for layout and the web dressing page
  for dressing. Any other editor (Tiled, Godot) is only a view over the same
  operations. Trials of both returned edits through those operations. Look at
  this again when the missing tools of the page (tile painting, multiple
  selection, templates) cost more than a view does.
- **No layered room file** (2026-12-18). It cannot exist beside the room's
  generator without its own override layer, and then it is the present design in
  another file. Look at this again if stale LDtk saves keep occurring. Then
  record the world as the tools last wrote it, and make `level overrides
  capture` a three-way merge.
- `level overrides capture` refuses to replace a recorded override silently.
- One edit can write several files. Prepare all outputs, show them, and let the
  game adopt one complete revision or none. State when an edit changes a recipe
  that other rooms share.
- The tools do not classify motion or walk traversal. They show the authored
  fields, and the engine diagnoses. A Python copy of the precedence rule would
  drift.

### L4.1 — prepare the complete edit before writing source

An edit prepares one normalized candidate for the dry run and for the commit.
Validation runs with the source's context before any write. The commit checks the
source, the validation inputs and the destination. A failure leaves the world and
its backup unchanged. The command keeps source links, and writes nothing when the
bytes match. An external editor does not take the tool's lock.

## Move rooms between worlds

A valid world file does not show where the next edit will go. A generator, a
record or a second pass can still write to the old world. Before a move, put a
short table in the change description, with one row for each room ID. Start with
`room show`, `room owners` and `room relationships`. Search the main checkout
and the map submodule for the IDs. Follow each generator to its write paths.

| Record for each ID | Question to answer |
| --- | --- |
| Pack, world file, map group and area aliases | Where does the game load and display this room? |
| Layout owner, generator, fingerprint and overrides | What can recreate or overwrite it? |
| Scenery recipe and external card count | Which source owns the look? |
| Incoming and outgoing zones, gates and entity references | Which links can cross files? Which objects must move together? |
| Registration, roster baseline and relevant gameplay checks | What else must change or run? |

Mark each dependency **move**, **keep** or **resolve**. Do not add a lint or a
second catalog for the table. `world move-levels` moves the rooms with their
ownership records, overrides and external scenery. Never rewrite arbitrary
script text or bless the entire roster in a move. Then cross each changed link
both ways in the game.

No plan depends on a model benchmark (Jon, 2026-12-19). Check the tools, the
files and the game directly.

## Open work

- **Refuse a malformed point.** `KinematicPath` points and `SurfaceChain`
  polylines are strings (`"10,20; 30,40"`), and `parse_points` skips a bad point
  in silence. First refuse it, with the level and the entity. An editor-native
  point value can come later.
- **One report of all bad references**, with the level, entity, field and
  expected target. Path preparation is owned by
  [PATH1](kinematic-world-objects.md#path1--prepare-one-spatial-path-law).
- **`room inspect ROOM_ID`**, before the next large move. One command gives the
  table above as text and JSON, with disagreements first. For each exit, compare
  the shared span of the two openings and not their centers. Show a deliberate
  one-way door or a dialed gate as such.
- **Generators.** A district generator runs a selected room together with its
  later steps and shows its candidate before the room record changes.
  `generator_survey.py` runs generators on the live worlds and restores them from
  Git. Do not run it in a shared working tree.

Not selected: one declarative schema for each authored entity, and authored nouns
that a game adds with no edit of the engine. World IR must not depend on editor
metadata. Use a ramp only where a continuous grade has a purpose
([ECP](environmental-collision-profiles.md)). Curves wait for a selected scene
([decision aid](curved-surfaces-and-local-gravity.md)).

## Acceptance

From a task in plain language, an agent can inspect the room, find the
vocabulary, plan and apply the change through a semantic operation, validate each
reference, and show a semantic diff and a render. It does not edit LDtk JSON by
hand or read the converter.

## Forbidden regressions

- A second room format, or a second writer of a world.
- Per-field shared ownership of one object, or a record that is reset to hide a
  hand edit.
- A separate editor validator that disagrees with the game's preparation.
- An authored field that reaches the runtime without a consumer.
- A level that leaves the roster without an explicit `--bless`.
