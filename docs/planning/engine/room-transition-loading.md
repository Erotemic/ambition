# Room-transition loading

**2026-11-04 peer-travel correction:** A ready ordinary crossing now applies
on the shared GGRS input timeline, including rollback/replay, without rebasing
or holding an unrelated participant's simulation. Its preparation and
viewer-specific cover remain distinct. Checkpoint restores and explicit
rebuilds continue to require the confirmed lifecycle barrier; remote external
transport and broader feature checks are not complete. See
[peer rollback](../../systems/peer-rollback.md#a-room-crossing-between-peers),
[room transitions](../../systems/room-transitions.md)
and [ADR 0029](../../adr/0029-direct-gameplay-reveal-is-readiness-gated.md).
**State:** OPEN for measured transition latency, residency quality and broader
external peer verification, **not** for reimplementing an ordinary-travel rebase.
The [checkpoint protocol](../../systems/checkpoint-restoration.md) is normative for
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
room without construction. The [live-room contract](../../systems/live-rooms.md#crossings)
owns custody, route selection, arrival checks and confirmation.
Share those facts with the existing owners; do not add room loading or
presentation readiness to an NPC's already-live transfer merely to reuse
this coordinator. A dormant booking requires supported dispositions for
the actual carried group before retirement.

A crossing publication names the live room it leaves and carries a
`LiveRoomSuccession`: it replaces that room, opens a second live room while
another seat stays, or joins a live room another seat holds. A crossing does
not stop or reset another live room. Both hosts keep simulating other live rooms
while one room loads. The succession rules are owned by
[`live-rooms.md`](../../systems/live-rooms.md#crossings).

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
[peer-room protocol](../../systems/peer-rollback.md#a-room-crossing-between-peers) owns the precise validation,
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
[`construction-and-session-lifetimes.md`](../../systems/construction-and-session-lifetimes.md).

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

**Fixed in `d8f8df7b62`.** The Plough and cottage exits could cancel a
valid crossing when a resident changed the destination during preparation.
The host now rejects the stale plan before publication. It keeps the same
request and cover, captures the current inputs and checks readiness again.
Each attempt has its own authorization. Keep retries bounded and checkpoint
inputs fixed. A peer renews the preparation on the shared simulation frame.

The two `two_players_two_live_rooms::a_changed_destination` tests check
refusal before retirement and recovery after two changes. One press at
each exit reached `intro_hobford` with one copy of the resident.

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
[`room-transitions.md`](../../systems/room-transitions.md#readiness)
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

Open: the prefetch budget is a number of rooms, not resident bytes, and a room
that leaves the nearest set is prepared again on return. The visible upload
budget (`VISIBLE_UPLOAD_BYTES_PER_FRAME`) is a starting value. Images keep a CPU
copy after upload.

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
[`peer-rollback.md`](../../systems/peer-rollback.md).

### T5 — open a session in the room its save names

**Status: PROPOSED.** Diagnosed 2026-12-25 from source. The defect was reported
by Jon. It was not reproduced or measured here, and no code changed.

**Symptom.** A launch with a save shows the sandbox hub for a moment, then
loads the room of the checkpoint.

**Cause.** The opening room is selected without the save.

1. `ensure_ambition_world` (`game/ambition_content/src/world_preparation.rs`)
   uses the start-room override or the authored entry room of `worlds.ron`.
2. The first-room art, the music and `build_candidate` all read
   `RoomSet::activation_spec`. Thus they prepare and publish the hub.
3. On a simulation tick after activation, `restore_checkpoint_on_session_start`
   (`crates/ambition_platformer2d_session/src/checkpoint.rs`) compares the
   checkpoint with the live room. It then requests a room transition.
4. `cover_first_room` lifts when a tick ran and the hub is drawn. It does not
   ask if a resume is owed. The transition cover starts transparent and has a
   default fade of 180 ms, so the hub can be visible between the two covers.

`build_candidate` already reads the save of its experience for occurrences,
custody, mints, fates and flags. It does not read the checkpoint.

**Other effects, from source:**

- The hub is prepared and simulated for no purpose before the correct room.
- `track_room_visits` flags each live authored room. A resume can thus mark the
  hub as visited in a save that never went there.
- `complete_durable_restore` writes `ResetToCheckpoint` when the save has
  occurrence, custody or mint rows. A reset that finds the lifecycle slot in use
  stays owed. If the startup resume gets the slot first, the reset can rebuild
  the same room again. Which one gets the slot first was not determined.
- The checkpoint comparison does not read the start-room override. A checkpoint
  in the save thus replaces a typed `--start-room`.

**Proposed design.** Resolve one opening room for each session before the
first-room art starts. The order is: explicit override, valid checkpoint,
authored start. Art, music, construction and session contents read that value.

- Keep the opening room out of the content identity.
  `add_world_fingerprint_sections` hashes the active room now, so a direct
  change of the activation room makes the identity depend on the save.
  [ADR 0026](../../adr/0026-immutable-prepared-content-and-exact-session-identity.md)
  owns that rule. Make the opening a separate value of the session.
- The same-room branch of the startup resume can place the body under the cover.
- Do not request the load-time reset when construction already used the save.
  First make sure that no domain needs the consequences of that reset.
- A candidate whose save changed is discarded and built again. Resolve its
  opening again too, and prepare the art of the new room if it is different.
- Peers must agree on the opening before they build the session.
- A checkpoint room that the world does not contain gives a warning and the
  authored start, as now.
- The direct-entry road makes its session root before the save is loaded, and
  has its own cover (`game/ambition_app/src/app/startup_loading.rs`). Correct
  that road also.

As a safeguard only, a first-room cover can wait while a startup resume is owed.
This hides the symptom, but the hub is still loaded and simulated.

**Acceptance:**

- With a checkpoint in a different room, the authored start room is never live,
  its art is not requested as the first room, and its visit flag is not written.
- The body is at the checkpoint pose before the first reveal, and the launch
  has one reveal and no room transition. Test a save with item rows and a save
  without them.
- An explicit start room wins over the checkpoint.
- The content fingerprint is the same for two saves with different checkpoints.
- No checkpoint, a missing room and a room resolved from its address each open
  correctly.

`a_save_with_a_checkpoint_and_an_occurrence_lands_both`
(`game/ambition_app/tests/canonical_reconstitution.rs`) checks only the final
room, so it does not find this defect. When this lands, update the startup rows
of [checkpoint restoration](../../systems/checkpoint-restoration.md#requests).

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

[A1](actor-monolith-decomposition.md#ownership-packets-a1-a12) requires a checkpoint route attempt to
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
