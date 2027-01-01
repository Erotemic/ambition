# Triage — diagnosed findings

Each finding page states what is true, the cause, the correction and its check, the owner, and the queue that
takes it. Before you act on one, run its evidence command: see
[re-measure a planning claim](../../recipes/re-measuring-a-planning-claim.md). When you fix a finding, delete its page
and its line here. First look for citations of the page in source comments and policies.

## Open findings

[Queue 5](../queues/engine-simulation-and-scripts.md) takes these, except the first. The agent of the in-game map
editor takes that one.

- **P1** [Save all rooms can overwrite a newer field value](shelved-room-revision.md)
- **P2** [Room rewind can restore a fine without its expiry time](law-room-rewind.md)
- **P2** [Two seats can buy the last item when rooms rewind independently](panel-stock-settlement.md)
- **P2** [Two panel exits can leave two last results in the save](activity-result-order.md)
- **P3** [Two equal charges in one tick can become one after a save](law-identical-charges.md)
- **P3** [Flight exit speed replaces the last step of the route](flight-final-step.md)

## Designs without a queue

- [`character-dialogue-from-suggestions.md`](character-dialogue-from-suggestions.md) — *interact* gives a placeholder
  while barks use the character's own lines. Jon settled the design. It is not built.
- [`ambition-registry-core.md`](ambition-registry-core.md) — the registration protocol and the duplicate policy.
  Workspace policies cite it.
