# `ambition_platformer2d_actor_spawn` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_actor_spawn** — Actor spawn/construction capability extracted from the platformer actor monolith.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`actor_bundles`](src/actor_bundles.rs) | Component bundles for a simulated feature entity. |
| [`actor_spawn`](src/actor_spawn/mod.rs) | Actor spawn helpers for ECS feature entities. |
| [`character_body`](src/character_body.rs) | Complete prepared-character body construction. |
| [`mob_seed`](src/mob_seed.rs) | The wave-mob spawn request: what [`crate::spawn_encounter_mob`] is asked for. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declarations for state owned by this crate. |

_5 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
