# `ambition_platformer2d` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_platformer2d** — Public facade for Ambition-derived platformer games.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`app`](src/app.rs) | High-level platformer application composition. |
| [`autopilot`](src/autopilot.rs) | A seat that navigation drives: the player's own body goes to a goal by the room's surface graph, with the input a person would give. |
| [`breakable_creation`](src/breakable_creation.rs) | Correlated native breakable creation in every body request phase. |
| [`demo_shell`](src/demo_shell.rs) | The launcher conventions a demo's own standalone shell speaks. |
| [`doors_in_reach`](src/doors_in_reach.rs) | Which doors of a wide room a player goes to, and which they only pass. |
| [`engine_preset`](src/engine_preset.rs) | The engine group a game composes: the core simulation and the optional domains this build selects. |
| [`game`](src/game.rs) | What a game says about itself: its name, and where a play of it begins. |
| [`game_assets`](src/game_assets/mod.rs) | Install the asset resources required by generic platformer presentation. |
| [`libraries`](src/libraries.rs) | Host library selections and provider imports. |
| [`object_creation`](src/object_creation.rs) | One checked batch of actors and props: every object is built, or none is. |
| [`object_template_creation`](src/object_template_creation.rs) | `create_object`: the parts of an object template, made while a room runs. |
| [`prelude`](src/prelude.rs) | Curated imports for games built on the Ambition engine facade. |
| [`rollback`](src/rollback.rs) | Supported rollback session entry points. |
| [`scripted_input`](src/scripted_input.rs) | Drive scripted local input through the production participant pipeline. |
| [`session`](src/session.rs) | Canonical live session-world surface. |
| [`title_screen`](src/title_screen/mod.rs) | The title screen: the launcher's menu over a scene that drifts. |
| [`world_flow`](src/world_flow/mod.rs) | Prepare room assets and covers for visible platformer hosts. |

_17 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
