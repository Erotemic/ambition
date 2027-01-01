# Public SDK 1.0

**State:** open. **Scope:** the supported programmatic engine API for games
outside the workspace: a semantic facade, validated authoring data and an
explicit build and package path. Internal crate names are not the public
capability model. The [work queues](../queues/README.md) select work. The
profile packet is A9 in [the frontier](actor-monolith-decomposition.md#ownership-packets-a1-a12).
[Capability linking](capability-linking-and-prepared-facets.md) owns the planned
link between native services and prepared values.
[ADR 0031](../../adr/0031-public-facade-is-the-compatibility-boundary.md) and
[ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md) own the boundary
decisions.

## Current authority

- `ambition_platformer2d` is the primary supported game API. An external game
  uses `PlatformerApp` for windows, mounting and build operations. It does not
  order internal plugins by hand.
- A module mounts a capability with one call, `ModuleDraft::domain`. The plugin
  implements `DomainDeclaration` and states its own rollback rows. The author
  cannot forget a row or name it wrong. `ModuleDraft::content_domain` also gives
  the plugin the values that the admitted packs prepared (`ContentDomain`). A
  plugin offers its input actions from `build` (`OfferActions`); assembly refuses
  two owners of one action id.
- The external consumers are `fixtures/external_consumer`,
  `fixtures/headless_profile`, the minimal game, the sim harness and the
  capability demo. Their allowlists stop known internal imports. They do not
  prove that each namespace is coherent, that each profile works or that Cargo
  omits an unused capability.

**The remaining gap:** the facade keeps mirrors of internal crates. Remove a
whole-crate alias after its last caller moves. Mary-O and Sanic run on
`PlatformerApp` and the public modules. Change `ambition_content` when other work
opens a file there. What another game lacks is in the
[public entry point](public-entry-point.md).

## A selected composition is the public unit

Expose a useful native service selection with its prerequisites, prepared
inputs and admitted operations. The full/default preset and a smaller game
must use the same owner contributions. Keep room permission separate from
App installation: several experiences can use the same installed service
under different rules.

Let authors see why a requirement cannot run: its vocabulary may be unknown,
its implementation may be absent from the build or App, or the current scope
may prohibit it. A successful schema check proves none of those execution
conditions on its own. Advanced native plugins keep ordinary Bevy access;
they do not gain an automatic composability claim from registration.

Prepared facets remain typed values owned by their domains. A combat author
can consume a linked repertoire without learning how characters store mount,
audio or boss data. A body constructor receives the facets its selected
composition requires under one admitted generation. Do not expose a global
`Any` lookup API or a generic mutable property map as the public answer.

## Public surface families

Expose composition/profile selection, provider/prepared content, body/character
definitions, participant/actions, spatial worlds, lifecycle/transition,
simulation stepping/queries, views/presentation, asset readiness, diagnostics and
build/package integration. Expose Bevy-native extension where appropriate;
wrapping every Bevy API adds little value.

These are discoverable concept families, not a mandate to add a public module
for every current crate. Keep one facade for common host/game composition. That
facade is not the dependency of the independent content builder or portable
procedural SDK. Those use the narrow value/port surfaces in the
[extension model](extension-model.md). A separate static Bevy adapter preserves
native ECS ergonomics without feature-unifying Bevy into portable authors.
Advanced engine plugins retain normal Bevy APIs. Accidental broad reexports do
not become a supported lightweight boundary.

## Supported-profile ladder

The table defines target acceptance, not current passing status. Record each
profile's actual fixture/result and limitations when implemented.

| Profile | Required useful behavior | Negative requirement |
| --- | --- | --- |
| Data authoring | Independent builder emits an admitted portable move/content artifact | No Bevy, rendering, audio, host or named-game dependency |
| Procedural game module | Independent code and schema run through admitted ports and real rollback | No host relink for ordinary module edits; no raw World in the portable API |
| Headless body/world | Construct a prepared body, accept intent, collide with world geometry and expose state after ticks | No renderer/audio, named game content, inventory or encounter prerequisites |
| Windowed body/world | Same simulation plus a view, input and prepared visual assets | Rendering observes simulation; changing quality/view does not change replay |
| Combat | Authored action, target geometry, accepted reaction and deterministic result | No boss content, inventory, dialogue or shrine needed for ordinary combat |
| World collection | Spawn and acquire a physical collectible with correct occurrence accounting | No hold/use/throw capability required |
| Generic encounter | An external provider orchestrates reusable encounter semantics | No Ambition boss catalog or cutscene authority as a hidden prerequisite |
| Full/default game | Current flagship and acceptance games with supported services | Convenience profile does not define the minimal foundation |

Do not promise the full Cartesian product. Document known unsupported combinations
and their diagnostics. Distinguish installation, compile closure, asset/package
requirements and platform support for each profile.

## Agent-facing discovery

Domain owners provide machine-readable list/describe/schema/reference/diagnostic
projections of their actual installed/prepared vocabulary. The projection must
carry profile, revision and provenance. It is read-only discovery, not a global
service locator or reflection engine that mutates arbitrary components.

A11 makes technique existence/parameter validation part of the same offer that
installs its handler. A key known to the repository but absent from a selected
profile must be distinguishable from both unknown and installed. Schema-only
support cannot be advertised as working runtime behavior.

## Failure and compatibility contracts

Preparation errors report provider, definition, field/reference, expected kind
and source location where available. Unsupported nondefault authored semantics
cannot be accepted as if active. Runtime defensive errors still exist for trusted
Rust callers that bypass preparation; they are not a substitute for admission.

Current pre-release internal paths may change without compatibility aliases.
Before SDK 1.0, decide which public type/schema contracts are stable and how
versioned authored data is migrated. Keep save format, authored schema, prepared
content identity, public Rust API and rollback wire policy separate. Same-build
rollback does not imply persistent-save compatibility, nor vice versa.

## Exit

A Rust/Bevy developer or LLM author can build a small game with a world, body,
input, an authored action/object, optional presentation and a lifecycle transition
through public docs/discovery, without reading migration plans. The same project
has headless tests and a noninteractive release-artifact route. Each advertised
optional capability has a tested positive case and a supported absence case.
