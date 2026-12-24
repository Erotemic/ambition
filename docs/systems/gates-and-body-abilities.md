---
status: current
last_verified: 2026-12-23
---

# Gates and body abilities

Progression comes first from what the controlled body can do, what it carries, and what
the world has physically become. Explicit story order is available, but it is not the
default. The engine owns facts and questions. Content owns which of them mean progress.
[Level-1 and door locks](../planning/engine/door-locks.md) use the same conditions.

## A gate asks one prepared condition line

An authored lock wall holds one condition line. A bare `gated_by` value means
`world.flag_set <value>`. A qualified line can ask a published condition such as
`body.can`, `body.fits`, `inventory.holds`, `world.switch_on`, `breakable.broken` or
`boss.encounter_won`. A line can join its questions with `and` or with `or` (one of the
two, with no parentheses) and can put `not` before a question. A part that cannot be
answered does not pass an `and`.

To add a gate family, publish a question in `ConditionCatalog`. ⛔ Do not add a second
wall type or a second gate interpreter. First decide which domain owns the fact and how
long it lives: rollback state is not a durable progression fact. Do not publish a
placeholder fact, and do not make demo content only so that a family has a customer
(Q55). Prefer one published fact to a compound line when one owner can say what the
compound means.

The result of a gate is the world collision overlay. Bodies, projectiles and rendering
read the same geometry.

## A body gate is answered for each actor

A wall that needs worn boots is open for the actor who wears them and solid for the
others (Q54). A condition with a subject form writes a `GatePass` for each body that
satisfies it, and body steps read `ComposedRooms::solids_for`. A projectile, a dropped
item and each reader that names no body meet the wall as solid. A brain's movement and
floor queries use the same walls as its body. A gate on a population fact, such as a
world flag, has one answer for all.

- `body.can(verb)` asks for a granted capability, not the current action.
- `body.fits(height)` asks if a stance that the body can take fits: its standing box, or
  a smaller form that its abilities grant (Q58). A body that can crouch fits a crawlspace
  while it stands. A gate on the current action is a different mechanism and does not
  exist.

## Which abilities a body has

`AbilityBase` is the authored set of the body. `BodyAbilities` is the effective set that
movement and gameplay read. `project_body_abilities` is its only production writer:

```text
effective = (base ∪ every lend) ∩ every ceiling
```

Each source owns one key in `AbilityContributions`, and adds or removes only that key.
Equipment, portal transit, a room's withheld verbs and developer tools are sources. ⛔ A
source never writes `BodyAbilities`, and never saves an old tier to restore it later.
Sources write before the projection, on each tick, so the contributions are
rollback-derived. A grant that belongs to an activation, not to a situation, is folded
into `AbilityBase` when the session is set up (`HomeBodyAbilities`).

There is no separate store of a participant's permanent abilities. If the game needs one,
make it a grant that contributes to the controlled body, not a second answer to "can this
body do X?".

## Soft gates and knowledge

A short-lived belief of a character is not a durable fact that the character knows
something. A gate needs a persistence owner for the second. A "soft gate" (danger,
difficulty) has a meaning only when a route planner can read a cost for it.
