# Articulated body rigs and runtime part animation

**State:** characters draw from parts in the shipped game. Body rigs (hurt parts and
attachments) are built and off by default.

**Current authority:** [rigged sprites, body rigs and landmarks](../../systems/rigged-sprites.md)
describes the runtime. [Sprite publication](../../tools/sprite-publication.md#characters-that-draw-from-parts)
describes what an author publishes. The
[sprite tool plan](../../../tools/ambition_sprite2d_renderer/docs/planning/authoring-architecture-speed-and-lineage.md#publication-and-runtime)
owns open publication work.

## Rules to keep

- One semantic body has one pose authority. Render transforms never return to gameplay. The
  renderer does not own a second skeleton.
- Animation and physics never write the same joint in one tick.
- Do not add a runtime heuristic that selects parts or baked art, a second animation
  vocabulary, a rigid body for each limb, or health for each limb.
- Do not make every character have a rig, and do not remove baked art that costs less.
- Do not remove group composition. A fade, a portal piece, a flash or another whole-body
  effect needs it.
- Do not use a raster optimization, such as a symmetric half, until its picture is proved
  with runtime filtering, rotation, scale and mirroring.
- Do not make a higher quality from a lower-quality raster.
- `RiggedLocalSample` is the one sample for both renderers. A result is not shared only
  because the row and frame agree: each active layer clock is part of its identity.
- When a part producer retires, its answers go and the requests stay.

## Semantic landmarks (Q41)

Ruling Q41 is in [maintainer decisions](../maintainer-decisions.md). The
[landmark section](../../systems/rigged-sprites.md#landmarks) owns the query. Known limits:

- One hand applies to all the art of a character. A character cannot state one hand for its
  pet and another for its shot.
- A shot in each aim uses the one `shoot` row.
- A pose whose rectangle is not centred on the feet pixel can be a small distance from the
  answer.
- A mixed character has no points for its baked rows. The next row of the chain that has
  points answers.
- A pair that has no usable hand and head falls back to the box mark.

## Open

### Admit body rigs

`BodyRigAdmission` stays off. A rig changes damage, so the maintainer must approve the hurt
geometry of each rigged character first. Hats and other accessories of the pirates turn
independently of the joint that they share. Give a track an authored joint.

### Preserve required named draws through visual optimization

`part_set::answer` matches the names of optimized tracks. A merge can remove a name that a
held item or worn gear needs. Declare the names that a reader needs before the merge, or keep
an exact answer for them after it.

### Bind semantic roles to named source rows

Boss rows bind by name, and `retimed` marks a row with its own timing. One association is not
published: `animation_key_map` in the sprite tool renames the geometry key and drops the
source row. `puppy_slug_velvet` maps `slash` to `side_sweep`, and the ordinary attack reader
looks for the animation name. That character is peaceful, so there is no fault today. Publish
the source row before an attacker uses the same map. Do not put boss enums in the shared
record.

### Later, with a customer

- **A physical pose.** `PosedParts` and `PartPose` let another source supply the joints. Prove
  it with one rig that changes from animation to simple physics and keeps its parts. First
  decide if a ragdoll is a death effect or gameplay.
- **Foot placement on terrain.** The [collision profile plan](environmental-collision-profiles.md)
  comes first. Foot placement is a drawing operation, and does not need `BodyRigAdmission`.
