# Level authoring loop: inspect and edit rooms quickly, for people and agents

**State:** PROPOSED 2026-12-18. Gap analysis and phases; no phase is selected.
**Related:** [LDtk authoring and world tools](ldtk-authoring-and-world-tools.md)
(owns LDtk schema, typed references and semantic operations),
[authoring tool survey](authoring-tool-survey.md),
[tooling layout and Ambition Editor](tooling-layout-and-editor-consolidation.md),
[inspection and workbench](inspection-diagnostics-and-workbench.md).
**Background research:** [level editors for humans and agents](../../related-work/level-editors-for-humans-and-agents.md)
(2026-12-18): existing editors, LLM authoring evidence, generated-plus-manual patterns.

## Goal

A person or an LLM agent can find a room, see it as the game draws it, change
its layout, gameplay entities, props and dressing, and check the result in the
game, in seconds per step. Each object in a room has one owner, and the
tools say which one.

## What exists (measured 2026-12-18 unless marked)

| Surface | Covers |
| --- | --- |
| 20 LDtk worlds, 618 rooms | Layout, collision cells, gameplay entities, props (`Prop`, 691 in fantasy alone) |
| 31 Python room generators | Of 618 live rooms at map `dbe5729`: 450 generator-recorded and not LDtk-owned, 163 LDtk-owned, 5 neither (`<world>.generated.json`; the raw 485/164 record counts include 31 overlaps and 5 removed rooms) |
| Scene Composer recipes | Scenery cards for 109 rooms (`room_scenery.json`), written to `<world>.scenery.json` by `scenery apply` |
| Content library data | Parallax themes (135 in use), scenery backdrops, room dressing images |
| Ambition Editor (web) | Browse worlds and rooms, room SVGs, a read-only "as placed" room view; edits only room music and cast |
| LDtk tools CLI | `entity query/probe/move/add/set-field`, `intgrid paint`, `room view/describe/render`, `level regenerate/adopt`, `validate`, `diff semantic` |
| Game tools | `capture_scene` (GPU build), headless room geometry JSON, LDtk hot reload |
| LDtk editor | Room pictures and entity pictures (`scripts/regen/editor_pictures.sh`), labels on their own layer |

## Gaps

**G1 — Four owners per room, and no per-object answer.** Collision may come from
a generator, a prop from LDtk, a card from a recipe and the sky from library
data. A hand edit to a generator room blocks its regeneration (`area create`
refuses while the room differs from its record) until the edit moves into the
script or the whole room is adopted, which stops its generator. Neither the
web editor nor LDtk says, per object, where to make a change.

**G2 — Props and cards are two dressing systems with two editors.** Props are
LDtk entities (Decoration, Structure, Enclosure; optional `scenery_depth`).
Cards are Scene Composer placements in a study, not in the room. Moving a
house is an LDtk edit; moving the hill behind it is a recipe edit plus
`scenery apply`. The room view that shows both is read-only.

**G3 — No fast, game-accurate view of a room.** The LDtk picture is one
flattened camera. `room render` draws collision and boxes, not art. The game's
look needs `capture_scene` (a Cargo build and a GPU) or the running game.

**G4 — The live loop stops at the primary world (reasoned from code).** Hot
reload watches `sandbox.ldtk` and its card file only; an edit to fantasy or
frontier while the game runs does not reload. A recipe edit also needs `scenery
apply`, and a generator edit `level regenerate`, before anything reloads.

**G5 — The web editor cannot edit a room.** The semantic CLI operations exist
but have no UI: no select, move, add or delete of entities, props or cards
over a picture of the room, and no collision paint.

**G6 — The agent loop is many stateless steps.** Each command reparses a large
world file. There is no one call that applies a batch of edits, validates only
what changed, renders before and after images, and reports a semantic diff.
Validation prints 43 to 118 warnings per world, so a new problem is hard to see.

**G7 — Checks cover parts of the look.** `scenery check/audit` covers cards
against recipes and floating feet; four Hobford rooms are out of date with their
recipes and nothing outside `scenery check` says so. No check finds a prop
standing in the air or hidden behind a card.

## Proposed phases

**A0 — Decide the owner of each object kind.** A table with one owner per kind:
collision, doors and exits, gameplay entities, props, cards, backdrop. The open
question is props: keep them as LDtk entities, or make decorative props
Scene Composer cards placed in the room, so dressing has one editor.
Structure and breakable props stay gameplay entities either way.

**A1 — Ownership report.** `room owners --level R` and the web room page list
each object with its owner and the command or file that changes it, from the
generated records, LDtk, the card file and library data. Cheap, and needed by
every later phase.

**A2 — One room model.** A read-only service, cached per file stamp, returns a
room as data and as layers: backdrop, cards, collision, entities with their
pictures, labels. The web editor, the agent CLI and the LDtk pictures read it.
It reuses `room_geometry`, `room view` and `editor_pictures`; it does not
reimplement conversion (the game's preparation stays the authority).

**A3 — Edit props and dressing on the room.** In the web editor, select, move,
add and delete props and cards over the room picture. Each edit is written
by its owner: an LDtk entity operation, a recipe operation followed by
`scenery apply`, or, for a generator room, a spec patch or an explicit adopt.
Every save shows the semantic diff.

**A4 — Live game loop.** Watch every world and card file, apply recipe edits
automatically, and let the editor send the running game to a room and capture
it. A capture from the running game replaces the flattened approximation when
one is available.

**A5 — One agent command.** `room edit --ops batch.json --render out/` applies a
batch in one transaction, validates against a recorded baseline so only new
issues print, and writes before and after renders and a semantic diff as JSON.

**A6 — Godot gate.** After A0 to A3, decide on evidence: rooms that are mostly
cards, curves and portals, or edits made more in our tools than in LDtk, favour
moving the room editor to Godot. Cards already live outside LDtk, which a move
needs.

## Design study (selected 2026-12-18)

Write two real rooms, a generator frontier street and hand-tuned Hobford, in a
draft room file, and run the same edits against a **baseline** of today's
owners and tools: prepared LDtk edits, semantic diffs, validation against the
pre-edit state, and a small generator-side override file. Compare manual steps
and survival under regeneration. The study must also show:

- LDtk import as a three-way merge (the export the human edited, the current
  source revision, the edit): disjoint edits merge, an edit of the same field
  by two writers is a named conflict, and a rejected import leaves the human's
  file untouched;
- identity through ordinary editor actions: a hand-added entity and a
  duplicated keyed entity get new keys while the original keeps its key, state
  and references; a generated object identified only by its LDtk iid keeps its
  state when moved.

Background: [level editors for humans and agents](../../related-work/level-editors-for-humans-and-agents.md).
A decision to change room ownership is taken here, on the study's evidence.

## First measurement

Before A3, time today's loops on one room each: move a prop, move a card,
repaint a ledge in a generator room, and see each change in the running game.
Record the step count and seconds; A1 to A5 are judged against them.
