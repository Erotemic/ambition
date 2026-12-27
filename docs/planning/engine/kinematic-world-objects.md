# Kinematic world objects

**Scope:** solids of the room that move by a fixed rule: platforms, lifts,
ferries and planks. How a body rides and is crushed is in
[movement and collision](../../concepts/movement-collision.md#slopes-and-moving-supports)
and [obstruction and crushing](../../systems/collision-geometry-and-secondary-physics.md#obstruction-and-crushing).
Loose and carried objects are a different subject
([ADR 0038](../../adr/0038-persistent-objects-and-optional-physics.md)).

## Current authority

- `ambition_platformer2d_world::platforms` owns the spec and the state.
  `MovingPlatformSet` is a component of each live room's root, never a process
  resource. The picture is a read-only projection.
- A platform moves once per tick for its room. Riders, ledges and portals follow
  the move that it recorded. No actor moves a platform.
- `CollisionWorld::room` composes one live room. It never falls back to another
  room. The calls without a room are the known one-room debt
  ([residency](open-world-runtime-and-residency.md)).
- `AuthoredPlatformMotion::classify` refuses conflicting motion fields by name.
- A wrapping platform jumps. It is not a closed path, and the jump is not
  carry.

### PATH1 — Prepare one spatial path law

`PreparedPath` (`kinematic_path.rs` in core) is the only path law. It checks the
points, the speed and the offset, and removes repeated points. A mover keeps a
`PathPhase`. `propose` gives an interval without moving anything, and the owner
commits its state and its pose together. Hazards, platforms and actor routes
share the geometry, not the authority to move: an actor's route
(`PatrolRoute`) gives its brain a target, and it advances only when the body
arrives.

## Open work

| Item | Work | Start when |
| --- | --- | --- |
| `KinematicPath.points` | An `x,y;x,y` string. A third number in a point is a wait there, in seconds. A malformed wait is refused, but `parse_points` skips a malformed point. `SurfaceChain` is authored the same way. Give both a typed spatial field and refuse a bad one ([tool owner](ldtk-authoring-and-world-tools.md)) | It has customers now |
| `MovingPlatform.path_id` | A plain string, where `EnemySpawn.path_ref` is an entity reference. Migrate it to a reference | A platform is authored on a path |
| Conveyor | `Block::velocity` means both the move of a solid and its drag on a rider. A belt has drag and no move, and ledge carry would read it as a moving ledge. Split the field first: [the plan](conveyor-belts.md) | Now (Jon, 2026-12-26) |
| Routes past walking | A brain walks toward the target's x. A leg that needs a jump, climb or flight belongs to [navigation](platformer-navigation-and-reachability.md) | A route needs one |

## Acceptance

- An author can build a moving platform with the LDtk tools, and a bad path or
  motion fails in preparation with its source.
- Collision, riders, attached portals and rollback read one motion.
- Nothing about an actor's family is needed to ride.

## Forbidden regressions

- Do not make one `world_objects` owner for platforms, breakables, chests and
  switches. They do not share a transition.
- An animation is never a second motion authority.
- A patrol never places the body on its path.
