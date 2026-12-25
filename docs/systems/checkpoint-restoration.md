---
status: current
last_verified: 2026-12-23
---

# Checkpoint restoration

**One accepted restore supplies the destination, the construction inputs, the
subject and the item state for one operation. A refused request changes none of
them.** The code is in `crates/ambition_platformer2d_session/src/checkpoint.rs`.
[Construction](construction-and-session-lifetimes.md) builds the room.

## Flow

```text
request -> lifecycle slot admits -> each domain pins its inputs
        -> prepare the room from the pins -> authorize
        -> check scope, content, subject and plan again
        -> build a hidden candidate -> restore the domains -> verify
        -> publish -> new frame-zero baseline -> one terminal outcome
```

- The lifecycle slot is the only admission authority for doors, restores and
  replays. A request that waits has written nothing.
- `AcceptedCheckpointRestore` holds the key, the intent, the subject and the
  pins. A later capture belongs to the next operation.
- A domain takes part with a `DomainRestoreInputs` value, a pin system in
  `CheckpointDomainPin` and a reducer in `CheckpointDomainApply`. The session
  does not name the domain. A reducer with no pin does nothing.
- The room is prepared from the pins, not from the live ledgers. Construction
  reads the facts as the restore will leave them.
- The consequences of a replay run at the commit (`RestoreConsequences`), not at
  admission. A reader uses `AdmittedReplays`.
- A rollback host makes the new baseline after verification. If it did this
  first, a rollback would undo the restore.
- `SessionCheckpointOutcomes` gets exactly one outcome for each key. An intent
  that leaves the slot with no outcome is `Cancelled`.

## Requests

| Request | Result |
| --- | --- |
| Startup with no checkpoint | Nothing to do |
| Startup with a checkpoint in the current room | Place the body once |
| Startup with a checkpoint in another room | Transition to the saved room |
| Startup with a missing room | A diagnostic and a skipped result |
| Reset with a checkpoint | Rebuild from the checkpoint, also in the same room |
| Reset with no checkpoint | The authored start of the room |
| New Game | The start room with the fresh baseline (`FreshRunRestore`) |

A death beside a living participant is not a reset. A checkpoint reader runs in
`CheckpointCapture`, in the frame that commits the checkpoint. A message from an
earlier frame is gone after a rollback load.

## Failure

- A failed preparation ends the operation once. It does not retry each frame.
- A failure after the domains changed blocks gameplay and reports the domain. Do
  not claim that the old world is intact.
- Verification checks the ledgers, the bag, the custody rows and that each
  occurrence placed in the room is live. It does not check body placement,
  clocks or portals, because no accepted snapshot of them exists.

## Prohibitions

- No domain reads the raw reset request.
- No ordering edge replaces admission.
- Do not repair a cancellation with reverse writes.
- Do not fill in the inputs of a cached plan to reuse it more often.
- Do not add a type-erased snapshot map or a restore-callback registry.

Tests: `canonical_reconstitution.rs`, `death_restores_the_checkpoint.rs` and
`carried_item_crosses_rooms.rs` in `game/ambition_app/tests`.
