# Curved surfaces and local gravity

**State:** a decision aid. Nothing here is selected. Jon wants to know if
curved terrain and a round world that a body walks around are worth their
cost. Ordinary slopes, the giant's back and grounded art must stay complete if
the answer is no. Grounding of bodies on ramps belongs to
[environmental profiles](environmental-collision-profiles.md).

## Recommendation

Keep these separate, in this order, and stop where the game has what it needs:

1. **CV2, curves as authored shapes.** Only for an author who needs one.
2. **CV3, a walker whose down is any angle.** This is the large engine cost.
3. **CV4, one still round world.** It decides whether the mechanic is fun.
4. **CV5, a gravity region that follows a named surface.** Only for a scene.

Exact curve collision, a general graph of gravity fields and a second whole-step
mover are not needed for any of them.

## What exists

- `SurfaceChain` holds line segments, and `SurfaceLoop` and `SurfaceRamp` are
  sampled into it. The loop faces inward: Sanic rides inside it.
- The frame types take any direction. The ordinary walker does not:
  `integration.rs` takes X as the gravity axis when `down.x` is not zero, while
  `gravity_axis` takes the larger component. At a small tilt they disagree.
- `TraversalEnvelope::measure` refuses a frame that is not cardinal.
- Gravity zones have one constant direction, selected by overlap.

## CV2: one curve recipe

- Prepare the source curve once into native segments, with the solid side, the
  hard corners and a map back to the source span. A segment number is not a
  stable place after a new subdivision.
- The tolerance is mechanical and fixed. View, zoom and quality never change it.
  State position error and angle error separately.
- `SurfaceKind::Solid` expects a convex closed outline. Prove that, or refuse.
- Place objects on the prepared contour, not on the ideal curve.
- Do not average normals over a cusp, a junction or a gap.

**Sanic's circle.** For a support curve with curvature `k` and a rider of radius
`r`, the centre moves at `abs(1 - r*k)` times the speed along the support. Now
the rider's launch at a crest depends on the angle at one vertex, so the same
hill can launch or hold with a different count of points. A correction must
state which distance the speed measures and use the curvature of the path of the
centre. **Accept:** one hill drawn with two counts of points gives the same path
and launch inside a stated tolerance. Do not retune Sanic by accident.

## CV3: continuous down

Extend the existing kernel with a leg that has a direction and a role (side or
gravity). Changing one axis test is not enough: response, repair and one-way
feet also choose X or Y. Start with one fixed tilt, one body and solid ground:
walk, jump, land, a low ceiling and a turn that does not fit. State which
mechanics are not supported at a tilt. Keep the cardinal paths.

## CV4: a round world

One solid outside of a circle, one region of constant pull to the centre, a
fixed camera, and stated spawn and death bounds.

| Choice | Fact to decide with |
| --- | --- |
| Pull or grip | A body at speed `v` on a path of radius `R` needs `v*v/R` toward the centre. With less pull it leaves. A grip that never lets go is a different mechanic |
| Down in the air | A field keeps turning. A down taken from the last contact needs a rule for the air |
| A held stick | The press-time frame is kept through a gravity turn on purpose, for flips. "Keep walking around while I hold right" is the other rule, and must be a stated choice in the [input owner](participant-action-system.md#tentative-curved-world-held-direction) |
| Leaving | The default world edge kills only a fall. Outward from a planet is a rise |

Define the direction at the centre. A zero vector must not mean "down". Items
and shots read gravity directly, so they are a separate check.

## CV5: a named surface field

The nearest point of a curve can jump between two branches. Limit the region to
one branch, or keep the selected branch as rollback state with a release rule. A
field does not carry a body with a moving surface; the support does that.

## Forbidden regressions

- No nearest-surface pass over all bodies in a room without this capability.
- A visual turn never claims a physical turn that was refused.
- Do not make every walker stick to surfaces.
- Do not turn a guessed floor into the gravity that justifies standing on it.
