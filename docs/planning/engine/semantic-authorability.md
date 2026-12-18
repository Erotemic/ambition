# Semantic authorability and local correctness

**State:** DONE 2026-12-10 ([reassessment](#reassessment-sa8-2026-12-10)).
Remaining work is at its owners. **Execution:** [the queue](../queue.md#semantic-authorability--make-correct-changes-require-less-nonlocal-knowledge)
keeps the closed row's receipt. Focused owners retain the design and acceptance of
mechanics. This page owns the shared objective, evaluation and selection of
bounded customer slices; it is not a second execution ledger.
**Initial source:** `7eb01ad431d4` (2026-12-10 UTC). Re-measure on the actual
working head. No new model, build, gameplay or timing results are claimed.

## Objective

Make a correct change require less nonlocal knowledge, fewer decisions and
less time to learn whether it worked. A roughly 27B-class model is a useful
stress test, not a constraint on the architecture or the target model size.
The desirable outcome is an engine that smaller models and human authors can
use to build games, not an engine rewritten around a particular agent.

Keep three kinds of work distinct:

- **Content:** edit authored definitions, maps, movesets, dialogue and tuning
  through existing schema, preparation and publication paths.
- **Composition:** orchestrate existing native capabilities through authored
  flows, cutscenes, Rhai, WASM or linked Rust as appropriate; the caller
  expresses intent and observes native outcomes.
- **Native mechanics:** improve the domain-owned operation when a real
  customer needs a new semantic primitive or an invariant cannot be expressed
  safely. Do not force a scripted solution where native ownership is correct.

Optimize for semantic locality, not file length, port count, crate count,
number of guards or amount of documentation. Preserve Bevy-native authority,
optional profiles, fixed-step and replay semantics, explicit identity and
lifetime, transactional publication and the independent game consumers.
The goal is a narrow, complete consumer contract, not a simpler-looking API
that conceals additional caller obligations.

## Current starting point

Preserve the landed content migration and script-first capability census:
[CONTENT-AS-DATA](../queue.md#content-as-data--content-still-written-as-rust)
records the November 30 census (43 schemas in Ambition's shipped pack, only
`world_manifest` requiring a restart rather than reload), and the
[script-first capability census](script-first-capability-census.md) closes its
original P0/P1 gaps. Neither proves that every new feature is authorable.
Find an actual feature that needs an unnecessary native edit rather than
reopening a census or introducing another scripting backend.

The routine [test lane](../test-suite-rationalization.md) and existing
`select_tests.py` already select changed packages, dependents and integration
modules. That is a final verification lane, not necessarily a cheap edit
loop. `agent_query.py task` already gathers task evidence; improve its
precision and boundedness rather than replacing it. The existing retrieval
evaluations explicitly do not test gameplay correctness.

## Evaluation contract (SA0 and SA8) — not run (maintainer, 2026-12-10)

The maintainer ruled out model evaluation for this campaign: this machine has
no GPU suitable for it, and smaller-model usability is a design principle,
not a hypothesis to validate. SA0, SA8 and every model-evaluation requirement
of the other slices are skipped on purpose and do not block them or the
campaign's completion. Each slice is judged by ordinary engineering evidence:
its real consumer works, its owner contract is current, and its verification
names what it ran. The contract below is kept as the record of what was
proposed.

Before changing the architecture, pin a small representative baseline and
collect results. Establish the smallest useful suite first; do not postpone
all engineering until a large model benchmark infrastructure exists. A
benchmark may replay a real historical change from its pre-change revision if
the source, assets and acceptance can be reconstructed, or use a fresh task
with independently specified behavior. Do not revert production code merely
to create a benchmark. Reuse actual domain witnesses where sufficient.

Record the exact repo and submodule revisions, asset availability, task
prompt, starting state, model/checkpoint and quantization, context and
reasoning settings, harness/tool permissions, token/time budgets, machine,
cache state and validation commands. Use the same model configuration,
prompts, budgets and equivalent starting behavior for before/after pairs.
Keep evaluator details separate from the agent prompt where possible. Record
failed, blocked, timed-out and partially correct attempts as such; do not
count a patch, a green zero-test filter, a plausible explanation or a skipped
verification as success. Separate infrastructure failure from model failure.
Repeat enough paired tasks to expose variability; report raw outcomes and
sample size rather than implying statistical certainty from a handful of runs.
Do not require hosted-model tokens or GPU availability to run ordinary CI.

Measure task success (independent behavior and regression checks), elapsed
wall time, input/output tokens when observable, source inspected or retrieved,
files changed, unnecessary native edits, wrong-owner attempts, time to first
useful diagnostic, verification time and human intervention. Retain failures
with the first missing fact, misleading path, unowned invariant or slow
feedback step. Missing telemetry is missing, not zero. Reuse the existing
measurement ledger and retrieval suite; keep implementation evaluations
separate from `.agent/retrieval_evals.yaml`. Keep expensive/repeated model
trials out of the routine test lane. Store compact reproducible receipts in
`dev/` and link them here; do not make the plan a run log.

Initial customer candidates (select a few reproducible cases, not all at once):

| Task | What independently proves the change |
| --- | --- |
| NPC draws and throws an inventory bomb | Native custody, item identity, debit and launch/aftermath; no staged ground bomb or presentation-owned inventory mutation |
| Add a variant of a working fighter attack or hazard | Authored definition selects the real mechanism; admission, contact/outcome and interruption as relevant |
| Condition-controlled door or puzzle reward | Native mechanism and authoritative condition; refusal and once-only reward/persistence where relevant |
| Compose an encounter phase using installed attacks, portals and signals | Real encounter transition and outcomes, including refusal/retirement; no fake boss-specific mechanical path |
| Diagnose a portal or action failure | Find the actual owner and cut, reproduce the defect, apply and verify the smallest correction |
| Add a character/loadout variant using existing art | Prepared references and supported capabilities resolve; appearance does not become mechanical authority |

Include at least one content-only, one composition and one native task. Use
real customer work such as the [GNU-ton encounter](../game/gnu-ton-fight-debts.md)
when its product requirements call for it; the campaign does not authorize
changing boss choreography to fit an abstraction. No new art or pose work is
required by the benchmark when existing assets suffice.

## Proposed working targets

These are initial hypotheses, not measurements or mandatory timeout floors.
Time from edit to a useful result includes startup, preparation, compile/link
and test as applicable. Report warm and cold costs separately; do not hide a
slow cache fill, an expensive dependency build or the work of selecting tests.

| Edit/decision loop | Initial target |
| --- | --- |
| Bounded initial task orientation | Under 5k tokens |
| Routine content / composition task source context | Under 10k / 25k tokens respectively, with opt-in expansion |
| Content/schema/script validation, built host | 1-5 s |
| Focused local rule / headless behavior witness, warm | 5-30 s |
| Focused native edit verification, warm | Under 2 min |
| Routine verification | Existing under-20-min objective; unchanged coverage policy |
| New independent registration obligations for one semantic fact | Prefer one owner declaration, derived consumers |
| Native files changed for an already-supported content edit | Zero |

Failure to meet a target identifies work to measure; it does not authorize
removing coverage or discarding required diagnostics. Separate source-only,
prepared-content, local-native, assembled-profile and hosted/replay evidence.

## Delivery slices and their owners

The queue holds selection and the following IDs name cross-owner outcomes,
not independent migrations. SA0, SA1 and SA2 can proceed concurrently when
checkouts and measurements are coordinated. Obtain the baseline before
claiming gains. SA3/SA4 choose the next concrete customer, with SA5 alongside
that customer. SA6/SA7 are driven by the remaining failures, not prerequisites
to every content task.

| Slice | Owner and deliverable |
| --- | --- |
| SA0 — Baseline | Not run (maintainer, 2026-12-10) |
| SA1 — Local verification | [Performance and iteration](performance-and-iteration.md) and [test rationalization](../test-suite-rationalization.md): one cheap, explicit local lane using existing selection/preflight; no silent substitution for final gates. **Landed 2026-12-10:** `./run_tests.sh --local` ([receipt](../test-suite-rationalization.md#local-edit-feedback-sa1)) |
| SA2 — Bounded discovery | [Authoring A1/A2/A9](authoring-and-tools.md): existing task query yields a small actionable packet with corpus status and escalation; prune stale entry paths and receipts where safe. **Landed 2026-12-10:** the bounded task packet ([receipt](authoring-and-tools.md#bounded-task-discovery-sa2)) |
| SA3 — Complete operations | [Domain contracts](extension-domain-contracts.md), [architecture](architecture.md) and the actual mechanical owner: one admitted execution/result path, used by real consumers; remove redundant semantic paths. **Landed 2026-12-10 (first customer):** item gestures and the fetch errand answer at their real outcome; second customer `actor.walk_to` ([receipt](extension-domain-contracts.md#complete-native-operations-sa3)) |
| SA4 — Gameplay authorability | [Script-first](script-first-ambition-gameplay.md), [fast iteration](fast-iteration-implementation.md) and game pack owners: next real feature through data/procedural composition after any necessary native improvement. **Landed 2026-12-10:** a new move file needs no Rust edit ([receipt](script-first-ambition-gameplay.md#customer-driven-authorability-sa4)) |
| SA5 — Behavioral checks | [Headless verification](headless-verification.md): small reusable native scenario setup, execution and diagnostics; preserve required full-profile witnesses. **Landed 2026-12-10:** `common::scenario` ([receipt](headless-verification.md#focused-behavioral-scenarios-sa5)) |
| SA6 — Structural correctness | [Composition](capability-and-runtime-composition.md) and [simulation authority](simulation-authority-and-determinism.md): single-source declarations and phase/visibility contracts for demonstrated gaps. **Landed 2026-12-10 (declarations):** a domain's durable save section needs no persistence edit or version bump ([receipt](capability-and-runtime-composition.md#single-source-declarations-and-causal-visibility-sa6)) |
| SA7 — Targeted decomposition | [Actor kernel](actor-monolith-decomposition.md), [public SDK](public-sdk-1.0.md) and other owning modules: reduce exposed obligations or measured implementation context; keep meaningful private boundaries. **Landed 2026-12-10:** one crossing road for errands and scenes ([receipt](cross-room-travel-and-custody.md#one-crossing-road-sa7-2026-12-10)) |
| SA8 — Reassessment | Paired model results not run (maintainer, 2026-12-10). **Done 2026-12-10:** [reassessment](#reassessment-sa8-2026-12-10); remaining work routed to owners |

For every selected customer, locate the native owner first. Demonstrate the
existing route and record what the author must understand or duplicate. Where
necessary, change the native owner and migrate the real consumers, then prove
the authored operation works using a built host. Document the public operation,
preconditions, accepted/refused/terminal outcomes, scope, ownership and
verification entry point at the owner. Record whether the task needed a
native change, which invariant moved behind the boundary and whether the
local feedback became cheaper. Retire the duplicate path, not just a helper.

When assigning models, use a stronger model for ownership, protocol,
scheduling or schema design and new reusable infrastructure. Smaller models
can implement actual authored customers, localize gaps and perform bounded
migrations along established seams. This is a suggested division, not a
requirement to use a particular vendor/model or to run unreviewed changes.

## Reassessment (SA8), 2026-12-10

Paired model results were not run, by the maintainer's ruling: there is no
suitable GPU, and smaller-model usability is a design principle here, not a
hypothesis to test. The reassessment is architectural. Each slice's real
customer works, and the receipt at its owner states the evidence and
limitations:

| Slice | What an author no longer has to know or edit | Receipt |
| --- | --- | --- |
| SA1 | Which cargo/pytest/content check covers a changed path, and whether a zero-test step was a pass | [local feedback](../test-suite-rationalization.md#local-edit-feedback-sa1) |
| SA2 | Where a task's owner, content, docs and tests are, without reading the whole index | [task packet](authoring-and-tools.md#bounded-task-discovery-sa2) |
| SA3 | When a draw, throw, fetch or walk happened or failed: the owner answers the ticket instead of the scene polling a condition | [complete operations](extension-domain-contracts.md#complete-native-operations-sa3) |
| SA4 | The Rust allowlist a new move file needed | [authorability](script-first-ambition-gameplay.md#customer-driven-authorability-sa4) |
| SA5 | How to boot, drive and diagnose a headless scene in authored words, including a result a script would ask for | [scenarios](headless-verification.md#focused-behavioral-scenarios-sa5) |
| SA6 | The persistence crate, save version and rollback schema a new durable fact touched | [durable sections](capability-and-runtime-composition.md#single-source-declarations-and-causal-visibility-sa6) |
| SA7 | The XR1-XR4 crossing transaction, which each road that moves a body between rooms reimplemented | [crossing road](cross-room-travel-and-custody.md#one-crossing-road-sa7-2026-12-10) |

Correctness got stronger, not weaker. The crossing road removed four
divergences between its two copies, and a caller is no longer left waiting
on a refused crossing or a body that left through the ledger. A fetch with a
full hand is refused when it is asked.

Limitations:
- The routine lane reports NOT RUN on this checkout while the renderer
  submodule pin (`4d94b4791`) is unpushed. SA1's local checks do not depend
  on it, and the push guards ran.
- SA6's scheduling half has no selected defect.

Routed next actions:
- [Domain contracts](extension-domain-contracts.md#complete-native-operations-sa3)
  holds the next operations whose callers still poll.
- [Composition](capability-and-runtime-composition.md#single-source-declarations-and-causal-visibility-sa6)
  holds the scheduling contract.
- [Cross-room travel](cross-room-travel-and-custody.md#one-crossing-road-sa7-2026-12-10)
  holds any third crossing road.

### Second iteration, after review (2026-12-10)

A review found the first pass too narrow in five places. Each is closed at
its owner:

| Finding | What changed | Receipt |
| --- | --- | --- |
| Durable sections had weak failure semantics | A section reads missing, read or unreadable; an unreadable one (from the future, or not decoding) survives a write; each keeps its version and upgrades it | [durable sections](capability-and-runtime-composition.md#single-source-declarations-and-causal-visibility-sa6) |
| The task packet matched substrings (`locked` in `blocked`) | It matches identifier and path parts through the source search itself, says which corpus it searched, and lists the published operations with their parameters and whether they answer | [task packet](authoring-and-tools.md#bounded-task-discovery-sa2) |
| Item construction stayed in the actor's direction code | The hand's draw and let-go are held-items operations; their callers ask them | [the hand](extension-domain-contracts.md) |
| No production consumer used the results | The intro raid scenes ask with the cutscene `Attempt` beat; `actor.leave_through` and `actor.fight` answer at their real end | [complete operations](extension-domain-contracts.md#complete-native-operations-sa3) |
| Gameplay authorability was narrow | GNU-ton's conductor asks for his yield (`ambition.boss.yield`), a general boss port; the content's native at-rest system is gone | [bosses](../game/bosses.md) |
| The harness could not ask without waiting | `ask`, `answer`, `until_answered`; XR3's departure is asked and answers `departed` | [scenarios](headless-verification.md#focused-behavioral-scenarios-sa5) |
| Scheduling was deferred | A rewind-cleared message is read in the tick that wrote it or never, kept by construction; the census corrected four late writers | [the in-tick boundary](simulation-authority-and-determinism.md#the-in-tick-boundary-of-a-rewind-cleared-message-done-2026-12-10) |

This supersedes the limitation "SA6's scheduling half has no selected
defect" above.

### Third iteration, after review (2026-12-10)

The second review kept the held-item operations, the `Attempt` beat, the
boss yield port and the message lifetime contract. It asked for their
guarantees to hold everywhere they apply:

| Finding (confirmed first) | What changed | Receipt |
| --- | --- | --- |
| A private room replay skipped the in-tick window: confirmed in source. The head and tail marks and the reader's check all stood down while `SuspendedMessages` existed, so a replayed tick handed a late message to the next one | A replay sets the live window aside and runs on its own, with a replay mark per reader. One witness compares live, rewind and replay. The room-replay filters found one more late reader (the held portal pair), now closed in the transit tick | [in-tick boundary](simulation-authority-and-determinism.md#the-in-tick-boundary-of-a-rewind-cleared-message-done-2026-12-10) |
| Section ownership was a separate, optional obligation (the hotel lift writes an undeclared section) | Only the declaration makes the `SectionOwner` that a write takes; `durable_section::<S>(mirror, restore)` declares and installs a section's only writer and reader. Canonical text is a property of the value type (`CanonicalEncoding`, `canonical_encoding!`), because a round trip does not prove it | [durable sections](capability-and-runtime-composition.md#single-source-declarations-and-causal-visibility-sa6) |
| An `Attempt` that ran out left its work running, and `cancel_action` answered `canceled` for a walk that walked on: confirmed, since a queued walk, departure, errand or fight is admitted while it runs and its owner never checked the ticket | A command that answers later declares its results and its cancellation where it is published. Cancellation goes to the native owner (a walk stops, a fight is refused). Stopping to wait is not cancelling, and `Attempt` says which it wants (`if_late`). The intro's draws, throws and walk cancel | [complete operations](extension-domain-contracts.md#complete-native-operations-sa3) |
| The task packet inferred "answers" from the word `reply` | It reads `docs/sdk/authored-operations.json`, generated from the published catalogs. It reports ids missing from that reference, a missing reference, and failed searches | [task packet](authoring-and-tools.md#bounded-task-discovery-sa2) |

The mailbox and the travel work's receipt book (`Receipts<K, V>`) were
compared, and they are not merged. Both settle once, refuse rather than
evict when full, and keep a settled answer for a while. But the mailbox is
the caller's: its results are delivered into a script's handler, with
retries and module authority. The book is the owner's, polled by key by a
native requester (the lift), with nothing to deliver. A merged type would
carry delivery and authority to the lift, and per-key polling to scripts,
without either gaining a guarantee. If travel requests ever come from
scripts, they should be action tickets (a `Deferred` command), not a second
book.

Both items once owned elsewhere are closed. The hotel's owner migrated the
lift, and the deprecated write path is removed (fourth iteration, below).
The `two_peers` float-rows sync test passes on the tree that carries this
campaign's third and fourth iterations. Its failure no longer reproduces,
so these changes are not enough to cause it.

### Fourth iteration, after review (2026-12-10)

The third review kept replay isolation, declared sections and the generated
reference. It asked to finish cancellation, then to spend the iteration on
what can be authored without engine edits.

| Finding or aim (confirmed first) | What changed | Receipt |
| --- | --- | --- |
| A cancelled draw answered `canceled` before its quantity was back (confirmed: the refund waited for the grip beat), so an `Attempt`'s `otherwise` ran with the bomb still reserved | Draw, throw and `throw_at` have an owner that ends the gesture and gives the quantity back before it answers | [complete operations](extension-domain-contracts.md#complete-native-operations-sa3) |
| `cancel_authored_command` offered a ticket to every owner and took "nobody claims it" as success | A pending ticket records the operation that admitted it, and only that operation's owner is asked. Handlers and owners answer `Result<(), ActionCancellationRefusal>`, which keeps answered-first, irreversible, goes-on-by-itself and lost work (`cancel_work_not_held`) apart | same |
| Scenes that follow an event were queued by native code (`intro/workshop.rs`); `starts_when` had no customer | `starts_in` makes a scene a room's: its roles are cast in each listed live room and its condition is asked about them. The workshop's three story scenes start themselves from `intro.ron`, and their native triggers are gone. New question: `custody.held_by_a_player` | [story sequences](story-sequences.md) SS4 room form |
| The reference's check saw only a missing id | Rows record their publishing file. The reference records digests of those files, and the app test `the_operation_reference_is_current` regenerates and compares the operations | [task packet](authoring-and-tools.md#bounded-task-discovery-sa2) |
| No witness that another body's crossing closes a close-on-use pair in the holder's room | Added to `a_pair_that_closes_on_use_closes_once_a_body_comes_out` | portal extension tests |

The scenario harness gained `play` (a scene in the scenario's room) and
`rewinding_in_room` (the GGRS sync test). With them, the rollback witness
for a cancelling scene is six lines of scene text.

GNU-ton's prelude retreat (`bosses/gnu_ton/prelude.rs`, `flee_to_the_hall`,
a per-room native system with its own exit table, speech and death) is now
two room scenes in `data/cutscenes/gnu_ton.ron`, one per approach room. Four
reusable capabilities made that possible without changing what he does:

| Capability | Meaning | Other uses it opens |
| --- | --- | --- |
| `holds: Cast` on a script | The scene holds only its cast (protected, directed), not the room: the player plays on, and it cannot be skipped or answered (no `Dialogue`) | any scene that plays beside play: a retreat, a heckler, a passing crowd |
| `Say { role, text }` beat | A role's speech bubble over its body | bark lines without dialogue boxes |
| `actor.health_at_most <who> <share>` | A live body at or under a share of its health | phase changes and retreats for any fighter, from scene text |
| `actor.exit_through <who> <zone> <how>` | A departure out of the world: through a door it plays the door's passage, at an edge it goes on touching it; its ticket answers `departed`, its placement keeps the record a death would (not built again), with no death row. Owner-cancellable | any actor that leaves the game for good: a fleeing boss, a merchant leaving town |

Removed: the native system, its scheduling in `bosses/mod.rs`, and its exit
table. One accepted difference: he runs at his own speed, not a hard-coded
330. Witnesses: `beaten_in_his_prelude_gnu_ton_leaves_by_the_door_and_does_not_die`
(passage, both lines, no death, the record kept) and the dev check
`the_approach_leads_to_gnu_tons_arena` (the edge exit), both on demand.

The arena's ladder gate is authored since the fifth iteration (below).

### Fifth iteration: GNU-ton as three actors (2026-12-10; step 4 done 2026-12-11)

The maintainer: the scholar and the two giants are three independent actors
that cooperate; standing on a giant is not riding it. What the encounter
still takes from the mount model (investigated before any change):

| Mount piece | What it does for GNU-ton today | Needed? |
| --- | --- | --- |
| `mounted_on` on the scholar's `BossSpawn` → `RidingOn` + `Mounted` + `PoseOwnedExternally` | the saddle pin (`sync_riders_to_mounts`) carries him while he is "in his saddle" | no: his conductor already places him (`ConductedPose`) whenever he is off it; standing is the back's one-way ground |
| `pilotable_mount_classes: ["giant"]` (`gnu_ton_rider` profile) → `CanPilot` | licence to board | no |
| giant `class: "giant"` (`Mountable`) | the saddle point, rider steering (`steer_mount_from_rider`) | the saddle point is a place on its shoulder; steering: no (the conductor walks it) |
| `MountViewPort` / `MountWalkPort` / `MountLaunchPort` / limb ports | the scholar's conductor reads and moves "the mount the boss rides" (`RidingOn`) | the reads and requests are needed; the addressing by ride is not |
| `PoseHold::Ride` in `drive_bosses` | gives the saddle back after a drive | no, with no saddle |
| `BackLedge` (back, ledges, drawn ledges, hump) | the surfaces Scout and the scholar stand on | yes; already independent of riding (the Hall's whole giant has them and is no mount) |

Encounter completion: the arena gate reads each member's clear through the
room's held view (`HeldSaveView`). `boss.cleared` reads the committed save,
so translating the gate onto it would change what it means. GNU2 falls with
the scholar only because it is an escort that wakes after him
(`boss_successions`); a successor that is not an escort must be beaten.
So the encounter's own rule, derived from authored successions and not from
a game list, is: a boss and every successor that wakes after it are cleared.

Plan, in order: (1) condition composition (`and`, `or`, `not`); (2) conditions
asked in a room (a domain may answer as one room reads it), with
`boss.cleared` and a new `boss.encounter_won` answering from the room's held
view; (3) conditional geometry (ladders as well as solids) on condition
lines, and the arena gate as authored geometry; (4) the scholar addresses
his giants as encounter members, stands on their surfaces, and the mount
link, licence and saddle pin leave the encounter; (5) the retreat's failure
answers once; (6) workshop observations (who injured whom, a named breakable
destroyed, who may take a story object).

Step 4, done (2026-12-11):

- Authored: `BossSpawn.fights_beside` (EntityRef) → `RoomSpec::boss_partners`,
  validated at conversion against the area's enemy spawns. `gnu_ton_arena`
  and `gnu_ton_shoulders` name their giant by it; neither has `mounted_on`.
- Engine: `ConductedHosts` / `conducted_host` (boss domain) give a conductor
  its partner, else a mount the boss rides. Every conduct port (`MountView`,
  `MountWalk`, `MountLaunch`, limbs, wear) and construction's Boss faction for
  a conducted body read it. Mounting itself is unchanged.
- Removed from the encounter: the scholar's `RidingOn`/`Mounted` and saddle
  pin, the `gnu_ton_rider` licence (`pilotable_mount_classes`), the duel's
  `PoseHold::Ride` claim and release, and the rule that the giant takes his
  facing. His conductor poses him at his seat each tick.
- Kept: `gnu_ton_rider` as his boss id (saves-adjacent data, music cues, sheets
  and the renderer's target name it); `BackLedge`; the giant's `Mountable`
  saddle point, which the conductor reads as his seat.
- Step 5, done: each retreat waits on its success or a named failure,
  releases him on failure, and plays once (seen flag), so a failed run is
  neither retried nor announced again ([story sequences](story-sequences.md)
  SS8).
- Step 6, in part (2026-12-11): `breakable.broken <occurrence>` (room
  form too) answers from the breakable's live body, or its terminal
  ledger row once it is no longer built. The raid's breach scene asks the
  barn door itself, and skips the breach for a door remembered broken; the
  native observer's door rule and the `intro_barn_door_broken` flag are
  gone. `actor.wounded_by <character> <attacker>` answers whether a hit of
  that exact body or object (`@brute_bomb`) took a body's health: the
  struck body keeps its last eight wounding identities (`WoundedBy`, the
  attacker and the projectile it threw; rollback-registered). The brute's
  scene waits on it and records `intro_dennis_wounded` itself; the native
  hit rule is gone. A script's `reserves` names the roles whose bound
  object a player may not take while it plays; playback gives that object
  `ErrandPickupOnly` and marks it its own (`SceneReserved`, so another
  owner's reservation is never lifted). The two raid scenes reserve their
  charges. The shipment is data since 2026-12-18: the scene names the
  case, its carrier and the anchor it goes to (`custody.deliver`), then
  writes the flag. The case's standing reservation in the workshop is data
  since 2026-12-18 too: a ground item's `errand_only_where_placed` field
  keeps a press from taking it while it lies in the room it was placed in
  (its `SpawnOrigin::Authored` source), between scenes and across a reload.
  `intro/workshop.rs` is gone.
- Riding witnesses moved to a pirate boarding the arena giant
  (`the_arena_giant`, `board_a_pirate`); `pirate_sky_lookout` still authors
  real riders. Fight debt 16 records the stranded scholar's two roads up.

## Constraints and completion

- Prefer unconstructible invalid states, then local typed/preparation errors,
  then focused native witnesses, then global guards where genuinely global
  properties need them. Delete a guard only after equivalent enforcement is
  demonstrated; no broad anti-guard campaign.
- No arbitrary file size ratchet, blanket module split, speculative framework,
  new ECS/service locator, second simulation, universal scenario DSL or
  parallel gameplay implementation. No repository split as a prerequisite.
- No reopen of completed packets without a reproduced gap. No port-count,
  test-count, schema-count or token-count-only success claims. Keep required
  replay, profile, absence, visual and platform checks where the change needs
  them; local green is not final green.
- Keep the execution queue singular; archive completed receipts per the
  existing planning/link contracts, not by discarding inbound anchors or
  maintainer decisions. Do not enlarge cold-start reading to explain this
  campaign. Use compact source-backed references and generated discovery.

A slice completes when its real customer works, its owner contract and
appropriate validation are updated, and the receipt states the evidence and
limitations. Campaign completion requires working cheap feedback and evidence that the chosen authoring tasks need
less nonlocal knowledge or fewer native edits without weakened correctness.
Unmet targets and other discoveries belong at their existing owners with
concrete next actions; do not keep this coordinating row alive indefinitely
for general engine improvement.
