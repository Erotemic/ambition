---
status: current
last_verified: 2026-12-23
---

# Construction and session lifetimes

New sessions, crossings, replays, restores and reloads use the same domain
constructors. They differ in who authorizes the operation and in what stays.
[ADR 0026](../adr/0026-immutable-prepared-content-and-exact-session-identity.md)
and [ADR 0030](../adr/0030-spawn-provenance-is-data.md) own the decisions.

## Lifetimes

Existence, residency, rollback history, durable identity and presentation are
different lifetimes. Do not use one identity type for content, live entities,
item occurrences, construction attempts, sessions and rollback history. A
relation can go into a save only if a load can restore its authority.

| Operation | Objects | State |
| --- | --- | --- |
| New session | Build the selected start | The admitted save, or new-game values |
| Room crossing | Room residents retire. The travelling group stays. | Each domain keeps its occurrence and progress rules |
| Room replay | Build the room again | Attempt state goes. Session progress stays. |
| Checkpoint restore | Build from the pinned inputs | The selected domain baselines |
| Development reload | Build the pinned scene from the new content | A mapped state, or a refusal |

Use provenance, custody and the declared lifetime to decide what stays. Do not
use the constructor that made the object, or the type of its driver.

## Publication

1. Prepare: resolve the content and the pinned facts into typed plans.
2. Build each root as a hidden candidate (`InactiveCandidate`). The marker does
   not pass to children, so every spawned entity gets it.
3. Verify the population that would result, and its relations.
4. Publish: show the candidates, replace the room world, retire the old bodies.
5. Release the effects that mean "the operation happened".

- A refusal before publication leaves the old world unchanged. Refuse before
  you spawn: hooks and observers run while commands apply.
- This is a verified publication, not a general undo. An unexpected panic or a
  native external effect is a fault.
- A reload of several rooms checks all of them before it changes one.
- Each publication function has one production caller. `check_absence_contracts.py`
  holds this.
- A candidate session has four exits: adopted, refused, superseded, abandoned.
  Each exit releases its entities, its publication receipt, its scope and its
  gate registration.

A prepared content revision is immutable. A digest proves only what it includes.
It does not prove that two builds behave the same. Decoding, checks and
preflight are complete before activation. Art on the device can come later, and
it never changes collision.

## Restore of a recreated entity

A room snapshot recreates a missing entity with `spawn_empty` and restores its
rows. It does not run the constructor. Three obligations are separate:

| Obligation | Required result |
| --- | --- |
| Enrollment | The entity takes part in rollback. This saves no value. |
| Value | A row holds each value that a later operation reads, also a value written once at construction |
| Derived state | Its writer runs again before a reader |

Do not repair a missing row with a constructor call. A constructor can mint
identities and publish effects. A scripted lift keeps its platform key
(`MechanismLift`) as a value row for this reason.

## The session edge

A session that follows another equals the first session of a fresh host with the
same save, from tick zero.

- A runtime spawn takes the scope of its session.
- The activation clears each declared simulation and presentation channel.
- A domain declares its session state in `DomainDeclaration::session`. Do not
  add a "clear on quit" system.
- A session is built from the save and the starting bag of its own experience.
  A candidate from an old save is discarded (`PreparedFromSave`).
- Host configuration crosses the edge.
  `check_host_configuration_has_no_session_writer.py` fails when a system
  writes it in a session.
- A shared claim, such as a music tier, needs a release that runs on each frame
  with no claimant. A despawn sends no effect.

### Known limits

- A shell that lowers a composition-level bag into one experience gets an error.
  No composition does this.
- A content reload can change item uniqueness between the preparation and the
  adoption of a candidate. The bag then has the older rule.
- A save that changes on each frame holds the route. No field does this.
- A refused room transition cancels cleanly and only a log records it. The
  player sees nothing. No shipped road refuses.
- Restore verification does not check clocks and portals: they have no accepted
  snapshot.

## Do not

- Do not add a second constructor for a player, an enemy, a boss, a form or a peer.
- Do not publish the part of one domain before the others.
- Do not add a universal recipe enum, or a registry of string or `TypeId` callbacks.
- Do not let a request change a domain before the lifecycle slot admits it.
- Do not take a new rollback baseline before verification.

Tests: `shell_host_lifecycle.rs`, `canonical_reconstitution.rs` and
`rollback_lifecycle_reset.rs` in `game/ambition_app/tests`.
