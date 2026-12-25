# Body anchor bindings

**State:** A1 (direct points) and A2 (sampled named points) are built. Two
items wait for a customer. This page owns point evaluation and alignment.
[The relation owner](../../systems/body-relations.md#capture)
owns capture completion and motion.

Related owners: [semantic landmarks](runtime-rigged-sprite-animation.md),
[named art places](the-art-says-where-a-body-stands.md),
[motion authority](unified-movement-kernel.md) and
[accepted motion](../../systems/portals.md#motion-through-a-pair).

## The operation

A rider's soles meet a mount's seat. A captive's root meets a captor's jaw.
Each point belongs to a different body with its own scale and axes. For a body
point `a`, let `M(a) = t + L a`: `t` is the root and `L` is the body's linear
material map. Then:

```text
child_root = parent_map(parent_point) - child_linear(child_point)
```

`BodyKinematics::root_placing` is this step.

- Map each point through its own body. Do not subtract a scaled child height in
  the parent's space, and do not put a combined offset through the parent map.
  With unequal scales both give a wrong root.
- Apply scale, turn and parity one time. Facing selects the authored pose. It
  does not cancel or repeat a physical reflection.
- A hold offset that is relative to gravity stays in its declared basis. Do not
  put it through the material map.
- The result is a proposal. `BodyPoseAdmission` accepts or refuses it.
- Evaluate both points at the same simulation cut and in the same chart. Do not
  read renderer transforms.

## A selected point has a lifetime

Capture keeps `HoldPoint { slot, name }`. The name is the identity and the slot
is a fast path.

- A rig with its points in another order rebinds to the same name.
- A rig without the name ends the hold through `release_capture`.
- A rig with no pose this tick leaves the captive where it is. The root is a
  deliberate point, not a fallback.
- `BodyRigPose::resolved_for` refuses a pose that an earlier rig solved.
  Matching clip and frame names do not prove that the rig is the same.
- `BodyRig` requires `BodyRigPose`, so a body that a restore builds again gets
  a pose to fill.

## Delivery packets and proof

Open, each with its gate:

- **Authored seats.** Read a named seat from a rig through the same point
  query. No character authors a rig seat now; `Mountable::seat` offsets are
  valid. Do not add a second landmark table.
- **A3: point velocity**, when a release or contact rule needs it:

  ```text
  point_velocity = root_velocity + linear_map_rate * local_point
                                  + linear_map * local_point_rate
  ```

  Take it from the accepted trajectory, not from the requested velocity. A
  flipbook step, a facing flip or a transfer has no finite derivative; report
  the discontinuity. Compare a turning anchor with its root velocity.
- **A capture witness at unequal scales**, and a hosted replay of a held pair
  ([REL3](../../systems/body-relations.md#separation)).

## Boundaries that must remain

- Velocity policy belongs to the domain. A saddle keeps its pin velocity, a
  capture keeps its throw rules, and `put_down` releases at rest.
- Capture stays separate from mount and possession.
- Attachment does not imply travel custody.
- On a body that straddles a portal, a named point can belong to another image.
  The portal material contract selects the image.
- Do not add a universal parent tree, a joint solver or automatic inheritance
  of collision, support, control and material.
