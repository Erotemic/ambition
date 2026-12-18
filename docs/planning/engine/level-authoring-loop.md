# Level authoring loop: inspect and edit rooms quickly, for people and agents

**State:** PROPOSED 2026-12-18. Gap analysis, phases, and a selected design
study; no phase is selected.
**Related:** [LDtk authoring and world tools](ldtk-authoring-and-world-tools.md)
(owns LDtk schema, typed references and semantic operations),
[authoring tool survey](authoring-tool-survey.md),
[tooling layout and Ambition Editor](tooling-layout-and-editor-consolidation.md),
[inspection and workbench](inspection-diagnostics-and-workbench.md).
**Background research:** [level editors for humans and agents](../../related-work/level-editors-for-humans-and-agents.md)
(2026-12-18): existing editors, LLM authoring evidence, generated-plus-manual patterns.

**Commands:** every command in the "What exists" table exists today. Commands
in the phases are marked *(proposed)* and do not exist yet.

## Goal

A person or an LLM agent can find a room, see it as the game draws it, change
its layout, gameplay entities, props and dressing, and check the result in the
game. Each object in a room has one owner, and the tools say which one.
Smaller models must be able to do this too: the room format and the tool
interface are judged by whether a small model completes the study edits, not
only a frontier model.

Measurable form: one command per object change, and each change returns its
semantic diff, the issues new against a recorded baseline, and a render.

## What exists (measured 2026-12-18 unless marked)

| Surface | Covers |
| --- | --- |
| 20 LDtk worlds, 618 rooms | Layout, collision cells, gameplay entities, props (`Prop`, 691 in the fantasy world alone) |
| 31 Python room generators | Of 618 live rooms (map revision `dbe5729`): 450 generator-recorded, 163 LDtk-owned, 5 neither. Records: `<world>.generated.json` |
| Scene Composer recipes | Scenery cards for 109 rooms (`room_scenery.json`), written to `<world>.scenery.json` by `scenery apply` |
| Content library data | Parallax themes (135 in use), scenery backdrops, room dressing images |
| Ambition Editor (web) | Browse worlds and rooms, room SVGs, a read-only "as placed" room view; edits only room music and cast |
| LDtk tools CLI | `entity query/probe/move/add/set-field`, `intgrid paint`, `room view/describe/render`, `level regenerate/adopt`, `validate`, `diff semantic` |
| Game tools | `capture_scene` (GPU build), headless room geometry JSON, LDtk hot reload |
| LDtk editor | Room pictures and entity pictures (`scripts/regen/editor_pictures.sh`), labels on their own layer |

## Gaps

**G1 — Four owners per room, and no per-object answer.** Collision may come from
a generator, a prop from LDtk, a card from a recipe and the sky from library
data. A hand edit to a generator room blocks its regeneration: `area create`
refuses while the room differs from its record. The edit must move into the
generator script, or the whole room must be adopted into LDtk. Adoption stops
the room's generator. Neither the web editor nor LDtk says, per object, where
to make a change.

**G2 — Props and cards are two dressing systems with two editors.** Props are
LDtk entities (Decoration, Structure, Enclosure; optional `scenery_depth`).
Cards are Scene Composer placements in a study, not in the room. Moving a
house is an LDtk edit; moving the hill behind it is a recipe edit followed by
`scenery apply`. The room view that shows both is read-only.

**G3 — No fast, game-accurate view of a room.** The LDtk picture is one
flattened camera. `room render` draws collision and boxes, not art. The game's
look needs `capture_scene` (a Cargo build and a GPU) or the running game.

**G4 — The live loop stops at the primary world (reasoned from code).** Hot
reload watches `sandbox.ldtk` and its card file only. An edit to another world,
such as `fantasy.ldtk`, while the game runs does not reload. A recipe edit also
needs `scenery apply`, and a generator edit needs `level regenerate`, before
anything reloads.

**G5 — The web editor cannot edit a room.** The semantic CLI operations exist
but have no UI: no select, move, add or delete of entities, props or cards
over a picture of the room, and no collision paint.

**G6 — The agent loop is many stateless steps.** Each command reparses a large
world file. There is no one call that applies a batch of edits, validates only
what changed, renders before and after images, and reports a semantic diff.
`validate` printed 43 to 118 warnings on each of the three worlds checked
(history, fantasy, math; 2026-12-18), so a new problem is hard to see.

**G7 — Checks cover parts of the look.** `scenery check/audit` covers cards
against recipes and floating feet. Four rooms of Hobford, the fantasy world's
village, are out of date with their recipes, and nothing outside `scenery
check` reports it. No check finds a prop standing in the air or hidden behind
a card.

## Proposed phases

Order: A0 first; A1 is a prerequisite for A2–A5, because each reads its
ownership data; A6 follows A0–A3.

**A0 — Decide the owner of each object kind.** A table with one owner per kind:
collision, doors and exits, gameplay entities, props, cards, backdrop. The open
question is props: keep them as LDtk entities, or make decorative props
Scene Composer cards placed in the room, so dressing has one editor.
Structure and breakable props stay gameplay entities either way.
*Done when:* the table is in this plan, and every object kind in the 618 rooms
maps to exactly one owner.

**A1 — Ownership report.** `room owners --level R` *(proposed)* and the web
room page list each object with its owner and the command or file that changes
it, from the generated records, LDtk, the card file and library data.
*Done when:* for any room, every object is listed with one owner and one edit
command or file, and objects with no owner are reported as errors.

**A2 — One room model.** A read-only service, cached per file stamp, returns a
room as data and as layers. The layer list follows A0's decision; with props
kept as LDtk entities it is backdrop, cards, collision, entities with their
pictures, labels. The web editor, the agent CLI and the LDtk pictures read it.
It reuses `room_geometry`, `room view` and `editor_pictures`; it does not
reimplement conversion (the game's preparation stays the authority).
*Done when:* the web editor, the agent CLI and `editor_pictures` read rooms
only through it, and a second read of an unchanged room is served from cache.

**A3 — Edit props and dressing on the room.** In the web editor, select, move,
add and delete props and cards over the room picture. Each edit is written
by its owner: an LDtk entity operation, a recipe operation followed by
`scenery apply`, or, for a generator room, a spec patch or an explicit adopt.
Every save shows the semantic diff.
*Done when:* moving a prop and moving a card in the same room each take one
action in the web editor, and both edits survive the room's regeneration.

**A4 — Live game loop.** Watch every world and card file, apply recipe edits
automatically, and let the editor send the running game to a room and capture
it. A capture from the running game replaces the flattened approximation when
one is available.
*Done when:* an edit to any world or card file shows in the running game
without a restart or a manual command.

**A5 — One agent command.** `room edit --ops batch.json --render out/`
*(proposed)* applies a batch in one transaction, validates against a recorded
baseline so only new issues print, and writes before and after renders and a
semantic diff as JSON.
*Done when:* a batch edit to a generator room applies in one call, prints only
issues new against the baseline, and writes both renders and the semantic diff.

**A6 — Godot gate.** After A0–A3, decide on evidence: rooms that are mostly
cards, curves and portals, or edits made more in our tools than in LDtk, favour
moving the room editor to Godot. A move to Godot needs cards to live outside
LDtk; they already do.
*Done when:* the decision and its evidence are recorded in this plan.

## Design study (selected 2026-12-18)

**Rooms.** Two real rooms written in a draft room file: a generator-made
frontier street (the frontier world) and a hand-tuned Hobford room.

**Edits.** The same set of edits is made on each room: move a prop, deactivate
a prop, move a card, repaint a ledge, add an entity by hand, then change the
generator so a building appears or disappears and regenerate.

**Two paths.** Each edit is made twice:

1. *Room file:* through the draft room file and its operations.
2. *Baseline:* through today's owners and tools: prepared LDtk edits
   (`--dry-run`, then `--in-place`), `diff semantic`, validation against the
   pre-edit state, and a small generator-side override file.

**Output.** A table with one row per edit and path: the manual step count, and
whether the edit survives regeneration.

**The room file path must also show:**

- LDtk import as a three-way merge of the export the human edited, the current
  room-file revision, and the edit. Disjoint edits merge. Two writers editing
  the same field of the same object is a named conflict. A rejected import
  leaves the human's LDtk file untouched.
- Identity through ordinary editor actions. A hand-added entity gets a new key.
  A duplicated keyed entity gets a new key, while the original keeps its key,
  saved state and references. A generated object identified only by its LDtk
  instance id (iid) keeps its saved state when moved.

**Small-model check.** A small model (for example a Qwen model) makes the same
edits through each path from the written instructions alone. Record which edits
it completes, and where it fails.

A decision to change room ownership is taken in this plan, on the study's
evidence.

## First measurement

Before A3, time today's loops on one room each: move a prop, move a card,
repaint a ledge in a generator room, and see each change in the running game.
Record the step count and seconds; A1–A5 are judged against them.
