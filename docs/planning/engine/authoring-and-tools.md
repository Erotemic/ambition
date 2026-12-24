# Agent-native authoring and tools

**State:** open.
**Doctrine:** [agent-native authoring](../../concepts/agent-native-authoring.md).
**Execution:** [the work queues](../queues/README.md); technique admission/bounds packets A11/A12
are in [the frontier](actor-monolith-work-frontier.md). The
[authored technique protocol](authored-technique-admission.md) owns their exact
support declaration, visitor, graph limits, clock semantics and activation gate.

## Goal

An author, including an LLM agent, can discover the engine's supported vocabulary,
inspect current content, change intent-level source, prepare/validate the result,
run a useful test, obtain a focused review artifact and explicitly publish/package
it. No visual editor operation or knowledge of monolith migration history is a
prerequisite. Optional visual tools consume the same authored semantics.

The authoring system is a control plane. Preparation and publication feed the
simulation; the author's model calls, filesystem operations and nondeterministic
planning are not part of a deterministic simulation tick.

## Current implementation: preserve these surfaces

The repository already has LDtk semantic inspection/editing/validation, world
queries and review bundles; procedural sprite authoring and published metadata;
MusicIR/SFXIR source and render diagnostics; provider-defined preparation and
public app builders. Use those surfaces rather than build another uniform CLI or
serialization format. See the root README and `docs/tools/index.md` for tool and
submodule ownership.

`TechniqueFlow` is implemented: `game/ambition_demo_smash/src/moveset.rs`
assigns a flow to `read_and_seize`, and `crates/ambition_combat/src/moveset/mod.rs`
interprets it. Installed technique support (`TechniqueSupport`), the exhaustive
effect-reference walk and checked acyclic flows are landed; the
[authored technique protocol](authored-technique-admission.md) owns their rules.

## A1 - capability discovery

Domain owners expose list/describe/schema/support/diagnostic projections of their
actual installed or prepared vocabulary. Required categories include character
and action definitions, technique support, world entities/fields, sprite products,
music/SFX constructs and provider extensions.

A discovery record distinguishes known, installed, supported for this profile,
prepared and ready. It includes owner, schema/version, source/provenance and
relevant prerequisites. Do not advertise a schema as executable behavior. Do not
build a generic runtime service locator to implement a read-only catalog.

*Checked 2026-12-12; held for a consumer.* Per-domain projections exist:
installed script ports (`script_port_reference`, read from
`script_ports()`), installed technique support (`TechniqueSupport`), LDtk
entity/field inspection (`tools/ambition_ldtk_tools`), and moves
(`tools/ambition_moveset_inspector`). No authoring task has failed for want
of a cross-domain discovery record, so none is built.

## A2 - semantic inspection before mutation

The [sprite publication receipt](sprite-bundle-publication.md) records the
accepted bundle selection used by generation and inspection.

The [art inspector and character coverage plan](art-inspector-and-character-coverage.md)
applies this contract to character identity, art families and missing animations.
The [asset-library lifecycle plan](asset-library-editor-and-delivery.md) owns
publication, selection history, editor asset browsing and future delivery.

Inspection answers what exists, which source owns it, what it resolves to, which
capability executes it and which other definitions reference it. Runtime inspection
names the session/content revision/frame and separates authoritative values,
derived views and presentation projections. A value with no selected owner is
reported as unresolved, not a default from some other profile.

Reuse domain preparation/reference enumeration for both forward and reverse
queries. A parallel hand-maintained dependency graph would become another source
of truth. Stale generated indexes must identify their source revision, tool
version and generation status; regeneration failure is visible to the consumer.

### Static source coverage

**State:** landed 2026-12-11 for both paths below (the audit was at
`00bf92c22142`, 2026-11-22). Improve the existing navigation tools; no new
index service or parallel source-of-truth catalog is selected.

**Landed 2026-12-11.**
- *Submodule source.* `generate_agent_index.py` now indexes each checked-out
  submodule's own tracked and unignored files, under that repository's
  ignore rules. It leaves out their `.json`, which is published or measured
  data. The generation stamp lists every root in `.gitmodules` with the
  revision it read, or `available: false` when the root is not checked out.
  The index grew from about 5,500 to 10,477 files. The sprite renderer's
  `flying_spaghetti_monster_boss.py` is in the file summaries.
- *ECS counts.* `ecs_inventory.py --workspace` records the commit it
  scanned. `--check-json` still compares the inventory and ignores that
  stamp. The catalog marks the ECS corpus `available`, `stale` (scanned at
  another commit), `unknown` (no commit recorded) or `unavailable` (no
  inventory), with the command that regenerates it. The overview and the
  generated README print the state beside each count. A missing inventory
  no longer prints zero, and a scan that found nothing still prints `0`.
  On this tree the old local inventory reports `1267 (unknown: ...)`, while
  a fresh scan finds 1598 registered systems.

Two current paths hide the boundary of their evidence:

- [`generate_agent_index.py::_git_file_universe`](../../../scripts/generate_agent_index.py)
  lists tracked and nonignored files from the superproject only. Initialized
  submodules occur there as gitlinks, so the later file filter omits their
  source. The present sprite repository and its Flying Spaghetti Monster
  source are absent from the generated file summaries in this audit.
- [`agent_query.py::build_catalog`](../../../scripts/agent_query.py) reads a
  missing ECS inventory as an empty object; the overview then prints zero
  registered systems, resources, channels and spawns. Navigation regeneration
  in this audit produced that result with no ECS inventory present. It did
  not establish those counts. Missing Cargo resolution is a separate
  condition and already has an explicit unavailable result.

Make availability, coverage and source identity properties of each corpus.
A regenerated top-level README cannot certify that a separately produced
ECS inventory is current. Preserve zero for a completed scan that found no
matches; otherwise report unavailable, stale, partial or unsupported with
the reason and the existing generation entry point. An unsupported static
syntax form is not proof that a plugin installs no systems.

Use the existing `.gitmodules`, Cargo manifests and source-archive provenance
to describe source roots. For present supported submodule roots, collect
their own tracked/nonignored universe and qualify paths from the workspace
root. Keep each repository's revision and ignore rules. Unavailable roots
remain named as unavailable; inspection must not fetch or render them to
pretend the corpus is complete. Do not include generated output or traverse
`target` and tool environments. Limit coverage to the source kinds each
tool can actually inspect.

Keep the current per-crate query packets and extend the same bounded
discovery to tool-repository owners. A query for a sprite target should lead
to its editable source, its publisher and the native consumer seam without
loading every Python file into context. The index provides navigation and
declaration evidence; it does not execute trusted plugins or certify the
behavior of arbitrary Rust.

The [ECS inventory](../../../scripts/ecs_inventory.py) is a static parser
tool with its own generation path. Preserve its raw registration evidence
and parser compatibility. This correction does not require Cargo, a
running App, a full Rust interpreter or an always-on runtime census.
Retain the existing distinction between declared dependency edges and a
resolved product closure; a source graph is not a compile-time measurement.

For implementation, inspect one superproject owner and the present sprite
target through their respective source roots. A missing ECS corpus must
report missing; an available zero-result corpus must still report zero.
A stale ECS shard must not acquire freshness from a new top-level index.
These are bounded navigation cases, not another repository policy campaign.
The domain contracts in
[inspection](inspection-diagnostics-and-workbench.md#static-contracts-before-live-inspection)
remain the main source of comprehension; a more complete index cannot
repair an operation that discards its own meaning.

### Bounded task discovery (SA2)

The [semantic authorability campaign](semantic-authorability.md) selects this
refinement of A1/A2/A9. `agent_query.py task` already returns tools, docs,
files, symbols, ECS evidence and tests; make its initial result a small
ranked packet, not six independent large search lists. Aim for under 5k
tokens for initial orientation, with explicit expansion by owner or question.

For an identifiable task, return likely owner(s), a reason/source pointer,
module map or public operation/schema, one relevant production example,
applicable invariants and the cheapest sufficient verification command plus
any remaining gates. For a cross-domain operation, locate the authoritative
writer, callers, installation/phase, identity and lifetime evidence as needed;
do not imply a static search proves completeness or execution. Report ties,
missing/stale/partial indexes and what to inspect next. Reuse the source
coverage work above, the existing test selector and module packets. No new
manual graph or separate agent navigation service.

Keep root orientation focused on rules, commands and task-specific pointers.
Measure the actual reading burden before rewriting AGENTS.md; retain standing
policy and necessary warnings, do not impose an arbitrary line ceiling.
Reduce queue/plan history only where the existing planning contracts allow it;
preserve cited receipts, headings and provenance. Test the existing retrieval
cases plus a few task cards across native, content and submodule owners;
implementation success is assessed separately in SA0/SA8.

**Landed 2026-12-10** (`scripts/lib/task_packet.py`). `agent_query.py task`
now prints one ranked packet read from the tracked tree (`git ls-files`,
`git grep`), so a stale or absent `.agent/` index cannot hide an owner: up to
five owners, each with its best matching files, `MODULES.md` and its
`./run_tests.sh --local -p` check; authored content files; intent docs;
tests whose names carry the task's words; the local and pre-push
verification; how to expand. Words match identifier and path parts with
their inflections, never substrings (`locked` does not match `blocked`), and
common words are dropped. An owner ranks by its best three files, not its
file count, and a text-only mention counts less in a long file. `task
--full` keeps the six index lists. Before: "door locked until a key" listed
`KEY` constants, `blocked` tests and the deleted `actor_monolith` crate from
an index 4,916 commits old, and missed `door_locks.ron`, `door-locks.md` and
both `door_locks.rs` owners. After: those lead its owners, content, docs and
tests, in 4.7 KB and about 4 s. SA0/SA8 are not run (maintainer, 2026-12-10).

**Corrected 2026-12-10: the text search matched substrings.** The path rule
was word-based, but the source search ran `git grep -i` with a "case change"
boundary that case folding turned into "any letter", so `locked` matched
`blocked` and `unlocked`. The test covered only the word helper. Now `git
grep` only collects the identifiers that contain a form, and the same word
rule decides each one; the test runs the source search itself on a scratch
repository (`blocked`, `unlocked` and `Keyboard` miss; `DoorLocked`, `locks`
and an untracked file hit). The packet now also searches the superproject's
untracked files and the map submodule (`--recurse-submodules`). It prints
how many files it searched and in which trees, and names what it does not
search: ignored files, `scripts/`, `tools/` and vendored trees.

**Operations (2026-12-10).** The packet leads with the published commands
and conditions whose id or summary carries the task's words, parsed from
their descriptors in source (all 64 in production source parse). Each one
shows the id and parameters an author writes, the summary that states its
contract, where it is published, and whether the command settles a caller's
result. "walk a character to a place" leads with `command actor.walk_to
<character> <place> <brain>; answers a result when asked`. A full packet
takes about 6.5 s, up from about 4 s.

**Authoritative operations (2026-12-10).** "Answers a result" was a guess:
the word `reply` in the handler's body. The results themselves were prose in
the summary. Now each command declares when it answers, the results it
answers with and its cancellation where it is published
([domain contracts](extension-domain-contracts.md#complete-native-operations-sa3)).
`operation_reference` (app tools) writes `docs/sdk/authored-operations.md`
and `.json` from the assembled game's catalogs, and the packet reads the
JSON. `command actor.walk_to <character> <place> <brain>` is followed by
`answers later: arrived, no_route, execution_failed, walk_replaced; cancel:
its native owner stops it, ...`. The source descriptors are now only the
check on that reference. An id published in source and missing from it is
reported with the command that regenerates it, and a missing reference is
said, not shown as an empty list. A git search that exits with an error is
printed as a failed search, never read as no match. The packet's tests
cover each of these on a scratch repository.

**A reference that says whether it is current (fourth iteration,
2026-12-10).** The check above caught an id missing from the reference, but
not a changed parameter, result or cancellation, or a removed operation.
- Each catalog row records the file of the call that published it
  (`#[track_caller]` on `publish_command`, `publish_deferred_command`,
  `publish_condition` and `publish_subject_condition`). The reference lists
  it as `published_at`, and records a digest of each such file under
  `sources` (64-bit FNV-1a, `ambition_app::operation_reference::source_digest`).
- The renderer is one function, `ambition_app::operation_reference::render`.
  The generator calls it. So does the app test
  `the_operation_reference_is_current`, which regenerates the operations and
  compares them with the committed reference. Any change to an operation
  fails there until the reference is regenerated (or `AMBITION_BLESS=1`).
  The digests are not compared, so an edit that changes no operation creates
  no obligation.
- Between regenerations the packet recomputes the digests and names the
  publishing files that changed since: "may be stale; the app test decides".
  It never parses Rust for the operations themselves.
- Limit: a digest covers the file of the publishing call. A descriptor
  written in another file (the custody conditions, in `conditions.rs`,
  published from `lib.rs`) changes without a digest saying so. The app test
  still catches it.

## A3 - intent-level mutation and reviewable plans

Direct edits are appropriate for simple source formats. Fragile formats such as
LDtk use semantic operations for relationships, IDs and placements. A plan states
base revision/content identity, affected definitions, proposed operations, expected
references and validation/acceptance before applying changes.

Reject an apply against a changed base rather than overwriting concurrent edits.
Repeat application should be explicitly idempotent or return an already-applied
result. Multi-file edits need a staged/recoverable application protocol; do not
promise filesystem-wide atomicity because each individual file can be renamed
atomically. Publication of an accepted content revision is a separate operation
from editing source files.

The review artifact contains the semantic diff and validation result, not a
second manually curated copy of all source. Include source edits in the normal
version-control workflow; generated products carry provenance to those sources.

Two current customers make this contract concrete:

- [L4.1](ldtk-authoring-and-world-tools.md#l41--prepare-the-complete-edit-before-writing-source)
  prepares the final normalized LDtk candidate before entity move or level
  clone writes it. Preview includes the selected repair/validation policy.
- [SA1](asset-authoring-and-prepared-media.md#sa1--editable-sources-and-disposable-sprite-projections)
  makes sprite source ownership explicit. A save to a disposable rig is not
  a source edit; a sampled procedural clip is not a lossless write-back to
  its program. Frontends use the selected family's source operation.

## A4 - preparation diagnostics and admission

Preparation rejects unknown/uninstalled references, conflicting definitions,
invalid parameter domains, impossible structural relations and known unsupported
nondefault fields. A diagnostic should identify:

```text
code and severity
provider / definition / field or node
source location or structured source path
selected profile and content revision
expected semantic kind / available support
actual value and repair guidance
```

A boss's `retreat_scene` is a typed `cutscene_library` reference since
2026-12-11. Playback skips an id with no script, so a misspelled scene had
released the boss and played nothing. The boss profile schema now declares
the reference, and the pack refuses the name at preparation, naming the
field. A boss's intro scene followed the same day. The encounter queued
`boss_intro_<id>` by convention, so a rename silently orphaned the scene.
It is now the encounter's `intro_scene` field, which the schema resolves the
same way; Wolfenstein's is the one encounter that names one.

This is an output contract, not a mandate to replace every domain's internal error
type. Compose existing diagnostics at the preparation boundary. Source spans are
used where available; compiled Rust-authored content may need owner/definition/
field provenance rather than an invented file offset.

Delete an authored field that nothing plans to read. Use an unsupported-field
diagnostic only for a field the engine intends to support. The Q63 ruling
(2026-10-03) wants a facing gate, per-chest persistence and physical-pickup
persistence, and defers the breakable debris cue; each comes back as a field
and its consumer in one change. Per-chest and pickup persistence are
occurrence-ledger rows (`Spent`, `Consumed`), not authored fields; a chest
authored open (`ChestSpec::opened`, Q105) lowers into the same `Opened`
marker. The facing gate is `InteractableSpec::requires_facing` with its
check in the interact road. LDtk authors both (receipt
[AUTHORED-INTERACTABLE-STATE](../queue.md#authored-interactable-state--facing-gates-per-chest-and-per-pickup-persistence---done-2026-10-08)).
The maintainer's Interact constraint governs behavioral changes.

### Technique admission and flow bounds

The [authored technique protocol](authored-technique-admission.md) owns
installed support, the effect-reference traversal and flow bounds. Handler
systems stay ordinary typed Bevy systems; the catalog never becomes a dynamic
gameplay dispatcher. Do not add arithmetic, arbitrary queries, variables or a
blackboard to move-scoped flow. Arbitrary game algorithms belong to the
procedural tier of the [extension model](extension-model.md).

## A5 - cross-domain content preflight

A meaningful content unit spans definitions and assets. Prepare a character's
body/actions/equipment, its sprite/portrait, writing, sounds and referenced
techniques together; prepare room geometry, paths, placements, encounters and
bindings together. Report all relevant missing inputs with the selected profile.

Validation does not require every asset to be resident on a GPU. Distinguish
semantic resolution, generated-product availability, device materialization and
activation readiness. Runtime simulation binds one accepted content revision;
late visual materialization cannot change its mechanical values.

Prepared metadata fingerprints are not executable-function fingerprints. An
acceptance receipt identifies the engine/build and provider implementation as
well as authored content. Same content metadata on different binaries does not
establish the same simulation behavior.

### A5.1 - prepare only the generated products a scenario needs

**State:** done in `2c5d0a722e`; renderer `5a055ff`.
Missing gameplay rigs previously failed when a room started. The shared CLI and
editor preflight now derives product requirements from prepared rooms, character
bindings, and producer declarations. It resolves semantic effects before it reads
generated files. It lists missing, partial, and stale products separately.

Missing-only repair keeps accepted products and unrelated selections. It builds
selected sprites and scenery without Cargo or a full library build. The T-rex
has a separate gameplay product from the same source rig. It needs no sheet or
image payloads. Each sprite request builds all supported quality tiers.

**Guard:** source-only scope tests, publication tests, empty-store repair and
repeat reuse, the standalone geometry test, and all seven trail integration
tests pass. The Art world plan resolves all room references. See the
[workflow](../../../tools/ambition_editor/README.md#prepare-assets-for-a-scenario).
Do not parse Rust test source, keep per-test asset lists, use fallback geometry,
or claim full-library readiness from a partial setup.

### A5.2 - carry context and execution results across clients

**Complete, 2026-12-05.** The CLI and HTTP use the selected pack, manifest,
content binary and renderer interpreter. Both subprocess routes receive the
library in their own environment. The HTTP handler refuses a page from
another context before it starts preflight. Repair collects the current
scope for that context. An exact source draft still has its own revision
checks.

Renderer `61d52a80` adds per-unit outcomes, accepted
bundles, and the selection before and after the publication cut. The
receipt includes the immutable recipe for each referenced bundle. The
sprite batch can publish its successful builds after a worker failure.
The scenery batch can accept a bundle and stop before publication. CLI
and HTTP retain both receipts and report current availability from a
separate collection. An exit without a receipt leaves the producer
outcome unconfirmed.

Two packs share a room name in `test_preflight.py`. The test runs both
selected tool routes, checks CLI and HTTP agreement during repair, and
verifies refusal of the stale page. Producer fixtures exercise accepted
scenery without selection, partial sprite publication and a concurrent
publisher. The preflight fixture keeps a successful sprite receipt when
the scenery producer fails.

**Parallax source freshness, 2026-12-05.** Renderer `c527bd4d`. The Primeval skin move changed
the parent bundle key and made 2,052 conversions stale. The 684 source
images kept their bytes. A conversion now records the source logical path
and digest in its receipt and accepted bundle. The publication cut checks
that digest. A two-image test moves one image to a new owner and changes
the other. Only the changed image needs a new conversion. Older receipts
can prove the source digest from their recorded inputs. Converter and
toolchain changes still affect freshness.

**Room props, 2026-12-05.** Renderer `1c01ed8f` gives Manifest Office,
Concourse and Authority Plaza separate recipes with a shared drawing kit.
A file tray edit changes the Office receipt and leaves the Concourse and
Plaza receipts current. All 45 props keep their frames and metadata. Six
sampled renders match the previous pixels.

Sprite discovery includes the module and import error in the receipt for
an unregistered request. Toolchain fingerprints record each package name
and version once.

## A6 - concise review artifacts

Produce the smallest artifact needed for the decision: semantic room summary and
render; character sheet/hitbox strip; music/SFX preview with diagnostic report;
prepared-content/provenance diff; or a deterministic input/replay fixture. Human
judgment remains explicit for visual/audio quality. A passing automated check
does not certify subjective polish.

Artifacts identify source revision, provider, tool version, selected content,
settings and relevant runtime/frame context. Missing generated data is reported
as unavailable, not substituted under the requested artifact's name.

### Door support and clearance

The Hall of Bosses door to the Gram Reaper passed the LDtk support check
because the check found part of a stone column below the door. The column
also blocked the door and its life switch. Extend the existing support
check to look for a place where a body can stand and use the door. Show
the support and the obstruction in the report so the author can adjust
the placement.

**Done 2026-12-12** (`validate.loading_zone_door_blocked`, in
`validate_rules/authoring_hygiene.py`). A supported Door now also needs a
place on a walkable top inside it, or within the support gap below it,
where a 16×24 body stands with no Solid or solid Collision cell in its
box. A door that fails names its supports and the blocking rects in the
issue's data. Over the 483 Door zones of the shipped worlds it reports
none (the Gram Reaper door was moved since). The control: 30 solid cells
painted over that door raise it with the cells named, and removing them
clears it. The 18 mid-air doors are unchanged.

### Portal placement in room previews

The Void Heart arch has a zone, two props for the arch, a terminal switch,
and a prop for the terminal. Use the portal's existing references to find
the zone, arch props, and switch. Attach the terminal prop to the switch.
Let an author move the arch as a unit and adjust the terminal offset. Show
the arrival area and the space in which a body can use the terminal.

*Move as a unit, 2026-12-12.* The arch's parts have no EntityRefs between
them; the gate data joins them: `gate_network.ron` names the zone and the
terminal switch, `gate_portals.ron` the ring and portal props, and the
dialer prop is the one drawn around the switch. `arch move --gate ZONE
--by=DX,DY` moves the five together, and `--terminal-by=DX,DY` moves the
terminal and its dialer alone (`edit/arch.py`). A gate whose `room` is an
area (`central_hub_complex`) resolves to the level of that area that
holds its zone. All 36 gate rings resolve every part. Dry runs on
`magical_heart_arch` and `hub_public_gate_zone` move exactly those five
entities (semantic diff: 5 moves, 0 other changes).

*Arrival and use space, 2026-12-12.* `arch show [--gate ZONE [--svg OUT]]`
prints, for each gate, where a body stands in its zone (where a traveller
arrives and enters) and at its terminal. The places are found by the door
check's own `LevelCollision.standing_places`, now a module type the
validator and this command share. `--svg` draws the arch's surroundings:
collision, the zone and terminal, the props, and the standing space. Over
the 36 gates, 35 have both places. `math_gate_return_zone` in
`math_gate_hall` has none: its zone ends at y=656 and the floor is at
y=704, so a 48-tall body on the floor only touches the zone's bottom edge.
It is also one of the validator's 18 mid-air doors. A content lead, not
changed here.

### Jump reach in room previews

In Starlight Heights, a held jump reached the first ledge on the west
route. The east approach had no first step at that height. Give the room
preview an option to show where the selected body can land from a marked
takeoff point. Use the body's current movement model and show how the
result changes when the player releases the jump early.

In the Void Falls, the robot could hold jump at the foot of the shaft and
still miss the first ledge. Use the landing preview to check a route from
the floor to the next exit. Include the one-way ledges and the side of the
solid ledge that can stop an upward jump.

**First step landed 2026-12-12: a text report, not yet a preview overlay.**
`jump_reach ROOM X,Y|spawn` (`ambition_app_tools`, feature `sim`) stands
the room's starting body at the takeoff point, lets it settle, and jumps
left, up and right for held-jump lengths from a 1-tick tap to a full
hold, each from the same start in the real simulation, so one-way ledges,
undersides, ceilings and walls act as in play. Each row gives the rise,
how the jump ended (lands, clings to a wall, or still flying after 6 s),
the feet, and dx/dy from the takeoff. Run on `magical_void_falls` from its
spawn floor (feet y=1216, body 30×48): a tap rises 30 px and a full hold
88 px to either side. Holds of 4 to 12 ticks land on a one-way ledge
48 px up. A straight-up hold of 18 ticks or more catches the wall 116 px
up, and a full hold to the left catches one 68 px up.

*Character and route, 2026-12-12.* `--character ID` puts a look on the
body through combat's `wear_look` (refused, as in play, when the session's
cast lacks it: `player_robot` is not in the Ambition session's cast;
`robot` is). `--to X,Y` or `--to exit` searches breadth first over
landings, each a new takeoff, and prints the shortest route or the highest
landing reached. A jump that crosses out of the room ends its sample with
the room it reached, and the next sample starts in a fresh simulation of
the room. The Void Falls with `robot` (19×48): no route to the shaft's
west exit at y=576 within 30 stops; the highest landing is the one-way
ledge 48 px over the floor, which is the reported miss. The search follows
landings only, so a wall-cling climb is not tried. `--to exit` finds two
jumps into `magical_void_heart` through the Void Heart arch zone.

*Wall jumps, 2026-12-12.* A jump that catches a wall is tried again with a
wall jump from it (either side, a short and a full hold), each replayed
from the takeoff, so a route can climb by walls. With them, both the
starting body and `robot` rise from the Falls' floor (y=1216) to a landing
at y=1055 within about 40 stops, breadth first. A point goal now searches
best first (the landing nearest the goal first). With 160 stops, `robot`
reaches the west exit at y=576 in 9 jumps, 4 of them wall jumps off the
decks' edges (83 stops searched). So the shaft can be climbed, but only
with wall jumps, and the earlier "no route" was the stop budget. `--svg`
draws the room with the arcs, the ladder climbs, or the found route.

### Ladder landings

In the Works, the balcony's one-way surface stopped descent onto the
ladder. A ladder beside the balcony let the body climb in both directions.
Show the ladder contact and the space to enter and leave at each end in
the room preview.

*Ladder census, 2026-12-12 (`jump_reach ROOM ladders`).* For each ladder
of the room the report climbs it from its foot (Up) and from its top
(Down+Jump, the gesture `body_mode::mechanics` takes for a grounded body
on a ladder top; Down alone is a crouch). It reports where the body
stopped: at the far end, on the floor beside it, on something short of
it, not moving at all, or crossing out of the room (an exit zone at that
end). Run over the 108 rooms with ladder cells (169 ladders). It found a
runtime defect, fixed in `a79bfcc02`: the body-mode driver ignored a
ladder while the body touched water, so the harbour ladders of
`pirate_port_docks`, the Wreckers' Reef and the smugglers' tunnel could
not be climbed from the water. Content leads, not changed here (the map
data is the submodule's):
- The Void Falls and Void Coliseum shaft ladders hang from their top
  exits and end 176 and 272 px over the floor. The Falls' best jump rises
  116 px, so the bottom of its ladder is out of reach.
- The smugglers' tunnel ladder tops and two Wreckers' Reef tops stand
  under a surface that Down+Jump does not pass.
- `noodly_belfry`'s ladder has a deck across it at y=768, 80 px below its top.
- Ladders under a `LockWall` (the GNU-ton arena, the castle barracks)
  are locked by their encounters, as authored.

`jump_reach ROOM ladders --svg OUT` draws each climb over the room, its
short stop in red, and the body's box where it took the ladder (white) and
where it ended (2026-12-13), so a deck across a ladder or an end with no
room to stand shows in the picture. In `noodly_belfry` the lower ladder's
descent ends in a red box on the one-way deck at y=768.

The Callosum fibre bundle uses ladder art from the Neural theme.
The vine placeholder covers the local prop with a green rectangle.
Let themes supply art for vines and climbable walls as they do for ladders.

### Scenery and platform alignment

The Unfinished Gallery staging uses one scenery sprite for six platform
surfaces. The author entered those positions in LDtk and in the sprite
recipe. Let the recipe use the authored platform positions. Show the
sprite bounds and collision surfaces together in the room preview so an
author can check the deck heights and floor contact.

The Backstage generator placed a 16-pixel one-way platform at y=456.
The rectangle touched two grid rows. It made two visible decks at y=448
and y=464. Show the resulting walk surfaces before the author applies a
one-way rectangle. Warn when one rectangle makes two rows.

**Done 2026-12-12.** Read against the import first: equal one-way runs in
stacked rows merge into one one-way block (`merge_intgrid_rects`), so such
a rect lands bodies on its top row (y=448, 8 px above the rect) and the
second "deck" is the per-cell tile pass drawing each row. `intgrid paint`
now prints the walk surface of every one-way paint, and it, a spec's
`intgrid.paint` and `area create`'s lowering of a `OneWayPlatform` warn
when one rect covers more than one row, naming the rows and where bodies
land (`edit/intgrid.py::one_way_rows`). Control on `hall_of_bosses`, dry
run: y=456 warns with rows 448 and 464; y=448 reports one surface at 448.
Specs are generated, not committed, so the generator population was not
measured; the shipped worlds have stacked one-way cells in 174 rooms,
mostly deliberate thick decks, and this change does not judge them.

The Resonant Reach lift recipe and the platform look have the same frame
size and deck position. Use the sheet's published frame size and top
anchor for the look. Add sheet anchors for the left and right deck ends
so the renderer can align the art with the collision width.
The Cathedral lift also needs a prop sheet entry for the moving deck.
Give the platform look the sheet entry so an author enters the kind once.

*Checked 2026-12-12, blocked.* `platform_looks.ron` restates each sheet's
full-size frame (`frame_px`) and its deck (`span_px`, `top_px`), which the
prop generators already know (`PALETTE_FRAME`, `PALETTE_SPAN`,
`PALETTE_TOP`). Removing the restatement means the sprite renderer
publishing deck anchors and the full-size frame in each sheet's manifest
(`tools/ambition_sprite2d_renderer`, whose pin this lane does not move),
and this VM has no published prop art to read or verify a manifest
against. The look keeps its numbers until both hold.

### Route maps

The Curator's Studio route map gives local names to a set of rooms and
shows the routes between them. The painted lines and the loading zones
are separate sources. Let the author choose rooms, names, and positions
for a route map. Use the loading zones for the connections. Show drops
and gated shortcuts with different marks.

*Landed 2026-12-12 as a tool (`route-map`, `route_map.py`).* The rooms are
an area card's (`--area`, from `area_cards.ron`) or a list; `--name` and
`--at` set a room's label and its point on the map (map pixels; default:
its world centre, scaled). Routes are the chosen rooms' LoadingZones whose
`target_room` is another chosen room. A zone that is not `bidirectional`
is a drop (dashed, with an arrow), and a zone with a BreakablePlatform,
LockWall or BlinkWall within 32 px of its mouth is a gated shortcut (red).
It prints the routes (or `--json`), warns of a room with no route in the
map, and draws an SVG. Painter's Plaza: 4 rooms, 6 zones, all two-way.
The Void: its crack in the Heart's west wall is the one gated route.
Open: the Curator's painted map (`art_curators_route_map`) is a sprite of
the renderer submodule; drawing it from this output is that generator's
change.

### Content diffs need domain-aware comparison (Q62, Q78)

Rulings 2026-10-04 ([`../maintainer-decisions.md`](../maintainer-decisions.md)):
for a structured editor format such as LDtk, a large textual diff is not a
large semantic change. Do not ask the maintainer to keep or discard a content
or renderer delta by line count, recency or diff size. First compare it with a
domain-aware tool, separate authored changes from generated or serializer
churn, then decide. Moving the maps into the `game/ambition_map_assets`
submodule keeps churn out of the main history; it does not make a content diff
understandable.

**The comparison tool (queue row LDTK-SEMANTIC-DIFF).** `diff semantic`,
`diff range` and `diff normalize` in `tools/ambition_ldtk_tools`
(`edit/semantic_diff.py`, `edit/ldtk_canonical.py`; usage in the tool README,
section "Semantic diff"). Each side is a file or `REV:PATH`; `diff range` takes
a commit range of one repository, such as the map-assets submodule. The report
gives a verdict (`identical`, `noise_only`, `changed`, `ambiguous`), a
per-level summary (geometry, entities, fields, tiles, noise count), the
authored changes, the ambiguities and a noise section by category. Objects
match by identifier and content, never by uid; an iid is a match key only when
the content-matched iids did not change; entities that no stable key pairs are
an ambiguity, not a guess. Changed `autoLayerTiles` are a content change
(`auto_tiles`), because `bevy_ecs_ldtk` can draw them; a tile whose only change
is its `t`/`d` cache is noise.

Measured with the tool: `576a8fd` (96,567 raw lines) is two moved
`OneWayPlatform` entities and 14 one-way cells; `c6df2b7` (about 7,900 raw
lines) is five new `DebugLabel` entities, one entity field def and one level
field def; `056079f` placed one dog in `sandbox.ldtk` and also regenerated the
Hall (exhibits moved, the exit door `name` overwritten).

The first regeneration of the Weights gave a moved Attention Head a new
LDtk instance ID. To keep its runtime placement key, move the existing
spawn before regeneration. Let generators give spawns stable authored keys
that the tool and the runtime can use.
The Collider automaton kept its ID with the same method. The move command
checked the Science file alone and reported valid gate arrivals as errors.
Use the same world composition for entity moves and room generation.
The Lab 0 grant chest also needs this ID when it moves. A save uses it to
record that the chest is open.

**What is known about the recurring rewrite (2026-10-04).** Two fixes did not
stop it: `54d99e7fb` (reuse tileset and rule uids; write only when changed)
and `2e69e81b9` (`scripts/checks/check_ldtk_uid_leak.py`, a leaked-uid warning in
`ldtk/io.py`, no fallback that reformats a whole file). Later map-assets
commits still rewrite much more than they change: `576a8fd` rewrote all of
`sanic_darkness.ldtk` (96,147 tile lines, 346 changed iids) for a small move;
`c6df2b7` rewrote 3,722 tile lines and about 68 uids in `sanic_speedway`;
`056079f` placed one dog in `sandbox.ldtk` (32 lines) and also rewrote 1,268
lines of `hall_of_characters.ldtk`.
Not the cause: an LDtk version change (all worlds are `jsonVersion` 1.5.3,
`appBuildId` 473703). Suspects to measure, not yet confirmed:

- `allocate_iid` (`area_authoring.py`) derives iids from `nextUid`, so one
  extra allocation shifts every later iid and uid. **Confirmed for the
  whole-world generators 2026-12-13.** The Sanic darkness generator, run
  twice into scratch, is byte-identical, but its output differs from the
  committed `sanic_darkness.ldtk` in every one of its 340 iids and every
  one of its 95,523 tile lines (each tile names its auto-rule's uid), with
  the same entities and painted cells. `world init` started the rebuilt
  world at the sandbox's `nextUid` + 100,000, and the sandbox had grown by
  about 3,270 uids. The shift also renamed every placement with no
  authored `id` (its iid is its placement id). `world init --uid-base`
  now pins a counter, and the three Sanic generators pass fixed bases
  (2.2M, 2.3M, 2.4M, beside the district worlds' ranges); the committed
  worlds take their base once, at their next rebuild. District worlds
  already had fixed bases and rebuild rooms in place;
- ~~`ldtk/io.py` `write_project` always runs `normalize_project_for_editor`
  (re-syncs definition uids, `__worldX/Y`, `realEditorValues`)~~. Ruled out
  2026-12-12: each of the 24 shipped worlds was loaded and written back to a
  scratch file, with and without normalization. Without it, all 24 are
  byte-identical. With it, 21 are identical. The three Sanic worlds change by
  22 added and 10 removed lines: three or four `F_Bool` field definitions go
  from `canBeNull: true` with no default to `canBeNull: false` with a
  `false` default. So those worlds were last written without the
  normalizer, and the next tool write to each will carry those lines once.
  Neither explains a 96,000-line rewrite;
- ~~`scripts/regen/sprites.sh` rewrites worlds in place on each sprite
  regeneration (`visual_manifest apply-manifest --in-place
  --prune-unused-tilesets`, `asset editor-art --in-place`)~~. No longer true
  (checked 2026-12-12). `sprites.sh` now only runs
  `ambition_sprite2d_renderer.publication`, which publishes immutable
  bundles. The renderer package has no LDtk writer. No tracked script passes
  `--prune-unused-tilesets`. A world changes only when someone runs those
  LDtk tool commands by hand;
- the whole-world generators (`author_*_ldtk.py`): confirmed, through the
  `world init` base above. `generate_hall_of_characters.py` builds rooms
  into an existing world and reclaims a replaced room's uids
  (`_reclaim_replaced_uids`), so it does not take the drifting base; what
  `056079f`'s 1,268 hall lines were is not measured.

Find the writer of each rewrite before you fix one: run each writer twice on
an unchanged input and diff the second run.

*Measured 2026-12-11 (map assets `b05352a`), by that method on scratch
copies.*
- **`write_project`.** It is idempotent: a second load and write of every
  world changed nothing. 21 of the 24 committed worlds are already its
  output. The three Sanic worlds (`sanic_darkness`, `sanic_highway`,
  `sanic_speedway`) each differ by 32 diff lines and no tile. They carry
  nullable Bool field definitions, which the validator makes non-nullable
  with a `false` default (`validate.py`, the Bool rule). A tool edit to one
  of them adds that small def change, not a whole-file rewrite.
- **`sprites.sh`.** Four complete republishes on 2026-12-11 rewrote no
  world.
- **Generators and `allocate_iid` (measured 2026-12-12, map assets
  `89c8d3c`).** Each of the 30 generators with a `make_specs.py` ran twice
  on fresh scratch copies of every world (a mirrored generator tree, so a
  generator's own scratch files stayed out of the checkout). 29 returned 0
  both times, their second run changed no world, and every world they wrote
  is byte-identical to the committed one, so neither the generators nor the
  iids `allocate_iid` hands out move on a rerun. Art Dimension refused before
  writing: `art_library_stair` is not in this machine's accepted art
  publication. Flame Lab could not run at all until `4517c08`: it imported
  the `edit/entities.py` that the 2026-12-07 tool rewrite removed. The
  validator's warning of uids allocated and never written (`frontier.ldtk`
  11, `math.ldtk` 4) is a gap in `nextUid`, which a rerun reproduces rather
  than grows. No current writer rewrites a world it does not change; the
  rewrites recorded above predate these fixes.

**Q62 evidence (2026-10-04).** The 4,741-line `mary_o.ldtk` delta is the diff
`48f8e26 → cb7062a` in `game/ambition_map_assets` ("Start git epoch 1",
2026-09-06), and it is already in history. `semantic_diff` reports one change:
the `HazardBlock` editor visual (`tileRect` 108×70 → 32×16). The rest is
auto-layer output: 1,944 tiles re-added identical except the rule uid `d`, 738
new derived tiles (64 in `mary_o_1_2`, 674 in `mary_o_1_3`, which gained its
`CollisionArt` layer instance), and 58 lines of renumbered rule uids. No
entity, IntGrid, geometry or authored field changed. This matches
`asset editor-art --in-place` before `54d99e7fb`. So there is nothing to
discard; whether the 738 tiles draw at runtime is the one visible question, and
the improved tool must answer it. `48f8e26` is on no branch (local reflog and
the `Erotemic/ambition-history` store only).

**Divergent submodule history (Q78 workflow).** Do not take the newest
commit, and do not run `git submodule update` and accept the result. In order:
list the commits unique to each line (`git rev-list A --not B`, and
`--all --not --remotes`); say what source change each represents; separate
source from regenerated artifacts (by path and by the domain tool); find the
line that is the semantic superset; keep unique work (merge, never rebase);
push it; repin the parent to the pushed commit. Q62 and Q78 share this tool
and this workflow: a renderer change moves sprite sizes, and
`scripts/regen/sprites.sh` then rewrites the maps.

State on 2026-10-04: `tools/ambition_sprite2d_renderer` has no divergence.
The parent pins `7bd8024` (= `origin/main`); the checkout is `dff162f`, an
ancestor of the pin, 8 commits behind (all `.py` source); 0 commits exist on
no remote; 0 dirty files. The parent shows `M` only because the checkout lags.
The old divergence (the unpushed `2b4d59f` against the pin `0828fae`) was
merged in `58be2df` on 2026-09-07. Four pre-epoch commits remain only in the
reflog; three are identical in the epoch root and one changed a ledger.

## A7 - one complete agent-authored acceptance slice

Use the existing moving-platform/LDtk slice to exercise world placement, path
references, preparation, dynamic geometry, rollback and review output. Add one
external-provider action/object slice to prove the same support/validation and
physical-input route outside named game content. These are customers of the
current engine, not invitations to build a second authoring framework.

For each slice, an agent must inspect, plan, edit, prepare, test, review and
publish through supported operations. Include a deliberately invalid reference
and unavailable capability that fail before play, then repair and rerun. Measure
successful completion and corrective loops; do not infer quality from command
count or the amount of generated prose.

## A8 - optional human visual frontends

A visual frontend is justified by a concrete editing need. It reads/writes the
same semantic source and invokes the same validation/publication pipeline. It
must not own a hidden scene/state authority that agents cannot inspect or test.
Do not make a GUI a gate for a headless content change.

## A9 - semantic dependency and reference graph

Support forward/reverse reference queries, structured unresolved references,
rename/delete planning and later rule-dependency inspection. Indexes derive from
prepared/domain references and carry a revision. A rename plan must report all
known affected sites and any opaque/unindexed domains; it must not claim complete
safety while ignoring a nested technique payload or external authored backend.

Across backends, apply with explicit expected revisions and a recoverable staged
protocol. Validate the complete new content revision before publication. An
incremental cache is an optimization of canonical preparation, not an alternate
acceptance authority; invalidation follows dependency identity and tool versions.

*Checked 2026-12-12; held for a consumer.* Preparation resolves typed
references forward (for example a boss's `retreat_scene` and `intro_scene`
against `cutscene_library`) and refuses a missing one, naming the field.
No reverse query or rename plan exists, and no rename has yet needed one.

## Trust, publication and runtime limits

Validated authored data/programs have a bounded vocabulary and declared budgets.
Trusted Rust plugins/providers have application privileges; registration does
not sandbox them. Generated source receives ordinary review/build/tests, and
external tool execution is subject to the host's real trust boundary.

Preparation rejection, verified hidden-candidate publication and recovery from
unsafe native code are three different guarantees; only the first two are
promised (see [construction](construction-and-reconstitution.md)). Runtime model-backed characters
are remote intent participants with admission/deadline policy, not nondeterministic
callbacks inside simulation.

## Tool health and reproducibility

The ECS-inventory generator already has a focused executable health test:
`scripts/tests/test_ecs_inventory_can_actually_run.py`. Preserve its declared
parser-version compatibility and proof that output was actually produced.
Untracked `.agent` inventories are navigation aids, not authoritative current
counts. Check revision/freshness before using them in plans. The loading-zone
name ratchet remains a focused authored-presentation check, not a reason for
another repository-wide content scanner.

## Acceptance

One external and one flagship slice complete discovery, inspection, change,
preparation, behavioral verification, human-review artifact and explicit
publication/package without manual editor work or internal-module knowledge.
Invalid semantics fail at admission; diagnostics point to the real source;
repeating a request cannot accidentally duplicate content; stale plans refuse;
missing prerequisites remain visible. Current tool tests and Rust/GPU/platform
receipts are reported separately rather than combined into an unsupported pass.


## Revision admission is an author-facing guarantee

Invalid edits cannot partly overwrite active prepared definitions or increment
the active generation. Validate a candidate against frozen installed support,
including expanded/nested reference sites, and keep active playback pinned to
its original revision. Initially publish mechanical changes only at an explicit
session/reconstruction boundary. The detailed protocol includes a real provider
fixture and stable source-path diagnostics; it does not require a universal
execution registry, new scripting language or arbitrary ECS transaction system.

## Independent iteration commands

Expose prepare/validate, describe candidate differences, request activation and
inspect activation status through the current tools. I2/I3 and I7 in the
[iteration packets](fast-iteration-implementation.md) provide those operations
for data and procedural modules. Report source digest, active generation,
required ports, chosen check lane and the first observed result. A watcher and
an agent command call the same admission road. No content-edit command silently
runs a full workspace suite or restarts a compiler for the host.

Offline scripts/models may produce artifacts. Live simulation scripts use the
registered state and deterministic service contract; the two modes are not
interchangeable. Preserve the existing LDtk/sprite/audio tool boundaries.

### Record a generated room after all authoring steps

*Re-measured against source 2026-12-11; nothing here is open.* The Math
generator records its rooms with `district_kit.make_rooms` and validates
each world it writes. The Orbital Station generator is gone; the station is
edited in `science.ldtk` (its README). The Ninja Village generator adds the
gate interface only when its arrival id is missing (`unless=ARRIVAL`), so a
re-run or a `--rooms` run cannot add a second arrival zone. A regenerated
entity keeps its IID when the spec names its identity field
(`area_authoring.py`;
`test_a_moved_entity_keeps_its_iid_when_the_spec_names_its_identity_field`).
The paragraph below is the audit as written.

The room generator for Hylbert's Hotel reproduced the lobby, but the LDtk
ownership report classified it as hand-edited until the author recorded
the new fingerprint. The History generator uses `district_kit.make_rooms`
to record the rooms it generates. `district_kit.run("validate", ...)`
then records the final fingerprints after entity and IntGrid changes.
Use the same functions in the Math generator. The Orbital Station generator
deletes each room before it creates the replacement. Use the shared
replacement operation so the ownership check can read the existing room
before the generator writes a replacement.
The Ninja Village generator skips the LDtk-owned Gate Shrine, but it
still appends the gate interface. This creates a second arrival zone.
Use the ownership decision for the gate interface and IntGrid edits
as well as room creation.
When a generator moves a chest, let the author keep the chest's IID.
Use the Smugglers' Hoard chest to check this operation. A save from
before the move must still show an opened chest after the move.

## Repeatable scenario and truthful activation result

[Generation/reload](content-generation-and-reload.md) defines the operation and
status fields. Pin the developer's scenario seed, input trace and accepted
checkpoint before reconstruction. Show rebuilt/reused sections, attempted and
active generation, refusal owner and whether the old scene was unchanged,
recovered or stopped. Do not report 'loaded' from a build or file-read result.

A stale background preparation result cannot overwrite a later edit. An identical
mechanical generation does not clear history. Unsupported state migration refuses
or asks for an explicit scenario restart; it never silently overwrites a durable
save or starts a new game. Existing tools and GUI frontends call the same operation.
