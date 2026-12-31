# Fast iteration packets and acceptance fixtures

**Scope:** the open packets of fast content and procedural iteration, and the
fixtures FI1-FI10 that accept them. The [extension model](extension-model.md)
owns decisions. [State and execution](extension-state-and-execution.md),
[generation and reload](content-generation-and-reload.md) and
[domain contracts](extension-domain-contracts.md) own the protocols.
[Evidence](extension-iteration-evidence.md) owns M0-M3. The
[work queues](../queues/README.md) select work.

Restart is acceptable for world manifests under the current rule. Do not migrate
engine-owned defaults or reopen finished reload families to improve a count.

## Packet state

| Packet | Subject | State |
| --- | --- | --- |
| I0 | Iteration cost recorder | Built for pack data (`scripts/measure/iteration_record.py`); `compile_cost.py` owns loops that compile |
| I1 | Pure authoring without the facade | Done (`fixtures/content_builder`) |
| I2 | Loadable data | Done for the Ambition pack and the demo packs |
| I3 | Coordinated publication and local reload | Built for the participating families; open items below |
| I4 | Procedural SDK and ports | Built; the installed list is in [script ports](../../sdk/script-ports.md) |
| I5 | Extension state under rollback | Body and session records and their durable saves are built; checkpoint is open |
| I6 | Executable backends | Decided ([M1](extension-iteration-evidence.md#m1---executable-backend-decision)) |
| I7 | Loaded procedural path | Built (scripts and WASM reload in the shipped composition); two gaps below |
| I8 | Snapshot and runtime cost | Not started; needs M2 |
| I9 | Independent consumers and packaging | Not started as a whole |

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

## Open work

### I3 - coordinated generation publication and local reload

1. Exercise a room placement and the brain-profile catalog that change in one
   reload. No shipped placement names a `brain_profile`, so this needs a
   fixture.
2. Verify the effect of the frozen boss catalog's animation keys on boxes that
   come from drawn frames, on a machine that has the boss art.
3. Restated demo schemas inside a live session
   ([owner](content-generation-and-reload.md#open-work)).
4. I3c: pin and replay a scenario across a reload, explain the changed sections,
   show the activation status, and cancel by generation.
5. A world provider that states no source is refused by name. The standalone
   demo binaries do not install the developer reload.

### I4 - small procedural SDK and one native semantic reference

1. Sanic's ball dash and any other native move-invoked technique need a list of
   the ports that they use before a migration. Read the source first; most
   earlier candidates are done.
2. Module code uses elapsed time. It must not assume a 1/60 s tick
   ([tick-rate compatibility](simulation-tick-rate-compatibility.md)).

A migration adds its adapter witness, a populated replay and a refusal case
before it deletes the native path. Add only the ports that a fixture needs. The
native reference then stays only as a test oracle.

### I5 - generic extension state

A checkpoint save road and references to unloaded entities
([owner](extension-state-and-execution.md#open-work)). Measure record visits and
copied bytes with M2.

### I7 - the loaded procedural path

1. No test takes a module reload in the shipped app's own local session (the
   `LocallyRebasable` arm). The harness cannot construct that ownership.
2. Diagnostics with a source map in the agent tool road.
3. A new move-invoked port must state its own interruption rule.

### I8 - runtime and snapshot costs

Find the dominant cost first: projection, crossings, reset, copy, hash,
retention or restore. Change one cause. Compare each optimized restore and hash
with a full logical snapshot. Keep the change only with evidence. Do not add a
second rollback scheduler.

### I9 - independent consumers, scale and packaging

1. A consumer with its own manifest and lock file authors data, builds a module
   and installs a raw Bevy plugin.
2. It drives a two-body exchange, a stateful encounter, a graph algorithm and a
   record that crosses a room and a save, with more than two participants.
3. An active scene runs beside many dormant records.
4. Packages for read-only targets need no undeclared source file.
5. Two peers with different content, code, schema, protocol or numeric profile
   refuse before play.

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
