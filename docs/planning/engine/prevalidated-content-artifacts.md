# Player-first startup and prepared content

**Priority:** Authorized by the maintainer 2026-12-07 (condition 1 of the execution gate below), as part of the dev-cycle campaign: P1, P2 and P4 first, then P3 and P6; P5 only if P3 shows parsing still matters.
**Value test, after authorization:** Remove demonstrably redundant work; measure player-facing cost before investing in new preparation, artifact, or scheduling machinery. A measurement alone does not authorize implementation.
**Scope:** Player-facing startup, content diagnostics and preparation, initial asset demand and first-play latency. The [asset preparation and residency](asset-preparation-and-residency.md) plan owns asset lifecycle implementation; this plan names startup-specific outcomes, not a parallel residency architecture. Do not change simulation authority or create a separate admission path.
**Source baseline:** `ddaf4c617e3f`, 2026-12-06; updates the 2026-10-16 proposal. Recheck the current implementation and recent consolidation work before starting. The startup trace below was from an earlier executable, not an execution of this snapshot.

**Execution gate (maintainer ruling, 2026-10-16):** Do not implement, prototype, benchmark, add dependencies, add a crate, or schedule any work from this document unless one of these conditions is true:

1. The maintainer explicitly asks to implement **this specific proposal**.
2. All other work in the `docs/planning/` engineering queue is finished. There must be literally no other work left to select. A blocked, paused, or temporarily unassigned queue item does not count as finished.

Before case 2, check the current [`docs/planning/queue.md`](../queue.md) and its linked open work. Do not use a measurement, an adjacent task, or a promising experiment as permission to start. Research and planning edits alone do not authorize code, tool, content, or test changes. The work slices below are a record of possible future work, **not** an autonomous work order.

## Goal and decision

The player should be able to launch and play without repeating authoring
checks of unchanged data or preparing an unrelated world. [ADR
0040](../../adr/0040-correctness-by-construction-and-permissive-composition.md)
sets the durable policy: correctness by construction, permissive composition,
advisory diagnostics when safe, local failure containment, and work proportional
to demand. Remove unnecessary checks before preserving or caching their results.

Compile authored content once, ahead of play where worthwhile. Load portable
prepared values when measured beneficial. Reuse the existing compiler, immutable
generations and publication lifecycle; a new certificate, general cache,
streaming framework or plugin lifecycle is not the goal. Strict authoring and
packaging checks remain available. Do not weaken genuine compatibility,
mechanical identity, readiness or transactional guarantees.

This extends the [extension model](extension-model.md), [immutable content
contract](immutable-content-and-transactional-construction.md), [content
generation and reload contract](content-generation-and-reload.md), and existing
[asset residency work](asset-preparation-and-residency.md).

## December 6 evidence (one desktop run)

Maintainer-supplied trace, `./run_game.sh --no-build`, release binary built
2026-12-06 10:07:36 local time; first timestamp 15:21:12 UTC. Linux, i9-11900K,
RTX 3090. This is a development-enabled launch of a release binary, not a clean
shipping-profile benchmark. Profiling switches and cache warmth were not recorded.

| Observation | Reported value / implication |
| --- | --- |
| Startup before first frame | 5,543.6 ms; not proven time to interactive title |
| App construction to dev-tools plugin build | 4,045.3 ms (73% of reported total) |
| Interval before presentation setup mark | 1,311.0 ms; remaining intervals total 187.3 ms |
| Baked metadata | 3,300 portrait manifests; 9,644 sheet entries; 804 character catalog entries declared, 0 character entries decoded at startup per character-sprite log |
| World merge | 19 secondary worlds, 344 secondary levels (primary excluded) |
| Whole-world advisory findings | 58: 35 zones with no static target, 19 non-grid-aligned origins, 4 elevated edge entrances |
| Schedule census | 4,480 visible-schedule registrations; earlier census reports 823 system conditions and 197 set conditions; not all systems run each frame |
| Dialogue | 28 Yarn files compiled after the startup report |
| Early image census | At diagnostic t=5 s: 192 images, 43.9 MP / 175.6 MB reported; 14 FX sheets, 28.5 MP |
| Image census at diagnostic t=10 s | 546 images, 185.1 MP / 740.5 MB reported; 509 images (166.8 MP) not yet drawn |
| First hub activation | Materialization t=5.972 s, publication t=6.401 s; initial GGRS schedule warning, 822.3 ms frame spike at t=7.313 s |
| Hub neighbour prefetch | Four rooms selected, 40 skipped by budget; covered transitions are supported |
| Hub to breakables basement | Construction preflight 0.057 ms, asset manifest 0.441 ms, asset wait 0 ms, commit enqueue 4.115 ms, commit-to-first-frame 4.331 ms, cover presentation 191.977 ms; prefetch hit |

The startup profiler explicitly warns that unordered systems may run between
marks: interval names are where time was billed, not attribution. The diagnostic
clock is not process-launch time. A frame spike coinciding with GGRS schedule
construction and image insertion does not identify the cause. Reported image
bytes are pixel-data accounting, not measured total GPU/process residency;
not-yet-drawn images may be useful prefetch. The room transition's very cheap
preflight is not a priority for removal. Do not extrapolate precise savings or
turn these historical figures into a regression gate.

The graph warnings are examples of authoring observations, not a mandate to fix
58 levels. Gate destinations can be assigned dynamically; jumping into an exit
can be intended; grid alignment may be a convention or an actual representation
requirement. Establish the semantics before changing severity or content.

## Campaign measurements (2026-12-07, agent VM)

Release `ambition_game_bin --headless`, run from the repository root on the
agent VM (no GPU; slower than the December 6 desktop). Three runs each,
before and after alternated; medians.

| Measure | Before P1 (`0bfbbf6e0`) | After P1 |
| --- | --- | --- |
| Process start to first frame | 14.7 s (app construction 12.8 s) | 14.8 s: no measurable change |
| Process start through the run-in to the launcher (2000 unthrottled ticks) | 18.9 s | 18.9 s |
| Default launch log | 158 lines | 60 lines |
| Full `app_it` (debug, 6 test threads) | 4197 s, 1373 tests, 25,028 test-seconds | 3969 s, 1373 passed, 23,639 test-seconds |
| Full `app_it` after P2, P4 and the readiness fact (`238544be4`) | | 3955 s, 1370 passed and 1 failed (an unwaived new resource, fixed), 23,552 test-seconds |
| Full `app_it` after P3/P6, the domain declaration and K42–K44 (`23772e1e6`) | | 3901 s, 1367 passed, 0 failed, 23,216 test-seconds |
| Full `app_it` after the 2026-12-08 combat and movement merges (`d7ded5e9a`) | | 3779 s, 1361 passed, 6 failed, 22,484 test-seconds. All six fail on eight newly registered characters whose sprites are not yet published (`content_status.py --lane`: NOT RUN while the sprite renderer is checked out behind its pin) |
| Full `app_it` with the checkouts at their pins and the 22 missing sprites published (`798edf24c`) | | 3742 s, 1367 passed, 0 failed, 22,245 test-seconds |
| Full `app_it` after the routine-lane fixes (`d71ba0731`) | | 3977 s, 1367 passed, 0 failed, 23,590 test-seconds |
| Full `app_it` with the portal recovery and `MatchSeat` baselines recorded (`385a29f37`) | | 3973 s, 1368 passed, 0 failed, 23,567 test-seconds |
| Full `app_it` with the vendored `bevy_ecs` (`c204fa7a5`, since reverted) | | 4772 s, 1366 passed, 0 failed, 28,282 test-seconds (the vendored crate ran simulation slower; see the schedule build below) |
| Full `app_it` after the revert (`ceb8c7aa8`, same mean load 8.05 as the run above) | | 3983 s, 1366 passed, 0 failed, 23,626 test-seconds |
| Full `app_it` after K45 (`200fc324d`, mean load 8.37) | | 3988 s, 1366 passed, 0 failed, 23,661 test-seconds |
| Full `app_it` after the routine-tier lane fixes (`ba192abe0`, mean load 8.25) | | 4012 s, 1366 passed, 0 failed, 23,778 test-seconds |
| Full `app_it` with the published sheet-text pack (`432a1de86`, mean load 8.33) | | 4086 s, 1364 passed, 3 failed, 24,233 test-seconds. The three `gnu_ton_fight` tests fail from `e41968329`, which opens phase 2 with a stomp that moves the player (bisected; fixed in the tests, `d6b7703ba`) |
| Full `app_it` at `d6b7703ba` | | 4039 s, 1359 passed, 8 failed, 23,964 test-seconds. All eight are example projects whose `rules.ron` lacked the `fighter_level` field `7e5554368` made required (fixed, `53668d65a`) |
| Full `app_it` at `43c9c8ec1` (mean load 8.27) | | 3987 s, 1367 passed, 0 failed, 23,655 test-seconds |
| Full `app_it` at `ac5312192`, with the character digest encoded in the background (mean load 8.71) | | 3943 s, 1368 passed, 0 failed, 23,388 test-seconds |
| Debug test boot at `200fc324d` (two runs, three boots each) | | first App 15.29 and 15.54 s; later boots 3.58 to 3.76 s; first update 0.02 s; then 11.7 to 12.3 ms per update |
| Debug test boot (`boot_budget::probe_what_one_boot_costs`, one process) | first App about 20 s; each later boot 3.1 to 4.0 s | first App 14.9 s; each later boot 3.6 to 3.7 s (`346279d8d`) |
| Release launch to title (`--headless-acceptance-cycle`, its `title ready` line: the launcher route ready, no session) | 16.9 s median (17.4, 16.9, 16.8): today's tree with P3/P6's parallel sheet preparation and Yarn precompile reverted, since older binaries refuse today's content | 13.3 s median (13.3, 13.4, 13.3), alternated in one session |
| Release launch to title, P4 alone (`afddb76d8` with and without a one-line patch that builds Ambition's world at registration, as before P4; alternated, three runs each after a warm-up) | 14.40 s median (14.45, 14.38, 14.40) | 13.97 s median (13.97, 14.34, 13.95): the world's LDtk load and room set (about 0.4 s) leave a title-only launch |
| Release launch to title with the published sheet-text pack (`43c9c8ec1`: one binary, with the pack deleted before each "before" run; alternated, three runs each after a warm-up) | 13.43 s median (14.24, 13.43, 13.24) | 5.29 s median (5.46, 5.29, 5.24); app construction 2.37 s, 3.45 s before the first frame |

P1 removed real passes (a second portrait parse, the whole-world audit, the
schedule inventories) but none was where launch time went. A `perf --call-graph
dwarf` sample of the P1 launch attributes the main thread (95% of samples):
the sprite sheet table 35% (`prepare_sheet_table`: RON parse of every sheet
record 16%, part flipbooks and rigged sprites 16%), Yarn compilation 15%
(the string table and the project each run the compiler: 6.4% + 8.6%), the
content pack 10%, Ambition's world preparation 4% (LDtk load and merge), schedule
build 2%, the art-publication selection JSON 2%. Parsing still matters, so P5's
condition holds; demand-driven preparation (P4) is the first lever.

In debug tests, the first App in a process pays about 20 s of one-time
preparation and each later boot to the launcher 3.1 to 4.0 s; 1287 of 1371
timed tests take 3 s or more.

**P4 and the readiness fact (2026-12-07).** Ambition's world is prepared when
its route is selected: a boot to the launcher and a Sanic session never build
it, and entering Ambition's route does (checked on the shell host). Tests,
the headless acceptance drive and the web persona example wait on one fact,
`ambition_app::app::readiness` (route active with none pending, load
barriers settled, reveal gate open, asked-for music begun) under a 120 s
wall-clock ceiling; the frame-count startup budgets are gone. The full
`app_it` moved by 0.4% (23,639 to 23,552 test-seconds): nearly every test
boots Ambition itself, so demand-driven preparation saves them nothing, and
the readiness waits replaced fixed frame counts with waits of about the same
length. Their gain is that a test no longer races asynchronous loading. P2:
two Core FX sheets nothing names (`automaton_explosions`,
`math_sign_wave_vfx`) decode on demand.

**P3 and P6 (2026-12-08).** The older binaries cannot be compared with
today's: they refuse some of today's content (a moveset names a window tag
they do not know) and skip its preparation, so they "launch faster". Every
comparison below alternates two builds of today's tree, three runs each,
medians, release `--headless` on the agent VM.

A DWARF profile of the launch at `c75aa906c` (app construction 14 s of 15 s
to first frame) attributes the main thread: the sprite sheet table 37% (the
RON parse of every sheet record 17.6%, the decode of every part flipbook
17.2%), Yarn compilation 15.7%, the content pack 10.5%, the library snapshot
import 8.4%. Both halves of the sheet table are independent per file and ran
one file at a time; they now run on every core and merge in table order.

| Comparison (each alternated in one session) | Before | After |
| --- | --- | --- |
| Parallel sheet preparation: launch to first frame | 15.3 s | 12.4 s |
| Parallel sheet preparation: launch through 2000 launcher ticks | 19.4 s | 16.4 s |
| Yarn precompile: launch to first frame | 11.1 s | 11.3 s (no change) |
| Yarn precompile: launch through 2000 launcher ticks | 15.2 s | 14.9 s |
| Yarn precompile: direct entry to the hub, 600 ticks | 15.6 s | 14.7 s |
| Yarn precompile: direct entry's first long frames | 358 ms, 187 ms | 319 ms, 194 ms |

The same binary measured 12.4 s and 11.1 s to first frame in two sessions, so
only a pair from one session is a delta.

The first-play hitch (822 ms in the December 6 desktop trace) is about 360 ms
here. Sampled around it, the main thread runs, in order: the Yarn project's
compile (bevy_yarnspinner compiles its project on the first frames), the
route's world preparation (LDtk parse, merge and conversion, which P4 placed
at route selection, about 75 ms of samples), the world fingerprint and the
prepared character registry's mechanics digest (a canonical encode of every
definition), then the hub's navigation graph. The Yarn compile was the largest
part; the game now starts it on its own thread while it launches
(`bevy_yarnspinner::precompile`, our patch), and the project's first frames
find it done. Loading the secondary LDtk worlds in parallel was tried and
reverted: the largest world bounds it and the first frame did not shrink.
The remaining long frames are the world preparation and the two digests,
behind the load cover; they are the next candidates if the hitch matters on
the desktop.

**The schedule build (2026-12-09).** A DWARF profile of today's release
direct entry (`385a29f37` and later) puts the largest single stall in the
App's first update, which the frame census does not report (it skips the
first frame as startup, and Bevy runs `Startup` inside the same update):
building the `Update` schedule took 621 of the 686 main-thread samples
between the first frame and the first spike. Bevy's `DagAnalysis::new`
lists every pair of graph nodes that no path connects, an O(n²) list pushed
one pair at a time, and the schedule build analyzes three graphs this way;
only the flattened graph's list is read (ambiguity detection). A vendored
`bevy_ecs` (commit `6bd90737d`) skipped the list for
the set hierarchy and the set dependency graph and reserved the flattened
graph's list once. The two analyses fell from 347 samples to 34, and the
schedule build from 636 to 330.

| Comparison (same tree, alternated, three runs each) | Before | After |
| --- | --- | --- |
| Debug test boot, each later boot (`probe_what_one_boot_costs`) | 3.51 to 3.75 s (median 3.66) | 3.18 to 3.41 s (median 3.27) |
| Debug test boot, a process's first App | 14.76 to 15.06 s | 14.88 to 15.20 s (no change) |
| Release direct entry, first long frame after the first update | 309 to 320 ms | 354 to 357 ms (not reduced: this frame is session preparation, not the schedule) |

**Reverted the same day.** The patched build ran simulation about 50%
slower. Alone, under light load, two simulation-heavy app tests
(`nikobolt_works_at_his_bench_and_lunches_at_noon`,
`the_bridge_warden_project_is_played_through_by_its_runner`) took 128 s and
138 s with the patch and 81 s and 101 s without it. A byte-identical copy
of the registry source, still vendored, took 128 s and 138 s too, so the
cost is the vendoring, not the change. Cargo compiles a `path` package
incrementally (`build.incremental = true` in `.cargo/config.toml`, which a
`profile.*.package` setting cannot override), and the incremental output
runs slower even at opt-level 3. An explicit `codegen-units = 16` recovered
little (120 s and 132 s). The full `app_it` at `c204fa7a5`, with the patch,
passed in 4772 s, about 800 s more than the 3973 s at `385a29f37`. The
0.4 s saved on each later boot, about 90 s of wall time across a full
`app_it` on six threads, did not pay for that. The schedule-build cost is
real and belongs upstream. The other two vendored crates (`bevy_yarnspinner`,
`bevy_kira_audio`) are compiled the same way; neither runs in the
per-tick simulation.

The two frames the census reports after a direct entry are session
preparation, split among several parts of 40 to 80 ms each with no dominant
one: the route's world preparation (LDtk load and merge), the construction
services' mechanics digest (the prepared character registry's canonical
encode, computed once per process), the world fingerprint (every room spec
serialized to RON, which names the world's identity, so its encoding is not
changed here) and the first room's publication.

**The first long frame (2026-12-09).** A DWARF profile of a release direct
entry (`--headless --direct`) attributes the first frame the census reports,
about 320 ms: the first room's publication 133 samples, nearly all of it the
construction services' mechanics digest (127), which is the prepared
character registry's canonical encode of every definition (113). Then come
Ambition's world preparation (84: LDtk load 44, room conversion 39), the
platformer content preparation (57) and the world fingerprint (39). The
digest was the largest part. It is cached on the registry's shared version,
and the registry is built when the preparation barrier closes, seconds before
the session. The barrier now starts the encode on its own thread
(`PreparedCharacterRegistry::mechanics_digest_in_background`), and the first
room finds it done. The second long frame is the hub's navigation graph
(142 of about 200 samples). An NPC's first navigation query builds it during
a simulation tick, so moving it is a determinism change and is not done here.

| Comparison (release `--headless --direct --headless-ticks 600`, alternated in one session) | Before | After |
| --- | --- | --- |
| First long frame | 330.5, 311.9, 335.5, 313.9 ms (median about 322) | 198.4, 201.4, 194.3, 199.8 ms (median about 199) |
| Second long frame (navigation graph, unchanged) | 177.6 to 201.3 ms | 167.6 to 187.8 ms |
| Launch to title (`--headless-acceptance-cycle`, three runs each) | 5.11 s median | 5.10 s median |

**The sheet texts were file opens (2026-12-09).** Off-CPU time explains what
the on-CPU profiles above did not. A process's first sprite library read opens
every published sheet record: 15,712 RON files (about 62 MB, since each sheet
is published in four tiers), 18,876 `openat` calls at about 1.1 ms each on
the virtiofs checkout. `perf` with frame-pointer call graphs billed that wait
to its callers as "RON parse". Published files are named by their sha256 in
the publication record, so their texts are content-addressed. The library now
keeps the texts a set of digests reads as one pack in the temporary
directory (`published_cache::packed_texts` and `keep_texts`, `879c17749`). A
process whose set has a pack reads one file; one whose set has changed takes
the matching texts from the newest pack and opens only the rest. Four packs
are kept. In debug tests the shared sprite fixture fell from 9.1 s to 2.2 s.
A release launch to title fell from 13.43 s to 5.29 s (table above).

P5 is not run. The cost P3 attributed to parsing was mostly these opens. With
the pack, all of app construction takes 2.37 s, the sheet table included, and
the sheet table already parses on every core. A prepared-metadata format would
remove part of that 2.37 s, and would need its own compiler road and identity
policy.

## Starting point

- `ambition_content_pack::compile` is the common parse, check, resolve, canonicalize, and lower path. Capability owners register schema handlers. It produces `PreparedContentPack`.
- `PreparedContentPack` holds canonical content, required capabilities, schema versions, resolved references, source provenance, a semantic fingerprint, and schema-specific lowered values. The lowered map uses `Arc<dyn Any + Send + Sync>`. Do not serialize this map or use its Rust type identity as the portable format.
- `ambition_content_pack::artifact::ContentArtifact` already provides an envelope with section versions and admission checks. Its current sections contain opaque text payloads. It is **not yet** a serialized, admitted `PreparedContentPack` and does not by itself prove validation.
- `game/ambition_content/src/pack.rs` compiles the shipped content on first selection and shares the result within the process. `compile_pack` uses `AssetsUnchecked` so missing generated art can remain a visible fallback during development. A certified pack must not claim strict binary-asset validation from that mode.
- `game/ambition_content/src/world_preparation.rs::prepare_ambition_world` selects the pack, loads and converts LDtk with `to_room_set`, checks breakable placements, then calls `content_validation::validate_content_graph` and prints both errors and warnings as warnings. It does not refuse for that independent report. The graph checker validates LDtk and calls `to_room_parts`, which validates during conversion. On this successful path: three validations, two conversions. Both currently use the engine vocabulary; the older documented vocabulary difference is no longer present here. Preserve the selected manifest, vocabulary and necessary construction refusals.
- `game/ambition_content/src/provider.rs::AmbitionExperiencePlugin::build` eagerly prepares the world, and `game/ambition_app/src/app/shell_host.rs` installs linked providers for the shell. The launcher label and description also read the selected pack; moving world preparation alone may leave other eager compilation.
- `crates/ambition_sprite_sheet/src/portrait.rs::PortraitSheetRegistry::checked` first parses every manifest to collect errors, then on success invokes `from_baked_table`, which parses again. `baked_sheet_rons.rs::prepare_sheet_table` uses it. Reuse successful parsed values rather than independently verifying their parseability.
- `crates/ambition_dev_tools/src/runtime_census.rs::RuntimeCensusPlugin::build` installs `report_schedule_conditions_census` unconditionally, before reading the existing `AMBITION_PROFILE_CENSUS` enabled state. `game/ambition_app/src/app/sim_resources.rs` also installs a schedule reporter; `crates/ambition_render/src/asset_census.rs` reports image activity. Inspect the actual switches before changing either. Preserve necessary clocks/shared diagnostics; not every census output is necessarily unconditional in every profile.
- `crates/ambition_sprite_sheet/src/fx.rs::FxResidency` distinguishes `Core` (boot, process resident) and `OwnedByCharacter`; the log shows dimension-specific FX requested at boot. Six clearly content-specific sheets in the trace (math sign wave, noodle, dashi/seaweed, grain/pasta, rotelle, temple) sum to about 20.1 MP / 80.4 MB of rounded RGBA pixel accounting. Their actual use/ownership must be traced before changing demand.
- `crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs` owns `NEIGHBOR_PREFETCH_ROOM_BUDGET`; the hub budget warning explicitly describes a correct fallback. `crates/ambition_render/src/asset_census.rs` attributes live image insertion to a frame cost without independent causal timing. Neither successful budget enforcement nor dynamic loading is inherently a fault.
- `docs/planning/engine/content-generation-and-reload.md` records roughly **15 ms** for a cross-content graph check on 2026-10-07. `docs/recipes/validating-a-content-pack.md` records roughly **17 ms** for an older 17-source pack. These are different workloads. Neither is a current full startup cost or proof of a useful cache speedup.

## Work packages (deferred, not an autonomous work order)

These are bounded opportunities, not additional tasks for the current engine
consolidation. A package can be closed independently; recheck the named owners
at promotion, since the current refactor may already remove a path. Do not
reimplement an obsolete fix. Evidence is intentionally lightweight: use existing
profiling, targeted tests or a representative playthrough, not a new ledger,
permanent census, performance gate or exhaustive validation suite.

### P1 — Remove known redundant startup work

- **Portraits:** consolidate `checked` and `from_baked_table` around one parsing
  and indexing operation. Return the registry plus parse diagnostics, or an
  equivalent typed result. Preserve existing duplicate-target/alias/quality
  semantics and the checked caller's candidate rejection until an explicit
  advisory policy is chosen. At the recorded count, a successful 6,600-parse
  path should become approximately 3,300 parses. Show one valid and one malformed
  case using existing tests, and measure the preparation interval if worthwhile.
- **Content graph:** remove the independent whole-world audit from ordinary
  player launch (and examine reload separately). Keep it callable through the
  existing authoring/test tooling; expose a development diagnostic option only
  if useful. Ensure warnings that matter at actual construction/use remain loud.
  The normal path must no longer invoke the audit, not merely suppress printing.
- **LDtk:** the normal successful world preparation should validate/convert at
  most once each, through a single owning lowering operation. When explicit
  graph diagnostics are requested, consume the same prepared room/link result
  and validation findings rather than calling validation and conversion again.
  Check the equivalent reload path for its explicit validate-then-convert pair.
  Keep required-reference, geometry and empty-world semantics; do not create a
  bypass that treats unprepared input as prepared. A representative valid world
  must construct identically, and required invalid input must still fail at its
  owning boundary. No independent whole-world pass just to prove parity at run time.
- **Census:** gate expensive schedule membership/condition enumeration and
  detailed profiling reports on existing opt-in controls. Check the schedule
  and image reporters' installation sites. Default launch should not traverse
  schedules just to print their inventory. Keep the existing diagnostic clock
  or live counters needed by other consumers. Explicit profiling still works.
- **Severity:** make normal neighbour-prefetch budget enforcement informational
  or debug. Change image wording to observed timing, not a claim that every live
  decode caused a stall. Reclassify graph warnings by actual mechanical semantics
  when touched, not by globally downgrading every compiler error. Preserve the
  ability to observe suspicious authored behavior.

**Observable result:** eliminated calls and passes, smaller default log, unchanged
usable launch and content tooling. Compare release launches before/after using
existing measurements; no promised millisecond saving. Small slices may land
separately after authorization.

### P2 — Correct eager asset demand (use the existing residency owner)

Trace the concrete `Core` FX demand and ownership of the six dimension-specific
sheets above. Extend the existing demand/retirement path for a real room,
mechanic, item or emitted-effect owner where character ownership is inadequate;
prefer reuse of existing demand records over a new category per dimension. Core
should mean truly boot-critical/common resident art, not every non-character FX.
An effect introduced dynamically must still work, with defined temporary
presentation while preparation completes. Do not require enumerating every
possible future use before play.

Inspect whether room-preparation prefetch and visual prefetch have different
frontiers, and whether background completion/texture uploads compete with live
room work. Prefer the existing stage-pacing and residency mechanisms in
[asset preparation](asset-preparation-and-residency.md) and [room transition
loading](room-transition-loading.md). Bound speculative work and prioritize active
room demand; do not simply preload all art before revealing gameplay. New CPU,
GPU or memory budgeting machinery is conditional on a measured need.

**Observable result:** title and unrelated Sanic entry do not request identified
non-core noodle/math sheets; verify a real consumer still displays its effect
on demand. Compare early requested/decoded pixels, frame spikes and room-entry
latency on the same route. The ~80 MB trace subset is an opportunity size, not
an assertion that all can be eliminated or a target for the entire memory pool.
Do not use "never drawn" as a blanket removal criterion.

### P3 — Attribute remaining latency

A focused investigation, not an infrastructure project. Use existing
`StartupProfiler` and Tracy `plugin build` zones; add temporary narrow spans
only if attribution is missing. Record build/profile, options, selected
experience, hardware and comparable content selection. Use a few repeated
release launches (e.g. three) with filesystem cache state identified. Start on
maintainer desktop; check a constrained target (Android/Steam Deck) before
making portability or broad performance claims. Compare diagnostic-off runs
with opt-in instrumented runs where the instrumentation affects cost.

Measure process launch to interactive title, selection to first controllable
frame, direct-entry time, and early-frame worst stalls. Do not confuse startup
marks with these player-facing endpoints. Attribute library snapshot capture,
sheet/portrait/rig parsing, pack compilation and LDtk conversion, plugin build,
Yarn compilation, schedule initialization and asset/device materialization as
separate costs. Preserve enough evidence to select work; a brief dated result
in existing measurements is enough. If preparation is already cheap after P1,
do not invest in serialization merely because it is architecturally possible.

### P4 — Defer experience data preparation

Start from `AmbitionExperiencePlugin::build` and shell provider declaration.
Keep lightweight launcher metadata and capability installation separate from
expensive data preparation. Use the existing prepared-session/activation path
and immutable provider-owned generation; do not create another loader, alternate
constructor, or requirement to dynamically uninstall Bevy systems. Identify
what must be present for registration versus what only the selected route needs.
Resolve content changes using the existing generation/reload contract; reuse
unchanged prepared data on re-entry rather than recompiling on each activation.
Optional prefetch must not starve the menu or selected experience.

**Observable result:** title-only and Sanic selection do not convert Ambition's
world or compile unrelated quest/world data. Ambition selection and direct
entry prepare once and reach controllable play; a subsequent unchanged selection
reuses the result. Compare total launch-to-play and selection latency, not just
moving a wait behind a different screen. Broader dynamic system installation is
an open design question, not a requirement of this package.

### P5 — Portable prepared metadata pilot (conditional)

After P1/P3, select one expensive, portable pure-data family. Sprite/portrait
metadata is a candidate because of the manifest count; choose based on measured
remaining cost. Consider prepared sheet/rig records rather than serializing
Bevy handles, callbacks or App state. Yarn compilation is a possible later
experiment only if its existing dependency supports reuse cleanly. Reuse the
existing `ContentArtifact` or domain-owned format and one compiler; compare
source preparation to a packaged artifact decode/hydrate in a fresh process.
Preserve actual mechanical content identity, authored diagnostics and ordinary
compatibility/resource bounds. Keep source-based development and changed/mod
content on the same compiler road. No full-world byte hashing per ordinary
launch solely to certify shipped content.

**Decision/observable result:** lower real player-facing preparation time on
comparable release launches, with same semantic results and reasonable artifact
size/build cost. Stop after the pilot if the benefit does not justify complexity.
The candidate representation/trust details below apply only if this slice is
selected; not all metadata is mechanical content or needs the same identity policy.

### P6 — Attribute and reduce the first simulation hitch

The 822 ms first-play frame occurs near initial `GgrsSchedule` construction and
asset completion; neither is a proven dominant cause. Trace first schedule
initialization/analysis, rollback setup and first tick, session publication,
asset inserts/uploads and any concurrent speculative work. Use existing Tracy
and timing diagnostics; do not reduce system counts as an end in themselves.
If duplicate schedule edges or repeated construction dominate, simplify that
owner. If asset work dominates, reuse P2's demand/pacing work. If work is genuinely
necessary, keep it off the interactive path where practical without changing
simulation authority or merely hiding it behind a longer cover.

**Observable result:** comparable entry runs identify the dominant cause and,
for a selected remedy, reduce early long-frame latency without harming reveal,
rollback or total launch-to-control time. If the hitch no longer reproduces,
record that and stop rather than invent a fix.

## Conditional prepared-artifact design

The rest of this page retains the earlier artifact proposal as reference for P5
and possible follow-on work. It is not a commitment to implement the complete
protocol or to certify advisory diagnostics as admission invariants.

## The proposed path

```text
Authored sources + declared dependencies + schema/compiler identity
                             |
                  ONE owning compiler
         parse -> validate -> resolve -> lower
                             |
                portable prepared artifact
       canonical sections + provenance + dependency seal
                             |
            release package or local content cache
                             |
               cheap runtime admission
       integrity + compatibility + resource bounds
                             |
         schema-owned hydration -> prepared generation
                             |
          existing candidate readiness/publication
```

The compiler and runtime may live in different processes. The artifact must not require the same process, allocator, or Rust `TypeId`. The host may still refuse it if the selected providers, installed capabilities, schema versions, or active-session facts do not meet its requirements.

## Trust model: what the certificate proves

Call an artifact **prevalidated** only when the runtime has a trusted way to bind it to the exact validator result and all inputs that result used.

- **Release bundle:** The package builder validates the inputs and seals the generated bytes in the shipped package manifest. The trusted package/build boundary establishes that the artifact is the output of that validation. A cryptographic digest detects changed bytes; the host must have a trusted expected digest or authenticated manifest. A digest stored beside arbitrary untrusted bytes is not a trust anchor.
- **Local development cache:** The compiler writes a result under an exact cache key derived from input bytes, declared dependencies, schema/compiler identity, and relevant preparation policy. On reuse, check the key and recheck changed input/dependency bytes. Use atomic write/rename, refuse partial entries, and detect an interrupted or stale build. The local cache is a performance aid, not a security boundary against a hostile local writer.
- **External pack or mod:** A pack-provided "valid" marker is not enough. Validate normally unless a recognized trusted publisher or local compiler result authenticates both the artifact and its validation context. A signature scheme is optional future work; do not require it to support ordinary local authoring.

The current 64-bit semantic `ContentFingerprint` tracks content identity. It is not a collision-resistant security digest. For the artifact's byte integrity or a source-byte cache key, choose a collision-resistant digest such as SHA-256 or BLAKE3. State its purpose. Do not confuse semantic sameness with byte provenance.

**Certificate fields (candidate):** artifact format and section versions; source byte digests and source declarations; transitive external dependency digests; schema/validator revision or compatible semantic revision; compiler protocol version; target preparation profile; required capabilities and ports; canonical mechanical identity; asset-check policy (`unchecked`, `advisory`, or `strict`); prepared section digests; optional source-qualified diagnostics. Keep timestamps and absolute developer paths outside the mechanical identity.

A cached result is valid only for the checks it performed. For example, strict file-existence checks do not certify future GPU uploads or that an audio device can play a file. A content graph checked against one LDtk project and character catalog does not certify a different project or catalog.

## Reuse existing Rust packages, not a new serialization stack

These are **candidates to assess after the execution gate opens**, not approved new dependencies. Check the actual workspace and locks at that time. The 2026-10-16 source snapshot already has `serde` 1.x, `bincode` 1.3.3, `blake3` 1.8.7, and `sha2` 0.10.9 in `Cargo.lock`. Use the existing `ContentArtifact` and schema-owned validators first.

| Option | Useful role | Caution |
| --- | --- | --- |
| **Existing** [`serde`](https://docs.rs/serde/latest/serde/), [`bincode` 1.x](https://docs.rs/bincode/1.3.3/bincode/) | Encode typed, schema-owned prepared sections without inventing a new codec. | An explicitly versioned outer envelope and stable data schema are still required. Serialized Rust structs are not automatically a durable file format. |
| **Existing** [`blake3`](https://docs.rs/blake3/latest/blake3/) or [`sha2`](https://docs.rs/sha2/latest/sha2/) | Hash exact source bytes, dependencies, and artifact sections. | A hash stored by the untrusted pack itself is **not** proof that the owning validators ran. The expected digest must come from a trusted build or cache context. |
| [`postcard` 1.x](https://docs.rs/postcard/latest/postcard/) | Small Serde binary encoding with a documented stable wire format. | Compare it to existing `bincode` on real domain data; avoid adding a second format without a measured benefit. |
| [`rkyv` 0.8](https://docs.rs/rkyv/latest/rkyv/) | Archived data with possible zero-copy reads and built-in byte validation. | Higher complexity and separate archive layout/version rules. Use checked access and bounds for untrusted bytes, not `access_unchecked`. Never equate byte validity with content semantics or certificate trust. |
| [`zstd`](https://docs.rs/zstd/latest/zstd/) | Optional compression when release artifact size or I/O is material. | Decode and allocation also cost time. Set strict decoded-size limits; do not add compression by default. |

The default candidate is **existing domain codecs + Serde/bincode + an existing hash crate**. Compare `postcard` or `rkyv` only against a reproducible baseline with real prepared data and explicit compatibility checks. The goal is faster admission, not a new generic cache or package manager.

## Representation and ownership

1. **One validator implementation.** Keep schema validators with their capability owners. Both the source compiler and the prevalidated path must agree on accepted semantics. Do not create a second "quick validator" with looser rules.
2. **One portable IR.** Extend `ContentArtifact` or its domain-owned sections with codecs for canonical, validated values. Only serialize pure domain data. Keep Bevy entities, handles, closures, `Any`, installed executable callbacks, and device resources out of the artifact.
3. **One lowering authority.** Where a prepared value is portable, the schema can encode and hydrate it. Where it is not, encode the checked input to that stage and perform a bounded, deterministic bind/materialization step after admission. Do not maintain independent parsing of authored source in the runtime.
4. **Explicit required sections.** Extend admission to distinguish required from ignorable optional sections. Fail closed for a required unknown section. The current envelope's ability to carry an unknown section does not imply that a host can silently omit one that changes gameplay.
5. **Bounded inputs.** Bound artifact bytes, section count, section sizes, nesting, strings, and resource claims before allocating expensive objects. Deserialize with ordinary safe checks; never use unchecked zero-copy access to untrusted bytes.
6. **App-local hydration.** An artifact has stable provider/content IDs, not process-global installed handles. Resolve installed services and bind them within the selected App/experience.
7. **One publication road.** Hydration yields an existing prepared candidate. Session activation, retained foreign registry entries, save compatibility, ready-state gates, cancellation, and rollback generation pinning still use the current content transaction.
8. **No binary payload fiction.** A metadata certificate must not assert that ignored sprite, SFX, or music outputs exist or decode. Keep their strict packaging validation, source digests when relevant, and runtime residency/readiness checks on their existing roads.

## Possible artifact follow-on (not scheduled)

If the pilot justifies the cost, extend the portable representation to other
measured families, using versioned domain-owned codecs and the same prepared
candidate publication. Test a real cross-reference-heavy family before extending
to the complete shipped pack. Release packaging may establish byte integrity at
the package/build or installation boundary. Ordinary startup checks required
format, resource bounds and compatibility and hydrates through normal admission;
it need not independently rehash and audit the entire package. Preserve the
active generation when a required candidate cannot be read or is incompatible.
Do not equate an ignored asset with a validated binary payload.

Development can recompile from local authored source on a cache miss. Add
incremental disk reuse only if measurements justify it; derive invalidation
from existing content-generation dependencies rather than introducing a second
graph. Do not publish partial candidates or create a general cache manager to
avoid a cheap local check.

## Invalidation and admission examples

| Change or condition | Required response |
| --- | --- |
| Source whitespace changes only | A source-byte cache key changes; recompilation may prove the same semantic fingerprint. Never assume byte equality from semantic equality. |
| Authored value or reference changes | Prepare the affected dependency closure before publication; retain required checks and advisory diagnostics according to their actual semantics. |
| Schema/validator behavior changes without a format change | Invalidate results unless explicit semantic compatibility has been established. |
| LDtk world, character catalog, or music registry changes | Invalidate any relied-upon judgment that read it; advisory authoring reports need not be regenerated at ordinary launch. |
| A required capability or section version is absent | Refuse hydration/activation, even if byte hashes match. |
| Installed runtime services or save state change | Recheck runtime admission; a prior static certificate cannot authorize the new state. |
| Generated image/audio changes or is missing | Check the proper asset policy and materialization/readiness; do not reuse an unchecked asset claim as a strict claim. |
| A source watcher sees a partial write | Keep the active generation; accept only a complete validated candidate. |
| Two different Apps select different providers | Resolve and hydrate per App; no process-global "validated" singleton for both. |

## Artifact-specific evidence (only if the pilot/follow-on proceeds)

- **Parity:** A full source compile and a verified-artifact hydrate produce the same typed prepared facts and the same gameplay-relevant content identity. The tested domains include real references, not just an empty fixture.
- **Admission:** Required incompatible sections, unsupported required capabilities, unsafe resource claims, or a candidate whose mechanical identity cannot be established must not reach publication. For a cache or package boundary, demonstrate appropriate changed-input/integrity handling; do not impose full rehashing on normal launch. Advisory diagnostics do not invalidate an otherwise usable prepared value.
- **Asset policy:** `AssetsUnchecked` cannot become "strict" by serialization. A missing binary remains diagnosable and cannot be hidden by a cached metadata verdict.
- **Lifecycle:** Rejected reloads leave the old generation active. A second App and a sequential provider switch cannot inherit a first App's hydrated handles or content.
- **Replay:** The exact admitted mechanical identity is pinned with the generation used for replay and restore. A certificate does not authorize cross-generation migration.
- **Measurement:** Record cold/warm startup, reload, decode/hydrate overhead, artifact size, and cache hit rates. Show a reproducible improvement on a real target before enabling a more complex cache by default.
- **Build and license:** Generated artifacts remain reproducible from authored inputs. Do not check in large generated payloads only to make the fast path work.

## Open questions at promotion

- Which target and cold-start budget actually motivate the change?
- Which schema families contain values that can be serialized without losing their meaning? Which require runtime rebinding?
- Does the existing RON envelope remain suitable for fast hydration, or should its versioned sections use a compact binary encoding? Measure both before choosing.
- How should publisher trust work for optional third-party packs? No signing service is needed for the first local/release implementation.
- When are cross-content dependencies captured: during pack compilation, world preparation, or the existing candidate gate? Preserve one owner for each rule.

**Priority rule:** P1 through P6 and the artifact follow-on, **including the
portrait, LDtk, and diagnostic cleanup**, stay deferred under the original
execution gate. A measured cost, a release need, or a seemingly safe cleanup
does not authorize work. Only an explicit maintainer request for this proposal
or literal exhaustion of all other `docs/planning` queue work can authorize
implementation. This hold does not prohibit the current independent consolidation
from eliminating checks made redundant by its own changes. Do not expand that
campaign into this startup plan. After authorization, prefer P1 and the bounded
P2/P3 investigations; select P4--P6 on current evidence. Do not make them a
mandatory linear program, and do not add new guards to police this plan.
