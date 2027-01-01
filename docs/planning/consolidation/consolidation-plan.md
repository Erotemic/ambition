# Architecture consolidation plan

**State:** C01, C02, C04 to C07, C10 and C11 are closed. C03 moves one family at a time, and only
when a two-session witness shows a leak. C08 and C09 are open, and no work is selected from them.

This plan ranks the work that removes independent truths. The rank follows authority and lifetime,
not lines of code. The current map is [`architecture-census.md`](architecture-census.md). Jon's
rulings are in [`maintainer-decisions.md`](../maintainer-decisions.md).

## Priority table

| Rank | ID | Opportunity | State | Size | Gate |
| --- | --- | --- | --- | --- | --- |
| 1 | C01 | One live room/session replacement transaction (A10) | ✅ DONE | large | — |
| 2 | C02 | Separate local lifetime/correlation identity from peer-stable provenance | ✅ DONE as [ID-PEER](../engine/simulation-authority-and-determinism.md): every road closed | large | — |
| 3 | C03 | Consolidate session-owned state and reduce reset-only App globals | OPEN — a move needs a two-session leak witness | large | none |
| 4 | C04 | Activated generation mechanics are the only live construction source | ✅ DONE | medium | — |
| 5 | C05 | Collapse live content/session publication onto one admitted candidate | ⛔ DECIDED 2026-09-19: do not start; kept for its regression rule | none | — |
| 6 | C06 | Converge reconstruction roads on one materialization/publication engine | ✅ CONVERGED | — | — |
| 7 | C07 | Explicit composition contracts for required optional authorities | ✅ CONVERGED | medium | — |
| 8 | C08 | Prune compatibility facades and forwarding mirrors | OPEN — later cleanup | medium | — |
| 9 | C09 | Review crate boundaries by semantic ownership, consumers and resolved closure | OPEN — no merge selected | medium-large | For an individual merge: concrete ownership and closure evidence; C03 only when that dependency actually matters |
| 10 | C10 | Separate current planning state from history | ✅ DONE | small | — |
| 11 | C11 | Authority polish: one owner per mechanical fact, no mirror in the rollback kernel | ✅ CLOSED | medium | — |

## Regression rules of the closed campaigns

### C01 — one replacement transaction

There is one road into a live session and one publication authority per level.
`RoomConstructionPlan::replace_live_world` stages the whole replacement in
`PendingWorldReplacement`, builds it hidden under `InactiveCandidate`, verifies a
projected roster, and publishes or drops it. A refusal leaves world N intact. A
candidate session is prepared beside the live one and admitted through
`ShellActivationGates`. Root components, `MovingPlatformSet`, room entities and
content binding are projections of that one decision.

**Regression rule:** a new road that changes the authoritative world must cross a
publication verdict. ⛔ Do not add a flag that selects between a candidate road
and a live road.

Owner document: [construction and reconstitution](../../systems/construction-and-session-lifetimes.md).

### C04 — one generation authority for live construction

`GenerationMechanics` holds one set of registries and no ranking. The caller
picks the authority at a named constructor: `of` (an activated generation) or
`for_live_session` (the live generation, or a refusal). No live rebuild reads App
registries. The LDtk world reload takes `for_live_session` like the other live
roads. A direct composition that rebuilds rooms installs its own scoped
`SessionMechanics` through `install_direct_session_root`, which freezes the
authority from that composition's own preparation.

**Deliberate exception:** `perception_extent_for` keeps its App fallback. It is a
read when a body decides, not a construction road.

**Regression rule:** no anonymous App-global construction fallback returns
(maintainer ruling 2026-09-19, Q144/Q146). Guard:
`an_ldtk_world_reload_rebuilds_the_room_from_the_generation_not_the_app`.

### C05 — decided: do not start

Five of the six values this campaign named are Components on the one session
root, lowered from one `PreparedPlatformerSource` (`PlatformerSessionWorld`,
`PreparedContent`, `PreparedContentIdentity`, `ActiveContentBinding`,
`LdtkRuntimeIndex`). The sixth, `SessionMechanics`, is one App resource with one
installer (`PreparedCandidateSession::adopt`) and one remover (the retirement
reset). Its value comes from the same frozen generation. Moving it onto the root
changes storage kind only, and it makes its optional readers worse.

**Regression rule:** a new value that means "this session is now generation N+1"
goes on the session root, not into a new App global. Re-open this row only on a
measured defect: a reader that sees mechanics disagree with the identity beside
them.

### C06 — one materializer, one verdict skeleton

- One private materializer, `spawn_contents_for`, under two public wrappers:
  `spawn_contents` (session activation) and `replace_live_world` (room
  transition, death and checkpoint restore, New Game, LDtk dev reload).
- Replay, checkpoint restore and New Game record a transition intent and ride the
  room-transition road. New Game is a checkpoint restore to the fresh baseline.
- Every road that waits on a room verdict calls `rooms::settle_publication`. It
  reads this publication's verdict once, runs the matching arm and retires the
  receipt on both arms.
- Activation is deliberately separate: `PreparedCandidateSession::adopt`
  finalizes, then promotes or discards a whole candidate session.

**Regression rule:** a new road calls `settle_publication`; it does not read a
verdict itself. Keep each road's retention filter explicit (`RoomResident` for
transitions and dev reload, the wider `RoomScopedEntity` sweep for New Game).
Do not merge those filters.

### C07 — explicit composition contracts

- Each optional read of a session-owned canonical authority names what its `None` means, in a
  closed class vocabulary: [session-authority-none-arms.md](session-authority-none-arms.md).
  `scripts/checks/check_session_authority_none_arms.py` holds the table to source.
- Each supported profile installs every capability that it does not omit, validates its session-edge
  parameters, and refuses content that needs an omitted capability
  (`ambition_platformer2d_host/tests/supported_profiles.rs`).
- A session-gated composition with no active scope refuses to mint a session root.
- A root that a room publishes into refuses the room when it holds no `ActiveContentBinding`
  (`stage::tests::a_direct_root_with_no_content_binding_refuses_the_room`).

**Regression rules:** a new optional read of a canonical authority gets a row, or the check is red.
Do not make a required authority optional so that a fixture can skip it. The fixture installs it.

## C03 — session-owned state and reset-only App globals

A remaining member moves only when a two-session witness shows that its value leaks from one
session into the next. The count is not the goal.

### Governing rule (maintainer ruling 2026-09-19, Q132)

> If mutable state can legitimately hold different values for two sessions,
> generations, participants or timelines that could coexist during preparation,
> handoff, rollback, multiplayer or testing, it must carry the appropriate
> explicit scope rather than relying on anonymous App-global singleton identity.

- The test is "could two coexisting sessions differ here?", not "is it a
  resource?" or "does it reset?".
- Explicit scope does not mean a child entity of `SessionRoot`. A keyed or scoped
  resource also satisfies it.
- Out of scope: prepared immutable data, true application infrastructure, and
  user settings and save data (separate authorities that enter a session only
  through admission).
- There is exactly one canonical live `SessionRoot`. A candidate carries
  `CandidateSessionRoot` and must never count as a canonical root.

### The session-root aliases

| spelling | what it is |
| --- | --- |
| `SessionWorldRef<T>` | `Single<Ref<T>, With<SessionRoot>>` |
| `SessionWorldMut<T>` | `Single<&mut T, With<SessionRoot>>` |
| `live_session_world_root` | the root whose scope is the active scope |
| `session_root_for_scope` | a named scope's root, through the disabling marker |
| `SoleLiveRoom<T>` | `Single<Ref<T>, With<RoomInstanceRoot>>`; one-live-room debt, not a session alias |
| `SoleLiveRoomSpec` | the authored spec of the one live room; same debt |

`SoleLiveRoomMut<T>` is deleted: its last user, Smash's respawn platforms, writes each protected body's own live room.

The table states alias semantics. Query source for current callers. The census
row `BEVY-SESSION-ROOT` owns their classification. The `SoleLiveRoom*` readers
belong to [open-world runtime and residency](../engine/open-world-runtime-and-residency.md).

The `Single` semantics is the engine's meaning (Q132). The scope-aware helpers are
for lifecycle code that sees both sides of a handoff. Guards:
`the_shipped_app_never_holds_two_session_roots_across_a_handoff` and
`scripts/checks/check_session_root_construction_is_declared.py`.

### How to move one family

1. Run `python3 scripts/measure/architecture_census.py` and confirm the list.
2. Say whether the value must exist before `SessionRoot`, only in a live session, or only for
   presentation.
3. For a rollback-registered value, record the key and the restore boundary first. A rollback key is
   a wire identity. Do not rename it to match a type.
4. Choose storage from semantics: a `SessionRoot` component for live-session state, a session-keyed
   coordinator when the value must exist before the root, and an App resource only for a real process
   lifetime.
5. Give the value to the root with `require_on_session_root`, which also fills a root that exists.
6. Delete the old reset after the new owner is the sole authority.
7. Write the witness with two roots: session A holds a value, a candidate beside it holds none and
   changes none, and after the swap B starts from the default.
8. Keep direct Bevy queries. Do not add a generic state container.

A load installs the durable horizon of a candidate before the promotion of its root. Write the
checkpoint half onto the candidate (`CandidateCheckpointBaselines::adopt_onto`), not through the live
root.

Leave `SessionMechanics` where it is (C05). The session scope of `BaseGravity` is open.
`SlotInteractionState` lives in `ambition_characters::control`, below `shared_tangle`, so its move
needs a seam.

### Constraints

- The reset is legal today because it lands before frame zero. Storage on a root
  built inside the provider step is on the other side of that boundary. Re-derive
  the rollback-mutator answer per value.
- ⛔ Do not register `AbandonedCheckpointOperation`. It is a local preparation
  fact that two peers need not agree on.
- `SimTick` and `ImpactHitstop` reset at activation (Q128). A migration that moves the tick
  moves the start of the timeline. Keep the reset on the activation edge.

## C08 — prune compatibility facades and forwarding mirrors

`ambition_platformer2d` holds most of the workspace's cross-crate `pub use` statements. It re-exports
and does not own.

- Remove an internal mirror path when its consumer moves to the owning crate.
- Keep the deliberate public names.
- Do not do this work during a large ownership migration.

**Done when** internal imports name the owner, and the public facade is small enough to describe.

## C09 — review crate boundaries by ownership, not size

No merge is selected. [ADR 0039](../../adr/0039-evidence-based-crate-boundaries.md) gives the test: semantic
ownership, resolved consumer closures, and a reversible branch experiment.

- Size is a navigation signal, not a split rule.
- Split only at a proven independent owner. Merge only a boundary that forwards one tightly coupled
  owner.
- A wrong merge increases dependency fan-out. A wrong split adds wiring and compile time.
