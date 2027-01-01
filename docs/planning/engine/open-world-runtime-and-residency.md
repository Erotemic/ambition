# Open-world runtime and residency: open work

**State:** OPEN / CONDITIONAL. Several live rooms, crossings, dormant records
and split views are built. [Live rooms](../../systems/live-rooms.md) states the
contract. Each row below waits for its customer. The
[work queues](../queues/README.md) select work.

## Goal

A persistent world is larger than its live simulation. An actor, an item or a
quest does not stop because a camera moved. A one-room game uses the same code.

## Open work

| Work | Start when | Done when |
| --- | --- | --- |
| **Two live instances of one room.** `DefinitionAlreadyLive` refuses this today. `FeatureViewIndex` and the durable rows use an authored id with no instance. | A product needs instanced rooms | Views, bodies and saved places of the two instances stay separate |
| **One-room readers.** `SoleLiveRoom` marks them. | A two-room customer meets one | The reader names the room of its subject |
| **Mounts through a dormant room.** A ride, or a hand that stays full, cannot be rebuilt, so the crossing is refused or the item is put down. | The story sends a rider or a holder there | The room builds the same group once |

The day clock is already in the save (`time.day_clock`). Budgets for claims, a readout for
each participant and wounds that stay have no customer.

## Activity policy and deterministic inputs

The required set of rooms comes from gameplay: driven bodies, open contacts,
active encounters and declared cross-room mechanisms. It never comes from a
camera, a quality setting, memory pressure or the order of file loads.

The background policy is suspension. A mechanism that needs time states one rule:
a scheduled event, a reconstruction from elapsed time, or full simulation. Do not
invent approximate combat or production for a room that nobody sees.

## Forbidden regressions

- No `Single` fast path and no fallback to "the live room" for a reader with a
  subject.
- No live identity from `SimId` alone or from a room id.
- No live room ordinal in a save.
- No camera, view or device that selects the simulated rooms.
- No universal partition tree and no `WorldContext` that owns every fact.
- No unconditional deadline write each tick. Transfer the live time once, when
  the room retires.
