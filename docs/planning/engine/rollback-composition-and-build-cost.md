# Rollback composition and build cost: review

**State:** REVIEW TASK. Item 1 is done; items 2 to 4 are proposed. No queue row selects it yet.
**Direction:** Jon, 2026-12-26: is there an obvious way to improve build time, and
is rollback, which single player does not need, optional and composable?
**Evidence:** a read of the manifests and the host code, and the census of one
capture (`desktop-timeline-run-20261226T204901Z`, commit `9fe295167a`). No build was timed for
this page.
**Owners beside this page:** [performance and iteration](performance-and-iteration.md)
owns the measurement contract; [netcode](netcode.md) owns the rollback host.

## Questions

1. What does a rebuild wait for, and is the rollback crate a large part of it?
2. What does single player pay for rollback, at build time, at startup and in a frame?
3. Can the Ambition app be built without rollback, and is that worth its cost?

## What is known

### Rollback is optional in the engine

- `ambition_platformer2d_rollback_ggrs` is an optional dependency of the facade,
  behind its `rollback` feature.
- A game selects a `SimulationHost`: `RenderFrame`, `Fixed60Hz` or `Rollback`. The
  first two install no snapshot or session machinery.
- The selection is made while the plugins build. A process cannot change it
  later, for example when a peer joins.

### Rollback is not optional in the Ambition app

- `game/ambition_app/Cargo.toml` always selects the facade's `rollback` feature.
- `add_simulation_plugins` (`game/ambition_app/src/app/plugins.rs`) names
  `AmbitionRollbackPlugin` with no feature gate. Its use at run time does depend on
  the selected host.

### Single player uses the rollback driver and saves nothing

- The default local session is a sync test with a check distance of 0
  (`LocalSessionPolicy`). By the note in `first_run_witness.rs`, such a session saves
  nothing and compares nothing.
- Thus fewer save systems would not make a single-player frame cheaper. It is
  a build, startup and online question.

### The registrations are many

| Schedule | Systems in the capture |
| --- | --- |
| `SaveWorld` | 1600 |
| `GgrsSchedule` (the simulation) | 1241 |
| `LoadWorld` | 609 |

The world held 458 snapshot stores. These counts are older than `f6a5c9e910`, which
reduced the simulation's count.

### Build facts in the manifests

- `profiling`, `release` and `ship` builds are not incremental, because an incremental
  optimized build does not link (`.cargo/config.toml`). An edit to a low crate compiles each
  crate above it again, optimized.
- The rollback crate instantiates `bevy_ggrs` snapshot, restore and checksum code
  once for each type. The root `Cargo.toml` records 427 s for the crate after a one-line
  `ambition_combat` edit, in a build of 812 s (2026-12-08). The crate was then at
  opt-level 3 in the `dev` profile. It is at 0 there now, and an optimized profile still optimizes it.
- The facade depends on almost every engine crate, so a crate above it waits
  for all of them.
- The Bevy features are selected in each manifest. Two targets can select
  different sets and compile Bevy again.

## What is not known

- The critical path of a `profiling` build today, and the share of the rollback crate.
- How much of the app and of `ambition_content` names rollback items. Known users
  include the lifecycle commit, mechanical edits and the developer tools.
- Which behavior differs between the `Fixed60Hz` and the `Rollback` host in the
  full app: input latching, room lifecycle commits, world reloads.
- The memory peak of a build. On calculex (31 GB) a `profiling` build at `-j6`
  took down the VM that shares its memory, and one at `-j4` finished. No log
  that proves the cause was read.

## Work

### 1. Build only the simulation's schedule before the first frame

**Done 2026-12-26.** `build_simulation_schedules` builds `AdvanceWorld` and `GgrsSchedule`
at startup. The install of a session that saves (a peer session, or a sync test
with a check distance above 0) builds `SaveWorld` and `LoadWorld`. The startup time was
not measured again yet.

### 2. Time one build

Run `cargo build --timings` for `ambition_game_bin` in the `profiling` profile, twice: a full
build of the workspace crates, and a rebuild after an edit to one low crate
(`ambition_combat`). Use the profile script's command and features. Do not run it beside a
capture or a host build.

*Acceptance:* this page names the crates of the critical path and the share of
the rollback crate for each case.

### 3. Decide on per-type code

Only if item 2 shows that the rollback crate is on the critical path.

- Census the registrations by strategy: copy, clone, reflect, checksum.
- Try a type-erased store on a few plain types: one generic step for the type
  (the codec) and one ordinary function for the rest.
- Compare compile time, system count, and the time of a save and a load.

*Acceptance:* the desync and rollback coverage tests pass, and the measured gain
is recorded. Without a gain, close the item.

### 4. Decide on an app without rollback

Only if item 2 shows a gain that repays a second configuration.

- Give `ambition_app` a `rollback` feature that is on by default, and count what must be
  gated.
- Without it the app selects `Fixed60Hz`.

*Acceptance:* the app without the feature links neither the rollback crate nor
`bevy_ggrs`, and plays through a room change, a death and a world reload. If
the gates spread past the composition code, record that and stop.

## Recommendation

Do item 2 next. Keep rollback in the shipped game: one program then serves single
player and online play. Treat a build without it as a tool for art, level and
rendering work.

## Forbidden regressions

- No engine domain is composed with a rollback host without its rollback
  declarations. `EngineRollbackStateDeclared` guards this.
- No final performance number and no netcode result comes from a build without
  rollback. It is a different program.
- No change to the save, load or checksum bytes as a side effect of a build-time change.
- No vendored `bevy_ecs` to save compile time: the root `Cargo.toml` records that it
  made simulation tests slower.
