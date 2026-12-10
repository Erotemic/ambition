# Planning status

**Direction and evidence, reviewed 2026-11-29:** The
[reassessment](engine/architecture-reassessment-and-composable-multiplayer.md)
requires optional rollback and peer-play without a company-run server, while
keeping network topology and crate consolidation open. The GGRS harness and
later [production hosted room replay](engine/island-rollback-and-compact-peer-input.md)
have receipts for their named native cases. Those results do not establish
every mechanic under independent room replay or complete the persistent-world
product. Keep each receipt's scope when extending the architecture.
This page is a short orientation snapshot. Live execution is in
[`queue.md`](queue.md). Rulings are in
[`maintainer-decisions.md`](maintainer-decisions.md). Open choices are in
[`awaiting-maintainer-decision.md`](awaiting-maintainer-decision.md). Durable
architecture is in
[`../architecture/engine-architecture.md`](../architecture/engine-architecture.md)
and the focused owner documents.

Do not copy counts or row history into this page. A copy does not get the
corrections that the owner row gets.

## Current architecture posture

Ambition is converging on **one mechanical owner per fact, plus explicit
projections**. Bevy is the normal implementation substrate. Custom engine
mechanisms exist only for semantics Bevy does not define: rollback authority,
deterministic identity, content generations, transactional
construction/publication, session ownership, and persistence/custody.

The [current implementation review](engine/implementation-review.md) inspects
`c903d99e8c2e` on 2026-11-29. It preserves the completed action payload,
input/observation, local construction and base simulation build cuts. Its
remaining directions complete contextual action selection, authored action
linkage, actual native outcomes, explicit door clearance, and work selected
from reader demand. Owners hold acceptance; the queue holds order. This was
a source and exported-evidence review, not a fresh gameplay or timing run.

The [remaining-work reconciliation](engine/remaining-gameplay-and-authoring-work.md)
at `9192714287d8` confirms that the delivered audits and cumulative chargen/Alice
source are present. It corrects the empty-geometry plan to preserve Hash's
authored catches, and records held-drive lifetime, listener-owned environmental
mixing, passage contact delivery and required named-draw identity. These are
source findings with native acceptance still owed. Generated assets and omitted
dirty work are outside the source archive.

The focused [sprite generation review](engine/sprite-generation-and-iteration.md)
now has landed G1–G6 receipts for demand, resolved geometry, semantic points and
boxes, tween policy, preview and frame/atlas reuse. Recent publication-memory
cuts are also present. Existing G1/G4 own the remaining Alice preparation,
real-store measurements, unchanged-sequence validation and worker memory work.
The Alice pose/contact pass is retained; it does not prove the remaining moves,
combo transitions or a fresh in-game publication. Existing family, runtime-part
and immutable-publication boundaries stay in place.

The [portal review](engine/portal-implementation-review.md) preserves landed
kernel crossings, contact/support work and per-observer windows. Its remaining
cuts complete motion attempt ownership, clock conversion, early accepted
history, exact obstruction response, held-pair retirement and one selected
presentation sample. Small source-derived arithmetic fixtures support the
cases; native acceptance and current performance evidence remain pending.

The [ramp and ground-support review](engine/environmental-collision-profiles.md#native-review-2026-11-29)
preserves the hybrid profile plan and narrows its next native work: footprint
support recognition, live slope execution bounds, admitted grounded paths,
consistent support eligibility and interval-aware carry. Current map extraction
locates the Hobford dog and ramps but does not reproduce the snag. Flat zones
retain existing rectangle/index/cache paths; a mixed-room control measures the
remaining support-preparation cost. Data preparation and native pose admission
precede new fighter/dog profiles. The broad ECP track remains unselected.

The [gameplay composition review](engine/first-class-procedural-game-authoring.md#gameplay-composition-review)
preserves the external Rhai/WASM/linked-Rust authoring receipt, prepared
dispatch, starting-image reuse and native local construction. Its next owner
corrections preserve full schema identity in scripts, restore returning
durable schemas, validate original costs, distinguish failed source scans,
attempt every retirement subscription and apply simulation authority to
construction quotas and creator-owned retirement. A smaller initial-state
equivalence correction stays with the host. These findings use source and
small branch models at `c903d99e8c2e`; native and replay acceptance remains
pending. No new runtime or general orchestration framework is selected.

The [simulation clock and replay review](engine/simulation-authority-and-determinism.md#simulation-clock-and-replay-review)
adds four bounded source findings: the action-budget producer omits gameplay
dilation; fixed autoplay history is captured before acquisition and sampled
again during replay; partial replay can replace foreign input-recording
columns; and a recreated lift lacks the native key needed for its next
retirement. Existing action, admitted-input, GGRS mechanism and room-replay
receipts stay done. Native acceptance remains open. CW2's typed admission,
per-room credits, settlement and retirement owner tests are implemented;
its remaining hosted and replay-horizon limits stay with the owner. The
alternate tick-rate campaign remains a plan.

The [asset replacement and result lifetime review](engine/asset-preparation-and-residency.md#asset-replacement-and-result-lifetime-review)
adds four bounded source findings: a pending quality change can remove the
selected rig; multi-room parallax can retain a previous tier; room readiness
can retain a manifest after its selected dependencies change; and root-owned
part answers can outlive their rig producer. A6, A7 and PVS-2 own these
corrections. Character tier convergence, per-live-room retirement, prepared
rig bindings, the shared local sample and music preparation remain landed.
Small branch models support the findings at `c903d99e8c2e`; native acceptance
and performance measurements remain open. No new residency budget or general
asset service is selected.

The [combat outcome and capability lifetime review](engine/combat-model.md#combat-outcomes-and-capability-lifetime-review)
adds four source findings: outgoing home-marker melee scaling changes authored
zero to one; resolved hitlag can copy an older body timer; a surviving
returning shot can emit a feature-side landing area; and a released body can
retain the room restriction written while it was driven. CR1, projectile
flight and the existing capability projection own these corrections. Typed
hit reactions, move interruption, effect application slices and admitted
retained-target sweeps are implemented and remain credited. The source/branch
models at `c903d99e8c2e` are not native or performance receipts.

The [world-object lifecycle and consumption review](engine/open-world-runtime-and-residency.md#world-object-lifecycle-and-consumption-review)
at the same source preserves the completed breakable owner, shared exchange
calculation, loaded consumption fixtures, IR1–IR4 and CW2's pressure correction.
It finds two remaining reconstruction handoffs. A local return timer can
disagree with its retained session deadline after room slowdown or hold. A
rebuilt creator can select current retained items while its mint counter is
raised only from checkpoint recipes. Transfer the remaining live interval at
admitted retirement, and raise a new creator's counter from the same admitted
item horizon used by construction. Preserve sharing, cached checksums and
the prohibition on scanning later live descendants during replay. These are
source/model findings; native acceptance remains open.

The [capture admission, motion and release review](engine/relationship-endpoints-and-transitions.md#capture-admission-motion-and-release-review)
refines hit-grab reaction replacement and identifies repeated throw effects,
a new grant invisible to same-cut release, and buffered maneuver spending
while held. AC3 requires the winning acquisition, accepted reaction context
and first admitted pose. REL5 consumes terminal operations once and settles
owned claims with the effective pair. REL6 projects held-body displacement
ownership while preserving capture's own hit-release policy. Source and small
branch models support these cases; native acceptance remains open. REL1/REL2,
A1/A2, native REL3, AC1/AC2 and ISL-3a history scoping stay implemented; only
the named hosted split-capture proof remains owed at that continuity seam.

The [mount and possession authority review](engine/control-authority-and-ai-policy.md#mount-and-possession-authority-review)
finds two further native transition gaps. Competing autonomous revivals can
both receive Ride pose holds although only one gets the saddle. REL7 makes
each rider grant conditional on the same accepted saddle decision. During
local room replay, possession cleanup can mistake hidden foreign endpoints
for removed bodies; restoring the live resource row leaves the target claim
missing. Scope the transition's record and component writes before loss
interpretation, retaining actual local removal. The existing active-licence
limit now has a prepared-character publication witness, including compatible
regrant. These remain source/model findings requiring native acceptance.
The mounted weak/strong launch, first-free-step velocity comparison, A4
two-seat/rollback and REL3 retained-source companion receipts stay completed.

The [scripted travel review](engine/scripted-travel-and-navigation-execution.md)
at `fd607443742c` finds three continuation gaps: a mounted script's walk can
outlive a true ride end; a conversation-held follower can spend retries
before its output is discarded; and Life can remove or consume a scripted
Visit without owning that operation. Native story failures and accepted
departures refine SS8's existing result work. Shared integration, actual-state
arrival, direct flat walks, E4/cache work and completed role/skip receipts
remain in place. This was source and test-source review; native acceptance
and performance results are not claimed.

The [cross-room review](engine/cross-room-travel-and-custody.md), also at
`fd607443742c`, finds that a resident NPC's held item can be omitted from
its transfer group. Membership and source suppression need the native
item owner's disposition. Direction also lacks the current gate/link and
destination distinctions used elsewhere; actual arriving bodies need
physical admission. Dormant retirement must settle the full supported
group, and direct live travel must publish its affected history cut before
a destination can rewind. These are source findings and authored placement
arithmetic, not executed native results. Preserve REL3's existing native
relations, IR1–IR4, lone-dog bookings and participant ISL-3a.

The [gameplay music review](engine/music-gameplay-review.md), also at
`fd607443742c`, finds lost narrative request scope, a retry claim that
outlives the cut-rope boss attempt, and terminal failure after two missed
transition admissions. It also links two actual authored customers to
remaining game policy: Inugami's intro/body loop and GNU-ton's retained
intro ring. MUS5–MUS7 use current native owners and preserve completed
MUS1–MUS4/MA1 and the existing software captures. MUS8 is a further data/script
state-selection capability, with a hardcoded reinforcement rule as its
first current customer. Evidence is source/test-source and authored span
arithmetic; no new native playback or listening result is claimed.

The [recommended next audit](engine/architectural-audit-frontier.md#recommended-next-audit)
continues combat and movement sound feedback with an accepted impact/landing
and a held ability. Listener-environment and passage-contact findings are now
recorded. Check the remaining authored cue/lifetime path through interruption,
body removal and confirmed delivery. Preserve current sound/effect owners.
The wider reload question remains unselected.

## Converged shapes

These are implemented shapes as of their cited baselines, not irrevocable choices; re-examine the source and maintainer's updated direction before extending them.

- **One constructor, candidate publication.** Fresh session, room transition,
  same-room replay, New Game and save restore use one construction model. A new
  session or room is built as a hidden candidate, verified, and published at one
  switch. A failed candidate leaves the live world unchanged. (Consolidation
  C01, C04 and C06 are closed.)
- **One canonical `SessionRoot`.** A candidate carries `CandidateSessionRoot`
  until it is published (`Q132`).
- **Several live rooms.** Each live room is a root entity; entities carry an
  `InRoomInstance` stamp; each view draws the room it frames. A second seat
  joins with an explicit Start press at the primary's room
  (`session/join.rs::seat_a_joining_participant`); the Q153 ruling of
  2026-10-19 (a solo default, an opt-in join, a menu leave) is queue row
  LOCAL-PLAY-MODES. Owner:
  [`engine/open-world-runtime-and-residency.md`](engine/open-world-runtime-and-residency.md).
- **Content is data, and it reloads.** Content packs compile through
  `ambition_content_pack::compile`. A running session reads the content
  generation it was prepared against (`SessionCast` for the cast). Duplicate
  Rust content tables are migration scaffolding (`Q104`); registry changes use
  explicit lifecycle semantics (`Q110`).
- **Rollback-safe mechanical editing.** Live editors use a
  proposal/admission/publication boundary. A new editable domain extends that
  protocol; it does not add a second rollback road.
- **Durable save state rewinds.** Every writer of hashed save state runs in the
  simulation schedule. Disk I/O stays outside the simulation.
- **Mechanical identity is mechanical.** The rollback schema fingerprint
  hashes each row's mechanism token, not its prose `detail` (`Q122`).
- **An unhealthy rollback session is refused.** The harness step fails on an
  invalidated session instead of stepping it (`Q138`).
- **Rigged sprites are on** in the shipped game. Owner:
  [`engine/runtime-rigged-sprite-animation.md`](engine/runtime-rigged-sprite-animation.md).

## Campaign ownership

| Campaign | Where it is tracked |
| --- | --- |
| One owner per mechanical fact | [AUTHORITY-POLISH](queue.md#authority-polish--one-owner-per-mechanical-fact-and-no-mirror-in-the-rollback-kernel---done-2026-10-09) (C11, closed on a fresh census 2026-10-09) |
| Session-owned App state | C03 in [`consolidation/consolidation-plan.md`](consolidation/consolidation-plan.md) — OPEN, not started in the consolidation ledger; reassess from HEAD before scheduling |
| Safe reload across every registry | [I2/I3](queue.md#i2i3--finish-independent-content-authoring-and-safe-reload) |
| Truthful minimal engine profiles | A9 profile proof completed; further composition customers are [conditional tracks](tracks.md#queue-cleanup-unselected-or-conditional-residuals-2026-11-06) |
| Persistent world | OW cuts in [`engine/open-world-runtime-and-residency.md`](engine/open-world-runtime-and-residency.md) |

The older statement that netplay is "not a goal this year" is no longer a reliable constraint. The source now includes an in-memory two-App GGRS P2P harness in `game/ambition_app/tests/two_peers.rs`; a local `SyncTestSession` alone is not the extent of the networking tests. Neither proves real-process remote transport, host-authoritative replication, or independent-room session authority. Selection of implementation work still goes through the queue.

## Current execution

[Semantic authorability](engine/semantic-authorability.md) coordinates the
next architecture slices around real authoring customers, local verification
and bounded discovery. It retains the existing product order, owner plans and
routine verification gates. SA1 (`./run_tests.sh --local`) landed 2026-12-10;
model evaluation is not run (maintainer, 2026-12-10).

Read the rows in `queue.md` before you pick up work; the queue is the only list
of selected executable rows, and this page does not copy it. The active queue
currently uses one P0 section; the numbered **Current order and selection**
section at its top supplies the actual cross-campaign order. Do not infer a
separate P1 tier from historical plans. Customer-gated work belongs in
[`tracks.md`](tracks.md) until its prerequisite is met.

A row that waits on a maintainer ruling names it in its `**Blocked by:**`
field. `scripts/checks/check_blocking_set_names_every_gate.py` keeps those fields and
the blocking-set table in `awaiting-maintainer-decision.md` in agreement.

If a row closes, remove it from the queue unless another open row needs a short
receipt.

## Evidence discipline

Keep source facts, inferred behavior and runtime claims apart. Do not turn a
static observation into a runtime claim. Re-run the measurement that supports a
number before you use it as a new baseline. The architecture census marks each
claim `SOURCE_CONFIRMED`, `SOURCE_INFERRED`, `DOC_CLAIM`,
`NEEDS_COMPILED_VERIFICATION` or `NEEDS_RUNTIME_VERIFICATION`. Counts are
campaign observability, not quality budgets.

## Planning control plane

Use the planning tree as [`README.md`](README.md) says:

- `queue.md` — executable work only;
- `awaiting-maintainer-decision.md` — open maintainer choices only;
- `maintainer-decisions.md` — rulings;
- focused owner documents — current authority, shape, open work and acceptance;
- `tracks.md` — standing reservoir, not active execution;
- Git history and `dev/` — investigation chronology.

Do not create archive files inside `docs/`. When a document is superseded,
delete or rewrite it.
