# Two panel exits can leave two last results in the save

**P2** — no story condition reads `activity.ended panel.*` today. A song records one result for all its players, so songs are safe. Correct it before a quest uses the result of a shared panel.

Open the same question for two players. Start with no saved result. On one tick, let the first player choose `yes` and the second choose `no`. Both rows close the panel. A later story condition can read both `activity.ended panel.vote yes` and `activity.ended panel.vote no` as true.

## Cause

`close_panel` calls `record_end` once per seat. Each call computes flag changes from the same save before the effect bus applies either message. `activity_ended` clears only results that are already on in that save. The two messages therefore set different flags and neither clears the other. The activity unit test applies each change before it computes the next one.

## Correction and check

Apply each result against the current state at the point where the write takes effect. Preserve the room and tick of a held write. Check that only the last result in seat order is true, that `played` stays true and that another panel keeps its result. Repeat with two writes that wait for confirmation.

**Owner** — [Panels](../../sdk/panels.md)

**Queue** — 5, [simulation and scripts](../queues/engine-simulation-and-scripts.md).

## Evidence from the repository root

```bash
rg -n 'fn (close_panel|play_panels|record_end|apply_flag_effects)|activity_ended\(' crates/ambition_platformer2d_runtime/src/{panels,activities,effect_bus}.rs
rg -n -A10 'fn activity_ended' crates/ambition_persistence/src/story.rs
```
