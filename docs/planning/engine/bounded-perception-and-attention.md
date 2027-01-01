# Bounded perception and attention

**State:** demand, cheap belief and the attention budget are built. The crowd
representation is not selected. This page owns how much of
the world a brain gets each tick. **Ruling:**
[ADR 0034](../../adr/0034-perception-is-bounded-by-attention.md).
**Related:** [fighter brain](fighter-brain.md),
[world facts](world-facts-observations-and-memory.md) and
[navigation](platformer-navigation-and-reachability.md).

## The rule

> A brain does not receive the room. It receives a **bounded tactical
> representation** of the room. Its size does not grow with the population.

More actors in a region increase the detail of the crowd summary. They do not
increase the data for each brain. The scarce resource is the construction of
the representation, not cognition. A sparse room shows `kept` saturating
because the viewport bounds it. A dense room shows it growing until the budget
stops it.

## OBS1 — make attention the native evidence admission boundary

- A brain declares `PerceptionRequirement`: `None`, `TargetBelief` or
  `TacticalWorld`. Modules add their demand. A room with no reader prepares no
  peer rows.
- `perceive_for_decision` in
  [body/perception.rs](../../../crates/ambition_platformer2d_actor/src/body/perception.rs)
  owns admission for each body. Memory, target acquisition and crew reports
  read exactly the attended set.
- `TACTICAL_ATTENTION` bounds the set: living hostiles first, then distance,
  then id. `AttentionRemainder` counts the rest. `TargetBelief` uses the same
  set and builds no view.
- `WorldMemory::RETAINED_AT_MOST` bounds memory. Decay bounds it only in time.
  The pursuit target is the last row to go.
- The cheap road and the full view use one definition of "in view"
  (`peer_is_visible_to_body`) and one of "hostile" (`peer_is_hostile_to_body`).
- The cheap road also feeds the memory. Without that update, pursuit of a
  remembered foe breaks.
- Sighted viewers share the spatial index of the live room.
  `Perception::Omniscient` still receives the room.
- Senses are derived when the body decides. `PerceptionExtentOverride` is a
  development control that is read once, when the App is built.

## Rollback

`PerceptionMemory` is canonical rollback state. The attention cut must thus be
deterministic: stable `SimId` order, fixed capacities, no hash iteration and no
late asynchronous result. The spatial index is derived.

A resolved hit updates memory in `CombatSet::Settle`, before the snapshot. A
rewind clears `ResolvedBodyHit`, so this cannot wait for the next tick.

A change to what builds the memory is a replay and save decision (ADR 0023 and
ADR 0034), not a performance change.

## Target representation

Not selected: no shipped room shows a cost. If a crowd needs it, each fighter
perceives at three fidelities, and each has a bound:

- **Exact attention:** the attackers, the target, the nearest threat and the
  projectile that is about to land.
- **Watchlist:** a boss, a rival, an escort target. An index by stable `SimId`
  finds them, not a scan.
- **Aggregated world:** some groups and one summary.

**A mob is one percept.** Many enemies around a body become one crowd row
(count, nearest distance, direction, threat, escape gap) and a few exact
actors. Aggregate one time each tick for the room. A grid alone does not solve
a mob, because adjacent cells can hold many actors. Target acquisition reads
this set, not the room.

## Acceptance

- At a population of 200, each fighter keeps a bounded number of exact actors.
- With tactical brains in `dense_melee_pit` (Q93), the decision cost goes flat
  with the budget and increases without it. The timing is not measured.
- A sparse room does not count.

Measure with `scripts/measure/measure_perception_density.sh`. Its rows separate
`offered`, `visible`, `kept`, `admitted`, `rich`, `retained` and `reports`. A
cap on the output is not a bound on all of these costs.

## Forbidden regressions

- Do not answer cost with `if StandStill { continue }` or with dormancy.
- Do not write visibility or hostility again for a cheap road.
- Perception reads threat facts such as `ProjectileAllegiance` directly. It
  does not own projectile steps, hit admission or control arbitration.
- A target in one live room must not influence a body in another.
