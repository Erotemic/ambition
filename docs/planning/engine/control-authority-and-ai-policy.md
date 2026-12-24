# Control authority and AI policy are separate facts

**Scope:** who drives a body (control authority) against what the body's own brain
would do (AI policy), and the kernel contract that both use.
**State:** built. The open work is at the end.
**Related:** [A4 invariants](actor-monolith-decomposition.md#a4-invariants),
[one body, one path](../../concepts/one-body-one-path.md) and
[mount relations](relationship-endpoints-and-transitions.md).

## Kernel contract

Human input, AI, possession and a remote participant supply intent to one body
execution. The kernel owns accepted intent, body execution and actor-local state
transitions. It does not own session or room restoration, saves, named content,
world objects, item or projectile lifetimes, assets, UI, audio or host selection.

Keep these identities distinct: participant or peer, input seat or device, driven
body, home body, physical occurrence, camera subject and presentation focus. They
can be the same in a single-player game. That does not permit an API to use one for
another. A saved room-transition intent names the body that was driven when the
intent was admitted, not when it commits.

## Current model

- **Who drives a body** is `DrivingParticipant(PlayerSlot)`. Construction supplies
  the first seats, and `project_driving_participant` moves it for a possession.
- **AI policy** is `Brain`. It has no player variant. A driven body keeps its own
  policy for the whole possession; nothing is stashed or restored.
- **Temporary control is a claim.** `ControlClaims` holds one named field for each
  `ControlClaimant`. Domains use `file_claim` and `drop_claim`. There is no stored
  winner: a reader asks `ControlClaims::holds`. Precedence is the enum's order, and
  possession outranks a ride. A third claimant is a field and a match arm.
- **Release reveals the remaining claim.** A dead mount ends the ride's claim; it
  does not make the body autonomous. Release a claim where its fact ends, not only
  at the dramatic version of that end.
- **A carried body and a controlled body are different facts.** A seated fighter
  drives itself. For a shipped mount, `commandeer_mounts` and
  `steer_mount_from_rider` pass the rider's accepted travel intent to the mount, and
  both brains are kept. `MountedBrainCache` has no production constructor.
- `ActorControl` is a separate component, so a brain swap cannot disturb the frame.
- `ControlHold` and `PoseHold` name their holder. ⛔ Do not use combat recoil as a
  control lease for scripted movement.
- A mechanic that depends on the current form derives its grants from each body that
  wears the form, not from `PrimaryPlayer` or `ControlledSubject`.
- `ControlAuthority` in `ambition_match::prepared` is a different fact: which driver a
  seat binds at match preparation. Do not wire control custody into it.

## Keep foreign possession intact during room replay

A replay of one room hides the bodies of the other live rooms. A hidden endpoint is
not a removed endpoint. `foreign_to_room_replay` identifies a possession row with a
hidden home or target, and both the loss cleanup and the driver projection skip it.
A row with no entity at all takes the removed-endpoint branch. ⛔ Do not infer
ownership from an ordinary presence query, and do not refile each claim every tick.

## Decisions

**No executable brain registry.** `Brain::Capability(BrainId)` with registered
dispatch converts a compile error into a runtime lookup. No `Any`, `TypeId`,
`BrainId`, executable registry or service locator.

**Brain data stays in `ambition_characters`; behavior is in `ambition_combat`.** The
orphan rule pins the `SnapshotCursor` implementation for `Brain` to that crate or to
core, and `ambition_mount` stores a `Brain` by value without a dependency on combat.
To move the data up would link combat into a movement-only game. Reconsider only if
one of those two facts changes.

**Planners and remote agents propose bounded intentions.** Only the
accepted-control road that human input uses can apply them. No construction
privileges and no direct actor mutation for a planner.

**Test-support modules are gated** (`#[cfg(any(test, feature = "test-support"))]`). An
ungated fixture that writes control state reads as production authority. A workspace
check hides a missing gate through feature unification, so also build the one crate.

## Open work

1. **Foreign possession, native proof.** The scope rule is built, but these cases have
   no test: acquisition through the real trigger while another room replays, item
   collection through the possessed body after the replay, and a replayed local
   release or target deletion. Extend `a_guests_room_rewinds_on_the_host`.
2. **Hosted assignment.** `SpawnRow.seat` records the driver once and selects the
   home-body constructor. Admit an assignment change through this owner at a dated
   cut. A driver change must not reconstruct a possessed actor as a home avatar, and
   a transport marker must not become a second writer. Owner of the wire side:
   [HP5](../../systems/hosted-multiplayer.md#guest-prediction).
