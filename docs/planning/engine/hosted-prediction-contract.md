# Hosted multiplayer: open work

**State:** OPEN, not selected. The [work queues](../queues/README.md) do not
select network transport. Correct a defect here when a queue item meets it.
The current contract is in [hosted multiplayer](../../systems/hosted-multiplayer.md).
Jon set the direction on 2026-11-10
([decision](../maintainer-decisions.md)): a player's game hosts the world, a room
is the rollback unit, and no company server is required.

## Defect: a guest builds a crossing's bodies in the wrong room

The `inn-split` case of `scripts/checks/check_hosted_world_link.py` fails
(2026-12-16). While a guest crosses, `build_spawned_bodies` builds the host's
spawn rows into the room that the guest is leaving. The guest's room load then
builds the same `SimId` again.

- Build a row only into a live room of the definition that the row names
  (`RoomNamed`).
- If the room load later builds a body with a `SimId` that the host already
  sent, keep the host's copy.
- Done when `inn-split` passes and the other cases still pass.

## Limits by contract part

Code comments use the labels HP1 to HP5.

| Label | Contract | Open |
| --- | --- | --- |
| HP1 | A guest predicts, but it does not settle the shared world | Save flags have no decision on the link: a guest settles its own save. A refused narrative grant is only logged. |
| HP2 | A correction is the complete canonical continuation of the body | Cloned rows are not in it (`RoomSnapshotRows::held_back` names them for a body). The size on the link is not measured, and the value goes whole each tick. |
| HP3 | Publication revision, executed tick and admission are separate | A guest that becomes available again after a slow link has no test. |
| HP4 | The room environment and pace are part of the continuation | Two predicting bodies in one guest would each import the environment. Platforms outside the predicted room run locally. |
| HP5 | The host decides the subject; construction and control are separate | A changed value in a cloned construction row is not compared, only its presence. A direct write of `DrivingParticipant` during a run is not a handover: use possession. |

## Other open work

- **World object consumption.** A consumed object and its exchange commit at
  once. If one takes or gives bag items in a room that rewinds alone, its answer
  must wait for the committed bag. Today only coins are used, so nothing is
  wrong yet.
- **Seats.** Guest seating does not count a second local player on the host.
- **Play.** Nobody has played the hosted mode in a window.
- **Product.** Host migration, reconnect, save ownership and progress ownership
  are in [ADR 0035](../../adr/0035-distributed-multiplayer-without-required-services.md)
  and [multiplayer](../game/multiplayer.md).

## Acceptance for new prediction support

Add support for a named body and environment, not for "all bodies". Prove an
in-place correction, a correction that recreates an entity, and the refusal of
an unsupported composition. Measure the guest's tick, the bytes and the replayed
ticks before you add a digest or a delta.

## Forbidden regressions

- Do not use equal position and velocity as the complete verdict.
- Do not let a received row write a predicted body outside a correction.
- Do not send a second command for a write that the host already makes from the
  same input.
- Do not make a network backend a dependency of an offline game.
