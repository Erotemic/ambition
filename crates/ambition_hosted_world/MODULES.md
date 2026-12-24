# `ambition_hosted_world` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_hosted_world** — A hosted world's replication: the host's bodies reach a guest App by `SimId` (NET-AUTHORITY-EXPERIMENT, `engine/hosted-world-networking-experiment.md`).

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`admission`](src/admission.rs) | The host's admission of each guest seat's prediction subject (HP3, `docs/planning/engine/hosted-prediction-contract.md`). |
| [`body_row`](src/body_row.rs) | A body's replicated motion row, and the guest's adoption of it. |
| [`continuation`](src/continuation.rs) | The continuation of a guest-driven body (HP2, `docs/planning/engine/hosted-prediction-contract.md`). |
| [`input_clock`](src/input_clock.rs) | Input sample order is independent of the estimated host tick. |
| [`input_history`](src/input_history.rs) | Input prediction and retention for the hosted world. |
| [`menu_pause`](src/menu_pause.rs) | Pause votes use the host's connection and seat assignment. |
| [`possession_rows`](src/possession_rows.rs) | A seat's possession, from the host's control owner to a guest's (HP5, `docs/planning/engine/hosted-prediction-contract.md`). |
| [`prediction`](src/prediction.rs) | A guest that predicts its own body (NA-3), in production. |
| [`room_rollback`](src/room_rollback.rs) | A host that keeps a guest's room correct by rollback (SIMULATION-ISLANDS). |
| [`row_recipes`](src/row_recipes.rs) | A host body whose construction is its rows, built on a guest that did not predict it (HP5, `docs/planning/engine/hosted-prediction-contract.md`). |

_10 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

`src/lib.rs` installs the replication, and the `udp` module is behind the `renet` feature. The host's world is the only authority: the host writes rows (for example `BodyRow`, `LifeRow` and `RoomNamed`) from its simulated components, and the guest applies them after replicon's receive. The guest sends `GuestInput` (its seat's control frame), `GuestRoom` (the room definition it holds) and `GuestPauseVote` (its request to pause). `RoomOf` is replicon's visibility filter, so a guest is sent its own room and its own seat's body. The comparison with GGRS is `docs/planning/engine/hosted-world-networking-experiment.md`.

## Input ownership

`GuestInput.sequence` orders render samples within one connection. The tick is
estimated from the replicated host clock, elapsed time, and the fixed step.
Samples for one tick use the latest held controls and combine button edges.
Prediction keeps held controls and clears edges. Input ticks must be within
`REWIND_HORIZON` of the host's past or `MAX_INPUT_LEAD` of its future.

A disconnected seat loses its arrived, used, and local input history, sequence
counter, and current controls. A new owner starts at its own assignment tick and
cannot rewind the previous owner's frames. A guest without a body can send its
join press through the normal control path.

Automatic allocation reserves admitted session participants and connected guest
seats. Authorized clients without a seat remain eligible on later updates.
The UDP protocol ID is `ambhost3`. Both ends must support the pause messages.
