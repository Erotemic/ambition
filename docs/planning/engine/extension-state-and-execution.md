# Procedural extension execution, state and generations

**Scope:** the contract of one procedural call, its state and its generation.
It refines the [extension model](extension-model.md). Existing domains keep
authority over combat, bodies, items, construction and persistence.
[Domain contracts](extension-domain-contracts.md) owns ports, requests and
results. [Generation and reload](content-generation-and-reload.md) owns
activation. The author's view is the [script SDK](../../sdk/README.md).

## Current topology

| Contract part | Owner |
| --- | --- |
| Descriptors, schemas, records, canonical digest, typed ports, `Invocation` | `ambition_extension_sdk` |
| Admission, serial order, staged writes, fault discard | `ambition_extension_host` (`admission`, `exec`) |
| Body state | `BodyRecords`; retired with the body |
| Room story state | Body-attached records on the live room root. A new room instance has a new root. A member that joins an existing room meets its records |
| View state | `ViewRecords` on each local view. Uses presentation time. Does not enter rollback or saves |
| Session state | `SessionRecords`, a required component of `SessionRoot` |
| Idle ticks | `IdlePolicy` |
| Schema change on reload | `StateSchema::migrate`, by field tag |
| Saves | `SaveRoad` and `ambition_platformer2d_runtime::module_save_road` |
| Module identity | The `extension.modules` section of the prepared content identity |
| Loaded code | `ambition_extension_wasm` and `ambition_extension_rhai` |

## State rules

- A schema has tagged fields with fixed widths, finite numbers, records,
  options, bounded sequences and typed references. Never put a `usize`, a
  pointer, a Rust layout, a hash seed or an `Entity` on the wire.
- Each schema declares its owner, attachment, lifetime, save policy, reference
  meaning and canonical encoding. All state that changes the future rewinds.
  There is no "authoritative but unregistered" option.
- A schema ID is the provider plus the local key. A changed revision cannot
  reuse an old digest. Contradictory duplicate declarations are refused.
- Overflow of a declared capacity has a typed, deterministic result.
- A live actor, a durable occurrence and a content definition are different
  reference types. A missing required reference is a diagnostic. It does not
  bind to a replacement with the same name.
- A record that outlives room residency can hold a durable identity. It must
  not force that object into the live ECS.
- An extension cannot query a body that it asked for but that is not yet
  constructed. Spawn requests use the domain's constructor and identity
  allocator.
- There is no authority across ticks in inboxes, VM globals, statics, retry
  counters or cached cursors. A continuation records its state and its wake
  condition as schema state.
- The registrar's checksum is a replay diagnostic. It is not a proof of
  identity or an authentication primitive.

### Save roads

A save road is offered with its adapter; a schema that asks for a policy with
no road is refused at admission.

- `SessionDurable` keeps a session record in the durable world save.
- `BodyDurable` keeps a body record under the body's durable identity (an
  authored or provider-staged occurrence). A body built again with that identity
  takes the record back once. A body that the simulation minted has no durable
  identity, and its record retires with it.
- `Checkpoint` has no road. Records of a room root have no durable identity.

Before a replacement is staged, the host checks each known saved schema. A
change to an existing field tag's kind, attachment or save policy is refused.
Added, removed, renamed and reordered fields migrate by tag. The state of an
unloaded module stays opaque and unchanged; adding the module later must honour
its saved schema.

## Restore returning durable schemas at publication

A module can leave and return while its body or session stays live. At the
publication of the new generation, the save adapter gives saved rows only to
the schema keys that the new generation admits and the old one did not
(`reload::adopt_arriving_schemas_with`). It runs once, before the first call
and before the first save mirror. Retained records are untouched. A key with no
saved row starts from its initial value. Transient keys are not adopted.

Do not read missing rows each tick, replay the whole save restore, or keep the
rows of departed schemas. Those import a saved future into a rewind.

## Saved-row identity validation (new durable-session customer, 2026-10-11)

The schema written inside a saved row is the row's identity. The outer key is
only a label. `adopt_saved_rows` refuses a row whose label names another
schema, and refuses all rows of a schema that two rows give. The live record
keeps its value. A row that the road keeps by label or by written schema is not
also kept as an old row.

### Prepare script bindings without losing schema identity

A script reads a record by its short name when that name is unique among the
schemas that the entry writes. When two schemas share the short name, the name
is the full key; for two revisions of one key it is `key@revision`
(`EntryStateNames`). An ambiguous spelling faults, names the candidates and
commits nothing. Map order never picks a record.

### Share initial-value equivalence with record elision

One predicate decides that a record equals its initial value
(`is_exactly_initial`): ordinary equality, then exact wire bytes, with the sign
of zero. Record elision, the idle skip and the idle reset all use it. Do not add
a second comparison.

## Module descriptor

| Field | Rule |
| --- | --- |
| Provider and module key | Stable and namespaced; duplicates are refused |
| API version | Exact major and a declared compatible minor range |
| Code identity | Digest of the exact executable input plus the numeric profile. For linked code, a digest of the running executable, taken outside the simulation |
| Entry points | Key, public phase, reads, writes, request ports, order |
| State | Schema IDs, revisions, digests, scope, limits, lifetime |
| Requirements | Port versions, capabilities, references |
| Execution profile | Numeric rules, work and allocation limits |

A module's entries use one clock: simulation or presentation. A presentation
entry cannot write body or session state, and its replacement does not change
the gameplay generation. A module cannot claim a port by name only; the domain
installs an adapter. A candidate that was prepared against one installed profile
cannot activate under another without re-admission.

## Invocation protocol and scheduling

```text
invoke(entry, generation, tick_context, read_batches, own_state)
    -> staged_own_state_changes + typed_requests + diagnostics
```

- No borrowed view survives the call, the commit or a world mutation.
- An entry declares its batch scope, reads and phase. The host's batch size must
  not change the result.
- Phases name public facts, not private systems. Add a phase only for a real
  customer, and document its barriers. A new body-controller entry uses the
  control contribution; it is not a second velocity writer.
- Admission resolves order from public phase and entry keys and refuses cycles.
  Execution is serial in admitted order. Parallel execution is allowed only when
  declared accesses prove the same result.
- A query states its scope, phase, order, units, absence behaviour and bounds.
  Keep the owner's selection order. Do not replace closest-target order with ID
  order because both are deterministic.
- Writes are staged. A trap or a refused call exposes no write and no request of
  that call. This is not an undo of arbitrary Bevy commands. The fault is counted
  in `ExtensionFaults` on the first execution of its tick, and the session
  continues. This is the fault policy: it is the same on each peer, and no peer
  disables a module alone.
- A submitted request is not an applied action. Change success state on the
  owner's result.
- A move-origin request keeps its launch occurrence. Never fall back to the move
  that plays now.

### Prepared dispatch preserves each invocation's read cut

Admission owns the entry lookup, trigger spans and supplier relations. Bucket
pending triggers once. Then run in admitted entry order, and in queue order
within an entry. Each call reads fresh observations after earlier commits; do
not batch observations across commits. A new generation binds handles again; an
old index must not select a new handler. The general rule is in
[execution specialization](../../concepts/execution-cost.md).

## Deterministic services and hidden state

- No wall clock, system entropy, file, network, locale or process singleton is a
  simulation service. An external result enters through admitted input.
- RNG uses an explicit state field, or a counter keyed by the module and the
  occurrence. The counter is state.
- VM memory is scratch. Reset globals, tables, closures and imports before each
  call. An instance pool must restore a validated image, not only an allocation
  pointer. A cache must be derivable, and tests must pass with it cleared.
- A work limit is a deterministic count, not a wall-clock interrupt.
- WASM alone does not make host calls or floats deterministic. A linked native
  module is trusted code under an audited contract, not a sandbox.

## Snapshots

Default: a schema-backed host store, cloned and hashed by the existing
registrar (`rollback_resource_clone_checksum`). A clone must not share mutable
values. Chunk sharing and deltas are later optimizations, chosen from
[M2](extension-iteration-evidence.md#m2---state-snapshots-and-scaling)
measurements. A full VM image or a copy of linear memory is not a default,
because it is opaque or incomplete. Do not add a second rewind scheduler.

Durable state is not a synonym for rollback state. Dormant world data stays with
its durable owner; a simulation read uses a pinned admitted revision or
registered active state. During a handoff, exactly one owner writes. A record is
not left out of rollback because it is large. Presentation effects carry an
occurrence identity; saves and external messages wait for a confirmed frame.

## Identity and retirement

Keep three identities distinct: the mechanical content digest that peers share,
the App-local `ContentEpoch` for stale plans, and the rollback timeline. No tick
mixes generations. Retire old code only after calls, tasks, callbacks and
retained references are gone. A reloaded build uses a new path; a loader never
edits a mapped file.

## ABI boundary

A shared library boundary uses a versioned C entry table, fixed widths, status
codes, caller-owned buffers and opaque handles. No `Vec`, `String`, trait
object or `World` crosses it. Allocation and unwinding stay on their own side. A
native plugin that needs `bevy_ecs` uses the static Bevy adapter and can require
a host link.

## Open work

1. **A checkpoint save road**, when a declaring customer needs it (packet I5).
2. **Durable references to unloaded entities.**
3. **Build identity on browser and Android.** A process executable cannot supply
   it. The artifact loaders must (with the
   [project loader work](extension-model.md#open-work)).

## Acceptance

- Populate, save, rewind and replay an extension record under GGRS; the state
  and the requests are equal.
- Clear all caches before each call; the result does not change.
- A refused call leaves no write, request or counter other than its fault.
- Remove a module and restore it with a live body; its durable counter
  continues, and a later rewind does not read a saved future.

## Forbidden regressions

- A schema-dependent decoder that reads process globals.
- A process-global store that leaks state across Apps or sessions.
- A silent downgrade of a durable declaration to session-only state.
- A default of zero for an unknown authoritative field.
