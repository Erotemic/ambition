# ADR 0026: Immutable prepared content and exact session identity

## Status

**Accepted; implemented** (2026-07-18). This records Milestone A of
[`immutable-content-and-transactional-construction.md`](../planning/engine/immutable-content-and-transactional-construction.md).
The milestone that followed, explicit provenance and `ConstructionPlan`, is
complete ([ADR 0030](0030-spawn-provenance-is-data.md)).

## Context

Provider preparation previously produced a `PlatformerSessionWorld` that mixed
prepared definitions with mutable live requests. Prepared publication moved that
bundle into the session root, snapshots authorized compatibility with provider
names plus room ids, and LDtk reload replaced world data without changing an
exact content identity. Equal names therefore did not prove equal definitions,
and registry insertion order remained an accidental authority in several seams.

## Decision

The authoritative lifecycle is:

```text
provider-owned fragments + prepared world source
    -> structured validation
    -> deterministic assembly
    -> immutable PreparedContent
    -> ContentFingerprint + ContentEpoch
    -> exact prepared-session publication
    -> lowering onto the canonical SessionRoot
```

The terms are distinct:

- **registration** records one provider/source-owned contribution without
  changing an already valid contribution on conflict;
- **validation** rejects malformed or conflicting authored input without live
  mutation;
- **deterministic assembly** normalizes semantically unordered input and emits
  canonical sections and diagnostics;
- **preparation** validates and assembles a complete candidate publication;
- **activation** consumes that exact publication and lowers its immutable source
  into mutable live components on the canonical session root;
- **immutable content** is authored/prepared definition data, never music or
  encounter requests, runtime cursors, readiness, handles, or presentation
  caches;
- a **content fingerprint** identifies behaviorally meaningful prepared
  definitions under an explicit fingerprint-schema version;
- a **content epoch** is the App-local generation assigned to a successfully
  published or committed prepared definition. Equivalent definitions may share
  a fingerprint but different preparations receive different epochs;
- a **snapshot-schema fingerprint** identifies the canonical registered codec
  schema, including entry kinds/types, message channels, dynamic anchors, and
  structurally derived declarations.

`PreparedPlatformerSource` owns immutable room/catalog/start-character/index
definitions. `PlatformerSessionWorld` is only the mutable live bundle produced by
`PreparedPlatformerSource::instantiate_live`. `PreparedContent` privately owns
the source and canonical fingerprint sections behind authoritative shared
ownership; it exposes no mutation API. The root carries both the exact prepared
object and an inspectable `PreparedContentIdentity`.

Fingerprints use BLAKE3 over versioned, length-delimited canonical sections.
They never hash `Debug`, insertion order, randomized maps, entity ids, handles,
addresses, timestamps, readiness, or mutable requests. Audio asset handles,
loaded waveform/presentation caches, and streaming readiness are excluded; the
provider-owned audio identity and authored expectations remain included.
Equivalent provider or registry insertion orders produce the same fingerprint.
Equal provider names and room ids do not imply equal content.

The first registry-lifecycle proof covers:

- `CharacterCatalogRegistry`: mature transactional deterministic assembly;
- `RoomContentStagingRegistry`: formerly permissive insertion-order behavior;
- `PlacementLoweringRegistry`: formerly assert/panic-based duplicate ownership.

These retain domain-specific types while sharing explicit owner/source/schema
metadata, transactional conflict behavior, canonical dumps, and explicit
fingerprint contributions. Idempotence is allowed for byte-identical character
fragments and exact placement-lowering registrations; opaque room-stager
closures reject duplicate ownership rather than pretending equivalence. There
is no implicit override.

Snapshots capture content fingerprint + fingerprint-schema version and snapshot
schema fingerprint. Restore checks session routing, then exact content and schema
identity, before room staging or any world mutation. Provider/room summaries
remain diagnostics, not compatibility authority.

LDtk reload builds a replacement `PreparedContent` candidate with the same
assembly path before commit. The candidate is normalized to the immutable
definition's original activation room so the mutable live-room cursor cannot
manufacture a content change. Invalid candidates cannot affect the active
object, fingerprint, or epoch. A materially changed successful reload commits
world and prepared identity together and advances the epoch. An equivalent
reload keeps both fingerprint and epoch, avoiding rollback-history invalidation
for a no-op. Ordinary room transitions never change content identity.

## Consequences

- Active sessions are pinned to one exact immutable prepared definition.
- Candidate reloads cannot be observed as active before commit.
- Snapshot incompatibility is an actionable preflight refusal.
- Deterministic dumps expose epoch, fingerprint, owners, sections, and snapshot
  schema for tests and developer inspection.
- Publication ids and load transaction ids remain lifecycle/routing identities;
  they are never content fingerprints.
- This is a **managed same-build contract**. Type names and an explicit global
  codec-schema version are meaningful within the build; this ADR does not claim
  universal cross-version save compatibility.
- Construction provenance, general `ConstructionPlan`, public prefab APIs, and
  broad room-construction conversion remain deliberately outside this milestone.

## 2026-10-26 amendment: content identity is not a global rollback mandate

The immutable prepared-content and transactional publication invariants remain authoritative without rollback. A rollback-enabled session must refuse incompatible state; an offline fixed-step or authoritative-replication host need not carry a GGRS generation merely to consume prepared content.

For proposed multi-region simulations, distinguish prepared-definition identity, region membership, region authority, world/session epoch, and individual transfer transaction identity. Stable content identity can be shared, but a local room change is not intrinsically a full-world rollback epoch change. Cross-region handoff, peer state-transfer compatibility and independent prepared-content generations remain unimplemented design work under [ADR 0037](0037-causally-isolated-simulation-islands.md); do not relax current GGRS safety checks before that protocol is demonstrated.

## 2026-12-06 amendment: admission and diagnostics are distinct

[ADR 0040](0040-correctness-by-construction-and-permissive-composition.md)
clarifies that a suspicious but mechanically constructible candidate can carry
advisory diagnostics without failing admission. Validation rejects inputs that
cannot be represented, resolved where required, or published coherently; a
violated authoring convention does not by itself make a candidate invalid.
Carry prepared facts forward instead of re-establishing them at every use.
Exact identity of what was actually prepared, compatibility, and transactional
publication are unchanged. This does not authorize a partial publication or a
second permissive compiler.

## Current implications for agents

- Build session behavior from `PreparedContent`; do not reintroduce mutable prepared definitions or process-global mirrors.
- Treat `ContentFingerprint` as definition identity and `ContentEpoch` as the App-local activation generation.
- Bind GGRS rollback sessions to exact prepared-content and rollback-registration fingerprints before those timelines begin; other synchronization backends must declare and validate their own required content/schema compatibility contract.
- A content replacement cannot reuse prior GGRS frame history. In a locally owned session the reload commits and a new timeline starts. In an external or peer session the reload is refused ([ADR 0027](0027-ggrs-is-the-sole-rollback-authority.md#identity-and-ownership)).
