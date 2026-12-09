# A schedule build lists disconnected pairs only where they are read

This is `bevy_ecs` 0.19.1 from crates.io, under its original licenses
(`MIT OR Apache-2.0`). The package's examples and dev-dependencies are removed.

The patch is in `src/schedule/graph/dag.rs` and `src/schedule/schedule.rs`:

- `DagAnalysis::new_with(graph, order, list_disconnected)` is `DagAnalysis::new`
  with the list of node pairs no path connects made optional. Without it, the
  connected pairs come from the reachability matrix's set bits instead of a
  walk over every pair. With it, the list is reserved once at its exact length
  (every pair the matrix does not hold) instead of growing.
- `Dag::analyze_without_disconnected` uses it, and `ScheduleGraph::build_schedule`
  analyzes the set hierarchy and the set dependency graph through it. Only the
  flattened dependency graph's analysis keeps the list, which
  `Systems::get_conflicting_systems` reads for ambiguity detection.

The list has an entry for almost every pair of nodes: O(n²) memory, pushed one
pair at a time. Ambition's `Update` graph has thousands of systems and sets, and
the first build of its schedule (the first frame of every App) spent most of its
time growing these lists for the two analyses that never read them. In a release
direct entry to the hub (2026-12-09) the schedule build was the largest part of
the first long frame. Behaviour is unchanged: the same pairs are connected, and
the flattened graph lists the same disconnected pairs in the same order.

Remove this patch when an upstream release builds the disconnected list only
for the analysis that reads it.
