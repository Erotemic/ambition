# Articulated body rigs and runtime part animation

**State:** characters draw from parts in the shipped game. Body rigs (hurt parts
and attachments) are built and off by default. Device cost, the body-rig
rollout, a physical pose and the items below are open.

**Current authority:** [rigged sprites, body rigs and landmarks](../../systems/rigged-sprites.md)
describes the runtime. [Sprite publication](../../tools/sprite-publication.md#characters-that-draw-from-parts)
describes what an author publishes. The
[sprite tool plan](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#publication-and-runtime)
owns open publication work.

## Rules to keep

- One semantic body has one pose authority. Render transforms never return to
  gameplay. The renderer does not own a second skeleton.
- Animation and physics never write the same joint in one tick.
- Do not add a runtime heuristic that selects parts or baked art, a second
  animation vocabulary, a rigid body for each limb, or health for each limb.
- Do not make every character have a rig, and do not remove baked art that costs
  less.
- Do not remove group composition. A fade, a portal piece, a flash or another
  whole-body effect needs it.
- Do not use a raster optimization, such as a symmetric half, until its picture
  is proved with runtime filtering, rotation, scale and mirroring. If it is not
  proved, store the full part.
- Do not make a higher quality from a lower-quality raster.

## Semantic landmarks (Q41)

Ruling Q41 is in [maintainer decisions](../maintainer-decisions.md). The
[landmark section](../../systems/rigged-sprites.md#landmarks) owns the query. It is
in use for the pet, the shot, the held item and the held ray. Known limits:

- One hand applies to all the art of a character. A character cannot state one
  hand for its pet and another for its shot.
- A shot in each aim uses the one `shoot` row.
- A pose whose rectangle is not centred on the feet pixel can be a small
  distance from the answer.
- A mixed character has no points for its baked rows. The next row of the chain
  that has points answers.
- A pair that has no usable hand and head falls back to the box mark.

The targets that no consumer uses yet are weapon grips and authored rider points
for all mounts. [Body anchor bindings](body-anchor-bindings.md) owns mounts.

## Open work

### Admit body rigs

`BodyRigAdmission` stays off. Before it is on, the maintainer must approve the
hurt geometry of each rigged character. A rig changes damage. Also:

- Explain the small placement drift of a few Mary-O tracks against her rig.
- Pirate faces, hats and other accessories turn independently of the rig joint
  that they share. Give a track an authored joint, or give the accessory its own
  joint. No such field exists yet.

### Prove a physical pose

`PosedParts` and `PartPose` let another source supply the joints. No physics
source exists. The proof is one existing rig that changes from animation to
simple physics and keeps the same parts, attachments and drawing. The proof must
state how it gets its first speeds. Decide if a ragdoll is a death effect
or gameplay before any rollback or network work.

### Preserve required named draws through visual optimization

`part_set::answer` matches the names of optimized tracks. A merge can remove a
name that a held item or worn gear needs. Declare the names that a reader needs
before the merge, or keep an exact answer for them after it. A merged raster is
not an answer for one of its members. The
[remaining-work review](remaining-gameplay-and-authoring-work.md#preserve-required-named-draws-through-visual-optimization)
owns the acceptance.

### Bind semantic roles to named source rows

Boss rows bind by name, and `retimed` marks a row with its own timing. One
association is not published: `animation_key_map` in the sprite tool renames the
geometry key and drops the source row. `puppy_slug_velvet` maps `slash` to
`side_sweep`, and the ordinary attack reader looks for the animation name. That
character is peaceful, so there is no fault today. Publish the source row before
an attacker uses the same map. Do not put boss enums in the shared record.

### Tentative terrain foot placement

The [collision profile plan](environmental-collision-profiles.md) comes first. It
owns how the whole body stands on a slope. If separate foot contact is selected
later:

- name the sole points; the robot's foot attachments are its ankles;
- limit the reach and the hip movement;
- plant the foot relative to a moving support, and release it;
- state the fallback for a row that has no foot points.

It is a drawing operation. It does not need `BodyRigAdmission`, and it is not a
general solver for every character.

### Measure on devices

One hardware run exists:
[RTX 3090, one view](../../../dev/ambition_dev_measurements/summaries/2026-12-02-rig-packet8-rtx-3090.md).
Direct parts were faster than composition there, and composition kept more
texture memory. These are not measured: split views, portals, quality changes, a
mobile GPU, and picture agreement on the target GPU. Use
`scripts/measure/rig_packet8_gpu_bench.py`. Measure before you replace the
composition mechanism.

### Vector source at Ultra

Publish Ultra parts from the vector source at the size that the screen needs.
Compare a published tier, a cached raster on request, and a mix of the two. Measure
load time, texture bytes, package bytes and the picture. Also review thin
outlines at low quality.

## PVS-2 — sample once for consumers at the same presentation cut

Built. `RiggedLocalSample` is the one sample for both renderers, the bounds and
the part readers. A result is not shared only because the row and frame agree;
each active layer clock is part of its identity. Demand counts every reader, and
a missing camera alone does not prove that there is no reader.

## Withdraw part answers when their producer retires

Built. The answers go, and the requests stay. A replacement answers them. A held
item must not stay at the last hand of a producer that is gone.
