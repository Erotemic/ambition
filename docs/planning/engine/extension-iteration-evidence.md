# Extension iteration: measurements and decisions

**Scope:** the measurement program M0-M3 for fast iteration, the decisions it
made and the choices that measurements still decide. **Owner:**
[extension model](extension-model.md). This page is not a work queue. Git
history has the full measurement tables.

Identity, dependency separation, one domain owner and explicit visibility are
architecture decisions. No benchmark waives them. M0-M3 choose encoding,
caching, storage, batching and backend details. If a toolchain or a
representative machine is not available, record that and leave the performance
claim open.

## M0 - edit-to-observable-result method

Owner: B7 in [build and distribution](project-build-and-distribution.md). Use
the normal developer machine, the real host and the real profile. Record the
commit and dirty diff, toolchain, target, machine, features, profile, jobs,
linker, flags and cache state. Do not clean the shared target or change
profiles between a before and after pair.

Run these edit classes separately:

| Loop | Specimen | Required observation |
| --- | --- | --- |
| Move timing or damage | One scalar in a real moveset | Validator and load only; the changed value affects a controlled exchange |
| Character configuration | One authored character field | Only the responsible compiler runs |
| Procedural mechanic | One algorithm, then one new state field | Module or script load; no host linker |
| Presentation | A loose asset with no mechanical effect | Asset path only; simulation digest unchanged |
| Engine | A scoped runtime edit | Heavy lane, measured separately |
| Validation | Content, module and host tests | The correct lane; no implicit workspace suite |

For each specimen: warm the exact command, record an unchanged no-op, make a
small visible edit, wait for a host acknowledgment tied to the new generation
and for the changed behaviour. Undo the edit and repeat. Report all samples,
the median, the range and the competing machine load.

Rules for a valid row:

- The warm no-op must compile nothing. A no-op that is not warm invalidates
  each duration beside it (`dev/compile_telemetry_schema.md`).
- An unchanged executable hash does not prove that the linker did not run.
- `cargo check` omits code generation and linking.
- An acknowledged publication is not an observed behaviour change.
- A faster failure, or a load of the previous generation, is not a faster
  iteration.
- Rebuild the native shared-library arm before you read it. A stale `.so`
  gives false differences.

The output contract of an iteration recorder (I0):

```json
{
  "source_commit": "exact commit",
  "edit_class": "move-data",
  "manifest_and_feature_args": ["exact arguments"],
  "toolchain_target_profile": "recorded separately or embedded",
  "cache_state": "warm",
  "sample_index": 1,
  "changed_input_digest": "actual edited input",
  "artifact_digest": "actual emitted artifact",
  "admitted_generation_digest": "host acknowledgment",
  "compile_seconds": null,
  "module_or_builder_link_seconds": null,
  "host_link_invocations": null,
  "prepare_seconds": null,
  "activate_seconds": null,
  "first_observed_result_seconds": null,
  "peak_rss_bytes": null,
  "status": "unmeasured"
}
```

Null means unmeasured, not zero.

### What M0 showed

- A data source read from disk, a script and a WASM module change a running
  host in about a second or less. The same constant in game Rust costs a host
  relink and a restart.
- In the engine loop, the builds are almost all of the time. The targeted test
  and the first drawn frame are small.
- In a push, the validation lanes cost more than the build.
- An edit low in the crate graph costs about twice an edit in the actor kernel.
  Two hosts agree; this does not establish a law.

**Not measured:** the edit-to-run time of a change in a crate that many crates
depend on; the changed behaviour (not only the publication) for a live rules
edit; any loop in a browser or on a device.

## M1 - executable backend decision

The bake-off fixture (`fixtures/scripting_bakeoff`, outside the workspace) runs
one stream of sentry ticks through each backend and compares the output bytes:

```bash
cargo run --release --manifest-path fixtures/scripting_bakeoff/Cargo.toml
```

**Keep wasmi and Rhai as the loaded roads. Do not ship the native
shared-library arm.** A native library has no sandbox, no work limit and no
fresh-instance guarantee: a static survives a rewind. It has no float
determinism across platforms and cannot load in a browser. Its call costs about
the same as a linked call. The fixture's versioned entry table is the prototype
if a desktop development build needs it; the remaining work is generation
pinning before unload.

Rules that the wasmi measurements left:

- Each call starts from the file's starting image. This stops a guest static
  from carrying state across a rewind. The host reuses an instance and restores
  the image, but only if the file exports each mutable global. Do not restore
  only the stack and the heap.
- The engine compiles a module eagerly. Lazy translation charged fuel to the
  first call, so the fuel limit depended on process history.
- The image is taken after `amb_prepare` builds the module table. A call that
  grows memory drops the instance.
- Fuel figures from two lock files with different wasmi versions are not
  comparable.
- These did not help: a cheaper memory compare, fat LTO, size optimization, and
  a split of the entry frame. The input decode and the record load are the
  larger parts of a warm call.
- `IdlePolicy` resets records without a call. Use it before you optimize the
  call.

## Scripting language decision

**Rhai is the first source language** (asked by Jon, 2026-11-14; measured on
the same fixture). Reasons:

- it is pure Rust and builds for `wasm32-unknown-unknown`, the browser target;
- its arithmetic is the engine's `f32`, so its output equals the native module
  byte for byte;
- a script function cannot see a mutable global, so it cannot keep state that
  the host does not roll back;
- `Engine` and `AST` are `Send + Sync`.

Two rules for the adapter (`crates/ambition_extension_rhai`):

- Rhai compares floats with a tolerance by default. A small cooldown then fires
  one tick early. The adapter registers exact comparisons.
- Do not use the `unchecked` feature to get exact comparisons. It also removes
  the operation budget.

Luau has a better static analyzer and a faster VM. It does not build for
`wasm32-unknown-unknown`, its numbers are `f64`, and a chunk-level local is
hidden state that outlives a call. **What would change the decision:** a Luau
build that runs in the engine's browser target, or a decision to move the web
build to emscripten. A Luau binding must then run the chunk for each call or
refuse mutable chunk locals, and must build tables directly.

## M2 - state, snapshots and scaling

Run the actual GGRS save, restore and resimulation path with populated
extension state. Compare safe row storage, chunked typed storage and dynamic
Bevy columns only where supported. Compare full copies with chunk COW or deltas
only after the correct baseline exists. Keep canonical values and result traces
identical.

Fixtures include sparse and dense writes, variable-size graphs, entity churn,
reference remapping, several independent modules, active-region records plus
dormant persistent data, and repeated rollback over a long history window.
Record entity and record counts, live bytes, changed bytes per tick, retained
snapshot bytes, allocations, checksum, save and restore time, resimulation CPU
and generation-reset cost. Vary one population axis at a time until the
scaling curve is visible. An unchanged dormant ledger adds no all-ledger
traversal to a local active step; visit and allocation counts can prove the
work set when timing is noisy.

A safe full-copy store that costs too much does not reopen whether
authoritative state rewinds; it selects a storage optimization. Host-managed
schema state stays the default unless a concrete customer proves that another
complete-state model is necessary and affordable.

## M3 - end-to-end developer and target validation

Use a clean out-of-workspace consumer, a separate lockfile and a documented
target. Do not make game sources dependencies of the engine host to share
fixtures. Verify data and procedural edits with no host build or link, plus raw
Bevy plugin use in its heavy lane. Test local reload, refused replacement,
peer-generation mismatch and installed read-only packaging.

Prove target support with that target's actual runtime and loader. A native
host experiment does not establish browser integration, mobile JIT permission,
console support or parity between numeric backends. Report each unsupported
target.

## Choices that remain open

| Question | Cheapest resolving evidence | Default while open |
| --- | --- | --- |
| State physical layout | M2 over real GGRS snapshots | Schema-backed host storage, full copies |
| Complete VM image as state | One algorithm that host-managed state serves badly | Explicit host state; reset scratch |
| Artifact encoding and compression | Canonical round trip and an M0 load breakdown | Versioned canonical sections |
| Parallel procedural scheduling | Serial reference against independent batches | Stable serial execution |
| Public untrusted mods | Maintainer decision when downloadable mods ship | Trusted local code; no sandbox claim |
| Save and code migration across versions | Maintainer decision and an old-save fixture | Refuse an unsupported migration; keep the old save |
| State-preserving live reload | One owner's live-binding policy and a migration fixture | Rebuild the scenario; module records migrate by field tag; remote generations pinned |

The first four rows are experiments, not maintainer questions. The product rows
do not block trusted local authoring.

## Primary references

These concern narrow platform facts, not evidence that engine features work.
Pin and verify dependency versions in each executable prototype.

- [Bevy ECS ComponentDescriptor](https://docs.rs/bevy_ecs/0.19.1/bevy_ecs/component/struct.ComponentDescriptor.html):
  a component need not be a Rust type; dynamic layouts have explicit unsafe
  layout, drop and thread-safety requirements.
- [Rust Reference: type layout](https://doc.rust-lang.org/reference/type-layout.html):
  an outer representation does not stabilize nested Rust types, so a native
  module boundary uses explicit wire values, not Rust containers.
- [Wasmtime: deterministic execution](https://docs.wasmtime.dev/examples-deterministic-wasm-execution.html):
  deterministic imports, NaN and SIMD policy, growth and interruption need
  deliberate configuration.
- [Wasmtime: platform support](https://docs.wasmtime.dev/stability-platform-support.html):
  supported hosts and execution modes are runtime-specific.
- [Lua 5.4 reference](https://www.lua.org/manual/5.4/manual.html): environments,
  mutable values, coroutines and garbage collection are execution state that a
  binding must account for.
- [Rhai engine options](https://rhai.rs/book/engine/options.html): operation,
  depth and collection limits are configurable; a binding still supplies its own
  rollback contract.
