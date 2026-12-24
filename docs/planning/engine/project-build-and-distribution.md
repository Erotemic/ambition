# Project build, test iteration and distribution

**State:** OPEN. Work in the developer loop has measured pressure now. External
projects and release packages follow real customers.

**Current authority:** [iterating without a rebuild](../../recipes/iterating-without-a-rebuild.md),
[cheapest sufficient check](../../recipes/cheapest-sufficient-check.md),
[profiling](../../recipes/profiling.md), [web build](../../recipes/web-build.md),
[Android build](../../recipes/android-build.md),
[Steam Deck](../../recipes/steam-deck-deploy.md).
[Performance and iteration](performance-and-iteration.md) owns the crate and
feature cuts. The [library plan](asset-library-editor-and-delivery.md) owns bundles
and delivery.

## Rules to keep

- Change a development `opt-level` only with a measured rebuild gain and a measured
  runtime cost.
- Do not turn on optimized incremental builds again. They made wrong links. A
  correctness test on the real build path must come first.
- A feature set that works through the workspace union can fail alone. Compile each
  supported set. Do not try all sets.
- `ambition_demo_smash_app --features visible` alone is not supported.
  `build_demo_app` has no renderer. Use the workspace union or
  `build_windowed_demo_app`.
- A presentation system that reads a render resource runs only if that resource
  exists. A plugin that calls `init_asset` must first test for the resource.
- A test passes on a used machine because the machine has tool environments and
  instrument libraries. A new clone there is not a new machine. State which half
  you tested.
- A health check answers only for the parts that it lists.
- When a build or test fails in a strange way, check the volume of the target
  directory. `scripts/setup/target_bindmount.sh --status` names it.
- A missing NDK, GPU, display or browser target is a missing prerequisite. Do not
  report it as a source defect.
- A package has the same asset identities as development. Do not make a second
  application for one target.

## Open work

### B1 — development profile policy

Keep the small measured table of crates with a different `opt-level`. Measure again
before a change.

### B2 — test lanes and concurrency

Keep the tiers: narrow tests, integration for the changed behavior, the gate before
a push, and a memory limit for large test binaries.

### B3 — supported feature/product matrix

State the supported sets: headless and rendered, with and without rollback,
capability subsets, and platforms. Compile them on purpose. An executable command
must not pull its runner into a schema library.

### B4 — generated-content/bootstrap contract

- **Tool environment names collide.** `ambition_tool_venv_dir` uses only the
  directory name. Two checkouts with one name share a `scripts/` environment. Use
  the name and a path hash, as `target_bindmount.sh` does.
- **`.ipfs` sidecars.** Six ignored directories need a manual `ipfs get`. Give
  setup one command that restores them or states why it did not.

### B5 — platform prerequisites

A missing font shows as a read error in the typography test. Name the font
prerequisite and print the fetch command, as the web job does.

### B6 — packaging/distribution

`scripts/package/package_outlander.py` makes one external desktop artifact on Linux
and checks that it reads its own assets. Its exit code separates a missing
prerequisite, a failed build and a failed artifact. Open:

- a clean external project selects its capabilities and providers without wiring
  that is private to the workspace;
- the web, Android and headless profiles state their prerequisites and failures;
- a smaller first download for Mary-O on the web. The 20 MiB target is a proposal.
  Metadata and audio closure are the next parts
  ([baseline](../../../dev/benchmark-candidates/mary-o-web-startup.md)).

A graphical export dialog is not necessary.

### B7 - agent iteration budget

There are three cost classes: load data, build a small module, rebuild the engine.
[Extension evidence](extension-iteration-evidence.md) owns the measurements. Count
the real host links. A quick unnecessary host link is still the wrong path for a
content edit. Prove that an edit is active by its generation and its changed
behavior, not by a file time.

Report four separate results: services installed, packages compiled, code kept in
the artifact, and bytes delivered. One does not prove another. The dependency
closure of the facade has its own check
(`scripts/checks/check_facade_dependency_closure.py`).

## Acceptance

- A new checkout follows one documented path and does not need an ignored local
  file.
- Each supported set compiles in a gate.
- Large suites have an invocation with a memory limit.
- One external project makes a release artifact with commands only.

## Open design questions

- the layout and template of an external project;
- which generated files are stored and which are made or fetched;
- if the web is a first-class release target;
- version locks for third-party capabilities;
- asset transport for each target;
- the last split between Cargo features and runtime configuration.
