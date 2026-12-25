# `ambition_game_shell` — module map

<!-- BEGIN generated module map (scripts/measure/modules_md.py) -->

**ambition_game_shell** — Top-level game-shell routing without game-specific route names or rendering.

| Module | Its ONE concern (from the module's own `//!` header) |
|---|---|
| [`abandon`](src/abandon.rs) | Leaving what is running: the row an experience contributes to the shell's system menu (e.g. |
| [`audio_controls`](src/audio_controls.rs) | The universal audio controls the shell offers every experience. |
| [`basic_presentation`](src/basic_presentation.rs) | Plain Bevy UI reference presentation for launchers and shell sequences. |
| [`experience`](src/experience.rs) | Registered top-level experiences: the launcher-visible identity of a provider. |
| [`frontend`](src/frontend.rs) | Explicit ownership vocabulary for shell/frontend presentation. |
| [`id`](src/id.rs) | Stable identifiers for shell routes, experiences, holds, and sequence segments. |
| [`input`](src/input.rs) | Narrow neutral shell action adapter shared by startup, launcher, loading, and gameplay-to-home presentation. |
| [`launcher`](src/launcher.rs) | Launcher rows, presentation and the cursor used by the minimal `ambition_menu` adapter. |
| [`pause_menu`](src/pause_menu.rs) | The universal shell/system menu the host offers every experience. |
| [`pause_pages`](src/pause_pages.rs) | Pages that a host can add to the basic pause menu. |
| [`pause_rows`](src/pause_rows.rs) | Rows that an activity adds to the pause menus: a card table's rules, and the way out of it. |
| [`plugin`](src/plugin.rs) | Bevy plugins that drive shell routing, sequences, and launcher commands. |
| [`preparation`](src/preparation.rs) | Provider-authored fresh preparation plans and exact prepared-session identity. |
| [`route_seating`](src/route_seating.rs) | The local seats a route offers, stated by the route's author. |
| [`router`](src/router.rs) | Host-relative top-level route lifecycle, pending loads, focus, and scoped cleanup. |
| [`scope`](src/scope.rs) | Route-scoped state ownership for one provider/experience family. |
| [`sequence`](src/sequence.rs) | Neutral ordered presentation-sequence data and runtime. |
| [`session`](src/session.rs) | Shell-to-gameplay-session lifecycle bridge. |

_18 crate-root modules. Regenerate: `python scripts/measure/modules_md.py --write`._

<!-- END generated module map -->

## Notes

_Hand-written notes live here and survive regeneration: the crate's authoritative state, its seams, and anything the module headers cannot say._
