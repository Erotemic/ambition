# `ambition_abilities` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_abilities** — The wielded ability kit, split from the actor kernel (D33).

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`ability_cooldown`](src/ability_cooldown.rs) | Shared per-body cooldown for movement abilities such as Blink and Grapple. |
| [`body_conditions`](src/body_conditions.rs) | Authored BODY-CAPABILITY conditions — "can the body do this verb at all?" |
| [`equipment_ceiling`](src/equipment_ceiling.rs) | The verbs a body's worn equipment withholds, as a ceiling on its abilities (ABILITY-VARIANTS 3), and the verbs it lends. |
| [`extension`](src/extension.rs) | The held-item domain's extension adapters (fast-iteration I7: a wielded ability as a procedural module). |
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

_18 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._

### ⛔ What is deliberately NOT here

**`possession`, `teleport`, `trapdoor`, `flyline`** stayed in
`ambition_platformer2d_actor::abilities`. They share that directory name
and nothing else: their systems are registered by
`ambition_platformer2d_runtime`, not by the item-pickup family, and `possession`
is named 87 times outside the directory (`teleport` 61 — counted WITHIN the
actor monolith, `grep -rn <name> --include=*.rs
crates/ambition_platformer2d_actor/src` minus its own `abilities/`; the
same grep across `crates` and `game` gives 256 and 603, so the scope is part of
the figure) by `body_custody`,
`control::authority`, `features::ecs::dormancy` and `control::input_systems`.
That is control authority. Moving it here would give this crate a home the
RUNTIME registers systems out of and the KERNEL depends on for `PossessionState`
— the coupling renamed rather than reduced.

**`thrown::puppy_slug_gun`** stayed because it SPAWNS A BODY, through the
kernel-private `features::spawn_runtime_minion`. The cross-crate seam already
exists — `ambition_vfx::Effect::Summon` carrying a `SummonSpec`, which
`ambition_combat` emits and the kernel's construction executor materialises into
`ActorConstructionParams::SummonedMinion` — so the gun is the one caller
BYPASSING the canonical construction model, not a caller missing an abstraction.
Routing it needs `SummonSpec` to carry the summon's `ActorAggression` and the
ally marker inserted after the spawn: a behaviour change, and this carve was
behaviour-neutral.

`docs/planning/engine/actor-monolith-decomposition.md` carries both arguments
with their numbers, so neither gets carved by line count later.

### Two edges that point kernel-ward, on purpose

- **The three-variant `.chain()` is the KERNEL's.** It orders
  `ItemPickupSet::CoreHeldItems` (owned by `ambition_held_items`) against this
  crate's two, so neither owner can name both sides.
  `schedule_tests::the_chain_is_not_ours` fails if it appears here — and it
  asserts ABSENCE from the graph, not an empty set, because a set no plugin
  names is not in the graph at all.
- **`teleport.rs` reaches `blink_target` across the line.** Teleport stayed,
  blink moved, and they share the one destination-clamping rule.

### The one test that moved the other way

`a_module_entitys_bolt_damages_the_enemy_it_was_fired_at` lives in
`ambition_platformer2d_actor::projectile::module_entity_bolt_damage_tests`
(it was the native sentry's until the sentry became a module, 2026-10-01). It
chains a module entity's request → `materialize_projectiles_for_this_tick` →
`stamp_new_projectile_allegiance` → `step_projectiles`, and the last two are the
kernel's. A test needing two crates belongs where both are visible; keeping it
here would have required the edge this carve removed.

### Schedule

`AbilitySimulationPlugin` configures `ItemPickupSet::ThrownItemEffects` and
`ItemPickupSet::WieldedAbilities` — their nesting in `PlayerSimulation` — and
registers all 10 members (the procedural-module abilities run in the extension
host, not as members). `src/schedule_tests.rs` pins that by SHAPE on a bare
`App`: 5 and 5 direct members, both variants inside the phase.

