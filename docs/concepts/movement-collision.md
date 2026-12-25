---
id: movement-collision
aliases: []
status: current
authority: durable-concept
last_verified: 2026-12-23
implemented_by:
  - crates/ambition_platformer2d_core/src/movement
  - crates/ambition_geometry/src/geometry.rs
  - crates/ambition_platformer2d_world/src/collision.rs
  - crates/ambition_combat
  - crates/ambition_projectiles
related_docs:
  - docs/mechanics/expressibility-checklist.md
  - docs/mechanics/body-modes.md
  - docs/systems/collision-geometry-and-secondary-physics.md
  - docs/planning/engine/unified-movement-kernel.md
---

# Movement and collision

Movement/collision is a deterministic body pipeline shared by every controller
kind. Presentation may visualize contacts and actions but does not define their
geometry or outcomes.

## Invariants

- One actor/body kernel serves player, AI, possessed, and harness-controlled
  bodies.
- Fast movers and triggers use swept/path-aware evaluation; discrete endpoint
  overlap is not enough.
- One-way behavior is directional and reference-frame aware.
- Contact at an edge must not become a far-block correction or teleport.
- Body-shape changes are transactional: reject a target shape that cannot fit.
- Hitboxes/hurtboxes/projectiles derive from explicit action/spec state, never
  from a renderer sprite as authority.
- Gravity/orientation assumptions are explicit. Tests should exercise rotated
  or transformed frames where the mechanic claims covariance.
- Axis-swept collision is independent of the selected control law. Responsive
  target-velocity movement and momentum/phased-gravity platforming are authored
  policy data that share the same sweep/contact authority.
- Gravity-responsive movement may scale only the frame's gravity contribution;
  external acceleration remains independently applied in world space.
- Moving geometry and attached bodies use explicit reference-frame semantics.
- Out-of-bounds behavior is a world/lifecycle contract, not an ad hoc player
  clamp.

## Current collision vocabulary

The settled implementation uses a small set of shared authorities rather than
per-feature collision derivations:

- `SweepSample` is the simulation phase's canonical travelled segment. Movement
  writes it; path-dependent readers consume it. Teleports and transfers outside
  that phase are not retroactively turned into travelled collision paths.
- `cast::aabb_path_contacts` is the shared body-vs-static-volume swept trigger
  primitive. Loading zones already use it.
- water and climb volumes are state regions rather than first-TOI triggers;
  `World::thin_region_warnings` reports regions thin enough to be tunnelled. It
  does not reject them.
- `GeoId` / `GeoFaceRef` identify authored/composed geometry without relying on
  iteration position.
- `PortalFrame` / `PortalAperture` and explicit map conventions own portal frame
  geometry and velocity mapping.

The accepted physical material owns a body's scale, turn and parity.
`BodyKinematics::canonical_box` is the box before placement, and `aabb` and
`half_extent` are its physical bounds in the room. Gravity is a separate input: do
not reconstruct the orientation of a body from gravity. ⛔ Do not turn the half that
the perception view gives a brain. It is on the body's own axes, and each reader
applies a frame. ⛔ Do not fall back to `CenteredAabb` for a transit record: a boss's
footprint is its draw envelope, not its collision box.
`scripts/checks/check_level_box_readers.py` classifies each remaining reader of the
unturned box.

The common hazard gate tests the endpoint and the path in the sweep sample. A
body with no sample gets the endpoint test only: the fighter brain's recovery
planner steps a scratch body that is not an entity. Remaining work is in
`docs/planning/engine/unified-movement-kernel.md`.

Rules for a reader of this vocabulary:

- Do not rebuild a segment from `vel * dt`. That is a second motion model.
- Touching and overlapping are different questions. The swept primitive can
  report a contact for a body that slides along a shared face. State which one
  the mechanic wants before you change a caller.
- `collision_semantics::is_full_collision_surface` names the kinds with full
  collision. A solid breakable is a `Barrier`, which no blink upgrade passes. A
  moving platform is a soft blink wall, which the soft upgrade passes by
  design. Do not make a solid object a blink wall to borrow its collision
  (Q102).
- A hazard wins over a ledge hang (Q43).

## Slopes and moving supports

A walker stands on a surface line as on a one-way floor
(`walkable_lines.rs`). Its foot span is the full width of its box, so no part
of the box is in the line. Its speed is its speed across the floor. A segment
steeper than the walker's limit is not ground for it; below the limit it does
not slide. A walking body stays on the ground over a crest. A stair is a
slope: the art draws the steps and the body walks one line. Landing, standing
and settling use one face rule.
A line with `fill` is the top of a hill. No body goes into its earth: one that
rises, flies or drops into it slides along the face and keeps its speed.

The step proposes the supported path before the sideways sweep. A sideways
sweep and then a drop is a different path: it stops at a ramp that is free,
and it misses a low ceiling over one. The record holds the path that was
admitted, not the chord between its ends.

A line that moves or changes shape keeps where it was when the tick began
(`SurfaceChain::shape_before`). Contact time, carry, point speed and bounds all
read that one motion. The place of a rider on the line is a segment and a
fraction, not a distance along the line. A line that follows art takes its
phase from the owner of that animation and never predicts it. Move a rider by
the displacement that the support made, not by the speed that it asked for. A
frozen body is still carried by what it stands on. A line that tilts past the
ledge limit knocks a hanging body off.

A body states its environmental profile as data: the full box, or paired feet
with a torso for a long animal. The profile sits in the body's material, so it
goes through a portal with the body. Rectangles keep their own fast path.

## Bodies at another scale

A body at material scale `s` travels the same number of its own lengths in the
same time, so a small body does not jump for longer or shorter. Convert each
quantity once, where its owner reads it (`BodyMaterial::gravity_response`,
`body_velocity`, `body_rate`, `ContactBands::of`, `LedgeReach::of`):

| Quantity | Rule |
| --- | --- |
| The body's own lengths, speeds, accelerations, gravity response and contact bands | Multiply by `s` |
| Times, counts, angles, ratios and gains | Keep |
| Damage, health, cost and hitstop length | Keep the authored policy |
| World forces, moving surfaces, already mapped vectors, carried acceleration | Keep. They are in world units already. |
| Tolerances that join two surfaces, and numeric tolerances | Keep. They belong to the geometry. |

The kernel does not scale the finished motion frame, because the resolver has
already scaled the gravity in it. `Mass` does not change with scale, and
`HeldForce` keeps its force law.

## Edit protocol

1. Query the exact mechanic and prior failure class.
2. Find the pure kernel/model and the ECS integration caller.
3. Add the smallest geometry/property test that would fail on the bug.
4. Verify body/controller parity and at least one headless assembled path.
5. Emit visual/audio feedback through messages/read models after simulation.

```bash
python scripts/agent_query.py "<mechanic> collision sweep"
python scripts/agent_query.py tests "<geometry case>"
./run_tests.sh -p ambition_platformer2d_core
./run_tests.sh -k <test-substring>
cargo run -p ambition_app_tools --features game --bin headless -- 120
```
