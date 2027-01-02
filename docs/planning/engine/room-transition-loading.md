# Room-transition loading

**State:** Open for the memory budget of pictures. The
transition contract is built.

**Current authority:** [room transitions](../../systems/room-transitions.md) owns readiness
and the cover. [Live rooms](../../systems/live-rooms.md#crossings) owns the succession of
rooms. [Peer rollback](../../systems/peer-rollback.md#a-room-crossing-between-peers) owns a
crossing between peers. [Checkpoint restoration](../../systems/checkpoint-restoration.md)
owns a restore. A loading screen appears only when the room is not ready at the door (Jon,
2026-10-04).

## Rules to keep

- A transition has one target plan and one readiness result. A refused plan publishes no
  half-built room.
- An ordinary crossing runs on the shared rollback timeline. A checkpoint restore and an
  explicit rebuild wait for the confirmed barrier. Do not use that reset for a crossing.
- The eager host and the rollback host use one room constructor.
- The rollback health of one session cannot block a transition of another session.
- Carried bodies and items follow lifetime and custody rules, not rules of a transition.
- A request is not evidence that a transition occurred. A late attempt must not replace a
  later room selection.

### T0 — keep a valid crossing when its destination changes

A resident can change the destination while the host prepares it. The host rejects the
stale plan before publication, keeps the request and the cover, captures the inputs again
and checks readiness again. Retries have a limit. The tests are
`two_players_two_live_rooms::a_changed_destination_*`.

### T5 — open a session in the room its save names

The hub ran before a saved checkpoint loaded. In `cbcfce3db3`, preparation selects
the explicit start, a valid checkpoint or the authored start, in that order.
Art, music and construction use that choice. The cover waits for the resume.
Keep the save out of the content fingerprint. Peers compare the opening separately.
The checks in `canonical_reconstitution` are
`a_save_with_a_checkpoint_and_an_occurrence_lands_both` and
`an_explicit_start_wins_over_a_saved_room`.

## Open

### T2 — make prefetch and residency explicit

- Neighbour prefetch has a limit of four rooms (`NEIGHBOR_PREFETCH_ROOM_BUDGET`), not of
  bytes.
- The last owner releases character, effect and boss sheets. See
  [residency scopes](asset-preparation-and-residency.md#a4--define-residency-scopes-and-budgets).
- A room requests what the next room needs through the preparation owner. Do not prefetch
  every neighbour. An anticipated music entrance uses the same demand
  ([MUS3](music-programs-and-playback.md#mus3--prepare-entrances-and-plan-transitions-on-the-correct-clock)).
