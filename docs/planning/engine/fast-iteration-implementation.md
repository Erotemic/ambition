# Fast iteration: authority and acceptance fixtures

**State:** the road is built. No packet is selected.
**Scope:** the fixtures FI1-FI10 that accept fast content and procedural
iteration, and the rules for a slice. The [extension model](extension-model.md)
owns decisions. [State and execution](extension-state-and-execution.md),
[generation and reload](content-generation-and-reload.md) and
[domain contracts](extension-domain-contracts.md) own the protocols.
[Evidence](extension-iteration-evidence.md) owns the measurements.

Restart is acceptable for world manifests. Do not migrate engine-owned defaults or
reopen finished reload families to improve a count. Code comments use
these labels: I0 cost recorder, I1 pure authoring, I2 loadable data, I3
publication and reload, I4 procedural SDK and ports, I5 extension state, I7 the
loaded road.

## Current authority

- `pack.ron` is the one list of a pack's sources. A development build reads the
  list from disk. A build with `static_content` embeds the same list.
- Each world provider states its files and a reader (`WorldReloadSources`). Shift+F11
  and F12 reload the world of the session that runs. A world that cannot be
  built fails its preparation, and the game keeps running.
- The LDtk entity contract and the test boss catalog are intentional compiled
  inputs. They are not tuning.
- The host executor names no game algorithm and does not depend on the runtime
  composition root.

## Known limits

- No shipped placement names a `brain_profile`, so no test changes a placement and
  the brain-profile catalog in one reload.
- A world provider that states no source is refused by name. The standalone demo
  binaries do not install the developer reload.
- No test takes a module reload in the shipped app's own local session (the
  `LocallyRebasable` arm). The harness cannot construct that ownership.
- Module code uses elapsed time. It must not assume a 1/60 s tick.
- A new move-invoked port must state its own interruption rule. A migration adds
  its adapter witness, a populated replay and a refusal case before it deletes the
  native path.

## Acceptance fixtures

The IDs name specifications, not tests. Reuse the existing harness and `app_it`
modules. Do not add one executable for each row.

| ID | Behaviour to show | Defects that must fail |
| --- | --- | --- |
| FI1 independent content | An external builder makes a move with nested references. A built host plays it and reports its generation. No Bevy or game crate is in the builder's closure | A facade dependency; an old compiled move that stays authoritative; one dropped field |
| FI2 coherent candidate | A shared move invalidates each dependent and reuses the rest. A dangling reference refuses the whole candidate | A missing reverse edge; validation of one row against active data; a silent fallback table |
| FI3 stale work | Only the selected candidate publishes. A refusal changes no epoch or registry. Two Apps do not affect each other | A stale base accepted; one domain published early; a process singleton |
| FI4 repeatable reconstruction | A refusal keeps the scene. A valid edit re-enters the chosen scenario with a new timeline. The durable save is not overwritten | Retirement before validation; a stale playback reference; a cleared unhealthy status |
| FI5 requests and results | Submitted is not applied. A refused request changes no success state. A contact credits its launch | Acknowledgment on enqueue; collapsed occurrences; module-name priority |
| FI6 populated rewind | A graph, actor records, a session record, a counter and a cursor rewind under a real `SyncTestSession`, with an actor created and one removed | An unregistered store; one unhashed field; a guest global; records swapped between actors |
| FI7 retirement and effects | An owner retires with a request pending; cleanup runs without its producer. An empty replay removes earlier speculative effects | Cleanup only in the callback; release on submission; a process-global effect key |
| FI8 arbitrary algorithm and actor symmetry | A new algorithm runs from module code only, for human, AI and other control, and for more than two actors | A branch on player zero; two live writers; an engine dispatch case for the algorithm; omniscient facts in a limited brain |
| FI9 scale and repeated definitions | Dormant records cost nothing in an active step. Two live instances of one room stay distinct in queries, contacts, teardown and saves | The camera as world authority; live data keyed by the room definition; a ledger copy in each snapshot |
| FI10 backend and cost | The same inputs give the same state and requests on each backend. No guest memory survives a call. A module edit makes no host build | A retained guest global; a stale callback; a missing delta base |

Physical isolation is not claimed for unsafe native code. Durable exactly-once
delivery is not claimed because one in-process journal released once.

## Rules for a slice

- Before the edit, record a seam card: writer, readers, installer, preparation
  input, live scope, rollback registration, retirement owner, and the file to
  delete.
- Deliver preparation, installation, live behaviour, restore and cleanup
  together for one customer. A loader with no consumer, a schema with no
  populated rewind and a port with no reducer stay open.
- For a deliberate defect: first show that the good fixture reaches the branch,
  then change only that branch, and see the named assertion fail. A compile
  error is not a witness. Do not ship the mutation.
- Stop and amend the owner page when a port needs a new domain authority, when
  construction can mutate outside its candidate, or when a handoff has no single
  writer.

## Forbidden regressions

- A compiled table as a runtime fallback for a migrated input.
- A second helper implementation or a bridge after an ownership move.
- The old native special handlers, the old conductors, or an AI-fire writer
  after the control gate.
- Two state roads for one mechanic.
- A game-specific opcode in the engine IR.
- `Any`, a function pointer or a second validator in an artifact.
