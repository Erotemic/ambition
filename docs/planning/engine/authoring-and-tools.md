# Agent-native authoring and tools

**State:** open.
**Doctrine:** [agent-native authoring](../../concepts/agent-native-authoring.md).
**Execution:** [the queue](../queue.md); technique admission/bounds packets A11/A12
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

**State:** PLANNED A2/A9 refinement, static audit at `00bf92c22142`,
2026-11-22. Improve the existing navigation tools; no new index service or
parallel source-of-truth catalog is selected.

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

**State:** PLANNED, source baseline `3ed50e318392`, 2026-11-21. A5.1 remains
done. This packet fixes two boundaries in its existing CLI/editor route.

**Context (2026-12-05):** CLI, served page and repair use the selected pack,
manifest, content binary and renderer interpreter. Both subprocess paths
receive the library in their own environment. The HTTP handler refuses a
page from another context before it starts preflight. A two-pack fixture
checks the same room ID, different required sprites and the tool paths on
both routes. Producer receipts are still open.

**Evidence:**
[`asset_index/build.py`](../../../tools/ambition_editor/asset_index/build.py)
passes `--profile`, `--content-binary`, and `--renderer-python` into CLI
preflight. It also passes the selected options into page construction and
background refresh. The server's
[`/api/asset-preflight`](../../../tools/ambition_editor/asset_index/server.py)
handler passes only selectors and purpose to `collect`, which defaults to
the Ambition pack and default tools. A page for another pack can therefore
resolve a shared room name in the wrong pack.

Library selection does reach current subprocesses through
`AMBITION_CONTENT_LIBRARY`; it is not dropped in the same way. It is still
ambient process state rather than part of the operation's explicit subject.
The returned report carries content/scope/publication identities, but repair
does not bind its route to those report values.

#### Selected context

Resolve a small operation context at the CLI or server boundary. It names
the repository, selected pack/profile, library manifest, content inspector,
and producer interpreter/route. Pass it through collection and repair. Keep
observed source, content, and publication revisions in the result, separate
from the choice of subject. Do not use a broad Git revision as all of these
identities.

The page and report identify that context. The handler retains it. An old
page for another context returns a conflict rather than silently resolving
its names against the new subject. This includes a cached page shown while
the selected profile's index refresh runs.

Pass library and tool selection to children through explicit arguments or a
request-local environment copy. Do not switch process-global environment
while serving concurrent operations. The owner still parses its library and
determines product needs. Command discovery stays read-only; it does not
become an operation dispatcher.

Constructing and displaying context requires no renderer imports, device,
sample bank, or Cargo build. Metadata queries run only when the selected
operation needs them. Keep A5.1's scoped availability queries.

Define which request the client makes:

- **Repair current scope:** recollect current missing products for the same
  selected subject. An unrelated publication change need not refuse it.
- **Apply an exact source draft:** require the relevant original input
  revisions, as in A3. Do not silently recompute a different edit.

These are distinct operations. Do not make global generation equality a
new gate for ordinary missing-only repair.

#### Execution receipts from the producer

[`generate_missing`](../../../tools/ambition_editor/asset_index/preflight.py)
currently appends every requested unit to `generated` after a subprocess
returns success. A missing-only operation can instead reuse a product that
another author just published. If the later scenery call fails, the caller
loses the earlier successful sprite result.

The owners also have different valid batch behavior:

- sprite `publication.build` can select successful replacements, retain old
  bundles for failed targets, and then report batch failure;
- `scenery_publication` can accept completed bundles, fail another unit, and
  exit before changing the selected publication.

Extend each owner's existing result/machine-output boundary. For each unit,
report requested action, actual build/reuse/refusal/failure, accepted bundle
if any, and selection before/after at that owner's commit boundary. Acceptance
and selection are distinct fields, not one success flag. Keep the actual
recipe snapshot and its source/tool evidence. A later read of current
selection cannot attribute another concurrent writer's work to this request.

Scoped publication now moves the Primeval skin out of the background bundle
(renderer `64f22c9`). The skin check passes in the shared store. All 684
parallax source images kept the same digests. The variant check marked
their 2,052 conversions stale when the background bundle key changed.
Record the digest of each source image in its conversion receipt. A change
to a different image in the bundle must leave that receipt valid.

The Void Ledges step rendered in the same Python environment that checked
it. The renderer checkout appeared twice on the import path during the
build. The check reported a toolchain change because the receipt counted
the same package more than once. Record each package name and version once.

The Manifest Office art uses the same source file as the Concourse and
Authority Plaza. A change to the file tray makes those rooms' props stale.
Give each room its own recipe module so the check can reuse the other
rooms' accepted props. Keep the common drawing functions in the shared kit.

The Sketchbook Cliffs fold build reported an unknown target when an import
error prevented discovery. Show the module name and its import error in
the build result when discovery fails.

Machine mode returns parseable result data for normal refusal or partial
failure even when the exit status is nonzero. If a killed or crashed producer
returns no receipt, report its outcome as unavailable or unconfirmed.
Recollection can establish current readiness, but cannot attribute another
writer's publication to that request. Progress and diagnostic logs do not
corrupt result data. CLI text and
HTTP output render the same owner result. Adapt the actual callers when this
result shape changes; do not retain a second outcome authority.

Preflight composes receipts in execution order, retaining earlier successful
work after a later failure. It can recollect the remaining scope. It must not
infer success from requested names, parse human logs, or compute freshness
itself. Keep each producer's existing batch-selection policy. Do not undo
valid immutable bundles or claim an atomic operation across producers.

**First change:** wire the resolved context through CLI, server, page, and
repair. **Second change:** add sprite/scenery receipts and compose them in
preflight. These are small operation values and existing owner APIs, not a
new job database or workflow engine.

**Delete:** default-profile reconstruction in the HTTP operation; dependence
on ambient selection in the migrated path; the inferred `generated` list;
and exception handling that discards prior producer results. Do not migrate
unrelated read-only helpers merely for signature consistency.

**Acceptance:** two packs share a room ID but require different products;
CLI and HTTP choose the same products for each explicit context. Both honor
the selected library, binary, and interpreter. An old-context page refuses
execution. A reused product is reported as reused. A later scenery failure
retains the successful sprite receipt, and an accepted-but-unselected scenery
bundle is not described as usable selection. Use bounded fake owner/store
fixtures; this proof needs no full-library render or new engine build.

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

### Portal placement in room previews

The Void Heart arch has a zone, two props for the arch, a terminal switch,
and a prop for the terminal. Use the portal's existing references to find
the zone, arch props, and switch. Attach the terminal prop to the switch.
Let an author move the arch as a unit and adjust the terminal offset. Show
the arrival area and the space in which a body can use the terminal.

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

### Ladder landings

In the Works, the balcony's one-way surface stopped descent onto the
ladder. A ladder beside the balcony let the body climb in both directions.
Show the ladder contact and the space to enter and leave at each end in
the room preview.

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

The Resonant Reach lift recipe and the platform look have the same frame
size and deck position. Use the sheet's published frame size and top
anchor for the look. Add sheet anchors for the left and right deck ends
so the renderer can align the art with the collision width.
The Cathedral lift also needs a prop sheet entry for the moving deck.
Give the platform look the sheet entry so an author enters the kind once.

### Route maps

The Curator's Studio route map gives local names to a set of rooms and
shows the routes between them. The painted lines and the loading zones
are separate sources. Let the author choose rooms, names, and positions
for a route map. Use the loading zones for the connections. Show drops
and gated shortcuts with different marks.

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
  extra allocation shifts every later iid and uid;
- `ldtk/io.py` `write_project` always runs `normalize_project_for_editor`
  (re-syncs definition uids, `__worldX/Y`, `realEditorValues`);
- `scripts/regen/sprites.sh` rewrites worlds in place on each sprite
  regeneration (`visual_manifest apply-manifest --in-place
  --prune-unused-tilesets`, `asset editor-art --in-place`), so sprite-sheet size
  changes reach the maps;
- the whole-world generators (`author_*_ldtk.py`,
  `generate_hall_of_characters.py`).

Find the writer of each rewrite before you fix one: run each writer twice on
an unchanged input and diff the second run.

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
