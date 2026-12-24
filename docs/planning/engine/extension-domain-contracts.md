# Procedural extensions and domain contracts

**Scope:** ports, requests, results and observations of procedural extensions.
The [extension model](extension-model.md) owns the architecture. The
[state contract](extension-state-and-execution.md) owns extension state and the
call. The author's view of results is
[action results](../../sdk/action-results.md). This page replaces no Bevy
schedule and no combat arbitration.

## Place the behaviour before adding an interface

| Need | Correct owner | Incorrect shortcut |
| --- | --- | --- |
| Compose a known move, encounter or interaction | Authored domain values | A script for data that the domain already expresses |
| Compute a graph, strategy, predicate or boss algorithm | A procedural module and its state | A core opcode for that named mechanic |
| Apply a hit, move a body, transfer an item, take custody | The domain's admission and reducer | A setter for health, velocity, inventory or relation fields |
| Add a geometry, movement or rendering service | An engine plugin | A private copy of the service in each module |
| Observe what an NPC knows | A perception projection that its authority selects | An unrestricted world snapshot for each brain |
| Inspect state for tools or a game rule | An explicit read-only projection | One projection that treats every caller as omniscient |

## Port dependencies

The portable core supplies wire values, handles, context and diagnostics. A
domain owns its pure port values in a light crate that names only the SDK. The
owner's adapter installs the port, and the composition installs the adapters
(`extension_composition::install_ports`). There is no `AllEngineRequests` enum,
no `get_component(name)` and no SDK feature that imports the facade. Extract a
leaf crate only when a real module needs the values without the runtime.

## The contract card

A port installs its descriptor, implementation, version, phase, scope and
failure policy together. The card is in the doc comment of the port's value
type. It answers each row:

| Field | Required answer |
| --- | --- |
| Semantic operation | A domain action or fact, not a private field |
| Owning implementation | The symbol that validates, reduces and publishes |
| Scope and grant | Who may call, for which subject |
| Time | Phase, input cut, earliest consume point, when the result is available |
| Read model | Fields, units, frame, knowledge scope, absence |
| Ordering | Selection rule and tie-break, and the owner that defines it |
| Bounds | Limits, overflow, pagination |
| Lifetime | Cancellation, owner retirement, handle invalidation |
| Replay | What restores and what is derived |
| Evidence | A behaviour test, and a faulty implementation that makes it fail |

Do not offer a port whose card has an unanswered row. A missing port is
unavailable; it is not a no-op. The generated list of script ports is
[script ports](../../sdk/script-ports.md).

Read the actual consumer before you fix a port's phase. Do not infer order from
message names. `Observation` in the SDK describes delivery. It does not mean
that an NPC saw the value. Limited-knowledge observation is owned by
[OBS3](agentic-character-runtime.md#obs3--resolve-observation-demand-across-controller-providers).

### Complete native operations (SA3)

An operation keeps its mechanical invariants behind its native owner. A caller
must not assemble inventory, custody, identity, combat state, room membership
and presentation by hand. A shared helper that leaves those duties to each
caller is not completion. Input, AI, direction and scripts use the same native
execution when the meaning is the same. No universal command bus is selected.

- **An operation that finishes later answers at its real outcome.** Publish it
  with `publish_deferred_command` and declare its outcomes. Its ticket is
  `Queued` until the owner settles it. A caller must not poll a condition and
  guess at a failure.
- **A cancellation goes only to the operation that admitted the ticket.**
  `DeferredCancel::Owner` names that owner. The owner settles everything before
  it answers: a cancelled draw returns its quantity first. An owner that does
  not hold the work refuses. "Nobody claims it" is not a success.
- `DeferredCancel::PendingTicket` is only for a queued request that holds
  nothing.
- The refusals stay distinct: already answered, the irreversible part happened,
  the work continues by itself, and lost work.
- **A caller that stops waiting does not cancel.** A cutscene `Attempt` states
  which one it wants with `if_late`.
- The hand has one owner, `ambition_held_items`. `draw_into_hand` makes the
  object with its identity, session, room, custody and repertoire together, or
  changes nothing. `HandLetGo::let_go` is the only let-go. The gesture code only
  times and aims.

## Link body techniques to installed execution

A valid module and a valid character row can name different actions. Each
required technique binding of a character, an equipment row or a ruleset must
have an installed route:

- a module route is the admitted `technique_use` selector in the technique
  phase;
- a native route is declared by the plugin whose systems read the edge
  (`declare_native_technique_route`).

`technique_link` checks the relation at startup, when a module is staged and
when content is admitted. A pair is linked against the code that it publishes
with. A candidate that removes a served route is refused, and the message names
the source, the slot and the technique. An unserved binding at startup refuses
the start. An unused module entry is not an error. Dispatch reads the same
relation (`PreparedDispatch`). Permission, cost and cooldown are checked live at
consumption.

Do not add a separate list of allowed names. Do not require a script selector or
exactly one system for a native technique.

## Read cut, staged writes and domain outcomes

```text
read cut + own state -> invoke -> validate writes and requests
    -> commit own records, enqueue requests -> settle native costs
    -> the domain applies or refuses -> publish the result
    -> the next eligible call consumes the result
```

- **Submitted** means that the output passed the adapter. **Admitted** is a
  nonterminal stage for work that is held across a confirmation. **Applied**
  means that the domain did it. A script changes success state only on the
  result.
- An invocation key has the generation, scope, tick, phase, entry and
  occurrence, with an explicit sequence. Do not derive a key from thread order,
  ECS order or wall time. A key is identity; it is not combat priority.
- A replay of an occurrence replaces its speculative output. It does not add a
  second copy.
- Request order is submission order within one port, and adapter installation
  order across ports. A script's sequence across different ports is not a global
  order.
- An independently replayed room consumes the world revision that was recorded
  for its tick ([causal world commit](../../systems/hosted-multiplayer.md#consequences-that-leave-a-room)).
- If the consume barrier of this tick has passed, enqueue for the next declared
  point or refuse with a timing result. Do not add a frame of latency silently.
- A quota states truncation, continuation or refusal. A stale page cursor is
  refused.

### Declare outcomes beside the native operation

An owner declares the outcomes that it publishes with `declare_action_domain`:
code, stage, terminal flag, subject roles and meaning. The same values build the
result and the description that an author reads (`describe_action_domains`,
`extension_inspect`). Each publication is checked against the declaration. Add
no global enum of results and no second registry.

Two domains are open on purpose. `objects.call` ends with the code of its
callee. `authored.command` ends with the code of the verb's plugin.

### Validate each cost before reduction

The cost owner checks each original mana term and each cooldown before it adds
or changes anything. A negative, non-finite or NaN term refuses the whole
invocation. A sum can hide a bad term: `[20, -20]` is not a free action. A zero
price spends nothing. A negative spend is not a refund. This is a native rule,
because backends convert numbers differently.

A cost refusal removes the queued effects of that invocation and reports
`invocation_cost_refused`. The handler's committed records stay committed, so a
callback can clear its waiting flag. A mechanic that must charge only for a
successful launch needs one owner that validates the cost and the launch
together. Do not build a transaction coordinator in the extension host.

### Common shapes

- **Spawn, then attach.** Record a pending request. Attach live state only after
  the constructor's result names the body. A reserved ID does not prove that an
  entity exists.
- **A late contact.** Keep the launch occurrence. Never credit the attack that
  plays now.

## Grants

A grant enforces architectural scope. A controller receives requests only for
its subject, and possession changes the grant through the control owner. A grant
is not a sandbox for native code and does not authenticate a downloaded module.

## End of life

Death, interruption, possession change, room unload, session retirement and
replacement can end an owner. The domain defines which submitted work survives.
Cleanup runs even if the producer never runs again. A claim on music, camera or
presentation is released by owner identity; clearing a whole tier removes other
valid owners. Inboxes, retries, latches and continuations that cross a tick are
registered state.

## Open work

1. Operations whose callers still poll a condition can move to a deferred
   result when a customer asks. No operation is selected.
2. Limited-knowledge observation demand (OBS3, linked above).

## Acceptance

A port is complete when a real consumer reaches its owner, its absence refuses,
its result controls later behaviour and a replay keeps both the state and the
outcome. Use FI5 to FI8 in the
[acceptance fixtures](fast-iteration-implementation.md#acceptance-fixtures).
Keep one source route for each operation, and remove the migrated direct writer
in the same change.
