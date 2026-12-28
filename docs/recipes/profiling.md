# Profiling Ambition

Start with a specific performance question and a representative workload.
Do not start a profiling build just to satisfy a routine verification step.
Before and after comparisons should use the same gameplay scene, build mode,
and host conditions. A desktop trace cannot establish mobile performance.

For the common case, run `scripts/measure/profile_desktop.sh` only when the
profile is worth its build cost, then read the bundle `summary.md`. The table
below routes narrower questions to the appropriate instrument. The longer
sections are reference procedures; they are not a checklist for every change.

## Which instrument answers which question

The instruments answer different questions. Choose based on the suspected
bottleneck:

**Desktop entry point:** `./scripts/measure/profile_desktop.sh`, play, quit. It builds the
optimized `profiling` profile with tracing on, captures perf + Tracy + the
in-process workload censuses for the whole session, and writes one bundle whose
`summary.md` answers most of the table below at once. Reach past it only when
that summary points somewhere specific.

| Question | Instrument | Reads as |
|---|---|---|
| Anything, first pass | `scripts/measure/profile_desktop.sh` → `summary.md` | text, agent-readable |
| Which machine layer owns the CPU — game code, GPU driver, or a software rasterizer? | same bundle, "Where the native time went" | text, agent-readable |
| Where did startup time go? | `[startup]` phase logger (always on) | text, agent-readable |
| Which native function is hot, and during which part of my session? | same bundle, `timeline.md` + `perf_windows/` | text, agent-readable |
| Which *Bevy system* is hot? | same bundle, `tracy_summary.md` | text, agent-readable |
| Which system/span allocates, how often, how many bytes per frame? | `profile_desktop.sh --perf-probe` → `alloc_by_span.csv` (§1d) | CSV, agent-readable |
| Which code causes archetype churn (spawn, despawn, insert, remove)? | `profile_desktop.sh --perf-probe` → `churn_by_site.csv` (§1d) | CSV, agent-readable |
| Which code marks a component or resource changed every frame (wakes `Changed<T>` readers)? | `profile_desktop.sh --perf-probe` → `changes_by_site.csv` (§1d) | CSV, agent-readable |
| Phone: which thread is saturated, and what does it do? | `scripts/measure/profile_android.sh`, then `scripts/measure/symbolize_android_profile.py DIR` (thread table by id) and `--ours --thread TID` | text, agent-readable |
| Phone: which functions of ours cost the most, framework and allocator time under them included? | `symbolize_android_profile.py DIR --inclusive [--thread TID]` | text, agent-readable |
| Phone: how much CPU passes through one function? | `symbolize_android_profile.py DIR --under NAME` (repeatable) | text, agent-readable |
| Which *phase of the frame* owns the time — with no profiler, on any platform? | `[census] phases` → `schedule_phases.csv` | CSV, agent-readable |
| Did the profiler cost more than the game? | same bundle, "Observer effect" | text, agent-readable |
| Which *render pass* is hot, on CPU and GPU? | same bundle, `render_diagnostics.csv` | CSV, agent-readable |
| How many cameras/views/portal captures were live? | same bundle, `camera_views.csv` / `portal_activity.csv` | CSV, agent-readable |
| Is the world being drawn more than once per frame? | same bundle, `summary.md` “Cameras and views” → peak world-rendering cameras | text, agent-readable |
| What does a real Smash MATCH cost (not the character-select menu)? | `profile_desktop.sh --smash` on a GPU desktop | text, agent-readable |
| How big did the scene get? | same bundle, `runtime_census.csv` / `draw_census.csv` | CSV, agent-readable |
| Which frames stuttered, and when? | `[frame-spike]` / `[frame-census]` (always on) → `frame_spikes.csv` | text, agent-readable |
| Which textures decoded, how big, and when? | `[image]` / `[image-census]` (always on) → `image_decodes.csv` | text, agent-readable |
| Did a sprite get re-bound at a different size? | `[sprite-bind]` (always on) | text, agent-readable |
| Am I re-reading assets from disk every frame? | `profile_desktop.sh asset-run` | text, agent-readable |
| Is this CPU-bound, memory-bound, or stalled? | `profile_desktop.sh stat-run` | text, agent-readable |
| What can I measure on a VM with no GPU? | `profile_desktop.sh --headless` | text, agent-readable |
| Give me a flame graph picture | `cargo flamegraph` | SVG, browser |

Two properties matter more than they look:

**`perf` sees native symbols, not engine concepts.** It reports
`<ambition_render::foo>` and `libvulkan_lvp.so`. It cannot tell you "the
bloom pass costs 4ms" or "system `sync_camera` costs 0.3ms", because those
are Bevy-level concepts with no one-to-one symbol. Worse, when rendering
falls back to a CPU rasterizer, most cycles land in JIT-compiled shader code
that has no symbols at all and never will — `perf` can prove *that*
rasterization dominates and nothing about *what* is being rasterized.

**Tracy answers the Bevy-level questions.** Its GUI needs a human, but it
also ships two CLI tools that do not: `tracy-capture` records a trace from a
running game headlessly, and `tracy-csvexport` turns that trace into a table
of zone statistics — per-Bevy-system timings an agent can rank.

### Getting the tools

`./run_developer_setup.sh --profile` installs the whole profiling toolchain:
`perf` and `strace` (which `profile_desktop.sh` requires), `vulkaninfo`/`glxinfo`
(which its host-environment report reads), `cargo-flamegraph`, `hotspot`,
`heaptrack`, and Tracy built from source into `~/.local/bin` — plus the cargo
analysis tools (`llvm-cov`, `modules`, `sweep`, `mark-sweep`, `nextest`).

It is opt-in. A bare setup installs none of this, because `hotspot` pulls the
KDE Frameworks stack and every cargo tool above is a source build. Nothing here
is needed to run or test the game (`run_tests.py` falls back to plain
`cargo test` when nextest is absent). Pass `--profile` when you intend to
profile. `--full` is an alias of `--profile`.

The installer builds Tracy from source. It selects the version from the locked
`tracy-client-sys` dependency.
The collector and client must use the same protocol version. A mismatched
collector reports a protocol error and saves no trace. The headless
`capture`/`csvexport` tools need Git, a C++ toolchain, and CMake. The optional GUI
needs additional desktop libraries.

To install or repair only the Tracy CLI tools, run
`./scripts/setup/install_profiling_tools.sh`. It uses one build job by default.
Set `CMAKE_BUILD_PARALLEL_LEVEL` to select another job count.
The version check reads the executables selected by `PATH`.

Native x86-64 Linux builds use the pinned mold linker. Run
`./scripts/setup/native_linker.sh --install` once on each machine. The developer
setup also runs this step. The linker driver selects the installed binary by
its absolute path, so an older system mold cannot take precedence.

Both Rust and native constructors must run. mold 1.0.3 omitted Tracy's native
constructor table in an observed desktop build; mold 2.42.1 passes the native
constructor probe. After a linker configuration change, rebuild the profiling
binary. The first build can require a full rebuild of dependencies.

The desktop profiler uses Cargo's default build concurrency. `--jobs N` or
`CARGO_BUILD_JOBS` selects another count. There is no whole-profile RAM limit
by default. The Tracy collector has its own limit.

Use `--memory-limit-mib N` to request a whole-profile RAM limit on Linux with
a user systemd manager and cgroup v2. `0` disables it and is the default.
`auto` uses the smaller of half available RAM and a quarter of total RAM.
This optional scope includes builds, launched games, collectors, and reports;
an insufficient limit can kill compiler processes. A game attached by PID
remains outside it. If the user memory scope is unavailable, auto mode reports
that fact and retains the collector limit. An explicit nonzero scope limit
requires a working user manager. The scope does not reserve RAM for a VM or
change the VM's settings.

The Tracy game and live collector run in separate memory scopes after the
warm build. Their combined default budget is 75% of available RAM, capped at
37.5% of total RAM, measured after compilation. Two thirds goes to the game;
one third goes to the collector. A game OOM leaves the collector alive to
save its trace. These scopes do not limit compiler jobs or compiler RAM.
Use `--tracy-runtime-memory-mib N` to set another combined budget, or `0` to
disable these scopes. If the user memory manager is unavailable, the Tracy
launch is skipped; a paired command still runs the native pass.
`tracy-runtime-memory.txt` records the limits, scope names, and scope results.
`tracy-game-memory.csv` records the RAM of the game scope every 5 seconds.
The profiler sets `TRACY_SYMBOL_OFFLINE_RESOLVE=1`, so the Tracy client does not
load the debug information of the game. Set it to `0` to get named call stacks.

The collector's requested save threshold is 10% of system RAM by default;
`--tracy-memory-percent N` changes it. This is a percentage, not a MiB count.
The runtime budget can lower this threshold to leave space for saving the
trace. The actual threshold is recorded in `tracy-runtime-memory.txt`.
Each Tracy exporter runs in its own memory scope by default. Its RAM limit is
the smaller of half available RAM and a quarter of total RAM, measured when
that exporter starts. The exporter reloads the trace, so the collector's limit
does not bound export memory. These scopes exclude the compiler and game.
They do not reserve RAM against growth in other processes. Avoid concurrent
large exports and full integration-test runs on a small VM.
Use `--tracy-export-memory-mib N` to select another exporter limit, or `0` to
disable it. If a user memory scope is unavailable, export is skipped and the
raw trace is retained. `tracy-export-*-memory.txt` records limits and exit status.
An early stop can leave a partial trace. Read the collector log and session
span before comparing it with a complete run. `memory-*.txt` records host
available RAM and cgroup memory events at build, capture, and report boundaries.
A scope OOM can terminate the profiling attempt. The outer host and VM are
outside that OOM group.

Two layers of in-process instrumentation are wired in:

1. **Lightweight startup phase logger** (always on, zero deps).
2. **Bevy + Tracy per-system profiling** (gated behind `--features profile`).

Use #1 to answer "where did startup go" without any tooling. Use #2
when a regression slips in or a frame spends time in places #1 can't
see.

## 00. "The game feels slow": check the machine before you profile

This is the most common wrong turn. On a quiet host a 2-fighter Smash match runs
well inside the 16.67 ms 60 Hz budget. Other load on the same machine inflates
the frame-time tail many times more than the median. The tail is dominated by
contention, not by the engine.

Before you open a profiler:

```bash
uptime            # load average: is anything else on this box?
# and in-game: UserSettings::video::show_fps turns on the existing FPS overlay
```

A slow-feeling session with a compile, a test suite, or another agent running is
a slow MACHINE, not a slow game. Rule out load first.

## 0a. What a healthy census run looks like

`AMBITION_PROFILE_CENSUS=1 target/debug/smash_match_profile --ticks 400` emits
these row kinds:

```
assets camera churn conditions config draws ecs frame ggrs_driver membership
owners owners_in phases phases_cpu phases_trust populations portal
render_pass_summary render_targets rooms schedules sim_phases views
visual_quality
```

`render_handover.csv`: for each frame, `wait` (the main thread is done and waits for the render
thread), `handover` (sync and extract) and `render` (the render thread's frame).
While `wait` is more than zero, the render thread sets the frame rate.

The tick count matters: a surface sampled at 1 Hz needs the run to last. The
source can emit more kinds than one run shows. `render_pass` and
`phases_warning` need a render backend, so a headless run does not produce them.
A missing row is a degraded run only if this kind of run should produce it.
`docs/planning/engine/inspection-diagnostics-and-workbench.md` carries the full
list.

Four qualifiers must read correctly before you believe anything:

| token | healthy value here | what a wrong value means |
|---|---|---|
| `phases_trust` / `phases_warning` | **`phases_trust`** on a windowless run | `phases_warning` ⇒ a render backend exists and PHASE SPLITS ARE INVALID |
| `measured_window_live_cast=` | **100%** at `--ticks 3000` | below 95% ⇒ the run outlived the match; means are dragged down and rates diluted |
| `live=` beside `entities=` and `resources=` | tracks real population (~1300 in a match) | `entities=` alone is allocated slots and lands on powers of two; read `live`. In Bevy 0.19 a resource is also an entity, so `resources=` is split out and `live=` excludes it |
| `ROSTER MISMATCH` / `POPULATION CHANGED` | **absent** | present ⇒ the roster is not what you asked for, or the cast changed mid-measurement; arms are not comparable |

⛔ `unavailable=<reason>` on any row means that instrument could not answer —
which is deliberate: **every census here prints a reason rather than a plausible
zero**, because a zero from an instrument that never reports that category is not
a measurement.

## 0b. Reading an asset hitch from a bundle

"A frame spiked" and "an asset arrived" are usually the same event. The bundle
shows this without Tracy. Look at these in order:

| file / row | the question it answers |
|---|---|
| `frame_spikes.csv` | WHEN, and how bad. ⚠ read COUNT and MAGNITUDE together — spreading work makes more frames cross a fixed threshold while shrinking the tail, so a count alone can report an improvement as a 2.75x regression |
| `image_arrivals.csv` | **how many images landed in one census window.** Each one is extracted into the render world exactly once, and that extract is what costs the frame — so the busiest window is what a spike is made of |
| `image_decodes.csv` | WHICH asset, with its path and a `during_gameplay` flag |
| `world_events.csv` | what the player was doing — `room-loaded`, `session-start` — with a game clock |

`during_gameplay` alone fires on almost every decode, because gameplay is
almost always live. `summary.md` classifies by PHASE instead, against
`world_events.csv`:

- **before the first `room-loaded`** — boot. Not a hitch.
- **within ~3s of one** — a room still arriving. Expected.
- **later than that** — SETTLED PLAY. **This is the violation.**

The 3 s window is a measured plateau (1 s to 5 s give the same split). Check it
if the answer looks marginal.

⭐ `[census] assets` also carries `hud_image_hits=` / `hud_image_loads=`: **loads
climbing while hits stays flat** means a screen is being reopened and re-decoding
what it already had. `unavailable` there means no declared HUD in this
composition — not zero.

⛔ **Never quote a timing from a Tracy-on run.** Tracy costs a large and variable
share of cycles. Use Tracy for ATTRIBUTION (which zone, what share). Take frame
numbers from a run without it.

## 0. Measure the noise floor first

Do this before you measure anything you intend to act on. Do not assume a noise
floor; an assumed floor once dismissed real work by an order of magnitude.

```bash
cargo build -q -p ambition_app_tools --features game --bin smash_match_profile
for i in 1 2 3 4 5; do
  AMBITION_PROFILE_CENSUS=1 AMBITION_PROFILE_CENSUS_HZ=2 \
    target/debug/smash_match_profile --ticks 2000 2>&1 \
    | grep '\[census\] frame' | tail -1 | grep -oE 'mean=[0-9.]+'
done
```

Run five back-to-back runs of the same binary, and run more than one block.
Typical spread is 4–7%, but single runs can land ~20% above the median.

- Use the MEDIAN of at least 5 reps. Budget ~7% as the smallest defensible
  single-arm win.
- **The block mean drifts** by about as much as most effects worth finding. Do
  not compare an arm measured in one block with an arm measured in another.
  INTERLEAVE them (A, B, A, B).
- A DELTA amplifies relative error. An absolute measurement needs one careful
  run; a delta needs at least three reps per arm.
- The floor is a property of the HOST. Re-measure it on yours.

## 1. Startup phase logger

The `StartupProfiler` resource records `Instant` snapshots at named
phase boundaries during the `Startup` schedule. The
`report_startup_phases` system runs once on the first `PostStartup`
tick and prints the per-phase deltas + total to stderr:

```text
[startup] → after_load_data_handle: +0.4ms
[startup] → after_simulation_setup_slot: +312.7ms
[startup] total before first frame: 412.5ms
```

The example numbers are illustrative. In `ambition_app` the
`after_simulation_setup_slot` interval brackets `SimulationSetupSet`, which the
demo fixtures fill and this composition does not.

Phase marks are inserted between Startup-chained systems with
`profiling::phase_mark("name")`. The defaults bracket the data-handle load and
the simulation setup slot
([`game/ambition_app/src/app/sim_resources.rs`](../../game/ambition_app/src/app/sim_resources.rs)),
and host presentation setup (`before_setup_presentation` /
`after_setup_presentation`), audio init and the map-menu spawn
([`game/ambition_app/src/app/plugins.rs`](../../game/ambition_app/src/app/plugins.rs)).

Add more by chaining `phase_mark(...)` between Startup systems:

```rust
.add_systems(Startup, (
    profiling::phase_mark("startup_begin"),
    load_thing,
    profiling::phase_mark("after_load_thing"),
    setup_thing,
    profiling::phase_mark("after_setup_thing"),
).chain())
```

Code lives in
[crates/ambition_dev_tools/src/profiling.rs](../../crates/ambition_dev_tools/src/profiling.rs)
(the app reaches it as `ambition_platformer2d::dev_tools::profiling`).

## 1b. Steady-state censuses

The startup logger above stops at the first frame. These four cover what
happens after it, on stderr, so `profile_desktop.sh` stamps them into the
timeline chunk they occurred in:

```text
[frame-spike]    0.512s   184.3ms
[frame-census]   5.000s-10.000s frames=300 p50=16.7ms p95=18.1ms p99=24.0ms max=41.2ms
[image]          0.412s 4150x4046   16.8MP sprites/gnu_ton_boss/gnu_ton_boss_spritesheet.png
[image-census]   1.000s +38 images (+212.4MP) | total 38 images, 212.4MP, 849.6MB resident
[sprite-bind] worn character 'player' collision=30x48 render=64x64 (seed: default body constant)
```

Why each exists:

- **`[frame-spike]`** gives a stutter a *timestamp*, which is what lets you
  line it up against a perf chunk. Frames slower than 33.4ms, capped at 60
  lines so a bad run cannot make logging the slow thing.
- **`[frame-census]`** answers "is it smooth now" from a log rather than from
  a number on screen, which the FPS overlay cannot do for an agent.
- **`[image]` / `[image-census]`** name the *asset*. A native profile can
  prove you are inside `png::filter::paeth::unfilter` and can never say which
  sheet that was — this is the instrument for "are we loading everything at
  startup instead of scoping it to the room".
- **`[sprite-bind]`** records every character-sprite bind with its collision
  and render size. Two lines with different sizes are a visible mid-launch
  resize, and the `seed:` field says which of the two bind sites produced it.

Code: [`ambition_dev_tools::profiling`](../../crates/ambition_dev_tools/src/profiling.rs)
and [`ambition_render::asset_census`](../../crates/ambition_render/src/asset_census.rs).

## 1c. Profiling-only workload censuses

The four above are always on and cheap. A second set answers the question a
native profile structurally cannot — *what did Ambition ask Bevy to do* — and
runs only when `AMBITION_PROFILE_CENSUS` is set, which
`scripts/measure/profile_desktop.sh` does for you:

```text
[census] frame          t=12.000 frames=60 mean=16.71 p50=16.70 p95=18.20 p99=24.00 min=15.90 max=41.20
[census] resources      t=12.000 total=1478 by_payload: ambition_combat=92 ambition_platformer2d_actor=90 ... generic: GgrsSnapshots=330 Messages=291 ...
[census] ecs            t=12.000 entities=8123 live=1312 resources=407 archetypes=1975 resource_archetypes=1478 scene_archetypes=113 empty_archetypes=384 components=1904 bodies=7 players=1
[census] schedules      t=12.000 schedules=14 systems=1183 Update=822 PostUpdate=15 PreUpdate=9 StateTransition=8 First=4
[census] views          t=12.000 cameras=5 active=5 world_rendering=3 offscreen=2 local_views=1
[census] camera         t=12.000 entity=64v1 role=main_gameplay active=true target=primary_window size=1920x1080 viewport=full order=0 layers=0 presents_view= name="Main Camera"
[census] draws          t=12.000 sprites=2140 sprites_visible=311 text2d=18 per_view_projections=0
[census] render_targets t=12.000 image_targets=2 cpu_bytes=0 largest_dim=512 images_resident=214
[census] portal         t=12.000 rigs=2 active=2 max_active_captures=2
[census] render_pass    t=12.000 path=render/main_opaque_pass_2d/elapsed_cpu value=1.204000 avg=1.180000 suffix=ms
[census] assets         t=12.000 decoded_images=214 decoded_megapixels=612.4 decoded_bytes=2449600000 images_resident=214
[census] phases         t=12.000 frames=60 outside=6.50 first=0.04 pre=0.31 state=0.09 fixed=0.88 update=8.10 post=1.20 last=0.40
```

**`[census] ecs` splits the archetypes.** Since Bevy 0.19 each resource type
is an entity with an archetype of its own, so `archetypes` is mostly
`resource_archetypes` (about 1,480 in every game, 2026-10-14) and says little
about the scene. `scene_archetypes` is the archetypes that hold scene entities
now (74-113), and `empty_archetypes` the ones scene entities have left. Every
query state matches all of `archetypes` once when it is made, so the cost of
the count is paid by query states that are made again and again (a
`world.query` in a system that runs each frame), not by play.

**`[census] render_ecs` is the same split for the render world**, which has its
own archetypes, systems and query states (Mary-O, 2026-10-14: 571, flat in
play).

**Who makes Bevy match query states, with no phone**:
`scripts/measure/attribute_archetype_matching.py` reads a desktop `perf` profile with
DWARF stacks and names the frame that called the matching (its docstring has
the recording recipe; `perf` needs `sudo` here). Mary-O, 2026-10-14, on a VM
whose GPU is software: archetype matching was 1.5% of all samples, about 11%
of the game's own CPU, while neither world made an archetype. About 85% of it
was the per-run check each system makes (the executors' frames: it grows with
the systems run each frame, not with the archetypes), and the rest query
states made fresh each frame, the largest of them the `virtual_joystick`
systems (`World::query` on each run).

**`[census] resources` says who made the resources**: each resource type by the
crate it was made for (a generic resource such as `Messages<T>` or
`GgrsSnapshots<T>` counts for the crate of `T`), and the generic wrappers.
Set `AMBITION_RESOURCE_LIST=PATH` as well to write every resource type name to
`PATH`. Measured in Mary-O (2026-10-14): 1,478 resource types; 991 made for
Ambition types (223 `GgrsSnapshots`, one per rollback registration; 157
`Messages`; 465 plain resources) and 487 Bevy's and third parties' own.

**`[census] systems_ran` says which registered systems ran in one frame**, by
schedule and by crate (`ran/registered`), from each system's last-run tick: no
trace build. Set `AMBITION_SYSTEM_LIST=PATH` to write every system, and compare
games with `scripts/measure/system_census_table.py` (a standalone demo needs
`--features bevy/debug` for system names). The rules for which systems must run are
in `docs/concepts/execution-cost.md`.

Set `AMBITION_BUSY_RESOURCE_LIST=PATH` to write how often each resource changed
(`<changed> <frames> <name>`). A resource that changes each frame although its
value does not makes each `is_changed` reader do its work again: write it with
`set_if_neq`, or compare first.

**`[census] phases` is the one frame breakdown that needs no profiler.** Tracy
answers it too, but Tracy is a desktop build whose symbol worker can cost more
than the game (see "Observer effect" in any bundle), and it does not exist on
web, Android, or a Steam Deck in someone else's hands. Six `Instant::now()`
calls per frame put "which phase owns the frame" in reach of any build that can
write to stderr, and `profile_desktop.sh` turns the rows into
`schedule_phases.csv`.

Values are **milliseconds per frame**, averaged over the window, not totals —
a total moves with the frame rate it is trying to explain. `outside` is
everything between the end of `Last` and the next `First`: present/vsync wait
in a windowed run, the runner loop when headless. Attribution is by
TRANSITION — one system at the head of each phase closes the previous one — so
a schedule with no mark of its own is charged to the phase before it. That
makes the row a breakdown of the FRAME, and the parts sum to the frame time.

`[census] schedules` names the POPULATION behind each of those times, biggest
first. Read the two together: a phase that is expensive with eight systems in
it is a different bug from one that is expensive with eight hundred. In the
measured sandbox, `Update` holds 822 of 886 systems while `StateTransition`
holds 8 and still costs ~0.15ms — so the first is a population problem and the
second is a per-system-overhead problem, and they want different fixes.

The marks are not registered at all when `AMBITION_PROFILE_CENSUS` is unset:
eight systems in seven schedules would otherwise join the population they
exist to measure.

Every row in a frame carries the same `t=` because one clock decides which
frame is a sample frame — that is what makes a camera count and a render-pass
time from the same instant joinable. Cadence is 1 Hz
(`AMBITION_PROFILE_CENSUS_HZ`); no census iterates a per-entity population on a
frame that is not a sample frame, and with the variable unset each is a single
bool test.

Cost: measured as retired instructions over a fixed tick count, the census adds
no overhead above run-to-run spread. The one term that grows with the scene is
the sprite pass in `report_draw_census`: one iteration over the sprite population
per SAMPLE (1 Hz), not per frame.

Camera roles come from the markers the spawner already set (`MainCamera`,
`FrontHudCamera`, `PortalViewRig`, `PresentsView`, an image render target), not
from inference — a camera nobody marked reports `role=other` and its `Name`,
which is the honest answer.

Code: [`ambition_dev_tools::runtime_census`](../../crates/ambition_dev_tools/src/runtime_census.rs)
(sim side, runs headless) and
[`ambition_render::runtime_census`](../../crates/ambition_render/src/runtime_census.rs)
(cameras, targets, portals, render passes).

## 1d. Allocations and archetype churn: `perf_probe`

Tracy tells you how long a system takes. Two framework costs come from how our
code uses Bevy, and a time profile cannot attribute them: allocations
(`mimalloc` / `alloc` frames in a phone profile) and archetype moves
(`bevy_ecs` frames). The `perf_probe` cargo feature counts both and gives each
count an owner:

- **Allocations per span.** A wrapping global allocator counts each
  allocation into the innermost `tracing` span that is entered on its thread.
  Bevy's `trace` feature puts each system in a span, so each system gets a
  row. `(perf_probe)` is the probe's own work; `(no span)` is work outside
  every span (asset and render threads, the runner).
- **Churn per source line.** Observers count each spawn, despawn, component
  insert and component remove, keyed by the component set and the caller
  (`track_location`). Each one is an archetype move.
- **Changes per source line.** Once a frame, each component value (resources
  too) that was changed and not added, keyed by the component and the caller
  of its last change. A `&mut` access that writes nothing still counts, and it
  wakes each `Changed<T>` filter and `resource_changed` condition that reads
  it. A row near the population of its component every frame is a per-frame
  value or such a write; the site tells which.

```bash
./scripts/measure/profile_desktop.sh --perf-probe --headless          # the shared host
AMBITION_PROFILE_CENSUS=1 AMBITION_PERF_PROBE_DIR=/tmp/probe \
  cargo run --profile profiling -p ambition_demo_mary_o_app \
  --features capture,perf_probe --bin capture_mary_o -- /tmp/probe/shot.png --warmup 600
```

Each census sample prints two rows for the last window, and, when
`AMBITION_PERF_PROBE_DIR` is set, writes the ranked whole-run tables there:

```text
[census] alloc t=12.000 frames=60 allocs_per_frame=2410.3 bytes_per_frame=301122 labels=3110 counted=yes top="bevy_render::view::check_visibility 210.0/f 18000B/f | ..."
[census] churn t=12.000 frames=60 spawn_per_frame=4.00 insert_per_frame=12.00 remove_per_frame=12.00 despawn_per_frame=4.00 top="insert Hitstop @ crates/x/src/y.rs:88 1.00/f | ..."
```

| file | columns |
|---|---|
| `alloc_by_span.csv` | `span, calls, allocs, bytes, allocs_per_frame, bytes_per_frame, allocs_per_call, frames` |
| `time_by_span.csv` | `span, calls, us_per_frame, us_per_call, frames`: wall time in each span, nested spans included (a schedule's row holds its systems' rows). It ranks the systems without Tracy, also on a machine where `perf` is not allowed. The probe slows each allocation and each span, so read ranks and ratios, not microseconds. |
| `churn_by_site.csv` | `event, components, site, count, per_frame, frames` |
| `changes_by_site.csv` | `component, site, count, per_frame, frames` |

For a fixed-step system read `allocs_per_call`: a slow frame runs more fixed
steps, so the per-frame count of a sim system follows the frame rate. Set
`AMBITION_PERF_PROBE_SKIP_FRAMES=N` to start the CSV totals after frame N
and leave out loading. `counted=no` means the binary has no counting
allocator (see below). Read counts only: the probe adds cost to each
allocation and each archetype move, so a `perf_probe` build has no valid frame
times.

**A churn site names the first frame without `#[track_caller]`.** A spawn
inside a helper (`spawn_session_scoped`, `with_children`) shows the helper's
line. Put `#[track_caller]` on the helper to see its caller instead. Bevy's own
`with_children` shows `related_methods.rs`; read the components column to find
the owner.

**Attribute work inside a system.** Put a span around it. The span gets its
own row, and its allocations leave the row of the system:

```rust
let _span = bevy::log::info_span!("rebuild_nav_graph").entered();
```

The row is `<crate>: rebuild_nav_graph`. The same span shows in Tracy. A span
that is entered each frame costs about as much as a Tracy zone; remove it when
the question is answered.

**Feed a new binary.** A binary needs two lines, both under
`#[cfg(feature = "perf_probe")]`: a `CountingAlloc` global allocator around
its usual allocator (see `game/ambition_app/src/lib.rs`), and
`perf_probe::log_layer` as the `custom_layer` of its `LogPlugin` (see
`install_windowed_foundation`). `ambition_app`, `capture_scene`, and the Mary-O
and Sanic shells have both.

**Remove the probe.** Delete `crates/ambition_dev_tools/src/perf_probe/`, then
every line that names `perf_probe` (`rg perf_probe`): the feature lines in the
manifests, the allocator declarations, the `custom_layer` lines, and the
`--perf-probe` option. A build without the feature already compiles none of it.

## 2a. cargo flamegraph (no-GUI flame graph SVG)

For a "give me a flame graph as a file" workflow that doesn't need
the Tracy GUI installed, use [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph).
It wraps Linux `perf` and writes an interactive SVG you open in a
browser.

### One-time setup

```bash
cargo install flamegraph
# Linux: perf needs kernel.perf_event_paranoid <= 2 (or sudo)
sudo sysctl kernel.perf_event_paranoid=1
# Optional, restart-persistent: echo "kernel.perf_event_paranoid=1" | sudo tee /etc/sysctl.d/local-perf.conf
```

Use the workspace `profiling` cargo profile (release optimization with debug
info, not stripped). Cargo reads profiles only from the workspace root
`Cargo.toml`.

### Capture a startup flame graph

```bash
# Build first so capture only times the run, not compilation.
cargo build --profile profiling -p ambition_app --bin ambition_game_bin

# Do not set BEVY_ASSET_ROOT. The game then finds the content crate's assets
# itself. With the variable set, it looks for worlds in that root's `assets/`.
cargo flamegraph -p ambition_app --bin ambition_game_bin \
    --profile profiling \
    --output flamegraph_startup.svg \
    -- --start-room=central_hub_complex
# Close the game window after a few seconds to stop sampling.
```

Open `flamegraph_startup.svg` in a browser. Width = CPU time spent
in that frame; click to zoom. Search box (top right) jumps to a
function name.

### Capture a single problem area

For per-frame regressions during play, run the game under `cargo flamegraph`
and keep playing for ~30 seconds. For a narrower window, prefer
`scripts/measure/profile_desktop.sh`, whose `timeline.md` slices perf by time.

## 2b. Bevy + Tracy per-system profiling

Bevy ships with built-in tracing instrumentation. Enabling
`--features profile` flips on `bevy/trace` and `bevy/trace_tracy`,
which streams per-system spans to a [Tracy](https://github.com/wolfpld/tracy)
GUI listener.

### Build + run

```bash
cargo run -p ambition_app --bin ambition_game_bin --features profile
```

The binary can collect zones before a collector connects. Start the collector
before the game so it can drain those events.

### Collect a profile

Use `scripts/measure/profile_desktop.sh`. It starts `tracy-capture` before the game and
finalizes the trace when the game exits, then exports
`tracy_zones.csv` + `tracy_summary.md` — a ranked table of zones by total time,
count, mean, and max. No GUI, no connect button, no timing on your part.

Zone instances stream directly into the window reducer. The bundle retains
`tracy_zone_windows.csv`; it does not write the large per-instance CSV. To
rebuild window totals from a saved trace, run this from the repository root:

```bash
tracy-csvexport --unwrap DIR/tracy.trace | python3 scripts/lib/tracy_zone_report.py DIR 1 --instances-stdin
```

The GUI is still there if you want it: open `tracy.trace` from the **local
capture directory** in `tracy-profiler`. The default uploadable `.tar.gz`
omits this potentially very large file and `perf.data`, while keeping the
Tracy zone summaries, frame census, and symbolized CPU reports. Use
`--include-raw-data` if you deliberately need both raw captures in the archive.
Note that a live GUI capture must be connected before the
game starts to see T=0, which is exactly the coordination the script removes.

### What's captured

- Every Bevy system's per-tick CPU time, automatically.
- Custom `info_span!("...")` blocks added in code.
- Per-render-pass CPU time, and GPU time where the adapter supports timestamp
  queries: `bevy/trace_tracy` turns on `bevy_render/tracing-tracy`, which makes
  `RenderPlugin` install `RenderDiagnosticsPlugin` itself. Without that feature
  the presentation census installs the same plugin when
  `AMBITION_PROFILE_CENSUS` is set, so `--no-tracy` runs still get per-pass
  rows in `render_diagnostics.csv`.

### What's NOT captured

- Anything in non-Bevy threads unless instrumented manually with
  `tracing` macros.
- Allocations. Use `--features perf_probe` (§1d) for counts per system, or
  `heaptrack` / Android heapprofd (§2c) for call stacks.

### Cost

Tracy adds ~5-10% CPU overhead and grows the binary by ~3 MB. Both
are negligible during dev. Default builds drop the dep entirely
since `profile` is opt-in.

### The one-command workflow

```bash
./scripts/measure/profile_desktop.sh
```

Play normally, reproduce the slowdown, quit the game normally. There is no
Tracy window to open, no capture button, and no moment you have to hit. The
script prints one output directory; read the `summary.md` in it.

What it does, in order:

1. asks `run_game.sh --print-plan` which executable this invocation resolves
   to — it never guesses a path;
2. builds it with the optimized `profiling` cargo profile and
   `--features profile`;
3. checks that the build succeeded and resolves a directly executable binary;
4. starts `tracy-capture` (headless, no GUI) when available, then captures
   the **built binary directly** under `perf record`, with censuses at 1 Hz;
   no `cargo run` or second compilation can enter the measured process tree;
5. stamps every line the game logs with seconds since launch;
6. when the game exits — normally, by Ctrl-C, or by crashing — finalizes the
   Tracy trace, slices the perf capture into time windows, turns the census log
   into CSVs, writes `summary.md`, and tars the directory.

Every optional profiler is optional. A missing `perf`, a missing Tracy, an
adapter with no timestamp queries, a missing `strace` — each costs its own
artifact, records why, and the rest of the run is still collected.

### Profiling a real Smash MATCH (the GPU machine)

```bash
./scripts/measure/profile_desktop.sh --smash
```

For an unattended four-CPU match, **one command** builds the game, measures
90 seconds of live gameplay, writes agent-readable reports, ingests the local
history ledger, and packages a `.tar.gz` for sharing:

```bash
scripts/measure/profile_desktop.sh \
    --smash --smash-fighters 4 --smash-seconds 90 \
    --name smash-4cpu-baseline
```

All four seats use `duelist_l3` CPU brains. The summary reports whether the
round became live, whether it finished its time budget, and whether VSync or
a frame cap limited the visible FPS. A failed build produces a diagnostic
archive without starting a capture.

**Timed windowed Smash uses two automatic passes in the same command.** The
first builds without Tracy, runs the real all-CPU match under native `perf`,
and produces the primary frame census and CPU hotspot reports. The second
rebuilds with `--features profile`, runs the same roster in a new match without
`perf`, and exports Tracy's per-system zone reports. Compilation and Tracy
shutdown/export happen outside the native perf capture. The two matches can
play out differently: compare performance and Tracy zone costs as separate
measurements rather than treating them as simultaneous frame samples.

The archive includes `match-window.json` and `perf-report-active*.txt` for
the portion of the primary run between the opening bell and the first
match-ended/results marker. The match-only native reports use approximate
`perf report --time` percentages calculated from timestamped game logs; the
whole-run native reports are also retained. The diagnostic pass lives in
`tracy_diagnostic/`, and the top-level `tracy_summary.md` and `tracy_zones.csv`
refer to that second pass. Raw `perf.data` and `tracy.trace` stay on the
local machine and are omitted from the upload archive unless explicitly
requested. If Tracy is not needed, `--no-tracy` keeps the single-pass path.

⛔ **`--smash` is not `-- smash`.** `run_game.sh smash` builds the standalone
demo and opens it on CHARACTER SELECT, so profiling it profiles a menu.
`--smash` resolves the `run_game.sh smash-match` build plan, builds the shipped
composition (rollback host and all), runs its binary directly, installs an
all-CPU roster, routes to the Smash gameplay screen, and waits for the opening ceremony to release the cast before
it reports that it is measuring anything. If the ceremony never releases it, the
run aborts with exit code 3 rather than filing a menu under a match's name.

⛔ **On a rendering run, do not read `[census] phases` or the phase split in
`summary.md`.** That census attributes WALL TIME between schedule markers. When
the render path blocks the main thread (submission, readback, a rasterizer), the
phase that brackets that moment absorbs it, so a phase with only state machinery
can scale with PIXELS.

`fragment_shader_invocations = 0` does NOT make phase timings safe: submission
and upscaling cost real time even when the opaque pass shades nothing. The census
now prints a `[census] phases_warning … untrustworthy=render_blocking` line
whenever any camera is rendering; believe it. Phase splits are meaningful ONLY
from a run with no rendering at all (`--smash --headless`), and per-system
attribution on a rendering run is Tracy's job, not the phase census's.

`--smash-seconds` counts from the OPENING BELL, not from process start: a cold
launch spends ten-plus seconds on cargo, assets and the shell, and `--duration`
would spend a different share of its budget on those on every machine.

What the bundle carries beyond an ordinary one:

* `scenario_id=smash-match-2p` (or `-4p`) in `metadata.txt`, which becomes the
  history's `scenario.id`. ⛔ The roster size is part of the id because a
  four-fighter round is not a two-fighter round with noise on it, and the
  comparability key refuses to subtract a Smash match from a sandbox run;
* `camera_views.csv` / `view_totals.csv` — the camera census, which is where the
  question **"does Smash render the world more than once?"** is answered.
  `summary.md`'s *Cameras and views* section states the answer in a sentence:
  peak world-rendering cameras, counting only roles that draw the simulated
  world (main gameplay, a split-screen local view, a portal capture rig — the
  HUD is not one), with each camera's target kind, resolution, viewport, order
  and render layers on its own row;
* `display.world_rendering_peak`, `offscreen_peak`, `active_peak`,
  `local_views_peak`, `camera_roles` and `target_resolutions` in the history
  row, so those facts outlive the bundle that gets deleted.

⛔ **A hardware run and a headless one are different experiments.**
`gpu.rendering` is in the comparability key and takes `hardware`, `software` or
`headless`, so `scripts/measure/perf_history.py` refuses across them and names the field.
That is the guard; do not work around it by quoting the numbers side by side.

The windowless arm of the same match exists for this VM:

```bash
./scripts/measure/profile_desktop.sh --smash --headless
```

It composes no renderer (`backends: None`: no adapter, no render app), so it
measures the SIMULATION of a live round — bodies, systems, schedules — and every
GPU and render-pass measurement in its report is marked not applicable. Use it
for sim-side regressions; never as a stand-in for the GPU number.

⚠ `--smash` refuses to start when the session has no `DISPLAY` or
`WAYLAND_DISPLAY`. Without one the game's own fallback quietly reroutes to the
windowless shared host, which seats no match at all — so the bundle would carry
a Smash label over a measurement of the launcher.

### The no-GPU / VM workflow

```bash
./scripts/measure/profile_desktop.sh --headless
```

This runs the game's own supported headless path (`--headless
--headless-ticks N`, default 1800) in the **sandbox** scenario, which composes
no renderer. You still get Tracy system timings, `perf`, the simulation
systems, schedule and entity counts, body counts, asset CPU work, and the
frame-interval census. The report marks every GPU and render-pass measurement
**not applicable** rather than absent, because a headless run is not evidence
that rendering is cheap.

The scenario is chosen because a bare headless host sits on the startup/launcher
route and simulates **zero bodies** — it succeeds, and it profiles nothing worth
profiling. `sandbox` is `run_game.sh`'s ordinary direct-entry alias, not a
profiling-only setup; the profiler adds the word and changes nothing else. Name
your own and it is used instead:

```bash
./scripts/measure/profile_desktop.sh --headless -- smash
./scripts/measure/profile_desktop.sh --headless -- -- --start-room goblin_encounter
```

`summary.md` records which scenario ran, in the `scenario` row of its first
table.

Do not use a software rasterizer as a stand-in for a GPU. If a windowed run
falls back to llvmpipe/lavapipe *when you meant to measure a GPU*, `summary.md`
says **SOFTWARE RENDERING** at the top and the symbol rankings below it are
mostly the rasterizer's unsymbolized JIT'd shader code — that is a CPU emulating
a GPU, and adapter selection is the bug to fix first.

**"Not a GPU measurement" is not "not a measurement".** Running with no GPU is a
target configuration for this game: it must run smoothly without one. When that is the question, a
lavapipe run is the experiment and its total frame time is the answer.

What stays true either way is narrower than it first reads: a lavapipe
`elapsed_gpu` is not evidence about GPU *hardware* cost, and perf's symbol
ranking will be dominated by the rasterizer rather than by game code. Neither
makes the frame time meaningless. Label which question you were asking — the
`gpu.rendering` field in the ledger row already separates the two, and
`comparable_key` will not group them.

#### Exercising the render path with no GPU

`lvp_icd.json` (lavapipe, Mesa's software Vulkan) plus `Xvfb` is enough to make
the whole render composition run on this VM:

```bash
xvfb-run -a -s "-screen 0 1280x720x24" ./scripts/measure/profile_desktop.sh --duration 60
```

The bundle then carries real camera resolutions and a populated
`render_diagnostics.csv` — five passes with `elapsed_cpu`, `elapsed_gpu`,
vertex/fragment shader invocations and clipper counts. Use it to check that a
diagnostic is WIRED, and to see the shape of the pass set.

⛔ **A lavapipe `elapsed_gpu` is not evidence about GPU hardware**, and
`summary.md` says SOFTWARE RENDERING at the top for exactly that reason. Never
report one as the cost of a rendering pass on a real adapter.

⭐ It IS the right instrument for "does this run without a GPU at all", which is
a question this game has to answer. Say which one you asked.

#### Tracy on a VM with no invariant TSC

The Tracy client aborts at startup — taking the game with it — on a CPU that
does not advertise `constant_tsc` **and** `nonstop_tsc`, which is every VM whose
hypervisor hides the second flag. The script detects that, sets
`TRACY_NO_INVARIANT_CHECK=1`, and writes `tracy.caveat` into the bundle. Zone
RATIOS stay sound; treat the absolute microseconds as approximate.

### Dev build versus optimized runtime

These are two different questions and the bundle names which one it answered:

```bash
./scripts/measure/profile_desktop.sh              # why is the optimized runtime slow?
./scripts/measure/profile_desktop.sh --dev-build  # why is my edit/play build slow?
```

`[profile.dev]` deliberately builds `ambition_app`, `ambition_render`, and
`ambition_platformer2d_runtime` at `opt-level = 0` (see the measured table in
`Cargo.toml`), so dev-build numbers are not release numbers and must never be
reported as an architecture finding. `[profile.profiling]` is release
optimization with `debug = 1` and `strip = "none"`, which is what lets `perf`
and Tracy attribute a frame; `ship` is the wrong instrument here because it
strips symbols and fat-LTOs everything into one unattributable blob.

### Other modes

```bash
scripts/measure/profile_desktop.sh perf-run --duration 30 --report-preset full
scripts/measure/profile_desktop.sh perf-attach --duration 30
scripts/measure/profile_desktop.sh stat-run --duration 30
scripts/measure/profile_desktop.sh asset-run --duration 30
scripts/measure/profile_desktop.sh --no-tracy --build-profile release -- sandbox
```

The default open-ended capture records without call graphs (~15 KB/s of
`perf.data`, so a long session stays manageable) and the per-window reports are
flat self-time symbol lists. When you need caller attribution for a specific
hotspot, follow up with `perf-run --duration 30 --report-preset full`, which
keeps the DWARF stacks.

Arguments after `--` go to `run_game.sh`; a second `--` reaches the game
(`-- sandbox -- --start-room mary_o_level_1`).

Attach modes look for the launched binary by name, then `ambition_game_bin`.
They cannot see the game's stdio, so an attach bundle has
no census CSVs; it says so in `census.missing`.

### What is in the bundle

`summary.md` is the front page and carries a table of every file with a
present/absent column. The rest:

| file | contents |
|---|---|
| `metadata.txt`, `metadata.json` | commit, branch, dirty files, cargo profile, features, executable, rustc, target, host, `machine_id`, capture settings, and `workload` / `scenario_id` — the front door's own claim about WHAT RAN, which becomes the history's `scenario.id` |
| `host-environment.txt` | CPU, memory, session type, DRM render nodes, Vulkan ICDs, `VK_*`/`WGPU_*`/`MESA_*` overrides, adapters |
| `timeline.md` | per-window perf symbols labelled with the game's own log markers |
| `frame_times.csv` | per-census-window frame percentiles (mean/p50/p95/p99/min/max) |
| `frame_spikes.csv`, `frame_windows.csv` | every frame over 33.4ms; the always-on 5s census |
| `camera_views.csv` | ONE ROW PER CAMERA PER SAMPLE: role, active, target kind, resolution, viewport, order, render layers, presented view, name |
| `view_totals.csv` | cameras / active / world-rendering / offscreen / local-view counts |
| `portal_activity.csv` | capture rigs, active rigs, and the effective capture budget bounding them |
| `render_target_census.csv` | offscreen image targets, their bytes, largest dimension |
| `render_diagnostics.csv` | Bevy per-pass `elapsed_cpu`, `elapsed_gpu`, and pipeline statistics |
| `runtime_census.csv` | entities, archetypes, components, bodies, players |
| `draw_census.csv` | sprites, visible sprites, `Text2d`, per-view projections |
| `schedule_census.csv` | registered systems per sample |
| `asset_activity.csv`, `image_decodes.csv` | cumulative decode work; every notable texture with its path |
| `tracy_summary.md`, `tracy_zones.csv` | per-Bevy-system and per-render-pass zones, ranked |
| `tracy_zone_windows.csv` | the same zones bucketed into time windows (needs a `tracy-csvexport` with `--unwrap`) |
| `tracy.trace` | raw local Tracy trace for the GUI; omitted from default shareable archive |
| `alloc_by_span.csv`, `churn_by_site.csv`, `changes_by_site.csv` | `--perf-probe` only: allocations per span, structural changes and value changes per source line (§1d) |
| `perf_windows/`, `perf_report.txt`, `perf-report-by-dso.txt` | the native profile |
| `game-stderr-stamped.txt` | the game's whole log, stamped with seconds since launch |

Everything shares one clock: the `[   12.345s]` stamp is seconds since the
profiler launched the process and appears on every CSV row as `wall_s`, and
each census row also carries `t=`, seconds since the census clock started
inside the game. That is what makes "frame time rose at 74s, and so did the
world-rendering camera count" a join rather than a guess.

### Which measurements need real hardware

| measurement | needs |
|---|---|
| per-pass `elapsed_cpu` | nothing; always recorded when the render app exists |
| per-pass `elapsed_gpu` | a Vulkan or DX12 adapter with `TIMESTAMP_QUERY` |
| primitive / shader-invocation counts | an adapter with `PIPELINE_STATISTICS_QUERY` |
| anything about GPU rendering at all | a real GPU — not llvmpipe, not headless |
| kernel-side perf symbols | `kernel.perf_event_paranoid <= 1` and `kptr_restrict = 0` (the script requests both) |

`summary.md` distinguishes **measured**, **supported but unavailable on this
machine/backend**, and **not applicable (headless run)** for each of these. A
diagnostic is never silently omitted.

## 2c. Android native allocation profiling

For Android allocation callstacks, use Perfetto/heapprofd through the
Android profile script:

```bash
# Build/install a symbol-friendly APK if needed.
scripts/measure/profile_android.sh prepare --profile-build

# Open the game on the phone, navigate to the slow state, then attach.
scripts/measure/profile_android.sh heap --no-launch --duration 30
```

The output directory contains `heap.perfetto-trace`. Open that file in
<https://ui.perfetto.dev>, click the `Native heap profile` track, and
switch between:

- `Total Malloc Size` for allocation bytes/churn.
- `Total Malloc Count` for allocation frequency/churn.
- `Unreleased Malloc Size` / `Unreleased Malloc Count` for retained
  allocations.

`--profile-build` keeps debug info and forces an ELF Build ID on the
Android app library. That Build ID is important for matching Perfetto
heap-profile mappings back to the local `libambition_app.so` symbols.
To verify the latest profile APK:

```bash
readelf -n target/android/ambition_platformer2d_actor_android/app/src/main/jniLibs/arm64-v8a/libambition_app.so | grep -A1 "Build ID"
```

If the capture reports heapprofd buffer overruns, rerun with a coarser
sample interval:

```bash
scripts/measure/profile_android.sh heap --no-launch --duration 30 --heap-sampling-interval 16384
```

## Quick recipes

**An unattended desktop profile of Ambition.** The game plays itself, the
same destination stops every run: across the hall of characters, to the
primeval trailhead, across the tyrant's hall, back to the hub, and again.
The current room graph and gate catalog supply the route. Available gates
and doors share one search; a gate wins a tie with a door to the same room.
The body opens a terminal, dials through the normal host intent channel,
and enters the open ring. Offline or busy rings are not route edges. The
route is planned again at each room and when the room set or catalog changes.
New side rooms are not stops unless the itinerary names them.

```bash
scripts/measure/profile_desktop.sh --autoplay --duration 120   # a bundle, scenario `ambition-autoplay`
scripts/measure/profile_desktop.sh --autoplay --duration 300 --uncapped --tracy-and-no-tracy
./run_game.sh --autoplay profiling                     # just watch it
```

A windowed capture holds the screen awake from before the build until the
script ends. Do not lock the screen or hide the window: the game can stop
drawing. The summary marks a timed run that stopped drawing as incomplete, and
the ledger refuses it.

`--autoplay` sets `AMBITION_AUTOPLAY=ambition` and
`AMBITION_BOOT_ROUTE=ambition_gameplay` (an explicit value wins). The
routes are validated content in `game/ambition_content/assets/data/autoplay.ron`.
An unavailable route waits and retries; it does not count the stop as reached.

`--tracy-and-no-tracy` runs Tracy first, then rebuilds and captures without
Tracy. Both passes use the same launch options. `--duration` applies to each
pass, so `--duration 300` records two five-minute runs, plus build and export
time. With no duration, quit each game window to complete its pass. Builds
finish before capture starts. The flag requires a launch mode and cannot be
combined with `--no-tracy` or `--no-warm-build`.

The native results stay at the bundle root. The first pass has its own
metadata, logs, CSVs, and summary in `tracy_diagnostic/`. Both are in the same
archive. Use native timings for runtime measurements and Tracy zones for
attribution. The native pass runs second and can benefit from warm disk caches.
The history row describes the native pass. Separate Tracy zone counts are not
divided by the native run's frame count.

Check `[autoplay]` room changes and `[autopilot]` status in the capture log.
Repeated `NoRoute` at one position means that traversal stopped. Compare the
rooms visited before you compare two runs with the same wall-clock duration.

**Many parts of the game.** One route shows the cost of one route. The tour plays
eight short cases with one build (rooms, the railway from above and from below, portals, a boss
fight, a town, Smash, Mary-O) and prints one table, slowest first:

```bash
scripts/measure/profile_tour.py                          # about 20 minutes, after the build
scripts/measure/profile_tour.py --only railway_road      # one case
```

Use it to choose what to work on. Then profile that case for longer. Keep the window
visible and do not use the computer while it runs.

**Portal lab and Hall.** `portal_profile` flies across the portal lab,
flies across the Hall of Characters, returns to the hub, and repeats. It uses the
normal doors and navigation input. It does not fight or equip an item.

```bash
AMBITION_AUTOPLAY=portal_profile scripts/measure/profile_desktop.sh --autoplay --duration 300
AMBITION_AUTOPLAY=portal_profile ./run_game.sh --autoplay profiling
```

The capture uses scenario `ambition-autoplay:portal_profile`. Named autoplay
profiles have separate scenario IDs so their captures stay distinct from
the default itinerary. Allow more capture time if low frame rates delay travel.

**Castle Godwin combat and music.** This route dials the gate, travels through
all four castle halls, clears the muster, and fights Wolfenstein. It uses flight,
normal attacks, and the authored starting equipment. Normal combat and encounter
rules govern health, enemy life, and locked grilles. It can die and retry.

```bash
AMBITION_AUTOPLAY=castle_godwin ./run_game.sh --autoplay
cargo test -p ambition_app --test app_it -- a_route_over_rooms::autoplay_fights_through_castle_godwin_and_reaches_wolfenstein --ignored --nocapture
```

The headless test checks the whole route and a hit on the awakened boss. It does
not prove victory over both boss forms. A visible run continues to fight.
The [music observer](../systems/music-playback-diagnostics.md) logs the request,
backend output, and unexplained gaps. Headless recording does not prove sound
output; use a visible device run for that evidence.

**An unattended phone profile of one game in the hub.** One command:

```bash
scripts/measure/autoprofile_android.sh            # Ambition: the hall of characters, then a flight through the primeval trail
scripts/measure/autoprofile_android.sh mary_o     # Mary-O: the cosmic form, to each goal
scripts/measure/autoprofile_android.sh castle_godwin --duration 300 --warmup 10
scripts/measure/autoprofile_android.sh smash_4p --warmup 35 --duration 60
```

The wrapper passes the game-specific route and autoplay policy to
`profile_android.sh` as one-shot CLI launch settings. It does not build
an APK with autoplay enabled. You can also call the profiler directly:

```bash
# Four CPU fighters in a real 40-stock Smash match.
scripts/measure/profile_android.sh all --profile-build --launch \
  --launch-env AMBITION_BOOT_ROUTE=smash_select \
  --launch-env AMBITION_AUTOPLAY=smash_4p \
  --warmup 35 --duration 60 --name android-smash-4cpu

# Mary-O with the same one-shot launch mechanism.
scripts/measure/profile_android.sh all --profile-build --launch \
  --launch-env AMBITION_BOOT_ROUTE=mary_o_gameplay \
  --launch-env AMBITION_AUTOPLAY=mary_o \
  --warmup 25 --duration 30 --name all-maryo-auto
```

Use `AMBITION_AUTOPLAY=smash` in place of `smash_4p` for two CPUs.
The profiler checks the launch-file handoff and waits for a live Smash match
before recording CPU samples. The output includes the readiness status and
logcat evidence. The one-shot settings are removed after capture or failure,
and the process is stopped. The installed game remains playable from its icon.
See [the measure script guide](../../scripts/measure/README.md#unattended-smash-profiling-on-android).

The startup cards play first (about 6 s), then the hub goes to the boot route.
On the desktop: `AMBITION_AUTOPLAY=mary_o capture_scene --route mary_o_gameplay ...`.
The autopilot builds its graphs on the async compute pool (worker threads,
not the main thread): read the main thread with `--thread`.

**"Why is startup slow?"** Default build → check the `[startup]`
lines in stderr. If a single phase dominates, add finer phase marks
inside it.

**"Why did frame time get worse?"** `./scripts/measure/profile_desktop.sh`, reproduce
it, quit. Read `summary.md`: worst frames first, then the camera/view counts
and render-pass times at the same second, then the Tracy zone table.

**"Is a feature costing me while it is visually inactive?"** Same bundle.
`camera_views.csv` shows an `active=true` camera with no visible output;
`portal_activity.csv` shows rigs alive with nothing on screen;
`draw_census.csv` shows the gap between `sprites` and `sprites_visible`.

**"Asset loading hitches the first time I enter a room"** Same bundle.
`image_decodes.csv` names the sheet and the second, `frame_spikes.csv` says
whether that second stuttered, and `timeline.md` says which room you were
entering.

**"I only have the VM."** `./scripts/measure/profile_desktop.sh --headless`. You lose
GPU and render-pass numbers (the report says so) and keep everything about the
simulation, the schedule, the entity population, and asset CPU work.

## Adding manual spans

Inside any system (or helper) where you want fine-grained timing
without enabling Tracy globally, wrap the work in a `tracing` span:

```rust
use bevy::log::tracing::info_span;

let _span = info_span!("expensive_room_init").entered();
build_room(...);
```

These spans show up automatically in Tracy under `--features profile`
and are no-ops in default builds.


### Uncapped four-CPU Smash benchmark (single command)

```bash
# Direct successor of the four-Performer baseline, with longer matches.
scripts/measure/profile_desktop.sh --smash --smash-fighters 4 --smash-seconds 90 --name smash-4cpu-mirror-40stocks

# Independent workload with four different characters.
scripts/measure/profile_desktop.sh --smash --smash-fighters 4 --smash-seconds 90 --smash-cast mixed-v1 --name smash-4cpu-mixed-40stocks
```

Both use 40 profiling stocks by default (ordinary matches retain the authored
stock count) and all seats use CPU `duelist_l3`. The default `mirror` cast is
four Performers, matching the older baseline's character behavior. `mixed-v1`
uses the fixed seat order `performer`, `player_robot_v3`, `sanic`,
`projectile_polygon` and refuses to profile if any is not seatable. For a
custom mirror, pass `--smash-character ID`; to change the profiling stock
budget, pass `--smash-stocks N`. The output logs the exact roster, stock count,
and CPU level. The launcher writes those settings into `metadata.txt` and
includes the cast/stock count in `scenario_id`, so old 3-stock baselines and
mixed-character captures are not pooled as equivalent workloads.

### Diagnosing frame waits and renderer-independent physics cost

The standard frame-phase census already reports process-wide wall and CPU
costs by main Bevy schedule. Its `outside` bucket includes render-app work,
window/event-loop work, frame pacing, and presentation waits. Use the opt-in
Smash probe to measure the wall gap and **main-thread** CPU usage directly:

```bash
scripts/measure/profile_desktop.sh --smash --smash-fighters 4 \
  --smash-cast mixed-v1 --smash-seconds 90 --smash-debris on \
  --smash-wait-probe --no-tracy --name smash-mixed-wait-on
scripts/measure/profile_desktop.sh --smash --smash-fighters 4 \
  --smash-cast mixed-v1 --smash-seconds 90 --smash-debris off \
  --smash-wait-probe --no-tracy --name smash-mixed-wait-off
```

`frame_wait.csv` contains one row per second of active play. It reports mean
`main_wall_ms`, `gap_wall_ms`, `gap_p95_ms`, the count of gaps at least 10 ms,
and CPU time for the main thread in each interval. It also reports
`focused_frames`, `unfocused_frames`, `focus_transitions`, and separate
focused/unfocused gap timings. The summary flags captures that contain
unfocused frames. A large wall gap with little
main-thread CPU means that thread is waiting or other threads are running.
These marks alone do not separate render submission, swapchain acquisition,
OS event dispatch, and GPU presentation. The render diagnostics and native
thread samples can narrow that next. The new probe is opt-in; compare both
sides with the same probe setting.

A normal windowless Smash host does not install presentation-owned Avian.
`--smash-debris on` versus `off` there is therefore not a physics test. For an
independent CPU measurement, explicitly install Avian in **both** windowless
arms and seed 48 persistent synthetic bodies only in the on arm:

```bash
scripts/measure/profile_desktop.sh --smash --headless \
  --smash-cast mixed-v1 --smash-fighters 4 --headless-ticks 3600 \
  --smash-headless-physics --smash-debris on --no-tracy --name smash-synthetic-avian-on
scripts/measure/profile_desktop.sh --smash --headless \
  --smash-cast mixed-v1 --smash-fighters 4 --headless-ticks 3600 \
  --smash-headless-physics --smash-debris off --no-tracy --name smash-synthetic-avian-off
```

The driver advances exactly the requested number of session simulation ticks.
It reports `windowless_sim_ticks`, `host_updates`, `ms_per_sim_tick`, and
`p95_host_update_ms`. It verifies that all 48 synthetic bodies remain in the
on arm and none exist in the off arm. These runs measure the incremental cost
of a fixed Avian population without any rendering. They do not reproduce the
match's natural bursts or imply an equivalent FPS improvement on a GPU.
`-synthetic-avian-48` is part of the recorded benchmark identity.

### Isolating secondary physics and sprite watching

The shipped four-CPU `mirror` and `mixed-v1` baselines keep their existing
settings. To identify secondary-physics costs, run a separately named arm:

```bash
scripts/measure/profile_desktop.sh --smash --smash-fighters 4 \
  --smash-cast mixed-v1 --smash-seconds 90 --smash-debris off \
  --name smash-4cpu-mixed-no-debris
```

`--smash-debris off` disables only Avian's cosmetic debris creation through
`PhysicsSandboxSettings`; fighter movement, attacks, and rollback remain in
their ordinary simulation. This changes the visual workload, so the metadata
records `smash_debris=off` and the scenario ID receives `-no-debris`.
Compare repeated runs of both arms before claiming a performance effect.

The sprite publication watcher is enabled by default on desktop development
builds and **disabled by default on Android**, including native loose-content
builds. `static_content` builds omit it independently. Set
`AMBITION_SPRITE_WATCH=0` at launch to disable the entire watcher plugin
(thread, filesystem notifications, and update systems) on desktop too. Set
`AMBITION_SPRITE_WATCH=1` to opt in on Android development builds. A caller
that constructs an `App` directly can insert `SpriteSheetWatchPolicy::Disabled`
or `Enabled` before installing `SpriteSheetReloadPlugin`. Disabling the
watcher does not change the initially published sprite content or turn off
other independent developer watches. The profiler records the environment
setting and separates explicitly disabled watches into a `-no-sprite-watch`
scenario.

For the remaining GGRS / Bevy allocation cost, run a **diagnostic** capture
with `--perf-probe` (see §1d) and inspect `alloc_by_span.csv`,
`time_by_span.csv`, and `churn_by_site.csv` for the actual allocating
systems. The GGRS and main-world executors are already single-threaded;
without caller attribution, changing their scheduling or rollback storage is
premature. Do not compare `--perf-probe` FPS against the native runs because
the allocator instrumentation changes the measured costs.

Timed windowed Smash now sets `AMBITION_PROFILE_UNCAPPED=1` for **both**
performance and Tracy passes. The host applies VSync Off (`Immediate`) and
frame limiter Off without modifying `UserSettings` or writing `settings.ron`.
The `census_visual_quality.csv` reports the effective `frame_cap=Off` and
`present_mode=Immediate`, and `metadata.txt` records `profile_uncapped=yes`.
This is essential when the desktop otherwise plateaus at its monitor's 144 Hz.

To deliberately measure the user's ordinary video settings, add
`--respect-video-settings`. For a non-Smash profiling command, use `--uncapped`
to request the same process-local override. The final compact `.tar.gz`
continues to exclude `perf.data` and `tracy.trace` while keeping their reports.
