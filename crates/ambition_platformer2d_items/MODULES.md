# `ambition_platformer2d_items` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_items** — Item adapters that compose actor simulation with item capabilities.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`bundles`](src/bundles.rs) | Component bundles for the static feature entities the feature layer owns. |
| [`chests`](src/chests.rs) | Player → static-chest open path on the ECS feature side. |
| [`committed_bag`](src/committed_bag.rs) | The shared bag's committed road for rooms that rewind alone (CW2). |
| [`conditions`](src/conditions.rs) | Authored inventory conditions. |
| [`construction`](src/construction.rs) | Lower authored placements into live domain state. |
| [`costumes`](src/costumes.rs) | Costumes: clothes a participant wears, which change only how a body looks. |
| [`encounter_rewards`](src/encounter_rewards.rs) | Reward-chest sync for cleared MOB encounters (the wave/`EncounterMob` kind). |
| [`goods`](src/goods.rs) | A body's own goods: built from its character, read and changed by the item operations a scene directs. |
| [`inventory`](src/inventory.rs) | Script exchange admission and native inventory history publication. |
| [`loot`](src/loot.rs) | Loot / drop spawners for the damage path. |
| [`match_spawn`](src/match_spawn.rs) | Deterministic match item spawns. |
| [`narrative`](src/narrative.rs) | What the narrative asked for, applied by the simulation. |
| [`persist`](src/persist.rs) | Persist the player's inventory + wallet across save/load. |
| [`pickup`](src/pickup/mod.rs) | Item schedule integration and checkpoint custody restoration. |
| [`pickup_toss`](src/pickup_toss.rs) | Advance a new pickup until a body can collect it. |
| [`pickups`](src/pickups.rs) | Player → pickup collection on the ECS feature path. |
| [`regrowth`](src/regrowth.rs) | Regrow collected pickups and keep their admitted return times. |
| [`rollback_registration`](src/rollback_registration.rs) | Register domain state for rollback. |
| [`starting_bag`](src/starting_bag.rs) | The bag that a session begins with. |
| [`taken`](src/taken.rs) | Only pickups also send the event that starts an object collection script. |
| [`unlocks`](src/unlocks.rs) | Verbs that a player's body has only while the bag holds an item ([`ambition_items::ItemMeta::unlocks`]). |
| [`view_rows`](src/view_rows.rs) | The pickups', chests' and world items' rows in the core's feature read models: the feature view index, the dynamic feature facts and the world items view. |
| [`wallet_conditions`](src/wallet_conditions.rs) | Authored WALLET conditions — "can the player pay for this?" — and the command that pays a body for work ([`pay`]). |
| [`wells`](src/wells.rs) | A prop that takes what a hand lets go into it (`item_wells` rows): all of the thing, or one part of it. |

_24 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
