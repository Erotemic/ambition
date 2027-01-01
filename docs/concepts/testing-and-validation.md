---
id: testing-and-validation
aliases: []
status: current
authority: durable-concept
last_verified: 2026-10-02
implemented_by:
  - scripts/run_tests.py
  - run_tests.sh
  - crates/ambition_sim_harness
  - tests/ambition_workspace_policy
---

# Testing and validation

Use the cheapest check that can reveal an important defect in the change.
Use assembled-game or playable acceptance when integration or feel is the
question; small implementation details often need no permanent test.

## Production admission is not an authoring audit

[ADR 0040](../adr/0040-correctness-by-construction-and-permissive-composition.md)
separates mechanical invariants from designer expectations. Prefer a typed
construction result and cheap local checks over independent repeated audits.
Validate new inputs at their owner; reuse unchanged prepared results. Advisory
findings should be visible and nonfatal where meaningful execution remains
possible; strict authoring and packaging checks may reject those same findings
without introducing a second compiler. Expected fallback and budget behavior
are not inherently warnings. Preserve required compatibility and transactional
checks. Remove redundant tests and detectors when their concerns are genuinely
made impossible, not just because a future design is intended to do so.

## A check must pay for its time

Jon, 2027-01-01. Agents add checks because they can. This is a game: if a sprite
looks good, it is correct. Before you add a check, a digest, a recorded input or a
stale reason:

1. Multiply its time by all the things that it runs on. 30 seconds for one sprite
   is more than two days for the cast of 6,777.
2. Name a defect that occurred, or that a player would see, and that no cheaper
   check finds. "It is possible" is not a defect. If you cannot name one, do not
   add the check.
3. Count what a false alarm costs. A stale key that is too wide makes the cast
   render again for the same pictures.

Art is stale when its own sources change. It is not stale because of another
machine, Python, package, font or operating system. Recorded versions are notes:
nothing compares them, and it must take no measurable time to record them. If an
order can change between versions, sort it; do not record the version.

The mistake that made this rule: each sprite recorded all installed packages
(`pytest` also) and a digest of each font on the disk. A second computer then saw
all 6,771 sprites as stale.

## Canonical front door

```bash
./run_tests.sh
```

The runner executes the default workspace suite. It deliberately does not use
workspace-wide `--all-features`, which would mix incompatible platform/device
feature sets.

⛔ **The default run does not cover feature-hidden tests.** Tests behind
`#[cfg(feature = "...")]` run only in the feature-union job of the exhaustive
plan. The runner's coverage footer states the count.
`python3 scripts/measure/feature_gated_tests.py` prints the per-crate figure, and
`--verify <crate>` asks cargo for the exact pair.

**The routine check of a change is `./run_tests.sh --changed`.** It runs the
tests the change since `origin/main` (commits, edits and new files) selects:

- the changed crates and every crate that depends on them, their unit tests and
  integration binaries;
- the `app_it` modules whose source names a changed crate (directly, through
  an umbrella's alias, or through a crate that re-exports it), plus a smoke
  set of cheap modules;
- for a submodule or tool path, the crates that link into it or name it in a
  string.

A change it cannot place (the workspace manifest or lock, the app crate,
`app_it`'s `tests/common`, an unknown path) runs the default plan.
`python3 scripts/select_tests.py` prints the selection and why each part is in
it (`--paths a b` for a hypothetical change). The selection is read from the
manifests and sources (`scripts/lib/test_selection.py`); nobody keeps a list
of paths. It leaves the slow tier, doctests, clippy and the slower Python
checkers to the default plan, which runs at a handoff or milestone. It skips
the routine tier (`scripts/baselines/routine_skip.txt`, tests of 10 s or
more); a change that reaches more than half the workspace's crates skips the
wide tier instead (`routine_skip_wide.txt`, 6 s or more), so that check also
stays under 20 minutes with its rebuild.

Useful modes:

```bash
./run_tests.sh --changed              # the routine check of this checkout's change
./run_tests.sh --list                 # inspect the generated job plan
./run_tests.sh -p ambition_platformer2d_world      # restrict to an owning crate
./run_tests.sh -k room_transition     # libtest name substring across jobs
./run_tests.sh --heavy                # ignored (probes, dev checks skipped; serial) + acceptance cycles
./run_tests.sh -- --nocapture         # forward args to libtest
```

Unknown packages and empty selections are errors.

## Validation ladder

1. **Pure/local invariant** — unit/property test in the owning module or crate.
2. **Domain ECS behavior** — owner plugin/system test with realistic resources.
3. **Cross-domain assembly** — provider/runtime/harness or `ambition_app` test.
4. **Headless scenario** — step the real simulation, replay, or room flow.
5. **Visible/device acceptance** — only for visual feel, focus, layout, audio
   device behavior, packaging, or performance.

This is a menu of verification tools, not a sequence every change must run.
Choose the level that can falsify the meaningful claim. Gameplay and presentation
changes may need a playable witness; a unit test cannot substitute for it.

## Validation states and cadence

Maintainer ruling (2026-10-03, Q59). A gate has three outcomes, and evidence
keeps them apart:

```text
PASS
FAIL
NOT RUN   — either "not required at this boundary" or "required before this
            handoff/merge/release"
```

Never record a lane that did not run as PASS or as FAIL. `NOT RUN` does not mean
"stop and run it now". Each lane has a cadence:

- a cheap focused check for the current change: run it often;
- the large workspace or integration suite: at a milestone, before handoff or
  merge, or on a schedule;
- expensive broad validation: nightly or scheduled; repair what it finds;
- a gate that the current edit cannot affect: it may stay `NOT RUN`.

A gate blocks only where its policy requires it at the current boundary. Do not
run a long suite after each of N edits to keep every receipt green: that costs
implementation time and buys no correctness.

Which lane belongs to which boundary. The path rules have one owner each; this
list only says when to ask them:

| Boundary | Run | Owner of the rule |
| --- | --- | --- |
| During implementation | The cheapest relevant check, when the changed behavior warrants it | [cheapest sufficient check](../recipes/cheapest-sufficient-check.md#the-matrix) |
| Push | `./run_tests.sh --changed`, and `python3 scripts/required_checks.py` for relevant outstanding coverage | `scripts/lib/test_selection.py`; `scripts/required_checks.py` reports but does not block the push (Q166) |
| Handoff or milestone | Focused acceptance plus the default plan when justified by integration scope or requested by the maintainer | `scripts/run_tests.py`; its footer names what the plan does not cover |
| Release, or a change to features, an SDK surface or the web path | `./run_tests.sh --run-everything-you-probably-dont-need-this` | the same footer |

At a push, `required_checks.py` requires the union feature job for a change to
the feature wiring of a manifest, and names it as `NOT RUN, not required at this
boundary` for a change whose dependent crates hide tests behind features.

A change to prose or pictures only (`.md`, `.png`, `.svg`, `.txt`) requires no
check.

## What to test

Prefer invariants and properties over tuned values:

- actor/controller parity and one-path execution;
- covariance under gravity/reference-frame changes;
- no tunneling / no partial transactional commit;
- deterministic registration, ordering, replay, and reconstruction;
- provider/session isolation;
- prompt/gameplay resolution agreement;
- headless/visible authoritative-state agreement.

Replay hashes and snapshot bytes are canaries. Re-baseline them when an intended
pre-release semantic change preserves the real invariants.

### Make the result mean something

- **Ask which question was answered.** A pipe can return the exit status of
  `grep`, and a pattern can accept `9/10`. Name the value that you accept. An
  empty result is a refusal, not a pass.
- **A migration needs two halves.** Count that the old road is gone, and show
  that the new owner gives the same answer. The count alone is also met when
  the new road is broken.
- **An equality test needs a partner.** A function that always returns one value
  passes `f(a) == f(b)`. Add a case with different inputs and different results.
- **Name the subject.** Do not take it from `query.iter().next()`: the order is
  an accident of storage. Keep its `Entity` or its `SimId`.
- Let the instrument set a threshold. Do not guess it.

### What a committed test is for

Verifying a change and committing a test are two different acts. Verify
thoroughly; commit a test only when it will keep earning its cost. Every
committed test is paid for on every run and at every intentional change it
has to be updated for. Agents write tests cheaply, so the suite grows unless
each one is chosen (2026-12-04: [the rationalization](../planning/test-suite-rationalization.md)
removed hundreds that had outlived their use).

| Kind | What it is | Commit it? |
|---|---|---|
| Permanent regression test | Guards a contract that matters and can break again: an engine invariant, a fixed correctness bug, persistence, rollback, multiplayer. | Yes, at the narrowest boundary that shows the defect. |
| Representative integration test | Shows that the parts compose in the shipped app, for one capability. | One per capability, not one per feature that uses it. |
| Temporary development witness | Shows that the feature you are building works while you build it. | Usually no. Keep it only if it becomes a regression test above. |
| Diagnostic reproduction | Prints or bisects one problem. | No; the commit message or owner doc records the answer. Keep a failing reproduction of an open defect only while the defect is open, beside its queue row. |
| Exploratory playthrough | Plays a stretch of the game to see that it holds together. | No. Run it, look at it, keep the tool or the script, not a test. |
| Performance or visual artifact | Measures a cost or captures a picture. | No; a measurement script or a capture. |

Rules that follow from it:

- **Test a capability where it lives.** A rule of combat is tested in
  `ambition_combat`, a rule of rollback with the rollback host. A feature that
  uses the rule does not test the rule again through the whole app.
- **A new feature does not bring a set of full-app tests.** One
  representative test of a new capability is enough; content that uses an
  existing capability needs none.
- **Do not pin what is tuned.** Authored positions, timings, poses, damage
  numbers, and one boss's or one fighter's moves change with ordinary work and
  are seen at once in play. They are not contracts.
- **A test of content asks a question about all of it.** "Every shipped boss
  wakes in its room" is one test; "the T-rex stomps at 40 % health" is not a
  test.
- **A guard enforces a present-day invariant**, not the history of how the
  code got there.

### Not every check belongs in the suite

Maintainer direction (2026-11-10): tests are not bad, but not everything needs
to become a test that runs in the full suite, especially when the behaviour is
marginal. A suite that takes hours hinders more than it helps.

- **Check once, keep only what earns its place.** Verifying a change by running
  something (a probe, a one-off scenario, a control, a poison) does not oblige
  you to keep it. Keep a test in the default suite when it guards behaviour
  that matters and could plausibly break again; leave a one-off check in the
  commit message or the owner doc.
- **Weigh the cost.** An `ambition_app` test can require expensive app setup.
  Prefer one meaningful scenario over near-duplicates; keep a unit test only
  when it establishes an important invariant more cheaply.
- **Measurements and controls are not suite members.** A print-only measurement
  is an ignored `probe_*`. A control that proved a witness could fail once
  needs no permanent slot unless the witness's premise is fragile.
- **Marginal behaviour gets no test.** Tuned values, presentation details and
  one-step glue are settled by reading and running the game, not pinned.
- **A check of one subject is a dev check.** A test that walks or plays one
  part of the content (one world's rooms, one scene), or that repeats a suite
  test in a second composition, goes to `game/ambition_app/tests/dev_checks/`
  with `#[ignore = "dev check: <when to run it>"]`. It compiles with the suite,
  and you run it when you change its subject:
  `./run_tests.sh -p ambition_app -k dev_checks::<module> -- --ignored`. No
  lane runs it, `--heavy` included. Its `mod.rs` lists when to run each.
- **Unit tests and `app_it` run under libtest.** nextest starts a process for
  each test, and each process loads the shared content and art again (about
  8 s); `run_tests.py` runs each crate's unit tests, and `app_it`, in one
  libtest process, and nextest runs the other binaries.
- **Watch the cost.** `run_tests.py` records the time of each test it runs in
  `dev/ambition_dev_measurements/test_cost.jsonl`;
  `scripts/measure/test_cost_report.py` shows the costliest modules and tests
  and what grew since an earlier run.
- **Run the cheapest sufficient lane.** Run the tests that can see the change
  ([cheapest sufficient check](../recipes/cheapest-sufficient-check.md#the-matrix));
  the full suite belongs at a milestone, not at every edit.

A passing check is useful only if it exercised the relevant code and could
have failed for the defect at issue. The `AGENTS.md` section "Avoid bullshit
guardrails" also governs reviews: verification does not require turning each
probe, source-text scan, or process rule into a permanent test.
[`checks-that-did-not-run.md`](../recipes/checks-that-did-not-run.md) is the
doctrine: a check that never executed, a check that executed and could not fail,
a guard whose source-text anchor a formatter or a language rule can silently
change, and a guard that is perfectly sound about a subject nothing reads. The
four print the same green and want four different fixes.

### A failure that occurs only with other tests

`app_it` runs its tests as threads of one process, so process-global state is a channel between them.

- Do not add a retry.
- Look at the globals of the test before you look at the subject.
- Read the failure text first. Two tests that panic at the same source line are one deterministic fault.
- A pass alone says nothing about a run with other tests.
- Size the number of repeats from the failure rate. A fault in 5 of 20 runs needs about 25 clean runs.

### Shared test fixtures

`Platformer2dSimHarness` (`crates/ambition_sim_harness`) gives an engine and session fixture. Do not build that layer
again.

- A fixture installs production plugins. It does not replace the behaviour under test.
- A minimal fixture installs only what its name says, so a test can leave out a consumer.
- Control the time, the ids, the provider order and the random sources.
- Keep `update`, the fixed schedules and the application of commands separate.
- Report the unexpected state, not only `left != right`.
- Use no global mutable state and no game name in a generic fixture.

## Current integration layout

App-level integration tests are aggregated under the `ambition_app` integration
surface (including the `app_it` binary). Do not invent old standalone `--test`
target names from historical docs. Use `-k` through the runner unless you have
confirmed an exact current Cargo target:

```bash
python scripts/agent_query.py tests "<behavior>"
./run_tests.sh -p ambition_app -k <substring>
```

## Non-Rust checks

Use focused checks when relevant:

```bash
python scripts/checks/check_doc_links.py
python scripts/generate_agent_index.py
PYTHONPATH=tools/ambition_ldtk_tools python -m ambition_ldtk_tools validate <world.ldtk>
```

Other checks that a change often owes (in `scripts/checks/` unless the row gives
a path):

| check | when you owe it |
|---|---|
| `check_absence_contracts.py` | any carve; the architectural absence contracts, including the capability-footprint ratchet |
| `check_planning_citations.py` | any commit that MOVES a file a planning doc cites |
| `check_no_warnings.py` | before a tip: warnings are CI-red under `-D warnings` and the per-crate runs do not see them |
| `scripts/measure/feature_gated_tests.py` | to see what a green default run was silent about |
| `check_disk_headroom.py` | already wired into the runner |

Use the checks that bear on the change. Inspect `./run_tests.sh --list`
when a full lane is justified; otherwise keep verification targeted.

Formatting is useful but not a correctness oracle. A patch should not be blocked
solely because formatting tooling is unavailable when behavior/invariants are
otherwise validated.
