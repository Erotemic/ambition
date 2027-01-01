# Project build, test iteration and distribution

**State:** OPEN. Packages for a game of your own follow the
[public entry point](public-entry-point.md#10-one-command-makes-a-build-for-a-friend-m-needs-4-and-9-for-a-project).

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
- An edit loop has three cost classes: load data, build a small module, rebuild the
  engine. [Extension evidence](extension-iteration-evidence.md) owns the method. A
  quick unnecessary host link is still the wrong path for a content edit.
- Report four results apart: services installed, packages compiled, code kept in
  the artifact, and bytes delivered.
- An executable command must not pull its runner into a schema library.
- A package has the same asset identities as development. Do not make a second
  application for one target.

## Open work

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

- one package command for each external game and project, in the
  [public entry point](public-entry-point.md#10-one-command-makes-a-build-for-a-friend-m-needs-4-and-9-for-a-project);
- the web, Android and headless profiles state their prerequisites and failures.

## Acceptance

- A new checkout follows one documented path and does not need an ignored local
  file.
- Each supported set compiles in a gate.
- Large suites have an invocation with a memory limit.
- One external project makes a release artifact with commands only.
