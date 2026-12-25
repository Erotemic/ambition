---
status: current
last_verified: 2026-12-25
related_docs:
  - docs/systems/npc-navigation.md
  - docs/systems/mortality-and-death-styles.md
---

# Swimming and drowning

A body in water with the ability `swim` swims: gravity is weak, a jump press is
a stroke, and with the head out of the water a stroke is a jump. A body with no
`swim` drowns.

## Who swims

- **Each character of Ambition swims as an actor, unless its file says that it
  drowns.** An ability list with no `Swim` does not mean that it drowns.
- The game states this, not the engine: `with_swimming_actors()` on its catalog
  fragment. Sanic and Mary-O do not state it, so their characters keep their own
  abilities.
- A match keeps its own ability masks.

## Who drowns

A character file states `in_water: Some(Drowns)`. A file that also grants `Swim`
is refused. No shipped character states it: **Jon picks who drowns.** Do not give
it to a body that must not die, such as a story NPC.

An actor that drowns takes one lethal hit with no attacker, by the road of a body
that falls out of the world. The source of the hit is `HitSource::Drowned`
(`source.drowned` in a mortality tree). No guard, evade or mortality rule stops
it. The body is still in the world, so its respawn policy holds. A player body
that drowns reports the same source.

The field is about actors. A player that wears the character has the abilities of
its seat.

## Getting out

- **By a route.** The room's surface graph has `Swim` legs between the banks and
  the bed of a pool, each proved by a rollout in the movement kernel. Only a body
  that swims has them. A chase, a companion and an errand use them.
- **With no route.** `swim_stroke` gives each autonomous body one rule: it strokes
  when it wants to go up, or when a bank stops it on its way. A bank is a contact
  with room for the body over it. A wall with no such room (a tank) turns the body
  as on land.
- **An idle body stays on land.** The places it chooses to walk to are not in water
  and not behind it. One on the bed of a pool chooses a place on land.

A body with no wish to move stays where it fell.

## Not modelled

Air that runs out, damage for time under water, and new swimming pictures. A
liquid that kills is a hazard, not water.
