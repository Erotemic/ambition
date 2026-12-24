# Unified movement kernel: remaining work

**State:** the kernel is built. This page has only the work that remains in
it. How movement works is in
[movement and collision](../../concepts/movement-collision.md), and portal
motion is in [portals](../../systems/portals.md).

## Rules that stay

- `step_motion` is the one entry for a body's step
  ([ADR 0024](../../adr/0024-frame-aware-unified-movement-kernel.md)). Do not
  add a second whole-tick mover for a new surface, field or profile.
- `PoseOwnedExternally` is a set of bits, one for each `PoseHold`. A holder
  claims and withdraws only its own bit. Do not go back to one shared
  boolean: the first holder to finish would free a body that another holds.
- A held pose stops the body's own displacement. It does not stop its clocks,
  its combat or a launch that the hold's owner must settle. A saddle absorbs a
  weak launch; a capture releases on it. Keep the two policies distinct.

Related owners: [curved surfaces and local gravity](curved-surfaces-and-local-gravity.md),
[environmental profiles](environmental-collision-profiles.md),
[portal remainder](portal-parts-similarity-and-chirality.md),
[scripted travel](scripted-travel-and-navigation-execution.md),
[relationship endpoints](relationship-endpoints-and-transitions.md).

## Remaining

### A crawler on a wall can report an unturned box

`write_sweep_sample` records the half extent of the body's material. An older
test run showed a crawler that climbed a wall with its material not turned, so
its record reached into the wall. `try_motion` now rights attached material to
the contact normal, so the defect can be gone. Run
`party_follower_hits_an_exit_wall_and_can_cross_after_the_policy_changes`
first, and compare the record with the box the step collided. If they differ,
turn the material when the crawler attaches. The hazard gate reads the same
record.

### Block-to-chain crawl transfer (waits for a customer)

A crawler on a block does not move onto an overlapping surface chain, or the
reverse, without a detach. The fix is one shared rule for transfer of
attachment, not a second crawler controller. Do not build it before a level
has a chain and a crawler together: nothing would exercise it.

To check for a customer, count placements in each **level**, not in each file.
Each world file has the `SurfaceChain` definition, and a crawler is placed by a
generic spawn with the character id in a field value.

### Contact is not one rule for rooms and hazards

Loading zones use `aabb_path_contacts`, where a touch counts. Other room
queries use strict overlap. No one has measured if a body that only touches a
zone's edge can start a transition by mistake. Measure it before you change
either rule.

### The fighter's shadow rollout ignores body scale

The rollout uses the canonical `EDGE_OVERLAP_SLOP`, because perception does
not carry the material scale. A scaled fighter can thus predict a different
edge from the one its body has. Publish the scale in perception first.

### Grounded attack momentum

Measured, and no change is recommended: a Smash grounded move keeps the run's
speed, brakes at traction and stops at a ledge (`MoveGates::stops_at_ledge`);
the robot's swing takes the stick by design. The ruling is in
[maintainer decisions](../maintainer-decisions.md) (Q169). Compare with Hollow
Knight's Dash Slash before you change either.

One witness has no recheck: a Sanic spin dash once froze at speed because each
step was refused with `WorkLimit`, and a refused step commits nothing. The
later runs did not show it. If a ball stops with speed left, read
`BodyFrameOutput::events.motion_refusal` first.

## LEDGE-REACH — reported excessive acquisition

**Open, maintainer playtest 2026-12-13:** the ledge grab catches ledges from
too far away. The ledge rules changed after that report, but the reach bands
were not tuned again. [Ledge interaction](ledge-interaction.md) owns the work.

Reproduce it with the intended ability mask and the real body size. Measure
the approach gap, the side and vertical reach, the scale and the gravity frame
before you change a tolerance. Separate hand reach from the visual snap.
Humans and autonomous controllers use the same path.

Acceptance: normal grabs near an edge stay reliable, distant grabs fail, no
grab goes through a wall, and scaled, rotated and portal cases keep their
contracts. Add boundary tests, and playtest natural jumps.
