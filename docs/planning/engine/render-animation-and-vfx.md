# Render, animation and VFX

**State:** OPEN. The semantic presentation road and the finalization schedule are
built. The open parts are named below.

**Related owners:** [presentation order and renderers](../../systems/presentation-order-and-renderers.md)
(paint order, views, portal windows), [rigged sprites](../../systems/rigged-sprites.md),
[audio and VFX](../../systems/audio-and-vfx.md) (effects, ignition),
[asset preparation](asset-preparation-and-residency.md) (quality, residency),
[performance](performance-and-iteration.md),
[open-world runtime](open-world-runtime-and-residency.md) (each live room in its
own view).

## Authority contract

- **Simulation says what occurred.** It publishes facts and requests. It does not
  use particle entities, materials, render layers or a provider type. A host with
  no presentation has the same result.
- **Presentation owns the picture only.** It can make and remove its entities at
  any time. Do not put an effect entity in rollback state so that it survives a
  rewind.
- **One-shot and persistent effects have different lifetimes.** A one-shot request
  draws one effect. A persistent picture has a semantic owner, a reconciliation
  and a removal rule. Do not add persistent sources to `ParticleKind`.
- **A special look is content, not special simulation** (Q42). The gauntlet
  fireball keeps its sprite and uses the ordinary projectile road.
- **An effect gets its frame from its owner:** gravity, surface, facing or world.
  Do not calculate it again from world axes.
- **Quality changes cost, not meaning.** A tell, such as the core of a ray, is
  drawn on each device.
- **Published clip data is the one source of sheet geometry.** If art and
  collision disagree, first find which basis is wrong.
- An irreversible external effect uses the confirmed frame.

### Body-owned drawable geometry has one finalization boundary

```text
writers of drawables that a body owns -> BodyOwnedDrawableSync
    -> folded meshes and portal carry -> draw
```

A new writer joins the set. Do not order it against a system of another module.
Membership in the set does not order the writers in it. A drawing that is not a
sprite states its texture, box and tint in `DeclaredFrame`.

A line or polygon effect uses `folded_mesh::FoldedMesh`. That writer cuts it at
each portal and carries its parts, so the picture is where the ray hits.

## Work

### R3 — persistent emitter reconciliation, only with a real customer

Rays (`HeldRay`), named looks (`LineLook`) and leased decorations are built. The
attack and its look stay separate, as Jon asked: "it should not be structurally
possible to add something into the game that doesn't work with portals." Open:

- a player power-up with the aura (only `boss_conduct` has the decoration ports);
- the coils that arc into Wolfenstein at the throne;
- sprite and particle effects (`fx.rs`), which can still ignore portals.

### R4 — optional rich provider, only after a capability failure

Name one effect that the present road cannot draw on the target devices before
you try another particle library. Do not add a general backend trait first.

### R6 - reconcile semantic screen-field sources by visual ownership

Built for the void auras. The renderer keeps a fixed number of sources and wards
for each camera and drops the far ones. Measure play that goes over the limit
before you change it. That loss must never become a gameplay rule.

### R7 - full-screen field visibility must match the camera's render layers

Built. A source that a camera does not draw has no effect on its picture. Each new
screen effect that comes from a world entity needs the same test, with two cameras
on two layers. A test with one camera is not sufficient.

### R8 - portal fragment lifetime and measured render churn

Retained fragments and targets are built. Do not add a second pool. The work that
is left is in [one transit, every view](../../systems/portals.md#rendering):
one chart for each observer, a ready picture before it is bound, and no old
picture shown as a live view. On hardware, measure the clip calculation, mesh
uploads, image demand, raster passes and capture storage. The pool does not prove
that these are small.

### R9 - debris with material and shape

Built. [Procedural fracture](../../systems/collision-geometry-and-secondary-physics.md#breakable-props-and-severing) and
[breakable feel](../../systems/collision-geometry-and-secondary-physics.md#breakable-props-and-severing) own it. Open:

- use authored plates for Mother Lode's shell when that work starts;
- compare live support with the copy of the room if a piece must rest on a moving
  surface, a gate or a slope;
- measure the first and repeated bursts in a quiet room and on a weak target, then
  select the budgets.

Rewards and remains that survive a return to the room are game state, not debris.

## WATER-HIT-LOOK — reported immersion visual defect

**Open, maintainer report 2026-12-13.** Entities in water have a tint or shader
that looks like damage. Wild frogs in the Woods show it. The cause is not known.

Examine the liquid membership, the material selection and the lifetime of the hit
look. Do not assume that water causes damage. Compare one actor dry, entering,
immersed, leaving and hit, in plane and card views. Include an actor that is not a
frog. **Accept:** immersion alone gives no damage look, correct water effects stay,
and a hit look still ends. Add a regression test.

## Prohibitions

- no global z repair for portals;
- no gameplay use of a renderer or provider entity;
- no hidden second copy of sprite geometry;
- no damage rule in an effect, and no target found from a display name.
