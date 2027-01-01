# `ambition_world_port` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_world_port** — Portable world observations, actions, and authored-object contracts.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`behavior`](src/behavior.rs) | Reusable object behavior bindings and directed method calls. |
| [`breakables`](src/breakables.rs) | Create fresh room-owned destructibles through the native world owner. |
| [`camera`](src/camera.rs) | Camera observations and framing intent. |
| [`consumption`](src/consumption.rs) | Consume a destructible from this invocation's native world contacts. |
| [`creation`](src/creation.rs) | Create a checked actor composition and initialize its declared behavior state. |
| [`geometry`](src/geometry.rs) | World geometry identity and confirmed movement contacts. |
| [`ignition`](src/ignition.rs) | Visual ignition requests on the body that invokes the entry. |
| [`inventory`](src/inventory.rs) | Exact inventory exchanges and observations over native item authority. |
| [`mechanisms`](src/mechanisms.rs) | Build a mechanism from parts of different native domains in one request: lifts the platform domain moves, doors that stand in the gate road, and switches that send a lift or open a door. |
| [`object_target`](src/object_target.rs) | Typed occurrence targets and local names in a native construction batch. |
| [`panel`](src/panel.rs) | Panels that a script opens, and what the player takes at any panel. |
| [`story`](src/story.rs) | Portable room story observations and action requests. |

_12 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
