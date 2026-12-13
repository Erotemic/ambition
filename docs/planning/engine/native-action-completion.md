# Native action completion and cancellation

**State:** AC1 and AC2 LANDED (receipts below); AC3's first step LANDED
2026-12-01, the rest PLANNED. Capture review
2026-11-29 at engine source `c903d99e8c2e3be689d4225fe466911cf995afa7`.
This pass inspected source and
existing test source, with small branch models. It ran no native gameplay,
replay or performance witness.
**Selection:** [ARCHITECTURE-COMPOSITION](../queue.md#architecture-composition--link-owned-facts-and-preserve-causal-boundaries).

## Decision

The native owner reports the result of an admitted operation. Its adapter
retains the relation between the request and that result. A later existence
query, an earlier contact, or a queued component insertion cannot establish
that this operation succeeded.

Use the existing construction receipt, action mailbox and addressed delivery
pass where their lifetimes apply. A same-execution capture decision can return
a small native result without becoming durable pending work. The owner keeps
its actual admission and publication cut; another owner must not infer it.
These packets need no general transaction service or second identity allocator.
Construction retains [its bounded guarantees](immutable-content-and-transactional-construction.md).

## Current evidence

| Boundary | Current source and result | Remaining obligation |
| --- | --- | --- |
| Summon completion | [`apply_summon_effects`](../../../crates/ambition_platformer2d_actor/src/body/summon.rs) keeps the construction receipt and optional reply, initializes the exact body and publishes the result | Preserve AC1's actual receipt and its narrower recorded test coverage |
| Cancellation | [`ActionMailbox`](../../../crates/ambition_platformer2d_shared_tangle/src/action_results.rs) separates work from control admission; [`cancel_actions`](../../../crates/ambition_platformer2d_runtime/src/action_replies.rs) uses the latter | Preserve native cancellation before target settlement; a full work pool must still allow control |
| Hit-grab effect | [`lower_struck_seizes`](../../../crates/ambition_combat/src/extension/reaction.rs) clears launch, velocity, hitstun and recoil before queuing acquisition | A refused or losing capture must not erase a reaction |
| Capture decision | [`acquire_captures`](../../../crates/ambition_combat/src/capture/systems.rs) performs full eligibility and deterministic matching after the adapter | Share an explicit capture policy and accepted result, rather than predicting them in the adapter |
| Hit provenance | [`dispatch_landed_hit_effects`](../../../crates/ambition_combat/src/on_hit.rs) still uses the contact stream; `queue_strikes` exposes striker credit but no accepted-reaction occurrence | A contact cannot authorize replacing some other hit's accepted reaction |
| Initial held pose | `finalize_new_capture_pose` can release after an invalid map or refused native pose | Define acquisition completion through the first admitted pose before it replaces a reaction |

## AC1 — Complete summons from the construction receipt

### Failure and customer

**Historical defect, corrected.** A ride adapter predicted its summon ID
without the executor's other same-body requests, then polled for a live ID.
A puppy-slug summon could consume that ID first; later retirement could also
make a completed construction look absent. A reserved root did not prove a
usable limbed body was built. AC1 removed those inferences.

### Implementation

The executor owns allocation and retains the exact `ConstructionReceipt`.
Its optional pure SDK reply address avoids a characters → shared_tangle
edge. It initializes the receipt's body, advances the counter and reports
success; supported whole-batch refusals report failure. Limbed runtime
minions are refused in preflight before allocation. Boarding and later
survival remain separate native operations.

### Removal and proof

Keep the deleted prediction/poll machinery deleted. The native
[scripted summon fixture](../../../game/ambition_app/tests/scripted_summon_outcomes.rs)
is the existing customer. The receipt below records what was and was not
executed; this review did not rerun it or upgrade its coverage.

### AC1 first slice done (2026-11-22)

`apply_summon_effects` reads mount reservation and birth status targets from
`receipt.entity(id)`. Its two post-commit live-identity scans are gone.

### AC1 done (2026-11-23)

**Reply.** `SummonRequest` carries an optional `SummonReply`. That is the
recipient's SDK `ObjectRef`, its `ActionTicket`, and the domain's own
completed and failed codes. `ambition_characters` gained an edge to the
dependency-free SDK, not to shared_tangle.

**Answering.** `apply_summon_effects` pairs each reply with the identity it
derives and publishes the terminal result itself through
`publish_action_result_to`:

- **Success:** after initialization and the counter advance, it publishes
  `completed`, with the body the receipt names as the subject.
- **Refusal:** each supported refusal (summoner without identity,
  preflight, planning, counter revalidation) publishes `failed` on every
  correlated request of the batch. Whole-batch refusal is unchanged.

**Limbed hosts.** `preflight_planned_bodies` refuses a `SummonedMinion`
naming a limbed host (`SummonedLimbedHost`) before the root is allocated.
Staged `Enemy` rows keep their recipe-time refusal, because room
transactions flag that unbuilt row.

**Deleted.** `RideSummon`, `RideSummons`, their rollback row
(schema 531 → 532, both baselines re-recorded), the adapter's `taken` map
and counter prediction, `answer_ride_summons` and its scheduled pass.

**Temporary probe.** A copy of `scripted_summon_outcomes` also asked for
`npc_giant_gnu` on step 6. It was then removed. It heard
`6:ride_summoning;6:ride_not_made;`, no giant body existed, and the
summoner's counter went 0 → 1, spent only for the shark. The shark's
`ride_summoned` arrived on the same step as its `ride_summoning`, a tick
earlier than before. The original fixture passes unchanged.

**Not proved here.** The mixed same-body batch (another summon by the
same summoner in one tick), retirement between commit and delivery, and
the replay fixtures. The old adapter's wrong mount for a mixed batch and
its false `ride_summoned` for a limbed root are source-derived; they were
not measured on HEAD.

## AC2 — Cancel without reserving more pending work

### Failure and customer

**Historical defect, corrected.** Portable cancellation once reserved an
ordinary pending-work slot before asking the native cancellation owner.
At the 32-slot limit it could not control work already occupying the pool.

### Implementation

Control and work requests share occurrence, retry, payload-reuse and journal
checks. Only work consumes a pending slot. The native owner first accepts
cancellation; then the target publishes `Canceled` and frees its slot while
the cancellation records its own terminal result. Refusal leaves target work
unchanged. Retain the existing 64-row journal and later-cut callback delivery.

### Removal and proof

Keep cancellation off ordinary pending-work admission. Preserve unsupported
cancellation, already-terminal/unknown target, ownership and retained-retry
refusals. The receipt below states the actual full-mailbox and replay proof.

### AC2 done (2026-11-22)

`ActionMailbox` admits a request as work or as control. Both share the
identity checks (payload reuse, retained retry, stale watermark) and write the
submitted row; only work takes a pending slot and meets the 32-slot bound.
`begin_action_control` and `settle_action_control` are the control path, and
`cancel_actions` uses them instead of ordinary admission, recording its
terminal `Applied`/`Rejected` row directly. The target stays pending until its
native owner accepts and publishes `Canceled`. Witnesses: the mailbox unit
`a_full_mailbox_still_admits_a_control_request` (identical retry finds the
retained result; ordinary work is still refused), and the app fixture
`cancellation_reports_refusals_and_suppresses_native_flag_work_after_replay`,
which now fills the caller's 32 slots (29 fillers beside the three pending
originals) before it cancels, under GGRS sync-test replay. The paused
same-authority receiver case with object calls is not added: the fixture's
full mailbox exercises the same admission path.

## AC3 — replace a hit reaction only with an admitted capture

*Home-body drain correlated 2026-12-13.* Since `13ddbdde8` the home body
is a capture participant, and a goblin's `headlong_charge` hit-grab on the
player was held for one tick: the hit's reaction, staged for the next
tick's drain, then armed hitstun 0.32 and a launch, and
`release_interrupted_captures` let go. Now the catch's settlement
(`settle_admitted_catch`) marks the captor's hits still staged for its
captive (`PendingPlayerHitEvents::replace_reactions`, the row's
`reaction_replaced`), and the drain deals their damage and hitlag and then
applies the same `hold_replaces_reaction` the actor road applies at once.
Staging runs before acquisition so the hit is in the FIFO when the catch
settles. A temporary probe (not kept) showed the hold standing and the
player riding the charge with no hitstun or recoil. The exact hit
occurrence still matters only if a captor can land two hits on one body in
a tick; nothing does today.

Residual, by decision: acquisition does not count a home body's staged
hits as knocking it. A third body's hit staged on the same tick as a catch
therefore lets the hold stand one tick before that hit's reaction drains
and breaks it, where an actor is refused. A staged hit is not yet
accepted, and counting it would refuse a grab on an invulnerable player
touching contact damage, which is the worse divergence.

*First step landed 2026-12-01.* `lower_struck_seizes` no longer changes the
struck body or repeats the grab's eligibility checks. It writes a named
`CaptureAttemptRequested` with the new `replaces_reaction: true`. In
`acquire_captures`, such an attempt is not refused for the victim's
knocked state. The captor's still is: a hit beats a grab. Only an admitted
pair's grant queues `replace_reaction_with_hold`, which drops the staged
launch, pins the body and ends its hitstun and recoil, after
`begin_capture`'s commands. A refused or losing proposal leaves its
victim's reaction, budgets and move untouched.

A temporary probe (not kept) in the capture unit harness sent two hit-grab
proposals from one captor to two struck, grounded victims. One was held
with its reaction cleared; the other kept its launch (120, −200) and 0.4 s
hitstun. With the captor itself in hitstun neither was held, and both kept
their hits. The old lowering cleared every proposal's reaction before
acquisition: the smash demo's `a_hit_grab_asks_for_the_body_it_struck`
asserted that for a body no acquisition ever saw.

*Step 3's reaction half landed the same day.* The grant no longer clears
the reaction at acquisition. A hit-grab grant marks its victim (the marker
lives inside the tick; it is now `CaughtThisTick`, below), and
`finalize_new_capture_pose` replaces the reaction only for a captive whose
first pose it admitted. A refused pose releases the hold, and the hit's
launch, hitstun and recoil stand. So does a captor gone or unposed that
tick. The marker is removed either way. The replacement no longer zeroes
velocity: the admitted pose has just written the captor's.

A temporary probe (not kept) in the capture unit harness ran acquisition and
finalize on a struck victim: launch (120, −200), hitstun 0.4, recoil 0.3.
- **Admitted pose:** held, and its launch, hitstun and recoil were cleared.
- **Refused pose (captor velocity not finite):** released, with all three
  kept.
- **Same refusal, replacement at acquisition (the previous order):**
  released, with all three lost.

Run with this change: combat lib 908 passed, smash demo 310 passed, and the
app filters `grab seize hit_grab capture hold smash_hit goblin` 77 passed
and 6 ignored.

*Step 3's budget half landed 2026-12-02.* `begin_capture` no longer
refills the captive's air jumps and air dodge. Every grant, a fighter's grab
or a module's seize, marks its victim `CaughtThisTick { replaces_reaction }`.
`finalize_new_capture_pose` settles the catch only for a captive whose first
pose it admitted: the refill, and for a hit-grab the reaction replacement.
`release_capture` and finalize both remove the marker. A module seize runs in
`WorldPrep`, before finalize in the combat `Settle` phase, so it settles on
its catch tick too. A temporary probe (not kept) in the capture unit harness
caught a victim with no air jump left and its air dodge spent:
- **Admitted pose:** held, one air jump and the air dodge given back.
- **Refused pose (captor velocity not finite):** released, still no air
  jump and the dodge still spent, and no marker left on the body. Before
  this change the refill happened at acquisition and stood.

The unit test `being_caught_restores_the_captives_double_jump_and_air_dodge`
now runs finalize after acquisition, since the restore belongs to the pose.
Run with this change: combat lib 908 and smash demo 310 passed; app filters
`grab` 11, `capture` 8, `hold` 47, `smash_hit` 13, `goblin` 6 and
`carried_item` 12 passed (`seize` and `hit_grab` match no app test).

Still open:
- Done 2026-12-05, the move waits for the pose: a fighter's grab
  (`acquire_captures`) now passes `CaptiveMoveEnd::AtFirstPose`, and
  `finalize_new_capture_pose` ends the captive's move with every hold that
  stands. A hold its pose released never interrupted the move. A hold left
  where it is (captor gone, or no pose of the named point this tick) still
  stands, so its move ends too. A module's seize keeps `AtGrant`: it runs
  in `WorldPrep`, before the tick's hits resolve, and a move left playing
  until `Settle` could still strike. A temporary probe (not kept) in the
  capture unit harness grabbed a victim mid-move: with the pose admitted it
  was held and its move ended; with the pose refused (captor velocity not
  finite) it was released and its move kept playing. Control, with the
  teardown back at the grant: the refused case lost its move.
- The waiver is now per hit (2026-12-02). `acquire_captures` reads this
  tick's `ResolvedBodyHit`s and waives a struck victim's knocked state for a
  hit-grab only when no accepted hit on it came from anyone but the captor.
  A hazard (no attacker) counts as someone else. A damage-only connect from
  a third body refuses too: the channel does not say whether it staged a
  reaction, so the grab does not guess. Since 2026-12-05 no hit at all
  refuses too. The waiver needs the captor's own accepted hit on the victim
  this tick. A seize comes from the overlap (`LandedBodyHit`), so a contact
  the receiver did not accept (an invulnerable or ignored overlap) could
  otherwise clear an earlier, unrelated hit's reaction. The home body's
  next-tick receiver is correlated at the catch (see the top of this
  section). The combat schedule
  runs acquisition on every tick a hit resolved as well as every tick an
  attempt waits, so its hit cursor never carries an earlier tick's hits.
  A temporary probe (not kept) in the capture unit harness sent a
  hit-grab at a victim in hitstun. With no hit, or the captor's own hit, it
  was held. With a third body's hit or a hazard's, it was refused. The
  plain-grab control (`replaces_reaction: false`) was refused in all four
  cases.
- The home-body receiver's next-tick drain is correlated with the grant
  (2026-12-13): the hold replaces the staged hit's reaction when it drains.
- The native fixtures below: the two-victim case is built (2026-12-05),
  `a_tackle_holds_one_of_two`. In `switch_lab` a goblin's real
  `headlong_charge` strikes two standing goblins set on the other side, on
  one tick. Both are proposed; the captor holds one by the capture priority,
  and only that body's hitstun, recoil and staged launch are replaced. The
  other keeps all three, and both keep the hit's 8 damage. Setting it up
  showed two things that are policy, not defects: the player's home body
  was then outside the capture participants (it has been one since
  `13ddbdde8`); and a struck body the hit kills is a corpse and is refused.
  It runs under the sync test (check distance 7), so the strike and the
  grant are rewound and resimulated every tick; rollback health holds and
  the hold stands ten ticks on. The captor in hitstun case is built too
  (2026-12-05, same file): the same charge from a captor still in hitstun
  strikes and proposes both bodies, holds neither (a hit beats a grab at
  the captor), and both keep their launch, hitstun and recoil under the
  sync test. So is the occupied endpoint: a captor that already holds a
  third body (by a plain grab) strikes and proposes both, holds neither,
  and both keep their hits. So is the unaccepted contact
  (`a_tackle_overlapping_invulnerable_reeling_bodies_holds_neither`): both
  bodies are still in hitstun and hit invulnerability from an earlier hit
  when the charge overlaps them. The overlap proposes each for the hold, no
  hit of the captor's is accepted, neither is held, and the earlier hitstun
  stands, under the sync test.
  A native initial-pose refusal has no ordinary trigger. `pose_captives`
  releases a hold only when the captor's rig no longer names the hold
  point, or when `prepare_body_pose` refuses. That refuses only for a
  material traversal limit (`MissingMaterial`, the hop, piece, work or
  scale limits) or a numeric fault, and not for solids. A native fixture
  would need a hold carried across a portal past one of those limits. The
  unit-harness probes recorded above (captor velocity not finite) remain
  the evidence for refusal.

Combat 908 and smash demo 310 pass (its hit-grab test now asserts that
asking changes neither body), as do the smash module and combat-port tests
and 18 Goblin, hit-grab, seize and hit-property app tests. REL6 and this
step together passed 258 capture, grab, smash, hold, mount and ride app
tests.

### Failure and customer

This refines the existing
[hit-reaction follow-up](combat-reception-and-injury.md#reaction-data-refinement-done-2026-11-23).
The shipped [Goblin move](../../../game/ambition_content/assets/data/movesets/goblin.ron)
uses `headlong_charge` with an on-hit grab; the
[hit-grab module](../../../game/ambition_demo_smash_modules/src/hit_grab.rs)
submits `SeizeStruck` for the struck body. The hit resolver can contact several
victims in one use. There is no one-victim limit on that strike.

`lower_struck_seizes` checks standing and committed holds, then calls
`take_launch`, pins velocity and zeros hitstun/recoil for every proposal.
Only later does `acquire_captures` check full participant, control, liveness,
room, hostility and knocked-state eligibility and reserve both endpoints.
Two grounded victims can therefore both lose their reactions while only one
becomes the captor's captive. A struck or otherwise ineligible captor can
leave every proposal refused after those writes. These are source/model
counterexamples, not a recorded Goblin match.

The upstream distinction also matters. `LandedBodyHit` is a contact fact
emitted beside the hit request, before receiver acceptance. The home-body
receiver chooses the first pending hit and marks later rows ignored. A
contact-driven seize can therefore try to replace another hit's reaction.
`OnHitEffectMessage` and `SeizeStruck` do not retain the accepted-reaction
context needed to distinguish them. A striker credit identifies a body; it
is not this hit's permission to clear a reaction.

### Native admission and completion

1. Lower the intent without changing the victim. Carry its exact selected
   target and the native context needed to identify the reaction it may
   replace. Reuse existing hit/request occurrence and invocation identity;
   do not ask authored code to manufacture a trusted native receipt.
2. Resolve the capture policy read-only at the native admission cut. Ordinary
   grabs still obey **hit beats grab**, including at the captor. A hit-grab
   may supersede only the accepted reaction associated with its own allowed
   hit, while preserving all other participant, room, control, hostility and
   structural checks. Moving the clear into `begin_capture` alone fails:
   ordinary `knocked` admission would first reject that same victim. A broad
   victim exemption is also wrong because it can erase an unrelated hit.
3. Reserve both endpoints under existing `CaptureOccupancy` and stable
   priority. Retain the winning pair and prepare its initial native pose.
   Complete the grant and its reaction replacement at the cut where that
   pose can be admitted. If readiness or pose admission fails, leave the
   reaction and budgets unchanged; never publish a replacement on the
   promise that a later pin will succeed. Keep ordinary post-acquisition
   anchor loss, interruption and pose refusal as release of a real hold;
   those later events do not resurrect the old hit.
4. Return an accepted/refused native result to the interested caller. Reuse
   the existing result delivery if an authored consumer needs a reply; do
   not add a durable capture ledger or next-tick existence poll just to
   authorize a same-cut native mutation. Acquisition, initial placement and
   eventual release are separate results, not one timeless success flag.

**Preserve receiver timing.** Actor reception and home-body pending-hit
reception occur at different cuts. The latter can drain on the next
`PlayerSimulation`. A phase-local table cannot invent acceptance before
that receiver runs. Carry the intent with the relevant native pending row,
or correlate it with the receiver's actual outcome and state the resulting
completion cut. Keep pending context inside existing replay-owned state when
it crosses an execution. Revalidate endpoints at completion. Do not move all
hit reception to a new global phase for this packet. A body outside the
current hit-grab participant policy stays refused, with its prior and pending
reactions intact; this packet does not silently widen that policy.

Coordinate with [CR1](combat-reception-and-injury.md): use the actual accepted
hit/reaction context at that owner. Do not globally redirect pogo or other
contact-triggered effects to a different policy. The exact context can be a
small native envelope or an invocation-bound lookup; it must not be a copy
of body timers whose later restoration could overwrite another accepted hit.

### Removal and proof

Remove speculative reaction writes and duplicated partial eligibility from
`lower_struck_seizes`. Keep the existing single-victim
[hit-grab fixture](../../../game/ambition_app/tests/smash_hit_properties.rs) as a
control. Add a real move with two grounded victims: deterministic matching
holds one; the other retains its earned launch, hitstun and recoil. Add an
ineligible/struck captor, an occupied endpoint, a receiver-ignored contact,
and initial-pose refusal. Assert no refused proposal causes capture-only
recovery refill or move cancellation. The hit retains its own accepted
consequences. A successful hit-grab replaces exactly its selected reaction
and uses ordinary gravity, constraint and release owners.

Prove ordinary hit-versus-grab and mutual-parry controls, the relevant
receiver's actual completion timing, and replay of the accepted/refused
case. Read native relation, pending reaction, control claims and next motion.
A helper-only matching test cannot establish this composition. Retain the
[REL5/REL6](relationship-endpoints-and-transitions.md#capture-admission-motion-and-release-review)
terminal-operation and motion-policy obligations instead of folding them
into an unbounded capture rewrite.

## Delivery order and limits

AC1 and AC2 are completed receipts. AC3 is the selected bounded follow-up
when this owner is taken from the queue. It can share native end/admission
facts with REL5/REL6, while each packet retains its own acceptance.
Update the port card and script-facing timing with the implemented result.
Keep prepared dispatch, message run conditions and ordinary unheld-body
paths. No runtime saving is measured here; the intended reduction is removal
of adapter prediction and speculative state repair.
