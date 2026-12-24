---
status: current
last_verified: 2026-12-23
---

# Peer rollback (GGRS)

A match game such as Smash uses GGRS. Peers exchange inputs, and the whole App
is one rollback domain. `ambition_platformer2d_rollback_ggrs` owns the schedule,
the history and the session.
[ADR 0027](../adr/0027-ggrs-is-the-sole-rollback-authority.md) makes GGRS the
only rollback authority of such a session.
[Hosted multiplayer](hosted-multiplayer.md) describes the other mode. The
remaining transport work is in [netcode](../planning/engine/netcode.md).

## Session

- One gameplay session (`SessionScopeId`) owns the rollback health. A new
  timeline in the same session keeps an unhealthy result. A new session starts
  clean. Gameplay reads confirmation through `SessionRollbackConfirmation`.
- `SimTick` starts at zero in each session, so two Apps with different run
  times agree from the first frame.
- A peer session starts a new timeline (`install_rebased_session`).
  `install_session` does not rebase.
- Each timeline generation has its own socket. A new GGRS endpoint accepts any
  message until its handshake ends, so an old packet would become new input. A
  real transport must keep generations apart too.
- The first frame carries the default input. With the pinned `bevy_ggrs`, a
  wrong prediction for frame zero can need a snapshot that is gone, and the
  library panics.
- `record_peer_events` sends a GGRS desync to the session health.
- Peers compare content identity, rollback schema and input identity before
  the timeline advances. A mismatch refuses the session.

## Input payload

`PeerInput` is a `ControlFrame` and an 8-byte `PeerVerdictToken`. The token is a
digest of the pending room operation and its frozen plan. A peer compares it
with its own token and never decodes it. It stays in the input stream because
both peers must read the same answer on the same simulated frame.

- **The payload must have a fixed width.** GGRS joins the inputs of the local
  players with no length for each one. A `String`, `Vec`, `Option` or enum with
  data would move the start of the next player's input.
- `CONTROL_FRAME_WIRE_IDENTITY` names the layout. Field order is part of it.
  `check_absence_contracts.py` holds the recorded shape of each identity.
- `INPUT_STREAM_VERSION` is for replay files only. `#[serde(default)]` does
  nothing on the wire.
- A smaller input saves few link bytes, because GGRS compresses inputs. Measure
  the link before you make the input smaller again.

## Identity

| Identity | Meaning |
| --- | --- |
| `SimId` | The simulation object. With several live rooms, use `LiveBodyId`. |
| `RollbackId` | GGRS frame history only |
| `SessionScopeId` | One gameplay activation in this process |
| `RollbackTimelineGeneration` | One timeline in this process |

**No value that counts local history can enter peer state.** Activation, load,
content-epoch and allocation counts can name things for cleanup. They cannot
feed random numbers, construction identity, contact identity or a checksum. An
identity that reaches a peer comes from content or from a sorted set. A type
census cannot see this defect: compare the values of two Apps with different
histories (`id_peer_audit.rs`, `shell_host_lifecycle.rs`).

## Checksum

- `bevy_ggrs` uses the order in which it first saw each entity. That order is
  local. `rebase_rollback_carrier_order` sorts it by `SimId` and live room when
  a session starts.
- GGRS combines the parts with XOR, so an even number of equal parts cancels.
- A registered row is not always in the peer checksum. `ProbeStrength` tells
  whether a probe sees the value or only the presence of a row.
- The schema fingerprint hashes `mechanical_dump()`: names, kinds, types and
  mechanisms, not prose. After a rollback row changes, run
  `python3 scripts/regen/rollback_schema.py`.

## A room crossing between peers

An ordinary crossing applies on a shared simulated frame. It does not hold the
session and does not start a new timeline.

1. The simulation admits the intent and captures the occurrence and item inputs
   on that frame (`CapturedRoomPreparation`).
2. Each peer prepares the room and keeps the exact plan (`PromisedRoomPlans`).
3. Each peer puts its token in its input.
4. On the first frame where all tokens match, the shared room transaction
   applies the crossing. A replay uses the same frame inputs and the same plan.
5. The confirmed-effect journal gives presentation one receipt.

- A plan stays until no saved frame can read an input that names it. A cache
  rule or a cover cannot release it.
- `Failed` ends the operation on the shared timeline and wins over `Prepared`.
- A changed intent, capture or plan needs a new token.
- Send the peer plan identity, not the local plan ID.
- Local asset readiness can delay a promise. It cannot choose the frame.
- A cover that still shows cannot stop the next operation.

A checkpoint restore or an explicit rebuild uses the confirmed lifecycle barrier
and starts a new timeline. Do not use that barrier for ordinary travel.

## Effects outside the simulation

A predicted tick cannot write a file, send a message or record analytics. Such
an effect waits for the confirmed frame. This is not a durable exactly-once
protocol: a real external side effect must state its retry and restart rules.

## Tests

`game/ambition_app/tests/two_peers.rs` runs two Apps over an in-memory link with
delay. A `SyncTestSession` compares one machine with its own past. It cannot
find a disagreement between two peers.
