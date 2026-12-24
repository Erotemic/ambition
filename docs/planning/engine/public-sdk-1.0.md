# Public SDK 1.0

**2026-11-21 planned direction:** The supported API should select native
services, link their typed prepared values, and report which authored
operations the selected composition can execute. [Capability linking and
prepared facets](capability-linking-and-prepared-facets.md) owns this change.
It preserves the semantic facade and ordinary Bevy extension tier. No new
compile-closure or SDK completion is claimed here.

**2026-10-26 compatibility direction:** Keep the semantic `ambition_platformer2d` facade as the
primary supported game API while permitting explicitly reviewed, independently useful focused
headless/simulation and portable extension SDK surfaces. A facade import test does not prove
Cargo feature absence. Require real external consumers for a minimum deterministic no-GGRS game,
Smash with GGRS, and alternate physics configurations; see [ADR
0031](../../adr/0031-public-facade-is-the-compatibility-boundary.md), [ADR
0039](../../adr/0039-evidence-based-crate-boundaries.md), and [architecture
reassessment](architecture-reassessment-and-composable-multiplayer.md).
**State:** OPEN. The supported product is an ergonomic programmatic engine API, with validated
agent-native authoring and an explicit build/package path. Internal crate names
are not the public capability model.

[The work queues](../queues/README.md) choose execution. The concrete profile packet is A9 in
[the frontier](actor-monolith-work-frontier.md).

## Current implementation and remaining gap

The external consumer can use `PlatformerApp::windowed`, mounting and build
operations rather than hand-ordering the internal plugin sequence. Preserve that
improvement. The facade has curated semantic namespaces but also retains
crate-shaped mirrors, including access to unfinished implementation boundaries.
Removing mirrors is an API task, not proof of dependency-footprint reduction.

Current SDK source contracts cover the external consumer, minimal game, sim
harness and capability-demo consumers. Their allowlists protect against known
internal imports; they do not prove that every allowed namespace is coherent,
that every selected profile works, or that an omitted capability is absent from
Cargo's transitive closure. Do not add a blind-agent ritual to every API change.

The facade's compile closure and the content author's compile closure are
separate contracts. Current source and the explicitly limited manifest traversal
are recorded in [extension evidence](extension-iteration-evidence.md). Use A9's
feature-resolved external fixtures for composition claims; do not copy an older
mandatory-render path or package count as current evidence.

The deeper gap is not only namespace shape. `ModuleDraft` declares opaque
capability installers, action declarations and rollback requirements through
separate calls. Profiles select omissions while the schema, port and
construction paths compose their own owners. A new namespace around those
calls would retain the author's obligation to know their hidden relation.

**Rollback half, 2026-12-11.** A module mounting a rewindable capability
used to name that capability's state itself. It listed the requirement with
`requires_rollback`, then registered each component with `provides_rollback`
under the same owner and name, with a probe it wrote. `ModuleDraft::domain`
now mounts a plugin that implements `DomainDeclaration`. The plugin states
its own rows against the foundation's backend-neutral registrar, and the
engine declares them with each registrar the composition has, the way its
group installs a selected domain. `capability_demo` mounts Pulse this way.
`requires_rollback`, `provides_rollback`, `RequiredRollbackState` and
`missing_required_state` are gone: with rows declared by their owner, a
forgotten or mismatched registration can no longer be written. The same day
the verbs moved too: a plugin offers its semantic actions from `build`
(`ambition_input::OfferActions`), assembly builds the registry from the
engine's actions and every offer and still refuses two owners for one id,
and `ModuleDraft::actions` is gone. Pulse mounts with one call,
`module.domain(PulsePlugin::default())`. The content half followed: the
game used to register Pulse's schema beside the engine's, compile its pack and
pass the lowered profiles to `PulsePlugin::from_prepared`, while the
composition compiled the same pack at admission and discarded it. A plugin
now implements `ContentDomain` (`ambition_content_pack`): it names the
schemas it reads and takes what the admitted packs prepared.
`ModuleDraft::content_domain` admits the module's packs against those schemas
too and hands the plugin the prepared packs before it installs. The demo
game ships `pulse.ron` in its pack and mounts with
`content_pack(&PACK).content_domain(PulsePlugin::default())`; the authored
profile is the one that runs. `from_prepared` and `PulseContentMissing` are
gone.

**The external consumer mounts its state the same way (2026-12-12).** The
facade did not export `DomainDeclaration` or `RollbackRegistrar`, so a game
outside the workspace could not use `ModuleDraft::domain`. Outlander, the
external-architecture proof, still mounted its plugin as an opaque
`capability` and called `AmbitionRollbackApp::rollback_component_canonical`
from its `build`, naming the owner and row there. `ambition_platformer2d::rollback`
now exports both traits. Outlander's plugin declares its beacon row, and
the module mounts it with `.domain(OutlanderExperiencePlugin)`.
`rollback_is_a_promise` still finds `outlander.beacon_charge` in the
baseline.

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

For the first slice, make inspection and native execution consume the same
owner-prepared repertoire. The existing body, equip/drop, form-change and
rollback paths are the customers. Do not wait for a replacement facade or an
all-domain facet extraction. See L1 and L2 in the
[linking plan](capability-linking-and-prepared-facets.md).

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

## Migration method

Attempt a useful task through the facade from an independent consumer. Record
exactly which private fact or internal path it needs. Decide whether the missing
surface is engine capability, provider policy or game-specific code. Add the
smallest semantic API, migrate the consumer and delete the old internal path.

For character authoring, use the existing definition/preparation/placement path;
do not teach the removed archetype model through a compatibility alias. For
world authoring, keep spatial definitions separate from the LDtk adapter and
actor-aware construction lowering. For participants, keep driver/home-body/view
identity distinct. For inspection, expose read-only prepared/simulation facts
without requiring an internal debug crate.

Internal decomposition and SDK cleanup may proceed in bounded parallel slices.
Do not wait for an SCC score before fixing one proven API leak; do not stabilize
a mixed implementation container as the public API merely to hide the leak.

## Agent-facing discovery

Domain owners provide machine-readable list/describe/schema/reference/diagnostic
projections of their actual installed/prepared vocabulary. The projection must
carry profile, revision and provenance. It is read-only discovery, not a global
service locator or reflection engine that mutates arbitrary components.

A11 makes technique existence/parameter validation part of the same offer that
installs its handler. A key known to the repository but absent from a selected
profile must be distinguishable from both unknown and installed. Schema-only
support cannot be advertised as working runtime behavior.

Examples should be complete enough to compile, prepare content, advance behavior
and explain a deliberate failure. A one-line API sample with hidden global
initialization is insufficient for an external author.

For [semantic authorability](semantic-authorability.md) (SA3/SA7), choose
the next public surface improvement from a real consumer's unnecessary
knowledge or competing execution paths. A narrow complete native operation,
with its admission and result contract, is more useful than exposing a
smaller-looking namespace that still requires manual registration or custody
work. Reuse the selected profile and authoring projections above. Demonstrate
the consumer with existing production interfaces and its failure case; avoid
blanket facade renaming or crate extraction for size alone.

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

## Verification procedure

Use a consumer outside inherited workspace feature unification. Inspect its
resolved Cargo metadata and feature tree, not just the facade's manifest.
Exercise headless/windowed behavior and teardown/re-entry independently. Package
one declared desktop target from a clean build with explicit asset inputs;
missing generated packs/toolchains are incomplete prerequisites, not a pass.

A profile receipt states the exact manifest/features, engine revision, target,
selected capabilities, installed behavior, dependency closure, prepared content
identity, commands/results and unsupported services. Measure build time and
binary/asset bytes separately; neither is inferred from crate count.

## Exit

A Rust/Bevy developer or LLM author can build a small game with a world, body,
input, an authored action/object, optional presentation and a lifecycle transition
through public docs/discovery, without reading migration plans. The same project
has headless tests and a noninteractive release-artifact route. Each advertised
optional capability has a tested positive case and a supported absence case.

## Small portable surface, complete native engine surface

The small common extension SDK does not collect every domain payload. Modules
import selected pure domain port schemas under [domain contracts](extension-domain-contracts.md).
The host adapter handles Bevy conversion and installed support. New procedural
algorithms and state can use those ports without an engine dispatch edit.

Raw engine plugins remain normal Bevy plugins/systems and can expose new reusable
services. That heavy development tier is explicit, not an unrestricted mutation
escape inside the portable ABI. Do not wrap every Bevy API, and do not advertise
a static Bevy-dependent module as meeting no-host-relink iteration.

Examples must show submitted versus applied actions, owner retirement, one
populated rewind and a failed candidate reload. FI1/FI5/FI6/FI8 in
[acceptance](fast-iteration-acceptance.md) are the independent-consumer tests.
