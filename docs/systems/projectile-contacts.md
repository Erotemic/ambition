---
status: current
last_verified: 2026-12-23
---

# Projectile contacts

A projectile selects one contact from its real travel leg and the published geometry. It
compares bodies, features and walls by one time of impact, and it names its recipient one
time. [Hit reception](hit-reception.md) then decides the result. A refusal of damage does
not erase a physical contact. The [collision plan](../concepts/movement-collision.md)
owns the geometric primitives and the open limits of motion history.

## Owners

| Owner | Owns |
| --- | --- |
| `ambition_projectiles` | Integration, travel legs, return state, hit memory for each leg, termination |
| `ambition_projectile_combat` | Contact selection, interception, flight response, delivery of the hit request |
| Target publisher | Current hurt geometry (`DamageableVolumes`) and eligibility from its real state |
| Hit reception | Guard, armor, phase and health policy. It does not search for another recipient |
| Object or encounter owner | Breaking, respawn and death consequences |

An immediate catch (absorb, reflect) occurs while stepping. Ordinary reception occurs in
Combat Resolve. Keep this split: a delayed catch lets a stopped shot hit again, and a
synchronous reception changes the guard and move-confirm order.

## Selecting the contact

- The shot flies in its own live room. That room supplies its world, portals and targets.
- The leg starts at the captured pose before integration. ⛔ Never derive it as
  `pos - vel * dt`. A teleport has no leg through the gap. A portal gives one leg for each
  chart, and the unused interval continues in the destination chart.
- Obstruction uses one cast of the shot's own material and its `WorldHitPolicy`. ⛔ No
  center ray and no second obstruction model.
- Shots resolve oldest first. For one shot, the order is leg, time of impact, then stable
  identity, then authored part. ⛔ No epsilon comparator, and no order from queries or entity
  allocation. A missing or duplicate identity is a construction failure.
- An independent wall at the same time as a target wins.
- The solid surface of a destructible object is not an independent wall (Q96). The surface
  and its hurt volume are one compound contact: it damages one time and the surface also
  stops or bounces the shot. Match the two by placement identity, never by display name or
  box. If the surface is reached before an inset hurt shape, there is only a surface hit.
- A published empty hurt shape means no contact. ⛔ Never replace it with a coarse box, also
  not on the first tick. A target with no authored geometry uses its coarse box.
- An immune target can still give a contact. Do not turn damage immunity into geometric
  intangibility.
- A hurt body with an admitted motion sample is swept against the shot. Other targets use
  the sampled pose.

## Response

| Contact | Ordinary shot | Returning shot |
| --- | --- | --- |
| Ineligible, intangible or already excluded | Continue the search | Continue the search |
| Absorbed | Ends now; no later body, splash or world hit | Same |
| Reflected | New owner and velocity; ends this step's travel | Same |
| Target | Consumed after one targeted request | Survives, and the target joins the memory of this leg |
| World surface | Expires or bounces by policy | Returns or follows the world policy |

- All receivers (body, boss, breakable) get the same flight rule. A returning shot admits
  one ordinary target for each step.
- A surviving response must fit all the shot's occupied material before any write to the
  guard, owner, bounce budget or damage. On a refusal the shot keeps its pose and owner.
- The targeted request carries the contact box, time, point and normal. Reception does not
  test the present geometry again and does not redirect the hit. A retired target gives no
  hit on a replacement.
- ⛔ No projectile road constructs `UnresolvedFeatures` or calls a family overlap predicate.

## Landing splash

A splash is a separate area attack at the impact. One landing gives one splash, after the
direct request, for each receiver family. An absorption is not a landing, and neither is a
target contact that a returning shot survives. The direct target can also be in the splash.
Allegiance is frozen when the shot is made, and only a reflection changes it.

## Tests

Cross-phase assertions need the real publisher, stepper and receiver schedule. Two fixture
traps:

- `Breakable::new` makes a crate that is not solid, so it cannot show the compound rule. Use
  a crate that no shot can damage as the discriminating case.
- Two targets in one contact box must be behind the contact point, not ahead of the shot.

No test runs an authored returning shot with a splash through the full spawn road.
