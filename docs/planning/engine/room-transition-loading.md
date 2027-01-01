# Room-transition loading

**State:** OPEN for the opening room of a session and for the residency of pictures. The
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

## Open

### T2 — make prefetch and residency explicit

- Neighbour prefetch has a limit of four rooms (`NEIGHBOR_PREFETCH_ROOM_BUDGET`), not of
  bytes.
- Parallax themes retire when a room leaves. Character pages, effect sheets and boss sheets
  have no such rule. That is [open work A4](asset-preparation-and-residency.md#a4--define-residency-scopes-and-budgets).
- A room requests what the next room needs through the preparation owner. Do not prefetch
  every neighbour. An anticipated music entrance uses the same demand
  ([MUS3](music-programs-and-playback.md#mus3--prepare-entrances-and-plan-transitions-on-the-correct-clock)).

### T5 — open a session in the room its save names

Jon reported that a launch with a save shows the sandbox hub for a moment, and then loads
the room of the checkpoint.

**Cause,** read in source. The opening room is selected without the save.

1. `ensure_ambition_world` uses the start-room override or the entry room of `worlds.ron`.
2. The first-room art, the music and `build_candidate` read `RoomSet::activation_spec`.
   Thus they prepare and publish the hub.
3. After activation, `restore_checkpoint_on_session_start` compares the checkpoint with the
   live room and requests a transition.
4. `cover_first_room` does not ask if a resume is owed. It lifts when a tick ran and the
   room is drawn.

So the hub is also simulated for no purpose, `track_room_visits` can mark it as visited, and
a checkpoint replaces a typed `--start-room`.

**Design.** Resolve one opening room for each session before the first-room art starts:
explicit override, then a valid checkpoint, then the authored start. Art, music,
construction and session contents read that value.

- Keep the opening out of the content identity
  ([ADR 0026](../../adr/0026-immutable-prepared-content-and-exact-session-identity.md)).
  `add_world_fingerprint_sections` hashes the active room now.
- The same-room branch of the resume can place the body under the cover.
- Do not request the load-time reset when construction already used the save. First make
  sure that no domain needs the consequences of that reset.
- A candidate whose save changed is discarded, and its opening is resolved again.
- Peers agree on the opening before they build the session.
- A checkpoint room that the world does not contain gives a warning and the authored start.
- The direct-entry road (`game/ambition_app/src/app/startup_loading.rs`) makes its session
  before the save is loaded. Correct it too.

As a small first step, the first-room cover can wait while a resume is owed. This hides the
symptom, but the hub is still loaded and simulated.

**Acceptance:**

- With a checkpoint in another room, the authored start room is never live, its art is not
  requested, and its visit flag is not written.
- The body is at the checkpoint before the first reveal. The launch has one reveal.
- An explicit start room wins over the checkpoint.
- The content fingerprint is equal for two saves with different checkpoints.

`a_save_with_a_checkpoint_and_an_occurrence_lands_both` checks only the final room, so it
does not find this defect.
