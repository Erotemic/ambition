# Procedural extension execution, state and generations

**Scope:** the execution, state and generation contract for procedural
extensions. It refines the [extension model](extension-model.md).
[Packets](fast-iteration-implementation.md) name the source edits and tests.
Existing domain protocols keep authority over combat, bodies, items,
construction and persistence. Names in schematic examples are protocol roles,
not always Rust items.

## Current shape

| Contract part | Implementation |
| --- | --- |
| Descriptors, schemas, records, canonical digest, typed ports, `Invocation` | `ambition_extension_sdk` (no dependencies) |
| Admission, serial order, staged writes, fault discard | `ambition_extension_host` (`admission`, `exec`) |
| Body-attached state | `BodyRecords` (`extension.body_records`), retired with the body |
| Room story state | Body-attached records on the live room root. Each new room instance has a new root. Joining an existing room retains its root and records. Retirement removes its records and pending observer state. |
| View-attached state | `ViewRecords` on each local view. Camera entries use presentation frame time. Records retire with the view, reset on code or view-scope changes, and do not enter rollback or saves. |
| Session-attached state | `SessionRecords` (`extension.session_records`), a required component of `SessionRoot` |
| Idle ticks | `IdlePolicy::{Invoke, ResetState, ResetStateExcept}` |
| Schema evolution on reload | `StateSchema::migrate` by field tag; a changed field kind, attachment, or save policy is refused against live and saved schemas |
| Save eligibility | A save road (`SaveRoad`) is offered with its adapter. `SessionDurable` keeps a `per session, kept durable` record in the durable world save (`ambition_platformer2d_runtime::module_save_road`), as the schema and the values in wire form, and a load migrates it by tag. `BodyDurable` (2026-11-16) keeps a `kept durable` body record under the body's durable identity (the `SimId` of an authored or provider-staged occurrence): it outlives the live body, and a body built again with that identity (its room entered again, a loaded save) takes it back once, when it is built. A body the simulation minted has no durable identity, and its records retire with it. `Checkpoint`, and records of a group's room root (whose identity is a room instance, not a room), have no road and are refused at admission or retire with their scope |
| Module identity in the generation | `extension.modules` section of the prepared content identity (`ExtensionGeneration`) |
| Loaded code | `ambition_extension_wasm` (wasmi, deterministic, fuel, every call from the file's starting image, in a reused instance put back to it when loading proves it can be; an importing module is refused) |

Open against this contract: the deterministic fault policy (today a fault is
counted in `ExtensionFaults` and the session continues), a checkpoint save road
when a declaring customer requires it, and durable references to unloaded
entities. Body durability and production observations already have customers;
the [procedural authoring receipt](first-class-procedural-game-authoring.md#acceptance-receipt)
remains complete within its fixture. The source review below adds returning
durable schemas, script binding identity and initial-value equivalence as
bounded follow-through. It does not reopen the initial state-store campaign.

Before code replacement is staged, the host checks every known saved schema
from the composition's save roads. Candidate session admission checks the
candidate's own frozen save. Direct restore checks before any domain restores
state. A change to an existing field tag's kind, attachment, or save policy is
refused. The old generation stays usable. Compatible field additions,
removals, renames, and reordering migrate by tag. State under an unloaded
module's key stays opaque; adding that module later must honor its saved
schema. A new schema key declares new state and does not migrate old values.

Linked declarations start with `CodeIdentity::StaticNative.build` absent.
Desktop hosts set it from a digest of the running executable before generation
identity or admission. Linux reads `/proc/self/exe`, so replacing the launch
path during a rebuild cannot identify the old process as the new executable.
The digest is cached outside simulation. Descriptor and generation identity
include it; semantic declaration comparison excludes it. Browser and Android
hosts cannot use the process executable for this purpose and report the build
identity as unavailable. Their artifact loaders still need to supply it.

Camera entries run through the shared executor with `InvocationClock::Presentation`.
Simulation entries use `InvocationClock::Simulation`. A module contains entries
from one clock domain. Admission prevents a camera entry from writing body or
session state. Camera-only replacement publishes without a mechanical session
rebuild and does not change the gameplay generation identity. See
[camera compositions](../../systems/camera-and-visual-profiles.md).

## Restore returning durable schemas at publication

**State:** source-confirmed adoption gap at `c903d99e8c2e`, reviewed
2026-11-29. A Python transition model supports the predicted result; no native
reload, save or replay was executed in this review.

Pulse Forge's [progress recipe](../../../examples/projects/pulse_forge/recipes/progress.rhai)
keeps a durable body counter. Its
[project-state test](../../../examples/projects/pulse_forge/host/tests/project_state.rs)
proves save/load, incompatible replacement and incompatible readdition after
removal. Keep that receipt. The missing case restores compatible code while
the same body or session remains live.

The current [host publication](../../../crates/ambition_extension_host/src/reload.rs)
removes departed schemas' rows but keeps their `BodyRecords` and
`SessionRecords` stores. A returning key has no before-schema, so ordinary
retained-schema migration skips it. Saved-schema validation checks compatibility;
it does not install the saved values. The
[save adapter](../../../crates/ambition_platformer2d_runtime/src/module_save_road.rs)
adopts body state only for `Without<BodyRecords>` and session state during an
active save restore. Neither condition holds for these surviving scopes.
The first returning invocation therefore reads the initial record. The next
save mirror can replace the retained opaque row with that default-derived
value through [`merged_rows`](../../../crates/ambition_extension_host/src/save.rs).

For a saved counter of 60 and an entry that increments once, the source model
predicts 1 after removal and compatible live readdition, instead of 61. A
retained schema and a freshly constructed eligible body are controls. This is
a transition beyond the existing incompatible-readdition fixture, not evidence
that ordinary durable save/load is absent.

**Required boundary.** At admitted module publication, the persistence adapter
adopts saved values for newly admitted durable schema keys into eligible live
scopes before the first invocation or save mirror. The host supplies the
before/after membership relation; the adapter supplies the existing saved rows,
stable body identity and compatibility/migration operation. Preserve retained
live records. A new key with no saved row initializes normally; transient
readdition still starts fresh. Code, adopted state and the new local rollback
baseline become visible under the existing publication policy.

Do not retain every departed live row, remove whole record components, replay
the entire save restore, or import missing rows each tick. Those choices can
restore unrelated state or import a saved future into a rewind. The useful
shared fact is the changed schema membership of this generation, not a second
record store. [Fallible source discovery](content-generation-and-reload.md#module-discovery-must-distinguish-failure-from-removal)
separately prevents a failed scan from causing an unintended removal.

**Native acceptance:** extend the real project-state path with a nonzero
counter, remove its module, keep the authored body live, restore compatible
code, invoke once, and inspect both live and mirrored saved values. Keep a
second populated module active throughout. Retain incompatible-readdition,
new-key initialization, transient reset and fresh-body controls. Cover the
equivalent session record and a populated rebase/replay within the new
generation. Later ticks must not readopt a saved future. Preparation/adoption
is work at changed generation membership; ordinary invocations gain no new
saved-row lookup.

**Landed 2026-11-30.** `publish_staged_replacement` computes the schema keys
the new generation admits that the old one did not. It runs each
`SchemaArrivalAdopter` a composition installed
(`reload::adopt_arriving_schemas_with`) once, after the new generation is
admitted and before any invocation or mirror under it. The host names no
save. The platformer save road's `adopt_returning_durable_records` adopts
saved rows for exactly those keys. Session-durable rows go to the session
store; body-durable rows go to each live body with a durable identity,
through the existing `adopt_saved_rows` compatibility and migration. It does
nothing before the loaded save is applied, since the restore gives every row
back then. Retained records are untouched; arrived keys have no live record,
because departure removed it. A key with no saved row starts from its initial
value. Transient keys are not adopted. Nothing runs per tick.

A temporary probe (not kept) followed Pulse Forge's project path. The progress
counter reached 61, its module file was removed (the live record went, and the
saved row stayed), and the same source was restored. At publication the
counter read 62 (61 adopted, plus that tick), and 5 ticks later 67. The
mirrored save row followed it. Before the change, the source model predicted
a restart from the initial value. The session-record twin, a populated
rewind inside the new generation, and the second-module and fresh-body
controls were not exercised. The existing `project_state` receipts
(incompatible readdition among them) pass.

## Saved-row identity validation (new durable-session customer, 2026-10-11)

**What landed (2026-10-12):** the schema written in a saved row is its
identity. `adopt_saved_rows` refuses a row whose label names another
schema, and refuses every row of a schema that two rows give (the live
record keeps its value; each refusal is a problem line). `merged_rows`
drops a saved row when its label OR its written schema is one the road
keeps, so a mislabelled row does not stay as a ghost beside the live row;
an unadmitted module's rows stay unchanged. Witness:
`ambition_extension_host a_saved_row_is_the_schema_written_in_it`; three
poisons (no label check, no duplicate refusal, merge by label) each fail at
their own assertion. Not changed: an undecodable row of an unadmitted
module stays by its label, as before. The text below is the case as found.

`crates/ambition_extension_host/src/save.rs:71-101` decodes the stored
`StateSchema` and selects the admitted record by `written.key`. The outer
`SavedRow.key` is not compared with that decoded key. The merge path instead
selects retained rows by the **outer** `SavedRow.key`. A saved row with
conflicting keys can therefore be adopted under one identity and retained
under another. Duplicate entries for one embedded schema can also make the
last row win without an explicit duplicate policy. The ordinary writer
produces consistent keys, but the load path must still validate its input.

**Severity and scope:** normal saved output is internally consistent;
this review has not demonstrated a corrupt production save. The input
validation hole matters for imported/edited saves, dormant module state,
and schema migrations. Rank it as a bounded durability-integrity repair,
not a reason to rewrite persistence or block unrelated rendering work.

**Contract:** the outer key is an index and a readable label, not a second
schema authority. Validate `row.key == written.key` before adoption. Reject
or diagnose duplicates before they change an admitted record. On an invalid
row, keep the active record or its defined initial state; do not silently
change another schema. Preserve still-unadmitted modules' rows and their
migration data exactly, as the existing save road intends. Apply these rules
at the domain save adapter, not in each game.

**Witness:** save a valid durable record, then load one copy whose outer key
names another schema and a second copy with a duplicate embedded key. Neither
may overwrite an unrelated admitted record or reappear as a ghost row after
merge. Verify unchanged valid save/load, migration by field tag, an unloaded
module's dormant row, and New Game reset. Poison: remove the key comparison;
the mismatch fixture must fail. This is a bounded I5 follow-up, not a new
persistence backend.

## Contract boundary

The procedural SDK offers immutable definition handles, typed observation
batches, extension-owned state access and typed request builders. It does not
export a reflective view of arbitrary engine components. A native Bevy plugin
can use raw ECS APIs in the separate engine tier, with the normal ownership and
rollback obligations. Native trust is not a security sandbox.

The host adapter owns marshaling, admission, ordering and participation. Each
installed domain owns its read projections, request decoder and reducer. A
module cannot claim a domain port merely by putting its name in a manifest.
Installation provides an actual executable adapter and compatible contract.

A module descriptor contains:

| Field | Meaning and admission rule |
| --- | --- |
| Provider and module key | Namespaced stable identity; duplicates reject unless an explicit replacement policy applies before admission |
| Semantic API version | Exact supported major and declared compatible minor range; do not infer compatibility from Rust crate semver |
| Code identity | Digest of exact executable input plus binding/runtime determinism profile; native identity also binds the selected target/build |
| Entry points | Stable entry keys, public semantic phase, declared reads, state writes, request ports and ordering requirements |
| State declarations | Complete namespaced schema IDs, revisions, canonical shape digests, scope, limits and lifetime policies |
| Requirements | Installed port versions, selected capability support and cross-section references |
| Execution profile | Numeric rules, deterministic work and allocation limits, imported services, target support |
| Diagnostics | Source spans/maps and human-readable field names; not substitutes for identity |

Duplicate keys reject. Do not compare function pointers to certify equivalent
providers. Admission is App-local and seals the selected installed profile.
A candidate prepared against profile A cannot activate after the composition has
changed to profile B without re-admission.

## State schemas and storage

A schema defines tagged fields with fixed-width scalars, finite numeric values,
records, enums, bounded sequences, bounded maps and semantic references. Give
sequences/maps explicit element and byte limits. Never put usize, pointer values,
Rust layout, a process hash seed or a Bevy Entity bit pattern on the wire.
Bounded does not mean an arbitrary low gameplay limit: the module declares its
capacity, the host admits an aggregate resource budget, and overflow has a typed
deterministic result. Records and arrays can express graphs through stable keys.

Each schema declaration specifies these independent policies:

| Concern | Required declaration |
| --- | --- |
| Ownership | Which provider writes these records; foreign access requires an explicitly installed port |
| Attachment | Entity-associated state or a resource scoped to a session/world/domain occurrence |
| Rewind | All future-affecting state participates; there is no authoritative-but-unregistered option |
| Lifetime | Spawn/despawn, room residency, session retirement, encounter end and permanent-world ownership |
| Save eligibility | Transient, checkpoint, or durable-world policy with the persistence owner's adapter |
| References | Live semantic entity reference, durable object identity, definition reference, or local record key; null/missing behavior is explicit |
| Canonical encoding | Ordered tags, widths, lengths, numeric rules and key ordering, plus a shape digest |

A module's schema ID is provider plus local key, not the last segment of a Rust
type name. Two modules may both define a local `State`. Revision changes cannot
reuse an old shape digest. Reject contradictory duplicate declarations. Initial
admission uses exact schema matching; forward compatibility needs an explicit
codec rule. Do not silently default an unknown authoritative field to zero.

### Prepare script bindings without losing schema identity

**State:** source-confirmed binding collision at `c903d99e8c2e`, reviewed
2026-11-29. The executed evidence is a source-checked map model, not a Rhai or
native invocation. No shipped content collision is claimed.

The [SDK script adapter](../../../crates/ambition_extension_sdk/src/script.rs)
uses `state_name` to shorten each writable schema to its last dot-separated
segment. `invoke_script` constructs those named values and later reads each
original schema's output under the same short name. Rhai's
[`to_dynamic`](../../../crates/ambition_extension_rhai/src/lib.rs)
collects them into one keyed map. Host admission checks full schema keys;
the declaration parser resolves a `writes` spelling by the first matching
local key, without its revision. Neither rejects this shortened-name ambiguity.

One entry can legally write `left.cooldown` and `right.cooldown`, each with a
`ticks: u32` field. Values 3 and 9 become one `this.state.cooldown` value; a
no-op roundtrip can write that one value back to both full-key records. Equal
field shapes allow this without a conversion fault. Existing multi-record
entries such as [GNU-ton](../../../game/ambition_content_modules/src/gnu_ton/conductor.rs)
demonstrate the need for separate records, though their current names do not
collide. Authoring should not depend on globally distinctive display suffixes.

At the existing `PreparedScript::bind`/SDK binding boundary, resolve each
entry's writable schemas and fixed trigger/read codecs once. Retain exact
schema keys in the result, including provider, local key and revision. Give
the author an injective spelling: an explicit key/revision under the module's
provider context, or checked aliases to complete keys. A shorter spelling is
valid only when it resolves uniquely, including at declaration. Unique short
names can remain compatible. An ambiguous legacy spelling
must refuse before publication with the file, entry and both keys named;
map insertion order must not decide which state survives. Both conversion
directions use the same prepared mapping.

The binding belongs to the prepared code, schema and installed-port generation.
Rebuild it on replacement; generation-local indexes are not saved identity.
Keep dynamic record and request validation, fresh observations and bounded
staging. A request's runtime alias still needs checking. This extends existing
prepared dispatch and supplier binding rather than adding another registry,
interpreter or reflection path. It can remove repeated descriptor-derived
schema filtering and fixed port lookups from invocation; no timing benefit has
been measured.

**Native acceptance:** run the same-shape, two-key no-op through real Rhai and
committed host records, then change one record independently through the
supported spelling. Compare with native/WASM exact-key controls and the
existing unique-short-name case. Include a declaration whose keys differ
only by revision, so first-match local-name resolution cannot pass unnoticed.
Refused ambiguity retains the old code and
state. Accepted binding changes must rebind at publication and survive
populated replay without old ordinals selecting new records. Do not weaken
host schema identity or reject legal native/WASM declarations solely because
an old script convenience name is ambiguous.

**Landed 2026-11-30.** `EntryStateNames` (SDK `script.rs`) is built when a
script is bound (`PreparedScript::bind`) for each entry the script runs, and
kept with that code. A replacement binds again. It retains each written
schema's index in the module, so the exact key with its provider and revision.
A schema's name in `this.state` is its short name when no other schema the
entry writes shares it, so existing unique names are unchanged. When the short
name is shared, the name is the whole key (`this.state["left.cooldown"]`).
When the entry writes two revisions of one key it is `key@revision`. Both
conversion directions use this one mapping, and `invoke_script` no longer
filters schemas per call. A script that writes a shared short name faults
naming the candidates and commits nothing; map order never picks a record.
That legacy spelling is refused at its first invocation, not at publication,
because a script's property use is not known before it runs. No shipped
script collides. A native entry gets no names and is never refused for its
schemas' suffixes. In a Rhai declaration, `writes: ["key"]` that matches
several revisions is refused with each `key@N` spelling listed, and
`key@revision` selects one. A temporary probe (not kept) ran real Rhai
against committed host records under the sync-test host. One entry wrote
`left.cooldown` (initial 3), `right.cooldown` (initial 9), `pair@1` and
`pair@2`, with `left` changed alone after tick 10. Left reached 33; right and
`pair@2` stayed at their initial values; rollback health held. A
`this.state.cooldown` write faulted every invocation with no record
committed, and `writes: ["pair"]` was refused at bind. Native/WASM exact-key
controls were not run; their path does not use these names.

### Initial physical implementation

Start with safe concrete host-owned storage registered through the existing
RollbackRegistrar resource/component mechanisms. The initial active store can use
schema-indexed bounded records keyed by scope and semantic attachment. It contains
only active extension-owned state, not engine health/body/item mirrors or the
whole durable world ledger. Schema metadata is immutable generation data, shared
across snapshots rather than copied per tick.

Ordered maps and owned values are a correctness reference, not an excuse to copy
all records for each invocation. Stage changed records in a bounded write set.
Queries read only their declared projection. Register or partition records by
lifetime before adding dormant-world support. Physical pages/chunks, immutable
sharing and copy-on-write are M2 choices; the active/durable ownership split is DO.

Use the existing rollback_resource_clone_checksum method for the reference store.
Its Clone must preserve the old logical values: deep-copy mutable values or share
immutable versioned chunks whose writers detach before mutation. Supply a canonical
logical-value checksum, not a presence-only probe. A shallow Arc clone of mutable
records is not a snapshot. Do not prescribe whole-store deep copies as the final
layout before M2. A clone-backed layout can remain when measured costs justify it. This method exists in the current registrar
and avoids inventing a decoder with hidden access to the live World.

In particular, the current SnapshotState decode function receives a Reader, not
a schema registry or World. Do not implement a schema-dependent decoder by
consulting process globals. Save/artifact decoding can take an explicit frozen
schema context. A future canonical snapshot storage implementation must either
be self-describing within its bounded wire format or add a deliberate backend
context contract, with the same generation checks. It is not required for the
first correct clone-snapshot implementation.

The host supplies one canonical codec and checksum traversal for logical records.
An extension author supplies a schema and values, not a per-mechanic SnapshotState
implementation. Generated native typed accessors and script bindings use this
same logical layout. This design does not require a dynamic Bevy component for
every schema in the first implementation.

The current registrar uses concrete generic types. The current rollback registry
lists metadata; it is not a dynamic serializer. Therefore the host must register
the concrete store, enroll its live population, and test real GGRS restoration.
Adding a descriptor row alone does none of those things.

Bevy 0.19.1 does support dynamically described components. That makes native ECS
column storage a later option, not an impossibility and not an automatic rollback
solution. Its layout/drop/thread-safety requirements belong to the adapter.
Keep that unsafe work out of the default SDK. Compare it with safe typed chunks
under M2 before changing storage. [Primary references](extension-iteration-evidence.md)
document the relevant upstream contracts.

### Share initial-value equivalence with record elision

**Bounded secondary finding, source `c903d99e8c2e`.** The
[host](../../../crates/ambition_extension_host/src/exec.rs) avoids materializing
an absent record when `commit_to` finds it equal to the schema's initial record
by `PartialEq`. `state_is_initial`, which drives `SkipIfInitial`, additionally
compares exact wire bytes, explicitly including the sign of zero.

With initial `+0.0`, an accepted `-0.0` write is elided for an absent row, so a
later read yields `+0.0` and an idle invocation skips. If a previous nonzero
write already materialized the row, the same write retains `-0.0` and the idle
invocation runs. A source-derived float/branch probe confirms that distinction;
it is not a native gameplay or rollback-divergence result.

Use the same intended initial-value equivalence at elision and idle dispatch.
The current explicit exact-wire rule is the compatibility control. Preserve
the ordinary comparison as a fast rejection of non-initial values and retain
elision for exactly initial rows. Do not change the separately deliberate
checksum normalization in this correction. One native host test should write
the same signed-zero value with and without prior row materialization, then
check the read and idle decision, with exact-initial and non-initial controls.
No new storage scheme or broad float campaign is required.

**Landed 2026-11-30.** `is_exactly_initial` in `exec.rs` checks ordinary
equality as the fast rejection, then exact wire bytes. Elision
(`commit_to`), `SkipIfInitial` (`state_is_initial`) and `ResetState`
(`reset_idle`) all use it. A `-0.0` written over an initial `+0.0` is now
stored whether or not the row existed. It reads back `-0.0`, an idle
invocation runs, and an idle reset puts `+0.0` back. A row that is exactly
initial is still elided. Checksum normalization is unchanged. A temporary
predicate probe (not kept) checked three cases: `+0.0` initial, `-0.0` and
`1.0` not. The native write-with/without-materialization host test was not
added (bug fixes add no permanent test); the shared predicate makes the two
paths one decision by construction.

### Reference and population rules

Use the existing SimId semantics and per-spawner counters. References also carry
the owning session/spatial scope where needed to distinguish simultaneous worlds.
Do not replace semantic IDs with an unrelated global integer allocator.
Ephemeral host handles may use generation-checked slots for efficient calls;
those slots are not authoritative identity and cannot be saved or compared by peers.

Restore entity existence and its mapping before resolving live references.
A rollback resurrected body must reconnect to its records. A record that survived
room residency may instead contain a durable identity for an unloaded object;
it must not force that object into the live ECS or become a dangling Entity.
Rebuild lookup indexes after restore. Missing references obey the schema's stated
required/optional policy and produce diagnostics, not whichever object reused a slot.

Spawn requests use the existing domain constructor and identity allocator.
An accepted spawn may reserve a deterministic semantic identity and return an
acknowledgment at a declared boundary. An extension cannot query a not-yet-created
body as if deferred Commands had already run. Allocation counters, pending
requests that span ticks, cursors, cooldowns and event-consumption latches are
all authoritative state if they influence a later tick.

Resource records require the same population, scope and retirement tests as
components. Avoid a process-global store leaking state across Apps or sessions.
If a backend snapshots one composite resource, partition records by lifetime and
account for the cost; do not assume that splitting an internal map automatically
makes snapshots incremental.

### State work and complete lifetime

Every schema carries a deterministic initialization rule, maximum admitted size,
writer, attachment and retirement policy. Initial values are admitted content or
results of deterministic code; they do not read the current camera or wall clock.
Record keys are stable within their declared owner scope. Deleting an actor cannot
leave entity-attached records live merely because their values still decode.

Treat references as typed meanings: a live actor, a durable occurrence and a
content definition are not interchangeable strings. Validate referential integrity
at admission, state commit and the relevant restoration boundary. Optional missing
references may remain explicit; required references cannot silently bind to a
replacement with the same display name. Keep a dormant reference without forcing
its target into live ECS.

There is no cross-tick authority in unregistered inboxes, VM globals, native statics,
retry counters or cached query cursors. A continuation that yields because of a
work budget records its state and wake condition. A deterministic budget has an
explicit refuse/yield/fault outcome; machine load does not decide it.

Separate the full canonical reference checksum from an optimized checksum. The
existing registrar's u64 checksum is a replay diagnostic with finite collision
space, not a proof of identity or an artifact-authentication primitive. Test every
future-affecting field's sensitivity and compare optimized hashes/restores to a
full logical reference. Hash schema, ownership, attachment and values under the
appropriate generation contract, not only the record count.

## Invocation protocol and scheduling

The conceptual call is:

```text
invoke(entry, generation, tick_context, read_batches, own_state)
    -> staged_own_state_changes + typed_requests + diagnostics
```

This is a semantic contract, not a requirement to serialize every argument for
a static Rust call. Native adapters may borrow safe typed views. Portable calls
use bounded linear buffers or handles with defined lifetimes. No borrowed view
survives the invocation, state commit or world mutation barrier.

Entry points declare batch scope, data access and public phase requirements.
One invocation may process a bounded actor/encounter batch; do not require a VM
reset/crossing per entity. Subdivision must preserve the specified read cut, state
transaction and domain ordering. The host cannot change gameplay by choosing a
different optimization batch size. Public phases
state facts, not the names of private functions. For the first combat customer,
map them to the already installed ordering in
`crates/ambition_platformer2d_runtime/src/combat_schedule.rs`:

| Semantic point | Input/output contract |
| --- | --- |
| Control intent contribution | Read the previous settled facts and current admitted input; submit to the existing accepted-control owner before its reduction |
| Technique execution | Run when the owning move occurrence invokes its installed technique; preserve issuer, launch occurrence, target and contact provenance |
| Pre-resolution domain requests | Emit to a specific owner before that owner's existing consume barrier; do not retroactively affect an earlier phase |
| Settled result observation | Read accepted contact/reaction facts after the owner publishes them; follow-up actions run only at the next declared eligible phase |
| Confirmed host effects | Handle irreversible work outside speculative simulation, authorized by the existing session confirmation service |

Do not create every phase eagerly. I4 installs only the phases required by its
concrete fixture and documents their exact mappings, flush barriers and run
conditions. A new body-controller entry must use A4's published contribution
contract, not insert a second velocity writer.

Resolve entry ordering at admission. Explicit before/after dependencies name
public phase/entry keys, not internal SystemSets. Reject cycles and unavailable
required phases. Begin with serial invocation in an admitted stable order. Parallel
execution is an optimization only when declared accesses and deterministic buffer
merging establish identical results; it is not achieved by running opaque callbacks
concurrently and sorting their damage afterward.

### Prepared dispatch preserves each invocation's read cut

Under the [execution specialization contract](execution-specialization-and-work-selection.md),
admission owns the prepared entry lookup, ordered trigger spans and static
supplier/schema/reply relationships. The existing admitted metadata and codec
maps already use `Arc`; preserve their sharing. Bind handles to that admitted
generation, and rebind retained symbolic addresses when a new generation is
published. A removed handler follows the existing unavailable/unbound outcome;
an old ordinal must not select a new handler.

Bucket pending triggers once, then execute in admitted entry order and original
queue order within each entry. Keep the current pace sampling and native request
lowering order. Each invocation obtains fresh observations at its declared read
cut after earlier ordered commits. Do not batch mutable observations across
those commits. Prepared dispatch removes repeated relation lookup; it does not
remove dynamic output validation, bounded write staging or fault discard.

The [addressed inbox plan](addressed-behavior-inbox.md#prepared-routing-and-active-delivery-work)
owns lifecycle-correct address views and journal-derived ready/waiting work.
Those projections are derived from canonical state. Cache or worker availability
cannot decide whether an invocation runs; use synchronous preparation or the
existing serial path when a projection is unavailable.

### Queries

Domain ports expose deliberate immutable projections: body pose/velocity and
status facts, settled contact results, spatial query results, item/progression
observations and installed definition metadata, as each owner supports them.
They do not expose every private field by name.

Every query specifies scope, simulation phase, ordering, numeric conventions,
absence behavior and bounds. Reuse the owner's state-first selection and stable
identity tie-breaks where behavior depends on order. Canonical snapshot ordering
by semantic ID is a different job. Never replace closest-target ordering with
ID ordering merely because both are deterministic.

Prefer batched projections and batched requests over one FFI call per component.
Start with simple bounded selection and known-owner query ports, not a universal
query-language compiler. A spatial index remains owned by the engine; an
extension's graph may use its results without maintaining a second physics world.
If pagination is needed, its cursor pins the observation phase/generation and
explicit sort order; it cannot continue over a changed World silently.

### Writes, failures and domain acceptance

[Domain contracts](extension-domain-contracts.md) is the detailed owner for port
cards, grants, invocation identity, same-tick delivery and result semantics.
A submitted request is not an applied action. Keep domain arbitration distinct
from transport ordering, and use the domain's compound action contract where a
cost and effect must succeed together.

Invocation writes are staged until the host validates schema bounds, ownership,
phase eligibility and output budgets. A trap or rejected invocation exposes none
of that invocation's writes or requests. Scratch state is discarded. This is a
bounded extension-buffer transaction, not transactional undo of arbitrary Bevy
commands.

Domain requests then pass through their owning reducer. Acceptance, rejection,
contact results and spawn acknowledgment have typed occurrence-linked receipts.
An extension cannot assume a request succeeded merely because it emitted it.
State depending on success changes upon the owner's acknowledgment. A mechanic
that requires atomic mana spending plus another effect needs an explicit
owner-approved compound/reservation protocol; two independent requests are not
silently promised to commit together.

Move-origin requests preserve the existing launch occurrence and verdict credit
rules. No fallback to whichever move is playing now. Observers consume occurrence
IDs/latches, not one bool that can accidentally count a prior event again.

Target: a deterministic work-limit trap faults the speculative session
consistently; do not disable the module on just one peer and continue. Today a
fault discards the invocation's output and is counted; the policy is open in I4. A local development host
may then reconstruct under an explicitly chosen previous/next generation. Native
process crashes or allocation failures are not recoverable gameplay results.
Do not claim catch-unwind makes arbitrary native code safe or guarantees recovery.

## Deterministic services and hidden state

Expose logical simulation tick and explicitly named domain/proper-time values.
No wall clock, system entropy, filesystem, network, ambient locale or mutable
process singleton is a simulation service. Model or external service results
enter through the existing admitted input road, never a blocking call in a tick.

RNG either uses an explicit state field registered for rewind, or a documented
counter-based service keyed by stable module/occurrence identity and invocation
counter. A counter is authoritative if its value persists. Neither approach may
change because threads happen to schedule in another order. Define integer
wrapping/overflow, float admission and transcendental behavior per execution
profile. Match existing domain numeric semantics; this project is not permission
for an unmeasured engine-wide fixed-point rewrite.

For normal host-managed state, VM memory is scratch. Reset or reconstruct *all*
mutable instance state before the next independent invocation, including globals,
mutable tables, closure environments and imported state. An instance pool must
restore a validated initial image, not merely rewind an allocation pointer.
Persist continuations as explicit schema state, not an invisible coroutine stack.
Cache only derivable immutable results, keyed by generation and all inputs; tests
must succeed with caches cleared on every call.

For trusted native code this is an audited API contract. Rust unsafe code and
statics cannot be sandboxed by a type alias. The portable runtime must enforce
its import and reset rules. Stateless execution plus host-managed state is the
initial default; do not advertise arbitrary persistent VM heaps as supported.

For the WASM backend, pin deterministic imports, NaN behavior, SIMD policy,
memory/table growth policy and fuel budget. Exclude thread/shared-memory and
nondeterministic imports initially. Fixed admitted capacities avoid per-tick
host-dependent growth results. Use deterministic work limits, not wall-clock
interrupts that become gameplay outcomes. These choices are part of executable
identity. M1 measures their overhead. WASM alone does not establish deterministic
host calls or equivalent floating-point results across different native backends.

## Snapshot efficiency and alternatives

All designs must meet the same semantic state and generation contract.

| Strategy | Strength | Required proof / cost risk | Decision |
| --- | --- | --- | --- |
| Typed native registered state | Fits current domain registration and typed queries | Concrete types still compile into host; custom codecs duplicate extension work | Preserve for engine plugins; comparison baseline |
| Schema-backed host store | Generic codecs, inspection and binding independence | Maps/copies may be expensive; resource granularity may over-copy | Default logical model; safe first implementation |
| Full VM image | Can preserve richer guest state | Must include memory, globals, tables, imports and continuations; opaque state weakens diagnostics | Not default; separate complete-state proof before support |
| Linear-memory copies | Simple for a strictly restricted guest | Linear memory is not the whole instance; cost scales with copied capacity | M2 comparison under a restricted profile only |
| Dirty-page / chunk COW / deltas | Can reduce copying when writes are sparse | Dirty tracking, retained history, restore/checksum costs and target support; all writes must be tracked | Optimize measured bottlenecks without changing API |
| Deterministic reconstruction | Small stored state for caches or regenerated structures | Resimulation cost and full input/history availability | Use for derived caches; not a blanket omission of authoritative state |
| Hybrid host state plus guest image | Supports select state-heavy algorithms | Two state representations need one snapshot cut and one identity | Only when a concrete customer defeats the default with measured evidence |

A delta chain needs bounded reconstruction depth, a clear base snapshot and
lifetime management across GGRS history eviction. A COW snapshot must detach on
every authoritative mutation. Hash canonical logical values, not shared pointers
or page addresses. An incremental checksum needs a dirty-write barrier witness;
otherwise keep the slower correct full hash. Do not implement another rewind
scheduler to make the store fast.

## Side effects, saves and world scale

Speculative sound/particles may use the existing presentation intent road with
occurrence identity and replay reconciliation. Identity includes session,
logical occurrence, producer and within-occurrence sequence, not raw Entity.
Rewind must withdraw/deduplicate speculative effects as their owner requires.
Save writes, achievements, external network messages and irreversible purchases
wait for session-confirmed authorization. A module never sends them directly.

Durable state is not a synonym for rollback state. A graph attached to a live
boss can be transient. Quest state may survive room unload and save/load. Declare
that policy; do not serialize every temporary cooldown into a forever save file.
Reuse the checkpoint/durable ownership road for approved records, with canonical
schemas as codecs where appropriate. Missing persistence support rejects a
module's required durable capability; do not silently degrade it to session-only.

At scale, dormant world data lives with its existing durable/world owner.
Simulation-affecting reads use a pinned admitted revision or registered active
state. A pointer to a mutable out-of-band ledger is not such a revision. Background
IO cannot mutate speculative truth. Promote records into active ownership at the
accepted residency/lifecycle boundary; publish their settled disposition back only
under that boundary's confirmation rule. Exactly one owner may write during a
handoff. Failed preparation keeps the previous owner and state.

Do not skip necessary rollback state merely because a record is large. If a dormant
mechanism affects the current rollback horizon, its relevant state/events must join
the deterministic input/state model. The optimization is excluding unrelated state,
not inventing authoritative-but-unregistered data. Use immutable revisions and small
active overlays where appropriate. [Open-world planning](open-world-runtime-and-residency.md)
owns simulation policy; schemas alone do not implement streaming or save semantics.

## Identity, activation and retirement sequence

Extend, do not replace, `PreparedContentBuilder` and `PreparedContentIdentity` in
`crates/ambition_platformer2d_runtime/src/content_identity.rs`. Add canonical
sections for portable artifacts, installed port contract versions, module code,
runtime execution profile and extension schema digests. Bind the host's engine
protocol/build identity in the session compatibility manifest as well. Hashing a
module is not a digital signature or a trust decision.

Keep three distinct identities: mechanical content digest shared by peers;
App-local ContentEpoch for stale-plan rejection; rollback timeline generation
for history. The character catalog generation can remain a domain-local revision
but must be captured in the selected bundle, never used as the peer identity.
The content-pack u64 fingerprint is not the exact module/session digest.

The complete activation protocol and failure matrix are owned by
[generation and reload](content-generation-and-reload.md). This summary describes
the binding obligations; it is not an alternate publication path.

Activation algorithm:

1. Resolve immutable candidate bytes and their dependency manifest. Freeze the
   selected profile and source revisions for this attempt.
2. Decode and validate every changed section and its affected references. Load
   candidate code into an inactive executor; inspect required imports and schemas.
3. Hydrate domain candidates without mutating active registries or live state.
   Reuse or factor the current character staging validation so candidate building
   does not call a mutating publication function. Preserve initial cast admission's
   withholding policy separately from all-or-nothing revision replacement. Validate the complete bundle,
   not a sequence of independently published family updates.
4. Seal the candidate with its base epoch, actual installed profile identity,
   content digest and required reconstruction/migration policy. A stale base
   epoch or changed installer set invalidates the seal.
5. Request the supported lifecycle boundary. A remote active session rejects
   replacement. A local session waits for the relevant confirmed boundary and
   cancels outstanding plans that name the retired generation.
6. Prepare and verify the supported candidate construction/state mapping before
   retiring active state. Publish through the existing lifecycle coordinator.
   Install definitions, schemas and baseline state as one selected generation;
   initialize the GGRS timeline before stepping it. I3b/A10 supply the bounded safe
   path; a legacy fail-stop path remains explicitly unsupported for retained-scene
   reload. Unexpected native faults do not gain a general undo guarantee.
7. Retire old executable objects only after active calls, borrowed views, tasks,
   callbacks, runtime-owned destructors and retained references are gone. Clearing
   rollback history is necessary for this policy, but not sufficient for safe
   native library unloading.

No mixed-generation tick is permitted. Snapshots carry or inherit a checked
immutable generation binding. Schema and code changes both invalidate old
history under the initial policy. A future system retaining old executables for
replay must retain all referenced schemas/content/host-contract compatibility,
not just a library handle. That complexity is not an initial reload requirement.

## ABI boundary and advanced native access

The in-process Rust reference binding may use ordinary Rust types. The shared
library experiment must not. Give it a versioned C entry table, fixed-width
fields, explicit status codes, caller-owned byte buffers and opaque checked
handles. Define alignment, lengths, ownership, thread use and call lifetime.
Keep allocation/deallocation on the owning side. Do not pass Rust Vec, String,
trait objects, World or allocator-owned containers across the ABI. Contain
unwinding inside each side; native abort/crash still terminates that process.

Keep loaded generations pinned while their code or destructors are reachable.
Reloaded builds use distinct immutable paths so a loader never edits the mapped
file. An out-of-process native worker is a possible isolation tradeoff, not the
default low-latency simulation call path. Measure its IPC separately if required.

A small native plugin that genuinely needs bevy_ecs may use the static adapter,
with domain-owned components and the existing registrar. It is paired to the
engine's Rust/Bevy versions and may require host relinking. Report that honestly.
Raw Bevy access is not extended through the portable ABI merely because a
fixture found a missing read port.
