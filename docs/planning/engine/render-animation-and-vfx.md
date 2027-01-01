# Render, animation and VFX

**State:** the presentation road and the finalization schedule are built. The open parts are
below.

**Related owners:** [presentation order and renderers](../../systems/presentation-order-and-renderers.md)
(paint order, views, portal windows), [rigged sprites](../../systems/rigged-sprites.md),
[audio and VFX](../../systems/audio-and-vfx.md) (effects, particle cues, ignition),
[asset preparation](asset-preparation-and-residency.md) (quality, residency),
[performance](performance-and-iteration.md).

## Authority contract

- **Simulation says what occurred.** It publishes facts and requests. It does not use
  particle entities, materials, render layers or a provider type. A host with no
  presentation has the same result.
- **Presentation owns the picture only.** It can make and remove its entities at any time.
  Do not put an effect entity in rollback state so that it survives a rewind.
- **One-shot and persistent effects have different lifetimes.** A one-shot request draws one
  effect. A persistent picture has a semantic owner, a reconciliation and a removal rule. Do
  not add persistent sources to `ParticleKind`.
- **A special look is content, not special simulation** (Q42). The gauntlet fireball keeps
  its sprite and uses the ordinary projectile road.
- **An effect gets its frame from its owner:** gravity, surface, facing or world.
- **Quality changes cost, not meaning.** A tell, such as the core of a ray, is drawn on each
  device.
- **Published clip data is the one source of sheet geometry.** If art and collision
  disagree, first find which basis is wrong.
- An irreversible external effect uses the confirmed frame.

### Body-owned drawable geometry has one finalization boundary

```text
writers of drawables that a body owns -> BodyOwnedDrawableSync
    -> folded meshes and portal carry -> draw
```

A new writer joins the set. Do not order it against a system of another module. Membership
in the set does not order the writers in it. A drawing that is not a sprite states its
texture, box and tint in `DeclaredFrame`.

A line or polygon effect uses `folded_mesh::FoldedMesh`. That writer cuts it at each portal
and carries its parts, so the picture is where the ray hits.

### Screen fields

The renderer keeps a fixed number of sources and wards for each camera and drops the far
ones. That loss must never become a gameplay rule. A source that a camera does not draw has
no effect on its picture. Test each new screen effect of a world entity with two cameras on
two layers.

## Open

### R3 — persistent emitter reconciliation, only with a real customer

Rays (`HeldRay`), named looks (`LineLook`) and leased decorations are built. The attack and
its look stay separate. Jon: "it should not be structurally possible to add something into
the game that doesn't work with portals." Left:

- the coils that arc into Wolfenstein at the throne;
- sprite and particle effects (`fx.rs`), which can still ignore portals;
- the decoration ports for a player power-up: only `boss_conduct` has them.

### R4 — optional rich provider, only after a capability failure

Name one effect that the present road cannot draw before you try another particle library. Do
not add a general backend trait first.

### R8 - portal fragment lifetime

Retained fragments and targets are built. Do not add a second pool.
[One transit, every view](../../systems/portals.md#rendering) owns what is left: one chart
for each observer, and no old picture shown as a live view.

### R9 - debris with material and shape

[Procedural fracture](../../systems/collision-geometry-and-secondary-physics.md#breakable-props-and-severing)
owns it. Left: authored plates for Mother Lode's shell, when that work starts. Rewards and
remains that survive a return to the room are game state, not debris.

## Prohibitions

- no global z repair for portals;
- no gameplay use of a renderer or provider entity;
- no hidden second copy of sprite geometry;
- no damage rule in an effect, and no target found from a display name.
- Draw clear water behind the body and the surface. Keep murky water in front.
