# Construction and reconstitution: open work

**State:** OPEN / NARROW. Typed construction, candidate publication, checkpoint
restore and reload use one road.
[Construction and session lifetimes](../../systems/construction-and-session-lifetimes.md)
and [checkpoint restoration](../../systems/checkpoint-restoration.md) state the
contract. This page keeps the remaining work.

## Open work

- **Feedback for a refused door.** A refused transition cancels cleanly, but the
  player sees nothing. Only a log records it. No shipped road refuses today.
  Decide what the player sees when one does
  ([decision principles](../decision-principles.md)).
- **A saved runtime object in the first room.** No test proves that the first
  room of a candidate session builds an object from a saved mint row. It needs a
  save whose ledger, custody and mint rows describe such an object.
- **Prefetch plans.** `prefetch_neighbor_room_preparation_system` mixes a cache
  of construction plans with the residency of neighbor art, so a headless game
  keeps no prefetched plans. Separate the two parts.
- **A checkpoint outcome on screen.** Nothing shows the terminal outcome. When a
  customer needs it, publish a message at completion. Do not poll
  `SessionCheckpointOutcomes`.
- **Restore verification.** Clocks and portals have no accepted snapshot, so
  verification does not check them. Extend it when a case fails.

## Known limits at the session edge

- A shell that lowers a composition-level bag into one experience gets an error.
  No composition does this.
- A content reload can change item uniqueness between the preparation and the
  adoption of a candidate. The bag then has the older rule.
- A save that changes on each frame holds the route. No field does this.
- The first room of the shipped app cannot refuse, because its binding comes from
  its own plan.

## Native continuation after destructive restore

Done. The rule is in
[construction](../../systems/construction-and-session-lifetimes.md#restore-of-a-recreated-entity).
A scripted lift keeps its platform key (`MechanismLift`) as a value row.

## Forbidden regressions

- No second constructor for a player, an enemy, a boss, a form or a peer.
- No constructor call to repair a missing rollback row.
- No publication of one domain's part before the others.
- No universal recipe enum and no registry of string or `TypeId` callbacks.
- No promise of general undo for native effects.
- No request that changes a domain before the lifecycle slot admits it.
- No new rollback baseline before verification.
