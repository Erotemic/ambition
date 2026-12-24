# Current implementation review

**Reviewed:** 2026-11-29.
**Source:** `c903d99e8c2e3be689d4225fe466911cf995afa7`.
**Previous source:** `1bef25200e002f01b6afdbc7033e3f00b1ec0b72`.
**Method:** source, schedules, authored inputs, test source, Git changes and
exported measurement records. No Rust compiler is available in this review
environment. No engine build, gameplay run, audio capture or timing probe ran.
Recorded implementation runs are identified as such below.

This page supersedes `implementation-review-2026-11-23.md`. Git history retains
that investigation. The [work queues](../queues/README.md) hold the only execution order.
The focused owner documents contain the implementation instructions and
acceptance cases. This page explains the cross-domain assessment.

## Assessment

The previous review produced real changes. Action-owned shot facts survive
completion; input retains its selected source; skipped native decisions no
longer leave a current module observation; music distinguishes another use
of the same section. The base simulation command also has an actual build
boundary from rendering. Preserve those cuts.

The next useful step is to complete the information crossing each boundary.
A shared helper does not establish one interpretation when its caller still
selects a different move, supplies a different time coordinate, or treats
queue acceptance as completion. The most valuable new authoring cut is to
link a required body action to the executor in the selected content/code
candidate. Atomic publication of two valid inputs does not prove they refer
to the same action.

There are five directions in this review:

| Direction | Present evidence | Existing owner |
| --- | --- | --- |
| One resolved action and source sample | Running grab, fallback, binding deduplication and seconds/phase divergences | ACT1 and CLIP3 |
| Link an authored action to its executor | A valid selector rename can leave a visible body action with no selected handler | Extension domain contracts, L2 follow-up |
| Return the native operation's actual outcome | World-value writes retain held replies; world posts still report terminal success while held and can drop delivery | Addressed inbox, CW1/CW2 |
| Admit a new solid before it occupies a body | Mechanism door construction and close have no close-if-clear operation | World composition W4, collision and crush owners |
| Select work and instruments from their actual consumers | Contact index assumes query demand equals candidate count; diagnostics re-enable the visible product | K3, CB4 and performance owner |

These refine existing work. They do not reorder the maintainer's portal,
Hobford, script-first, architecture, network and presentation priorities.

## Progress to preserve

| Area | Current source or retained receipt | What it establishes |
| --- | --- | --- |
| Ranged move ownership | `RangedUse`, emission and dispatch in [moveset](../../../crates/ambition_combat/src/moveset/mod.rs) | Source, damage override, released charge and start aim survive normal action completion. Live modifiers and current aim keep their own rules. |
| Candidate weapon admission | `MoveAdmission::affords`, `weapon_ready` and `emission_source` in the same owner | The selected source supplies its weapon limit and refire. Contextual request selection remains open below. |
| Input meaning | [Player translation](../../../crates/ambition_characters/src/brain/player.rs), [portal shaping](../../../crates/ambition_platformer2d_runtime/src/portal_seat.rs) | Independent aim has explicit provenance. Walker posture is outside the physical travel projection. |
| Decision freshness | [Module preparation/queues](../../../crates/ambition_combat/src/extension/think.rs), [native decision](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs) | Preparation withdraws the previous product each execution; both module routes require a newly eligible native decision. The earlier dormancy/restore run is still not claimed. |
| Action clocks | [ACT2 receipt](body-action-execution.md) and [real-match witness](../../../game/ambition_demo_smash_app/tests/local_hitlag_holds_only_the_struck_bodies.rs) | The source includes native match coverage and recorded hitlag results. This review did not rerun the match or certify all remaining timing cases. |
| Music continuation | [Music owner](music-programs-and-playback.md#a-continuation-use-is-distinct-from-its-scheduling-deadline), `2fb366d1e` | The same-product continuation finding is closed by an explicit use identity. Keep the existing native capture limits. |
| Real local composition | [World composition W1/W2](reusable-authored-world-composition.md#implementation-slices) | The Warden binds local children at birth. Scripted lifts, switches and doors have native owners and occurrence isolation. W4 does not replace that construction. |
| Code/content publication | [SDK publication](content-generation-and-reload.md#sdkdemo-publication--admit-owner-products-before-selection) | Affected products are admitted before App-owned selection. Running-demo world reload is recorded. The new action-link relation is a separate missing check. |
| No-host-rebuild authoring | [Procedural authoring acceptance](first-class-procedural-game-authoring.md#acceptance-receipt), [Pulse Forge guide](../../../examples/projects/pulse_forge/AUTHORING.md) | An existing external project runs through Rhai and WASM against a built host, with linked Rust as a deliberate promotion. This predates part of the reviewed delta and is a foundation to retain. |
| Compiled simulation product | [CB4](compiler-boundaries-and-build-products.md#cb4--select-command-dependencies-and-the-harnesss-actual-services) | Harness, provider, LDtk, app and command selections exclude rendering for the base simulation product. A diagnostic feature can still undo the selection. |
| Two rendering consumers | [Presentation owner](presentation-order-and-25d-rendering.md), `RiggedLocalSample` and `PresentedViewFrame` | 2D and card rendering share interpretation and view facts. RV3 still contains dependencies on 2D preparation/output. Android data now measures the current configuration. |

The source also records moving-portal, material-occupancy, scale, support and
crush milestones. Their detailed accepted scopes stay in their owners.
This review does not turn those receipts into a new certification of every
shape, portal chain, visual route or target platform. In particular, the
crush pilot is pairwise; its completion is not a general rigid-body result.

## One resolved action for execution and forecast

### Contextual selection is still duplicated

*Closed 2026-12-02 to 2026-12-05
([ACT1](body-action-execution.md#share-contextual-selection-not-only-affordability-done-2026-12-02)):
the trigger, `attack_kit_of` and `capture_candidate` resolve a press through
one non-spending `resolve_press` (selection, chain continuation, cancel
window and `MoveAdmission::offer`), and the kit reads the out-of-shield
gate, the run stance and pogo. The text below is the finding's record.*

The current `MoveAdmission::offer` is a useful borrowed affordability and
permission operation. It does not own every contextual choice made by
`trigger_moveset_moves`. The forecast reconstructs those choices in
`attack_kit_of` and `capture_candidate`.

Three source counterexamples establish the remaining boundary:

- A running body's native grab uses `move_for_flat_verb` with its running
  state. The forecast's capture helper receives no running state and selects
  the standing grab. The derived running grab has a different ID and timing.
- Capture forecasting treats `offer(primary)` as a Boolean. If an affordable
  fallback is returned, it still publishes the primary move's ID and frame
  data. The trigger executes the fallback.
- Two different requests can choose fallback Y while only one requested
  binding is permitted by the current cancel window. The kit deduplicates by
  Y before it checks request legality, so a blocked first binding can hide a
  permitted later one. Equal execution identity does not make the requests
  equivalent.

Source: [native trigger/admission](../../../crates/ambition_combat/src/moveset/mod.rs),
[forecast](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs),
and [derived capture repertoire](../../../crates/ambition_entity_catalog/src/smash_capture.rs).
These are supported source cases, not measured match outcomes.

[ACT1](body-action-execution.md#act1-follow-through--resolve-the-request-before-spending)
now requires one non-spending contextual resolution at the combat owner.
It keeps the requested binding and cancel namespace separate from the
selected prepared move and emission source. Both execution and forecast use
that result. Frame data, capture geometry and recovery refer to the selected
move. Request legality is resolved before equivalent executions are combined.
The extraction also accounts for named chain continuation already present in
the trigger.

Commit still checks current mutable facts and owns teardown, spending and
start effects. A forecast is not a reservation. Borrow prepared definitions;
do not retain a whole body snapshot or add a persistent offer registry.
Completion removes the duplicated forecast branches, rather than adding a
helper beside them.

### A changed float meaning reached only one consumer

Commit `3a592530` changed authored sheet-hit sampling to normalized source
clip phase. Live strike creation inside `advance_move_playback` now passes
`spec.phase_at(window.start_s)`. `authored_coverage_over` still passes raw
`window.start_s`, and the actor adapter forwards that number to the same
phase-based resolver.

For a move with identity timing, a pictured interval of 0.4 seconds, and an
active window starting at 0.1 seconds, live execution supplies phase 0.25. Forecast supplies
phase 0.1. A 20-frame hit track therefore selects frames 5 and 2. This is an
arithmetic counterexample under the source's sampling law, not a captured
Admiral frame.

Source: [coverage](../../../crates/ambition_combat/src/authored_coverage.rs),
[actor adapter](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs),
[sheet sampler](../../../crates/ambition_character_sprites/src/attack_hitbox.rs),
and [move time map](../../../crates/ambition_entity_catalog/src/lib.rs).

[CLIP3](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
keeps the landed source-time mapping and reopens this missed consumer.
First pass the correct phase. Then make the narrow boundary accept a
phase-specific value, or a move plus its selected sampling instant, so it
cannot silently reinterpret seconds. Use the existing `SourceMotionMap`.
Keep window-entry sampling and explicit-empty geometry semantics. A
per-frame track with different shapes proves the crossing; a coarse box
does not exercise it.

## Link authored actions to their executors

*Landed 2026-11-30 (all four slices, startup and reload): see
[the owner's receipts](extension-domain-contracts.md#link-body-techniques-to-installed-execution).
The finding below is kept as the case it closed.*

The reload infrastructure can publish a coherent generation that still
contains a broken reference. Module admission validates module code, ports,
schemas and requirements. Character admission validates move-effect support.
Neither currently links every body `ActionGate::Technique` binding to a
selected executor.

Pulse Forge supplies a small witness. Its character binds Projectile to
`Technique("pulse_forge")`. Its module listens to `technique_use` with the
selector `pulse_forge`. A selector-only rename leaves both records valid on
their own. The action scheme still consumes the projectile edge, while
`queue_technique_uses` filters out the unmatched name. The source path does
not reject this candidate. This review did not run the edited project.

Source: [character](../../../examples/projects/pulse_forge/content/characters.ron),
[module](../../../examples/projects/pulse_forge/modules/pulse_forge.rhai),
[character admission](../../../crates/ambition_characters/src/prepared.rs),
and [technique dispatch](../../../crates/ambition_abilities/src/extension.rs).

The [domain-contract follow-up](extension-domain-contracts.md#link-body-techniques-to-installed-execution)
requires linking a required authored action to an owner-issued execution offer
in the complete candidate. The offer states its trigger/read/consume route. Native
execution must participate: Sanic, Mary-O and possessed bosses use technique
gates without requiring a matching script. Some routes have several
coordinated readers. A list of permitted strings would repeat the authority
problem.

Use the linked action for prompt, admission and dispatch identity. Keep live
cost, cooldown and body permission at the consumption cut. Validate startup,
code-only, content-only and paired edits. An invalid edit identifies source,
slot, technique and missing route, then leaves the old generation running.
An unused module entry is legal. A deliberately optional action must say so;
it cannot silently swallow a required control slot.

The first acceptance stays in Pulse Forge: valid pair; refused selector-only
rename with the old action still working; accepted paired rename; and one
native-route control with its real input order. This extends the link
relation after L2. It does not reopen atomic publication or require a new
script language.

## Results must describe the operation that happened

World-value writes now retain their reply while held, report nonterminal
Admitted, and return the actual apply/refusal at confirmation. Their replay
path repeats the recorded decision. Keep this completed CW1 cut.

World posts now match (2026-11-30). A held post keeps its reply and reports
nonterminal Admitted. At confirmation, the whole fanout is admitted or
refused under the same ticket, using an aggregate per-mailbox check shared
with local signals. The single-authority route takes the same admission.
See the [world-post follow-up](addressed-behavior-inbox.md#finish-the-world-post-admission-result).

Source: [world values](../../../crates/ambition_platformer2d_runtime/src/world_values.rs),
[world posts](../../../crates/ambition_platformer2d_runtime/src/world_posts.rs).

[The inbox plan](addressed-behavior-inbox.md#finish-the-world-post-admission-result)
requires retaining the reply and deciding native destination admission before
the terminal result. Apply the local authored-signal whole-fanout policy to
world posts: admit every selected row or refuse before any mailbox changes.
Aggregate demand by destination mailbox first. The current local preflight
checks each subscription independently, so two selected subscriptions can
both claim the same final slot. Reusing that loop would preserve the defect.
The [native signal owner](../../../crates/ambition_platformer2d_runtime/src/behavior_events.rs)
must account for the complete mailbox mutation before publishing it.
Preserve recipient selection, bounded queue admission, identity and recorded
replay outcomes. A delivered mailbox row does not mean its handler has
completed a later gameplay action.
Keep those milestones separate.

This exposes a useful authoring improvement: a request's input fields alone
do not describe how to consume its result. The
[outcome pilot](extension-domain-contracts.md#declare-outcomes-beside-the-native-operation)
starts with world-value writes and world posts. Each native owner declares
its result cases, stage, terminal meaning and subject roles. That declaration
constructs the native result and supplies the existing port/inspection
description. Keep the shared `ActionResult` envelope. Remove independent
code/stage/terminal literals from these two reducers; do not add a second
descriptive registry or a whole-engine result taxonomy.

The payoff for scripts is direct: an author can determine what to wait for,
what refusal means, and which returned subject is usable without following
several Rust adapters. The full-mailbox and held-confirmation cases must
exercise that promise through one real callback.

## Admit a requested change to occupied space

W1/W2 make a mechanism easy to construct. They do not decide whether its door
may become solid over an occupant. `MechanismDoor::toggle` flips a Boolean.
The next overlay contribution adds its wall. Creation checks keys, box values
and local bindings; its generic occurrence transaction has no spatial
clearance policy. The existing witness checks toggle state and wall count
with the player at the switch.

Source: [door](../../../crates/ambition_platformer2d_world/src/mechanism_doors.rs),
[switch adapter](../../../crates/ambition_encounter_features/src/systems.rs),
[mechanism creation](../../../crates/ambition_platformer2d_runtime/src/mechanism_creation.rs),
and [witness](../../../game/ambition_app/tests/scripted_mechanism.rs).

[W4](reusable-authored-world-composition.md#w4--admit-a-door-that-would-occupy-a-bodys-space)
specifies a bounded native desired-state operation with close-if-clear
(the switch and script request landed 2026-12-02). The native
owner checks current occupied material at the publication cut and returns
its outcome. The script adapter completes a ticket from that result; a native
switch need not own a script ticket. An explicit immediate policy remains
available. Ordinary opening keeps its support-loss behavior.

The first request refuses if occupied; the script may retry later. That avoids
inventing a pending task before a game asks for one. Use exact admitted body
parts, including relevant portal parts, after conservative candidate selection.
Do not make a camera, a root box or only the player decide occupancy. Unknown
coverage cannot prove clearance. Construction reuses the policy after the
final deferred-command flush and before any required child is published.

Work is proportional to requested changes. An unchanged door needs no new
clearance scan. This makes another gameplay rule expressible through the
built host, while collision, moving-surface response and occurrence lifetime
keep their existing owners.

## Select setup from demand and retain the measured product

### Candidate population and query demand are independent

The contact path correctly gathers all eligible possible touchers in a room
with a subscriber. It then queries only subscribed receivers. Yet its grid
selection uses material count alone and assumes approximately one query per
candidate piece.

One subscriber among 1,000 candidate bodies can therefore prepare a
1,000-piece grid for roughly one query. Removing nonsubscribers from the
candidate set would break contact semantics. The useful quantities are
candidate pieces `n` and the sum of pieces queried by eligible receivers `q`.
Several selectors on one receiver do not multiply geometric queries; several
portal pieces can. Source: [contact partitions](../../../crates/ambition_combat/src/extension/contact/facts.rs).

[K3](data-structure-kernels.md#k3-follow-up--select-setup-from-actual-readers)
now requires selecting setup from those known inputs, then measuring setup plus query and
consumption in sparse and dense subscriber cases. It also reconciles behavior
lookup's 16-call threshold with a receipt that reports a crossover around 64
on the measured population. Neither discrepancy establishes a current frame
regression without measurement. The shared scan/grid/unique-lookup kernels
remain the right operation boundaries.

The [performance owner](performance-and-iteration.md#selected--specialize-execution-and-remove-inactive-work)
also records a lower-priority candidate: forecast admission counts all weapon
shots before the attack-kit reader decides it needs the result. Move demand
before input gathering first. A shared count view needs a measured payoff
and an exact observation lifetime; it must not become stale permission at a
later start.

### Instrumentation must not reselect the visible product

The base `sim` family is a completed dependency cut. In
[`ambition_app_tools/Cargo.toml`](../../../game/ambition_app_tools/Cargo.toml),
however, `causal`, `profile` and `perf_probe` all select `game`. Thus a causal
simulation command reactivates desktop, card rendering, capture, Smash,
image and Avian dependencies. The command can remain headless while its
compiled subject changes.

[CB4's follow-up](compiler-boundaries-and-build-products.md#cb4-follow-up--diagnostics-retain-the-selected-command-family)
requires command selection to own the product and diagnostics to add only their
instrument. Verify actual causal output and the resolved normal dependency
graph for a simulation command. Keep the visible profiling command as the
other control. This is a small completion of a successful cut, with no new
build-time claim until the same products are measured.

## What the measurements establish

### New exported device evidence

Five non-ledger Android summaries are new since the previous supplied source.
The [paired Pixel 5 report](../../../dev/ambition_dev_measurements/summaries/android-side-on-renderer-20261128.md)
states Android 14, arm64, Medium, `android-profile`, 40 seconds warmup and
60 seconds sampling.

| Recorded interval | 2D FPS | Side-on 2.5D FPS |
| --- | ---: | ---: |
| Hall, counter run after sampling | 19.3 | 15.4 |
| Math Town, during sampling | 46.7 | 27.6 |
| Math Town, counter run after sampling | 46.9 | 30.4 |

The after-sampling rows are during the subsequent simpleperf counter run,
not uninstrumented windows. Their exported frame-census excerpts support the
reported medians. The paired report's p50/p95 numbers are medians of window
percentiles, not whole-session percentiles. The Math Town during-sampling
row is summary-reported; this export lacks the full raw interval logs.

The runs have different heads, CPU limits and thermal states, one sample per
mode/room, and no GPU attribution. Side-on still uses 2D preparation. The
capture records a Scout visual defect; the presentation owner reports a
subsequent blend-material repair, without a new Android capture in this
evidence. The export contains summaries and report
excerpts, not the raw profile bundles. Host symbol reports exited 127, so
successful device sampling does not supply per-Rust-system attribution.
These observations identify a current target problem. They do not isolate
renderer cost or show a general engine
speedup. RV3's shared-sample and realization boundary remains the next
relevant implementation owner.

### Reported build evidence

The [CB4 receipt](compiler-boundaries-and-build-products.md#cb4--select-command-dependencies-and-the-harnesss-actual-services)
records one `sim`/`game` comparison on a shared 14-core VM:

| Work | sim | game |
| --- | ---: | ---: |
| Cold debug build | 455 s | 859 s |
| No-op build | 0.9 s | 1.2 s |
| Private function edit in app headless source | 5.1 s | 8.6 s |
| Debug executable | 295 MB | 396 MB |

This is useful reported evidence for the selected products. There are no
repeated samples or run spread, and the table does not retain the complete
toolchain/CPU/raw-artifact provenance. Ratios have uncertainty too. Debug
size is not release text size or APK size.

The exported structured compile/runtime ledgers are unchanged from the prior
snapshot. They do not establish CB2/CB3 emitted-code savings or the effect of
all recent frame-time changes. The source archive excludes dirty and ignored
work, so this is a statement about the supplied evidence, not about every
measurement that may exist on the maintainer's machine.

### Existing procedural evidence remains useful

Pulse Forge's [performance report](../../../examples/projects/pulse_forge/PERFORMANCE.md)
and [raw observations](../../../dev/journals/2026-11-17-procedural-backends.json)
retain a real three-backend comparison and edit-to-observed-behavior work.
The acceptance receipt distinguishes the unchanged stock host for Rhai/WASM
from a deliberate linked build. Keep that evidence at its fixture and
desktop scope. It is not a browser/Android loader proof or a reason to promote
all mechanics to native code.

## Competitive authoring proof

The next product proof should extend an existing external project, with one
built host and a concrete mechanic. Change a named action and its script,
observe the changed gameplay, reject a mismatched edit while the old game
continues, and branch on an actual native refusal. Then export and run the
result through the existing project tools. Keep separate timings for source
validation, preparation, publication/rebase and first observable gameplay.
Fast parsing alone is not the complete edit loop.

This asks the engine to support a normal author task through its public
contracts. A new foundational movement or rendering capability can still
require native engine work. Once installed, named game behavior should use
the data/module path. The current Rhai, WASM and linked routes already supply
that ladder; the proposed work makes their results easier to express and
inspect.

Godot's official [command-line guide](https://docs.godotengine.org/en/stable/tutorials/editor/command_line_tutorial.html)
documents script execution, syntax checks, headless operation and export.
Those are useful baseline operations for a nonvisual authoring workflow.
Ambition's competitive proof should add its own platformer contracts,
deterministic headless behavior and precise native outcomes. This review has
not benchmarked Godot or established comparative engine superiority.

## Steering prompt for the implementation agents

Read `docs/reviewer-guide.md`, the current queue and the owner of the selected
slice. This review inspected `c903d99e8c2e3be689d4225fe466911cf995afa7`; re-read
changed code on your actual head before implementation. Preserve the queue's
product order.

Within the touched lanes, take bounded steps:

1. Correct CLIP3's forecast seconds/phase mismatch. Use a per-frame track
   through the native live/forecast boundary. Keep its selected sample cut.
2. Finish ACT1 contextual resolution, beginning with running grab, selected
   fallback and valid-binding-before-deduplication. Delete the parallel
   selection branches. Current acceptance still owns mutation and cost.
3. Link required body techniques to selected native/module routes. Use Pulse
   Forge's selector-only rename as the refusal witness. Preserve the working
   paired publication and native technique consumers.
4. Complete the world-post result at native admission. Reuse world-value's
   retained reply and recorded outcome principles, including queue pressure
   and source/recipient replay. Describe its outcome through the same owner.
5. Add W4 close-if-clear as one explicit door policy. Keep immediate closure,
   native switches and existing occurrence construction. Final clearance
   belongs after the final deferred-command flush, before accepted geometry
   becomes live.
6. CB4 diagnostic selection and K3 demand selection can proceed independently.
   Preserve both diagnostic output and contact candidate completeness. Measure
   actual consumers before claiming performance gains.

Do not reopen the completed ranged payload, input-source/posture, observation
freshness, base renderer-free simulation, W1/W2 local binding or L2 paired
publication cuts. Cross-version saved-content compatibility remains deferred
to 2027. Keep new verification at the native boundary that can fail; this
review selects no new source-text or planning-prose enforcement machinery.
