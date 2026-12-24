# Scripted travel and navigation execution

**State:** the first steps of TR1–TR4 are built. The remaining work is in the
"Open" lists. The [work queues](../queues/README.md) keep the product order.
The [cross-room page](../../systems/live-rooms.md#crossings) owns custody,
destination admission and dormant settlement.

## The boundary

This page owns the lifetime of one accepted movement operation: who asked for
it, which body it controls, when it can execute, and how it ends.

Direct one-axis walks, route following and scene sequencing are different
policies. They need the same admission and result meanings. They do not need
one universal sequencer or a second physics path.

- [CommandedMove](../../../crates/ambition_characters/src/control.rs) is a
  one-axis walk, not pathfinding. Ordinary integration owns collisions and the
  accepted displacement.
- `CommandedMove` never ends itself when it is blocked. Each consumer bounds
  the walk with its own time limit, and asks `CommandedMove::arrived_on` for
  arrival.
- [follow_leg](../../../crates/ambition_platformer2d_core/src/navigation.rs)
  is the one execution law for graph validation and live followers. Arrival
  reads the actual feet, support and velocity.
- A control hold is not an input to a navigation graph key.

## TR1 — Retire the accepted scripted walk

`walk_mounts` in
[conduct.rs](../../../crates/ambition_boss_encounter/src/conduct.rs) puts
`ScriptedMountWalk` beside the `CommandedMove` of the mount.
`retire_mount_walks_without_a_rider` removes both before the control gate when
no `RidingOn` names the mount. The authority of the walk is the ride
association. A true dismount removes `RidingOn` and ends the walk. A defeat
that keeps `RidingOn` does not.

Rules:

- The relation owner does not delete commands from a mount.
- Do not cancel every command on death. A finale can conduct a defeated body.
- A hidden body of a room replay is not a retired body.
- An old stop must keep a newer operation, also when the target and speed are
  equal.

Open:

- The issuer and operation identity of the accepted walk.
- The walk and drive selection policy, and start and stop in one batch. The
  mount and boss adapters read the state before the queued edits apply, so a
  start and then a stop can leave the start. No shipped producer does this.
- A native dismount fixture for a ridden boss, with its rewind. GNU-ton does
  not ride his giant now: `fights_beside` gives his conductor its authority.

### Held velocity is another accepted movement command

`ambition.boss.drive` installs `CommandedVelocity` for A NEW CAR. The body
holds the velocity until a new request or an explicit release.
[drive_bosses](../../../crates/ambition_boss_encounter/src/conduct.rs) keeps
only the velocity and drops the issuer.

Open:

- Retire or transfer the drive when its admitted authority ends, also when a
  reload replaces the entry. Today a removed entry can leave its drive active.
- An old release must keep a newer accepted drive.
- Select walk or drive before its movement and attack policy apply. Today a
  walk clears attack intent and then the drive wins the velocity, and a
  released drive can show an earlier walk again.

**Acceptance:** submit through the real script port, remove the issuer at a
normal reload, and see the drive end before the next eligible control cut.
Keep the car's movement and portal fixture and GNU-ton's finale and reset
fixture. Rewind inside one admitted generation.

## TR2 — Charge a route only when it can execute

Built. `tick_actor_brains` sets `execution_withheld` for a body that carries
`ControlHolds` or `CommandedMove`. The follower then calls
`RouteFollower::withhold`: no input, no time charged and no miss.

- The brain continues to think. Cognition time is not execution time.
- A withheld leg is dropped without a miss. After release the body takes a
  route from where it stands. It does not resume an old jump edge.
- A route that executes against a blocker keeps its bounded retries and fails.
- When the owner removes a Visit during a hold, the goal clears at once.
- Price each part of an approach at the pace that the drive uses. A budget at
  the near pace for a far walk makes a blocked body fail very late. A budget
  at full speed for a slow walk makes a free body fail.

No open item.

## TR3 — Give a Visit one admitted owner

Built. `Visit` carries a `VisitOwner`. Direction takes over from a life
through `life::yield_to_direction`, and the life does not read, write or
remove work that it does not own. `actor.pose` is also a takeover. A place is
not an operation identity: two owners can want the same place.

`actor.release` is a body-wide command. It removes the directed work and gives
back the brain that `DirectedFrom` recorded. Do not use it as a cancel for one
operation.

Open:

- Direction always takes over. Joining and refusal are not offered.
- A scene that never releases a body keeps its life stopped.
- Delivery of a result to the script that asked, by operation, and a rewind
  across admission and settlement.

## TR4 — Finish story work from native results

Built. A scene can read `actor.walk_ended`, `actor.walk_failed`,
`actor.departed` and `actor.departure_refused`. A required wait ends on either
result, and a `Branch` selects the arm. The policy for a required step that
cannot happen is Q191: bounded recovery and an explicit fallback, never a
teleport. See [story sequences](story-sequences.md#travel-results-for-required-scene-work).

- A failed walk is not "not there yet", and it is not an arrival.
- A departure is not an absence. A body that crossed into a live room is
  departed and is not gone. Do not redefine `actor.gone`.
- "The command was applied" and "the body arrived" are different facts.

Open:

- The identity of an earlier request. A later walk to the same point can answer
  a wait that belongs to the earlier walk. One scene waits in order and does
  not hit this.
- A rewind across the result.
- A native run of a departure into a dormant room, and of the final boss's
  stage.

## Limits

Do not add a global task graph, an identity allocator, a scan of dormant
bodies or a motion journal. Extract a shared owner or result helper only when
two native consumers have the same meaning.
