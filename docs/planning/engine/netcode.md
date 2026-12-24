# Netcode and rollback host

**State:** OPEN, not selected. The start condition is an online slice of a match
game. The [work queues](../queues/README.md) do not select network transport.
[Peer rollback](../../systems/peer-rollback.md) describes the GGRS host that
exists. Ambition itself uses the [hosted mode](../../systems/hosted-multiplayer.md).
Code comments use the labels N1 to N5.

## Open work

### N1 — deterministic state

[Simulation authority](simulation-authority-and-determinism.md) owns this work.
A transport must not hide a local determinism defect. A door plan of a peer
session must read an item horizon that the peers agree on, not one host's save.

### N2 — first real transport

Install a transport through `start_peer_session` and `PeerTransport`. The only
transport today is in memory (`LoopbackTransport`), between two Apps in one
process.

- Give each session generation its own socket or channel.
- Activate the session scope at the start that the peers agree on.
- `bevy_matchbox` is a candidate. No choice is made. Do not build signaling or
  deployment before a game needs them.
- Direct and LAN play must work with no external service.

Done when two processes play a match with delayed and corrected input, agree on
each confirmed frame, and complete one lifecycle barrier.

### N3 — handshake between processes

The comparison of content, schema and input identity runs in memory only. Send it
over the transport before the first frame. A mismatch refuses the session. Module
code and port versions join it with the
[extension contract](extension-state-and-execution.md).

- **N3.1, N3.2:** the peer schema identity comes from the runtime dump, not from
  a scan of the source. A row or a codec that changes must move the identity.
- A remote session pins its content generation. A change of content during a
  session needs an explicit requirement and a barrier.

### N4 — lifecycle barrier over a transport

A checkpoint restore or a rebuild stops the shared timeline. Every peer must
agree on the intent, its frame, the content and the plan before the new baseline.
Late input before the barrier can cancel or replace the intent.

### N5 — disconnect, reconnect, spectators

These wait for N2. Retry and reconnect screens belong here. A refused crossing
must end in recovery or in a clear failure, never in two different worlds (Q156).

## Forbidden regressions

- No second snapshot system beside GGRS for a peer session.
- No whole-session hold or rebase for ordinary travel.
- No host-local count in peer identity, and no local "peer session identity".
- Keep the session term in the rendered `TransactionId`. Only its peer
  projection drops it, and that projection keeps `PeerContentIdentity`.
- No change of a wire identity because a type moved to another crate.
- No variable-width field in the peer input.
- Two local seats in a sync test do not prove a peer protocol.
