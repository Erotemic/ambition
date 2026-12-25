# Simulation authority and determinism

**State:** OPEN. The rules below are current and workspace policies cite this
page. The open work is S5 to S7 and a duel check on two hosts.

[ADR 0023](../../adr/0023-same-build-determinism.md) gives the same-build
guarantee. [Peer rollback](../../systems/peer-rollback.md) and
[hosted multiplayer](../../systems/hosted-multiplayer.md) use these rules.
[Room replay](../../systems/room-replay.md) covers one room.

## The rule

Explicit state and named composition rules determine a simulation result. These
must not determine it:

- the order of an ECS query;
- a `Local<T>` or a process global that survives a rewind;
- a count of what this process did before;
- a component that is registered for rollback on an entity that is not;
- editor or player settings that a replay reads directly;
- two mutable copies of one fact;
- the order of the scheduler, when no edge states it.

## Separate guarantees

"Rollback-safe" is not one property. Ask each question:

| Question | Owner |
| --- | --- |
| Is the value saved and restored? | The domain that declares the type |
| Is the entity in the rewound population? | Enrollment, which saves no value |
| Does the identity survive reconstruction and peers? | `SimId` with the live room |
| Do peers compare the value? | The checksum projection |
| Is a derived value rebuilt before a reader needs it? | Its writer |

- The gameplay domain declares its rollback rows. The runtime does not list
  concrete types. `check_absence_contracts.py` holds this.
- A component that a query filter reads is authoritative by its presence, even
  if its value is derived. `Dormant` is one.
  `check_presence_filtered_state_is_rollback_registered.py` finds missing rows.
- If several entities can win, state the rule at the owner and use a stable key.
- A setting that changes mechanics goes through a proposal and an admission.
- A projection goes one way. If a system changes a field of a projection, move
  the authority.
- A schema or wire name does not change because a file moved.
- A clock and its reader use the same units, dilation included.

## Open work

### S5 — phase and ownership decomposition

Split a large system only when the split makes a real owner or phase: separate
authorities, an order that correctness needs, or a decision mixed with a write.
A `SystemParam` that packs unrelated resources is not a split. Empty Bevy sets
give no order; `check_set_pins_have_engine_members.py` finds them. The simulation
schedule uses one thread by measurement, not by requirement.

### S6 — move session state to the session

One live `SessionRoot` owns a session (Q132). Some state with a session lifetime
is still an App resource with a reset. For each value, name its lifetime, ask
whether it must exist before the root, keep its rollback meaning, and then choose
the root, a keyed owner or a real App resource. Remove the reset only when the new
owner makes it unnecessary. Do not move state to reduce a count.

### S7 — rows that peers do not compare

`python3 scripts/measure/measure_unchecksummed_rollback_rows.py` lists the rows
with no value projection. The rows with the most risk are floats that a query
reads each tick (`sharp_rows`). A drift there shows in no checksum.

- A row is a risk only if something changes it after the spawn. Read the
  writers, and count a replacement by insertion too (`RollbackRestoreAudit`).
- Two arms compare the rows that change:
  `two_local_histories_agree_about_the_sharp_unchecksummed_rows` and
  `two_peers_agree_in_the_rooms_that_carry_the_float_rows`. They agree.
- A window where the value does not change proves nothing. Each arm needs a
  floor on the number of different values.
- A presence probe counts carriers. Use `strengthen_with` to compare values.

Open: `body.death_beat` and `feature.breakable` are in the script's list and are
not classified (2026-12-23).

### Host-to-host duel

An old run showed a duel that agreed on two hosts for hundreds of ticks and then
diverged. It is not known whether current code does this. Run it again on two
hosts and save the first different state by stable identity. If it does not
reproduce, delete this item.

## Extension state

A script or module uses the same rules. Its heap, statics, random cursor and
coroutines cannot hold future state outside the declared contract. See
[extension state](extension-state-and-execution.md).

## Prove it at the correct level

| Property | Proof |
| --- | --- |
| Deterministic simulation | A real `GgrsSchedule` or a sync-test session |
| An entity made at run time | A scenario that makes it before the rewind |
| Isolation of sessions | A shell that ends one session and starts another |
| Peer identity | Two Apps with different local histories |
| A saved fact | A fresh process |

A test that installs the system under test by hand does not prove the shipped
composition. A static census gives a minimum, not a zero.

A save or another hashed value that is written outside the rewinding schedule is a
defect if its value differs on a compared frame. Assert that the value changes,
and then assert that it agrees.

## Non-goals

- Another snapshot engine, or `bevy_ggrs` in each domain crate.
- An order edge between every pair of systems.
- Parallel scheduling with no measurement.
