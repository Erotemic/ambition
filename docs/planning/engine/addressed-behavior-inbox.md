# Addressed behavior delivery

**State:** the delivery pass, subscriptions, signals and world posts are in
source. The [open work](#open-work) is small and nobody has selected it.
**Source owners:** the
[inbox](../../../crates/ambition_platformer2d_runtime/src/behavior_inbox.rs),
[events](../../../crates/ambition_platformer2d_runtime/src/behavior_events.rs),
[world posts](../../../crates/ambition_platformer2d_runtime/src/world_posts.rs)
and [host dispatch](../../../crates/ambition_extension_host/src/exec.rs).

## Decision

Action results, object calls, native facts and authored signals share one
addressed delivery pass. Keep typed payloads and domain journals. Do not add a
third dispatcher, and do not copy payloads into a second persistent queue.

The inbox collects work from each native owner, resolves the physical subject
once, applies its room pace, orders the eligible deliveries and shares one
budget for each receiver. The host runs them in its declared handler order. Only
a successful host commit acknowledges a delivery. The native journals are the
rollback state. A sequence number belongs to its typed lane.

## Keep the meanings distinct

| Payload | Authority and completion |
| --- | --- |
| Native fact | A domain reports what occurred. A handler cannot refuse or undo it. |
| Object call | A sender asks a behavior for work. Admission can refuse. An acknowledgement does not complete the call. |
| Action result | A domain reports submission, admission, application or completion. An acknowledgement does not apply the action again. |
| Authored signal | A script asks a native owner to admit a typed, bounded message. It cannot claim to be a native fact. |

`ActionMailbox` owns ticket identity, deduplication and cancellation.
`BehaviorInstance` owns call admission, caller lifetime, active wait time and
completion.

## Read cuts and budgets

Each source declares its first eligible read cut. A call or an outcome waits for
a later `actor_think` cut. A decision that must affect the current physics or
combat phase uses a synchronous native hook.

One pass runs in one phase, so it needs no persistent counter. Before you add a
second delivery phase, keep the spent tick and count in the receiver's rollback
state. One `max_per_tick` covers all lanes and phases.

## Prepared routing and active delivery work

The admitted module set prepares its entries, their triggers and their read
suppliers once. The pending queue keeps path names, and the current admission
resolves them, so a reload cannot select a different entry through an old index.

- The order is entry-major, then queue order. Do not batch mutable observations
  across ordered commits.
- Each lane visits only receivers with work: a pending row, an open call, a
  caller watch, or a source check. An acknowledged call stays in the set until
  it completes, expires or loses its caller.
- The set holds addresses, not payloads. Both snapshot restore paths rebuild it
  from the journals.
- A batch shares one occurrence view, captured after the structural flush of its
  cut. A signal from a script takes a view for each request, because it can add
  the emitter's occurrence.
- A frozen room keeps its work and spends no active wait time.
- No worker-ready flag decides if a delivery runs. The cost rules are in
  [execution cost](../../concepts/execution-cost.md).

## Subscriptions

A subscription selects a named behavior method. Preparation checks that the
method's entry has the trigger type, phase and selector of the source. The set is
fixed for the life of the instance. A mailbox is a bounded notification, not a
history: a full one refuses and counts the row, and the domain's own state is the
recovery authority. Snapshot reconstruction and component removal are not birth
or retirement facts.

### Preserve each retirement subscription

Recognize one source's retirement once for each receiver, and attempt every
selected key before you mark that source heard. One key must not suppress
another. Each pass attempts the rows in the route order.

### Authored signals

The runtime names the sender from the emitting subject, so a topic cannot spell a
native fact. A subscriber in another rollback island, a full mailbox or
over-bound data refuses the whole signal before any mailbox changes.

## Committed world boundary between islands

Direct calls, results and notifications are local to one rollback authority. A
foreign call refuses before it changes its target. A consequence for another
island goes through a native world domain that admits confirmed, identified
transactions. It is not a remote method call. The
[causal world commit](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room) owns shared stores and world
values.

`post_world_signal` is the first such road. The sending room keeps the post until
its tick is confirmed. A rewind drops the posts made after the save, and the
replay makes them again. The post finds its recipients where they are at
admission, so a recipient can travel and the source can be gone.

### Finish the world-post admission result

- A held post reports a nonterminal `Admitted`. The terminal result comes from
  the admission at confirmation, under the same ticket.
- The whole fanout is admitted or refused. The check counts the combined demand
  on each mailbox, because two subscriptions can share one. Local signals use
  the same check.
- The decision is recorded by tick. A replay retells it and does not admit
  again.
- The limit is a credit for each sending room, so another room's posts cannot
  change a replay's admission.
- A sender that is gone at the decision is not revived, and the post is still
  delivered.

A mailbox admission does not say that a handler completed or that a later
gameplay action applied.

## Local construction references

Nodes in one factory batch use symbolic local references. Resolve them inside
the native construction plan, before any occurrence is published. An unresolved
symbol refuses the whole batch and spends no identity. Do not create the objects
first and connect them in a later callback.

## Open work

- Committed retirement notification across islands. The local path proves
  nothing about a foreign receiver.
- An audit of the deferred native action publishers: who owns the work, and what
  happens when the recipient travels.
- A row that waits for a handler binding stays in the pending set each tick. Wake
  it on a binding change if a trace shows a cost.

## Acceptance

A new source or road shows the acceptance and the refusal, equal results in a
replay, two live rooms, a hot reload, and a full mailbox. Assert on the native
state change, not only on the delivery. The playable example is the
[toll mechanism](../../sdk/reactive-mechanisms.md).

## Forbidden regressions

- No copied payload queue, universal event bus or remote procedure call.
- No all-mailbox scan for each new fact port.
- No quest flag as the encoding of each cross-island operation.
- No receipt that needs its source to be alive.
