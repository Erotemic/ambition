# Room replay ownership

A hosted room replay runs the simulation for one live room instance. It must
keep every other room at the live host boundary. The hosted rollback owner uses
`with_room_replay` from the shared lifecycle module. It hides the other rooms'
entities and restores the host input tables after replay. A caller that drives
a full App update pairs `begin_room_replay` with `end_room_replay`.

| State | Owner and replay rule |
| --- | --- |
| Room entities and components | `RoomSnapshotRows` saves and restores the selected room. Stable identities connect restored entities to their references. |
| Room-owned resources | Writers use `RoomReplay::allows(owner)` or an equivalent domain set condition. A hidden owner is suspended, not absent. Ownership reads can include `Disabled` entities. |
| Writes to shared world stores | The store records the room and tick, and registers its retractor with `RoomWriteRetractors`. Only the replayed room's speculative writes are retracted. |
| Resources with a value for each room | `register_room_store` saves the resource with the room's entities and restores the value of the replayed room only. `AttemptScoped` stores and journeys use it. |
| Shared values that a room moves forward | The store records each room's change with its tick. The clock goes back to the save, the replayed room makes its own change again, and `register_room_replay_view` applies the changes of the other rooms on their ticks (`ClockJumpsInRooms`). |
| Simulation messages | Tick-local work uses the ordinary Bevy channel with `ReplayMessageReader`. Replay gets a private buffer and reader cursor. The live buffer, message ids, and live reader cursors stay at the host boundary. |
| Work across ticks | Keep authoritative work in room state or a stamped host/narrative input ledger. A transient simulation message is not a rollback record. |
| Narrative input ledgers | Release work only while the owning conversation's room runs. Presentation produces new inputs on the normal host frame. |
| World-owned operations | Run on the normal host tick. Room entry discovery and world cutscene conditions do not run against a partially hidden world. |
| Guest input and saved history | A replay changes only the selected rooms' saved ticks. Hidden rooms keep their history and input prediction. Remove inactive-room history on the normal host tick. |

A channel declaration sets both the session-activation clear and the room
replay boundary. A whole-session rollback can still clear all declared
channels. Room replay isolates the channels in registration order and restores
them in reverse order. The scoped API restores live streams when replay
unwinds. Simulation recovery remains with the caller.

The independent `ambition_replay_messages` crate uses only Bevy ECS. An absent
channel needs no setup. The host switches streams outside the schedules that
read, write, or update them. A system that reads the same channel in live and
replay schedules must use `ReplayMessageReader` so its two cursors stay separate.
A plain `MessageReader` of a declared channel does not see the messages that a
replay writes.
[`test_replayed_channels_have_replay_readers.py`](../../scripts/tests/test_replayed_channels_have_replay_readers.py)
refuses a new one.

## A message that a rewind clears

A channel registered with `clear_message_on_rollback` is not in a snapshot. Read
its message in the tick that wrote it, or never. If the writer runs after the
reader, the first run reads the message one tick late and a replay never reads
it.

`InTickWindow` keeps this rule. A reader inside the tick drops a message from an
earlier tick, in a live run, a rewind and a private replay. It counts and logs a
message that a reader missed. `AMBITION_STRICT_IN_TICK=1` panics on it, and
`AMBITION_STRICT_IN_TICK=report` names the reader and the phase of the writer.
Correct the order of the two systems. Do not register the message as state.

## Conversations and cutscenes

Conversation and cutscene simulation work use the active authority's room.
Cutscene requests for other rooms stay queued. Their runtime, wait answer,
control holds, narrative ledger, and room-change log stay outside the replay.
Each seat can have its own conversation. Each live room can have one cutscene,
or one cutscene of the whole world plays alone. Name the body, the seat or the
room when you read one.

The production acceptance tests are in
[`a_guests_room_rewinds_on_the_host.rs`](../../game/ambition_app/tests/a_guests_room_rewinds_on_the_host.rs).
They compare two guest rooms with late inputs against on-time input, preserve a
pending heal through successive rewinds, and compare another room's active or
queued cutscene and conversation against a normal run. The message primitive
also checks two readers at different live positions.
