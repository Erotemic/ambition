# Bounded perception and attention

**State:** demand, cheap belief and the attention budget are built. The crowd
representation and one timing measurement are open. This page owns how much of
the world a brain gets each tick. **Ruling:**
[ADR 0034](../../adr/0034-perception-is-bounded-by-attention.md).
**Related:** [fighter brain](fighter-brain.md),
[world facts](world-facts-observations-and-memory.md) and
[behavioral fidelity](behavioral-fidelity-and-approximate-navigation.md).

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

Open. Each fighter perceives at three fidelities:

```text
EXACT ATTENTION       bounded: the attackers, the target, the nearest threat,
                      the projectile that is about to land
PERSISTENT WATCHLIST  bounded: boss, rival, escort target, objective carrier.
                      Reached by stable SimId through an index, not by a scan
AGGREGATED WORLD      bounded: some groups and one summary
                      "7 hostiles approach from the right"
```

**A mob is one percept.** Many enemies around a body become one
`CrowdPressure` (count, nearest distance, centre, approach velocity, angular
coverage, combined threat, escape gap) and a few exact actors. A member becomes
exact only after the brain selects it.

- Salience adds time to collision, recent damage, objectives, power difference,
  line of sight and the watchlist. Today it uses hostility and distance only.
- Aggregate one time each tick for the room. A fixed grid of cells is a
  candidate. A grid alone does not solve a mob, because adjacent cells can hold
  many actors.
- Target acquisition reads the attention set, the watchlist and promoted group
  members, not the room.
- Brain classes have different budgets. An ordinary Hall actor does not pay for
  this representation.

Optional: a streaming top-K selector in `attend`, which now sorts all visible
candidates before the cut. Do it only after a measurement separates selection
from memory and reports. Keep the order, the ties and the remainder counts.

## Acceptance

- Structural: at a population of 200, each fighter keeps at most K exact
  actors, W watchlist rows and G groups.
- Empirical, with tactical brains in `dense_melee_pit` (Q93): without a budget
  the decision cost increases with the population, and with the budget it goes
  flat. This needs interleaved timing arms on a quiet machine. It is not
  measured. The structural clause for the exact view is.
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
