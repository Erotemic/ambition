# Body action execution: permission, time and recovery

**State:** ACT1 and ACT2 LANDED; ACT3 not started, by selection.
**Blocked by:** [Q195](../awaiting-maintainer-decision.md#q195--what-timing-policy-does-the-first-fighters-floor-recovery-tech-and-getup-roll-follow)
(2026-12-11): its acceptance needs an authored timing policy, and the
episode changes how a getup plays, which needs approval.
Re-read 2026-12-11 against the receipts below. The contextual selector is
shared: the trigger, `attack_kit_of` and `capture_candidate` all resolve
through `MoveRequest::select` and `resolve_press`, with one fallback
(`MoveAdmission::offer`) and one cancel check (`playback_admits`), and the
kit's own branches are deleted. The out-of-shield gate is read by the kit
(2026-12-02). The run and pogo were closed on 2026-12-05. ACT2's dilated
reaction clock landed with its native acceptance on 2026-12-04. One open
finding was a feel decision, ruled 2026-12-11 (Q193): an attack pressed as
the guard comes down is buffered through the guard's release. It landed
the same day: the drop lag holds the body's buffer clock (below). ACT3 (floor recovery) stays below flagship work; see its
selection.
**Selection:** ACT1/ACT2 are shared correctness work under
[ARCHITECTURE-COMPOSITION](../queue.md#architecture-composition--link-owned-facts-and-preserve-causal-boundaries).
ACT3 is a later floor-recovery customer under
[Smash's execution order](../demos/smash-parity-inventory.md#17-current-implementation-order).
It does not raise Smash above the main Ambition work.
**Related owners:** [combat](combat-model.md),
[hit reception](combat-reception-and-injury.md),
[effects and clocks](actor-effects-and-modifier-composition.md),
[movement](unified-movement-kernel.md), and
[pose continuity](../demos/smash-expressive-fighter-poses.md#clip1--carry-the-beat-through-the-existing-clip-request).

## Decision

An action request, permission to start, an action in progress and its picture
are different facts. Keep their owners. Make the boundaries between them
explicit.

The common contract has three parts:

| Part | Owner and rule | Consumers |
| --- | --- | --- |
| Current permission | Derive it from the body's current reaction, guard, movement and relation facts at the cut that accepts an action | Movement input, ordinary move admission, boss or scripted starts |
| Execution interval | Resolve the part of this simulation step that the body may spend on an action; keep timer expiry on its declared clock | Movement, move playback, charge and flow, recovery |
| Accepted episode | The domain that starts a reaction or maneuver owns its occurrence, elapsed time, completion and interruption | Simulation, brain observations and pose requests |

These are small typed values and domain operations. They are not one global
body-state enum, an action graph, a property bag or another scheduler. A body
can be hurt, carried and executing a permitted move at the same time. Each
owner must still answer its own question.

This matters to Ambition now. Its ordinary move starts cross the same
reaction gates; Scout uses the same landing and recoil presentation; local
time effects use the same body and move clocks. Smash adds a strong customer
for optional floor recovery. Neither game needs to inherit the other's
stocks, percent formula, blast bounds, camera or complete move vocabulary.

## Current native cuts

Read the owner at the cut where its answer is used. Earlier defect reports
are superseded by the receipts below.

| Source and symbol | Current responsibility |
| --- | --- |
| [`body_action_lock_timer`](../../../crates/ambition_combat/src/attack_support.rs) | The movement gate and move trigger share the body's reaction and guard locks |
| [`MoveAdmission`](../../../crates/ambition_combat/src/moveset/mod.rs) | Resolve candidate affordability and the one-hop fallback without spending; this does not yet resolve the complete contextual request |
| [`attack_kit_of` and `capture_candidate`](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs) | Publish the body's move forecast; separate request selection still disagrees with execution in the cases below |
| [Combat schedule](../../../crates/ambition_platformer2d_runtime/src/combat_schedule.rs) | Settle aerial landings before admitting new moves; advance playback before dispatching its events |
| [`RangedUse`](../../../crates/ambition_combat/src/moveset/mod.rs) | Keep the emitting use's source, damage override, charge and starting aim after playback ends |
| [Reaction adapter](../../../crates/ambition_platformer2d_actor/src/body/reactions.rs) | Publish `BodyActionStep` before timers decay so action consumers share the released interval |
| [Knockdown](../../../crates/ambition_platformer2d_core/src/movement/knockdown.rs) | Progress floor state on action time and keep input leniency on its declared clock; ACT3 owns the separate recovery episode |

## ACT1 — Accept and interrupt actions at the owning cut

### Failure

A body can have a hard reaction or landing lock that prevents movement input
while an ordinary or buffered move still starts. A move already in progress
also lacks the ordinary hit-reaction teardown that its reaction picture
implies. Masking one controller's input cannot repair either boundary.

The landing case has an additional ordering risk. A new move can be considered
in Trigger before Prepare charges lag for the aerial that just landed. Merely
adding a read of `landing_lag_timer` to Trigger would leave this contact-tick
gap.

### Implementation

1. Put a small typed body-action permission operation beside the existing
   reaction/input policy. Read current `BodyCombat`, guard state, movement
   facts and relevant relations. Keep the policy distinctions visible:
   hard recoil, soft hitstun, landing, shield stun/drop/break, held reactions,
   helplessness and maneuver commitment do not have identical permissions.
   Do not reduce them to one `busy` Boolean.
2. Use that operation at each start or spend cut. Movement still receives its
   permitted axes and verbs. Ordinary moves, buffered moves, cancels and
   native boss or scripted starts must ask the same body-level question.
   Boss or automatic starts retain their explicit execution policy; they need
   not pay human-input affordability or require a button press.
3. Settle a just-observed landing and its old move before a new ground move is
   admitted. Keep autocancel and edge-cancel policy in their current owners.
   Preserve legal jump, tech, out-of-shield and soft-stun exceptions. Do not
   apply a cached permission computed before a later contact changed the body.
4. Authorize a locomotion escape before it spends motion or clears a state.
   Tumble currently clears on an attack press before attack acceptance, and
   jump/burst cancellation is considered after movement. A refused action must
   not gain those accepted-action side effects. Distinguish locomotion allowed
   beside a continuing move from a locomotion escape that cancels it; do not
   forbid every jump that has no cancel entry.
5. Complete the narrow [CR1 outcome](combat-reception-and-injury.md#cr1--finalize-one-native-hit-outcome)
   with the actual reaction decision needed by interruption. Accepted damage
   alone is insufficient: armor can accept damage without interrupting, and
   a zero-damage reaction can interrupt. A guarded hit has its own consequence.
   The interrupt-relevant result must be unconditional gameplay data: current
   `BodyReactionOutcome` is diagnostics and becomes `()` without
   `causal`. Do not make gameplay depend on that feature or import all
   diagnostic fields.
6. When the resolved reaction interrupts a move, retire that occurrence through
   `cancel_move_playback`. Remove its live windows and stop future timeline
   events, flow and owned motion before their next execution cut. Do not undo
   already settled contacts or delete an independently owned projectile that
   the move has already released.
7. Preserve `ActorControl` as intent and `BodyActionBuffer` as the pending
   press. Refusal does not spend the buffer or resources. Acceptance spends
   them once. Buffer expiry remains explicit and must not be inferred from a
   missing animation.

Do not read `connected_hit` to decide whether the victim was interrupted.
That fact belongs to the attacker's move. Preserve the victim's interrupted
occurrence at reception, so a deferred result cannot cancel a replacement
move. If reception settles inline, do the teardown there; do not add a second
persistent reaction journal solely for this operation.

The pure permission value must not add a combat dependency to the movement
kernel. The body adapter supplies the resolved input or restriction. Queries
may share a helper without storing a second authoritative permission component.

### ACT1 first slice done: a hit retires the move it interrupted (2026-11-23)

Steps 5 and 6 above. `hit_reaction::reaction_interrupts` decides, from the
facts `apply_body_hit_reaction` reads, whether an accepted hit interrupts:
a launch or an installed status does, while armor that absorbs the hit, a gust
and a damage-only tick do not. Both reactions share one armor test
(`armor_absorbs_hit`). Each receiver asks this before the reaction runs and
captures the victim's playing move use. The home receiver reads it in its own
body query; the actor receiver reads it from the move query its system already
holds. The receiver passes that use to `BodyHitReporter::finalize`, which carries
it as `ResolvedBodyHit::interrupted_move` (gameplay data in every build, not
the `causal` outcome). `mark_move_playback_resolved_hits` retires that playback
through `cancel_move_playback(.., Interrupted)` only when the instance still
matches, so a verdict read after the victim started another move cancels
nothing. A lethal hit and a boss hit report no interruption: death and the boss
conductor own their own teardown. Already settled contacts and released
projectiles are untouched. Guards: `a_reaction_interrupts_only_when_it_launches_or_holds`
(rule), `an_interrupting_reaction_ends_the_victims_move_and_only_that_use`
(occurrence), `a_launching_hit_ends_its_victims_move_and_armor_keeps_it`
(actor receiver, armor control).

**Ordinary move starts ask the body's locks (2026-11-23).**
`attack_support::body_action_lock_timer` is the one answer for "do this body's
locks take its actions away": `BodyCombat::hard_lock_timer` (recoil, landing
lag, sleep, the held statuses, the ledge trump) beside the guard's break,
shieldstun and drop lag. The movement input gate and `trigger_moveset_moves`
both read it. The trigger refuses before resolution and before the buffer is
spent, so a press still inside its window starts once when the lock ends.
Hitstun alone does not refuse, which keeps Ambition's fight-back rule; a
stricter game will need a declared policy here rather than a second gate.
Guard: `a_press_during_a_hard_lock_waits_in_its_buffer_and_hitstun_alone_does_not_refuse`.

Landing lag is one of those locks, so most of step 3's contact-tick gap is
closed: on the landing tick the aerial is still playing and refuses a
replacement, `resolve_aerial_landings` then charges the lag, and from the next
tick the lock refuses. What remains is an aerial whose own cancel window
permits a move on its landing tick; that start still precedes the landing.

**A ranged use retains its selected source (2026-11-23).** At
acceptance `start_move` binds `MovePlayback::ranged_source`: the weapon the
move brandishes for itself (`MoveSpec::equips`, resolved through the held-item
table at that moment), else the body's own ranged action. The emitter stamps it
on the `Ranged` `MoveEventMessage` beside `move_instance`, and
`dispatch_move_events` builds the shot from it. The late brandish and
`ActionSet` lookup are gone, so a weapon replaced during windup cannot fire under
the old admission, and a move admitted with no source fires nothing. Live aim,
worn modifiers, `shot_damage` and the charge ladder still resolve at the fire
beat as before. The source is in the playback checksum (schema 534). Guard:
`a_ranged_move_fires_the_source_it_was_admitted_with` (A admitted, B swapped
in during windup, A's numbers leave). This proves source retention, not that
the prospective brandish supplied admission and spend. The
[implementation follow-through](#act1-follow-through--resolve-the-request-before-spending)
closes that distinction and the final-event payload. A use whose live dependency is gone is now
interrupted: see the dropped-brandish slice below.

**Boss starts ask the same locks (2026-11-23).** `trigger_boss_attack_moves`
refuses a start while `body_action_lock_timer` (or the bare hard lock for a
body with no guard) runs; the `BossAttackIntent` stands, so the move starts on
the first unlocked tick. No button, buffer or affordability is asked of a boss.
Scripted and brain starts reach the move runtime through `ActorControl` and so
through `trigger_moveset_moves`; outside test fixtures, no other production
road constructs a `MovePlayback`. Guard:
`a_locked_boss_starts_its_intended_move_only_when_the_lock_ends`.

**The attack kit shares affordability and fallback selection (2026-11-23).**
`moveset::MoveAdmission` holds what a start is decided on (the body's locks,
recovery charges, held fact, refire floor, live-shot room and meters).
`affords` is the four affordances both trigger roads ask, and `offer` returns,
borrowed and without spending, the affordable selection: the pressed move,
its authored `when_refused` variant, or nothing. `MoveAdmissionReads` (a
`SystemParam` beside it) builds one for a body from the reads its movement
clusters do not carry. The actor adapter's `attack_kit_of` takes it, so the
candidate names the selected affordable variant, with its frame data and
recovery route. Contextual cancel eligibility still needs the requested
identity, as the follow-through below establishes. A refused affordability
offer uses the new
`ActionLegality::Refused`, which the fighter's options already exclude by
reading only `Now`. To stay under Bevy's parameter limit, `tick_actor_brains`
folded the mount carrier read into its read-only `bodies` query. Guards:
`an_offer_names_the_move_the_trigger_would_start_and_spends_nothing` and
`a_locked_bodys_kit_offers_its_moves_as_refused`.

**The observed use names its move (2026-11-23).** `OwnMoveFact.spec` is the
playing use's own `Arc<MoveSpec>` handle, cloned from `MovePlayback.spec` by
the actor adapter, and `OwnMoveFact::move_id` compares it with an offered
candidate's `move_id`. A fallback, another buffered move or a
posture-dependent selection now reads as the move it is, not only as a new
`instance`. The fact is no longer `Copy`; the fighter borrows it. No reader
changes behavior yet: REC1 is the customer that follows the started move or
replans when it differs. The projection is the playback's handle itself, so
the offer test above is the identity crossing.

**An attack acts out of a tumble only through its accepted move (2026-11-23).**
Step 4's attack half. `tick_knockdown` no longer ends a tumble on the bare
attack press; the trigger calls the kernel's `MotionModel::act_out_of_tumble`
at both start cuts, after the move is accepted, so a locked, unaffordable or
unbound press leaves the tumble and the knockdown it lands in. The operation
refuses while the launch still holds the body helpless. The trigger runs
after the kernel's step, which decremented that window, so the acceptance
can act out one tick earlier than the kernel's own read did. The jump
act-out stays the kernel's own verb. Guard:
`only_an_accepted_move_acts_out_of_a_tumble`.

**A move started in the helpless window keeps the tumble (2026-12-16).**
The combat hit lock can end before the tumble's helpless window. The trigger
then accepts a move, `act_out_of_tumble` refuses it, and the tumble stays
until the body lands. A later reader can take that old tumble for a new
launch. The shark ride ends on a tumbling rider (`DismountWhy::Launched`),
so the Admiral lost his shark one tick after he boarded it, with no hit.
This caused 3 of his 8 self-losses in 7 traced matches.

Do not refuse moves in the helpless window. That gate was measured and
rejected: on 60 fresh rung-5 seeds the Admiral lost 55 stocks with it and 39
without (21 seeds worse, 9 better, sign test p=0.043). Moves after the hit
lock are escapes that the cast is balanced around. The fix is at the reader:
`ambition_mount::board` ends the rider's tumble
(`MotionModel::end_tumble_in_a_saddle`), because a body in a saddle is
supported. A hit taken in the saddle starts a new tumble, and that one still
ends the ride. 72 fresh rung-5 Admiral matches: 13 → 4 self-losses (9 seeds
better, none worse, sign test p = 0.004), 49 → 42 stock losses in all.

**A tumble ends on the jump the body spends (2026-11-23).** Step 4's jump
half. `tick_knockdown` no longer ends a tumble on the bare jump press; the
press passes through, and `update_body_simulation_in_frame` ends the tumble
when `handle_jump_buffer_clusters` spends a jump that tick (jump, double
jump, wall jump, footstool or swim stroke). A body with no jump to spend
keeps its tumble and the knockdown it lands in. Probe (deleted): with no air
jump the press left the tumble standing; with one, the double jump ended it.

**The landing settles before a start is admitted (2026-11-23).** Step 3's
remainder. `resolve_aerial_landings` and `edge_cancel_landing_recovery` now
run in `CombatSet::Trigger`, after the out-of-play sweep and before gesture
resolution, the press buffer and both trigger roads (the moveset and the
boss). An aerial that touched down on this tick's step is charged its lag
and ended before anything is admitted, so its cancel window can no longer
start a replacement ahead of the landing, and the trigger reads the new lag
as a lock. An auto-cancelled landing still leaves the move playing under
its own windows; landing lag and edge-cancel policy stay in their owners.
Both systems still run before the advance, so a landed move opens no further
window.

**A shot whose drawn weapon is gone is interrupted (2026-11-23).** A move
that draws its own weapon (`MoveSpec::equips`) admits its shot from it, and
the brandish (`MoveBrandishedItem`) is the move playing. When the drawn
weapon leaves the hand mid-move (knocked away, dropped, taken) before a
`Ranged` event still ahead of the clock, `interrupt_shots_whose_brandish_is_gone`
ends the use through `cancel_move_playback`, in the trigger set before the
advance could emit the shot; the brandish then puts back what it displaced.
A shot that already left, or a draw not yet applied, is untouched. A body's
own ranged source has no custody fact of its own: a form or repertoire
change that replaces or removes `ActionSet.ranged` leaves the use on its
admitted source, as `a_ranged_move_fires_the_source_it_was_admitted_with`
states. Guard: `a_shot_whose_drawn_weapon_is_gone_is_interrupted` (lost and
kept arms).

**A locomotion escape ends the move only on the verb the body spent
(2026-11-23).** Step 4's last half. The kernel steps the body before the
trigger, from the same control frame, and a jump beside a move is ordinary
locomotion (a move's motion lock damps steering, never the jump). What the
trigger decided after it was the escape, and it decided on the press: a
permitting `jump`/`dash` window ended the move even when the step refused
the verb (no jump left, no dash charge). `trigger_moveset_moves` now asks
`locomotion_escape_spent` about this tick's `BodyFrameOutput` (the step's
own operations, fresh by its `BodyStepStamp`): a jump of any kind, or the
jump squat a grounded press begins (where a Smash jump cancel lands), for
`jump`; the burst's dash, evade or blink for `dash`. A body with no step, or
a stale one, spent nothing and keeps its move. Guard:
`jump_cancel_ends_the_move_early` (spent and unspent arms).

### An offer and an accepted action must name the same move

*Delivered, rechecked against source 2026-12-11:* `MoveAdmission::offer` is
the non-spending offer. The trigger, `attack_kit_of` and `capture_candidate`
resolve a press through one `resolve_press` (see
[Share contextual selection](#share-contextual-selection-not-only-affordability-done-2026-12-02)),
and `OwnMoveFact::spec` names the move acceptance actually started, which can
be a fallback. The text below is the planning record.

The deeper source review found a second admission consumer. The actor
adapter's `attack_kit_of` calls `legality_of`, which checks only playback and
cancel windows. It publishes the primary move's geometry and recovery route
as `ActionLegality::Now`. Actual admission also checks resource meters,
recovery charges, held permission and weapon readiness. It can select the
one-hop `when_refused` variant. Goblin's charged dive and uncharged fallback
are an existing customer. A forecast of the primary move is not a forecast
of that accepted variant.

Expose a non-spending action offer from the existing combat admission owner.
Give it the same semantic request and current body facts as acceptance. It
returns the resolved prepared move, or a typed refusal, using the same body,
cancel, affordability and fallback rules. A body-level permission is one
input to this operation; it is not the complete offer. Keep the existing
one-hop fallback limit and do not invent fallback on every kind of refusal.

Use the resolved move's frame data and recovery contract in the existing
attack-kit projection. Keep static geometry prepared; read changing
availability at the current observation cut. Borrow prepared values or
handles instead of cloning a move program for each AI candidate. The offer
does not reserve resources, spend a buffer, turn the body or promise that a
later request will succeed. Acceptance rechecks current facts and commits
its existing costs and side effects once.

`OwnMoveFact` currently contains only occurrence and contact. Add compact
prepared move identity to that existing observation. REC1 must observe the
move and control relation that actually started. A new occurrence alone
cannot distinguish a fallback, another buffered move or a posture-dependent
selection. A matching definition also does not prove exact press causality
when identical requests coexist. Reuse accepted-request identity where it
already exists; otherwise follow the actual supported action and replan.
Do not add a durable button-receipt journal for this customer.

This projection is knowledge of the body's own capabilities. It does not
expose an opponent's hidden state or bypass the controller's normal input
path. The actor adapter composes the combat-owned operation; the character
brain does not gain a dependency on combat execution or a copy of its gates.

**Witness:** use the authored charged/uncharged fallback through the normal
request path. The offered move's identity and recovery data must agree with
the move accepted under unchanged facts. Change the bank or body restriction
between observation and acceptance; require a valid new result and no spend
from the old offer. Reuse the existing fallback/admission tests and add only
the missing projection crossing.

### A committed emission retains its admission basis

*Delivered 2026-11-23, rechecked against source 2026-12-11:* the emitter
stamps `RangedUse` (admitted source, `shot_damage`, charge, starting aim) on
the move event, and the `Ranged` arm of `dispatch_move_events` fires
`ev.ranged`, never the body's current source. `emission_source` resolves the
authored brandish at admission. See the completed boundary corrections under
ACT1 follow-through. The text below is the planning record.

**Planning refinement, runtime source `6d100f9d9e0d`, 2026-11-22.**
[`MovePlayback`](../../../crates/ambition_combat/src/moveset/mod.rs)
already retains an `Arc<MoveSpec>` for the whole use; `MoveCharge` also
retains the selected charge policy. Preserve those native owners. They do
not yet capture every dependency of a later `Ranged` event.

At move acceptance, the trigger/cancel roads check the current
`ActionSet.ranged` readiness and live-shot limit, and `start_move` arms its
refire floor. Later, `dispatch_move_events` resolves the then-current ranged
source or the move's brandished weapon. It sends
[`RangedCommitment::CommittedMove`](../../../crates/ambition_characters/src/brain/action_set/mod.rs)
with a move occurrence, but no selected weapon binding. The
[projectile consumer](../../../crates/ambition_platformer2d_actor/src/body/brain_effects.rs)
therefore skips the new source's readiness checks. A form/equipment change
can retain the move while replacing that source. The old occurrence answers
whose shot this is; it does not prove that the selected weapon was admitted.

A bounded witness uses A with no live-shot limit, B with a limit of one,
and one existing body-owned weapon shot. Accept a ranged move under A,
replace the effective source with B during windup, then reach its fire
event. Current dispatch can emit B under A's admission. Replacing it with
no ranged source instead skips the promised event. This is a static source
counterexample, not a reproduced play session.

For the first affected ranged-move slice, retain the selected emission
source and its admission basis with the accepted use. Resolve a move's
prospective `equips` brandish when establishing that basis: capturing only
the body's pre-start default weapon would break the gun-sword behavior the
dispatcher deliberately supports. Keep the prepared mechanical source or
bounded native binding available for the use and its rollback lifetime.
Do not retain an entire actor snapshot or clone its complete repertoire.

Keep the binding times explicit:

| Fact | Binding rule |
| --- | --- |
| Move program, charge policy and occurrence | Retain from accepted start, as the native playback already does |
| Emission source and readiness already spent | Bind to the accepted use, including its authored brandish; an unrelated replacement cannot inherit that admission |
| Aim and physical muzzle placement | Keep the existing live/captured-aim precedence and current body/attachment geometry |
| Declared per-fire equipment modifiers and move `shot_damage` | Preserve their existing trigger-resolution order; changing admission binding does not freeze all modifiers |
| Later projectile birth and required live custody | Keep native geometry/admission and lifetime checks; a commitment is no immunity to interruption or missing physical dependencies |

At a form, equipment or hand transition, the action owner must keep the
admitted binding, explicitly admit a replacement basis, or interrupt that
use through its native teardown before another dependent event executes.
The first slice can retain the admitted source where its live dependencies
remain valid and use the existing interruption policy otherwise. A product
that wants a continuing action to adopt the new source must state and admit
that transition. Equal move IDs or payload values are not that decision.
Scope the commitment to the gates actually discharged; do not turn it into
permission to bypass all later checks.

Settled move costs and recovery/refire spends stay with their accepted
operation. Rebuilding a component neither refunds them nor pays them again.
Any payment for an explicitly new commitment goes through its own native
acceptance. A future resource-plan change cannot reinterpret an old paid
role through its new binding. A retained operation that still needs a future
payment must have a compatible live-bank binding, or take its declared
rebind/refusal/interruption path; keeping the old immutable plan alone does
not keep a removed live resource available.

Do not group all unfinished work as a paid action. Native
[`BufferedShot`](../../../crates/ambition_projectiles/src/state.rs) is an
unspent retry: `Firing::fire` rechecks cooldown and resource admission when
it fires. `StoredMoveCharge` preserves elapsed hold seconds and deliberately
clamps them to the selected resume policy. Keep those native continuation
rules and independently released projectile lifetimes. A pending input
charge has a separate
[binding-withdrawal rule](participant-action-system.md#same-body-binding-replacement-is-a-local-handoff).

**Delivery and witness:** bind one accepted ranged emission at the current
start/dispatch boundary and remove its implicit latest-weapon substitution.
Exercise the A-to-B windup change and a source removal through the native
repertoire/form path. Observe the old admitted source, an explicitly admitted
replacement, or an owned interruption; never B under A's admission or an
unexplained missing shot. Include one authored brandish and the existing
live-aim/modifier behavior as controls. Restore across the composition cut
with the same operation binding. This is a small ACT1 continuation correction;
it can land before the broader linking program and needs no new transaction
framework or roster-wide test campaign.

### ACT1 follow-through — resolve the request before spending

**Partly complete; remaining source findings at `c903d99e8c2e`, 2026-11-29.**
The [current implementation review](implementation-review.md#one-resolved-action-for-execution-and-forecast)
connects this work to the source-phase correction in CLIP3.

**Completed boundary corrections (2026-11-23):**

- `MoveEventMessage::ranged` carries `RangedUse`, stamped by the emitter.
  It keeps the admitted source, `shot_damage`, released charge and starting
  aim. Dispatch reads those facts from the event, including an event at the
  move's endpoint. It preserves live input, current muzzle geometry and the
  order of damage override, worn modifiers and charge scaling.
- `emission_source(spec, body_ranged)` resolves the move's prospective
  brandish, else the body's ranged action. Admission asks that candidate's
  live-shot limit, and `start_move` spends its refire interval. The body's
  shared refire state and readiness policy remain unchanged.
- The ordinary attack forecast checks cancellation against the requested
  move's ID and verb names before treating its affordable fallback as the
  selected move. The grab forecast now asks affordability too.

The recorded temporary catalog probe refused the limited default pistol
while its shot was live, then admitted the unlimited gun-sword with its own
0.0 s refire. The probe was removed. The endpoint event and X-only cancel
were not probed in a live match. Preserve these fixes and this evidence
limit; the remaining defects are not the earlier missing event payload or
wrong weapon source.

#### One trigger for a driven boss (2026-12-06)

A possessed boss resolved its presses through its own map
(`possessed_attack_choice`) and started the move through the boss trigger,
with no buffer and with `Technique` slots so the control gate would not
start it twice. Its presses now resolve through `trigger_moveset_moves`
over moveset verbs bound at assembly, and the boss trigger starts only a
pattern's beats. A body whose moves are telegraphed beats enters them at
the strike on a press (`PressesEnterAtStrike`, read by `StartingMove`).
[The composition owner](capability-and-runtime-composition.md) has the
receipt.

#### Share contextual selection, not only affordability (done 2026-12-02)

*Re-read against source on 2026-12-11.* `attack_kit_of`,
`capture_candidate` and the trigger all select through `MoveRequest` and
resolve through `resolve_press`, and the kit's own branches are deleted
(the receipts below). The direct verb lookups that remain are not a second
selection:
- `is_the_guard_special` and the bubble-shield compatibility make the same
  lookup that `MoveRequest::select`'s special arm makes;
- the taunt is a request the kit does not offer.

Step 5's last clause is now on `attack_kit_of`'s doc comment: it offers no
taunt, no ranged `fire` press and no held-string continuation. What
follows is the original finding, kept for its reasoning.


`MoveAdmission::offer` shares the four affordability checks and one-hop
fallback. The trigger still selects the request in one place while
`attack_kit_of` and `capture_candidate` reconstruct that selection elsewhere.
The following current cases show the distinction.

| Case | Forecast | Execution |
| --- | --- | --- |
| Grab while running | `capture_candidate` receives no running state and calls `move_for_directional_verb` for the standing grab | `trigger_moveset_moves` calls `move_for_flat_verb(GRAB_VERB, grounded, running)` and selects the derived running grab, with its own ID and timing |
| Unaffordable grab X with affordable fallback Y | The candidate keeps X's ID and frame data; it uses `offer` only to ask whether any move is available | Acceptance selects and starts Y |
| Two requests select the same fallback Y, but only the later request is cancelable | The kit keeps the first Y before it checks the second request's legality | The later permitted request can start Y |

Sources: [forecast selection](../../../crates/ambition_platformer2d_actor/src/body/actors/update.rs),
[request and start selection](../../../crates/ambition_combat/src/moveset/mod.rs),
and [derived running grab](../../../crates/ambition_entity_catalog/src/smash_capture.rs).
These are source-supported cases. This review did not run a match or measure
their effect on AI success.

For the third case, let neutral request X and forward request Z both fall
back to Y. Let the playing move permit Z but not X. Neutral is enumerated
first, so the kit stores Y as blocked. Its `move_id` deduplication then drops
the permitted forward route. Equal selected definitions do not make their
requested bindings equivalent.

The trigger also resolves named chain successors from the current playback;
the kit does not use that resolver. Include that choice in the extraction
of the covered request paths. Do not claim a complete offer while leaving
another interpretation of the same supported request in the forecast.

**The three table cases, corrected at the forecast (2026-12-02).** These
are not yet the shared selector the implementation below asks for; they
make the forecast agree with the trigger for the three cases above.
- **Running grab:** `capture_candidate` takes the body's running state and
  resolves the press with the trigger's own call,
  `move_for_flat_verb(GRAB_VERB, grounded, running)`. The old
  `move_for_directional_verb` has no running branch. A temporary probe
  (not kept) built a kit with `grab` and `grab_dash`: standing, kit and
  trigger both gave `grab`; running, both gave `grab_dash`.
- **Grab fallback:** the candidate's id and frame data are the move
  `MoveAdmission::offer` selects (the fallback when the grab is
  unaffordable). The cancel window is still asked about the requested
  grab, as the trigger asks it.
- **Blocked press hides a permitted one:** `attack_kit_of` computes each
  press's legality before merging presses that start the same move. A
  later press that may start it now replaces an earlier blocked binding.

The fallback and merge cases were not probed: they need an admission
cost and a playing move's cancel window in one fixture.

*Chain successors, the same day.* The trigger's successor lookup is now
`ambition_combat::moveset::chain_successor`, and the kit reads it for a
basic press under the trigger's conditions (an aimed press takes a branch
window; an undirected press, or a re-press of the playing move, takes the
next part; a smash press never does). A temporary probe (not kept) played
`jab` with a window naming `jab2`: the kit offered `jab2` as startable now
(`Now`), the move the trigger's neutral press starts. Before this, the kit
offered `jab` as `BlockedByPlayback`, because the window names only `jab2`.
Actor lib 595, smash demo 310 and `smash_it` 63 passed; app filters `grab
brain fighter kit` 97 passed and 3 ignored.
Run with this change: actor lib 595, smash demo 310 and `smash_it` 63
passed (6 ignored); app filters `grab brain fighter kit` 97 passed and 3
ignored.

*One request selector, the same day (step 1 and part of step 5).*
`ambition_combat::moveset::MoveRequest` names an attack, smash, special or
grab request with the facts its selection reads: direction, posture,
running, and what a held item does to melee. `select` returns the move and
the request's own cancel names; `continuation` returns the playing string's
successor. The trigger's grab, special and attack arms and its string
continuation call them, and so do `attack_kit_of` and `capture_candidate`.
The kit's own running, smash and chain branches are deleted. That closed
three more disagreements the table did not list:
- **Running smash, no dash attack:** the kit forced the attack verb for any
  running press and offered the forward tilt under the Smash binding. The
  trigger plays the smash, since only an authored running attack pre-empts
  it. The kit now offers the smash.
- **Smash with none authored:** the trigger falls back to the tilt; the kit
  offered nothing for that binding.
- **Running basic press, no dash attack:** the kit asked the cancel window
  with the running-attack names; the trigger asks with the plain attack's.
A smash re-press of the playing move now continues the string in the kit
too, as the trigger always did.

A temporary probe (not kept) built a kit of `jab`, `ftilt` and `fsmash`.
Standing and running, it offered `fsmash` for Smash/Forward. With
`dash_attack` authored, a running body was offered only `dash_attack`.

*Held items, the same day.* `MoveAdmissionReads::held_melee` reads the
body's `HeldItem` as a `HeldMelee`, and the snapshot passes it to
`attack_kit_of` and `melee_reach_of`, which select through `MoveRequest`.
A weapon's press is its own directional swing, with no smash or running
variant, and an item with no melee answers no attack press. A temporary
probe (not kept) on a kit of `jab`, `ftilt`, `fsmash` and `dash_attack`:
unarmed, it offered `fsmash` standing and only `dash_attack` running;
with a weapon, `jab` and `ftilt` both ways (reach 36, not the dash
attack's 46); with a no-melee item, nothing and no reach. Before this, an
armed body was offered the smash and the dash attack its press cannot
start. Combat lib 908, actor lib 595, smash demo 310 and `smash_it` 63
passed.

Not shared yet at the time: the trigger's `attack_from_run` movement event, the
out-of-shield and guard-special gates, and pogo. Both gates are shared
since 2026-12-02 (`out_of_shield_admits`), the run and pogo since
2026-12-05 (below).

*The out-of-shield gate is not a refusal (read 2026-12-02).* The trigger
reads `OutOfShieldGate` from the guard's STATE, which stays up through drop
lag after the brain stops holding shield. A non-up attack pressed in that lag
is not refused: the press is buffered and starts once the guard is down. And
with the shield button still held, an attack press is a shield grab. So
marking those kit rows `Refused` while the guard is up would make the
fighter skip every attack for a decision interval after it shields: a
behaviour change, not a truer forecast. The truthful forecast needs a
legality that says "startable when the guard drops" (or names the grab a
held-shield press becomes). Until then the kit does not read the gate. Affordability is still
offered per binding through `MoveAdmission::offer` (step 2).

*Resolved 2026-12-11 (Q193).* While the guard's drop lag runs,
`buffer_combat_action_presses` does not age the body's buffered presses, so
a press made during or just before the release lives until the lock ends,
and `trigger_moveset_moves` decides then. A lock a hit imposes (shieldstun,
a break, recoil) still ages the window. Witness:
`a_press_during_the_guards_release_outlives_the_buffer_window`, which has a
no-release control. The combat library (933) and 69 shield, smash and
buffer `app_it` tests pass. The 2026-12-02 record follows.

*Drop lag outlasts the buffer (read 2026-12-02).* Letting go of the guard
lowers it at once (`active` false) and charges `drop_lag_timer`, which
`body_action_lock_timer` folds into the lock. The kit's admission therefore
already offers every row as `Refused` during drop lag, and the trigger
defers a buffered press until the lock ends. But the authored drop lag
(Smash `match_rules.ron` 0.1833 s, Ambition defaults 0.18 s) is longer than
the default `action_buffer_s` (0.1667 s), so a non-up attack pressed on the
tick the guard comes down may expire before the lock ends: by the numbers,
the press is lost by about one tick, not delayed. Tick order (trigger
against movement, buffer decrement against lock decrement) decides it, so
this is unmeasured.

*Measured, and the gate read by the kit (2026-12-02).* A temporary probe (not
kept) on a live smash stage held seat 0's guard, then released it with a jab
press on one tick. The drop lag and the attack buffer both read 0.1667 s
after that tick and fell together; the lock still held 1e-8 s on the tick
the buffer emptied, and the jab never started. So a press the raised guard
holds back is lost, not delayed. `MoveAdmissionReads::admission` now also
reads the body's out-of-shield rule (`MoveAdmission::out_of_shield`, an
`OutOfShieldForecast` of the guard's gate and action set), and the kit
offers a row the gate holds back as `Refused` through
`out_of_shield_admits`, built from the trigger's own pieces: a grab by the
grab permission, a special if it rises or is the guard special, an attack or
smash if it rises. The trigger's own arms are unchanged. Combat lib 908,
actor lib 595, smash demo 310, smash_it 63 (6 ignored) and the app filters
grab/brain/fighter/kit/shield 102 (4 ignored) passed.
Run with this change: combat lib 908, actor lib 595 and smash demo 310
passed.

*One fallback, the same day.* The trigger's fresh-start and cancel roads
accepted through `accepted_or_variant`, a second copy of the one-hop
`when_refused` fallback the kit asks through `MoveAdmission::offer`. Both
roads now call `offer` (their admission is never `locked`, so the answer
is the same), and the copy is deleted. The cancel check is one function
too: `playback_admits` (the request's cancel names plus the move's id
against the playing move's windows) serves the trigger's cancel road and
the kit's `legality_of`.

*One resolver, the same day (step 3).* `ambition_combat::moveset::resolve_press`
takes a selected press and returns, without spending, the move it asks for
(the playing string's successor or the selection), whether the playing
move's windows admit it, and what `MoveAdmission::offer` would start. The
trigger's cancel road, the kit's attack rows and `capture_candidate` all
resolve through it; the kit's `legality_of` and its own continuation and
offer composition are deleted. The kit's legality is read off the result:
blocked by playback, else refused when nothing is offered, else now.
Acceptance still builds its admission from that tick's facts and alone
tears down, spends and starts.

*Witness, the same day.* Two temporary probes (not kept) crossed the kit
and the trigger on one moveset each:
- **Fallback with different timing:** `jab` costs a meter the body lacks
  and names `jab_weak` (0.9 s against 0.4 s). The kit's neutral row was
  `jab_weak`, `Now`, with `jab_weak`'s 0.9 s frame data; the trigger
  started `jab_weak` for the same press.
- **Blocked first, permitted later, common fallback:** `jab` and `ftilt`
  both fall back to `weak`; the playing move's window branches into
  `ftilt` for a forward press only. The kit bound `weak` to the forward
  press as `Now` (the neutral press, enumerated first, is blocked); the
  trigger left the neutral press blocked and started `weak` for the
  forward one.
The running grab was probed the same morning (above). A bank change between
observation and execution needs no probe of its own: acceptance builds its
admission from its own tick's queries and never reads the kit, so the
first probe's trigger refused `jab` with no bank whatever the kit said.
The out-of-shield gate is read by the kit too (above, 2026-12-02). The
run and pogo halves were closed 2026-12-05 (below). Also
recorded above: an attack the raised guard holds back is lost rather than
delayed, because the drop lag outlasts the action buffer by a tick. That
is a feel decision, not a forecast one.

*The run and pogo, 2026-12-05.* The trigger asks `running ||
attack_from_run` after the movement step. The kernel sets `attack_from_run`
only for a grounded running body whose stick still pushes along its travel
(`steers_in_run`), and the step clears `running` for any other stick. The
kit reads the run from before the press, which is the same run the kernel
reads; what it cannot know is the steer, because the brain picks its
movement after the kit is built. So a dash-attack or running-grab row
carries `AttackCandidate::run_stance`, and a brain that presses such a row
holds the run steer through the press (`keep_the_run`), as a player keeps
forward held into a dash attack. Before this, a running fighter that chose
to hold still or retreat and pressed Attack scored its dash attack and
started a tilt or jab. This was read from the code; no probe was run. Pogo needs no row:
no brain presses the pogo button, and its road selects the request of the
Basic/Down press without a string continuation.

**Implementation:**

1. Extract the contextual selector beside combat's existing admission.
   Pass the existing resolved request and the current body/playback facts
   it needs. Both the trigger and forecast call it. Input capture, buffer
   lifetime, body mutation and schedule order stay in their current owners.
2. Keep requested binding/cancel identity separate from the selected
   prepared move and source. Resolve current eligibility, contextual
   permission and candidate affordability in production order. Read grab
   geometry, timing and recovery from the selected move, including fallback.
3. Use a borrowed result or existing prepared handle. Acceptance reads its
   current facts again, then commits teardown, costs, turns and start once.
   A previous forecast neither reserves resources nor authorizes a start.
4. Resolve each binding's legality before coalescing equal selected moves.
   Keep a deterministic valid binding for an equivalent execution, or the
   small set of distinct bindings when the consumer needs them. A blocked
   route must not hide a permitted route. Do not multiply identical scoring
   candidates merely because several buttons can select them.
5. Delete the corresponding forecast-side selection branches. First cover
   the attack, special and grab requests the kit already publishes, including
   running stance, one-hop fallback and current-playback continuation.
   State any remaining unsupported request class at the reader boundary.

Keep this within the native action owner. It needs no persistent offer
component, generic action registry, global body state, second scheduler or
snapshot of the whole actor. The current `MoveAdmission` and prepared
repertoire remain useful parts of the operation.

**Witness:** use the existing attack-kit/trigger crossing. Under unchanged
facts, the emitted binding must start the offered move with the offered
frame data. Cover a running grab, a grab fallback with different timing,
and the blocked-X/permitted-Z/common-Y case. Keep the reverse cancel case.
Change the resource bank or reaction state after observation and require
execution to recheck, with no spend caused by the old offer. This is a small
production-path comparison, not a roster-wide match campaign.

The selected move's authored geometry must also use the same source sample
as execution. [CLIP3's remaining consumer](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
fixes a current seconds-versus-phase mismatch. Keep current mutable
admission separate from immutable prepared sampling facts.

### Remove

Remove independent start predicates after their consumers use the common
policy. Remove retrospective cancel decisions after their authority moves
before the physical spend. Keep distinct reasons for refusal. Remove any
manually seeded interruption from the new production witness, not from a focused pose-routing
fixture that intentionally starts after the reaction. Do not add another
player/CPU split or a guard in every move handler.

### Acceptance

Use one real hit during an active move, then one press during hard reaction,
with the normal combat schedule. Require the old move's future windows to
stop and the new move to remain unspent while forbidden. A buffered press
that is still live starts exactly once when permitted; an expired press
starts nothing. Preserve separately authored hold/repeat behavior.

Use armor as a non-interrupting control. Include a landing-tick request that
must wait for its authored lag, and an autocancel control that need not wait.
The Ambition home-body/PCA fixture in
[`a_hit_on_the_player_freezes_the_match`](../../../game/ambition_app/tests/a_hit_on_the_player_freezes_the_match.rs)
is a real-hit starting point. Preserve Ambition's permitted attack after hard
recoil ends if its softer hitstun policy allows it. Smash's stricter policy
must use the same operation with its own rules.

Keep one rollback witness over interruption and subsequent acceptance where
the existing harness supports it. Do not create a roster-wide test campaign.

**Run 2026-12-14** (`a_hit_interrupts_a_move_and_a_press_waits_for_the_lock`,
three tests, all under the sync test, in `switch_lab` through the sandbox
player's real input):
- **Interruption.** Alice plays her attack, and a goblin's `tilt_forward`
  strikes her from behind. On the hit tick her move is gone, and she serves
  a 0.12 s recoil lock (four ticks of it are hitlag).
- **Expired press.** The fixture sets her action buffer to 0.05 s, because
  the authored 0.167 s is longer than this lock. A press on the tick after
  the hit starts nothing in the 120 ticks that follow.
- **Live press.** A press made with less than the buffer left on the lock
  starts no move while the lock runs. It starts one move on the first tick
  the lock reads zero, while her softer hitstun still runs: Ambition's
  permitted attack out of hitstun. It is not the interrupted move's
  instance, and no second move follows.
- **Landing lag.** Her `air_down` (0.28 s authored landing lag, autocancel
  after 0.4 s) dropped from 120 units lands at move time 0.30. That landing
  charges 0.07 s of lag (Ambition's landing-lag share of the authored lag).
  A press in that lag starts one move on the first tick the lag reads zero,
  and not before.
- **Autocancel control.** Dropped from 240 units, she lands at move time
  0.43 and is charged no lag.

The armor control is the actor library's
`a_launching_hit_ends_its_victims_move_and_armor_keeps_it`. NOT RUN: Smash's
stricter hitstun policy through this operation, and authored hold/repeat
behaviour across an interruption. ACT1's acceptance has no other open
clause.

## ACT2 — Resolve body action time once per step

### Failure

Per-body hitlag currently stops travel without supplying the same interval to
move playback. A frozen attack can advance windows, charge or flow while the
body is still. The single-room primary-body clock shortcut can hide this in a
human match and leave a different result in a CPU-only match.

The timer calculation also mixes units. A hitstop remainder expressed in
unscaled seconds cannot be subtracted directly from a proper-time interval.
Paralysis uses proper seconds and needs its own conversion. Adding more
`if timer > 0` checks after each owner has already decremented its timer
would produce different answers at expiry.

Ordinary actor and home-body integration also receive world/room intervals
without reading `ProperTimeScale`, while move and reaction clocks do read
it. This is a second current customer of the same budget: a body under a
local time effect must move and act on the selected rate.

### Implementation

Extend the existing reaction-step operation to return the step's execution
budget before it mutates expiry timers. The budget distinguishes:

| Interval | Required meaning |
| --- | --- |
| Unscaled step interval | The existing simulation-step snapshot used to expire hitstop; no new wall-clock read |
| Body proper interval | World/room policy and body time scale applied once |
| Action interval | The remaining interval after the applicable hitstop or held-reaction portion |
| Presentation sample | The owner's elapsed time or phase used to draw this episode |

Resolve holds in their declared units. With only hitstop, an unscaled step
`u`, hitstop remainder `h`, and constant proper-time rate `r`, the
available proper time is `r * max(0, u - h)`. It is not
`max(0, r * u - h)`. If another hold uses proper seconds, convert it to
the common interval before taking the union. A zero proper-time rate needs an
explicit zero-action case, not division by zero. Preserve the existing
tick-granular contact model; this is not a new continuous event solver.

Use the resulting budget for movement, move timeline/charge/flow,
`BodyPoseClock` and, when present, floor recovery. The physical pose clock
in `advance_body_pose_clocks` currently advances without local hitlag. It
feeds authored hurt profiles, semantic rigs and landmarks, so fixing the
rendered picture alone leaves gameplay sampling on a different beat.
Replace the raw world intervals at both body
integration entry points. Keep their current ordering and one-time event
consumption. State the activation cut for a new hold created after the
budget was sampled. In the current schedule, a hit resolved after move
Prepare affects subsequent execution; do not undo movement or contacts
already settled. An earlier effective hold must be observed at the next
applicable execution cut through the owner. A stale entry budget cannot
override it, and consumers must not each invent their own remaining interval.

Hitstop expiry must keep advancing on its existing unscaled
clock, or a freeze would prevent its own end. Keep control sampling and SDI
on the clocks their rules require. Do not freeze every timer because one
action is held: statuses, invulnerability, input buffering and leases each
retain an explicit owner policy. A saddle or other external pose owner can
suspend ordinary displacement while a permitted move keeps running. That
relation is not, by itself, a hold on the body's action clock.

Make room/global hitstop come from the existing resolved-impact and room
policy. Remove the direct primary-body-hitstop shortcut that bypasses it.
Preserve authored Ambition world freeze and intentional observer blink or
transform slow motion. A human seat must not silently change Smash's
per-body freeze into a world freeze.

A small ephemeral per-step value can bridge ordered systems. Rebuild it at the
same cut after rollback; it is not another independently restored clock or
event log. Render updates sample accumulated owner time/phase. They must
not add this fixed-step budget once per rendered frame; that would change
playback at 60 versus 144 Hz. For a body with no local hold, action time is
the existing proper interval. No dynamic clock graph, map lookup per timer or callback framework
is needed.

### A paused action still has a live state

Setting playback delta to zero is not the complete fix. The current
`advance_move_playback` can still emit sustain effects, traverse instantaneous
flow nodes and fire an unfired event at time zero. A blanket early return
would also skip maintenance of live strike and defense state. Use these
separate rules inside the existing update:

| Operation | Rule during a body action hold |
| --- | --- |
| Input observation | Keep the selected aim, release, DI, mash and buffering rules; observation does not itself accept an action |
| Existing strike, defense and held contribution | Keep the current state present, attached to its owner and reconstructed after rollback; preserve its hit memory |
| Timeline, charge and move-owned cadence | Spend only the released action interval, according to that operation's clock |
| Contact-enabled move flow | Retain the occurrence's contact latch; take the continuation at the next eligible action update |
| Native contact already accepted | Settle it at its current receiver cut; do not defer ordinary damage or reaction until the attacker's flow resumes |

A charge hold is different from a body action hold. It can spend positive
action time on charge while its timeline remains fixed. Do not decide flow
eligibility from the charge-adjusted timeline delta alone. Preserve existing
input/release semantics without awarding charge for held body time.

Use an explicit endpoint convention at exact hold expiry. The body may
accept an action once permission has returned at that cut, and may emit its
instantaneous entry once. It gets no elapsed action time from the preceding
fully held interval. An already-live held action must not replay entry work.
Room/mode suspension remains a separate permission; a zero delta is not
enough to infer either an accepted entry or an ended action.

### Input-dependent continuation is distinct from an action hold

The `00bf92c22142` [IN5 follow-up](participant-action-system.md#in5--withdraw-input-dependent-continuations-at-an-admitted-cut)
finds a pending `PlayerProjectileState` charge that can miss release during
capture or after possession moves its driver. It remains pending under
neutral input. IN5 proposes cancellation without firing when that charge
loses eligible supply or its accepted driving assignment. That policy is
bounded to this input-dependent continuation; committed `MovePlayback`
still follows its body's native interrupt/completion rules.

Keep input ownership/continuity and the action interval separate. A body
action hold can preserve the controller and selected aim/release
observation while allowing no charge progression. Input withdrawal can end
the pending charge even if simulation time remains positive. A gated zero
`ActorControl`, zero `dt`, or absent ephemeral tick message cannot decide
which case occurred. Consume IN5's admitted interruption and the native
assignment transition at the appropriate owner cut. Do not freeze all
input observation to repair time, or cancel every accepted move to repair
a lost release. IN5 owns source/latch/wire meaning; ACT2 owns time.

### Sustain lifetime and cadence need separate facts

The Officer counter and capture reach use sustain as a level signal:
their window remains present. Apple rain uses repeated invocations to spend
a projectile cadence. The extension host currently gives these handlers
world time times room pace, without body action time. Suppressing sustain
on a held body can withdraw a live stance or trigger an idle reset; keeping
it with the old delta can produce shots while the move is paused.

Retain the sustain occurrence and its live contribution. Carry the selected
action or timeline interval to a move-owned cadence through the existing
technique invocation. A refresh signal does not authorize another elapsed
step. Keep maintenance work distinct from a new imperative attempt, such as
a capture acquisition, and apply that native owner's selected eligibility
at the attempt cut. Do not globally replace `ScopePace` or `Invocation::dt`.
The self-ending time-dilation module deliberately uses world/room time.
Keep that countdown independent of the body clock it controls. The current
native `TimeScalePort` lowerer accepts only finite positive scales; use
world/room pause for a zero-gameplay-time control. A shark lease, a detached
projectile and a target's
status also retain their declared clocks and lifetimes. Use the existing
[effect ownership contract](actor-effects-and-modifier-composition.md#activation-clocks-and-read-cuts).

### Input precision does not own a floor episode

The home-body adapter writes its responsive input interval into
`InputState.control_dt`. The kernel uses that override in `tick_knockdown`,
which spends tumble, prone, getup invulnerability and tech timers together.
Ordinary actor input normally leaves the override zero. Passing action time
to motion alone does not repair this difference.

At the existing kernel seam, separate input observation/leniency from
maneuver progression. Existing tumble/prone progression must use the
selected action interval in ACT2; do not defer that repair until ACT3.
ACT3's duration and pose phase use the same contract. Tech
press lifetime and lockout keep an explicit selected policy. Preserve
precision blink and other deliberate input-clock behavior; do not remove
`control_dt` or move every input timer onto action time.

The kernel also clamps a positive movement interval to 1/30 second. This
packet must state the supported normal-step/rate range. It does not establish
arbitrary high-rate equivalence or solve skipped combat windows. A bounded
substep or event-crossing policy needs its own customer; spawning all skipped
hitboxes at the final pose would not reproduce contacts along the path.

### First slices done (2026-11-23)

A body's action time is resolved once per step. `advance_body_reactions`
reads the reaction timers before they decay and writes `BodyActionStep`,
the share of the step's proper interval the body's action may spend:
`BodyCombat::released_action_share`, which is `released_action_dt` over
the proper interval. `released_action_dt` spends hitstop in unscaled
seconds and paralysis in proper seconds:
`max(0, min(proper - r*h, proper - p))`. Stun and recoil lock thaw on it,
replacing `proper - max(h, p)`; the two agree at `r == 1`.

`BodyActionStep::share` is what each reader multiplies its own proper
interval by. A body held in place reads zero. A body built after the
reaction cut falls back to its post-decay hitlag. The readers are:

- both body integration roads (actor and home), as travel;
- `advance_move_playback`, for timeline, charge and flow;
- `advance_body_pose_clocks`, for the physical pose clock.

On the step a freeze expires, travel, the move and the stun therefore all
spend the same released remainder. N frames of hitlag now give N frozen
ticks. Before this, travel and the move took the whole expiry step while
the stun took none of it.

While the share is zero, a move fires no event and runs no flow node; a
fresh move's entry event fires once on the release step. The live strike
volume and its hit memory are untouched, and sustain keeps emitting as a
level signal. Before this, an attacker froze for the hitlag it earned on
contact while its swing kept running, so the swing ended early relative
to its body.

`BodyActionStep` and OBS3's `ModuleObservation` are declared
rollback-derived components.

The clock ladder no longer has a rung for the observed body's hitlag. A
world freeze on a connect comes only from the room's `world_freezes_on_hit`
policy, armed as `ImpactHitstop` for every seat, CPU or human. A human
seat in a platform-fighter room now keeps Smash's per-body freeze, as a
CPU-only match does. In Ambition rooms a connect still stops the world,
for the room's capped hitlag. A guard deflect and a finishing blow, which
set body hitstop without a resolved connect, now freeze only their bodies.
They also did so in a CPU-only match.

Floor progression landed (2026-11-23). `tick_knockdown` takes two
intervals: tumble, prone and getup invulnerability progress on the body's
action interval (the kernel's `raw_dt`, which carries the action share),
while the tech press lifetime and its lockout stay on the input interval
(`control_dt`) as the explicit leniency policy. A home body whose responsive
input clock outruns a slowed world no longer stands up early, and a frozen
body's prone timer holds. Actors, whose `control_dt` override is zero, are
unchanged.

Sustain cadence landed (2026-11-23). A sustained effect is still emitted
every step its window is live, held or not, so a stance stays present. The
event now also carries the emitting move's action (timeline) interval for
that step, as `MoveEventMessage::action_interval`. The effect dispatch
forwards it as `ActorActionMessage::action_interval`. The fighter-special
and boss-cast triggers queue it with `ExtensionInvocations::trigger_over`,
and the host uses it as that invocation's `dt` in place of the room clock at
the scope's pace. A held boss's apple rain therefore waits instead of
banking spawns, and a dilated one slows. `ScopePace`, every other trigger,
and the time-dilation module's world/room clock are unchanged.

Dilated travel landed (2026-11-23). A technique's time-scale status
(`TimeScalePort`) now writes `ClockDilation`, a canonical rollback component
(schema 537) apart from `ProperTimeScale`. Both integration roads multiply
travel by the dilation. The move timeline, press buffer, guard clocks,
pose clock and presented animation read
`ProperTimeScale::dilated(scale, dilation)`. The reaction-budget producer
still omits that dilation; the remaining
[recovery follow-through](#include-gameplay-dilation-in-the-reaction-budget)
is open. A body slowed by the dilation special now travels slowly as well
as swinging slowly. A relativistic body's measured proper-time rate still
slows only its own clocks, and its coordinate travel stays on world time.

The CPU-only and human-seat Smash acceptance landed 2026-11-27. The earlier
note that this VM cannot seat a Smash round was wrong: the demo's
integration tests build the real app and route into battle. The test is
`local_hitlag_holds_only_the_struck_bodies_with_cpus_and_with_a_human_seat`
(`ambition_demo_smash_app`, `smash_it`). It runs two George mirrors for
1800 ticks: CPUs at rung 9, then a human with no controller (neutral input)
against a CPU. On every one-tick step a fighter spends wholly in hitstop,
its released action share is 0, it does not travel, and its move time does
not advance. On the step its hitstop runs out, the released share is
`(step - remainder) / step`. Measured: CPU-only, 247 held steps and 16
expiries; human seat, 333 and 20. In 217 and 316 of those held steps the
other fighter, not in hitstop, moved or advanced its move, so the hold
belongs to the struck body, not the match. The physical pose clock is
checked where a body carries one. George reads no pose clock (no rig, no
authored hurt profiles), so this run does not exercise it; the core
witnesses cover it. Not covered here: the non-identity proper-time expiry
and the authored world freeze (core/actor witnesses), and the home-adapter
floor episode.

### Include gameplay dilation in the reaction budget

**Landed 2026-12-01.** `advance_body_reactions` now queries optional
`ClockDilation` and resolves `ProperTimeScale::dilated` once per body, at
its room pace. The same interval feeds `released_action_share` and
`decay_reaction_timers`; hitstop keeps its unscaled expiry, and the
consumers keep their own multiplication. A temporary probe (not kept) ran
the producer at 60 Hz with 0.008 s of paralysis. Under dilation 0.35 the
old producer left paralysis at 0 with a share of 0.520. The new one leaves
0.002167 with a share of 0, the review's two columns. The identity-clock
control and a pure 0.008 s hitstop under dilation 0.35 both stayed at a
share of 0.520 with the hold spent. Not run: the native acceptance below
(the real `TimeScalePort` lowerer with an accepted Paralyze hit, both body
roads, a room pace change and a rewind). Actor 595 and combat 908 pass, as do
69 dilation, time-scale, paralysis, hitstop, hitlag, reaction-clock,
relativity, rollback-coverage and lift app tests.

The review that opened the case follows.

**Source review at `c903d99e8c2e`, 2026-11-29.** The pre-decay action
share and the consumers above are landed. Their remaining mismatch is in
`ambition_platformer2d_actor/src/body/reactions.rs`:
`advance_body_reactions` queries only `ProperTimeScale` and computes
`time.entity_dt(ProperTimeScale::or_default(scale)) * room_scale(entity)`.
It gives that interval to both `released_action_share` and
`decay_reaction_timers`. Move and physical pose clocks already use
`ProperTimeScale::dilated(scale, dilation)`; both body integration roads
apply gameplay dilation to travel. Recovery can therefore spend more time
than the body's slowed actions have available.

This is a native status contract. `lower_time_scales` in
`ambition_combat/src/extension/status.rs` writes `ClockDilation` for the
body. Patent Clerk's authored counter asks for `smash.time_dilation` at
scale 0.35 for 0.45 seconds. His `light_argument` also authors a native
`Paralyze` hit. The Rhai `time_scale` request reaches the same lowerer, so
the rule also applies to gameplay authored without an engine rebuild.

Use a constructed overlap to expose the missing factor. At the current
60 Hz step, proper-time rate 1, room pace 1 and gameplay dilation 0.35,
take a body with no hitstop and 0.008 proper seconds of paralysis left:

| Result | Current reaction producer | Producer using the consumer's dilated clock |
| --- | --- | --- |
| Proper interval | About 0.016667 s | About 0.005833 s |
| Paralysis after decay | 0 | About 0.002167 s |
| Released action share | About 0.52 | 0 |
| Move or travel interval after the share | About 0.003033 s | 0 |

The producer clears the hold while the slowed body has not reached its
end. The same issue affects proper-time recovery amounts. Pure hitstop is
a separate control: its released fraction can remain correct because both
its proper-time conversion and the denominator scale together. Its expiry
must remain unscaled. The table is a source deduction, reproduced by a
temporary float32 arithmetic probe; it is not a new native gameplay result
or a claim that the two authored moves naturally produce this overlap.

**Bounded change:** query optional `ClockDilation` in the existing reaction
producer. Resolve `ProperTimeScale::dilated` once per body and apply its
room pace once. Use that same proper interval for the pre-decay share and
recovery decay. Remove the producer's undilated calculation. Keep the
consumers' existing multiplication: a share is a fraction of their own
interval, not a second time scale.

Keep `BodyActionStep` derived from restored canonical state. No new clock
component or global clock cache is needed. Preserve the default scale of
1 for absent components and `RoomFreeze::for_bodies`' no-local-pace fast
case. Do not add a room lookup for each timer or each action reader.

`ScopePace` already means the scope's room pace; it contains no body
dilation. Do not change it to fix recovery. The self-ending dilation
module keeps its world/room countdown, and sustain dispatch keeps its
explicit action-interval override. Coordinate travel still excludes
relativistic `ProperTimeScale`. Session time, input leniency and the
[ISL-1b native room-step completion](island-rollback-and-compact-peer-input.md#isl-1b-completion--one-room-step-for-module-owned-work)
retain their own contracts.

**Native acceptance (done 2026-12-04):**

- **Done 2026-12-04:** the reaction harness has the partial-paralysis case
  (`a_dilated_body_stays_paralysed_while_its_slow_clock_has_not_spent_it`
  in `crates/ambition_platformer2d_actor/src/body/reactions.rs`). At 60 Hz
  under dilation 0.35, 0.008 s of paralysis leaves about 0.002167 s and
  releases nothing. The identity clock and a pure 0.008 s hitstop under
  0.35 both release about 0.52, with the hitstop spent. The role/handoff
  and stopped-simulation tests are kept as they were.
- **Done 2026-12-04**, in
  `scripts_can_compose_status_clocks_credit_and_area_strikes_for_any_controller`
  (`game/ambition_app/tests/scripted_status_capabilities.rs`). A Rhai module's
  `time_scale` request reaches the real lowerer at 0.5. An accepted 0.3 s
  Paralyze hit reaches the player through the home receiver and a combatant
  NPC through the actor receiver; a bystander only registers a hit, so the
  NPC carries `ActiveCombatant`. Over 12 held steps with the stick held
  right, each body spends 0.1 s of paralysis (an undilated clock would
  spend 0.2), releases no action share and does not travel. The rest runs
  out within a tick of its dilated due time, the step it ends on releases
  a share, and then the player walks. An attack the freed player then
  starts advances its move time by half a step a tick (0.025 s in 3 ticks
  against 0.05 undilated). The run is under the sync test (check distance
  4), so every step is rewound and recomputed from restored state. The
  room pace change and stopped gameplay time are in the reaction harness
  (next item).

  The original item: use the real `TimeScalePort` lowerer and an accepted
  Paralyze hit to establish the next-tick clock and reaction state. Check the held step
  and its expiry through recovery, travel and a move or physical pose
  consumer. Respect ACT1 interruption when arranging the move; do not
  seed playback that the real hit must end. Action admission must not
  resume while paralysis remains.
- **Done 2026-12-04** in the reaction harness
  (`crates/ambition_platformer2d_actor/src/body/reactions.rs`). The identity,
  proper-time-only and pure-hitstop controls are kept.
  `a_rooms_pace_and_a_bodys_dilation_each_apply_once` puts a body at
  proper rate 2 and dilation 0.5 in two live rooms. In a room paced at 0.5
  it spends half a step of paralysis; in the other it spends a whole step.
  The stopped-simulation case now also carries dilation 0.35: recovery
  holds and hitstop still expires.
- **Done 2026-12-04 by the same test:** both body roads run, and the
  sync test replays the bounded sequence from restored state each step.
  The hitlag receipt, sustain state and the dilation module's own
  countdown were not touched. The original item: exercise actor and
  home-body paths, then rewind the bounded sequence through an existing
  replay fixture. Recompute the share from restored
  state. Preserve the landed CPU-only/human-seat local-hitlag receipt,
  live sustain state, and the dilation module's self-expiry clock.

No runtime cost or speedup is measured by this follow-through. It closes
one producer/consumer mismatch within ACT2; it does not replace the
existing clock policy or reopen the completed hitlag work.

### Remove

Remove separate reconstruction of the held fraction in move, movement and
recovery readers. Remove the primary-hitstop-to-world-clock special case.
Retain the existing time authority, room pace, effect clock declarations and
native-module clock work. This completes a concrete part of the older
[proper-time audit](expressive-move-capabilities.md#status-resources-and-forms);
it does not create another time service.

### Acceptance

Use a real local-hitlag hit in a CPU-only Smash match, where global observer
freeze cannot mask the result. Compare body travel, move time, charge/flow
and the physical pose sample across the hold, then the start of hitstun.
The uninvolved fighter or stage
object must continue. Repeat the same controlled sequence with a human seat;
the gameplay clocks must agree.

Exercise one expiry step at a non-identity proper-time scale and one
room/global freeze selected by Ambition. Check that hitstop still expires,
stun spends only the released interval, and authored world freeze survives.
A prior test with only manually seeded timers or global freeze cannot prove
this local crossing.

At a touched sustain boundary, keep one live defense/reach through the hold
and require a move-owned cadence and latched flow to resume once without
extra progress. Retain self-expiry under valid positive dilation and the
separate room/world-pause control. Exercise the home
adapter with a nonzero input-clock override for one floor episode; a core
fixture with `control_dt == 0` does not cover it. Reuse existing fixtures
for these distinct crossings instead of adding a clock matrix campaign.

Report changed intervals and event counts. No frame-time improvement or binary
size reduction is claimed by this plan.

## ACT3 — Give floor recovery its own episode

### Failure and scope

A successful tech currently clears tumble, sets invulnerability and one
velocity, then returns input with only the evade edge removed. A getup clears
prone immediately. The remaining movement step can accept a jump or change
the assigned velocity through ordinary steering and friction. The pose
selector then uses invulnerability as the duration of the recovery.

These are separate problems: action commitment, motion ownership and defense
are represented by one short-lived side effect. Adding art cannot establish
the missing maneuver. The intended duration and cancel policy must be authored;
this review does not import a reference game's frame table.

### Implementation

Extend the existing private movement maneuver state with a floor-recovery
episode. Keep it optional for a body with a floor game. Record the accepted
kind, occurrence, body-relative direction, elapsed action time and resolved
timing policy. The policy states:

- the action duration and permitted exit/cancel windows;
- its motion rule, including braking and response to support loss;
- its invulnerability window;
- the semantic pose phase, projected from the same episode.

Use existing movement/sweep authority for the motion. A roll is not a
teleport or an impulse that ordinary locomotion can immediately replace.
Compose its motion with the body's scale/frame policy; keep existing portal
accepted-path and contact rules. Do not force every action onto a root-motion
curve or every movement model into the axis-swept floor game.

A tech jump, getup attack, ordinary stand and roll may have different rules.
A getup attack enters the normal move owner at its permitted cut. Current
`MovementOp::GetupAttack` has no combat consumer; the FX adapter ignores it,
and the raw attack can independently select an ordinary move. The comment
that combat answers this operation does not establish a handoff. Publish a
movement-selected request with the episode's authority, then let normal
combat admission accept it. Its own recovery lock must permit that declared
exit. Spend the originating press once; it must not also start a second
ordinary attack. The movement kernel must not gain its own strike runtime.
A resolved interrupting reaction,
capture, leaving support and leaving play terminate or transfer the episode
under their explicit policy. Damage through armor or a flinchless contact
does not end it merely because health changed. Do not clear it merely because invulnerability ended.

Publish kind, occurrence and phase to observation/presentation. Keep defense
as a separate projection. The
[clip request](../demos/smash-expressive-fighter-poses.md#clip1--carry-the-beat-through-the-existing-clip-request)
uses that phase; art length does not decide when control returns.
Keep only the episode's necessary state in rollback, with stable occurrence
identity and deterministic interruption.

### Remove

Replace getup/tech-as-an-unowned-velocity-write and
getup-invulnerability-as-an-animation-lifetime. Remove the shared constant
as a proxy for all four meanings once the authored policy is in use.
Keep existing hit, tech-contact and prone-orientation facts.

### First slice landed (2026-12-14)

A recovery is an episode of the private maneuver state
(`AxisManeuverState::floor_recovery`: kind, occurrence, action time, its
resolved length, the side speed it authored, its jump exit). The policy is
authored per body as `FloorRecoveryTuning`, one `RecoveryTiming` per way
out: `seconds` (the action), `invulnerable` (the defense) and `speed` (the
travel), and `jump_exit_after`, the one permitted exit. A platform fighter's
values are the engine default and Smash states them in its ruleset
(`match_rules.ron`, `body.floor_recovery`). The four shared constants are
gone.

- **Action and control.** While the episode runs, the kernel holds the
  body's input (`owns_control`) and combat starts no move
  (`BodyMotionFacts::getup`). The tick its action time runs out returns
  control: a press on that tick acts.
- **Motion.** A roll's side speed is the recovery's own: steering and
  settling stand down as for an evade, and the end takes back the push only
  when the body still moves at exactly that speed (`shed_side_push`, shared
  with the dodge roll). A roll that leaves its support is not measured.
- **Defense.** `getup_invuln_timer` is armed from the policy, apart from the
  action. Defense cues read it; the picture does not.
- **Interruption.** A launch that is a hit ends the episode at the launch
  gateway; a push does not. A new tumble or a collapse ends it too. A jump
  ends a wall or ceiling tech at once (the wall jump), keeping its travel.
- **Picture.** `body_state_clip` selects the recovery row from the episode,
  not from invulnerability, and the clip runs on its action seconds with its
  occurrence (`ClipRequest::from_body_state`, `recovery_clip`).

Witnesses (kernel unit tests): the getup roll travels its whole
`speed × seconds` and holds a pressed jump until its last tick; a getup
outlasts a shorter invulnerability; a hit ends a roll and a push does not;
the wall tech's jump still leaves higher. Not run: a real match capture and
a controller review of the times, which are a starting point.

### The getup attack's handoff landed (2026-12-14)

The kernel took an attack press out of a knockdown as the getup attack
(`MovementOp::GetupAttack`), and combat read the same press as an ordinary
move chosen by its direction. Nothing chose the getup attack, and the
`MovementOp::GetupAttack` comment said no consumer answered it.

- **The request.** Combat's trigger reads this tick's step, as it reads a
  run that ended in an attack. When the step holds `GetupAttack`, the
  attack request carries the getup stance (`MoveRequest::getup`), and
  `select` answers with the body's `attack_getup` move
  (`ATTACK_GETUP_VERB`), whatever the press's direction or strength. A smash
  press taken this way is not a smash (`RequestedMove::getup_attack`), so
  the move does not charge. A moveset that binds no getup attack answers the
  press with its ordinary attack. Either way the press starts one move.
- **Admission.** Combat admits the move as any other: the recovery has no
  action time, so its gate refuses nothing, and the move's own windows and
  locks hold the body.
- **The forecast.** The fighter brain's attack kit asks the same request
  with the getup stance while the body lies in a knockdown
  (`BodyMotionFacts::knocked_down`), so a CPU scores the move its press
  starts.
- **Content.** The Smash duelists (A, and B through its borrow) author a
  getup attack: low, on both sides, launching away on each, with a longer
  startup than the jab.

Witnesses: `a_getup_press_selects_the_getup_attack` (the selection, the
smash press, the fallback) and
`the_trigger_starts_the_getup_attack_the_step_selected` (the trigger starts
the getup move only when the step holds `GetupAttack`, and one move either
way). Not run: a match capture through ordinary input, where a real
knockdown's step reaches the trigger. That path is the one the running
attack and the locomotion escapes read.

### The ledge attack's handoff landed (2026-12-14)

The kernel took an attack press on a hang as the ledge attack
(`MovementOp::LedgeGetupAttack`) and also pushed `MovementOp::Slash`, which
nothing consumed. Combat read the press on its own and started a move
chosen by its direction from the hang. It also started moves from any press
during the hang or the lift, while the kernel pinned or carried the body.

- **The request.** `MoveRequest::getup` is the way out the step took
  (`GetupFrom::Floor` or `GetupFrom::Ledge`). A ledge attack selects the
  body's `attack_ledge` move (`ATTACK_LEDGE_VERB`). A moveset that binds
  none answers with its ordinary attack. The forecast asks the same request
  while the body hangs (`GetupFrom::of_lie`).
- **The gate.** While the body has a ledge engagement
  (`BodyMotionFacts::ledge`), combat starts no move, except on the tick the
  step took the press as the ledge attack.
- **The kernel.** The ledge attack no longer pushes `MovementOp::Slash`;
  the swing is combat's move. Its intangible half stays the kernel's.
- **Content.** Smash duelist A (and B through its borrow) authors a ledge
  attack: one forward volume onto the stage, startup inside the lift's
  intangible half, recovery open.

Witnesses: `a_getup_press_selects_the_getup_attack` (the ledge selection),
`the_trigger_starts_the_getup_attack_the_step_selected` (the ledge attack
starts the ledge move; a press on a hang or during a lift starts nothing),
and the app test `a_ledge_attack_starts_one_move` (Alice on a real ledge in
the sandbox, through the real step and trigger). No control was run on the
code before the change.

### Capture during a recovery (2026-12-14)

A grab caught a body whatever its evade or floor state: inside a dodge's
i-frames, a getup's invulnerability, or lying prone. A body caught in its
recovery kept the episode under the hold, so its travel and lock could
resume at the release.

- **Acquisition.** A grab does not catch a body that is `evading()` (the
  term the damage rule takes: a dodge's i-frames, a getup's invulnerability,
  a ledge's intangibility) or lying in a knockdown. A shield is still no
  defense against a grab. A getup whose invulnerability has run out is
  caught.
- **The episode.** An owner of the body's pose (`PoseOwnedExternally`: a
  captor's hold, a saddle) ends a floor recovery in progress, as a hit's
  reaction does (`knockdown::interrupt_recovery`). The hold sets the
  velocity, so there is no push to take back.

Witnesses: `an_evading_or_lying_body_is_not_captured` (capture) and
`a_held_pose_ends_a_recovery` (kernel).

ACT3 has no open item. The times are a first pass for a controller review.

### Acceptance and selection

Choose one fighter's floor tech and getup roll. Through ordinary input, show
the accepted motion and permission window, an independently shorter or longer
invulnerability window, and one interruption. Check the last recovery step
and first permitted action. Draw the corresponding clip from the same
episode. Include the wall/ceiling distinction when that route is touched.

ACT1 and ACT2 must establish admission and time before this packet promises
a timed maneuver. This packet remains below current flagship work. Its shared
kernel design makes later Ambition adoption possible; that possibility alone
does not make a Smash-only floor polish task a new top priority.

## Delivery and cost

| Packet | Can begin after | First customer | Cost boundary |
| --- | --- | --- | --- |
| ACT1 | Reaction interruption: narrow CR1 follow-on. Emission binding: existing admission/dispatch. No CR2 dependency | Ambition hard reaction/landing, Smash buffered moves, and equipment change during windup | Fixed-size permission projection at current acceptance cuts; bounded source binding with the affected use |
| ACT2 | Existing time/room owners; can proceed beside ACT1 | Smash local hitlag, Ambition reaction/time effects | One step budget; identity path for an unheld body |
| ACT3 | ACT1/ACT2 | One Smash tech and getup roll | One active episode; no per-frame allocation or roster scan |

Use existing body, combat and animation tools. Add only the trace fields
needed to see acceptance, occurrence, clock, interruption and completion.
Tests should protect the repaired crossings; visual and controller review
decide feel. A selected row, a spawned effect or a first boarding frame is
not proof that the associated action completed.

[CLIP3](../demos/smash-expressive-fighter-poses.md#clip3--preserve-source-motion-under-ruleset-retiming)
is a separate preparation correction. ACT2 determines how much selected
action time may pass. CLIP3 determines which source motion beat that time
denotes. The physical pose clock, visual fallback and prepared motion map
must retain their own meanings; none replaces the others.
