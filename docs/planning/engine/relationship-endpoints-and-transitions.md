# Relations across endpoint changes: open work

**State:** OPEN / NARROW. Capture, ride, possession and carried-item rules are
built. [Body relations](../../systems/body-relations.md) states them. The
[work queues](../queues/README.md) select work.

## Revalidate the effective role and licence at publication

A character change can remove `CanPilot`
(`GrantedBodyFacts::retract` in `ambition_platformer2d_actor_spawn`). An
active ride does not test the licence again, so a rider can keep a ride that a
new boarding refuses.

1. State the policy: `CanPilot` is an entry rule, or a ride needs it always.
2. If a ride needs it, test the affected pair after the new form is complete and
   before steering or the saddle uses it. End the ride once through the native
   dismount.
3. A form that keeps the same mount class keeps the ride. Do not dismount in the
   gap between the removal and the new grant.
4. Prove a compatible change, a lost licence and a refused publication, and
   restore across the change.

## Smaller limits

- The saddle pin ends a ride with `DismountReason::PoseRefused` by itself. It is a
  second writer of `RiderDismounted` beside `apply_dismount_requests`. No defect
  is known.
- A restore that spares no room while one definition is live twice does not guess
  the custodian. It does not reinstate the item. Two live instances of one room
  are refused today, so nothing reaches this.
- A carried item with no holder that cannot be placed stays in custody and asks
  again. Add an explicit pending placement if this is ever seen in play.

## Forbidden regressions

- `InCustodyOf` is not the group of a new departure.
- No general relation graph, no entity for each relation, and no scan of all
  bodies each tick.
- No relation change before the last refusal check of its operation.
- No pose hold given to a candidate that did not get the saddle.
- No lookup of a custodian by `SimId` across all live rooms.
