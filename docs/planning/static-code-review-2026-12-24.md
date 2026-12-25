# Static code review, 2026-12-24

**Method: static only.** Reviewers read the source. Nobody built the workspace, ran the
game or ran a test for this page. Treat each entry as a claim to confirm.

S1 to S70 are settled, and so are the leads. Delete a finding when it is fixed or
disproved, and delete the page when no finding is left. Agent 3 has it in hand.

## Findings

| ID | Severity | Confidence | State | Finding |
| --- | --- | --- | --- | --- |
| S71 | medium | 95% | traced | A mount is stopped dead at each edge of a room, and its rider is not |

### S71. A mount is stopped dead at each edge of a room, and its rider is not

Static only. Confidence 95%. Traced. Severity: medium.

`crates/ambition_mount/src/lib.rs` (`arrive_attachments`), called by `apply_staged_arrival` in
`crates/ambition_platformer2d_publication/src/transaction.rs`

**Scenario:** a player rides a horse at speed through a side exit, or flies a ship up into a sky. The
crossing keeps the rider's velocity (`ArrivalMomentum::Preserve` or `Turned`). The mount is moved with
`TransitVelocity::Zero`, and the mount is the one that travels, so the ride starts again from rest. A ship also
loses its warp: `warp()` returns 1.0 below 200 px/s.

**Direction:** step 1 of the [flight plan](game/unbroken-space-flight.md#step-1-the-ship-keeps-its-speed):
give the mount the same momentum as its rider.

**Confirm:** ride through a side exit in a headless run, and compare the mount's velocity on the tick before and the tick after.
