# Level authoring loop: inspect and edit rooms quickly, for people and agents

**State:** DONE 2026-12-18. Delivered: the Hobford dressing
operation, A0–A6, the generator overrides, the design study (room file not
promoted) and the editor gate (no new editor).
**Related:** [LDtk authoring and world tools](ldtk-authoring-and-world-tools.md)
(owns LDtk schema, typed references and semantic operations),
[authoring tool survey](authoring-tool-survey.md),
[tooling layout and Ambition Editor](tooling-layout-and-editor-consolidation.md),
[inspection and workbench](inspection-diagnostics-and-workbench.md).
**Background research:** [level editors for humans and agents](../../related-work/level-editors-for-humans-and-agents.md)
(2026-12-18): existing editors, LLM authoring evidence, generated-plus-manual patterns.

**Commands:** the "What exists" table is the state before this plan. The phases'
commands (`room owners`, `room show`, `room edit`, `dress`, `level overrides`)
exist now; each phase's *done* note names them.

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
village, are out of date with their recipes, and nothing outside
`scenery check` reports it. No check finds a prop standing in the air or hidden behind
a card.

## Proposed phases

Order: A0 first; A1 is a prerequisite for A2–A5, because each reads its
ownership data; A6 follows A0–A3. The first deliverable below comes before A1.

**A0 — Decide the owner of each object kind.** A table with one owner per kind:
collision, doors and exits, gameplay entities, props, cards, backdrop. The open
question is props: keep them as LDtk entities, or make decorative props
Scene Composer cards placed in the room, so dressing has one editor.
Structure and breakable props stay gameplay entities either way.
*Done when:* the table is in this plan, and every object kind in the 618 rooms
maps to exactly one owner.

**A0 decided 2026-12-18.** Props stay LDtk entities with the room's owner;
dressing gets one editor through the shared apply operation, not through one
data system. Moving 2,700 props (Decoration mixed with Structure and breakable
ones) into cards costs more than it saves while the room-file study is open.

| Object kind | Owner | Edit route |
| --- | --- | --- |
| Room shell (size, fields), cells, doors and exits, gameplay entities, props, labels, camera zones | The room's owner: its generator script, or LDtk when adopted or never generated (`generated_record.owner`) | Generator: edit the script, then `level regenerate`. LDtk: the LDtk editor or `entity`/`intgrid` commands |
| Scenery cards | The room's Scene Composer recipe (its `room_scenery.json` row), or the room's generator when no row dresses it | `scene` operations, then `scenery apply --room R`; or the generator |
| Backdrop | The room field `parallax_theme` or `backdrop` (the room's owner); a `scenery_<room>` backdrop is derived from the room's recipe by `scenery apply` | As the room, or the recipe |
| Editor pictures (LDtk room background, entity `picture`) | Derived; nobody authors them | `scripts/regen/editor_pictures.sh` |

Census (`room owners --census`, 2026-12-18): 630 rooms (the 618 Ambition rooms
and 12 demo rooms), 0 unowned objects. The layout edit route is blocked
(HAND-EDITED) in 90 rooms.

**A1 — Ownership report.** `room owners --level R` and the web
room page list each object with its owner and the command or file that changes
it, from the generated records, LDtk, the card file and library data.
*Done when:* for any room, every object is listed with one owner and one edit
command or file, and objects with no owner are reported as errors.
**A1 done 2026-12-18:** `room owners --level R [--format json]` and
`--census` (`ambition_ldtk_tools/room_owners.py`); the editor's room panel
lists owners from `/api/room-owners`. Unowned objects exit 1 and are named.

**A2 — One room model.** A read-only service, cached per file stamp, returns a
room as data and as layers. The layer list follows A0's decision; with props
kept as LDtk entities it is backdrop, cards, collision, entities with their
pictures, labels. The web editor, the agent CLI and the LDtk pictures read it.
It reuses `room_geometry`, `room view` and `editor_pictures`; it does not
reimplement conversion (the game's preparation stays the authority).
*Done when:* the web editor, the agent CLI and `editor_pictures` read rooms
only through it, and a second read of an unchanged room is served from cache.
**A2 done 2026-12-18:** `ambition_ldtk_tools/room_model.py` (`room show --level R
[--format json]`). `room show`, `room view`/`describe`, `room owners`, `dress`, the
web editor (`/api/room-model`, the owners panel, Scene Composer's room reads) read
rooms through it; `editor_pictures` takes its editable copy from it. A second read
of an unchanged room returns the cached model (test: `test_room_model.py`).

**A3 — Edit props and dressing on the room.** In the web editor, select, move,
add and delete props and cards over the room picture. Each edit is written
by its owner: an LDtk entity operation, a recipe operation followed by
`scenery apply`, or, for a generator room, a spec patch or an explicit adopt.
Every save shows the semantic diff.
*Done when:* moving a prop and moving a card in the same room each take one
action in the web editor, and both edits survive the room's regeneration.
**A3 done 2026-12-18:** the room panel's *Dress this room* opens `dress.html`: the
room picture with cells, props, entities, cards and labels as layers; drag to
move, Delete to remove, click to add a prop or card, fields as JSON. Each edit
is a `dress` operation sent to `/api/dress` and applied at once (or queued and
previewed). Measured in headless Chromium on `intro_hobford`: a prop drag and a
card drag each applied in one action (the card in 13 s), and `level regenerate`
kept both (no change). Rechecked once the room was current with its recipe:
a pot dragged 682 → 586 and a tree card 1853 → 1933 (one drag each), both
unchanged by `level regenerate`, the room still its generator's. That check
found the page drawing cards in file order, so a far mountain's outline lay
over a near tree and took its drag; cards are drawn far to near now. Cells
are painted by dragging a rectangle with a chosen value (G5). The edit of a generator room goes through the
**overrides** a generator keeps (`<world>.overrides.json`, `room_overrides.py`):
move, set, remove, add and cell edits applied when the generator records the
room, with a moved entity keeping its iid.

**A4 — Live game loop.** Watch every world and card file, apply recipe edits
automatically, and let the editor send the running game to a room and capture
it. A capture from the running game replaces the flattened approximation when
one is available.
*Done when:* an edit to any world or card file shows in the running game
without a restart or a manual command.
**A4 done 2026-12-18.** The game's world watch holds every world of the manifest
and each card file (it held the primary world only); the six world-reload
integration tests pass. A saved recipe re-dresses its rooms (`scenery apply`, run
by the editor on save). With world Auto-Apply on (developer controls), an edit
shows without a restart. The dress page's *Send the running game here* writes
`.agent/game_requests/goto_room.json`; a development build
(`game/ambition_app/src/dev/room_jump.rs`) proposes the jump as a mechanical
developer edit, so the rollback timeline's owner admits or refuses it before
the simulation advances, and publishes it as `Departure::leave(Destination::Room)`,
the road a level's "go on" takes through the room transaction. In the room it
photographs the window and answers in `goto_room.status.json`. Measured: the
shipped app's session travelled from the sandbox hub to `math_cafe` on a request
(`a_tool_sends_the_running_game_to_a_room`). `dress --capture` still photographs a
room with `capture_scene` when no game is running.

Measured in the running game (2026-12-18; the development build in a window on
software Vulkan under Xvfb, started with `AMBITION_WORLD_AUTO_APPLY=1` at
`intro_hobford`): the editor's request photographed the room; `dress apply`
moved the village cottage and a pot, and the game reloaded its world 1 s
after the write, with no keypress or restart (the second photograph shows both
moved); `dress undo` reloaded it back in 1 s, and a third photograph shows the
room as authored. The editor also sends the game a reload request after every
dress apply and undo, so a game started without the variable takes the edit
too. Found on the way: `dress undo` restored files with their old modification
times, which the world watch did not see; it now writes fresh ones.

**A5 — One agent command.** `room edit --ops batch.json --render out/`
applies a batch in one transaction, validates against a recorded
baseline so only new issues print, and writes before and after renders and a
semantic diff as JSON.
*Done when:* a batch edit to a generator room applies in one call, prints only
issues new against the baseline, and writes both renders and the semantic diff.
**A5 done 2026-12-18:** `room edit --level R --ops batch.json [--render out/]
[--dry-run]` (`room_edit.py`). Measured on `math_cafe`: a prop move, a painted
ledge and an added prop in one call, 8 s; 0 new issues against the recorded
baseline (the world's own issues are not printed); renders and `diff.json`
written; `level regenerate` kept all three (noise-only diff). An edit pointing
`math_cafe`'s door at a room that does not exist printed exactly that one
error, not the world's 118 baseline issues (dry run). For G7, `dress`
and `room edit` report each touched prop's footing (the cells under it; "in
the air" when none) and whether a foreground card hides it, as for cues.

**A6 — Editor gate.** After A0–A3, choose editors by what each saves us from
building, not by room features. Requirement for any editor: its UI can be
replaced while the authored work, the edit operations and the game preview are
kept. Bounded trials, each judged in the running Bevy game:

- Tiled, for conventional tile, object and layer work: it has layer controls,
  object templates with per-instance overrides, and a scriptable writer.
- Godot, for card composition: the existing trial (`godot_scene_trial.py`)
  already exported a card move back into Scene Composer operations.

*Done when:* the decision and its evidence are recorded in this plan.

**A6 decided 2026-12-18: no new editor; LDtk for layout, the web dressing page for
dressing, and any other editor only as a view over the same operations.** The
requirement holds: four surfaces wrote rooms through the same `dress`
operations, owners, checks and renders, with no change to what they write.

- The web editor (`dress.html`) and agents (`room edit`), above.
- **Tiled** (1.12.2, headless under Xvfb; `tiled_trial.py`): a room exported as a
  Tiled map (picture, entities with fields as properties, cards locked,
  Collision as tiles) came back unedited as no operations after Tiled re-saved
  it. An edit through Tiled's script API (move, delete, add, a 6-cell ledge)
  came back as 9 operations, which `room edit` wrote with 0 new issues (dry run).
  About 200 lines bought Tiled's layer controls, templates and scripting as a
  view. Not adopted now: it is a fourth file for an author to keep in step,
  and it does not draw cards at depth or Ambition's pictures.
- **Godot** (4.6.2 headless; `godot_scene_trial.py`): a card moved in the trial's
  `study.tscn` exported as one Scene Composer `set`, and `room edit` wrote it to
  the recipe and re-made the room's 128 cards (0 new issues, dry run). Building
  the project took 5 s and the first import 6 s. Keep it for depth composition
  trials only.

What a new editor would save us from building is layer controls and gizmos;
both are thin over the room model and the operations, so the web page grows
instead. Revisit when the page's missing tools (tile painting, multi-select,
templates) cost more than a Tiled view does.

## First deliverable: one Hobford room genuinely dressable (selected 2026-12-18)

Make `intro_hobford` dressable with the existing editors (Scene Composer for
cards and backdrop, LDtk for layout and props), behind one preview-and-apply
operation that the web editor and agents share. Judge the result in the
running Bevy game.

**Tasks.**

1. Move a prop against a collision surface.
2. Change the position or depth of an existing background layer.
3. Check that foreground art leaves a gameplay cue visible as the camera moves.
4. Save, undo, and reopen the room.

Each step shows which source file it edited and which revision the game is
displaying.

**One apply for the whole change.** `scenery apply` can replace a room's
cards, remove superseded props, change room fields and write backdrop recipes,
and it writes the world file and the backdrop file in sequence. The game reads
cards through the world watcher and backdrops through the content library, so
an automatic apply can show mismatched results. The operation must therefore:

- prepare every affected output together and show what will change;
- have the preview adopt one successful revision, or none;
- say when an edit changes a shared recipe rather than this room. The
  `frontier_western_capital_overview_study` recipe dresses 11 rooms and
  `frontier_western_capital_generic_lobby_study` 17, so a drag that looks local
  can change many rooms.

**Edges meant to be hidden.** Some dressing art is drawn on the assumption
that another piece covers one of its edges: the cut bottom of a hill, the root
line of a tree, the top of a hanging drape. A placement that exposes such an
edge looks broken, and nothing in the asset says which edges must stay
covered. The
[scenery edge-visibility audit](../game/scenery-edge-visibility-audit.md)
(`dev/experiments/scenery-edge-audit/`) calibrated the per-kind metadata
for it: an `attach` band (the seam that must meet ground or cover), a `probe`
(the side and distance to look for that cover), and `edges` (regions whose
exposure is measured), kept for now in its `annotations.json` sidecar. The
audit samples cameras across the room and classifies each placement as
attached, floating but concealed, floating and visible, or never on screen.

No asset carries this metadata yet; it is authored as the dressing work meets
each kind. In this deliverable:

- the first time a kind is placed or moved in a dressing pass, its hidden edges
  and attach band are annotated (in the sidecar until the audit's schema moves
  into `prop_sheets.ron`), and the annotation is part of the same change;
- the preview runs the edge audit on the cards the edit touched and marks any
  exposed hidden edge on the render, alongside the foreground-cue check;
- an agent placing a kind reads its annotation before choosing a position, so
  it can put a hill's cut edge behind cover the first time;
- a kind with no annotation is reported as unchecked, not as passing.

Measured starting state (2026-12-18): the room's card file holds 83 cards,
which Scene Composer's "as placed" view shows over a flat background colour;
`scenery plan` would write 80, and `scenery check` reports the room stale. Its
game backdrop comes from a separate recipe.

**Delivered 2026-12-18** (`scripts/regen/dress.sh`, `ambition_ldtk_tools/dressing.py`):
`dress preview|apply|undo|show --room R --ops OPS.json`, the operation the web
editor (A3) and agents share. Run on `intro_hobford`:

1. A pot moved and rested on the floor (`move_prop`, `snap_to_floor`; seen in the running game, A4): "rests
   on Solid".
2. A cloud and a mountain moved deeper (`move_card`): the recipe changed, the
   room was re-dressed (83 cards to 80, its stale state brought current), and
   the sky backdrop's depth followed the deepest card.
3. Cue check, as a player walks past each cue, against the cards' published
   art: one cue covered, the "down to downtown" bottom-edge exit, hidden by the
   front shelf from a low camera (a candidate for review, not confirmed in play).
4. Apply wrote recipe, annotations, world, card file and backdrops together as
   revision `20261218T151807-f00467008f4f`; `--capture` photographed the room
   in the game (capture_scene on software Vulkan) from those files; `undo`
   restored every file byte for byte; `show` reopened the room as authored.

The mountain's kind got its first edge annotation in the same change, and the
edge audit ran on the staged room: base covered or attached at every sampled
camera. The cloud's kind has none and is reported unchecked. The game's
loader now ignores `editor_art/` pictures (it had been decoding all of them).

## Design study: room file against today's owners (selected 2026-12-18)

**Rooms.** Two real rooms: a generator-made frontier street (the frontier
world) and `intro_hobford` (Hobford, the fantasy world's village).

**Pinned baseline first.** Before scoring either design, pin the rooms and
recover a verified generator baseline in scratch copies, keeping genuine hand
edits. On 2026-12-18 a migration bug made 441 generator rooms read as
HAND-EDITED; the fingerprint fix restored 360 matches, but 90 still differ,
including all 58 reported in frontier before the migration and three Hobford
rooms edited since. A refusal caused by stale bookkeeping must not count
against either design.

**Edits.** On each room: move a prop, deactivate a prop, move a card, change a
background layer's depth, repaint a ledge, add an entity by hand, then change
the generator so a building appears or disappears and regenerate. One task
crosses a room boundary: move a linked edge exit and check both sides in play.

**Two designs, same tools.** Both designs get the same operations, preview and
validation, so the comparison measures the source format and not tool quality:

1. *Room file:* a draft layered room file.
2. *Today's owners:* LDtk, the Scene Composer recipe and a small generator-side
   override file, behind the same operations. Scene Composer already shares its
   card operations between browser and CLI; start there.

**Scoring.** Per design: the work to keep edits through regeneration, to
diagnose a conflict, and to extend the model with a new kind of object.
Solo editing is measured on repeated tasks; agent editing by whether the
intended result comes out of the same operations.

**The room file must also show:**

- LDtk import as a three-way merge of the export the human edited, the current
  room-file revision, and the edit. Disjoint edits merge. Two writers editing
  the same field of the same object is a named conflict. A rejected import
  leaves the human's LDtk file untouched.
- Identity through ordinary editor actions. A hand-added entity gets a new key.
  A duplicated keyed entity gets a new key, while the original keeps its key,
  saved state and references. A generated object identified only by its LDtk
  instance id (iid) keeps its saved state when moved.

**Small-model check.** A small model (for example a Qwen model) makes the same
edits through each design from the written instructions alone. Record which
edits it completes, and where it fails.

Promote the room file only if it keeps real edits, or makes new authoring
tasks substantially easier, once both designs have the same tools. That
decision is taken in this plan.

**Results 2026-12-18** (`intro_hobford` and `frontier_main_street`; every file
restored after each design; measured on this VM).

*Pinned baseline.* Both rooms read `generated`, and `level overrides capture
--dry-run` showed each generator remakes its room with 0 overrides
(`intro_hobford`'s HAND-EDITED was stale bookkeeping and is re-recorded). Of
the rooms that read HAND-EDITED that morning (90), the causes found were
bookkeeping, now fixed: the recipe's `backdrop` field counted as a hand edit
(24 rooms), records naming their script without the map repository's prefix
(17 frontier rooms), and room fields that overrides could not hold (5 barrow
rooms; now a `field` override). Census of the 65 rooms left (`level overrides
capture --dry-run` on each): 58 are stale records (the generator remakes the room
exactly); 6 hold genuine LDtk edits that overrides reproduce (`boss_lobby`, a
field set; five barrow rooms, `darkness`); `hall_of_characters` has no recorded
generator (its generator is not a district `make_rooms` script). The 64 that
reproduce were then recorded (`capture`), so regeneration keeps their edits.

| Edit (both rooms) | Design 2: today's owners + generator overrides | Design 1: room file |
| --- | --- | --- |
| Move a prop, delete a prop, paint a ledge, add a prop, move a door, move a card, deepen a card | 1 command (`room edit`), 34–50 s | 4 commands (`export`, `apply`, `compile`, and `dress` for the cards), 23–27 s |
| Regenerate the room | every edit kept; noise-only diff | refused: the compiled room reads HAND-EDITED, so the room file must become the room's owner (and its generator stops) or keep an override layer of its own |
| A person moves a prop in LDtk | 1 command (`level overrides capture`), kept through the next regeneration | 2 commands (`import`, then `compile`) |
| An agent and a person move the same prop | was: the LDtk value silently replaced the agent's override. Now: capture names the change to a recorded override and writes nothing without `--replace-overrides` | a named conflict (`base`, room file, LDtk values); nothing written, the LDtk file untouched |
| A new kind of object | a new override op (the room `field` op: about 20 lines, its test, and capture) | a new room-file section, its compile and its merge rule |

Identity, as the study asked: the override layer keeps a moved generated
object's iid through regeneration (matched at its generator position), and a
removed one gives back its uids; the room file's three-way import keeps a
hand-added entity's key, gives an LDtk duplicate its own `id` while the
original keeps its key and id, and keeps a moved object's key
(`test_room_file.py`, `test_room_overrides.py`). The door move validated with
0 new issues, and was walked in play both ways: `a_door_leads_both_ways`
takes the player through the Hobford cottage door and back out beside it,
passing with the door as authored (x 470) and moved by `dress` (x 518).

*Small-model check* (Claude Haiku as the small model, from the commands' help
alone, dry runs only, on `frontier_main_street`; the world and recipe files were
checked unchanged after): with `room edit` it did all five edits (prop move,
delete, add, ledge, card move); with the room file, four (cards are not in
the prototype; it followed the help to `dress`). Where it had to guess, the
help now says: rect and offset units (room pixels), that a card edit
re-dresses every room of its recipe, that a dry run still writes renders,
and `room show` lists card ids. Card edits now print what moved. The semantic diff no longer pairs a
removed and an added prop of one kind as one changed prop where iids are kept
(it had misled the model).

*Qwen check* (2026-12-18; Qwen2.5-3B- and 7B-Instruct, 4-bit, on CPU through
llama.cpp, in a turn-by-turn harness that runs one command per turn with dry
runs enforced; the world files were checked unchanged after). Neither model
completed the five edits: the 3B did 1 of 5 with `room edit` (the prop move)
and 0 with the room file; the 7B wrote a fully correct batch for `room edit`,
which reached the tool only after the harness was fixed to stop saving its
next command into the file, and the run was stopped before it finished.
Where they failed: they did not look up iids with `room show` (they named
props by kind), passed JSON inline, put options before the room file's
action, and stopped when a dry run was mentioned. The tools now take inline
JSON, name props by kind or name, report bad JSON as a message, and accept
options in either order. Not yet measured: a full 7B run with the fixed harness.

*Decision: the room file is not promoted.* It does not keep real edits better:
as a whole-room source it cannot coexist with the room's generator, and once
it holds an override layer it is design 2 in another file. It does name
conflicts better; that is taken into design 2 as capture's refusal to change
a recorded override silently. Revisit if stale LDtk saves keep happening:
then record the world as the tools last wrote it, and make capture a
three-way merge against it, as the prototype's import does.

## First measurement

Before A3, time today's loops on one room each: move a prop, move a card,
repaint a ledge in a generator room, and see each change in the running game.
Record the step count and seconds; A1–A5 are judged against them.

Measured 2026-12-18 on this VM (software Vulkan, debug `capture_scene`; every
change reverted afterwards):

| Loop | Room | Commands | Seconds | Note |
|---|---|---|---|---|
| A. move a prop | `math_cafe` | `entity move`, capture | 3.9 + 13.8 = 17.7 | the room then reads HAND-EDITED, so regeneration is blocked |
| B. move a card | `intro_hobford` | `scene compose` write, `scenery apply`, capture | 13.9 + 6.5 + 16.4 = 36.8 | three tools; the recipe edit reaches the game only after `apply` |
| C. repaint a ledge | `math_cafe` | edit `PAINT` in `make_specs.py`, `level regenerate`, capture | 27.9 + 9.7 = 37.6, plus finding coordinates in a 2,000-line script | the only path that keeps regeneration |
| Dress tool | `intro_hobford` | `dress apply --capture` (prop + two cards + backdrop + annotation) | about 58, mostly capture | one command; props in generator rooms still block regeneration |

A capture costs 10–16 s here; the authoring steps cost 4–28 s. The step
count, not the seconds, is what A3 and A5 must shrink: each loop needs a
different tool, and only the slowest path (C) keeps the room regenerable.
