---
status: current
related_docs:
  - docs/concepts/movement-collision.md
  - docs/mechanics/body-modes.md
  - docs/systems/portals.md
---

# Collision geometry and secondary physics

Authoritative geometry belongs to platformer simulation. Render bounds and
visual-only physics do not decide body movement, strikes, hazards, or
progression.

## Geometry ownership

`ambition_platformer2d_world` lowers provider world data into typed collision
surfaces. The core movement and contact code owns body sweeps, collision
repair, and responses. `ambition_platformer2d_core::frame::material_cast`
provides material-space casting for bodies whose geometry occupies multiple
spatial cells, including portal-carried partitions. The optional portal
capability supplies its passage geometry.

These representations must agree on the physical outcome. An ordinary
unpartitioned body may use a simpler AABB path, but a root AABB must not be
treated as the complete occupied space of a body spanning a portal. Any
fast path needs an explicit eligibility condition and consistent contact
semantics, including when the body has little or no movement.

The same authoritative collision vocabulary should serve movement, blink,
projectiles, strikes, hazards, and safe spawning. New mechanics should not
invent collision based on sprite bounds or maintain a second copy of room
solids.

## Obstruction and crushing

One system answers a body that moving surfaces pinch. It is not a portal
policy, and a pinch through a pair is the same pinch (ruling Q187). The policy
types are in `ambition_platformer2d_core::crush`.

- The unit is pixels of overconstraint, the depth of the empty interval that
  the kernel reports (`AxisConstraintConflict`). There is no force and no mass.
  Speed never decides priority: a slow press can crush where a fast plank stops.
- A surface has an authority: it yields, it pushes to a limit, or it keeps its
  schedule. A surface that may stop proposes its move first and keeps the part
  that pushes no body past the limit. The platform records the accepted move,
  and riders and attached portals follow that record.
- A limit is a total depth. Depth that is already spent counts against it.
- A pinched body gives way in order: it compresses, then its failure response
  applies (damage, destruction, ejection or nothing) through the ordinary hit
  path. Credit only the relief that opens along the pinch in the world: a body
  that is turned squashes a different axis of its own box.
- A squash is the body's canonical size, with the rest size kept in `Squash`. A
  similarity cannot hold a squash along one axis.
- Ejection searches fixed steps in a fixed order, so a replay finds the same
  place. With no free place the body is held, never moved into a solid.
- `one_way_yields` is a game rule. When it is on, a one-way platform lets go of
  a body that it pushes into a ceiling.
- Bodies are answered one by one. A body that is pushed into a body is not
  solved as a chain.

The game's policy is the `crush` section of its platformer defaults. It names
surfaces, and bodies by the catalog character that they wear.

**A solid that returns.** A solid breakable with a timed return can find its
place occupied (`ambition_breakables::returning`).

- `Wait`: it stays away until the place is clear. `Push`: it moves what is there
  to the nearest free place, and returns. With no free place it waits.
- The game's rule is `crush.returning`, with one value for loose items (default
  `Push`) and one for living bodies (default `Wait`). A breakable's own
  `solid_return` field wins over it.
- A held item, a dead body and a shot in flight are not in the way. An item on
  its stem, a body that something else holds, and a body with no health make the
  solid wait.
- The search goes across gravity in 1 px steps, the negative side first at equal
  distance. A wall or the edge of the room ends a side, so nothing goes through a
  wall. All that is in the place moves, or nothing does.
- A pushed item is at rest and awake, so it falls if there is no floor. A pushed
  body keeps its speed.

## Breakable props and severing

Breakability is a choice for each placement. It does not change how the prop is
drawn, and most scenery is not breakable. The simulation owns hits, collision,
rewards and return. Fragments are presentation: they grant nothing and block
nothing, and all views share one burst. Without the fracture presentation a
prop still breaks and pays. A composition without breakables still draws the
prop.

A progressive reward pays for the health that a hit removes, so the total is the
same for many weak hits and for one strong hit. It is only for a placement that
returns on a room reload: no owner keeps a partly paid deposit when the room
retires, so a timed or persistent one could be harvested twice. A reward is
never a unique item, because nothing recovers a loose pickup that is lost.

`ambition_vfx::sever` holds the law for a source that a blade cuts, such as a
sign. The simulation keeps the cuts and decides whether the source still
stands; the renderer draws what stands from the same cuts. The cut follows the
move's authored launch direction, or the attacker's facing, because a hit does
not record the motion of the blade. To author a look, use
[adding an asset](../recipes/adding-an-asset.md#breakable-prop-sheets).

Not settled: nobody has listened to the landing and bounce sounds of debris, and
each cut uses one direction, so a chop splits a board from top to bottom.

## Secondary physics

A separate backend may animate debris, decorations, or toy-world objects
whose output has no gameplay consequences. Once another system reads its
positions or contacts to decide health, movement, collection, or quest
outcomes, those facts must be admitted into authoritative simulation and
snapshot/restore behavior.

The fracture renderer admits the pieces before it selects their motion.
Swept debris uses the room's live collision geometry. The optional Avian
adapter can move up to four admitted pieces in rooms with at most eight
static solid boxes. It uses the room's gravity and excludes other rooms
from its contacts. If the room changes or its clock slows, the pieces
continue with swept motion. Both backends use the same display pose,
fade, visual budget, and room retraction.

## When changing collision

Inspect both the common-body path and any active portal/material path.
Check the actual affected gameplay, especially stationary overlap, moving
platforms, rotated gravity, and partial portal occupancy when relevant.
Measure the portal-free path before adding expensive general work to every
body tick. Use targeted regression coverage for a demonstrated failure,
not a separate battery of tests for each internal helper.
