# Agent-scale verification, test selection, and integration

**Checked:** 2026-12-04 against World of ClaudeCraft `main` at
[`d2b91e0884cb269422c28d0b42d2a30a01de130a`](https://github.com/levy-street/world-of-claudecraft/commit/d2b91e0884cb269422c28d0b42d2a30a01de130a)
(2026-11-16), including the documented QA contract, implementation of the
selector and shadow validator, and the checked-in workflow definitions.
Companion to [sustained agent-native game development](sustained-agent-native-game-development.md).

## The Ambition question

How can many coding agents obtain inexpensive and trustworthy verification of
ordinary changes without allowing a growing corpus of expensive integration
tests to dominate development, or allowing agents to declare a change good
because the relevant check silently did not run?

Ambition already has the appropriate policy vocabulary:
[testing and validation](../concepts/testing-and-validation.md),
[test placement](../concepts/test-placement.md),
[cheapest sufficient check](../recipes/cheapest-sufficient-check.md),
[architecture guardrails](../architecture/architecture-boundaries.md), and
[agent worktrees](../tools/agent-worktrees.md). The 2026-12-04 snapshot has a
shared test runner (`scripts/run_tests.py`), path-sensitive required-check
reporting (`scripts/required_checks.py`), measured slow-test exclusions and
content-specific dev checks. Timing evidence lives in the separate measurements
repository (`dev/ambition_dev_measurements/`), rather than being guessed from
source. The existing doctrine already distinguishes permanent regression tests
from one-off witnesses. This comparison concerns how to make the system enforce
and measure useful verification at scale, not a proposal to replace that doctrine.

## 1. The external gate architecture

World of ClaudeCraft separates developer feedback, submission admission,
merge readiness and full-suite surveillance. Its [QA gate document][qa] names
these boundaries; the checked-in [CI][ci] and [nightly][nightly] definitions
corroborate the workflow structure.

| Boundary | External practice | Ambition design pressure |
| --- | --- | --- |
| Agent turn end | Very cheap diff checks for selected forbidden constructs and development leftovers | A useful invariant must be cheap enough to check repeatedly; do not run the app for source lint |
| Push | Deterministic pre-push checks | Identify relevant evidence; existing Ambition Q166 reporting is not a push-blocking gate |
| Edit loop | Focused test selection and incremental type checks | Keep the default development action focused on the affected owner |
| Ready to merge | Full categories of non-test checks, with a selected test set when safe | Do not equate a narrow test selection with omitting unrelated verification categories indiscriminately |
| Merge candidate | Full PR-tier tests on the candidate integrated tree through merge-group CI | An individual change passing against an earlier base does not establish integration health |
| Nightly | Full suite and deeper balance/browser checks, with issue-based alerting | Keep a responsible owner and actionable evidence when a deferred check fails |

The local `gate:fast` is not the external project's merge bar. Its
`node scripts/gate_select.mjs` is documented as the local merge-readiness bar;
`npm run gate` is a broader execution of every test file. Its full non-test
checks include type/build, generated-data freshness, asset/audio validation and
browser checks as appropriate. See [QA gate][qa] and
[selector entry point][select]. These are project-specific choices; Ambition
should continue to use the cheapest relevant categories for each boundary.

There is also a substantive difference in integration topology. The external
[merge queue document][queue] describes queued verification against the merged
candidate, but distinguishes documentation from administrative configuration
and rollout. We checked the workflow trigger and routing, not live rulesets or
actual queue availability. Ambition may deliberately use a shared working tree
and a permissive push policy. Do not introduce mandatory worktrees or GitHub
branch protection by implication. The transferable goal is a known tested tree,
visible integration failures, and explicit responsibility for repairing them.

## 2. Dependency-aware selection must account for invisible edges

The most directly reusable design is the distinction between graph-visible and
graph-invisible test dependencies. World of ClaudeCraft uses Vitest's static
import analysis, supplemented by an independently computed always-run floor.
The [`test_visibility.mjs` classifier][visibility] identifies three cases:

- `graph`: ordinary import-based dependencies;
- `blind`: a test reaches external data/code without importing the application
  source that would connect it to a changed path;
- `partial`: it imports some source but also reads other inputs outside that
  graph, so selection may appear to work while missing some relevant changes.

Both latter categories enter the always-run floor. The classifier examines
source patterns for file reads, directory walks, asset existence checks,
subprocesses, dynamic resolution and related cases. The project explicitly
acknowledges that the patterns are an approximation rather than a completeness
proof. Over-selection is an acceptable cost; under-selection can be a silent
correctness failure. See the [classifier source][visibility] and
[selective gate rationale][qa].

The [plan builder][plan] and [gate implementation][select] widen to full tests
on changes they cannot safely classify, including dependency/configuration or
shared-harness changes, and guard against implausibly small discovered floors.
Generated artifacts can have explicit treatment when their dependency graph
and independent freshness checks justify it. A missing base or failed diff is
not evidence of an empty change. The CI path also widens for workflow/selection
changes and deleted or renamed source paths; merge-group runs use full mode.
See the [CI definition][ci] and [QA specification][qa].

### Application to Ambition

`cargo metadata` reverse dependencies are a useful starting graph, not a
complete selector. Ambition's runtime composition, content preparation, scripts,
assets and generated publications introduce dependencies beyond Rust imports.
A single `app_it` binary also means Cargo's crate graph cannot automatically
resolve every behavioral dependency at the individual test level.

A plausible selection pipeline is:

```text
identify comparison tree and changed source/content paths
  -> resolve owning crates and reverse crate dependencies
  -> resolve affected provider/content/host composition and feature contracts
  -> add changed tests and relevant cross-domain witnesses
  -> include tests with unclassified dependencies conservatively
  -> execute a named plan and report reasons + exclusions
  -> widen or refuse admission if evidence is incomplete
```

Prefer using existing package/feature metadata, prepared-content provenance and
`required_checks.py`'s known path rules before adding another permanent registry.
Do not try to reconstruct all ECS system effects from the names of functions.
Tests that assemble a provider, read an arbitrary file, invoke a subprocess or
register runtime systems can have broad dependencies. A targeted selector for
`app_it` needs a defensible coverage model or a conservative fallback, not a
large list of optimistic name-prefix guesses.

Explicitly consider tests hidden behind Cargo features, the external-consumer
fixture, provider submodule changes, asset and map preparation, rollback
registration and schema changes, test-harness changes, build scripts and
removed/renamed modules. The observed external classifier is a useful precedent
for the *kind of failure* to guard against, not a drop-in implementation for Rust.

## 3. Measure selection misses rather than declaring selection complete

The external [`gate_shadow.mjs`][shadow] runs the selected plan and full tests
against the same tree. It records which files selection would execute and which
files actually fail in full execution. A missed failing file is a selection
escape. The QA document distinguishes escapes from the broader set of tests
selection skips. A green full run supplies no failing witness with which to
establish selector recall; it is not proof that selection is correct.

For Ambition, define the analogous experiment for tests or stable test groups:

```text
S = tests admitted by the selected plan
F = tests that fail in a comparable full run
escapes = F - S
```

Compare compatible builds, features and fixtures, on the same source tree. A
flaky test or an already-failing baseline must be reported separately rather
than quietly counted as a selector failure or success. Record what was executed,
not just the intended command. Use historical failing revisions and a few
representative controlled regressions to obtain actual failure-bearing evidence.
Keep the always-run floor conservative until this evidence justifies reducing
it; don't make a permanent mutation-test suite for every individual selector
case. The selector's own failure modes should be tested cheaply.

The highest-value outcome is actionable information about missing edges, not a
headline recall percentage based on green trees. A full-run comparison can be a
periodic experiment. It need not become an obligatory duplicate full run for
all developer changes.

## 4. Reduce verification depth where an independent instrument exists

The external project distinguishes frequent balance regression tripwires from
the larger Monte Carlo balance investigation. Its [QA document][qa] describes
reduced configurations using fewer seeds, selected scenarios, and shorter
windows where sufficient to expose a change; the [nightly workflow][nightly]
sets `WOC_FULL_BALANCE_SWEEP=1` to restore full sweep depth. Both modes need their
own measured bands. Tests of long-fight sustain must not lose their necessary
observation window. Importantly, running every test *file* in its normal mode
is not the same as running all exhaustive configurations.

This is related to, but weaker than, what Ambition currently needs. We should
also ask whether each existing scenario deserves **any permanent test at all**.
Reduced depth, test selection, and test deletion solve different problems:

| Operation | What it improves | What it does not establish |
| --- | --- | --- |
| Remove redundant test | Execution and future maintenance burden | That all other contracts remain protected |
| Move an invariant to an owner-local fixture | Runtime cost and localization of failures | That one end-to-end wiring witness is no longer needed |
| Use a short synthetic timer or compact room | Simulation duration and scenario scope | That authored duration or geometry itself is a contract |
| Run a reduced balance sweep | Feedback time while sampling relevant changes | Full statistical/balance characterization |
| Select relevant retained tests | Repeated edit-to-verification latency | Lower cost of the comprehensive suite |
| Keep a one-off development replay | Evidence and reproducibility for this change | A reason to maintain it as permanent infrastructure |

The [Ambition testing doctrine](../concepts/testing-and-validation.md) already
states the correct retention policy. A boss-specific test of current choreography
may be transient, while a test of the shared portal transit or rollback invariant
may deserve a permanent place. Automated traversal and playthroughs can produce
useful episodic evidence without turning each explored path into a separate
long-lived full-app test. Keep the smallest set that protects meaningful
behaviors and plausible failures. The external project itself does **not**
demonstrate that every retained test is valuable; we did not audit its test
corpus for redundancy, and its retention choices should not become our quotas.

## 5. Performance: measure the whole feedback loop, not just test count

The external [CI speed investigation][speed] is worth reading for its correction
of an initial diagnosis. It is dated 2026-08-13, with a second-pass correction
and subsequent close-out in the document. It reports selective runs around 20
minutes, one full-mode PR around 14.5 minutes, and a single balance test file
with approximately 13 minutes of execution in one example. The explanation was
not simply too many tests: the long file entered a less favorable execution
lane under selection, occupied a worker, and determined the critical path. The
initial proposal to merge sequential test legs would not recover that full
cost. These are their historical measurements, not timings reproduced here or
current cross-machine performance claims.

Their later [QA description][qa] documents a measured per-file shard weight
inventory, separate long simulation lanes, and safeguards when the selection
walk itself needs substantial memory. It also describes a cross-worktree lock
for the expensive full-suite step. The actual [lock implementation][lock] uses
an exclusive local listener and reports contention; it is advisory and can
fail open rather than claiming strict host-wide resource admission. These are
specific responses to contention, scheduling and dependency-walk costs.

### Application to Ambition's measurement campaign

Ambition already has per-test and per-run ledgers in
`dev/ambition_dev_measurements/` and `scripts/measure/test_cost_report.py`.
Use that foundation rather than importing a second telemetry stack.

Record, as distinct quantities:

- build/relink time, fixture and content initialization time, simulation work,
  and test orchestration/selection cost;
- summed test execution time versus elapsed wall time, and the critical path
  under actual concurrency;
- number and cost of tests deleted, narrowed, combined, or selected out;
- warm versus cold asset and compiler caches, CPU/memory constraints, worker
  contention and the tested commit/dirty state;
- selection escapes, important contract coverage, and new failure rates.

Compare like-for-like measurements on the same configuration. An expensive
`app_it` fixture can conceal duplicated verification even after process-sharing
makes crate-level testing fast. Conversely, splitting a single expensive
scenario into many cheap-looking tests can worsen total setup cost. Prefer
changes that remove repeated work, preserve the real simulation, and reduce
maintenance burden. Schedule the broad run when it matters, coordinate builds
with the existing worktree rules, and ensure the evidence identifies the
actual integrated tree.

## 6. Proposed experiments and non-decisions

These experiments are suitable inputs to the current test rationalization
campaign, not additional mandatory gates imposed by this related-work page.

| Experiment | Success evidence |
| --- | --- |
| Audit one costly test family | Deleted or consolidated redundant tests; surviving general behavioral contract remains falsifiable |
| Dependency selection for one engine/provider change | Plan reasons show owning and dependent coverage, content/feature exceptions and conservative fallback |
| Shadow an intentionally failing revision | A missed failure is reported as an escape; unknown changes do not yield an empty successful plan |
| Shorten a real timed scenario | Same causal regression is exercised with a compact fixture; no arbitrary authored waiting |
| Run one integrated-candidate gate | Test result identifies exactly the candidate tree; unrelated red baselines are not silently called green |
| Profile one slow lane with concurrent workers | End-to-end latency, critical path and memory distinguish setup, work, selection and contention |

Keep ordinary agent verification simple. It should be possible to ask the
runner which checks a change needs and why, without requiring every agent to
maintain an independent interpretation of the policy. Retire historical tests
that no longer protect real contracts. Avoid introducing a selection framework
so complex that its own maintenance and test suite offset the benefits.

**Decision status:** no changes to Ambition's test suite, runner, pre-push rules,
worktree policy, or CI are made here. The external sources describe practices
from a different stack and a release-branch development model. Their strongest
contribution to our current problem is a concrete model of conservative test
selection, failure-based validation of that selection, and distinct routine
versus deeper verification. Their timings and documented QA choices do not
prove the same design will achieve Ambition's latency target.

[qa]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/docs/qa-gate.md
[ci]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/.github/workflows/ci.yml
[nightly]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/.github/workflows/nightly.yml
[queue]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/docs/merge-queue.md
[select]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/gate_select.mjs
[visibility]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/lib/test_visibility.mjs
[plan]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/lib/gate_select_plan.mjs
[shadow]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/gate_shadow.mjs
[speed]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/docs/ci-speed-investigation.md
[lock]: https://github.com/levy-street/world-of-claudecraft/blob/d2b91e0884cb269422c28d0b42d2a30a01de130a/scripts/lib/gate_lock.mjs
