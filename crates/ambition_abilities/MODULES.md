# `ambition_abilities` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_abilities** — The wielded ability kit, split from the actor kernel (D33).

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`ability_cooldown`](src/ability_cooldown.rs) | Shared per-body cooldown for movement abilities such as Blink and Grapple. |
| [`body_conditions`](src/body_conditions.rs) | Authored BODY-CAPABILITY conditions — "can the body do this verb at all?" |
| [`equipment_ceiling`](src/equipment_ceiling.rs) | The verbs a body's worn equipment withholds, as a ceiling on its abilities (ABILITY-VARIANTS 3), and the verbs it lends. |
| [`extension`](src/extension.rs) | The held-item domain's extension adapters (fast-iteration I7: a wielded ability as a procedural module). |
| [`feedback`](src/feedback.rs) | What an extension module shows and plays: the same requests in each body phase, so an author learns them one time. |
| [`group`](src/group.rs) | The adapters of a coordinated group (`ambition.actor.group_think`): one invocation for each room whose live bodies carry a bound catalog tag, and their steering intent. |
| [`mana`](src/mana.rs) | Mana pool access, spending, and regeneration policy. |
| [`module_entity`](src/module_entity.rs) | Module-owned entities (fast-iteration I7): the adapters of `ambition.world.spawn_module_entity` and `ambition.world.module_entity_tick`. |
| [`observer_slow`](src/observer_slow.rs) | A technique's ask for the observer's slow (`ambition.body.observer_slow` in `technique_execution`): Contextual Blink's choice of a foe. |
| [`pending_transit`](src/pending_transit.rs) | A technique's transit (`ambition.motion.transit` in `technique_execution`). |
| [`ranged`](src/ranged/mod.rs) | Ranged abilities: the bomb. |
| [`ride`](src/ride.rs) | The adapters of a summoned ride: `ambition.world.summon_ride`, the facts `ambition.body.ride`, `ambition.body.saddle`, `ambition.body.presses`, `ambition.body.tumbling` and `ambition.body.room`, and the requests `ambition.mount.dismount`, `ambition.body.hold_course` and `ambition.world.dismiss`. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declarations for state owned by this crate. |
| [`room_ceiling`](src/room_ceiling.rs) | A room's withheld verbs, as a ceiling on each player's body (LEVEL-1-KIT). |
| [`test_support`](src/test_support.rs) | Test-only fixtures for ability modules. |
| [`thrown`](src/thrown/mod.rs) | Thrown abilities: the gravity grenade and the puppy-slug gun. |
| [`traversal`](src/traversal/mod.rs) | Traversal rules a held item uses through its ports: the mark, which the blink, dive and mark/recall modules use. |
| [`view_rows`](src/view_rows.rs) | The held-use rows in the core's read models: the ground items with the lit fuse on a thrown bomb, the load two bodies carry and the material of the object in a hand, and the recall marks' beacons. |
| [`whereabouts`](src/whereabouts.rs) | The whereabouts of what a scope's records name (P5 step 3): the supplier of `ambition.world.whereabouts`. |

_19 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._

### ⛔ What is deliberately NOT here

**`teleport`, `trapdoor`, `flyline`** are in
`ambition_platformer2d_actor::abilities::traversal`, and **`possession`** is
`ambition_platformer2d_actor::control::possession`. They are control authority.
`ambition_platformer2d_runtime` registers their systems, and the actor kernel
depends on `PossessionState`. A move to this crate would rename that coupling,
not reduce it. See
[the decomposition plan](../../docs/planning/engine/actor-monolith-decomposition.md#what-the-kernel-keeps).

### Two edges to other crates, on purpose

- **`ambition_platformer2d_items::pickup` owns the three-variant `.chain()`.** It orders
  `ItemPickupSet::CoreHeldItems` (owned by `ambition_held_items`) against this
  crate's two, so neither owner can name both sides.
  `schedule_tests::the_chain_is_not_ours` fails if it appears here — and it
  asserts ABSENCE from the graph, not an empty set, because a set no plugin
  names is not in the graph at all.
- **Teleport and blink share one destination rule**,
  `ambition_platformer2d_core::movement::blink_target`.

### A related test in another crate

`a_module_entitys_bolt_damages_the_enemy_it_was_fired_at` is in
`ambition_projectile_combat` (`module_entity_bolt_damage_tests`), because that
crate owns `step_projectiles`, the last system in the test's chain.

### Schedule

`AbilitySimulationPlugin` configures `ItemPickupSet::ThrownItemEffects` and
`ItemPickupSet::WieldedAbilities` — their nesting in `PlayerSimulation` — and
registers their members. The procedural-module abilities run in the extension
host, not as members. `src/schedule_tests.rs` pins the number of direct members
of each set and their place inside the phase, on a bare `App`.
