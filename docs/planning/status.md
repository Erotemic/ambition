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
[`queues/`](queues/README.md). Rulings are in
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

The owners hold the findings, receipts and open acceptance of the 2026-11-29
source reviews:

- [implementation review](engine/implementation-review.md) and
  [remaining gameplay and authoring work](engine/remaining-gameplay-and-authoring-work.md)
  (held-drive lifetime, environmental sound, passage contact sound, required
  named draws)
- [sprite generation](engine/sprite-generation-and-iteration.md)
- [portals](engine/portal-implementation-review.md)
- [ramps and ground support](engine/environmental-collision-profiles.md#native-review-2026-11-29)
- [gameplay composition](engine/first-class-procedural-game-authoring.md#gameplay-composition-review)
- [simulation clock and replay](engine/simulation-authority-and-determinism.md#simulation-clock-and-replay-review)
- [asset replacement and result lifetime](engine/asset-preparation-and-residency.md#asset-replacement-and-result-lifetime-review)
- [combat outcomes and capability lifetime](engine/combat-model.md#combat-outcomes-and-capability-lifetime-review)
- [world objects and consumption](engine/open-world-runtime-and-residency.md#world-object-lifecycle-and-consumption-review)
- [capture admission, motion and release](engine/relationship-endpoints-and-transitions.md#capture-admission-motion-and-release-review),
  with AC3 in [native action completion](engine/native-action-completion.md)
- [mount and possession](engine/control-authority-and-ai-policy.md#mount-and-possession-authority-review)
- [scripted travel](engine/scripted-travel-and-navigation-execution.md)
- [cross-room travel and custody](engine/cross-room-travel-and-custody.md)
- [gameplay music](engine/music-gameplay-review.md)

The [audit frontier](engine/architectural-audit-frontier.md#recommended-next-audit)
names the next audit.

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
  (`session/join.rs::seat_a_joining_participant`) and leaves from a menu
  (`session/leave.rs`). Solo play is the default (Q153). Owner:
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
| Session-owned App state | C03 in [`consolidation/consolidation-plan.md`](consolidation/consolidation-plan.md) — in progress. Move a remaining family only when a two-session test shows a leak |
| Safe reload across every registry | [I2/I3](queue.md#i2i3--finish-independent-content-authoring-and-safe-reload) |
| Truthful minimal engine profiles | A9 profile proof completed; further composition customers are [conditional tracks](tracks.md#queue-cleanup-unselected-or-conditional-residuals-2026-11-06) |
| Persistent world | OW cuts in [`engine/open-world-runtime-and-residency.md`](engine/open-world-runtime-and-residency.md) |

The older statement that netplay is "not a goal this year" is no longer a reliable constraint. The source now includes an in-memory two-App GGRS P2P harness in `game/ambition_app/tests/two_peers.rs`; a local `SyncTestSession` alone is not the extent of the networking tests. Neither proves real-process remote transport, host-authoritative replication, or independent-room session authority. Selection of implementation work still goes through the queue.

## Current execution

[Semantic authorability](engine/semantic-authorability.md) is done
(2026-12-10): `./run_tests.sh --local`, the bounded task packet, operations
answered at their real outcome, durable save sections and one crossing road;
its follow-ups are at their owners. Model evaluation was not run
(maintainer, 2026-12-10).

Read your page in [`queues/`](queues/README.md) before you pick up work. The
five pages are the only list of selected work, and this page does not copy
them. [`queue.md`](queue.md) keeps old rows for their detail. Customer-gated
work belongs in [`tracks.md`](tracks.md) until its prerequisite is met.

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

- `queues/` — executable work only;
- `awaiting-maintainer-decision.md` — open maintainer choices only;
- `maintainer-decisions.md` — rulings;
- focused owner documents — current authority, shape, open work and acceptance;
- `tracks.md` — standing reservoir, not active execution;
- Git history and `dev/` — investigation chronology.

Do not create archive files inside `docs/`. When a document is superseded,
delete or rewrite it.
