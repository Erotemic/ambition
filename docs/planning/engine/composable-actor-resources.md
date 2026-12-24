# Composable actor resources and prepared bindings

**Scope:** actor resources such as fuel, Mana, Limit, stamina and shot ammunition, and
the binding from an authored resource identity to the systems that use it.
**State:** partly built. Named resources live in a bank for each actor. Smash Limit and
Ambition Mana use it. The open work is at the end.
**Related:** [character authoring](character-authoring-package.md),
[content generation and reload](content-generation-and-reload.md),
[capability linking and prepared facets](capability-linking-and-prepared-facets.md) and
[actor effects](actor-effects-and-modifier-composition.md).

## Current implementation

- `ambition_resource_spec` owns `ResourceId` (a digest of the authored name),
  `ResourceCost` and `ResourceDeclaration`.
- `ActorResources` is the bank: one shared `ResourceLayout` and the live levels. It is
  rollback state. Spawn and reset use the same declarations.
- A move states its price as `MoveGates::costs`. `can_pay` and `pay` read the same bank on
  the same tick, total repeated identities first, and pay all terms or none. Payment
  occurs at the accepted start, before a destructive teardown.
- Smash declares Limit in its match rules. The Ambition provider declares Mana for its
  home body. A body with no pool gains nothing from a fill, and the HUD reads an
  `Option`.
- Access is a binary search over the layout, and each shipped layout holds one resource.

## Invariants

- Zero resources is a complete composition. No placeholder pool satisfies a query.
- Resource names are content. No central enum, no Rust type for each resource, and no
  universal `ActorAttributes` map. Walk speed, weight, HP and timers stay with their
  owners. Move a numeric fact to a shared family only for a real, content-defined need.
- One mutable authority for each resource. No mirror for a HUD, role, price or policy.
- Policy (fill, drain, decay, efficiency, stock loss) belongs to the game or the
  capability. The pool stores only the value.
- A price that names a missing resource refuses. It is never a free move.
- A character owns which pools it has. A capability owns the meaning of a role.
  Composition binds the two.
- A layout is immutable. A changed set of resources selects a new layout and maps the live
  amounts by stable identity, with a stated removal policy. Slot numbers never enter
  authoring or a save.
- A layout is deterministic across peers. It does not depend on map iteration, load order
  or component IDs.
- An expired effect does not refund a payment and does not restore an earlier value.

## Open work

1. **Move shot ammunition into the bank.** `PlayerProjectileState` holds its own pool,
   refill rate and prices (`ProjectileSpawner`, `ProjectileKind::cost`). Declare the
   resource only where a composition owns it, and keep it independent of Mana. State the
   policy for removal and regrant: today, removing charge execution discards the pool and
   its return gives a full one. No ruling makes that a refill rule. Charge recognition,
   buffering, kind selection and cooldown stay with their owners.
2. **Publish a spend only after emission is admitted.** `Firing::fire` installs the spent
   spawner and then ignores the result of `ProjectileWriter::write`. A refused emission
   must leave the pool, cooldown and fired outcome unchanged.
3. **One payment vocabulary.** The portable ability host still has a Mana-specific price
   (`SpendManaPort` and the `mana` field of its `Costs`). Use the resource identities and
   cost terms there.
4. **A main-game slice with several resources.** Two or more independent pools, one
   ability with a price in both, and one efficiency rule from progression or loadout, with
   no engine edit when a name, capacity, binding or price changes. If a new identity needs
   an engine edit, reopen the design.

### Prepared handles, when a customer needs them

No prepared slot, plan identity or layout migration exists, and one-resource layouts give
no reason to build them. If role bindings, large layouts or a loadout that changes the set
make them necessary, keep these rules:

- The identity of a plan covers layout, bound prices and role bindings. Two plans can share
  a layout and differ in a price or a binding, so a layout check does not prove a payment.
- Resolve role aliases before the affordability check, and total the terms by slot.
- Rollback restores the values and the plan they are read through. A plan that a snapshot
  can name stays until its generation ends. An identity is a digest or a canonical ordinal,
  never a cache insertion index.
- A stale or foreign binding refuses before mutation in each build, not only in debug.
- Publish repertoire, bindings and plan at one boundary, so new prices are never read
  through old slots.

## Acceptance

- A body with no resource, a body with one, and a body with several each start, pay, refuse,
  reset and rewind correctly. A refusal never pays partially.
- Trigger, cancel, charge-shot and portable-ability roads agree on one payment for one
  accepted action.
- Edits of a capacity, price or name need no host rebuild, and an invalid candidate leaves
  the active generation unchanged.
- Claim no compile-time or run-time gain without the measured lane and its control.
