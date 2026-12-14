# `ambition_platformer2d_shared_tangle` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d_shared_tangle** — Reusable, content-free platformer runtime primitives.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`action_results`](src/action_results.rs) | Scoped action replies. |
| [`app_finalization`](src/app_finalization.rs) | Finish a manually driven `App` the way a runner would. |
| [`authored_logic`](src/authored_logic/mod.rs) | Extensible authored condition and command contracts. |
| [`binding`](src/binding.rs) | THE BINDING BOUNDARY MOVED OUT OF THIS CRATE — this is only the door. |
| [`block_nudge`](src/block_nudge.rs) | A struck block flinches — the presentation half of hitting one. |
| [`body`](src/body.rs) | Unified body kinematics for every controllable platformer body. |
| [`camera_ease`](src/camera_ease.rs) | The camera vocabulary lower layers share: the simulation's requests (a shake, a finishing zoom, a room's zoom), the amplitude laws that turn a landing or a hit into a request, the tuning resources a route's presentation profile publishes, and the per-body blink/snap state the simulation writes. |
| [`camera_layers`](src/camera_layers.rs) | Shared presentation-camera markers and render-layer reservations. |
| [`capability`](src/capability.rs) | The engine's removable capabilities, and the sets their systems run in. |
| [`class_b`](src/class_b.rs) | Per-frame ledger for discontinuous Class-B body remaps. |
| [`construction`](src/construction/mod.rs) | Content-free construction planning and explicit spawn provenance. |
| [`developer_hotkeys`](src/developer_hotkeys.rs) | The developer actions: the vocabulary every consumer listens for. |
| [`feature_kind`](src/feature_kind.rs) | The feature-visual TAXONOMY shared by the sim (which stamps it at spawn) and every read-model/presentation consumer. |
| [`feature_overlay`](src/feature_overlay.rs) | A live room's transient collision contributions, rebuilt from ECS feature state, on that room's own root. |
| [`frame_env`](src/frame_env.rs) | Per-body movement-frame resolution. |
| [`gameplay_presentation`](src/gameplay_presentation/mod.rs) | Gameplay presentation policy: where the gameplay camera renders on the physical display, and where important subjects should stay inside it. |
| [`gravity`](src/gravity.rs) | Shared world physics applied to every actor body. |
| [`held_item_art`](src/held_item_art.rs) | Provider-contributed art declarations for inventory/held items (the ground pickup + in-hand icon of a `HeldItem`: an axe, a javelin, a gun-sword, a wielded-gauntlet ability prop). |
| [`host_intents`](src/host_intents.rs) | Host intents enter the simulation on a stamped tick. |
| [`in_tick_messages`](src/in_tick_messages.rs) | The in-tick contract of a rollback-cleared message channel, checked ([`ambition_platformer2d_core::replay_messages::InTickWindow`]). |
| [`lifecycle`](src/lifecycle/mod.rs) | Lifecycle vocabulary for reusable platformer entities. |
| [`markers`](src/markers.rs) | Content-free entity markers shared by reusable mechanics and presentation. |
| [`math`](src/math.rs) | Pure portal-map vector math for platformer mechanics. |
| [`physics`](src/physics.rs) | Shared secondary-physics settings resource. |
| [`prelude`](src/prelude.rs) | Convenience imports for reusable platformer-runtime call sites. |
| [`projectile`](src/projectile/mod.rs) | Content-free projectile physics: authored specs, kinematic state, and world collision. |
| [`provided_entries`](src/provided_entries.rs) | The entries of a manifest several content providers extend, each kept with the contribution that made it. |
| [`rollback_registration`](src/rollback_registration.rs) | Rollback declaration owned by `ambition_platformer2d_shared_tangle`. |
| [`safe_position`](src/safe_position.rs) | Where the player was last standing safely, and the gate that decides it. |
| [`schedule`](src/schedule.rs) | Runtime schedule vocabulary independent of game content. |
| [`shrine`](src/shrine.rs) | Shared presentation pulse state for save/heal shrines. |
| [`sim_id`](src/sim_id.rs) | Stable deterministic identity for snapshot, replay, and netcode. |
| [`sim_selection`](src/sim_selection.rs) | One rule for deciding a gameplay contest, so a rewind decides it the same way. |
| [`snapshot_impls`](src/snapshot_impls.rs) | `SnapshotState` for this crate's own types — the rollback wire format. |
| [`temporary_control`](src/temporary_control.rs) | Temporary-control claims: which transient controllers (player possession, a mount) currently hold an actor's control, recorded by STABLE [`SimId`] so the claims survive a snapshot rewind in both directions. |
| [`time`](src/time.rs) | Neutral simulation-time resource for the platformer runtime. |
| [`transit`](src/transit.rs) | Generic body-transit velocity math for platformer mechanics. |
| [`world_item_art`](src/world_item_art.rs) | Provider-contributed art declarations for walk-into world items. |
| [`world_log`](src/world_log.rs) | Coarse `[game-mode]` / `[world-event]` logging. |
| [`worn_gear`](src/worn_gear.rs) | Provider-contributed declarations of worn gear: an item a body wears on an anchor of its art (a space helmet on its head). |

_40 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
