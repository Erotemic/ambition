# Asset library, editor and content delivery

**State:** selected slices; architecture revision 2026-11-21. The live queue owns execution:
[ASSET-SELECTION](../queue.md#asset-selection--one-selected-file-contract-for-runtime-and-tools---done-2026-11-17),
[ASSET-PUBLISH](../queue.md#asset-publish--selection-does-not-audit-old-bundle-payloads---done-2026-11-17),
and [ASSET-PREVIEW](../queue.md#asset-preview--local-composition-and-release-audit-are-separate-operations).
The other slices retain their promotion triggers.
**Source review:** superproject `6895e5168638` for the dependency and storage
boundaries below. The earlier implementation review retains its dated cost
evidence; this revision adds no timing result.
**Implementation evidence:** [Asset library implementation review](asset-library-implementation-review.md).

Use current code and the queue's completion receipts for implementation state.
The implementation review supplies earlier measurements, not evidence that
completed L1/L2 work remains open. Do not infer a new speedup from this plan.
**Related work:** [asset authoring, caches and delivery](../../related-work/asset-authoring-caches-and-delivery.md).

## Scope and owners

This plan owns the lifecycle of a file-backed asset, from authoring to a
selected runtime product and then to a distributed release. It also owns the
asset library's future editor-facing queries. It does not create a second
runtime asset loader, content compiler or game package system.

- [Asset manager](../../systems/asset-manager.md) owns `AssetId`, profile
  resolution and the Bevy asset-source boundary.
- [Content generation and reload](content-generation-and-reload.md) owns
  semantic content generations and their activation.
- [Asset preparation and residency](asset-preparation-and-residency.md) owns
  demand, CPU preparation, device upload and residency.
- [Authoring and tools](authoring-and-tools.md) and
  [inspection and workbench](inspection-diagnostics-and-workbench.md) own tool
  discovery and user interfaces. The current [asset inspector](../../tools/asset-inspector.md)
  is the first asset editor surface.
- [Asset authoring and prepared media](asset-authoring-and-prepared-media.md)
  owns editable sprite sources, motion-space binding, producer-owned music
  playback facts, and common SFX layer meaning. These extend source and
  consumer contracts; they do not replace this plan's validity/store owners.
- [Project build and distribution](project-build-and-distribution.md) owns the
  complete executable and game release workflow. This plan owns only the
  asset-store and content-update part of that workflow.
- [Prevalidated content artifacts](prevalidated-content-artifacts.md) is a
  separate, deferred proposal for prepared simulation content. It does not
  authorize deep asset scans during ordinary startup or development.

## Product contract

A developer can add a sprite, change a music cue, replace an SFX product or
register a new asset, publish the result, and restart the native game. That
work must not require a Rust rebuild when Rust code and schemas did not change.
A static web or installed release may rebuild or embed its selected content.
Hot reload is optional. A restart is an acceptable content activation boundary.

An old binary, old image, old audio file or old published selection remains
usable when it can do its job. Staleness and missing provenance are diagnostic
facts. They must not cause an automatic rebuild or a refusal in the normal
native-development path. A developer must be able to list stale items and
learn why each item is stale without a full asset rebuild.

Normal asset selection and reuse must trust local published metadata. Do not
hash all selected files during game startup, inspector queries, or every
publication. A targeted publish can compute evidence for the new product. A
high-stakes release can run a separate, explicit deep audit before it is
released. Reuse that audit result. Do not repeat the audit on every local read.

A genuinely unreadable asset may fail to load. The engine should keep the
active version or use a suitable placeholder when the owning domain permits
it. Do not turn a local media error into a demand for a clean asset store.
Authoritative mechanical content has its own semantic admission rules; this
policy does not remove those rules or authorize incompatible simulation state.

## Existing implementation and limits

The implementation already separates several concerns:

| Concern | Current owner or mechanism | Limit to remember |
| --- | --- | --- |
| Library declaration | `game/ambition_content_library/library.json` | Names producer families, paths and the catalog. |
| Asset roles and metadata | `authored/catalog.json` and `AssetManifest` | This is not a complete editor database. |
| Library imports and host selection | Game `pack.ron`; `ContentLibraries` | Providers import identities; the host selects one source per library. |
| Selected runtime files | `ContentLibrary::files()` and `LibrarySnapshot` | The selected publication owns managed generated roots. |
| Immutable products | Python `publication_store.Store` | New bytes are accepted once; selection and deep audit are separate operations. |
| Runtime bytes | Bevy `AssetSource` and `AssetServer` | Do not copy this loader into the inspector. |
| Editor read model | `tools/ambition_editor/asset_index/` | Selected membership and wider workspace inventory are different views. |
| Audio products | `music` and `sfx` producers in `library.json` | Music uses cue-level output; SFX exposes a bank. |
| Packaging | `scripts/package/package_asset_guard.py` | The complete game release is a separate concern. |
| Freshness reports | `scripts/content_status.py` | Its normal mode is advisory; strict mode is opt-in. |

The store has accepted bundles and one `published.json` selection. Runtime
selection creates a file map for the App. A selected sprite or audio file does
not require a Rust rebuild. The initial library load parses the manifest and
catalog. The sprite-sheet preparation step also runs at startup. This can cost
time even though registration needs no compilation. Measure each stage before
adding a new cache or an incremental editor database.

The metadata-only publication work is complete. In
[`publication_store.Store`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/publication_store.py),
`accept` copies and hashes new bytes in one pass. `publish` reads accepted
manifests and checks newly selected members for presence; it does not deep-hash
already selected payloads. `audit` owns the explicit deep check. Preserve that
separation. The earlier implementation review describes the cost before this
change.

The focused sprite review at `0905e4d` found followthrough in atlas build
eligibility and staging. [Sprite G6](sprite-generation-and-iteration.md#g6--reuse-the-existing-incremental-atlas-operation)
landed on 2026-11-29: an atlas rebuild restores the accepted pages and pack
state, checked against their digests, into private staging, so a recolour
patches its pages; eligibility passes the target digest memo. Whole
parent-bundle identities still trigger a rebuild (now a patch when only pixels
changed); separating consumed members from lineage is a later cut. Accepted
bundles stay immutable.

The development web packager also hashes all selected source files when it
builds its contract and again when it audits the composed tree. Its symlink
mode avoids copying bytes, not hashing them. Keep the full audit for release
packages. Provide a separate fast preview path for local web development.

## Implementation-proven boundaries

The code trace identifies four ownership boundaries that we should keep clear.

1. **Selected files versus editor inventory.** A selected runtime file is not
   the same thing as a loose or historical file visible in the workspace.
   Python and Rust tools must agree on selection, but the inspector may show
   a larger inventory. The implementation review records the current mismatch
   for published-only music, SFX and fonts. It also records differing behavior
   when a publication is absent or has a mismatched metadata identity.
2. **Logical address versus immutable physical address.** Content requests
   use stable `content://<library>/<logical>` names. Prepared sprite handles
   can use `content://<library>/__art/...` addresses that pin a specific
   bundle. GC must retain bundles held by an active game, not only the bundle
   named by the latest `published.json`.
3. **Full game closure versus shared library inventory.** An update must include
   its selected library members *and* game-owned content such as LDtk worlds.
   Sending the entire shared store can waste transfer bandwidth.
4. **Preview composition versus release audit.** Web preview and native editor
   loops must not run whole-library hash checks. Release packaging may run an
   explicit deep audit and pin the result.

Host registration (`fb1621179`) separates explicit selection from provider imports.
`EmbeddedPack::select_libraries` selects sources for the host; a different
selection for an existing ID is refused. Character registration and game-pack
publication import library identities. They retain a host selection and supply
the pack's default only when the ID has no selection. Reused imports validate
the declaration without loading the unused catalog, copying the active table,
or preparing its sheet metadata again. Native and served delivery use this
same operation; an enabled provider feature does not replace the host's source.

The selected-file contract is implemented in Rust and Python. Use it for
selected membership; keep the inspector's wider inventory separate. Future
dependency inspection extends owner evidence, not this contract into an editor
database or mandatory runtime service.

## Four independent operations

### 1. Author

An author changes source files, recipes, logical roles and references. A source
may be an SVG, RON, LDtk world, sound definition or another file that a producer
owns. Preserve its identity separately from its path and from the bytes of a
published product. Do not make the runtime game catalog a general editor
mutation database.

The editor should query a **derived, read-only index**. Source owners remain
authoritative for their own metadata. The index can include source records,
products, active selections, stale status, use sites and prior publications.
Build it in parts when a tool needs the information. It is not a mandatory
startup dependency for the game.

### 2. Produce

A producer turns source inputs into one or more runtime products. It records
its inputs and outputs when that evidence is available. It can accept the new
products into immutable storage without invalidating earlier usable products.

A normal focused publish should:

1. Run only the requested producer and affected shared work.
2. Write new products to a private staging area.
3. Copy a product into its immutable bundle and hash the bytes at most once
   while copying, if a digest is required for that product.
4. Publish a new selection by reading bundle manifests, without rereading the
   bytes of unchanged bundles.
5. Keep the old selection if that selection commit does not complete. An
   overall batch can fail after its declared policy selects a successful
   subset; report that committed result and retain old entries for failures.

The batch policy belongs to the producer. Sprite's successful-subset policy
and scenery's accept-before-select policy can both satisfy this contract.
Do not infer an all-or-nothing request from the atomicity of one selection
write. A5.2 reports the actual accepted and selected results.

These steps describe the target, not a claim that every current producer does
all five. Source freshness may be unknown; an unknown value is not a refusal.

### 3. Select

A selection maps logical paths and quality/profile choices to accepted product
versions. The runtime reads one coherent selection when a game or session
starts. The inspector uses the same selection to answer "what will load?".
It can also show old or loose products in a separate workspace view.

Do **not** require loose-file fallback as a permanent policy. Cheap focused
publication may be simpler. Keep the source resolver independent from the
store format so that an optional mutable development overlay can be added later
if measurements justify it. A future overlay must have visible precedence and
must not silently change a pinned release.

### 4. Deliver

A release freezes a selection of game content and library products for one
target. Distribution transfers the missing bundles, then changes the local
selection only when the required transfer is complete. Old selections remain
available for rollback while retained.

The first transport candidate is **rsync** over immutable bundle directories.
A later HTTP, CDN or IPFS transport should supply the same logical files and
selection data. Transport addresses and product identities are different
fields. Do not put `rsync`, HTTP or IPFS syntax into game asset references.
The installed game must be able to start offline with its local selection.

## Identity and metadata boundaries

Do not merge these concepts:

| Concept | What it identifies | Stability rule |
| --- | --- | --- |
| Source identity | Editable source object or recipe | A rename should not have to change its identity. A future editor may require explicit IDs. |
| Logical asset ID | A role the game requests | Remains stable across generated versions and physical moves. |
| Product identity | Exact generated artifact or bundle | Immutable after acceptance. A digest can identify its bytes. |
| Selection identity | A set of selected product versions | Can be pinned for a session or release. |
| Content epoch | Mechanical data admitted to a game session | Owned by the content-generation contract, not by the file store. |
| Location | Local file, static bundle or remote transport | Can change without changing the logical asset ID. |
| Residency | Loaded CPU or device representation | Bevy and domain owners manage its lifetime. |

These are design distinctions, not a mandate to add seven identifiers now.
Reuse current identifiers where they already have the required semantics. Add
an explicit stable source ID only when an editor needs a reliable rename or
reference-update operation.

A future editor-facing record should be able to report `logical_id`, `family`,
`owner`, `source`, `selected_product`, `selection`, `quality`, `uses`, `status`
and `provenance` as applicable. Unknown values are allowed. Its view must not
be a second authority that games need at startup.

## Dependency evidence has three meanings

**Planned contract:** share addresses and inspectable evidence across tools,
while retaining the meaning of each dependency. A single untyped edge cannot
answer all three questions below.

| Relation | Question it answers | Current authority |
| --- | --- | --- |
| Definition use | Which named definition does this authored value refer to? | Domain reference enumeration; `PreparedContentPack.resolved_references` |
| Preparation observation | Which input values affected this computation? | The compiler or producer that performed the work |
| Product derivation and selection | Which source/recipe made these bytes, and which version will this host load? | Producer receipt, immutable bundle manifest and selected-file contract |

A rename query follows definition uses. Reuse of a prepared result depends on
its observed inputs. Selection chooses accepted output versions. One query can
join these relations, but none substitutes for another. A source rename can
change provenance without changing the rendered or simulated result. A new
file in a discovered collection can change a result without changing an old
named reference.

The submodules already provide the required distinctions:

- Sprite [`recipe_state`](../../../tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/publication.py)
  compares file inputs, directory membership, target policy and toolchain
  facts. `read_record` records file reads and directory enumeration. The
  `direct_input` reader-count and name heuristic describes possible staleness;
  it cannot prove that mechanical data is safe to reuse.
- Music [`compiled_score_fingerprint`](../../../tools/ambition_music_renderer/ambition_music_renderer/musicir/model.py)
  covers audio semantics and excludes source-only event identity. Its source
  graph retains derivation for inspection and DAW reconciliation.
  [`render.dependencies`](../../../tools/ambition_music_renderer/ambition_music_renderer/render/dependencies.py)
  adds the renderer, resolved instruments, samples, processors and environment
  inputs used by the selected realization. Keep those owners separate.
- [`generate_library_content.py`](../../../scripts/regen/generate_library_content.py)
  already asks music and SFX for `owner_dependencies`. Its broader `evidence`
  also includes the tool tree and other sources. `music_cue_states` therefore
  distinguishes a change to the cue's render dependencies from a `shared`
  source change. Normal rendering keeps the latter unless explicitly asked
  to include it. Preserve that behavior; do not report this as a current
  whole-library rerender defect.

The next step is to make product validity, orchestration provenance and
selection evidence explicit outputs of their owners. Remove broad duplicate
currentness interpretation where the owning producer supplies a complete
answer. Keep source history for inspection without making an unrelated edit
invalidate the product. Where evidence is incomplete, report that fact and
use the existing conservative preparation policy.

Preparation observations include relevant failed lookups and defaults. If a
producer chooses a fallback because a file or instrument is absent, the later
presence of that input can change the result. Record the lookup and selection
policy or recompute conservatively. Likewise, record collection membership
when discovery uses a directory, and the selected environment resource when
it affects output. Do not hash an entire machine or every installed package
as a substitute for these dependencies. A producer may declare a broader
input set until it can make a narrower sound claim.

This has a concrete sprite followthrough at `0905e4d`:
`AuthoredSwingFighter.spec_for` uses an optional-file existence check. Since
2026-11-29 `read_record` records such a check: a missing path as `absent` in
the target recipe, so the file appearing makes the bundle stale
([Sprite G5](sprite-generation-and-iteration.md#g5--make-preview-and-build-reuse-describe-their-inputs)).
Scoped directory membership and target-policy fingerprints are unchanged.

### Migration and concrete removal

1. Use music as the first evidence adapter. Separate its own render identity
   from the wrapper's orchestration/source provenance. Keep the current cue
   selection and `shared` behavior during migration. Remove repeated
   whole-tool currentness calculation only after every output-affecting
   wrapper input has an explicit owner.
2. Use the sprite recipe as the second adapter. Preserve directory membership
   and target-policy observations. Explain one unchanged target, one changed
   target and one unresolved dependency through the same result vocabulary.
   This vocabulary carries evidence; it does not evaluate sprite or music
   semantics.
3. Let content preparation consume the exact selected metadata/product
   identities that affect mechanics. Let the inspector and package planner
   consume the same owner evidence. Remove their duplicate path or freshness
   inference when the corresponding adapter supplies it. Do not add another
   database or scanner that interprets the source languages again.
4. If this work crosses the current storage seam, move only the non-semantic
   bundle/selection utility out of the sprite authoring package.
   `generate_library_content.py` and `scripts/lib/art_publication.py` currently
   import that package for common storage. Producers supply root and tier
   policy. Rendering, MusicIR/SFXIR, sprite quality and invalidation rules stay
   with their owners. Do not merge repositories or introduce a shared authoring
   framework to perform this move.

Acceptance distinguishes an edit to a cue from an edit to a music review tool;
only the former changes the cue's render validity when the dependency owner
establishes that distinction. Add a source member to a directory a sprite
target enumerates; that observation must change. Make a previously missing
selected resource available; recompute the result or report why the explicit
selection still pins the prior resource. These are behavioral checks on the
two adapters, not a new permanent graph-compliance suite.

### Preparation reuse does not permit partial gameplay publication

An asset-library selection can retain old usable media and can contain products
from separate producer runs. A producer may accept successful outputs while
reporting failures in other targets. That selection is not itself an admitted
gameplay generation.

The [content-generation owner](content-generation-and-reload.md#link-one-selected-generation)
links the mechanical definitions, required modules and selected metadata into
one complete candidate. Incremental work can reuse unaffected results, but the
candidate has one admission and one activation boundary. A failed move edit
must not publish new sheet-derived collision facts merely because the image
producer succeeded. Purely visual media retain the existing reload policy.

This work does not open the hold on
[prevalidated content artifacts](prevalidated-content-artifacts.md). It needs
no serialized prepared-content cache, validation certificate, universal
intermediate format, new editor or cross-tool dependency service.

### Media semantics travel with the selected product

The [MA1 music packet](asset-authoring-and-prepared-media.md#ma1--export-playback-facts-link-game-music-policy)
adds a producer-owned playback description to the selected media. Old usable
audio retains its corresponding old clock, section, and layer facts. New
source timing cannot be paired with retained audio merely because the cue ID
matches. This is a product association, not a requirement to render stale
media or rehash payloads at startup. Game state bindings link to that selected
description under the normal content-generation policy.

[A5.2](authoring-and-tools.md#a52---carry-context-and-execution-results-across-clients)
adds owner execution receipts for editor repair. Keep built, accepted, and
selected states distinct. Sprite and scenery keep their existing batch
policies; one producer's failure does not erase another's successful receipt.
This reports publication work. It is neither a second freshness certificate
nor an atomic gameplay activation.

## The editor surface

The asset inspector can grow into an asset browser and editor workbench. Keep
its data API usable by command-line tools and agents. A graphical view is one
client of that API.

The first useful workflows are:

- Browse, filter and search by family, source, owner, quality and game use.
- Preview selected images and audio without materializing unrelated products.
- Show the selected version beside other available versions and loose files.
- List stale products and reasons using recorded inputs or cheap metadata.
- Show inbound and outbound references where the domain owners expose them.
- Publish a selected target and show the resulting selection change.
- Compare two selections, including added, replaced and removed products.
- Show store size, retained selection roots and garbage-collection candidates.
- Distinguish use by the selected game from repository-wide use. A game may
  use more than one library, and the inspector must not silently use a
  different library than its content checker.

The current CLI and served preflight do not yet carry identical selected
context. A5.2 resolves pack/library/tool selection once and carries it through
inspect and repair. A shared Python function alone is insufficient when an
HTTP caller supplies different defaults. Keep the context explicit without
requiring deep availability work merely to display it.

Later workflows can add safe rename/move operations, drag-and-drop bindings,
batch import settings, undo and edit transactions. Do not make runtime loading
wait for those features. Do not invent a second reference graph if the content
compiler or another domain owner already exports the needed relation.

## Startup and iteration cost model

Measure these costs separately. Do not call them all "asset registration":

| Phase | Expected scaling factor | Desired behavior |
| --- | --- | --- |
| Register one new catalog entry | Small authored edit | No Cargo build. |
| Accept a new bundle | New product bytes and staged files | Do not scan old payload bytes. |
| Change the selected publication | Manifest entries and changed units | Atomic metadata work. |
| Native startup | Selected manifests, catalog and prepared sheet metadata | No deep asset audit; record where time goes. |
| First visible use | Needed decode, device upload and audio work | Prepare on demand under residency policy. |
| Inspector search | Indexed metadata | Do not decode every asset or render on status requests. |
| Web development composition | Selected file list, symlinks or serving roots | No automatic release-level deep hash audit. |
| Release package | Selected closure and target conversion | Deliberately more expensive; may embed or recompile. |

Measure cold and warm launches, changed and unchanged launches, release and
debug profiles, catalog entry counts, sprite-table size and selected file count.
Report wall time by phase, bytes read, file metadata operations, and bytes
hashed. Do not infer a startup regression from publication time alone.

## Cleanup and history

The store should eventually retain immutable selection snapshots and explicit
pins for released builds. A garbage collector can mark all bundles reachable
from the current selection, pinned releases and chosen rollback history. It can
then list unreferenced old bundles.

Start with a **dry-run report** that names each candidate, its size, age and
reason for retention or deletion. Actual deletion is an explicit action. Use
a grace period and account for active readers or package jobs before deletion.
The loader can read version-specific bundle addresses after the current
selection has moved. An initial cleanup tool should run only while no game or
package job uses the store; persistent pins protect shipped releases. A later
online cleanup system would need active-reader leases or another equivalent
lifetime rule. Do not verify every stored file to decide if it is reachable.
Keep the current selection and every pinned release usable after cleanup.

Retention defaults, pin syntax and a concurrent-reader protocol are not fixed
by this plan. Set them when GC has a real operator and storage measurements.

## Delivery and update seams

Developer-to-developer synchronization is implemented by
[`scripts/sync_assets.sh`](../../../scripts/regen/README.md#synchronize-accepted-generated-content-between-development-machines).
It transfers the captured shared-library selection, missing manifests and
payloads via rsync, publishes through the existing store, and retains the
previous selection. It does not yet implement a game/platform-specific release
manifest, an online GC pin/lease protocol, or released-build activation.

An initial content-only update can use this order:

1. Select an immutable release manifest for the target game and platform.
2. Compare bundle names/identities with the installed release.
3. Transfer missing bundles into a staging root with rsync.
4. Use an explicit release-time or download-time audit policy when needed.
5. Atomically install the new selection or release pointer.
6. Restart or activate the new content under the owning session policy.
7. Retain the previous selection for rollback.

Start with a full selected-game content closure, not the whole shared library.
The closure can include fonts, backgrounds, music, SFX, sprite metadata, worlds
and game-owned files. Do not assume everything belongs to one library. Keep
bundle size and dependency shape visible. One large SFX bank can make a small
sound change expensive to transfer; many small bundles also cost metadata,
files and open operations. Measure before changing producer granularity.

Remote or user-supplied content is a different trust boundary from a local
accepted bundle. Validate untrusted inputs at installation or admission as
needed. Avoid full deep checks during each ordinary trusted local read. A
publisher signature or compact validation proof may be useful for higher-risk
releases, but neither is required for the first rsync workflow.

## Work slices and promotion triggers

These are possible work slices. They are **not** a second execution queue.
Only [the live queue](../queue.md) selects implementation work.

| Slice | Promote when | Completion evidence |
| --- | --- | --- |
| L0. Cost inventory | Startup or publish time obstructs a real iteration. | Trace native parse, sheet preparation, watch scans, publication hash/stat work, web preview composition, and first visible use separately. |
| L1. Metadata-only publication — complete | Preserve the queue receipt; reopen only for a new measured defect. | New bytes are accepted once; selection uses stored manifests, not deep checks of old members. |
| L2. Common selected-file contract — complete | Preserve the queue receipt; extend for a new file family through the same contract. | Rust and Python use selected membership; workspace-only files remain visible separately. |
| L3. Fast preview composition | A web preview rehashes all selected files. | Preview can compose a linked tree without a release audit. Explicit release auditing remains available. |
| L4. Selection receipts and GC | Historical bundles consume useful storage or rollback needs pins. | Report reachable and historical bundles; explicit offline cleanup retains live and pinned versions. |
| L5. Rsync content updates | A second installation needs content-only updates. | Transfer missing bundles in a full game closure, install selection last, restart offline, and roll back. |
| L6. Editor mutations | A real authoring operation needs stable rename, reference edits or batch changes. | One source owner performs the mutation; inspector queries update without becoming authoritative. |
| L7. Other transports | A real release needs HTTP/CDN/IPFS or remote streaming. | Same logical identities and selections; no transport-specific references in game content. |

L0 does not authorize a new binary cache by itself. If existing parsing is
cheap, do not add one. L1 must not introduce extra integrity checks. A separate
prevalidated simulation-content project retains its own execution gate.

## Acceptance and forbidden regressions

- Native registration, regeneration and focused publication can finish without
  a Cargo rebuild when Rust code and schemas are unchanged.
- A stale but usable binary or media product does not block a developer demo.
  A query can name its stale status and reason.
- Ordinary startup and publication do not deep-hash unchanged selected media.
- Restarting a game selects a coherent published snapshot. Hot reload is not
  required to satisfy the edit-to-play contract.
- A status or browse query does not decode the whole library or rerender art.
- The inspector distinguishes selected, other available and absent products.
- Music, SFX, fonts and any other loaded file family use the same selected-file
  rules as sprites, or document a real separate source owner.
- Packaging can embed content and rebuild for a static distribution.
- Cleanup cannot remove a current or pinned release. Remote updates install a
  selection only after the required files are present.
- No design step requires a central service or an online connection for a
  local game or local authoring session.

## Deferred choices

- Whether focused immutable publication is fast enough to avoid a mutable
  workspace overlay. Measure it before choosing. A mutable override adds a new
  precedence rule and must never silently override a pinned release.
- How much of the editor index to cache, and when to update it. Start from the
  current inspector's derived queries.
- Stable source-ID and rename policy. A first transactional rename customer
  should determine it.
- Default bundle granularity and automatic dependency closure for transport.
  Start from actual change and update-size measurements.
- Selection pin/retention policy and concurrent GC handling.
- Package compatibility, publisher trust, optional signatures, remote
  credentials and network recovery behavior.
- HTTP, CDN, IPFS and on-demand streaming. The transport interface can be
  designed later without changing logical asset identity.
