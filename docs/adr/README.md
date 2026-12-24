# Architectural decision records

ADRs are durable, current decisions. If an ADR becomes stale, update or supersede it; do not leave contradictory live guidance elsewhere.

The five 2026-10-26 proposals distinguish firm maintainer constraints from still-open implementation choices. A **Proposed** ADR does not supersede shipped behavior until the replacement is validated, and a historical **Accepted** ADR can be revisited deliberately.

Use an ADR when a decision:

- changes architecture direction,
- reverses an earlier constraint,
- selects or rejects a crate/tooling foundation,
- defines documentation/source-of-truth policy,
- affects future agent behavior.

## Index

- [0001: Use a layered repository knowledge base](0001-source-of-truth-docs.md)
- [0002: The engine must be Bevy-native](0002-engine-must-be-bevy-native.md)
- [0003: Data specs feed Bevy ECS; LDtk owns world authoring](0003-data-specs-and-asset-loading.md)
- [0004: Support multiple modes from reusable mechanics](0004-multiple-game-modes.md)
- [0005: Mark spatial/geometry code for extra review](0005-spatial-review-markers.md)
- [0006: Require explicit repo-state and patch packaging discipline](0006-repo-state-and-patch-packaging.md)
- [0007: Use Avian2D for secondary physics while keeping the player controller custom](0007-avian2d-secondary-physics.md)
- [0008: Dialogue and commerce architecture](0008-dialogue-and-commerce-architecture.md)
- [0009: LDtk is the world-composition authoring source](0009-world-composition-and-ldtk-authoring.md)
- [0010: Time domains, time-control authority, and regime policies](0010-time-domains-and-regime-policies.md)
- [0011: Per-entity proper time and the Galilean→SR ladder](0011-per-entity-proper-time-and-sr-ladder.md)
- [0012: Simulation emits gameplay messages; presentation consumes them](0012-sim-presentation-split-and-events-refactor.md)
- [0013: Compile-time hygiene as a project constraint](0013-compile-time-hygiene.md)
- [0014: Adopt Bevy dev tools where they improve iteration](0014-bevy-dev-tools-adoption.md)
- [0015: LDtk tileset rendering is presentation-only](0015-ldtk-tileset-rendering.md)
- [0016: Unify NPCs, enemies, hazards, and interactables as actor-like ECS data](0016-actor-unification.md)
- [0017: Rust holds behavior; RON authors content; LDtk authors space](0017-rust-behavior-ron-content-ldtk-space.md)
- [0018: Enemy cluster variation — per-actor jitter is mandatory at every brain-spawn site](0018-enemy-cluster-variation.md)
- [0019: Pluginized platformer runtime via same-crate proto-boundaries](0019-pluginized-platformer-runtime.md) — **Historical migration technique; see 0039 (Proposed) for crate boundaries**
- [0020: Mounts and vehicles — two linked actors, control-deferral, independent hurtboxes](0020-mounts-and-vehicles.md)
- [0021: Authoring-backend-agnostic world IR](0021-authoring-backend-agnostic-world-ir.md)
- [0022: Respawn policy — dead stays dead by default; respawning is authored](0022-respawn-policy.md) — an enemy placement with no policy uses `OnRoomReenter`
- [0023: Same-build determinism is a contract, enforced by lints](0023-same-build-determinism.md)
- [0024: One frame-aware movement kernel with explicit swappable policies](0024-frame-aware-unified-movement-kernel.md)
- [0025: Character actions — device-shaped input slots, deterministic sim-side action resolution](0025-character-actions-input-ownership.md)
- [0026: Immutable prepared content and exact session identity](0026-immutable-prepared-content-and-exact-session-identity.md)
- [0027: GGRS owns rollback in GGRS-backed sessions](0027-ggrs-is-the-sole-rollback-authority.md)
- [0028: Dialogue presentation is provider-selected](0028-dialogue-presentation-is-provider-selected.md)
- [0029: Direct gameplay reveal is readiness-gated](0029-direct-gameplay-reveal-is-readiness-gated.md)
- [0030: Spawn provenance is data, and construction is planned before mutation](0030-spawn-provenance-is-data.md)
- [0031: The public facade is the compatibility boundary, and it is enforced](0031-public-facade-is-the-compatibility-boundary.md) — **Accepted (scope amended)**
- [0032: Authoring is declarative — content is a value, capability is declared, only the engine lowers into `App`](0032-authoring-is-declarative.md) — **Accepted**
- [0033: Death is a state the ruleset resolves, not an event the world resolves](0033-death-is-a-state-the-ruleset-resolves.md) — **Accepted**
- [0034: Perception is bounded by attention, and belief is the only durable part](0034-perception-is-bounded-by-attention.md) — **Proposed; increments 1 to 3 implemented**
- [0035: Multiplayer must not depend on a company-operated service](0035-distributed-multiplayer-without-required-services.md) — **Proposed design; product constraint explicit**
- [0036: Synchronization and rollback are optional game capabilities](0036-synchronization-is-an-optional-game-capability.md) — **Proposed design**
- [0037: Investigate causally isolated simulation islands](0037-causally-isolated-simulation-islands.md) — **Proposed research; one-room rollback implemented behind a feature that is off by default**
- [0038: Persistent physical objects do not require a full physics backend](0038-persistent-objects-and-optional-physics.md) — **Proposed design**
- [0039: Keep only crate boundaries with demonstrated architectural value](0039-evidence-based-crate-boundaries.md) — **Proposed governance**
- [0040: Correctness by construction, permissive composition, and player-first execution](0040-correctness-by-construction-and-permissive-composition.md) — **Accepted direction; startup plan authorized**
