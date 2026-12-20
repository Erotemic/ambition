# Room-transition loading

**2026-11-04 peer-travel correction:** A ready ordinary crossing now applies
on the shared GGRS input timeline, including rollback/replay, without rebasing
or holding an unrelated participant's simulation. Its preparation and
viewer-specific cover remain distinct. Checkpoint restores and explicit
rebuilds continue to require the confirmed lifecycle barrier; remote external
transport and broader feature checks are not complete. See
[peer room commits](peer-room-commit-protocol.md),
[architecture reassessment](architecture-reassessment-and-composable-multiplayer.md)
and [ADR 0029](../../adr/0029-direct-gameplay-reveal-is-readiness-gated.md).
**State:** OPEN for measured transition latency, residency quality and broader
external peer verification, **not** for reimplementing an ordinary-travel rebase.
The [checkpoint protocol](checkpoint-restoration-protocol.md) is normative for
restore inputs, cancellation, prefetch coherence and domain mutation timing.

## Current contract

A room-publication transition is not a direct mutation request. It progresses through one
prepared lifecycle transaction:

```text
intent
  -> resolve target / carry policy
  -> prepare target construction plan
  -> readiness / authorization
  -> commit authoritative room change
  -> verify / publish
```

The eager/headless and rollback hosts consume the same construction semantics.
They differ only in when commitment is authorized.

Direct autonomous direction/errand travel is a separate current path: it
can move between already-live rooms or book a durable body into a dormant
room without construction. The [cross-room review](cross-room-travel-and-custody.md)
owns its missing native custody, route/arrival admission and history cut.
Share those facts with the existing owners; do not add room loading or
presentation readiness to an NPC's already-live transfer merely to reuse
this coordinator. A dormant booking requires supported dispositions for
the actual carried group before retirement.

A crossing publication names the live room it leaves and carries a
`LiveRoomSuccession`: it replaces that room, opens a second live room while
another seat stays, or joins a live room another seat holds. A crossing does
not stop or reset another live room. Both hosts keep simulating other live rooms
while one room loads. The succession rules are owned by
[`open-world-runtime-and-residency.md`](open-world-runtime-and-residency.md).

### Eager host

An eager host may commit a ready transition at its lifecycle boundary because no
speculative rollback history can restore an earlier room.

### Rollback host

**Ordinary peer travel:** the admitted crossing is prepared against its frozen
content/room plan, then applied through shared frame-input verdicts on the
simulation timeline. Both peers apply on the same frame; rollback may replay or
withdraw a speculative crossing. An ordinary crossing does not install a new
GGRS generation. Presentation covers and confirmed arrival effects are scoped
to the initiating participant and do not select the commit frame. The
[peer-room protocol](peer-room-commit-protocol.md) owns the precise validation,
checksum, cancellation and lifetime gates.

**Checkpoint restore or explicit room rebuild:** the separate
`commit_confirmed_lifecycle` road waits for confirmed authorization and the
validated construction/readiness transaction. It commits through the
lifecycle barrier and installs the new GGRS frame-zero baseline. Do not apply
this reset path to an ordinary crossing, or bypass it for a whole-session
reconstruction.

## Session ownership

Rollback confirmation is read for the current gameplay `SessionScopeId` through
`SessionRollbackConfirmation`. A stale/unrelated session's rollback authority
cannot make the current session's transition unhealthy.

Acceptance covers Smash -> title -> Ambition under the rollback host and
adverse local-session/shell ordering. ADR 0027 owns the lifetime rule.

## Construction authority

Room transition does not own an alternate constructor. The prepared target plan
uses the same typed domain construction lanes as ordinary room construction.
Further convergence with replay/restore belongs to
[`construction-and-reconstitution.md`](construction-and-reconstitution.md).

## Current performance evidence

Transition latency is primarily an asset/readiness/residency measurement,
separate from ordinary peer crossing authorization. Existing measurements
showed substantial asset work around room/session activation; render-device
materialization can dominate visible stalls. Do not infer a synchronization
protocol from a loading-screen timing problem.

Use [`asset-preparation-and-residency.md`](asset-preparation-and-residency.md) for
asset demand/materialization/residency architecture and
[`performance-and-iteration.md`](performance-and-iteration.md) for current
measurement guidance.

## Remaining work

### T0 — keep a valid crossing when its destination changes

**Open. First release blocker for the [Act Zero opening](../game/act-zero.md).**
The player pressed Interact once, saw the cover, then found themselves back
inside. Both reports name the same destination and the same Track B error.

| UTC on 2026-12-20 | Sequence | Source to destination | Error at |
|---|---|---|---|
| 02:09:09.652821 | 36 | `hobford_cottage` → `intro_hobford` | 02:09:09.859829 |
| 05:42:22.223087 | 9 | `hobford_plough` → `intro_hobford` | 05:42:22.424904 |

Both report `cover_required=true` and `the prepared destination no longer
matches its occurrence continuity`. The second starts at frame 24823.
The trigger worked. Staging refused publication. Neither report identifies
the changed record. The image census does not establish the cause.

1. **Observe before changing behavior.** In
   `ambition_platformer2d_runtime/src/room_transition/commit.rs`, follow
   `RoomTransitionApplication::stage` for a destination that must be built.
   Distinguish failure of `RoomContinuity::select` from rejection by
   `plan.matches_continuity`. On refusal, correlate the load sequence,
   intent and attempt, source instance, destination, subjects, capture and
   commit frames, content epoch, prefetch promotion and selected restore
   input. Report the first changed dependency the plan actually consumed
   (occurrence identity and disposition, or minted item baseline). Preserve
   the selection error. Keep comparison detail off the normal frame path.
2. **Reproduce the race.** Extend the scenario behind
   `two_players_two_live_rooms::a_changed_destination_continuity_refuses_before_retiring_any_live_room`.
   Delay readiness between preparation and commit. Move a resident into
   or out of the destination through a journey. Repeat with a changed
   item and with a change outside the plan's dependencies. Check an
   uncached plan and a promoted neighbour. Also walk out of each reported
   building during active town traffic. Use one press and release it.
   Observe the actual selected operation and room after the cover clears.
3. **Renew preparation at the transaction boundary.** Keep the existing
   pre-mutation refusal of stale plans. On a recoverable mismatch for an
   ordinary crossing, keep the admitted intent, source and body identities.
   Invalidate the obsolete capture, candidate, authorization and readiness
   for that attempt. Select current inputs, rebuild affected work, check
   presence, construction, placement and assets, then authorize again.
   Match results to their attempt so a late completion cannot publish.
   Check again at commit. Reuse work only when its inputs still match.
   Clearing `CapturedRoomPreparation` on cancellation fixes stale pins on
   the *next* attempt. Returning `Retry` with the same inputs cannot fix
   this press. Inspect `loading.rs`, `prefetch.rs`, the publication plan
   and `ambition_platformer2d_rollback_ggrs/src/lifecycle_commit.rs` together.
4. **Keep authority intact.** Use the same failure classification for eager
   and rollback hosts. Keep ordinary crossings on the shared input timeline.
   Preserve pinned checkpoint inputs and confirmed rebuild rules. Do not
   replace a missing subject, take a later request's slot, pause the town,
   or rebase a failed crossing. A live-room join uses its own current
   world. A reset, superseding operation or invalid subject ends the old
   attempt. Bound retries for continuous churn. If a valid destination
   cannot be obtained, release cover and holds, keep the source playable,
   explain the failure and allow another press. Never loop behind black.
5. **Close on behavior.** After a finite change, one request publishes
   once, lands clear, and retains each traveler, resident and item once.
   An unrelated change does not restart the load. Force a second change,
   a late completion, cancellation and reload. Confirm no duplicate event,
   ghost, lost item, stale capture or stranded cover. Repeat with a second
   seat that stays behind, and replay the authorized crossing. Keep the
   existing stale-plan refusal witness and a regression for successful
   recovery through the host.

Separately exercise reset → immediate workshop entry → hold right, a delayed
entry, and both mine doors. Capture landing gap, actual solids, first steps,
zone contact, lifecycle owner and any out-of-bounds trace. Zero overlaps
means the body is clear. It does not prove there is a floor. A short drop
can be intentional. Check map endpoints and door cues independently.

### T1 — measure user-visible transition latency on representative rendered hosts

Keep the measurement stages separate:

- target resolution/preflight;
- source I/O and decode;
- asset insertion/preparation;
- render-device materialization;
- construction commit;
- presentation readiness.

Do not quote a headless preflight time as a rendered transition budget.

### T2 — make prefetch/residency policy explicit where measurements justify it

When the player waits, and what a loading screen may be made of, is
[`readiness-driven-room-transitions.md`](readiness-driven-room-transitions.md)
(Jon, 2026-10-04: a loading screen only when the room is not ready at the door).

A room transition requests what the next room needs through the asset
preparation/residency authority, not ad hoc eager loading. Do not prefetch
every neighbour.

[MUS3](music-programs-and-playback.md#mus3--prepare-entrances-and-plan-transitions-on-the-correct-clock)
adds anticipated music entrances and immediate continuations through that
same bounded demand. The current manifest is image-based; music catalog
registration is not decoded-media readiness. Preparation must not claim
playback, select a winner, or make local audio hardware a simulation/peer
commit requirement. The music transport owns the permitted overlap and
late-entry result.

Current shape:

- Neighbour prefetch is bounded: `NEIGHBOR_PREFETCH_ROOM_BUDGET = 4`
  (`crates/ambition_platformer2d/src/world_flow/room_transition_assets.rs`). Excess
  neighbours are skipped as whole rooms, because cached manifests are promoted
  only when complete.
- Parallax has an eviction counterpart: `ParallaxLayerSet::retain_themes` (API)
  and `retire_departed_parallax_themes` (policy: keep the active room's theme
  and its one-hop neighbours', the same set the prefetch loads).
  `scripts/measure/measure_parallax_retire.sh` verifies that retired images leave
  `Assets<Image>`.

Open: character pages, FX sheets and boss sheets have no retire. One stated
residency authority does not exist yet. That is open work 4 in
[`asset-preparation-and-residency.md`](asset-preparation-and-residency.md).

### T3 — keep carry/retention semantics lifecycle-owned

Possession/body/item carry policy must derive from explicit lifetime/custody
semantics. Do not add special transition-only mirrors for populations that the
construction/reconstitution model should understand.

### T4 — external/P2P transport and reset-path verification are trigger-based

Ordinary peer travel already has a shared-frame coordination protocol and
focused delayed-peer/replay witnesses. Real multiprocess transport, additional
content/disagreement cases and the distinct confirmed barrier for checkpoint
restore or explicit rebuild still require feature/customer validation. Do not
reintroduce a whole-session rebase for normal travel.

Owners: [`netcode.md`](netcode.md) and
[`peer-room-commit-protocol.md`](peer-room-commit-protocol.md).

## Invariants

- a transition has one target plan and one readiness/authorization result;
- a failed preflight/readiness check does not publish a half-constructed room;
- ordinary peer crossings may be applied and replayed on shared rollback
  frames, while checkpoint restores/rebuilds retain a confirmed barrier;
- eager and rollback hosts use the same semantic room constructor;
- session A's rollback health cannot block session B's room transition;
- carried/persistent populations follow lifetime/custody policy rather than
  transition-specific special cases;
- asset work is measured by stage before a residency/prefetch mechanism is
  generalized.

## Acceptance

- direct/eager and rollback-host transitions reach equivalent authoritative room
  state for the same prepared content and durable facts;
- a possessed/carried body and its legitimate custody state survive a real door
  transition according to policy;
- an invalid target/readiness condition retries/refuses without publishing a
  partial transition;
- cross-game shell lifecycle leaves the new session able to transition rooms;
- external/P2P acceptance preserves the shared-frame ordinary-crossing
  protocol and confirms reset/rebuild barriers separately, without relying
  solely on local in-memory tests.

## Admission and publication are separate failure boundaries

[A1](actor-monolith-work-frontier.md) requires a checkpoint route attempt to
observe lifecycle admission before it latches progress. F9 also requires domain
restorers to stop interpreting a raw reset as admitted authority. A request can be
refused; it is not evidence that either a room transition or domain restore should
happen. Prepare a checkpoint transition from its pinned continuity input; do not
modify live ledgers just to make the ordinary builder see checkpoint state.
Preserve the startup road's non-gameplay-gated installation and reset's public
phase ancestry.

The word transaction has a limit here:
raw Bevy construction commands can have effects that post-commit verification
cannot undo. Verification must prevent normal publication of a failed candidate,
but retaining the prior room needs a separately staged and constrained operation.
Do not promise that stronger guarantee from the existing recipe API.

Record failures by stage: preparation, authorization, command application,
verification, baseline installation and presentation reveal. A timeout/retry must
not publish a stale attempt after a later room selection. A10 only broadens
rollback/cleanup guarantees when a concrete customer and fixture require it.
