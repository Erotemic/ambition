---
status: current
last_verified: 2026-11-10
---

# Headless simulation

Headless Ambition runs authoritative simulation without a window. It is useful
for gameplay investigation, deterministic replay, and machine-driven agents.
It is not a separately maintained mock of the game.

## Owners

- `ambition_sim_harness` supplies reset, step, actions, observations, rewards,
  and termination adapters over caller-selected composition.
- `ambition_platformer2d_runtime` provides engine and scheduling composition.
- `ambition_app_tools/src/bin/headless.rs` runs the Ambition sandbox in the
  same provider/runtime model as the visible host.
- `ambition_app_tools/src/bin/trace_replay.rs` reads a recorded trace and
  replays its input frames.
- `ambition_gameplay_trace` owns the dump format; the simulation recorder
  emits the frames and events.

A headless check should exercise the same action and body authority as the
visible game. Presentation may consume the resulting state, but cannot be
required for simulation to advance.

## Run a room

```bash
cargo run -p ambition_app_tools --features sim --bin headless -- 120
cargo run -p ambition_app_tools --features sim --bin headless -- 600 --start-room goblin_encounter
```

For a trace and replay:

```bash
cargo run -p ambition_app_tools --features sim --bin headless -- 600 --dump-trace target/trace
TRACE=$(find target/trace -maxdepth 1 -name 'ambition_gameplay_trace_*.json' -type f | sort | tail -n 1)
cargo run -p ambition_app_tools --features sim --bin trace_replay -- "$TRACE"
```

The dump command writes a timestamped `ambition_gameplay_trace_*.json`, **not**
a fixed `trace.json`. It drives *idle input* during the recorded run. To
exercise jumps, attacks, or controlled trajectories, drive the harness with
explicit actions instead. `--bench` is available for measuring the selected
headless run; use it when performance is the question.

## Useful boundaries

- The provider prepares the same authored content used in visible gameplay.
- Deterministic decisions use simulation inputs and work budgets, rather than
  wall-clock timeouts.
- Restores and room replacement use the owning construction and restore APIs.
- For collision geometry, prefer the registered read-only
  `ambition_geometry_observation` providers over a separately approximated map.
- Check a visible rendering problem with a rendering capture rather than
  trying to infer pixels from headless state.

Run the smallest relevant scenario for the change; a broad integration suite
is not a prerequisite for using the headless driver.

## Drive the game from a test

`Platformer2dSimHarness` builds the real app, and `step(AgentAction)` returns an
`AgentObservation`. Set the state, step, and assert on the result. If a state
cannot be reached headless, repair the harness; do not build a proxy.

- `step` panics on an unhealthy rollback session and `try_step` returns the
  error. A test about a diverged session says so with
  `step_over_an_unhealthy_session`.
- A headless run decodes art, so residency and draw-stage claims need no window.
- Tests of the composed game are modules of one target:
  `cargo test -p ambition_app --test app_it -- <module>`.

### Write a scenario in the author's words

`game/ambition_app/tests/common/scenario.rs` boots the composed game in a named
room and drives it with authored lines:

- `run(line)` requests a command on the channel that a scene uses, and returns
  the engine's refusal;
- `until(condition, seconds)` asks the condition catalog each tick, and names
  the last reason when the time ends;
- `ask`, `answer` and `until_answered` start an operation and read its result
  while the scenario continues;
- `cancel` cancels the work. A scenario that only stops its wait leaves the work
  running.

A scenario does not inject private state behind the admission that it tests. A
line that does not prepare is a broken scenario, so it panics. Assert on
authoritative facts, use bounded waits, and keep one witness for each invariant
instead of one test for each choreography.

### What to assert

Test invariants: the same action under rotated gravity and through a portal, no
wedge or NaN, equal traces for equal inputs. Do not pin tuned values. A replay
or bit-identical test is a canary: when a deliberate change moves it, take a new
baseline.

For a refactor that can change feel, record a trace before and after and compare
them (`ambition_gameplay_trace`, or the `actor_trace` recorder with
`AMBITION_TRACE_AUTO_DUMP=1`).

## Make a picture without a window

`capture_scene` runs the real presentation plugins and writes a PNG. It works
with no GPU and no display, because Mesa supplies a CPU Vulkan device. Run it
with `--help` for its options, and use the Medium preset.

⛔ A software renderer answers "is the picture right", never "how fast".

## A headless app stops with "Resource does not exist"

Bevy's message names neither the system nor the parameter. Usually a headless
composition installed a presentation system whose resources it does not have.

1. Run again with `RUST_BACKTRACE=1` and read the `run_unsafe<fn(..)>` frame.
   Its type spells the parameter list.
2. Do not register a dummy resource. Guard the system with
   `run_if(resource_exists::<..>)`, for each parameter that can fail.
3. Name the resource that the system needs, not a proxy. A headless game can
   have an `AssetPlugin` and no render stack.

## Prove a profile

A manifest that leaves a crate out does not prove that the remaining game runs.
A fixture that inherits the flagship's dependencies does not prove that the
renderer is optional. Record the Cargo closure and a behavior witness that steps
a real body. An absent capability removes its requirement; it does not supply a
dummy resource.
