---
id: execution-cost
aliases:
  - execution specialization
  - work selection
  - run conditions
  - spatial grid or scan
  - frozen lookup
implemented_by:
  - crates/ambition_geometry/src/spatial.rs
  - crates/ambition_binding/src/cardinality.rs
  - crates/ambition_platformer2d_core/src/lib.rs
last_verified: 2026-12-23
---

# Execution cost: prepare once, and work on demand

## Definition

The semantic model can be general. The game runs the cheapest implementation
whose conditions hold for the operation. An installed capability, a dormant
object or a distant portal must not make each actor run the general algorithm.

Measurement rules are in
[`../planning/engine/performance-and-iteration.md`](../planning/engine/performance-and-iteration.md).
The instruments are in [`../recipes/profiling.md`](../recipes/profiling.md).

## Three layers

| Layer | Purpose |
| --- | --- |
| Semantic contract | What an operation means: shapes, order, time, effects, refusals and supported limits |
| Reference evaluator | A direct or exhaustive evaluation for tests, replay and offline inspection. It can do more work |
| Production implementations | Prepared lookup, closed forms, local queries and bounded general evaluation. The admitted input selects one |

- Do not run a reference solver beside each gameplay query.
- An input outside a fast case goes to the next supported implementation. A
  work limit gives a deterministic continuation or a truthful refusal.
- Elapsed time, machine load, cache warmth and worker order must not change an
  accepted result, a refusal or a delivery tick. A cache hit and a cache miss
  must give the same bits, because peers and replays commit them.
- Algebraic equality is not floating-point equality. A new tolerance does not
  permit two peers to commit different states.

## Prepare at the binding time

Prepare a fact where it becomes fixed: a clip's tracks when the sheet is
prepared, an extension entry's suppliers when the module set is admitted, an
object's address when its construction commits. The owner's publication carries
the identity of the prepared value. Do not hash or sort the full input to ask
if it changed.

A derived index can be rebuilt. It is not a second journal, and an old index
must not select a value of a new generation. Rollback rebuilds derived work
sets from the restored journals; Bevy change ticks do not prove that a derived
set is current.

## Select setup from actual demand

Count the whole lifetime: build, updates, queries, exact filtering and result
consumption. A linear scan is the reference, and it is frequently the cheapest
production path.

- Candidates and queries are different populations. One subscriber among a
  thousand bodies makes one query, so a large candidate list alone does not
  justify an index.
- Select before the optional setup. A scan inside an index that is already
  built saves nothing.
- Measure a threshold through its real consumer. A crossover from a different
  consumer was wrong by more than ten times.

The selectors are `worth_a_grid` (script contact sampling) and `worth_an_index`
(behavior calls). Their thresholds are measured values for those consumers, not
general constants.

## Shared query operations

- `ambition_geometry::spatial` owns bounds queries: the direct scan, the range
  grid and the tree. A range result is exact for closed boxes, and it is still
  only a candidate for shape contact.
- `ambition_binding::cardinality` owns lookup over a frozen relation: missing,
  unique or ambiguous.

Rules for an implementation that replaces another:

- State the order of the result. Tree traversal order is not the canonical
  order. Sort before an early exit, a truncation or a query that can refuse.
- Limit bodies, not raw candidates. Remove duplicate bodies after the material
  query, or a relevant piece is lost.
- Keep an unknown bound as an always-candidate row. A finite-only index drops
  it, and the caller reads that as clear space.
- Keep absent, invalid and refused apart.
- A filter's answer depends on the row and the query, not on call order.

## Run a system only for its subject

The number of systems that run each frame is a real cost on a phone: each one
pays for its executor and parameter work. Archetype count is not the lever.

- **The condition is exact.** It is the body's own early return, moved out:
  `any_with_component::<C>` when the body iterates `C`.
- **Clean-up continues.** A pass that clears rows runs while a source exists
  *or* it still holds rows (`sources_or_rows`, `rows_or_drawn`).
- **Peek at messages.** Use `a_message_waits::<T>`, not `on_message`. Bevy
  evaluates a condition while the enclosing set is off, and `on_message` then
  takes the message from a system that never ran.
- **No `Local` in a simulation condition.** `Local` is not rollback state, so a
  restored world can need the clean-up that the `Local` believes is done.
- **No `Changed` or `is_changed` in a set that can be off.** The tick advances
  while the set sleeps. A restored snapshot also marks its values changed.
- Rules for one game use that game's room scope. A scope gate says that some
  live room matches; the system must still select each subject by its own room.
- Compare before you write a component or a resource. An unchanged write wakes
  each change filter downstream.
- Run `canonical_reconstitution` after you gate a simulation system.

A smaller system count is evidence, not the goal. Do not join systems across a
schedule boundary, a deferred flush or an owner only to lower the count.

## A slow tick costs more than once

The simulation runs 60 ticks a second at any frame rate. A frame costs
`R / (1 - 60 T)`: `T` is the time of a tick and `R` is the rest of the frame, in
seconds. Thus a slow machine loses more frames than its slowdown suggests, and
less `T` is worth more than less `R`.

- Rank work by CPU cycles, not by instructions. A cut of 21% of the instructions
  saved almost no time, because the main thread waits for memory.
- The count of systems that start is a large part of the main thread, and it is
  the same in a small room and in a large one.
- Large memory pages for the code gave no gain.
- After a long frame, a local game runs at most four ticks to catch up
  (`limit_local_catch_up`). Do not use this limit in hosted or networked play.

## What not to do

- No universal execution graph, cache service, interpreter or registry.
- No new whole-room or whole-population scan hidden in a preparation step.
- No optimization without a control that still does the work.

## Validation

Compare the direct and the indexed operation through the consumer, with setup,
invalidation and result consumption included. Change something unrelated (more
dormant objects, a distant portal) and confirm that the cost does not move.
