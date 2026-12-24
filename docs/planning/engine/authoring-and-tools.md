# Agent-native authoring and tools

**State:** open. **Doctrine:**
[agent-native authoring](../../concepts/agent-native-authoring.md). **Scope:**
the road from an author's intent to a checked and published content revision,
across tools. The [work queues](../queues/README.md) select work. Tool ownership
is in the [tools index](../../tools/index.md).

## Goal

An author, human or agent, can discover the supported vocabulary, inspect
content, change the source, prepare and validate it, run a useful test, get a
small review artifact and publish. No visual editor is a prerequisite. Tools are
a control plane; their work is not part of a simulation tick.

## Current authority

| Need | Owner |
| --- | --- |
| Find the owner, files, docs and checks of a task | `scripts/agent_query.py task` (`scripts/lib/task_packet.py`) |
| Commands and conditions, with their results and cancellation | [authored operations](../../sdk/authored-operations.md), generated and checked by an app test |
| Script ports | [script ports](../../sdk/script-ports.md) |
| Technique support and flow bounds | [authored technique admission](authored-technique-admission.md) |
| LDtk inspection, edit, validation, diff | [LDtk authoring](ldtk-authoring-and-world-tools.md) |
| Sprite, scenery and media sources | [sprite publication](../../tools/sprite-publication.md), [generated audio](../../tools/generated-audio-tools.md), [asset library](asset-library-editor-and-delivery.md), [character coverage](../../tools/asset-inspector.md) |
| Reload and activation status | [generation and reload](content-generation-and-reload.md) |

## Rules

### Discovery and inspection

- Tell apart *known*, *installed*, *supported for this profile*, *prepared* and
  *ready*. A schema is not executable behaviour.
- Projections come from the owner's installed or prepared values. Do not keep a
  second dependency graph by hand, and do not build a runtime service locator
  for a read-only list.
- A value without a selected owner is unresolved. It is not a default from
  another profile.

### Static source coverage

Availability, coverage and source revision are properties of each index. A
completed scan that found nothing reports zero. A missing scan reports
*unavailable*, not zero. A new top-level index does not make an old ECS
inventory current. Submodule source is indexed under its own ignore rules. A
static scan does not prove that code runs.

### Bounded task discovery (SA2)

The first answer to a task is one small ranked packet, not several long lists.
It reads the tracked tree, so an old index cannot hide an owner. It names what it
did not search. A failed search is printed as failed, not as no match. Words
match identifier parts, not substrings (`locked` does not match `blocked`).

### A3 - intent-level mutation and reviewable plans

- Edit simple formats directly. Fragile formats such as LDtk use semantic
  operations.
- A plan states its base revision, the affected definitions, the operations and
  the checks. Refuse a plan whose base changed. A repeated apply is idempotent or
  says that it was applied.
- Prepare the final candidate in memory before any write
  ([L4.1](ldtk-authoring-and-world-tools.md#l41--prepare-the-complete-edit-before-writing-source)).
  Do not promise that several files change atomically.
- A save to a generated product is not a source edit.

### Preparation and diagnostics

- A diagnostic gives a code, the provider, the definition and field, the source
  location, the profile and revision, the expected support, and the actual value
  with a repair hint.
- A name of a scene, an encounter or another definition is a typed reference
  that preparation resolves. A name made by convention becomes an orphan when a
  definition is renamed.
- Delete an authored field that nothing plans to read. A field comes back
  together with its consumer in one change (Q63).
- Prepare a character or a room with all that it needs, and report all missing
  inputs together. Semantic resolution, product availability and GPU readiness
  are three different facts.
- An equal content fingerprint on two different binaries does not prove equal
  behaviour.

### A5.2 - carry context and execution results across clients

The CLI and the editor use the same selected pack, manifest, binary and
interpreter, and pass them to each subprocess. A page from another context is
refused. A repair keeps one receipt for each unit, so one failed worker does not
hide the products that succeeded. An exit without a receipt leaves the result
unconfirmed.

### Content diffs need domain-aware comparison (Q62, Q78)

A large text diff of an editor format is not a large semantic change. Do not ask
the maintainer to keep or discard a delta by its size, line count or age. First
use `diff semantic` or `diff range` in `tools/ambition_ldtk_tools`, separate
authored changes from serializer noise, and then decide. Objects match by
identifier and content, not by uid. A change to `autoLayerTiles` is a content
change, because the runtime can draw them.

To find the source of a rewrite, run each writer twice on an unchanged input and
compare the second run.

- A generator that builds a whole world must pin its uid base
  (`world init --uid-base`). A base taken from another world drifts, renames each
  placement that has no authored `id`, and rewrites each tile.
- A save uses a placement id. Before a regeneration moves a placement, keep its
  identity: name its identity field in the spec, or move the existing entity
  first.
- Check an edit of one world with all the worlds that it links to.

**Divergent submodule history.** Do not take the newest commit, and do not run
`git submodule update` and accept the result. In order:

1. List the commits that are unique to each line (`git rev-list A --not B`, and
   `--all --not --remotes`).
2. State the source change that each one represents. Separate source from
   generated files.
3. Find the line that contains the other's meaning. Keep unique work with a
   merge, never a rebase.
4. Push it, and pin the parent to the pushed commit.

A renderer change can move sprite sizes, and a tool can then change the maps.
Q62 and Q78 use this one workflow.

## Open work

1. **Platform looks repeat numbers.** `platform_looks.ron` restates the frame and
   deck position of each sheet. Remove them when the sprite renderer publishes
   the full-size frame and the deck anchors (top, left and right end) in the
   sheet manifest. Give the look the sheet entry so that an author enters the
   kind once.
2. **Scenery on authored platforms.** One scenery recipe repeats the platform
   positions that LDtk owns. Let the recipe read the authored positions, and show
   the sprite bounds with the collision surfaces.
3. **Theme art** for vines and climbable walls, as themes already supply ladders.
   The Callosum bundle uses the Neural ladder art.
4. **The Curator's painted route map** is drawn by hand. The renderer can draw it
   from the `route-map` output.
5. **Stable keys for generated spawns**, which the tool and the runtime both use.
6. **The Sanic worlds** take their fixed uid base at their next rebuild. Expect
   one large rewrite then.
7. **One complete agent-authored slice** (A7): a flagship slice and an external
   provider slice go through inspection, plan, edit, preparation, test, review
   and publication. Each includes one invalid reference and one missing
   capability that fail before play.
8. **Held for a consumer:** a discovery record across domains (A1), and reverse
   references with a rename plan (A9). A rename plan must name the domains that
   it cannot see.

Content leads from the room tools, for the map owner to judge:

- `math_gate_return_zone` ends above its floor, so a body has no place to stand
  in it. The validator lists the other doors in mid-air.
- The shaft ladders of the Void Falls and the Void Coliseum hang above the reach
  of a jump. The Falls can be climbed only with wall jumps.
- Down+Jump does not pass the surface above the ladder tops of the smugglers'
  tunnel and of two Wreckers' Reef ladders.
- A one-way deck cuts the lower ladder of `noodly_belfry`.

## Acceptance

One external slice and one flagship slice complete without manual editor work or
knowledge of internal modules. Invalid semantics fail at admission. A repeated
request does not duplicate content. Stale plans refuse. Missing prerequisites
stay visible.

## Forbidden regressions

- A GUI that is a gate for a headless change, or that holds state which an agent
  cannot inspect.
- Per-test asset lists, fallback geometry, or a claim of full-library readiness
  from a partial setup.
- A content command that silently runs a workspace suite or a host compile.
- "Loaded" reported from a build or a file read.
- A model call inside a simulation tick.
