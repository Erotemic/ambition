# Compiler boundaries and build products

**State:** CB1–CB3 and CB4's base command cuts LANDED (2026-11-22 to
2026-11-25). The 2026-11-29 source review at `c903d99e8c2e` selects CB4's
remaining diagnostic-feature edge below. The Android CLI adapter and the
conditional curved-search experiment also remain open. CB4 records one build
sample per command selection. CB2/CB3 have no emitted-code or build-time
measurement. The original review at
`3ed50e318392b9c2aedc7e900a3358f75f716474` inspected source and manifests only.
[The work queues](../queues/README.md) select packets from this owner.

**Related owners:** [project builds](project-build-and-distribution.md),
[performance](performance-and-iteration.md),
[capability linking](capability-linking-and-prepared-facets.md),
[extension execution](extension-state-and-execution.md), and
[execution specialization](execution-specialization-and-work-selection.md).

## Time and rollback foundations

`ambition_time` uses `ambition_replay_messages` for message cursors and
`ambition_snapshot` for value encoding and Bevy registration. Its dependency
graph does not include the platformer core or Parry. The snapshot package
offers canonical serde values, Bevy math adapters, and ECS registration as
separate features. Geometry and hit types own their codecs.

## Selected boundaries

Let the executable select its dependencies. A schema library should not
import its checker, and a file-report command should not activate capture.
Within native code, retain types where they express different values or
system identities. Convert them before implementation work that depends only
on ordinary values. The first customers already have these conversion points;
they need no new registry, composition language or request interpreter.

Keep four build subjects distinct:

| Subject | Required work | A different subject |
| --- | --- | --- |
| Independent schema consumer | Parse, validate and lower selected authored vocabulary | Installing its native interpreter |
| Simulation tool | Compose real gameplay, step it and observe results | Selecting a render device or capturing a frame |
| Visible/capture tool | The same gameplay plus its presentation/capture adapters | Every unrelated report binary |
| Native game with authoring commands | Gameplay and its deliberately shipped `content` command | An Android library entry with no desktop command dispatcher |

Runtime plugin omission, compiled dependency absence, retained executable code
and packaged asset bytes need different evidence. A host that supports several
experiences may legitimately retain all their providers even while one room
is active. Do not prune that product by its current room selection.

## What the evidence establishes about cost

| Boundary | Landed result | Remaining evidence or work |
| --- | --- | --- |
| CB1 schema/checker inversion | The checker depends on the schema library; the reverse CLI edge is gone | Independent-consumer build cost; Android's unused desktop command adapter |
| CB2 installation conversion | Typed codecs and system conversion feed one non-generic schedule installer | Emitted function families, codegen and warm consumer-edit cost |
| CB3 phase adapters | Phase-specific drains call shared projectile/status reducers | Emitted reducer code and actual build/size effect |
| CB4 tool activation | Offline reports, simulation and visible/capture work have separate selections; base `sim` excludes rendering | Diagnostic features still select `game`; the reported build table has one sample per arm |
| Curved-search experiment | Source passes the acceptance closure into numerical search | Substantial duplicated emitted code must justify the experiment |

A conservative source census found 146 explicit external extension-port
registration sites in 25 files, before test modules and excluding host
forwarders/macros; seven additional body-phase macro invocations each emit
seven bindings. This is source fanout, not a count of compiler instantiations
or retained functions. Do not derive a percentage saving from it.

Existing profile/linker choices, source embedding gates and the corrected
native-development build stamp remain in force. The historical
[compile journal](../../../dev/journals/compile-time-and-disk-2026-08-07.md)
records that removing much of the then-current rollback generic surface did
not measurably improve `cargo check`. Generic spelling alone is not a cost
model. Its [full-build follow-up](../../../dev/journals/compile-cost-what-actually-drives-it-2026-08-08.md)
did find a large code-generation difference while type-check time changed
little. The lesson is to use an instrument that sees the proposed cost;
neither dated result is a baseline for the current code.

Current [room snapshots](../../../crates/ambition_platformer2d_runtime/src/rollback/room_snapshot.rs)
already put typed ECS/clone/codec access behind function tables and share the
save/restore orchestration. Current
[GGRS registration](../../../crates/ambition_platformer2d_rollback_ggrs/src/registration.rs)
still installs per-type snapshot/checksum/probe systems. Measure those emitted
families before a new backend change. Another erased layer around room rows
would repeat an existing cut; relocating generic registration may only move
the work. None of the packets below selects broad rollback or Serde erasure.

## CB1 — Put the game checker above its schema library

**Done (2026-11-22).** `game/ambition_content_check` now owns the
`ambition_content_check` binary and its executable test
(`the_shipped_pack.rs`, with the engine-only refusal control). It depends on
`ambition_content_cli` and `ambition_content_schemas`. The schema library
has no normal or dev dependency on the CLI and no binary target, and
`cargo tree -p ambition_content_schemas -e normal` names no
`ambition_content_cli` or `ambition_engine_schemas`. Repointed to
`-p ambition_content_check`: the package guard route, the editor build
command, the packaged-asset-guard doc and the validation recipe.
`AMBITION_CONTENT_BIN` and the binary name are unchanged. No compile-time or
size result is claimed. The Android adapter audit is still a separate
subtask.

**Retained boundary:** schema definitions, lowerings and the sole
`ambition_schemas()` list stay in
[the schema library](../../../game/ambition_content_schemas/src/lib.rs).
[The checker entry](../../../game/ambition_content_check/src/main.rs) and
[its executable integration test](../../../game/ambition_content_check/tests/the_shipped_pack.rs)
now live in the checker package. The test retains the engine-only refusal
control. Do not move the checker into the desktop-heavy app-tools package
or restore the schema library's reverse CLI dependency.

The completed move is `29720575`. The native game's prebuilt content
command remains intentional; the Android adapter below is a separate open
subtask. A dependency cut is not a measured compile-time or size saving.
Use an independent consumer's resolved graph and actual compiler work for
that claim.

### Preserve the native validator; scope Android separately

**Android audit done 2026-12-04.** The packaging entry is
`build_for_android.sh`. It runs `cargo ndk … rustc -p ambition_app --lib
--crate-type cdylib`, so Android ships the library and no binary. The
library's only Android entry, `android_main`, calls `run_visible()` and reads
no arguments. No other Android entry uses the command.

The adapter is now selected for desktop only. The manifest's `content_check`
facade feature and its `ambition_content_schemas` edge, the `app::content_check`
module, and the binary's dispatch are gated on
`not(any(target_arch = "wasm32", target_os = "android"))`. An Android build of
the binary target gets a `main` that runs the game.

`cargo tree --target aarch64-linux-android -p ambition_app -i
ambition_content_cli` printed the facade path before and prints nothing now.
For `x86_64-unknown-linux-gnu` it still prints the path, and
`ambition_game_bin --schema-identity` answers `schemas-4bf20346e3168d07`.
`ambition_content_schemas` still reaches Android through `ambition_content`:
it is the game's own schema set, which normal content preparation keeps.

Not done: no Android target is installed on this VM, so no Android build or
launch was run. No APK byte change is claimed.

The audit as written:

[The app manifest](../../../game/ambition_app/Cargo.toml) explicitly enables
facade `content_check` on non-wasm targets. The
[desktop main](../../../game/ambition_app/src/bin/ambition_game_bin.rs) calls
[the content dispatcher](../../../game/ambition_app/src/app/content_check.rs)
before starting the game. `content …` and `--schema-identity` let an author
validate with a prebuilt runtime. CB1 preserves this product behavior and does
not claim to remove CLI from the native authoring game.

After removing the reverse schema edge, audit Android as a separate subtask.
Its [shared-library entry](../../../game/ambition_app/src/lib.rs) calls
`run_visible()` directly, while the current `not(wasm32)` manifest/module
conditions still activate the desktop command adapter. Verify the packaging
entrypoints, then narrow that adapter's compilation/dependency selection to
the frontend that uses it. Keep normal content preparation and game schemas.
Accept the same Android launch and desktop content command, with the Android
CLI dependency path removed. Stop if another supported Android entry actually
uses the command. Dead stripping may already eliminate its executable text;
a dependency cut is not a claim about saved APK bytes.

## CB2 — Convert typed installation inputs before schedule registration

**Done (2026-11-22).** `install_request::<P, M>` now only builds the checked
`PortOffer`, the typed `RequestCodec` and `adapter.into_configs()`. The
non-generic `install_request_values` owns the offer and codec insertion,
the `last_request` chain, the `Lower`/`Retire` parent, the first retirement
adapter's `holds_phase` gate and the `LowerPort` ordering. Triggers (with
or without their own collector, after E3's shared fact collector) go through
`install_trigger_values`. Observations keep typed boxing and `encode_erased::<P>`
at the entrypoint and pass both to `install_observation_values`. The host
witnesses (installation-order lowering and phase isolation among them) pass,
51 of 51. No emitted-symbol count is claimed yet.

**Execution owner:** `ambition_extension_host`, inside its existing
`ExtensionAppExt` implementation. No new public registration protocol.

**Start:** [install_request](../../../crates/ambition_extension_host/src/lib.rs)
(`install_request<P, M>`, source lines 561–601) currently combines port-role
checking, codec selection, system conversion and schedule topology. Only the
first three require the caller's concrete types.
[RequestCodec::of](../../../crates/ambition_extension_host/src/exec.rs)
already returns ordinary function pointers. Bevy's converted
`ScheduleConfigs<ScheduleSystem>` is already used by
[clash_arbitration](../../../crates/ambition_projectile_combat/src/clash.rs).

Keep the typed `install_*::<P, M>` entrypoints. They create the checked
`PortOffer` and typed codec, call `into_configs()` once on the adapter, then
pass those values, `Phase` and `RequestStage` to a non-generic internal
installer. That installer owns metadata insertion and the existing schedule
relationships. Preserve `ensure_phase`; it is already non-generic.

Apply the same bounded conversion to trigger installation. For observations,
retain typed boxing/encoding at the entrypoint and pass the existing supplier
and encoding function to ordinary installation code. Do not introduce a
second runtime registry or add an indirect gameplay call: the systems already
enter Bevy through converted configurations, and the codec boundary exists.

**Delete:** port/system parameters from the request topology-installing body,
including the retirement gate closure, and the corresponding repeated trigger
and observation installation bodies. Keep the typed payload codecs: different
wire layouts are real work, not accidental specialization.

**Accept:** installation order still determines request-lowering order within
each phase/stage. Preserve `Lower` versus `Retire`, `LowerSubmitted`, the first
retirement adapter's `holds_phase` gate, distinct phase/system identities,
port-key/type rules and owner metadata. Reuse
[host witnesses](../../../crates/ambition_extension_host/src/tests.rs),
including `request_ports_are_lowered_in_the_order_they_were_installed` and the
two-phase isolation case. Inspect the same installation family in emitted
symbols/mono items and record a real consumer edit as well as a host edit.

`RequestStage::Retire` is request lowering, gated by submitted work. It is
not an effect-lifetime maintenance stage. Effects6a must withdraw retired
sources even on a tick with no request. Preserve this gate in CB2 and give
the effect owner its required lifecycle boundary in that separate packet.

**Stop/falsifier:** if the compiler already shares this work, report little or
no code-size benefit. Keep the refactor only if ownership remains simpler;
do not compensate with a more elaborate abstraction. No startup-speed claim
follows from fewer generic source bodies, and no blanket `inline(never)` rule
is selected to force a desired report.

## CB3 — Share domain lowering after the phase-specific drain

**First two customers done (2026-11-22).** `lower_projectile_spawns::<L>`
now only drains its port for `L::PHASE`, makes its own lazy writer state
after the empty check, and calls the non-generic `apply_projectile_spawns`.
That function validates, writes, applies and answers each submission in
order, using the wrapper's `SpawnState`. `lower_held_statuses::<L>` drains
and calls the non-generic `apply_held_statuses`, which stages per body in
submission order (a let-go then a hold in one drain keeps the hold), writes
each final set once, and retracts the clocks of released statuses. Phase
marker types, system wrappers and per-phase local state are unchanged. No
emitted-code measurement is claimed.

**Execution owner:** combat's projectile-emission and status adapters. Their
native systems and payloads stay in their current domains.

**Start:** [LowersIn](../../../crates/ambition_extension_host/src/exec.rs)
exists for a real reason: every phase needs a distinct adapter system and an
isolated drain. Registering one system repeatedly loses unambiguous ordering
by system type. Keep those marker types and system wrappers.

[lower_projectile_spawns](../../../crates/ambition_combat/src/projectile_spawn/extension.rs)
has five phase registrations. Its marker is used only in the drain; the body
then validates shape/identity, uses `ProjectileWriter` and publishes action
results through the same concrete types.
[lower_held_statuses](../../../crates/ambition_combat/src/extension/status.rs)
likewise selects its phase at the drain, then stages an ordered update per
body and retracts obsolete clocks. These are the first two customers.

For each operation, keep `lower_*::<L>` as the Bevy system boundary. Drain its
concrete port for `L::PHASE`, then pass the resulting
`Vec<Submitted<ConcreteValue>>` to a non-generic domain function with the
existing world/query/command access. `ExtensionOutbox::drain` already creates
this vector; this extraction needs no additional allocation, `Any` conversion
or per-request virtual dispatch.

For projectile emission, pass access to the wrapper's existing
`Local<Option<SpawnState>>`. Preserve its lazy initialization after the empty
check, its independent instance for each phase, and each `state.apply(world)`
boundary. A shared function body must not become shared mutable system state.
For status updates, preserve submission order and the final staged value per
body, including a let-go followed by a hold in the same drain.

**Delete:** validation, staging and publication loops from the generic
wrappers, leaving typed fetch/drain and the call. Keep one implementation per
domain operation, not one universal reducer for projectile/status requests.
Do not sweep every `LowersIn` function: some already delegate their substantive
work. [Body-query lowering](../../../crates/ambition_combat/src/extension/body_query.rs)
is a counterexample to a crude line count: its geometric selector is already
non-generic, and its result explicitly carries the phase.

**Accept:** preserve submission order, state scope versus execution scope,
occurrence/move-use identity, action admission and terminal results, deferred
command boundaries and phase isolation. Exercise requests in two phases with
the existing owner witnesses. Projectile refusal and queued-success results
must remain correlated with the same submission; status clock removal and
same-drain let-go/hold must retain their current outcomes. Coordinate with
effect-claim work without changing its semantics in this compiler packet.

**Stop/falsifier:** thin phase wrappers and distinct Bevy system types remain
intentionally. Inspect whether meaningful reducer work was emitted repeatedly
and is now shared. Release inlining can duplicate a non-generic body again;
evaluate actual codegen/runtime results instead of enforcing global no-inline
attributes. Stop if sharing requires another interpreter, cross-phase batching
or changed Local lifetime. Those are different behavioral changes.

## CB4 — Select command dependencies and the harness's actual services

**Base selection done, 2026-11-25.** The tools package has default-off
`sim` and `game` families. Offline `item_report` uses persistence directly.
`sim` supplies real gameplay without the renderer. `game` adds desktop,
rendering and capture requirements. Each bin declares its requirements and
supported launch sites name the family. Workspace lanes still select every
required target; feature omission must not silently remove its tests.

The cut removed accidental facade defaults, presentation-only provider
imports, and the renderer-backed LDtk spine from the simulation build. The
world's parsed LDtk index remains available without that spine. The app and
three demo providers keep their drawing adapters under `render`. Mechanical
sheet facts, admitted content, gameplay, and rollback remain the same inputs.

| Boundary | Commit and retained proof |
| --- | --- |
| Harness selects rollback and optional capture | `88288e67`; the independent [`harness_alone`](../../../fixtures/harness_alone/Cargo.toml) workspace steps a room and reads its observation |
| Tool families and launch sites | `3a517ae3`, `2dbe6f9e`; offline, simulation and capture commands keep their required features |
| Provider and LDtk renderer edges | `291dc2de`, `59731e4b`; the parsed world index remains, while rendering adapters are optional |
| App/demo and final simulation cut | `47509a18`, `0c81b8e0`; `sim` excludes `bevy_render`, `wgpu`, `bevy_ecs_ldtk` and Avian in its recorded normal graph |
| Behavior control | The recorded `headless 300 --start-room goblin_encounter --dump-trace` result matches between `sim` and `game`, except dump timestamps |

The existing guards are
[`test_harness_alone_has_no_renderer.py`](../../../scripts/tests/test_harness_alone_has_no_renderer.py)
and [`test_sim_tools_have_no_renderer.py`](../../../scripts/tests/test_sim_tools_have_no_renderer.py),
with the visible family as the renderer control. The independent harness
fixture supplies the behavior witness. Keep those checks at their current
scope; this receipt does not add a new policy suite.

The harness normal graph, its development graph, and the full Ambition
composition are different build subjects. The harness's independent fixture
proves the first without workspace feature union. CPU-side Bevy types can
remain without a GPU renderer. Do not infer release size or build time from
these absence results.

**Reported build work, 2026-11-25 (`676979ae`).** Command: `cargo build -p
ambition_app_tools --no-default-features --features F --bin headless -j 6`,
dev profile, incremental on, the repo's native linker, one empty target
directory per feature selection. The host was a shared 14-core VM with other
sessions running. There was one sample per arm.

| Work | `sim` | `game` |
| --- | --- | --- |
| Cold build | 455 s, 450 units | 859 s, 672 units |
| No-op rebuild | 0.9 s | 1.2 s |
| Private function edit in `ambition_app/src/headless.rs`, rebuild | 5.1 s | 8.6 s |
| `headless` binary with debug information | 295 MB | 396 MB |
| Target directory | 8.4 GB | 12.9 GB |

This is evidence for the measured command selections and one warm edit class.
The receipt has no repeated samples or run spread; its ratios have the same
limit. It does not measure a public signature edit, release executable text,
APK size, or the current head. The exported structured compile ledgers have
no new rows for this run. Retain this reported result without treating it as
a reproducible current baseline. A new cost claim needs the exact measured
HEAD, toolchain, host, selection and timing output under the measurement
contract below.

### CB4 follow-up — diagnostics retain the selected command family

**Observed at `c903d99e8c2e`, 2026-11-29.** The base `sim` cut holds, but
[the tools manifest](../../../game/ambition_app_tools/Cargo.toml) defines
`causal`, `profile` and `perf_probe` as selections of `game` plus their app
instrument. `game` also selects desktop development, card rendering, capture,
all facade capabilities, Smash, image and Avian. Therefore adding a cause
recorder to `sim` reselects the visible product's dependencies.

The existing
[`rl_random_walker`](../../../game/ambition_app_tools/src/bin/rl_random_walker.rs)
is a concrete customer: its `causal` code records movement causes while it
steps the simulation. `--features sim,causal --bin rl_random_walker` activates
`game` through the diagnostic feature even though the bin requires only
`sim`. The corresponding
[app features](../../../game/ambition_app/Cargo.toml) forward their instruments
without selecting rendering. This is a source-established dependency edge,
not a measured runtime or compile-time regression.

**Decision:** command selection owns the required services. Instrument
selection adds the instrument to those services. Keep `sim,causal` distinct
from `game,causal`, and keep `game,profile` available for visible profiling.
Use the existing features and explicit launch selections. Do not add a
package per instrument, another build system, or a second gameplay host.
Do not use weak forwarding in a way that silently drops a requested recorder
from an active consumer.

*Landed 2026-12-01.* The tools manifest's `causal`, `profile` and
`perf_probe` select `sim` and their app instrument. A visible command keeps
its own `game`: `run_game.sh` names it for `smash_match_profile`, its one
tools target, and the game binary's instruments are `ambition_app`'s own.
The `causal` build had been failing to compile, with or without `game`:
`trigger_moveset_moves` took three `causal`-only parameters past Bevy's
limit. Two now form one tuple, and the third (the tick) was the step's
`SimTick` the system already reads.
- **Feature graphs, resolved with `cargo tree -e normal`:** `sim,causal`,
  `sim,profile` and `sim,perf_probe` contain no `bevy_render`, `wgpu`,
  `winit`, `bevy_winit` or `avian2d`. `sim,causal` adds only
  `ambition_causal` to `sim`. The `game,profile` control contains all five.
- **Causal walker:** `cargo run -p ambition_app_tools --features sim,causal
  --bin rl_random_walker` ran 600 ticks and recorded 2401 causal facts over
  1200 control frames, with no unstamped tick.
- **Visible control:** `game,profile` was type-checked for
  `smash_match_profile` and not run; build time and size were not measured.

**Remaining (before 2026-12-01):** remove `game` as an implicit prerequisite of the simulation
instruments. Check actual launch sites and any instrument that needs a
visible adapter. Keep those requirements on that adapter or its explicit
command selection. Existing `causal`, `profile` and `perf_probe` cfg paths
must still be active when requested.

**Acceptance:** resolve one diagnostic simulation command's normal feature
graph independently and show that it retains renderer/capture absence. Run
the causal walker far enough to produce the expected causal output. Use a
visible profiling command as the control that still draws with its instrument.
Record later build time or size separately. Existing base-`sim` absence and
matching-trace receipts stay valid; this completion does not reopen the
provider or LDtk extraction.

### Retained command boundaries

The owner remains `ambition_app_tools`, its app selections and the existing
harness. A command that draws selects capture and rendering. A report does
not need those services merely because another bin in its package uses them.
`moveset_export` currently needs the composed roster and prepared art; a later
pure consumer must read the same admitted values, rather than reinterpret
source moves. That work belongs to capability linking.

Keep mechanically significant sheet/body facts available headlessly and
preserve atomic mechanical-generation admission. Keep the app's existing
main-game-bin separation from tool bins. Package movement without reduced
activation is not a dependency cut. Do not require every engine capability
to become optional before delivering a useful command boundary.

## Conditional experiment: the curved-search callback boundary

This remains a second-wave experiment within
[portal P4](portal-parts-similarity-and-chirality.md#p4--conservative-query-planning-and-proven-fast-cases),
not a new solver owner or a blanket collision-interface rewrite. Start only
with emitted-code evidence that the selected artifact duplicates substantial
curved-search work.

[World::first_material_contact](../../../crates/ambition_platformer2d_core/src/world.rs)
passes a domain predicate through
[against_rigid_where](../../../crates/ambition_platformer2d_core/src/frame/material_cast.rs)
into [curved::cast](../../../crates/ambition_platformer2d_core/src/frame/material_cast/curved.rs).
Keep the generic outer/static path initially. At the existing curved call,
borrow the local acceptance closure through one callback into a non-generic
search. No heap allocation is needed. Interval, witness, SAT and motion-bound
work remains concrete; the indirect call occurs at contact proposals.

Preserve the exact callback sequence and numerical operations. Rejection must
continue along the same recorded curve and may accept a later approach;
post-filtering the first geometric hit or collecting every contact changes the
operation. Retain initial-overlap rules, interval order and the work/precision
refusal budget. The existing
[rejected-then-later-contact witness](../../../crates/ambition_platformer2d_core/src/frame/material_cast/tests.rs)
is relevant. Leave `first_material_sweep_prefix<F: Copy>` unchanged: its retries
copy the predicate, whereas borrowing one mutable predicate across retries
could change captured-state behavior.

**Delete only if justified:** concrete predicate specialization of the curved
search body. Compare static, accepted curved, rejected-then-later curved and
refusal workloads, plus emitted code. Stop if current compilation already
shares the work or candidate-heavy runtime regresses enough to outweigh the
measured build/size result. This experiment does not change P4's geometry,
query preparation, eligibility selection or correctness obligations.

## Evidence and completion records

Use [compile_cost.py](../../../scripts/measure/compile_cost.py) and
[monomorphization_report.py](../../../scripts/measure/monomorphization_report.py).
Keep their existing target-bind/headroom workflow. No new checker or permanent
source-text gate is required. Record the exact target, package/bin, features,
profile, toolchain, linker, cache state and changed source for each comparison.

For CB1/CB4, show the resolved normal dependency/feature cut before attributing
time to it. For CB2/CB3, distinguish source sites, compiler mono items and
emitted function families; preserve intended typed wrappers. Pair codegen/link
results with cold, no-op and representative warm edits on the same subject.
Check time alone does not measure executable code generation or linking.

Separate executable text, readonly metadata/content, debug/compiler metadata,
retained target variants and appended packaged assets. Removing cache variants
does not prove less monomorphized code; removing a dependency can leave retained
binary bytes unchanged. The existing static-content gates and sprite metadata
compiler remain. The [prevalidated-artifact hold](prevalidated-content-artifacts.md)
remains explicit. No general cache, dynamic Serde tree or erased rollback model
is selected. Close a packet with its deleted path, preserved behavior and actual
cost evidence, including a zero or negative result where that is what occurred.
