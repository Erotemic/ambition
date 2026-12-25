# Capability and runtime composition

**State:** IN PROGRESS. The profiles, the selected domains and the durable
sections are in source. The open part is the [list of domains that the core still
names](#optional-domains-are-customers-of-the-core). Nobody has selected it.
**Scope:** installation, scheduling, prerequisites and supported absence of
engine capabilities. **Doctrine:** [engine architecture](architecture.md) and
[package and capability boundaries](../../architecture/package-and-capability-boundaries.md).
**Design:** [capability linking](capability-linking-and-prepared-facets.md).
**How to make a cut:** [move code out of a crate](../../recipes/carving-a-crate.md#6-make-a-domain-optional).

**Direction:** a minimum engine game runs deterministic fixed steps with no GGRS
and no Avian in its resolved closure. Rollback is a choice of the game
([ADR 0036](../../adr/0036-synchronization-is-an-optional-game-capability.md),
[ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md)). Current default
features do not prove this yet.

## Measurements

Run these before you quote a number. Do not copy counts into other pages.

```bash
python3 scripts/measure/measure_core_domain_edges.py
python3 scripts/measure/measure_foreign_system_ordering.py
python3 scripts/measure/measure_carveable_installations.py
python3 scripts/checks/check_facade_dependency_closure.py
python3 scripts/measure/measure_minimum_profile_closure.py --minimum
```

They are inventories. None of them proves correct ownership.

The capability-footprint sentinel (`fixtures/minimal_game`) links 75 other
workspace packages besides the facade — the `ambition_closure` of
`scripts/baselines/capability-footprint-baseline.json`, a different subject
from the facade closure. Re-quote this sentence in the commit that changes the
baseline.

## Four independent contracts

- **Authority:** private state and its transitions have one owner.
- **Installation and lifetime:** an installed capability runs and retires with
  only its documented prerequisites.
- **Compile closure:** an absent capability is absent from the resolved graph.
- **SDK:** an external game uses semantic entry points.

One does not prove another. *Not installed* is not *not linked*.

## Optional domains are customers of the core

The core is construction, the actor kernel, session, publication, the read
models, the runtime, the host and the provider. A domain that the core names is
in every game's closure. The target direction is the opposite: the domain
depends on the core and installs itself, and the facade's engine group selects
it by a Cargo feature.

Rest points, the flight recorder, physics debris, wave encounters, cutscene
playback and breakables are selected domains. `BossEncounterPlugins` is selected
too, but the core still links the boss crate.

**Still open.** Run `measure_core_domain_edges.py` for the current sites:

- **Bosses.** The runtime and the provider hold the frozen boss catalog
  (candidate, freeze, fingerprint, adoption, room build) and the runtime installs
  the boss ports. A contract for a frozen catalog would have one implementor
  today, so it waits for a second domain with such a catalog. The ports stay
  because their installation order is their lowering order.
- **The encounter vocabulary.** The runtime installs its plugin and declares its
  rows. Mary-O uses its music request with no encounter domain, and the item
  domain pays from its cleared list. It needs a home that those customers also
  add.
- **Mounts and held items.** The kernel names them for real integration: a
  rider's pose, custody across a room, errands and scripted item acts. Each needs
  its own seam. Some duties that install with held use (session-start checkpoint
  resume, whereabouts recording, match item spawning) can have the wrong owner.
  Settle the owner of each duty with a real consumer before you add a gate.
- **Items, abilities, world items, world returns and the match.** The runtime
  names them in its schedules, ports and rows.
- **The hub's asset catalog.** The hub builds it from Ambition's registries and
  world manifest before any plugin. Build it from the fragments of each selected
  game.

Combat, damage, projectile travel, sheets, the save and interaction are core.
They are not cuts.

### SC1 — select rule subjects inside the work gate

A gate answers whether any room needs work. It does not filter a query. A writer
then selects each subject by that subject's own live room.

| Relation | Owner |
| --- | --- |
| Installed service | Host and capability installer |
| Work gate | `CurrentRoom::in_scope`, `RulesScopeSet` |
| Subject permission | `LiveRuleRooms`, `RulesOf<T>`, `RulesScope::governs` |

A declared rule reads `RulesOf<T>::of(subject)`. A writer with the installer's
scope uses that same scope. Do not infer permission from a missing input edge.

One shared run condition has one answer for a schedule run, and a room can change
inside that run. If late work must see the new population, give the work on each
side of the existing publication boundary its own gate.

## Capability installation contract

An owner contributes its systems, preparation support, ports, rewind
declaration, session retirement and public milestones together, through an
ordinary Bevy plugin or function. A missing prerequisite gives a clear error at
installation. Absence is a designed state, not an `Option` that hides required
work, and not a dummy resource. Test for the resource that a system needs, not
for a proxy such as `AssetPlugin`.

**Q73 (ruled):** opaque installation is prohibited, not the Bevy `Plugin` type.
The host requests each capability, its systems sit in documented public
milestones, and the composition root controls its presence and the order between
published boundaries.

A port installs its schema, projection or reducer, phase and prerequisites
together ([domain contracts](extension-domain-contracts.md)). Bevy messages are
not rollback queues.

## Scheduling contract

For each public milestone state what is true on entry and exit, its phase, its
run conditions, whether `Commands` are applied, and the population that it
covers. Order only on a real read, write or semantic need. An empty optional
phase must not stop a required one. A composition block states a relation between
two owners; it does not list one owner's private steps.

### Single-source declarations and causal visibility (SA6)

A fact that several consumers need is declared once, beside its domain, and the
consumers derive from the declaration:

- `DomainDeclaration` gives a domain's rollback rows and session part.
- `reset_with_each_session` and `absent_outside_a_session` give the lifetime of a
  resource, beside its installer.
- `durable_section` gives a domain's part of the save. Its contract is in the
  module documentation of `ambition_persistence::durable_section`. A new section
  needs no edit to the save crate, no save version and no rollback schema bump.

Persistence stays separate from rewind. Do not add an umbrella descriptor that
imports every domain. Remove a guard only when its failure cannot be built or is
found by other means. The scheduling half is in
[simulation authority](../../systems/room-replay.md#a-message-that-a-rewind-clears).

## Compile-time optionality

Measure an independent manifest with the features that it states. Features unify
across paths, so an opt-out on one edge does not remove another edge's request.
A workspace test run links capabilities that the shipped game leaves out, so a
defect that appears only in their absence is not visible there.

## Supported profiles

`ambition_platformer2d_runtime::profile` declares each `EngineProfile`, and
`PlatformerEnginePlugins::for_profile` builds it. The registry owns the list. A
game's `ENGINE_PROFILE` leaves out only what its rooms do not use
(`USED_CAPABILITIES`).

`crates/ambition_platformer2d_host/tests/supported_profiles.rs` proves for each
profile that it steps a real body, that each omitted capability is not installed,
that the session edges validate, that a second session steps as the first, and
that content which needs an omitted capability is refused. A control builds the
full group. To remove a profile's promise is a decision, not a cleanup.

`check_engine_profiles.py` expects the omitted crates to be linked. When one
leaves the closure the check fails, and you can then strengthen that promise.

## Rollback and external effects

Register an optional domain only when its profile includes it. Keep registrars
typed: `RollbackRegistrar` has generic methods and cannot be a `dyn` service.
Keep wire identifiers and encoding in an ownership-only move. The effects journal
releases a confirmed effect once in a process; that is not exactly-once delivery
to a disk or a network.

## Ruleset and session scope

A game chooses policy and capabilities. A session owns the active lifetime. A
host chooses platform and backends. When a scoped ruleset leaves, restore the
earlier policy.

## Acceptance

Each optional capability has stated prerequisites, a small positive case, a
supported absence case, re-entry and retirement, its rollback declaration, and a
statement about its resolved closure.

## Forbidden regressions

- No central list in the core that a new domain must edit.
- No service locator, type-erased dependency injection or metadata registry that
  claims an operation which nothing installs.
- No gameplay in the runtime to avoid a Cargo direction.
- No type-level list of all capabilities.
