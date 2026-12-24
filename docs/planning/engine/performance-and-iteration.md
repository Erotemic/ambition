# Performance and iteration

**State:** STANDING. This page owns the measurement contract, the conclusions
that still direct work, and the candidates that wait for a measurement. No CPU
campaign is active.
**Evidence:** `dev/ambition_dev_measurements`.
**Instruments:** [profiling](../../recipes/profiling.md).
**How to write cheap code:** [execution cost](../../concepts/execution-cost.md).
**Assets:** [preparation and residency](asset-preparation-and-residency.md).

## What this page owns

Keep four questions apart. A number from one is not evidence for another.

1. **Shipped-frame performance:** the program that a player runs.
2. **Simulation throughput:** the simulation without rendering.
3. **Asset latency:** hitches when an asset is prepared and first drawn.
4. **Developer iteration:** compile, link, test and disk cost.

## Measurement contract

- Record the HEAD, command, machine, build profile and features, scene and
  population, warmup, and the clock or frame cap.
- Use one HEAD for a long run. Do not edit the tree during it.
- Measure the shipped program first. A profiling build, a harness or a tracer is
  a different program. Tracy makes a simulation tick several times slower; use it
  to rank systems, not for absolute time.
- An optimization needs a baseline, a changed arm, a control that still does the
  work, and enough runs to see past the spread. Take the baseline again when the
  instrument changes.
- Report preparation, steady work and invalidation separately.
- A structural cut can be proved without a claim of speed. State which one you
  proved: Cargo closure, compile work, linked bytes, installation or run time.
- Point to the tool that computes a count. Do not copy the count.
- A software renderer cannot decide a phone or a GPU result. Write "not measured"
  and continue.

## Current conclusions

- **Two fighters are not the frame cost.** Simulation cost matters as the
  population grows. Measure the curve; do not extrapolate from two bodies.
- **Raster cost is material on a weak GPU.** It is a quality-tier question, not a
  reason to delete simulation features.
- **The first use of an asset makes a hitch,** even when its bytes are present.
  Keep generation data immutable, and do not decode metadata in a frame after
  admission.
- **On a phone, the number of systems that run is a cost.** Much of the CPU was
  the executor's work for each system, outside any system body. The main-world
  schedules are single-threaded for this reason. Do not undo that without a
  profile.
- **The simulation takes its ticks first.** If the device slows by a factor, the
  frame rate falls by more than that factor.
- **Independent bodies integrate in parallel queries.** Their effects are
  published in stable session, room and identity order.
- **Type checking and code generation are different costs.** An instrument that
  sees only `cargo check` cannot judge a cut in generated code.

## Developer iteration

- Use the configured development profiles, the verified target volume and the
  shared free-space check. A script that runs Cargo in a loop uses that check too.
- Targets for a warm edit: content validation in 1-5 s, focused behavior in
  5-30 s, a native local check in less than two minutes. The
  [test owner](../test-suite-rationalization.md#local-edit-feedback-sa1) owns the
  selection.
- A native system body, a pure schema rule and authored data are different edits.
  Name the consumers that must not rebuild, and show the path that remains.
- A command selects its services, and an instrument adds only itself. The tools
  package keeps `sim` free of the renderer, and `causal`, `profile` and
  `perf_probe` build on `sim`. Two tests in `scripts/tests` hold the absence.
- Keep a generic function for the type-dependent step (a codec, a phase marker,
  a system conversion) and call one ordinary function for the rest.
- Do not freeze a new compile baseline only to make a gate green.

## Selected — specialize execution and remove inactive work

The selected packets have landed. Their rules are in
[execution cost](../../concepts/execution-cost.md).

One candidate is open. `update_actors` gathers its admission reads, which count
the body's live shots, before `attack_kit_of` can return for a body with no
forecast demand. Test the demand first. Keep a shared count only if it has a
measured benefit, and do not reuse it at a later acceptance cut.

## Candidates that wait for a measurement

None of these is selected. Reproduce the cost on the current build, change the
smallest part, and compare.

| Candidate | What must be true first |
| --- | --- |
| Terrain skin (`chain_skin.rs`): `earth_mesh` visits each grid cell of a polygon's box, and `dress_chain_turf` spawns a sprite for each piece | A long or steep surface room shows the cost. Separately, check that a changed theme, tier or reloaded asset rebuilds the dressing once and frees the old handles. That is correctness. |
| Portal windows: a target for each paired end, repeated clipping, occluder copies | [Portal view delivery](../../systems/portals.md#rendering) owns demand and lifetime |
| Read models built once for a drawn frame, not once for a tick | A rule for headless, trace and rollback readers |
| Skip a body that is exactly at rest | A fingerprint of all its step inputs, compared with a stepped body across rollback |
| Navigation graphs kept by room geometry and body | A current customer pays for the build |
| `MoveSpec::frame_data` computed once for a moveset | A fresh trace names it |
| Hit-flash material refreshed at zero intensity | Flash and portal compositing stay correct in each view |
| Bevy and dependency systems that build a query each frame (LDtk, Yarn, lights, GGRS) | A small upstream fix, or a profile that justifies a fork |
| Curved-search callback in `material_cast/curved.rs` | Emitted code shows real duplication. Keep the callback order: a rejected contact continues along the same curve. |

**Product choice, not asked yet:** `build_for_android.sh` adds developer tools by
default (`android_dev`). A build for players needs a decision.

## Closed directions

Do not reopen these without a new contrary measurement: deleting capabilities for
frame time, blanket change-driven projections, parallel scheduling before a
hotspot is known, fewer archetypes or entities with no attributed cost, and broad
physics rewrites. An index in the block query of the body step gave no gain.

A lower simulation rate changes gameplay tolerances. Use the
[tick-rate plan](simulation-tick-rate-compatibility.md).

## Acceptance

Budgets are measured for each target class that needs one. Population curves name
the responsible phase. A hitch has a lifecycle stage. Each quoted benchmark can be
run again from its recorded configuration.

## Forbidden regressions

- No receipt across a moving tree, and no conclusion from a different program.
- No optimization without a control and an attribution.
- No Cargo loop that avoids the target and disk checks.
- No dated benchmark diary on this page.
- No serialized [prevalidated content artifact](prevalidated-content-artifacts.md)
  as a side effect of this work. That hold stays.
