# A second Retry can restore references to a dead entity

**P2 · Static review at `f2b3c809fe`** (2027-01-01)

Save a checkpoint with a resource that refers to a body. Remove the body. Retry twice and leave the replacement alive between attempts. On the second attempt a component can refer to the live replacement while the resource refers to the original dead entity.

## Cause

`RoomSnapshotRows::restore` builds a complete map for components. Its `recreated` report lists only the entities it made on this call. `playtest::restore` gives only that report to `ResourceSnapshotRows::restore`, which reloads the original resource values each time. On the second retry the report is empty. The resource mapping step is skipped. `PossessionState` is one resource that maps body references.

## Correction and check

Give resource restoration the same complete map that component restoration uses. Keep the list of new entities for the insertion of `Rollback`. The existing opponent retry check compares positions. Extend the scenario to check a resource reference on both retries and again after removal of the first replacement.

**Owner** — [In-game authoring](../engine/in-game-authoring.md)

**Trigger to promote** — Before use of Retry to investigate possession or dialogue.

## Evidence from the repository root

```bash
rg -n 'recreated|let remap|a_snapshot_restored_again' crates/ambition_platformer2d_runtime/src/rollback/{room_snapshot,resource_snapshot}.rs
rg -n 'recreated|test.saved = point' crates/ambition_dev_ui/src/room_editor/playtest.rs
rg -n 'PossessionState' crates/ambition_platformer2d_actor/src/rollback_registration.rs
rg -n 'retry_brings|places\(&bodies' game/ambition_app/src/dev_tests.rs
```
