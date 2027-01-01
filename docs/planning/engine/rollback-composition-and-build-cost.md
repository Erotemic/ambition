# Rollback composition and build cost

**State:** READY for an agent on a machine that can build. The reading is done (2026-12-26). Step 1
of the work is the timing, and its result decides the other steps. Item 7 of the
[engine queue](../queues/engine-pictures-and-speed.md) selects this page.
**Direction:** Jon, 2026-12-26: is there an obvious way to improve build time, and
is rollback, which single player does not need, optional and composable?
**Evidence:** a static read of the manifests, the host code and `bevy_ggrs` at its pinned commit;
the recorded builds in `dev/ambition_dev_measurements/compile_units.jsonl`; and one capture
(`desktop-timeline-run-20261226T204901Z`, commit `9fe295167a`). No build was made for this page. Each
number says where it comes from.
**Owners beside this page:** [performance and iteration](performance-and-iteration.md)
owns the measurement contract; [netcode](netcode.md) owns the rollback host.

## Answers so far

| Question | Answer | Certainty |
| --- | --- | --- |
| What does a rebuild wait for? | On 2026-09-05, in an optimized build: the rollback crate. It ended 34 s after every other library. | Measured then; not measured since |
| What does single player pay in a frame? | No save, no load, no checksum. Only the GGRS driver around the tick. | Read in the code |
| What does it pay at startup? | It installs about 1600 save and 600 load systems. It no longer builds those two schedules. | Read; not timed |
| Can the app run without rollback? | Yes, today, with no new build: `Fixed60Hz` runs the full game in the hosted world and in the tests. | Read in the code |
| Can the app be *built* without rollback? | Not yet. 7 library crates and the app name rollback items. [The list](#what-names-rollback) is short. | Read in the code |

**Recommendation.** Keep rollback in the shipped game: one program then serves single player and
online play. Make the rollback crate cheap to compile (steps 2 to 4). This helps every build. A
build without rollback (step 5) helps only the person who selects it, so do it last or not at all.

## What was measured before

`compile_units.jsonl` holds four optimized builds from 2026-09-05 (`release`, 12 CPUs,
`cargo test -p ambition_app --test app_it --no-run`). In run `run:98e589311c2f` each workspace crate was edited:

| Crate | Start | End | Type check | Code generation |
| --- | --- | --- | --- | --- |
| `ambition_platformer2d_rollback_ggrs` | 69 s | **184 s** | 29 s | 86 s |
| `ambition_content` | 101 s | 150 s | 13 s | 36 s |
| `ambition_demo_mary_o` | 101 s | 146 s | 8 s | 36 s |
| `ambition_render` | 57 s | 102 s | 17 s | 29 s |
| `ambition_platformer2d_runtime` | 57 s | 96 s | 9 s | 31 s |
| whole build | 0 s | 244 s | | |

- It was the longest crate of the build with 6,467 lines. `ambition_content` had 40,353.
- It was 115 of 976 unit-seconds: 12% of the work.
- `ambition_app` started at 184 s, when the rollback crate ended. The cold build `run:202a9d49f547` has the same
  shape: the rollback crate ended 30 s after `ambition_content`.
- So the most that a cheaper rollback crate could save was about 34 s of 244 s (14%), on a machine with
  enough CPUs.

**What changed since, and what to expect:**

- The schema grew from 481 rows to about 760 (2027-01-01). The per-type code grew with it.
- The app library is an `rlib` only now. It can start when the *type check* of its dependencies ends, so
  the rollback crate no longer holds it back. The **link** still waits for all code generation. Expect the
  rollback crate to end last and to hold back the link.
- With few jobs (`-j4` on calculex) the CPUs are the limit, not the chain. Then the 12% share of the work is the
  better guess, and moving code between crates saves nothing.

The 427 s in the root `Cargo.toml` (2026-12-08) is a different case: the `dev` profile with this
crate at opt-level 3. It is at 0 there now.

## Why the crate is expensive

`register_engine_rollback_state` (`ambition_platformer2d_runtime/src/rollback/mod.rs`) is generic over the
registrar. The rollback crate calls it with `GgrsRollbackRegistrar`, so the code for every engine type
is generated in that one crate.

The 717 rows of `game/ambition_app/tests/rollback_schema_baseline.txt` on 2026-12-26:

| Kind | Rows |
| --- | --- |
| component, cloned | 225 |
| component, canonical bytes | 112 |
| message channel, cleared on a load | 107 |
| derived (a probe, no snapshot) | 94 |
| resource, any kind of snapshot | 65 |
| component, cloned, with a checksum | 52 |
| required rollback | 28 |
| entity mapping, components and resources | 33 |
| other | 1 |

454 of them are snapshots, and 221 of those are in the checksum. For each snapshot row `bevy_ggrs`
generates and installs:

- three systems in `SaveWorld`: `sync_depth`, `discard_old_snapshots` and `save`;
- one system in `LoadWorld`: `load`;
- one more in `SaveWorld` if the row has a checksum;
- a history (`GgrsSnapshots<T>`) with its own queue and map code.

The count agrees with the capture: 3 × 454 + 221 = 1583 of 1600 `SaveWorld` systems, and 454 + 107 + 33 = 594 of
609 `LoadWorld` systems.

Two things are generated beside that, in the same crate:

- **A probe for each row** (`ChecksumProbe`, `census_*` in `probes.rs`). It is a diagnostic. Its users are tests,
  `match_report`, and the restore audit, which a player never enables. Every build compiles it.
- **A second copy of the room rows.** Each registration also calls `record_clone_row::<T>` or
  `record_codec_row::<T>`. The runtime crate already generates those for its own `SchemaRollbackRegistrar`.

⭐ **The runtime already has the type-erased form.** `RoomRow` in
`ambition_platformer2d_runtime/src/rollback/room_snapshot.rs` holds plain function pointers for each component
row (`save`, `restore`), and `MapRow` holds one for each mapping. The room rewind of the hosted world uses
them. GGRS does not. Step 4 joins the two.

## How the two hosts differ

A single-player game can use `Fixed60Hz` in place of `Rollback`. The differences, from the code:

| Subject | `Rollback` | `Fixed60Hz` |
| --- | --- | --- |
| Tick | `GgrsSchedule`, from `PreUpdate` | `FixedUpdate` |
| **Ticks after a long frame** | 4 at most for a local game (`limit_local_catch_up`) | **up to 15: the limit is only in the rollback crate** |
| Schedule build | before the first frame (`build_simulation_schedules`) | on the first tick, so one long first frame |
| Input | latched, read in `ReadInputs` | latched, read at the head of the tick (`install_latched_slot_publication`) |
| Room change | `commit_confirmed_lifecycle`, outside the tick, then the session starts again at frame zero | in the tick (`commit.rs`, the "eager" host) |
| Sound and effects | held until the frame is confirmed | sent at once: `ConfirmedFrameBoundary` is absent |
| A saved content edit | published, and the timeline starts again | published at once **if the `rollback` feature is on**; without the feature it waits for the end of the session (`content/live_reload.rs`) |
| Local seats | frozen by the local session owner | not frozen by it. Check the versus roster and couch play |
| Drawing between ticks | the GGRS accumulator | `sample_fixed_overstep_phase` |

⚠ The two rows in bold matter before anyone plays or profiles on `Fixed60Hz`. The hosted world uses that
host now, so its long frames have no 4-tick limit. A guest cannot simply drop time, so that is a netcode
question. This page only records it.

## What names rollback

Outside the engine and the tests:

| Crate | Names | What replaces it |
| --- | --- | --- |
| `ambition_cards`, `ambition_rhythm`, `ambition_tables`, `ambition_content` (`gate_terminal.rs`, `sentence.rs`), the app's `departure.rs` and `lifecycle.rs` | `LocalPlayers` | a neutral resource. No resource already means "all players are local" (`claim.rs`, `local_slots`) |
| `ambition_demo_mary_o`, `ambition_demo_sanic`, `ambition_demo_twintrack`, the app's `versus.rs` | `AmbitionRollbackApp` | `DomainDeclaration` with `engine::declare_domain_rows`, which works without the feature |
| `ambition_content` (`reload.rs`), the app's `frame_data.rs` | `mechanical_mutation_boundary`, `locally_rebasable_timeline`, `rebase_local_timeline_onto_published_content` | the same names in the facade, which answer "no timeline" without the feature |
| the app's `day_time.rs`, `map_page.rs`, `lifecycle.rs`, `dev_runtime.rs` | `RollbackSessionOwnership`, `SyncTestSettings` | one facade question, for example "does a peer own the timeline?" |
| the app's `plugins.rs`, `shell_host.rs` | the plugin and the session start | a feature gate |
| `rollback_observatory.rs`, `frame_step.rs`, `presentation_probe.rs` of `ambition_dev_ui` | GGRS schedules and counters | a feature gate on the module |
| `ambition_sim_harness` (by the app's `rl_sim`), `ambition_app_tools`, `match_report` | sessions and probes | they keep rollback. A build without it leaves `rl_sim` out |

`ambition_demo_smash` selects the `rollback` feature and names nothing from it. Cargo joins the features of all
packages in one build, so one crate that selects `rollback` gives it to every crate.

## Work

Do the steps in order. Each step is one commit, or one recorded measurement.

### 0. Build only the simulation's schedule before the first frame — done 2026-12-26

`build_simulation_schedules` builds `AdvanceWorld` and `GgrsSchedule` at startup. The install of a session that
saves builds `SaveWorld` and `LoadWorld`. The startup time was not measured again: take it with step 1.

### 1. Time the build

**Rules.** Use one HEAD, a machine with no other build or capture, and the same `-j` for each run. Name the machine.
Check the free disk space first: a new target directory takes many GB. On calculex use `-j4`. A build
at `-j6` took down the VM that shares its memory (no log proves the cause), so record the peak memory too.

Take the command from the launcher, because it knows the features and the environment:

```
./run_game.sh --print-plan profiling --features profile      # prints build_arg= and build_env=
export CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$HOME/ambition-telemetry-target/profiling"
cargo build -p ambition_app --bin ambition_game_bin --features profile --profile profiling --timings -j "$JOBS"
```

1. **Cold build.** Run it once. It also prepares the directory for the rest.
2. **Edit build, twice.** Append one private function to `crates/ambition_combat/src/lib.rs`, build, and record. Change
   the number in the function and build again. A `touch` is not an edit.
3. **Upper limit, twice.** In `AmbitionRollbackPlugin::build` comment out the call to
   `register_engine_rollback_state`, build once, then repeat the edit build. Do not run this program: it
   declares no state. Its time is the best result that steps 2 to 4 can reach.
4. Restore both files. `git diff` must be empty.

After each build, add it to the ledger:

```
python3 scripts/checks/compile_ratchet.py --label "profiling edit combat" \
    --ingest-timings "$(ls -t "$CARGO_TARGET_DIR"/cargo-timings/cargo-timing-*.html | head -1)"
```

Then print the crates that end last:

```
python3 - <<'PY'
import json
rows = [json.loads(line) for line in open('dev/ambition_dev_measurements/compile_units.jsonl')]
run = [r for r in rows if r.get('run_id') == rows[-1]['run_id'] and r['first_party']]
print('unit-seconds', round(sum(r['seconds'] for r in run)))
for r in sorted(run, key=lambda r: -(r['start_seconds'] + r['seconds']))[:12]:
    print(f"{r['unit']:42} start {r['start_seconds']:6.1f} end {r['start_seconds'] + r['seconds']:6.1f}"
          f" check {r['frontend_seconds']} codegen {r['codegen_seconds']}")
PY
```

*Record in this page:* the wall time of each run, the last five libraries to end, the rollback crate's
share of the unit-seconds, the link time, and the peak memory.

*Decide:* **G** is the edit build minus the upper limit.

| Result | Then |
| --- | --- |
| G is under 10% of the edit build | Close steps 2 to 4 and 5. Write down which crate ends last: that crate is the next question. |
| G is 10% or more | Do step 2, then 3. Do step 4 only if they leave more than half of G. |

### 2. Two cheap trials

Measure each alone with the edit build of step 1. Keep it only if it saves at least a quarter of G.

1. **A lower opt-level in the `profiling` profile.** Add to the root `Cargo.toml`:

   ```
   [profile.profiling.package.ambition_platformer2d_rollback_ggrs]
   opt-level = 1
   ```

   A single-player capture runs no save or load, so its frame should not change. Check it with one capture. An
   online or sync-test capture does change, so say so in the comment. Do not add this to `release` or `ship`.
2. **No probes in a player's build.** Put the probe half of `registration.rs` and `probes.rs` behind a feature
   `restore_probes` of the rollback crate. Turn it on from `dev_tools`, `rl_sim` and the harness. First try the
   gain: comment out the `record_probe` calls and build. If it is small, do not add the feature.
   *Trap:* `the_sync_test_sees_a_first_run_only_effect` and the `rollback_coverage` tests read the probes. A test
   build must have them.

### 3. One system for each row, in place of three

`sync_depth` and `discard_old_snapshots` do not depend on the value. They set the depth of a queue and
drop old frames. Call them at the start of `save`.

- Write our own `ComponentSnapshotPlugin` and `ResourceSnapshotPlugin` in the rollback crate. The methods they need are
  public in `bevy_ggrs`: `set_depth`, `confirm`, `push`, `rollback`, `get`. No fork change is necessary.
- `SaveWorld` then has about 690 systems, from 1600.
- The saved values, the order of the sets and the checksum do not change.

*Accept:* the [tests below](#tests) pass, and the edit build and the time of one `SaveWorld` run
(a sync test with check distance 4) are recorded before and after.

### 4. Save and load through one table

Do this only if step 3 leaves more than half of G. It removes the per-type systems and most of
the per-type code from the rollback crate.

**Design.** The runtime's row table becomes the only place that generates code for each type. The rollback crate
reads the table and contains no code for a gameplay type.

1. Extend `RoomRow` with `checksum: Option<fn(&World, Entity) -> Option<u64>>`, and a `restore_in_place`.
2. Add a `ResourceRow`: `save`, `restore` and `checksum`, for the 65 resource rows. The table has none today.
3. Add a `MessageRow` with `clear: fn(&mut World)` for the 107 message channels.
4. `SchemaRollbackRegistrar` records all of them. `GgrsRollbackRegistrar` then only marks the row as installed.
5. The rollback crate gets one history: a queue of `(frame, Vec<Slice>)`, one slice for each row. Three exclusive systems
   read the table: one in `SaveWorldSystems::Checksum`, one in `SaveWorldSystems::Snapshot`, one in
   `LoadWorldSystems::Data`. Mapping and message clears become one system each in `LoadWorldSystems::Mapping`.

**Traps, from the `bevy_ggrs` code:**

- **Restore in place.** `bevy_ggrs` writes into a live component and inserts only a missing one. `restore_codec` always
  inserts, which runs insert hooks and observers. Use `restore_in_place` for GGRS and keep `restore_codec` for the rooms.
- **The checksum of a component row** is: for each entity, hash its `RollbackOrdered` index and the row's value; join
  them by XOR; hash the result. A row that no entity carries still adds the hash of 0. A resource row adds its value
  with no second hash. The frame's checksum is the XOR of all rows, so one `ChecksumPart` can hold the total.
- **Which entities.** `bevy_ggrs` uses a query on `RollbackId`, which skips disabled entities. `World::get` does not
  skip them. Build the entity list from the same query.
- **An absent resource** is saved as "absent" and removed on a load. An optional canonical row has its own hash for it.
- **Deferred work.** Today inserts and removals wait for `DataFlush`. An exclusive system applies them at once, so
  a hook can see a half-restored world. Look for `on_insert`, `on_remove` and observers on rollback types first.
- **The first-run witness** runs only the checksum half of `SaveWorld`. Keep the two halves in their sets.
- **Rows that arrive late.** Games declare rows after the backend. Read the table when the schedule runs, not when
  the plugin builds.

*Accept:* the tests below pass, `rollback_schema_baseline.txt` does not change, one recorded match gives the same
checksum for each frame before and after, and the gain is recorded. Without a gain, revert it.

**Not a solution:** to move the declarations into a crate of their own above the facade. The link
waits for the same code, and it would start later. To split them into two crates that compile at the same time can help
with many CPUs and does nothing at `-j4`. Try it only if step 4 is refused.

### 5. Decide on an app without rollback

**First compare the hosts with no second build.** Add a developer flag `--sim-host fixed` in
`game/ambition_app/src/app/cli.rs`, in the hook that calls `compose_hosted_world`. It calls
`app.set_simulation_host(SimulationHost::Fixed60Hz)`. With the flag, also set `max_delta` of `Time<Virtual>` to 4 ticks, as
`limit_local_catch_up` does, or a long frame costs more on this host and the comparison is not fair. Do not set it
for a hosted world. Then capture the same room with each host, and record the startup time and the work of
a frame. This is the price of rollback in single player.

**Then decide.** Go on only if one of these is true:

- the flag shows a gain that a player would notice; or
- G of step 1 is 10% or more, and steps 2 to 4 did not get most of it.

**If you go on**, the first two parts are good changes even if you stop after them:

1. Change the four `AmbitionRollbackApp` users to `DomainDeclaration` and `declare_domain_rows`. The schema baseline must not
   change.
2. Add the neutral local-player resource, written by the rollback crate from `LocalPlayers`, and change the six users.
3. Give the facade the timeline questions of the table above in both configurations. Ask `SimulationHost`, not the feature:
   `in_session_publication` must answer `Publish` on a host with no rollback. Otherwise a saved edit waits
   for the end of the session, and the build is useless for art and level work.
4. Remove `rollback` from the feature lists of the library crates. Give `ambition_app` a `rollback` feature, on by default, and
   gate the modules in the table.
5. Build it: `--no-default-features --features visible,desktop_platform,card_view,dev_tools,mobile_touch,mimalloc_alloc`.
   `rl_sim` is out, because the harness needs rollback.

*Accept:* `cargo tree -p ambition_app -i bevy_ggrs`, with those features, finds nothing. The app plays a room change, a death, a
saved content edit and a world reload. If gates are necessary outside the crates of the table, record that and stop.

## Tests

For steps 2 to 5, run these modules of `app_it` in `game/ambition_app/tests`: `rollback_schema_baseline`, `rollback_coverage`,
`rollback_exit_oracle`, `rollback_room_transition`, `rollback_lifecycle_reset`, `rollback_populated_timeline`, `desync_canary`,
`two_peers`, and `the_sync_test_sees_a_first_run_only_effect`. Also run the
tests of the rollback crate, and `rollback_restore` of the Mary-O and Sanic apps. Step 5 also needs `developer_edits_under_rollback`
and `boot_budget`.

## Forbidden regressions

- No engine domain is composed with a rollback host without its rollback
  declarations. `EngineRollbackStateDeclared` guards this.
- No final performance number and no netcode result comes from a build without
  rollback. It is a different program.
- No change to the save, load or checksum bytes as a side effect of a build-time change.
- No vendored `bevy_ecs` to save compile time: the root `Cargo.toml` records that it
  made simulation tests slower.
