# LDtk authoring and world tools

**State:** open. **Scope:** LDtk as a spatial backend that an agent can operate,
and the tools that edit rooms. LDtk lowers to the backend-neutral world IR
([ADR 0021](../../adr/0021-authoring-backend-agnostic-world-ir.md)). It is not
the runtime model. The [work queues](../queues/README.md) select work. Room
inspection is owned by
[room inspection and relocation](room-inspection-and-relocation.md), and the
in-game editor by [in-game room editing](in-game-room-editing.md).

## Current authority

| Need | Owner |
| --- | --- |
| Lower editor data to world IR; read one world for all callers | `ambition_platformer2d_ldtk` |
| Commands: rooms, entities, cells, validation, diff | `tools/ambition_ldtk_tools` ([README](../../../tools/ambition_ldtk_tools/README.md)) |
| One read-only room model for the tools | `room_model.py` (`room show`) |
| Owner and edit route of each object | `room owners` (`room_owners.py`) |
| A batch of edits with validation, render and diff | `room edit`; `dress` in the web editor ([Scene Composer](../../../tools/ambition_editor/SCENE_AUTHORING.md)) and Shift+F11 in the game |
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

## Open work

### L1 — declarative authoring schema

Give each authored entity one source for its fields, editor types, defaults,
documentation, validation and lowering. Generate or reconcile the LDtk
definitions from it. World IR must not depend on editor metadata.

### L2 — typed references and native values

1. `KinematicPath` points and `SurfaceChain` polylines are strings
   (`"10,20; 30,40"`). Use an editor-native point value first; these have
   authored customers.
2. `MovingPlatform.path_id` is a string. Change it to an `EntityRef` in the same
   change that authors the first path-following platform (see
   [kinematic world objects](kinematic-world-objects.md#open-work)).

### L3 — report all references together

A candidate reports each unresolved or ambiguous path, mount, portal, loading
target, content ID and game noun in one pass, with the level, entity, field and
expected target. Path preparation is owned by
[PATH1](kinematic-world-objects.md#path1--prepare-one-spatial-path-law). An
attached component is not proof that a route works.

### L4 — tools for the author's intent

1. One operation adds a moving platform with its path; the room view shows the
   path, the direction, the speed and the mode, and marks fields that the mode
   does not use.
2. District generators run a selected room together with its later steps, such as
   ladder painting. Prefer `intgrid.climbable` in the spec to a later paint step.
3. A generator shows its candidate before an author updates the room record.
4. `generator_survey.py` runs generators on the live worlds and then restores
   them from Git. Move it to scratch outputs when generators accept a workspace.
   Until then, do not run it in a shared working tree.

### L5 — one diagnostic path

A hot reload uses the same preparation and diagnostics as a cold load, commits
only a valid candidate and explains a refusal.

### L6 — provider nouns

A game adds an authored noun with its schema, validation, lowering and
diagnostics without an edit of a closed engine switch.

### Candidates, not selected

- **Ramps.** Use a ramp only where a continuous grade has a purpose. Report
  protruding blocks, invalid joins and angles that the selected body cannot
  climb, from the native preparation
  ([ECP](environmental-collision-profiles.md)). Do not
  weld geometry silently.
- **Curves and local gravity.** Wait for a selected scene
  ([decision aid](curved-surfaces-and-local-gravity.md)). Then use one source
  recipe, a declared solid side and typed references. Render quality must not
  sample the collision again.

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
