# `ambition_app` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_app** — Ambition app shell (Stage 20 / A3 bisection).

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`app`](src/app/mod.rs) | Sandbox app-builder: domain plugins, helpers, and gameplay systems shared between the visible binary (`src/bin/ambition_game_bin.rs`) and headless drivers (`src/headless.rs`, `src/rl_sim/mod.rs`). |
| [`dev`](src/dev/mod.rs) | App-level developer presentation: debug overlays, inspectors, the F6 FPS counter, and the F9 one-shot GGRS rollback proof. |
| [`headless`](src/headless.rs) | Headless simulation entry point. |
| [`host`](src/host/mod.rs) | Host-platform integration: per-OS plugin selection (desktop, android, …) and window/display-mode controls. |
| [`menu`](src/menu/mod.rs) | Game-side menu host stack: backend-agnostic page model, dispatcher, item effects, and the flat-grid / 3D-cube presentation hosts. |
| [`operation_reference`](src/operation_reference.rs) | The authored-operation reference: the commands and conditions the assembled game publishes, rendered from its own catalogs (never from source text) as `docs/sdk/authored-operations.md` for a reader and `authored-operations.json` for tools (`scripts/lib/task_packet.py`). |
| [`rl_sim`](src/rl_sim/mod.rs) | Ambition's binding of the reusable [`ambition_sim_harness`] to its own content. |

_7 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
