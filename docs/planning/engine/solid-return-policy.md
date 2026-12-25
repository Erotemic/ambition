# When a solid returns to an occupied place

**State:** PLANNED, not started. Stages 1 and 2 are ready for an autonomous
session. Stage 3 is not selected.
**Direction:** Jon, 2026-12-24: a dropped item should be pushed out of the way,
and a game should be able to set the policy.
**Queue:** [engine and release](../queues/engine-and-release.md).

## The problem

A solid breakable with `AfterSeconds` waits while something is in its place, so
that it does not appear in a player (`update_ecs_breakables`,
`crates/ambition_breakables/src/simulation.rs`). The test takes every entity
with `BodyKinematics`. A loose item has that component and can lie there with no
end, so the solid never returns. A body that stays after its death can do the
same. This was finding S49 of the static review: read in source, not reproduced.

Nine shipped breakables are solid and timed: three in `magical_void_rift`, and one
each in `switch_lab`, `fantasy_mountain_ascent`, `fantasy_dragon_cave`,
`frontier_belt_cinder_reach`, `pirate_smugglers_tunnel` and `science_mine_lower`.
The one in `switch_lab` breaks on a hit; the others break under weight.

## The rule

| Policy | What the solid does when its place is occupied |
| --- | --- |
| `Wait` | It stays away until the place is clear |
| `Push` | It moves what is there to the nearest free place, and returns. With no free place it waits |
| `Crush` | It returns, and the body takes the game's crush response (stage 3) |

Defaults: `Push` for a loose item, `Wait` for a living body. A wall that moves a
player can put the player on the wrong side of a puzzle.

What counts as an occupant:

- **A living body** (health above zero): its policy applies.
- **A loose item** (`GroundItem` with `ItemCustody::in_world`): its policy
  applies. An item on its stem (`HangingItem`) is not pushed: the solid waits.
- **Not an occupant:** a held item (its holder is the occupant), a dead body, a
  shot in flight.
- **Any other body** (a mount or a car with no health): the solid waits, as now.

## Stage 1: push the item

1. Write the failing test first, in `breakable_tests` of `simulation.rs`: a
   broken solid breakable, its timer at zero, a settled `GroundItem` in its box.
   Now it stays broken.
2. Classify the occupants as above. If a living body makes the solid wait, move
   no item.
3. Find a place for each item. Search in 1 px steps to both sides, across the
   gravity of that place (`GravityCtx`), the nearest first and the negative side
   first at equal distance.
   - Go as far as is necessary to leave the returning solid.
   - Stop on a side at the first step that touches another full solid
     (`full_solids`) or leaves the room. So an item never goes through a wall
     into a closed room.
4. Move all items or none. If one has no place, the solid waits. Take the items
   in `SimId` order.
5. On a move, remove `SettledItem`, so the item falls if there is no floor. Set
   its velocity to zero and its `SweepSample` to rest at the new place, so the
   move is not read as a flight that strikes a body.

`eject_across` (`crates/ambition_platformer2d_runtime/src/obstructions.rs`) has
the fixed search order to follow. Do not call it as it is: it goes only as far as
the width of the body, it can pass through a solid, and the runtime crate is above
the breakables. Put the new search where both can use it, beside `full_solids` in
`ambition_platformer2d_world::platforms::obstruction`. Keep `eject_across`
unchanged, because pinched bodies depend on its results.

`ambition_breakables` needs `ambition_held_items` as a direct dependency. It
already has it through `ambition_platformer2d_items`, so the chain does not get
longer.

**Tests:**

- An item in the place is out of the box, and the solid is intact.
- A wall on the near side: the item goes to the far side.
- Walls on both sides: the solid waits, and the item does not move.
- A living body and an item: the solid waits, and neither moves.
- A held item and a dead body do not stop the solid.
- In sideways gravity the item moves along the floor of that place.
- An item in another live room at the same position does nothing.
- Two runs from one state give the same places.

## Stage 2: the policy

1. Add the policy type (`Wait`, `Push`) and a game rule with one value for items
   and one for living bodies. Put it beside `CrushPolicy`
   (`ambition_platformer2d_core::crush`), in the game's platformer defaults
   (`gameplay_defaults.rs`, `platformer_defaults.ron`). With no row, the defaults
   above apply.
2. Let one breakable replace the game's rule: an optional field of
   `BreakableSpec`. Follow `blast_only` from the authored field to
   `BreakableFeature`. With no field, the game's rule applies. Do not edit maps.
3. `Push` for a living body uses the same search, and the whole body must fit.
   Move only its position. Do not push a body whose pose something else owns
   (`PoseOwnedExternally`): wait.
4. Do not add `Crush` to the type yet. A choice that does nothing is worse than
   no choice.

**Tests:** the game's rule changes the result; the breakable's own value wins
over it; no value gives the defaults of stage 1.

## Stage 3: not selected

`Crush` needs an answer for a body that a solid appears around. The present crush
response starts from a pinch between two surfaces, which a returning solid does
not make. Start it when a game wants a trap wall. Moving one-way platforms are a
separate open question
([Q204](../awaiting-maintainer-decision.md)); this plan does not answer it.

Locked walls (`gated_lock_walls.rs`) and gates that close can use the same rule.
Nobody has read what they do now with a body or an item in the way. Read that
first, and add them only if there is a fault.

## Limits

- **Replays:** a push is simulation state. The items are already in the rollback
  registry; add no memory of a push. The policy is authored and does not change
  in a session.
- **Pickups** (`PickupSpawn`) have no `BodyKinematics` and are not part of this.
- No new guard script or meta-test.

## Done when

Stages 1 and 2 are in, with their tests, and
`cargo test -p ambition_breakables` passes, with the tests of each other crate
that changed. Then put the rule in
[obstruction and crushing](../../systems/collision-geometry-and-secondary-physics.md#obstruction-and-crushing),
move stage 3 to [`tracks.md`](../tracks.md), and delete this page and its queue
item.
