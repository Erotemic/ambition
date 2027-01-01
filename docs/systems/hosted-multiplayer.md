---
status: current
last_verified: 2026-12-23
---

# Hosted multiplayer

One player's game hosts the persistent world. Guests join it. The host is the
only authority. A guest sends input and receives the bodies of its own room.
On the host, each live room can rewind alone. A guest can predict its own body.

[ADR 0036](../adr/0036-synchronization-is-an-optional-game-capability.md)
selects this mode for Ambition and GGRS for Smash.
[ADR 0037](../adr/0037-causally-isolated-simulation-islands.md) explains why a
room is the rollback unit. [Peer rollback](peer-rollback.md) describes the GGRS
mode. Open work is in the
[hosted prediction plan](../planning/engine/hosted-prediction-contract.md).

The code is in `crates/ambition_hosted_world`. The app feature `hosted_world`
installs it and is off by default. `hosted_launch.rs` in `ambition_app` owns the
command line. `scripts/checks/check_hosted_world_link.py` runs a host and a
guest as two processes.

## What crosses the link

| Direction | Value | Rule |
| --- | --- | --- |
| Host to guest | Body, life, plan and pace rows; spawn rows; row recipes | Rows are observations. They do not give the guest authority. |
| Host to guest | `BodyContinuation` for a body that a guest drives | The complete canonical state that the next steps of the body read |
| Host to guest | `SeatAdmission`, `SeatPossessionRow` | The host decides which body a seat drives. |
| Host to guest | `TablesRow` (`ambition_tables`) | The [card tables](card-tables.md) of the guest's room, as far as they are final |
| Host to guest | `WorldWriteDecided` | The host's answer to a world write that a guest's script also asked for |
| Guest to host | `GuestInput` with a tick stamp; `GuestRoom` | The input goes through the same seam as a local device. |

- A body has the same `SimId` on both sides. Replication joins the host's copy
  to the body that the guest built.
- A guest receives the bodies of its own room only. The host moves the view of
  the guest after the guest reports that it holds the new room.
- A body with no character form crosses as its canonical rows (`RowRecipe`).
  A reference crosses as a `SimId`, never as an `Entity`.
- `ambition_sim_view` is a local read model. It is not a wire format.
- A guest that disconnects leaves through the same stamped leave as a local
  seat.

## A room rewinds alone

The host runs each guest seat with the input for that tick, or with its last
held controls. It saves each room that only guests hold before the tick. A late
input that differs sends that room back to its save. The host hides the other
rooms, takes back the shared records that the room wrote, and replays to now.
[Room replay](room-replay.md) gives the rules for state in a replay.

A room history keeps only the ticks that it can reproduce:

- A crossing cuts the history of the room that a body left. A replay from
  before the cut would bring the body back.
- The destination keeps its history. The host saves the arriving group as an
  import, and a replay puts the group back on its arrival tick.
- `DirectCrossingCuts` carries this for a crossing with no lifecycle
  operation, such as an errand.
- A state that spans rooms can refuse a replay by name
  (`register_room_replay_refusal`). A match does this. The late input then acts
  on the next tick.

## Consequences that leave a room

**A room can predict its own consequences. Another room can act on them only
after they are final.** An undo restores a value. It does not restore the
decisions that another room made from that value.

1. The room proposes. The proposal is private, and a rewind removes it.
2. The tick becomes final. `RoomConfirmations` gives the confirmed frame of each
   room, including seats that left it. A room that is not in the table uses the
   whole-world `ConfirmedFrameBoundary`.
3. The world owner accepts or refuses the proposal once, on a live tick.
4. The result enters each room at a recorded tick. A replay reads the same
   result on the same tick.

| Consequence | Owner |
| --- | --- |
| Save flags, switches, boss defeats | `HeldSaveWrites` |
| Quest events | `HeldQuestEvents` |
| Script world values | `HeldWorldWrites` |
| Shared bag grants, uses and merchant deals | `committed_bag` |

- The room that wrote a held value reads it at once. Other rooms read the save.
- A replay reads a shared store as it was on the replayed tick
  (`register_room_replay_view`).
- State on a body, such as its wallet and health, stays in the rollback scope
  of its room. Do not send it through the world owner.
- Under one rollback authority (offline or GGRS) nothing is held.
- Authority selects the road. A refusal never changes to an immediate write.
- Checkpoints, lifecycle commits and direct crossings use the whole-world
  boundary, because each spans several histories.

### Add a global resource writer

A system in the simulation schedule that writes a global `Resource` must do one
of these: ask `RoomReplay::allows` for the owner's room, stamp the write with
`RoomWrite` and register a retractor, or hold the write as above.
`scripts/checks/check_sim_schedule_resource_writers_are_room_classified.py`
lists the writers and their class.

## Pause

Each guest sends its pause vote on an ordered channel (`menu_pause.rs`). The host
reads the seat from the authorized connection. A change of the session, the roster
or the owner of a seat starts a new vote, and old votes do not count. The host stops
the simulation only when each admitted player has the menu open.

- A gate, a dialogue or a cutscene is not a vote.
- A player with no body stays in the roster. While the room of a player is not
  known, nothing pauses.
- Messages and menus run during a pause.

Limits: a pause stops all rooms or none. A pause of one room needs a step of a
live room that owns its clock and its writes. GGRS peers do not agree on a pause, so
a local menu never stops a remote timeline.

## Guest prediction

A guest with `PredictsOwnBody` runs its own room ahead of the host. It never
settles the shared world: `WorldCommitAuthority::Remote` keeps its world writes
as speculation until the host answers.

The guest compares each continuation with its own continuation of that tick.
The value contains each canonical row of the body, the room environment that
its motion reads, and the pace of the room. Equal position and velocity do not
prove an equal continuation: an armor hit can change only a timer.

| Publication | Result |
| --- | --- |
| Agrees | Consumed |
| Differs, and the guest has a save for its tick | Import, then replay the later inputs |
| Differs, but the room cannot replay now | Waits. A newer publication replaces it. |
| Differs, and no save holds its tick | Start again from the host's latest continuation |
| Older than the rewind horizon, or from another profile or construction | Prediction stops, and the host's rows draw the body |

- A revision, not a tick, tells which publication is newer. A host rewind can
  publish the same tick twice.
- Ticks that did not run must run. Do not give old state a new tick number.
- Keep a received correction outside the entities that a restore replaces.
- A continuation holds canonical rows only. If the next step of a body reads a
  cloned row, give that row a codec before you admit the body.
- A guest removes a shot that the host refused. It does not rebuild a shot that
  it already ended (`EndedHere`).

## Tests

`a_guests_room_rewinds_on_the_host.rs`, `a_guest_predicts_its_own_body.rs`,
`a_hosted_guest_shows_the_hosts_bodies.rs` and `a_room_rewinds_alone.rs` in
`game/ambition_app/tests`. A whole-world sync test does not prove any of these
rules, because it rewinds all rooms together.
