# Causal world changes across independent simulation histories

**State, reconciled at `c903d99e8c2e`, 2026-11-29:** CW1 and the ordinary CW2
pilot are implemented (`87c2170e`, `317287c2`, 2026-11-21). The later CW2
pressure correction is also implemented: typed admission, per-room credits
and reserved allocation settlement replace the eager overflow branches
found at `3ed50e318392`. Source and recipient retirement have owner tests
dated 2026-11-24. The [completion receipt](#completion-receipt-2026-11-21)
retains the remaining native acceptance and identity limits. This
reconciliation ran no new runtime witness. Since then, CW3's merchant deals
and CW4's scoped finality have landed (2026-12-14).
[The work queues](../queues/README.md) select work.

**Owners:** room history and confirmation remain in the selected host. Items,
quests, flags and world values keep their typed mutation owners. This plan owns
the agreement between those owners when a consequence leaves a history that can
still change. It revises the shared-store direction in
[SIMULATION-ISLANDS](island-rollback-and-compact-peer-input.md), and extends the
existing [committed world boundary](addressed-behavior-inbox.md#committed-world-boundary-between-islands).
It does not select a different network transport.

## Decision

A room may predict its own consequences. Another independent history may act
on those consequences only after they are final, or after the two histories
explicitly share a rollback authority.

An undo record can restore a value. It cannot restore the decisions that
another room made after reading that value. Keep this distinction in the
native gameplay road as well as in script ports.

The planned model has three parts:

1. A domain applies local speculative work inside its current rollback scope.
2. A typed domain operation carries a consequence across the confirmation
   boundary. The world owner accepts or refuses it once.
3. The result enters each affected room at a recorded simulation input cut.
   Replaying that room consumes the same result at the same cut.

This uses ordinary domain functions, the existing action-result identity and
the existing world-post admission pattern. It does not require a general
distributed transaction framework or an event-sourced replacement for every
store.

## Why the original shared-store plan was insufficient

The [ISL-2d design](island-rollback-and-compact-peer-input.md) chose immediate
world writes plus retraction. It explains how to undo an append, a keyed
overwrite or one room's delta to a shared count. Those operations solve
duplicate writes on replay. They do not establish causal isolation.

Consider the shared bag:

| Step | Room A | Committed world / room B |
| --- | --- | --- |
| 1 | Predicts a pickup that adds one cell | The shared bag exposes the cell |
| 2 | Has not confirmed that pickup | B spends the cell and heals |
| 3 | Corrected input removes the pickup | A's retractor removes its grant |
| 4 | A replays without the pickup | B's healed body and decision remain |

Subtracting the grant cannot undo B's heal. Remembering which writer set a
flag has the same limit: a different room may already have opened a door,
spawned an enemy or advanced a script because the flag was visible. A
commutative update does not make arbitrary readers commutative.

This was a source-derived counterexample at the initial review baseline,
`6895e516863872eb6d38093a27225ed8e2973d70`. CW1 subsequently ran the
dependent-reader case and recorded the failure below. CW2 changed the ordinary
cell path; it did not complete every admission and retirement case.

### Initial source evidence and subsequent corrections

| Existing owner | What it establishes | Limit relevant to this plan |
| --- | --- | --- |
| [OwnedItems](../../../crates/ambition_items/src/lib.rs), [item uses](../../../crates/ambition_platformer2d_items/src/narrative.rs) | One shared bag; native room actions consume it and change a body | A bag delta does not identify all later decisions that used the bag |
| [RoomWrite and retractors](../../../crates/ambition_platformer2d_shared_tangle/src/lifecycle/room_writes.rs) | Room/tick provenance and ordered undo helpers | They track writes, not foreign reads or causal dependents |
| [Hosted room replay](../../../crates/ambition_hosted_world/src/room_rollback.rs) | One room can restore and replay while other rooms are hidden | Hiding another room during replay does not undo its earlier observations |
| [world_posts](../../../crates/ambition_platformer2d_runtime/src/world_posts.rs) | Holds speculative posts, records recipient admission, repeats admission at the original replay tick | This is a useful existing pattern, not yet a complete world-state mutation service |
| [world_values](../../../crates/ambition_platformer2d_runtime/src/world_values.rs) | Holds writes from independent rooms until confirmation | At the initial baseline, held rows lacked final reply identity and later refusals were only logged; CW1 corrected this |
| [ActionMailbox / ActionReply](../../../crates/ambition_platformer2d_shared_tangle/src/action_results.rs) | Scoped action identity, pending work and typed result stages | A held world operation must retain this identity through its final decision |

The initial world-value adapter reported terminal **Applied** for
**world_value_held**, although its compare-and-set could later fail at
confirmation. CW1 now preserves the useful confirmation mechanism and reports
nonterminal **Admitted**, followed by the actual decision under the same ticket.

## The three state spaces

| State | Owner | What a room rewind may change |
| --- | --- | --- |
| Local speculative state | The room's rollback authority | Its body state, local predictions and unconfirmed outgoing proposals |
| Committed world state | The typed world/domain authority | Nothing already committed by that authority |
| Admitted inputs to a room | The world-to-room admission road | The room reconsumes the same admitted inputs; it cannot erase their source decisions |

An outgoing proposal is not a second copy of canonical world state. It is
bounded pending work. If a game needs immediate local feedback, the owner can
derive a private presentation preview from committed state plus that room's
proposals.

Input confirmation does not mean the world owner accepted a spend or a
compare-and-set. The first implementation applies the dependent local
mechanical consequence only after that acceptance returns. Otherwise A could
predict a heal, make further decisions, then receive a refused spend after
its input is final. Removing the heal would not repair those decisions.
A committed reservation can authorize immediate local mechanics. Predicting
an unreserved shared operation would require keeping its entire dependent
history provisional; that larger protocol is not selected here.

A replay must not read today's mutable committed world as if it were the
world seen on the original tick. Use recorded revisions, a retained read view,
or explicit admitted deltas, as appropriate to that domain. State queries,
notifications and action receipts must agree about the selected read cut.

Do not build one global history database to enforce this rule. Start with the
world-value and item owners and the existing per-tick admission log.

### One history remains a simpler case

In local play or one bounded GGRS history, all affected authoritative state
and observers can rewind together. A domain can keep same-tick application
inside that history. External IO still follows its existing confirmation rule.

The distinction is the rollback authority, not the number of rooms, whether a
player is human, or whether a request came from Rust, WASM or Rhai.

### Independently rewindable rooms

An operation that leaves one room follows this transition:

| Stage | Required fact |
| --- | --- |
| Propose | Capture the typed intent, issuer occurrence, source history/epoch, tick and operation identity |
| Hold | Keep it private to the source history; source rewind removes or replaces that speculative proposal |
| Confirm source | The host states that the source tick cannot be revised |
| Admit at world owner | Validate current domain preconditions; assign the resulting world revision or a typed refusal |
| Deliver | Record each destination's input cut, result and stable recipient |
| Replay destination | Readmit the same result at that cut without executing the world mutation again |
| Retire | Drop pending proposals and retained input history only when no supported replay or retry can need them |

Identity must survive source retirement and repeated delivery. Reuse the
existing action ticket/occurrence contract where it supplies that meaning.
Add the session or history epoch where a tick or room number can be reused.
Do not make a Bevy Entity, a pointer address, arrival order, or a source-code
name the operation identity.

Within the retained decision horizon, a duplicate with the same identity and
payload returns the prior decision. After that horizon, refuse stale work
without applying it again. Keep the owner's retirement cutoff or equivalent
watermark so dropping a receipt cannot make an old request new.

A conflicting payload under a committed identity, or in a duplicate
submission on the same timeline, is refused. A source rewind can replace an
uncommitted proposal; its corrected payload is not that conflict. The domain
owns ordering among competing operations; identity alone does not define
gameplay priority.

## Resource ownership is part of the solution

Do not route every local action through the world authority. A body's wallet,
mana, health and ordinary body-owned inventory can remain in that body's
rollback scope.

For a genuinely shared consumable pool, choose one of two concrete domain
contracts:

- **Committed spend.** The shared owner accepts the spend and reports the
  result before another history can rely on it.
- **Reserved allocation.** The shared owner allocates a bounded amount to one
  room/body. That room may spend the allocation locally. Transfer, return and
  retirement of the allocation are committed operations.

A reservation is a real custody fact. It has one owner, a stable identity and
a return/cancellation rule. It is not a mutable copy of the whole bag. Do not
add reservations to all items in advance; use them if measured interaction
latency makes the first contract insufficient.

Preserve the item owner's atomic-use meaning. Accepting a shared spend is not
proof that a later heal or launch succeeded: the target may have died,
departed or changed before its admitted input cut. If the action requires
spend and benefit together, transfer a committed reservation first. The local
owner then debits that allocation and applies the benefit in one accepted
local transaction. A refused local action leaves the allocation unused; its
return or custody handoff is itself committed. Speculative local consumption
can rewind without refunding the world's still-valid allocation.

Use consume-on-world-accept instead only for an action whose domain explicitly
defines that outcome. Do not silently change an existing atomic use into
paid-but-refused work, or call reservation acceptance the completed use.

For a grant from A that B can use, B sees it only after the grant commits.
For a quest or gate result, the receiving room sees the committed revision
at its next admitted cut. This makes responsiveness a visible gameplay
choice instead of an accidental cross-history dependency.

If immediate mutual interaction is essential, place those participants in
one causal domain. Keep the current deterministic refusal for unsupported
cross-island live portals. This plan does not add automatic history merging
or cascading rollback.

## Action results and observation

Use the existing stages honestly:

- **Submitted**: the adapter accepted the request envelope.
- **Admitted**, nonterminal: a durable pending operation exists.
- **Applied**: the owning domain performed the specified mutation.
- **Rejected / Canceled / Failed**: a named terminal outcome under the owner's
  existing lifetime contract.
- **Completed**: use only where the action has a later completion meaning.

For a held world-value write, retain its reply identity and report Admitted.
At world admission, report Applied or the actual refusal, including a changed
compare-and-set revision. A warning is useful diagnostics; it is not the
requester's result.

A source object or entry can disappear after it submits an operation. The
operation retains its identity and data; the domain decides whether a living
subject remains a precondition at admission. This differs from abandoning an
unconfirmed source history: a reset or retired history epoch discards its
unconfirmed proposals. Confirmed operations follow the world's decision
contract, not the continued existence of the source's mailbox.

ActionMailbox owns delivery history, not durable world deduplication. The
world/domain owner retains the decision or retirement watermark independently.
Delivery to a retired mailbox cannot cancel a committed mutation or allow a
duplicate to execute again. A traveling recipient is resolved by occurrence
under the admitted scope, not by an old Entity handle.

Notifications wake behavior. The typed committed state and retained outcome
remain the recovery authority. Preserve bounds and refusal semantics when a
mailbox is full; do not silently claim that all recipients observed a change.

## Implementation packets

These packets revise the existing networking and domain work. They are not
a parallel queue or a prerequisite for unrelated local gameplay.

### CW1 — Prove the dependent-reader case and complete held outcomes

Use the existing two-room host fixture. A predicts a shared grant; B attempts
to consume it or act on a flag; A's late input removes the cause. Record
whether B could use the provisional state and which owner allowed it.

In parallel, carry ActionReply or the equivalent stable operation identity in
held world-value work. Preserve a nonterminal result until actual admission.
Exercise two held compare-and-set operations against one revision: one can
apply and the other must receive its real refusal.

The fixture attacks the authority crossing. Do not add a source-text rule
about which functions may mention RoomWrite.

**Exit:** a reader cannot mistake held acceptance for an applied mutation;
the two-room causal case is an explicit failing baseline or a demonstrated
existing refusal, not an assumed result.

**CW1 record (2026-11-21).**

*The dependent-reader case is an explicit failing baseline.* The probe used
the two-room fixture of `a_room_rewinds_alone.rs` (Alice in
`basement_breakables`, Bob in the hub) with an empty bag. Alice's conversation
grants a health cell in a window her room later rewinds. Bob spends it, and
his hp goes from 1 to 2. Alice's room then rewinds with the retractors and
replays without the grant. Results:

| Point | Bag | Bob's hp |
| --- | --- | --- |
| At N | 0 | 1 |
| After Alice's grant | 1 | 1 |
| After Bob's use | 0 | 2 |
| After Alice's replay | 0 | 2 |

The item owner (`OwnedItems`, through `apply_item_uses`) let Bob spend a
grant that a later input removed. The grant's inverse could not take back a
cell that was gone. So Bob kept a heal paid for by a cell that never existed,
as the table above predicts. CW2 replaces this road. The probe was deleted
after this measurement.

*World values cannot be read before they are final.* An island's write is
held, and no reader sees it until its tick is confirmed (the existing
`a_world_count_from_a_rewinding_room_applies_once_when_confirmed`). The
dependent-reader defect is the shared stores that write eagerly: the bag,
flags and quest steps.

*A held write is not reported as applied.* `world_values` now answers a held
write `Admitted`, which is not terminal, and keeps the writer's
`ActionReply` with it. When the tick is confirmed, the world applies the
write and tells the writer, under the same ticket, `Applied` or the real
refusal. A replay of the writer's room repeats that decision at the tick it
was first told, into the mailbox its rewind restored
(`HeldWorldWrites::decided`, kept for the rewind horizon). The island witness
now holds three writes in one window: a count and two compare-and-sets
against revision 0. Each writer hears `admitted` and no outcome while held.
At confirmation the count reports `world_count_added`, the first set reports
`world_value_set`, and the second reports `revision_changed`. The value is the
first set's, at revision 1.

### CW2 — One native shared-item operation uses the committed road

Choose one cell grant/spend path in
[item custody/accounting](item-custody-and-accounting.md). The item owner
validates and applies the operation; the host supplies confirmation. Native
and portable callers enter the same owner.

Keep pending presentation explicit. A dependent heal, launch or other local
mechanical result waits for accepted admission, unless a prior committed
allocation already authorizes it. Rewind replaces only the source proposal.
Another room receives only the committed decision.
If the spend requires reservation, specify the allocation before changing its
local consequence.

For the existing atomic cell-use customer, use a one-item committed
allocation and perform its debit plus heal at the destination's accepted
local cut. Exercise a target that becomes invalid before that cut. It must
not lose a cell for a refused heal; the unused allocation remains owned or
returns through the explicit committed retirement path.

Delete the selected path's shared-world inverse retractor only after no
caller uses the old eager write. Keep retraction for private pending work and
room-owned reversible data where it is still correct.

**Exit:** dependent grant/spend, two competing spends, source retirement,
source replay and destination replay agree with one canonical item decision.
No quantity is minted to repair an already exposed speculative grant.

**CW2 record (2026-11-21).** The cell grant (`<<give_item>>`,
`apply_item_grants`) and the cell use (Health and Mana Cells,
`apply_item_uses`) take the committed road when the body is in a room that
rewinds alone. The owner is `ambition_platformer2d_items::committed_bag`.

- **Proposal.** The applier proposes `Grant` or `Use { body: SimId }` under
  the body's room and tick. A rewind of that room drops the proposals it made
  after its save (retractor `resource.held_bag_operations`). Its replay
  proposes again what it does again.
- **Decision.** On the live tick that confirms a proposal's tick, the bag
  decides it once. Order is by tick, then by room. A grant enters the bag. A
  use takes one cell from the committed bag, or is refused `bag_empty`. The
  bag reads no room's speculative state to decide.
- **Allocation and cut.** An allocated cell supplies its local effect at the
  recorded cut, without another debit on replay. The later pressure
  correction replaces the first slice's `Return` proposal with a reserved
  used/unused disposition that settles only when the cut confirms. The
  completion receipt below records that current contract.
- **One authority.** With one rollback authority (local play, GGRS) both
  appliers keep their same-tick write.
- **Visible latency.** A held use shows the cell in the bag until the bag
  decides it, which is the input confirmation latency of the slowest guest.
  This is the plan's visible responsiveness choice. Pending presentation (a
  dimmed cell) is not built.

Deleted: the grant and use writes into `BagUsesInRooms`, and with them the
retraction tests (`a_rewound_room_puts_back_the_cell_its_replay_does_not_use`,
`a_rewound_room_takes_back_the_grant_its_conversation_gave` and their ignored
controls). Those tests modelled an island rewind without the island policy.
A merchant's deal took the committed road on 2026-12-14 (CW3, below).
`BagUsesInRooms` and its retractor now serve only a world object's
consumption (`inventory::apply`, the inventory leg of breaking a
destructible).

Witness: `a_room_rewinds_alone::the_shared_bag_decides_each_cell_once_its_tick_is_confirmed`.
It runs on a hosted host that rewinds guest rooms, with Alice in the hub and
Bob in the lab:

| Case | What happens | Result |
| --- | --- | --- |
| CW1's dependent case | Alice's grant, then Bob's use, while Alice's input is late; her late input rewinds her room | Bag 0; Bob's hp stays 1; decision `bag_empty`; no mint |
| Competing spends | A confirmed grant (bag 1), then uses by Alice and Bob on one tick | `granted, allocated, bag_empty`; one heal |
| Refused heal | Bob's health is removed before his cut | `allocated, returned`; bag back to 1 |
| Destination replay | Bob's use is decided while his room is predicted; his late input rewinds the room across the cut | Healed again in the replay; one cell spent; no second decision |

No script port uses an item, so the native appliers are the only callers.
The first hosted witness did not exercise source retirement. The November
24 owner tests below cover source and recipient retirement, and case 9 of
the hosted witness (2026-12-05) exercises both in the two-room host.

### CW2 follow-up — preserve authority under pressure

**State: IMPLEMENTED for admission, credits and settlement (2026-11-21);
source and recipient retirement exercised 2026-11-24 (receipt below).**
The retained contract and remaining acceptance follow. The removed defect
was a boolean proposal result that sent refusal into eager grant/use, plus
an eager refund when an anonymous return proposal could not fit. Those
branches crossed authority under pressure. The typed result, source credits
and owned settlement below replace them. A full queue cannot change
rollback authority; do not restore those fallthroughs or shared-world undo.

#### Classify the authority, then admit within it

The item owner selects the execution road from explicit source authority:
one shared rollback history, an independently rewinding history, or refusal
because required authority/address evidence is unavailable. Admission failure
cannot select another road. In particular, a missing room-operation identity,
target occurrence or required tick does not authorize the immediate path.

Use a typed domain outcome that distinguishes immediate application, held
admission and hard refusal, instead of a boolean that means both “not held”
and “safe to apply now.” The existing
[world-value admission](../../../crates/ambition_platformer2d_runtime/src/world_values.rs)
already classifies authority before returning `world_write_queue_full` or
`writer_without_authority`; use that separation without copying its payloads.

For a new grant/use that exceeds admission capacity, the selected policy is
hard refusal with no shared mutation or local mechanical effect. A caller
may submit a later new attempt under its domain policy. Do not silently run
the request eagerly or leave a consumed input looking like applied work.
Menu/participant adapters resolve their subject and report the outcome; the
same item-owner operation must remain usable by native body/object callers.
The single-history path keeps its existing same-tick behavior.

This is a deliberate behavior correction for overflow and missing authority.
A narrative grant or other caller must receive the refusal; it must not
record successful fulfillment merely because it emitted the request. Reuse
the existing domain/action outcome road where it supplies that meaning.

#### Admission capacity belongs to the replay contract

Hard refusal alone is not the complete model. If a replay rechecks today's
shared proposal queue, another room's pending work can change Held to Refused
for the same source inputs. The source can branch on that result. This is an
unrecorded cross-history observation even though refusal changed no bag value.
It is a design consequence of the replay contract, not a newly run failure.

Use a bounded proposal budget owned by the source history for this packet.
A proposal consumes a credit; its recorded decision or acknowledgement cut
returns the credit. These transitions restore with the source history.
Bound aggregate storage when admitting source/history epochs. Do not infer
the replayed credit balance by counting today's globally retained rows, even
if filtered to one room: an earlier proposal may now be committed and gone
while its acknowledgement had not yet arrived at the replayed tick.

The confirmed world owner can still refuse an allocation because its own
settlement capacity is full. It records that decision once and delivers it
at the source/recipient cut; no debit precedes reservation of that state.
This is different from source-side proposal admission. The same distinction
applies to world-value admission when its queue refusal is visible to replayed
behavior. Its existing typed authority classification is useful, but is not
proof that a shared pending-count read is a replay-stable budget.

An alternative is a host-owned admission decision retained as an explicit
external input. That policy may keep a refusal even after the foreign proposal
that occupied capacity is withdrawn. This packet selects source-owned credits
instead; do not introduce that stronger host-service policy implicitly.
Keep the accounting with the existing histories and typed domain operations.
This does not require a general distributed flow-control service.

#### An allocation owns value until its disposition is settled

A committed debit creates an identified item allocation: the originating
operation, exact recipient occurrence, admitted local cut and outstanding
quantity. Reuse stable occurrence identity, not the current `SimId` spelling;
the bag decides what that address may receive. Changing address representation
does not make an allocation follow a migrating body into another history.
Keep the declared destination-cut policy explicit.

Several uses can occur in one room on one tick. Room/tick provenance is not
their operation identity. A return names the allocation it discharges; it is
not an unqualified `Return { item }` that can create value independently.
The item owner retains one canonical debit/disposition record for the replay
and duplicate-delivery horizon, with the existing stale-work cutoff rule.

The allocation's debit is committed; its local use/return choice can still be
provisional until the recipient cut confirms. Replay repeats the local
effect or proposed return from that allocation without another debit. At
committed settlement it is consumed or returned once, never both. Returning
value changes the shared bag only at that settlement boundary.

Record that provisional disposition in the recipient's history at the cut.
It rewinds and recomputes with that history; the world debit does not.
Confirmation settles the recorded disposition. It must not re-evaluate
eligibility against the body's newer state. A body that loses its health or
Mana capability after accepting a cell has not made that earlier use unused.
A terminal disposition cannot reopen on repeated delivery. Recipient replay
still reapplies the authorized local result at its original cut without a
second world debit; a global consumed marker must not skip that local replay.

Unlike a new request, an already issued allocation cannot be discarded when
a return queue is full. Its owner retains the pending return obligation
(or reserves that obligation's capacity when allocating). Pressure must
neither refund the bag eagerly nor lose the cell. Do not infer terminal
consumption merely from having emitted a heal request; retain the current
domain rule for whether that local effect was accepted.

Reserve the bounded state needed to settle an allocation before debiting the
bag. If that capacity is unavailable, refuse the new allocation without a
debit. Outstanding value does not expire with old replay receipts. Only a
settled allocation can retire after its supported replay/duplicate horizon;
keep the stale-work cutoff so an old return cannot become a new grant after
its detailed receipt is gone. This bounds admission without dropping an
existing custody obligation.

This is item custody/accounting, with typed outcomes and a concrete conserved
quantity. It does not install a generic transaction coordinator in the host
or turn health, Mana and all world values into one mutation protocol.

#### Completion witnesses and retirement

- Fill the source's declared proposal capacity (16 credits per room in the
  completion receipt), then request a grant: the extra request is refused without exposing a
  cell. Rewind the source and let
  another room attempt a use; no speculative grant can fund its effect.
- Under the same pressure, request use of a committed cell: hard refusal
  leaves both bag and body unchanged. Missing required identity follows
  refusal, not eager execution.
- Allocate a cell, then replay its recipient cut into an ineligible body
  while ordinary proposal capacity is full. The outstanding allocation
  settles through its reserved return obligation. No eager refund is visible
  to other rooms.
- Replay again across use/refusal and settle the cut: one original debit can
  fund one accepted effect or one committed return. It cannot fund both,
  return twice, or debit twice. Preserve the recorded ordinary CW2 cases.
- Replay the same source inputs and admitted decision cuts after another
  room fills or drains its pending queue. Admission outcomes and source
  credits remain the same. Also cross the original acknowledgement cut after
  the global row has retired: the source gets no early or duplicate credit.

The implemented design avoids competition between new proposals and an
allocation's settlement: foreign pending work does not spend source-owned
credits, and an issued allocation retains its settlement state.

The November 24 owner tests establish source and recipient retirement for
their direct domain road. Extend the hosted witness to a valid proposal
whose source retires before confirmation, and a recipient that retires
before its cut. Keep exact recipient-occurrence work separate from the
already tested replacement room instance. Source retirement
does not itself erase a confirmed obligation; an old recipient address cannot
redirect value to its replacement. Refuse a newly unclassifiable request
without conflating it with an already admitted proposal.
Room retirement must supply a final disposition or explicitly transfer the
obligation and the authority that can settle it. Merely keeping the record
does not supply missing confirmation evidence, and disappearance is not
proof of a confirmed unused cell.

**Standing contract:** authority determines execution; admission only accepts
or refuses within that authority. Allocation conservation holds under
pressure, replay and retirement. Keep the eager-on-refusal fallthroughs and
anonymous return minting deleted. Extend the recorded native witnesses for
the remaining limits below, without reopening their completed cases.

#### Completion receipt (2026-11-21)

[committed_bag](../../../crates/ambition_platformer2d_items/src/committed_bag.rs)
now classifies the authority before admitting. `admit_grant` and
`admit_use` return a typed `BagAdmission`:
- `Immediate`: one rollback authority, so the caller applies it this tick.
- `Held`: a room that rewinds alone.
- `Refused`: one of `no_authority`, `no_identity`, `no_tick` or
  `credits_spent`.

[narrative](../../../crates/ambition_platformer2d_items/src/narrative.rs)
logs a refusal and applies nothing. The eager-on-refusal fallthroughs are
deleted. Neither caller has an outcome road back to its author yet: a refused
narrative grant is a warning, not a reported result.

**Credits.** Each room has `PROPOSAL_CREDITS_PER_ROOM` (16) proposal
credits. A proposal takes one when made and returns it at its decision's
tick. `HeldBagOperations::credits(room, tick)` counts only that room's own
proposals made by the tick and not decided by it. Decisions are retained for
the rewind horizon, so a replayed tick sees the balance it saw live. Another
room's queue cannot change it.

**Identity.** A proposal is identified by its room, tick and order among that
room's proposals on the tick.

**Allocations.** `BagOperation::Return` is gone. A use's allocation reserves
its own settlement row (`MAX_ALLOCATIONS` = 64) before the debit. When no row
is free it is refused with `settlement_full` and nothing is debited. The
body's room records a disposition, used or unused, at the cut. A replay of
the cut recomputes the disposition without another debit. When the cut is
confirmed the recorded disposition settles once: `consumed`, or `returned`
to the bag. Nothing is refunded earlier, and an open allocation never
expires.

The hosted witness
`a_room_rewinds_alone::the_shared_bag_decides_each_cell_once_its_tick_is_confirmed`
keeps its four CW2 cases and adds three:
1. Alice's predicted room spends its 16 credits. The 17th grant is refused,
   neither held nor given, and Bob's room keeps all its credits. Her rewind
   takes the grants back, and Bob's use finds no cell.
2. With Bob's credits spent, his use of a committed cell is refused, with
   the bag and his health unchanged.
3. A Mana Cell is allocated to Bob, who holds no Mana. It stays out of the
   bag while its cut is unconfirmed and his credits are spent. His rewind
   over the cut disposes of it again, and it settles `returned` exactly once.

**Retirement receipt (2026-11-24).** The policy is the one the code had,
now stated and witnessed in `committed_bag::retirement_tests`:
- A proposal whose source room retires before its tick is confirmed is
  still decided at its cut. The retired room can rewind no more, so what it
  proposed is final; the record is kept and nothing is decided before the
  cut (`a_proposal_whose_source_room_retires_is_decided_at_its_cut`).
- A use whose recipient's room retires before the decision gives that body
  nothing, and the cell returns exactly once. The recipient is addressed by
  `SimId` and the proposing room's instance, so a later instance of the same
  room holding a body of the same placement is a different address and the
  old allocation does not reach it. The control keeps the recipient in its
  room and the cell is consumed
  (`a_recipient_whose_room_retires_before_the_cut_gets_nothing_and_the_cell_returns_once`).
- A live-room ordinal is not reused within a session: the session mints
  every live room from one counter (`RoomSet::next_live_room`), which
  saturates rather than wraps, and a new session forgets the held store
  (`committed_bag::forget`).

Not exercised:
- Done 2026-12-05, the recipient is a stable occurrence. A use names the
  body's `ObjectOccurrence`, one lifetime, which `admit_use` allocates
  through `ensure_object_occurrence`. A body with no occurrence is refused
  with `no_identity`. The disposition finds that occurrence in the
  proposing room, so a body rebuilt at the same placement in the same room
  is another recipient: the cell comes back and that body is not healed.
  `a_recipient_whose_room_retires_before_the_cut_gets_nothing_and_the_cell_returns_once`
  now covers this. A travelling body keeps its occurrence, but the room
  check still keeps the allocation in the proposing room's history. Items
  lib 76 passed and the hosted witness passed.
- Done 2026-12-05, retirement in the hosted witness: case 9 has Bob press
  his room's door into Alice's room, then use a cell, while Alice's input
  arrives only up to the tick before the use. A crossing commits at a
  confirmed frame, so his room retires first, with the use still held. The
  use's source and its recipient's room are the same retired room. At the
  cut the use is still decided (`allocated`, the cell leaves the bag), Bob
  is not healed at his new address, and the next tick settles it
  `returned`: one cell back, no open allocation, and nothing settles again.
- Done 2026-12-04, replayed admission: case 8 of the hosted witness stamps
  Bob's cell use as a host intent, the road a menu uses. A late input
  rewinds his room across the use, the replay makes the same proposal
  again, and it is decided once (`allocated`, `consumed`): one cell, Bob
  healed. Control: the same case with an injected message, which a replay
  does not repeat, ends with no decision.

**Crossing a retired decision row (2026-12-04).** A decision row is kept
for `ROOM_REWIND_HORIZON_TICKS` after its decision tick, and `credits`
counts a row only at ticks before that decision tick. Every tick a replay
can reach is within the horizon, so it is later than any retired row's
decision. A retired row therefore changed nothing a replay can meet. The
host's replay and the guest's prediction both use `REWIND_HORIZON` (60),
and a compile-time assertion in `room_rollback.rs` now keeps it within the
shared horizon. `a_retired_decision_changes_no_credit_a_replay_can_meet`
(`committed_bag`) shows that the decision at 12 returns the credit (tick 11
counts it). For every tick reachable after the row retires, the credits
are the same as just before it retired, and all are full.

### CW3 — Route world consequences through their actual owners

The hosted guest needs an explicit authority choice as well as a replay cut.
[HP1](hosted-prediction-contract.md#hp1--separate-speculative-execution-from-world-authority)
finds that forward `PredictsOwnBody` execution has no live confirmation
boundary, so the world-value path can settle on the guest under the valid
offline-host default. Select world-domain commit permission in composition;
a received `HostTick` is neither finality nor domain acceptance. Keep an
unanswered guest request distinct from a host refusal, and import accepted
outcomes at the retained destination cut described here. Do not send a
second derived command when the host already executes the producing input.

Start with world-value queries and the gate readers that consume them.
Record the committed revision or admitted delta at each affected room's
input cut. Rewind a room across that cut while another room advances the
world value again: replay must see the original sequence, not the latest
global value. The state query, notification and final action result must
describe the same admitted revision.

**World-value reads, done 2026-12-06.** A held world write is read from the
tick after it applies (it applies in `GameplayEffects`), by every reader,
live and in a replay, and the world keeps what each applied write replaced
for the rewind horizon (`HeldWorldWrites::replaced`). A read asks for the
value as of its tick (`world_values::value_as_read`): a write applied on
that tick or later reads as the row it replaced. (Applying at the head of
the tick instead put an exclusive system before `PlayerInput` and broke the
GGRS sync test of four death-restore cases; the next-tick rule needs no
schedule change.) The script observation and the two authored conditions
(`world.value_is`, `world.count_at_least`) read through it. Witness:
`a_room_replaying_before_a_world_write_applied_reads_what_it_read_live`
(Bob's held count applies on a live tick, his late input rewinds his room
to before it, and every replayed tick before it reads no count while the
save holds one). The change mailbox and the writer's decision keep their
roads; a write is still decided once.

**Flags, done 2026-12-06.** Where rooms rewind alone (`SimulationIslands`,
now a fact the hosted world keeps from its mode rather than a policy
function, so an ordinary system can read it), a flag write from a room is
held (`lifecycle::HeldSaveWrites`, through `SaveWriteHold`; it held flags
alone as `HeldFlagWrites` until the switches joined) instead
of written and logged for undo. A rewind of the room drops what it held
after its save. At the end of a live tick (`settle_held_room_writes`, after
`ResetProcessing`, never in a replay) the writes whose tick is confirmed
apply in the order written, each with its quest advance, uncaused because
nothing can take it back; each keeps the value it replaced for the rewind
horizon. A room replay presents the save's flags as of each replayed tick
and puts the live values back after (`lifecycle::register_room_replay_view`,
called by the hosted replay loop), so a replay reads what the live tick
read. Under one rollback authority nothing is held. A guest settles its own
save the same way; no flag decision crosses the link yet. Removed:
`FlagWritesInRooms` (rollback row `resource.flag_writes_in_rooms`), its
retractor and the flags' quest causes. Witness:
`a_rewound_room_drops_the_flag_its_replay_does_not_set_before_any_room_reads_it`
(the take is held while nothing is confirmed; the rewind drops it; the flag
and the quest step stay clear once every tick is confirmed). The as-of read
in a replay: `a_room_replaying_before_another_rooms_flag_settled_reads_what_it_read_live`
(2026-12-14). A flag from Bob's room settles while Alice's input lags, and
her late input rewinds the hub across the settlement. Each replayed hub tick
up to the settlement reads the flag clear and each later one reads it set,
as live.

**Quest events, done 2026-12-06.** `QuestAdvanceRequested` carries the live
room and tick of the act it came from (a pickup's `ItemCollected`, a talk's
`NpcTalked`) instead of a cause string. Where rooms rewind alone the effect
bus holds such an event (`effect_bus::HeldQuestEvents`); the same settle
step applies it, uncaused, once its tick is confirmed, after the tick's held
flags. `QuestCausesInRooms`, its rollback row and its retractor are removed.
Witness: `a_rewound_room_drops_the_quest_event_of_the_pickup_its_replay_does_not_take`.

**Switches, done 2026-12-06.** A save switch is written by a press
(`drain_switch_activations`) and by a wave clear, which greens the
encounter's linked switches (`apply_wave_encounter_effects`). Where rooms
rewind alone both are held in the same store as the flags
(`SaveBit::Switch`), settle in the same step, and a replay reads them as of
each tick. Unlike a flag, a switch is read by systems that know their room,
and the writing room must read its own write: the clearing room arms its
encounter on any red link, so a held greening it could not see would
restart the fight it completed, and a second press must toggle the first.
So the writing room reads its own held writes (`HeldSaveWrites::own`,
through `HeldSaveView`): the encounter switch index (each link carries its
switch's room, `encounter_armed_in`), the press drain, the switch sprite
and the gate portal its room commands. Every other room, and every
condition that asks no room (`world.switch_on`), reads the save. In a
replay the room's own settled writes stand
(`HeldSaveWrites::present_as_of`), since it read them when it wrote them
and a confirmed tick is never replayed. The clear's `EncounterCleared` is
held as a room quest event. Removed: `EncounterClearsInRooms`,
`SwitchPressesInRooms`, their rollback rows and retractors. Witness:
`a_rewound_room_drops_the_wave_clear_its_replay_does_not_make` (the clear
is held, the arena reads the wave disarmed, and after the rewind and full
confirmation nothing settled). The press:
`a_switch_press_is_held_and_its_own_room_reads_it` (2026-12-14). A press
in Bob's room while his input is late is held: the save is unchanged, the
lab reads the switch on and the hub reads it off. A second press toggles
the first as the lab reads it, both settle in order, and a press that his
rewind takes back never reaches the save.

**Boss defeats, done 2026-12-07.** A defeat's save row is a held write of
the same store (`SaveBit::BossCleared`), carrying the archetype whose
`BossDefeated` advance it moves: where rooms rewind alone the row and the
advance settle together once the tick is confirmed, the advance caused by
the placement so a later checkpoint restore can still take the step back
(Q56). The boss's room reads its own held row: the defeat edge fires once,
the corpse stays down, a successor that wakes after it wakes, and the
Gnu-ton arena opens. A checkpoint restore that retracts the defeat drops a
row still held (`HeldSaveWrites::drop_value`). `BossDefeatsSinceCheckpoint`
stays: it is the Q56 checkpoint delta, not a rewind log, and its room-rewind
retractor now finds no settled row to put back and keeps only the reward
chest and the mints (`BossDefeatRetracted`), which are the room's and the
item domain's. Witness:
`a_rewound_room_takes_back_the_boss_defeat_its_replay_does_not_make`, now
in island mode. The Hall of Bosses' life switches hold their writes too:
a press in a room that rewinds alone holds `BossCleared` for its target
(off is cleared) and the target's loot flag, the switch and its sprite read
the room's own held row, and an unconfirmed press goes with the rewind.
The cut-rope re-fight drops each placement's still-held row
(`drop_value`) when it puts the boss back, as the checkpoint restore does.

**Merchant deals, done 2026-12-14.** A deal is the item owner's
`InventoryExchange`: items the shared bag gives up and receives, and coins
the body's wallet pays and receives. Under one rollback authority it is made
on its tick, as before. From a room that rewinds alone it is a proposal on
the committed bag (`committed_bag::admit_exchange`,
`BagOperation::Exchange`), decided like a cell use:
- **The proposal** changes neither the wallet nor the bag, and a rewind of
  the room drops it.
- **The decision**, on the live tick that confirms the proposal's tick,
  checks the bag's side against the bag plus the grants of every open
  exchange. It takes the costs, or refuses with the exchange's own code
  (`insufficient_items`, `stack_full`).
- **The disposition** is the body's room's, at that cut. The wallet pays
  and receives, or the allocation is unused when the body is gone or cannot
  pay. A replay of the cut disposes again from the restored wallet. The
  coins are recorded for the checkpoint at the room's write, which a rewind
  takes back and the replay records again.
- **The settlement**: a used exchange's grants enter the bag, and an unused
  one's costs go back. So no room reads a purchase that a rewind could take
  back, and two rooms cannot sell one item.

Removed: the deal's writes into `BagUsesInRooms`, and the deal's own room
dating (`narrative_write`). Witnesses: four `committed_bag` unit tests
(a purchase paid at its cut and received at settlement, two sales of one
item, a purchase the wallet can no longer pay, and the stack room an open
purchase keeps) and case 10 of
`a_room_rewinds_alone::the_shared_bag_decides_each_cell_once_its_tick_is_confirmed`:
on the hosted host, Bob buys a cell while his room is predicted, and his late
input rewinds the room across the cut. The wallet paid 10 once, before and
after the replay, there was one decision, and one cell entered the bag at
settlement. Not moved: a world object's consumption, whose object side and
bag side commit together and answer the consume-contact port at once; it
needs a deferred answer before its bag side can be held. Its one customer,
`switch_lab`'s toll barrier (`consume_self` with `pay_coins`), pays coins
only: the body's wallet, inside its room's snapshot, so it never touches
the shared bag. Move it when a consumption takes or gives items.

Migrate flags and quest transitions, encounter/boss world rewards, occurrence
disposition and the relevant save projections one invariant at a time.
Do not turn these into untyped flag writes. Each owner states its
preconditions, conflict rule, outcome, destination cut and retention horizon.

A single domain operation can coordinate inseparable facts, such as item
custody and its grant. It does not make the generic extension host a
transaction coordinator. Reuse existing accepted-action and construction
boundaries for their own operations.

Remove the selected shared-store undo protocols as their producers move.
The domain census becomes a migration aid and is retired when complete.

**Exit:** no supported independent-room operation exposes a reversible world
cause to an independent reader. Save/checkpoint creation pins committed world
facts; speculative body state is handled by its declared checkpoint policy.

### CW4 — Replace the global confirmation floor only when useful

The current host publishes one conservative confirmation boundary from its
guest-input histories. That can preserve safety while delaying a ready room
behind another guest. Keep it until the semantic crossing works.

Then give the confirmation query the source authority/epoch. A room may commit
when its own history is final. Keep committed-world ordering explicit when
two rooms offer competing operations. Measure actual commit latency and
retained history; do not claim independent progress from a per-room label.

This packet is an optimization of an established contract. It must not
weaken confirmation to make a queue appear faster.

The [ISL-3 refinement](island-rollback-and-compact-peer-input.md#isl-3b--cw4--ask-finality-of-the-history-that-produced-the-request)
defines the required membership meaning: query the history and participant
membership that produced the request, including unresolved prefixes of
seats that have since left. A current-room occupant lookup is insufficient.
Keep aggregate finality for whole-world checkpoints. The preceding scoped
transfer barrier can ship with conservative global finality; it does not
depend on this optimization. Source finality, domain acceptance and delivery
into a recipient's replay history remain separate cuts.

**Done 2026-12-14.** The host publishes each live room's own confirmed
frame (`RoomConfirmations`), derived from the guest seats that drove a body
there at an unconfirmed tick, including seats that have since left. Every
held world operation settles by the frame of the room it was written in
(`RoomWrite::is_confirmed`): the committed bag, held save writes and quest
events, world values and world posts. Between rooms, the committed order
is the order in which their histories settle. A room the host does not
name, a replay, and a stale table fall back to the whole-world boundary.
Checkpoints, direct crossings and lifecycle commits keep it, because each
spans several histories. Measured in the hosted witnesses: a use in Bob's
room is decided two of his own ticks after it is made, while Alice's late
input holds back only her room's grant. Before, the use waited for her
whole gap. See the
[receipt](island-rollback-and-compact-peer-input.md#scoped-finality-done-2026-12-14).

## Integration and deletions

| Existing plan | Revision |
| --- | --- |
| [Island rollback](island-rollback-and-compact-peer-input.md) | Shared-store inversion is bounded migration code, not the final cross-room protocol |
| [Hosted experiment](hosted-world-networking-experiment.md) | Add the dependent-reader witness before broad gameplay parity claims |
| [Addressed behavior](addressed-behavior-inbox.md) | Reuse confirmed source and recorded destination admission for native domain consequences |
| [Extension contracts](extension-domain-contracts.md) | Held acceptance stays nonterminal; source and destination read cuts are explicit |
| [Construction](construction-and-reconstitution.md) | Candidate publication and a cross-history gameplay commit remain distinct protocols |
| [Capability linking](capability-linking-and-prepared-facets.md) | A selected owner supplies its scope and mutation contract; metadata does not make it causally safe |

Expected removals are native shared-store inverse logs and caller-side repair
for the migrated operations, duplicate native/script consequence semantics,
and terminal-success reports for held work. Local rollback logs, existing
domain state and the successful world-post road remain where they serve their
actual semantics.

No compile-time or runtime speedup is claimed here. The benefit is that a new
shared mechanic has one explicit causal contract instead of an expanding list
of stores whose undo handlers must guess what other rooms observed.

